use dark_colony_core::commands::{self, Command};
use dark_colony_core::data::GameData;
use dark_colony_core::pathfinding::{self, macro_adjacent, PathOptions};
use dark_colony_core::systems::{colony, movement, needs, production, schedule};
use dark_colony_core::world::*;
use dark_colony_core::{step, tick_steps};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn data() -> GameData { GameData::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")).unwrap() }
fn world(seed: u64, d: &GameData) -> WorldState { WorldState::new(seed, d) }
fn cmd(value: serde_json::Value) -> Command { Command::from_value(&value).unwrap() }
fn ex(world: &mut WorldState, d: &GameData, value: serde_json::Value) -> serde_json::Value { let c = cmd(value); commands::execute(world, d, &c) }
fn all_work(u: &mut Unit) { let v = vec!["work".to_string(); 24]; u.schedule.insert("weekday".into(), v.clone()); u.schedule.insert("weekend".into(), v); }
/// Keep a traveller from walking home to sleep at midnight so it stays on the target cell.
fn free_schedule(u: &mut Unit) { let v = vec!["free".to_string(); 24]; u.schedule.insert("weekday".into(), v.clone()); u.schedule.insert("weekend".into(), v); u.weekly_schedule.clear(); }

/// Move a unit between macro cells, keeping the macro occupancy list, micro slot and render position consistent.
fn teleport(world: &mut WorldState, uid: u32, to: Cell) {
    let u = world.units.get(&uid).cloned().unwrap(); let old = u.cell;
    if old != to {
        if let Some(s) = world.planet.sector_mut(u.sector_id) { if let Some(c) = s.cell_mut(old.x, old.y) { c.remove_unit(uid); } if let Some(c) = s.cell_mut(to.x, to.y) { c.add_unit(uid, 10); } }
        if let Some(mu) = world.units.get_mut(&uid) { mu.cell = to; mu.mx = 1; mu.my = 1; mu.micro_path.clear(); mu.move_progress = 0.0; mu.blocked_ticks = 0; mu.render_pos = micro_world_pos(micro_of(to, 1, 1)); }
    }
}
fn free_adjacent(world: &WorldState, uid: u32) -> Cell {
    let u = &world.units[&uid]; let sec = world.planet.sector(u.sector_id).unwrap();
    for d in [Cell::new(1, 0), Cell::new(-1, 0), Cell::new(0, 1), Cell::new(0, -1), Cell::new(1, 1), Cell::new(-1, 1), Cell::new(1, -1), Cell::new(-1, -1), Cell::new(0, 0)] { let p = u.cell + d; if let Some(c) = sec.cell(p.x, p.y) { if c.passable && !c.unit_ids.contains(&uid) && c.unit_ids.is_empty() && !c.entry_blocked && c.occupant_kind != "building" { return p; } } }
    u.cell
}
fn flat_sector(w: i32, h: i32) -> Sector {
    let cells = (0..h).flat_map(|y| (0..w).map(move |x| { let mut c = SectorCell::new(x, y); c.terrain = "land".into(); c.height = 1; c.passable = true; c })).collect();
    Sector { id: 0, grid_pos: Cell::default(), hex_pos: Cell::default(), biome: "plains".into(), width: w, height: h, cells, threat: 0.0, base_resources: BTreeMap::new(), dens: vec![] }
}
fn mark_macro(sec: &Sector, occ: &mut [bool], c: Cell) { for my in 0..MICRO { for mx in 0..MICRO { mark_micro(sec, occ, c, mx, my); } } }
fn mark_micro(sec: &Sector, occ: &mut [bool], c: Cell, mx: i32, my: i32) { if let Some(i) = pathfinding::micro_index(sec, micro_of(c, mx, my)) { occ[i] = true; } }

/// Nearest reachable macro cell matching `pred` from a unit's current micro position.
fn nearest_reachable(world: &WorldState, uid: u32, d: &GameData, pred: impl Fn(&SectorCell) -> bool, min_d: i32, max_d: i32) -> Cell {
    let u = world.units.get(&uid).unwrap(); let sec = world.planet.sectors[0].clone(); let start = unit_micro(u);
    let mut cands: Vec<Cell> = sec.cells.iter().filter(|c| pred(c)).map(|c| Cell::new(c.x, c.y)).filter(|p| { let dist = p.hex_distance(u.cell); dist >= min_d && dist <= max_d && !world.units.values().any(|x| x.cell == *p) && !world.colonies.values().any(|c| c.cell == *p) }).collect();
    cands.sort_by_key(|p| (p.hex_distance(u.cell), p.y, p.x));
    let occ = pathfinding::build_occupancy(world, uid); let mut opts = movement::path_options(d); opts.allow_occupied_goal = true;
    for p in cands.into_iter().take(96) { let r = pathfinding::find_path_result(&sec, &occ, start, p, &opts); if r.found { return p; } }
    panic!("no reachable target cell for unit {uid}");
}

#[test]
fn new_game_is_complete_and_deterministic() {
    let d = data(); let a = world(20261225, &d); let b = world(20261225, &d);
    assert_eq!(a.planet.sectors.len(), 1, "a single world sector"); assert!((24..=30).contains(&a.planet.provinces.len()));
    assert_eq!(a.colonies.len(), 1); assert_eq!(a.units.len(), d.start_colonists()); assert_eq!(a.units.values().filter(|u| u.is_colonist()).count(), d.start_colonists());
    let c = a.colonies.values().next().unwrap(); assert_eq!(c.owner, 1); assert_eq!(c.sector_id, 0); assert_eq!(a.planet.province(a.planet.capital_province_id).unwrap().owner, 1);
    let mut macros = BTreeSet::new(); let mut micros = BTreeSet::new();
    for u in a.units.values() {
        assert_eq!(u.sector_id, 0); assert!(!u.schedule.is_empty() && u.skills.len() >= 8);
        assert_ne!(u.cell, a.planet.start_cell, "colonists must not share the colony cell");
        assert_eq!(u.cell.chebyshev(a.planet.start_cell), 1, "starting colonists stand on adjacent cells");
        assert_eq!(a.planet.province_id_of_cell(u.cell), a.planet.capital_province_id);
        macros.insert(u.cell); micros.insert(unit_micro(u));
        let sc = a.planet.sectors[0].cell(u.cell.x, u.cell.y).unwrap(); assert!(sc.unit_ids.contains(&u.id), "macro cell must list its unit");
        assert!((0..3).contains(&u.mx) && (0..3).contains(&u.my));
        assert_eq!(u.render_pos, micro_world_pos(unit_micro(u)));
    }
    assert_eq!(macros.len(), d.start_colonists(), "starting colonists must be spread over different macro cells");
    assert_eq!(micros.len(), d.start_colonists(), "starting colonists must be spread over different micro cells");
    assert_eq!(a.state_hash(), b.state_hash());
    let mut x = a.clone(); let mut y = b.clone(); let h1 = tick_steps(&mut x, &d, 120); let h2 = tick_steps(&mut y, &d, 120); assert_eq!(h1, h2); assert_eq!(x.state_hash(), y.state_hash()); assert_eq!(x.tick, 120);
    let z = world(777, &d); assert_ne!(a.state_hash(), z.state_hash());
}

#[test]
fn astar_micro_occupancy_climb_and_adjacent_goal_fallback() {
    let mut sec = flat_sector(7, 7); let opts = PathOptions { max_climb: 1, climb_cost_penalty: 0.5, diagonal: true, occupancy_cost_penalty: 1.0, ..PathOptions::default() };
    let start = micro_of(Cell::new(0, 0), 1, 1);
    let mut occ = pathfinding::empty_occupancy(&sec);
    // 1) Direct micro path to macro (6,0): non-empty, ends on a micro cell of the goal macro.
    let direct = pathfinding::find_path_result(&sec, &occ, start, Cell::new(6, 0), &opts);
    assert!(direct.found && !direct.goal_adjusted, "direct={direct:?}");
    assert_eq!(macro_of_micro(direct.resolved_goal), Cell::new(6, 0));
    assert!(!direct.path.is_empty()); assert_eq!(direct.path.last(), Some(&direct.resolved_goal)); assert!(direct.cost > 0.0);
    assert!(direct.path.iter().all(|m| { let mc = macro_of_micro(*m); (0..7).contains(&mc.x) && (0..7).contains(&mc.y) }), "path must stay inside the world");
    // 2) Occupy the whole macro row (1,0)..(6,0): every micro cell of the goal macro is occupied.
    for x in 1..=6 { mark_macro(&sec, &mut occ, Cell::new(x, 0)); }
    let reach = pathfinding::reachable_cells(&sec, &occ, start, &opts);
    assert!(reach.iter().any(|m| macro_of_micro(*m) == Cell::new(6, 1)), "reachable list must include a micro cell of macro (6,1)");
    let detour = pathfinding::find_path_result(&sec, &occ, start, Cell::new(6, 0), &opts);
    assert!(detour.found, "detour not found: {detour:?} opts={opts:?}"); assert!(detour.goal_adjusted);
    assert!(macro_adjacent(Cell::new(6, 0), macro_of_micro(detour.resolved_goal)), "goal must resolve to a neighbouring macro");
    assert!(detour.path.iter().all(|m| { let mc = macro_of_micro(*m); mc.y != 0 || mc == Cell::new(0, 0) }), "detour entered a fully occupied macro row: {:?}", detour.path);
    assert_eq!(detour.path.last(), Some(&detour.resolved_goal)); assert!(detour.cost > 0.0);
    // 3) Partial micro occupancy: only (2,2) is free inside the goal macro -> the path must end exactly there.
    let mut occ2 = pathfinding::empty_occupancy(&sec);
    for my in 0..MICRO { for mx in 0..MICRO { if !(mx == 2 && my == 2) { mark_micro(&sec, &mut occ2, Cell::new(6, 0), mx, my); } } }
    let free_micro = micro_of(Cell::new(6, 0), 2, 2);
    let micro_detour = pathfinding::find_path_result(&sec, &occ2, start, Cell::new(6, 0), &opts);
    assert!(micro_detour.found && !micro_detour.goal_adjusted, "partial occupancy result: {micro_detour:?}");
    assert_eq!(micro_detour.resolved_goal, free_micro); assert_eq!(micro_detour.path.last(), Some(&free_micro));
    assert!(micro_detour.path.iter().all(|m| !(macro_of_micro(*m) == Cell::new(6, 0) && *m != free_micro)), "path entered an occupied micro cell of the goal macro");
    // 4) A building macro is blocked completely: the goal resolves to a free micro cell of an adjacent macro.
    let occ3 = pathfinding::empty_occupancy(&sec);
    { let c = sec.cell_mut(5, 5).unwrap(); c.occupant_id = 42; c.occupant_kind = "building".into(); }
    let adj = pathfinding::find_path_result(&sec, &occ3, start, Cell::new(5, 5), &opts);
    assert!(adj.found && adj.goal_adjusted, "building goal should resolve nearby: {adj:?}");
    assert_ne!(macro_of_micro(adj.resolved_goal), Cell::new(5, 5));
    assert!(macro_adjacent(Cell::new(5, 5), macro_of_micro(adj.resolved_goal)), "resolved macro {:?}", macro_of_micro(adj.resolved_goal));
    assert_eq!(adj.path.last(), Some(&adj.resolved_goal));
    // 5) Water/impassable goal resolves to a reachable neighbour on the same landmass.
    { let c = sec.cell_mut(0, 6).unwrap(); c.passable = false; c.terrain = "water".into(); }
    let water = pathfinding::find_path_result(&sec, &occ3, start, Cell::new(0, 6), &opts);
    assert!(water.found && water.goal_adjusted && macro_of_micro(water.resolved_goal) != Cell::new(0, 6), "water={water:?}");
    // 6) A ring of cliffs blocks completely.
    let mut wall = flat_sector(7, 7); for p in [Cell::new(1, 0), Cell::new(0, 1), Cell::new(1, 1)] { let c = wall.cell_mut(p.x, p.y).unwrap(); c.passable = false; c.terrain = "cliffs".into(); c.height = 5; }
    let occ_wall = pathfinding::empty_occupancy(&wall);
    let walled = pathfinding::find_path_result(&wall, &occ_wall, start, Cell::new(6, 6), &opts); assert!(!walled.found, "cliff ring must block: {walled:?}");
    // 7) Height delta greater than max_climb cannot be climbed.
    let mut mountain = flat_sector(4, 3); mountain.cell_mut(1, 1).unwrap().height = 5; let climb = PathOptions { max_climb: 1, diagonal: false, ..PathOptions::default() }; let occ_m = pathfinding::empty_occupancy(&mountain);
    let blocked = pathfinding::find_path_result(&mountain, &occ_m, micro_of(Cell::new(0, 0), 1, 1), Cell::new(2, 2), &climb);
    assert!(blocked.found); assert!(blocked.path.iter().all(|m| macro_of_micro(*m) != Cell::new(1, 1)), "path climbed the mountain: {:?}", blocked.path);
}

#[test]
fn forced_sleep_hysteresis_and_manual_move_pause() {
    let d = data(); let mut w = world(20261225, &d); let uid = *w.units.keys().next().unwrap();
    { let u = w.units.get_mut(&uid).unwrap(); all_work(u); u.priorities.insert("mining".into(), 4); u.satiety = 1.0; u.sleep_debt = 0.9; u.clear_orders(); }
    schedule::tick(&mut w, &d);
    { let u = &w.units[&uid]; assert_eq!(u.order_kind, ORDER_SLEEP); assert!(u.forced_sleep); assert!(!u.sleep_force_armed); }
    { let u = w.units.get_mut(&uid).unwrap(); u.sleep_debt = 0.6; }
    for _ in 0..6 { schedule::tick(&mut w, &d); let u = &w.units[&uid]; assert_eq!(u.order_kind, ORDER_SLEEP); assert!(u.forced_sleep); assert!(u.sleep_debt > 0.45); }
    { let u = w.units.get_mut(&uid).unwrap(); u.sleep_debt = 0.45; u.forced_sleep = true; u.order_kind = ORDER_SLEEP.into(); }
    schedule::tick(&mut w, &d); let u = w.units[&uid].clone(); assert!(!u.forced_sleep); assert_ne!(u.order_kind, ORDER_SLEEP); assert!(!u.order_kind.is_empty(), "released worker with mining priority should pick work");
    let _ = &mut w;
}

#[test]
fn manual_move_micro_path_waits_100_ticks_and_does_not_retrigger_sleep_at_same_debt() {
    let d = data(); let mut w = world(20261225, &d); let uid = *w.units.keys().next().unwrap();
    { let u = w.units.get_mut(&uid).unwrap(); all_work(u); u.priorities.insert("mining".into(), 4); u.sleep_debt = 0.9; u.satiety = 1.0; }
    step(&mut w, &d, 0.1); assert!(w.units[&uid].forced_sleep); assert_eq!(w.units[&uid].order_kind, ORDER_SLEEP);
    // Pick a reachable empty passable macro cell 2..4 cells away (A* must find a real micro path).
    let target = nearest_reachable(&w, uid, &d, |c| c.passable && c.resource.is_empty() && c.entry_blocked == false && c.occupant_kind != "building", 2, 4);
    let res = ex(&mut w, &d, json!({"type":"move","player":1,"unit_ids":[uid],"target_cell":[target.x,target.y]})); assert_eq!(res["ok"], true, "{res}");
    let u = &w.units[&uid]; assert_eq!(u.order_kind, ORDER_MOVE); assert!(!u.auto_order); assert!(!u.forced_sleep); assert!(!u.sleep_force_armed);
    assert!(u.is_moving() && !u.micro_path.is_empty(), "move order must install a micro path");
    assert!(u.micro_path.iter().all(|m| { let mc = macro_of_micro(*m); mc.x >= 0 && mc.y >= 0 && mc.x < 160 && mc.y < 120 }));
    let mut guard = 0; while (w.units[&uid].is_moving() || w.units[&uid].order_kind == ORDER_MOVE) && guard < 400 { step(&mut w, &d, 0.1); guard += 1; }
    assert!(guard < 400); let u = w.units[&uid].clone(); assert_eq!(u.cell, target); assert_eq!(u.order_kind, ORDER_NONE); assert!(u.auto_pause_ticks > 0); assert!(u.sleep_debt > 0.85); assert!(!u.forced_sleep);
    assert_eq!(u.render_pos, micro_world_pos(unit_micro(&u)), "standing unit render position equals its micro cell centre");
    for _ in 0..104 { step(&mut w, &d, 0.1); } let u = w.units[&uid].clone(); assert_eq!(u.auto_pause_ticks, 0); assert_ne!(u.order_kind, ORDER_SLEEP); assert!(!u.forced_sleep);
    assert!(u.sleep_debt > 0.85); assert!(!u.sleep_force_armed);
    // Falling to <=0.85 re-arms; a new rise above 0.85 forces sleep again.
    w.units.get_mut(&uid).unwrap().sleep_debt = 0.84; step(&mut w, &d, 0.1); w.units.get_mut(&uid).unwrap().sleep_debt = 0.9; w.units.get_mut(&uid).unwrap().clear_orders(); step(&mut w, &d, 0.1);
    let u = &w.units[&uid]; assert!(u.forced_sleep); assert_eq!(u.order_kind, ORDER_SLEEP);
}

#[test]
fn move_to_adjacent_macro_cell_actually_walks_a_micro_path() {
    // Regression for the old chebyshev<=1 shortcut: a move order to an adjacent macro cell must
    // install a micro path, walk it over several ticks and finish on the target macro cell.
    let d = data(); let mut w = world(20261225, &d); let uid = *w.units.keys().next().unwrap();
    let start = w.units[&uid].cell; let sec = w.planet.sectors[0].clone();
    let target = [Cell::new(1, 0), Cell::new(-1, 0), Cell::new(0, 1), Cell::new(0, -1), Cell::new(1, 1), Cell::new(-1, 1), Cell::new(1, -1), Cell::new(-1, -1)].into_iter()
        .map(|d0| start + d0).find(|p| sec.cell(p.x, p.y).map(|c| c.passable && c.unit_ids.is_empty() && c.occupant_kind != "building" && c.resource.is_empty()).unwrap_or(false)).expect("free adjacent macro cell");
    assert_eq!(target.chebyshev(start), 1);
    let res = ex(&mut w, &d, json!({"type":"move","player":1,"unit_ids":[uid],"target_cell":[target.x,target.y]})); assert_eq!(res["ok"], true, "{res}");
    let u = &w.units[&uid]; assert_eq!(u.order_kind, ORDER_MOVE); assert!(u.is_moving(), "adjacent move must install a micro path, not just an order"); assert!(!u.micro_path.is_empty());
    let start_render = u.render_pos;
    let mut guard = 0; while (w.units[&uid].is_moving() || w.units[&uid].order_kind == ORDER_MOVE) && guard < 200 { step(&mut w, &d, 0.1); guard += 1; }
    assert!(guard < 200); let u = w.units[&uid].clone(); assert_eq!(u.cell, target, "unit must arrive on the adjacent target cell"); assert_eq!(u.order_kind, ORDER_NONE); assert_eq!(macro_of_micro(unit_micro(&u)), target);
    assert_ne!(u.render_pos, start_render, "continuous render position must have changed");
    assert!((u.render_pos.0 - target.x as f64).abs() <= 0.34 + 1e-9 && (u.render_pos.1 - target.y as f64).abs() <= 0.34 + 1e-9, "render pos {:?} must lie inside target cell {target:?}", u.render_pos);
    let _ = guard;
}

#[test]
fn movement_over_ten_ticks_advances_along_micro_path_and_world_position() {
    // Explicit 10-tick movement check: the unit must consume micro steps and its continuous
    // render/world position must visibly change within ten 0.1 s ticks (1 second at 10 Hz).
    let d = data(); let mut w = world(20261225, &d); let uid = *w.units.keys().next().unwrap();
    { let u = w.units.get_mut(&uid).unwrap(); free_schedule(u); }
    let target = nearest_reachable(&w, uid, &d, |c| c.passable && c.resource.is_empty() && c.entry_blocked == false && c.occupant_kind != "building", 3, 6);
    let before = w.units[&uid].render_pos; let start_micro = unit_micro(&w.units[&uid]);
    let res = ex(&mut w, &d, json!({"type":"move","player":1,"unit_ids":[uid],"target_cell":[target.x,target.y]})); assert_eq!(res["ok"], true, "{res}");
    let path_len = w.units[&uid].micro_path.len(); assert!(path_len >= 9, "a target 3..6 macro cells away needs a multi-step micro path, got {path_len}");
    assert_eq!(w.units[&uid].render_pos, before, "the unit has not moved yet before the first tick");
    for _ in 0..10 { step(&mut w, &d, 0.1); }
    let u = w.units[&uid].clone();
    assert!(u.micro_path.len() < path_len, "unit must have consumed micro steps in 10 ticks (path {path_len} -> {})", u.micro_path.len());
    assert!(u.cell != macro_of_micro(start_micro) || unit_micro(&u) != start_micro, "unit must have changed micro or macro cell in 10 ticks");
    let moved = ((u.render_pos.0 - before.0).powi(2) + (u.render_pos.1 - before.1).powi(2)).sqrt();
    assert!(moved > 0.3, "continuous world position must visibly move within 10 ticks, moved only {moved} (before {before:?}, after {:?})", u.render_pos);
    assert!(u.is_moving() || u.cell == target, "after 10 ticks the unit is either still walking or already at the target; order {}", u.order_kind);
}

#[test]
fn editable_24_7_schedule_and_needs() {
    let d = data(); let mut w = world(20261225, &d); let uid = *w.units.keys().next().unwrap(); let cid = *w.colonies.keys().next().unwrap(); let ccell = w.colonies[&cid].cell;
    { let u = w.units.get_mut(&uid).unwrap(); all_work(u); u.priorities.insert("mining".into(), 4); u.satiety = 1.0; u.sleep_debt = 0.0; }
    for _ in 0..500 { step(&mut w, &d, 0.1); assert_ne!(w.units[&uid].order_kind, ORDER_SLEEP); }
    assert!(w.units[&uid].sleep_debt < 0.3);
    // Eating: satiety below threshold restores it from food stock and resumes the prior order.
    teleport(&mut w, uid, ccell); { let c = w.colonies.get_mut(&cid).unwrap(); c.stock.insert("food".into(), 5.0); } { let u = w.units.get_mut(&uid).unwrap(); u.order_kind.clear(); u.micro_path.clear(); u.satiety = 0.58; }
    needs::tick(&mut w, 0.1, &d); let u = w.units[&uid].clone(); assert!(u.satiety > 0.58, "satiety did not rise: {}", u.satiety); assert!((w.colonies[&cid].stock_of("food") - 4.75).abs() < 1e-6, "food cost should be 0.25: {}", w.colonies[&cid].stock_of("food")); assert_ne!(u.order_kind, ORDER_EAT);
    // Starvation damages health at S == 0 (0.5 hp/s).
    { let u = w.units.get_mut(&uid).unwrap(); u.satiety = 0.0; u.hp = 10.0; u.order_kind.clear(); u.micro_path.clear(); }
    needs::tick(&mut w, 1.0, &d); let hp = w.units[&uid].hp; assert!((hp - 9.5).abs() < 1e-6, "expected 9.5 hp after one second starving, got {hp}");
    assert!((colony::fertility_step(0.5, 0.02, 0.03, 10.0, 1.0) - (0.5 + 0.01 - 0.3)).abs() < 1e-9);
    let _ = ccell;
}

#[test]
fn production_chain_auto_equip_tech_gate_and_stock_cap() {
    let d = data(); let mut w = world(20261225, &d); let cid = *w.colonies.keys().next().unwrap(); let ccell = w.colonies[&cid].cell; let csid = w.colonies[&cid].sector_id; let uid = *w.units.keys().next().unwrap();
    assert_eq!(csid, 0);
    // Find a legal placement for a workshop near the colony.
    let mut spot = None; for r in 0i32..=4 { for dy in -r..=r { for dx in -r..=r { if dx.abs().max(dy.abs()) != r { continue; } let p = ccell + Cell::new(dx, dy); if placement_reason(&w, cid, "workshop", p, 0, true, 0, &d).is_empty() { spot = Some(p); break; } } if spot.is_some() { break; } } }
    let spot = spot.expect("legal workshop spot"); let bid = w.add_building(cid, "workshop", csid, spot, 0.0, 0, &d).unwrap(); { let b = w.buildings.get_mut(&bid).unwrap(); b.recipe_id = "planks".into(); b.complete = true; }
    // Worker must stand adjacent and have the crafting skill.
    let _tmp_cell = free_adjacent(&w, uid); teleport(&mut w, uid, _tmp_cell); let adj = w.planet.sector(w.units[&uid].sector_id).unwrap().cells.iter().find(|c| Cell::new(c.x, c.y).chebyshev(spot) <= 1 && c.passable && c.unit_ids.is_empty() && c.occupant_kind != "building").map(|c| Cell::new(c.x, c.y)).unwrap(); teleport(&mut w, uid, adj);
    { let c = w.colonies.get_mut(&cid).unwrap(); c.stock.insert("wood".into(), 100.0); } { let u = w.units.get_mut(&uid).unwrap(); u.skills.insert("crafting".into(), 5); u.clear_orders(); u.order_kind = ORDER_PRODUCE.into(); u.order_task_id = bid; u.order_cell = spot; u.auto_order = false; }
    for _ in 0..120 { production::tick_building(&mut w, bid, 0.1, &d); }
    let c = &w.colonies[&cid]; assert!(c.stock_of("planks") >= 2.0, "planks expected >=2, got {}", c.stock_of("planks")); assert!(c.stock_of("wood") < 100.0); assert!(w.buildings[&bid].storage.get("planks").copied().unwrap_or(0.0) > 0.0);
    // Farm chain (no inputs, scrap 0).
    let fspot = w.planet.sector(csid).unwrap().cells.iter().find(|c| { let p = Cell::new(c.x, c.y); c.passable && c.unit_ids.is_empty() && c.resource.is_empty() && c.occupant_id == 0 && p.chebyshev(ccell) <= 4 && placement_reason(&w, cid, "farm", p, 0, true, 0, &d).is_empty() }).map(|c| Cell::new(c.x, c.y)).expect("farm spot"); let fid = w.add_building(cid, "farm", csid, fspot, 0.0, 0, &d).unwrap(); { let b = w.buildings.get_mut(&fid).unwrap(); b.recipe_id = "grow_food".into(); b.complete = true; }
    let fadj = w.planet.sector(w.units[&uid].sector_id).unwrap().cells.iter().find(|c| Cell::new(c.x, c.y).chebyshev(fspot) == 1 && c.passable && c.unit_ids.is_empty() && c.occupant_kind != "building").map(|c| Cell::new(c.x, c.y)).unwrap(); teleport(&mut w, uid, fadj); { let u = w.units.get_mut(&uid).unwrap(); u.skills.insert("plants".into(), 2); u.clear_orders(); u.order_kind = ORDER_PRODUCE.into(); u.order_task_id = fid; u.order_cell = fspot; u.auto_order = false; }
    let before_food = w.colonies[&cid].stock_of("food"); for _ in 0..110 { production::tick_building(&mut w, fid, 0.1, &d); } let made = w.colonies[&cid].stock_of("food") - before_food; assert!(made >= 2.0, "farm should produce at least one batch: {made}");
    // Stock cap: bills stop a new batch when the player's stock is already full.
    w.colonies.get_mut(&cid).unwrap().stock.insert("food".into(), 60.0); w.buildings.get_mut(&fid).unwrap().recipe_progress = 0.0; production::tick_building(&mut w, fid, 0.1, &d); assert_eq!(w.buildings[&fid].idle_reason, "stock full"); assert!((w.colonies[&cid].stock_of("food") - 60.0).abs() < 1e-6);
    // Technology gate: smelter without metallurgy idles; after unlocking it consumes iron+coal and outputs ingots.
    let sspot = w.planet.sector(csid).unwrap().cells.iter().find(|c| { let p = Cell::new(c.x, c.y); c.passable && c.unit_ids.is_empty() && c.resource.is_empty() && c.occupant_id == 0 && p.chebyshev(ccell) <= 4 && placement_reason(&w, cid, "smelter", p, 0, true, 0, &d).is_empty() }).map(|c| Cell::new(c.x, c.y)).expect("smelter spot"); let sid = w.add_building(cid, "smelter", csid, sspot, 0.0, 0, &d).unwrap(); { let b = w.buildings.get_mut(&sid).unwrap(); b.recipe_id = "smelt_iron".into(); b.complete = true; } let sadj = w.planet.sector(w.units[&uid].sector_id).unwrap().cells.iter().find(|c| Cell::new(c.x, c.y).chebyshev(sspot) == 1 && c.passable && c.unit_ids.is_empty() && c.occupant_kind != "building").map(|c| Cell::new(c.x, c.y)).unwrap(); teleport(&mut w, uid, sadj); { let u = w.units.get_mut(&uid).unwrap(); u.clear_orders(); u.order_kind = ORDER_PRODUCE.into(); u.order_task_id = sid; u.order_cell = sspot; } { let c = w.colonies.get_mut(&cid).unwrap(); c.stock.insert("iron".into(), 10.0); c.stock.insert("coal".into(), 5.0); c.stock.insert("iron_ingot".into(), 0.0); }
    production::tick_building(&mut w, sid, 0.1, &d); assert_eq!(w.buildings[&sid].idle_reason, "tech required"); assert_eq!(w.colonies[&cid].stock_of("iron_ingot"), 0.0);
    w.unlock_tech(1, "metallurgy"); for _ in 0..70 { production::tick_building(&mut w, sid, 0.1, &d); } assert!(w.colonies[&cid].stock_of("iron_ingot") >= 2.0, "smelter output after tech unlock: {}", w.colonies[&cid].stock_of("iron_ingot")); assert!(w.colonies[&cid].stock_of("iron") < 10.0); assert!(w.colonies[&cid].stock_of("coal") < 5.0);
    // Auto-equip: give a completed tailor recipe producing leather gloves.
    let tspot = w.planet.sector(csid).unwrap().cells.iter().find(|c| { let p = Cell::new(c.x, c.y); c.passable && c.unit_ids.is_empty() && c.resource.is_empty() && c.occupant_id == 0 && p.chebyshev(ccell) <= 4 && placement_reason(&w, cid, "tailor", p, 0, true, 0, &d).is_empty() }).map(|c| Cell::new(c.x, c.y)).expect("tailor spot"); let tid = w.add_building(cid, "tailor", csid, tspot, 0.0, 0, &d).unwrap(); { let b = w.buildings.get_mut(&tid).unwrap(); b.recipe_id = "sew_leather_gloves".into(); b.complete = true; } let tadj = w.planet.sector(w.units[&uid].sector_id).unwrap().cells.iter().find(|c| Cell::new(c.x, c.y).chebyshev(tspot) == 1 && c.passable && c.unit_ids.is_empty() && c.occupant_kind != "building").map(|c| Cell::new(c.x, c.y)).unwrap(); teleport(&mut w, uid, tadj); { let u = w.units.get_mut(&uid).unwrap(); u.clear_orders(); u.order_kind = ORDER_PRODUCE.into(); u.order_task_id = tid; u.order_cell = tspot; u.equipment.insert("tool".into(), String::new()); u.skills.insert("crafting".into(), 5); } { let c = w.colonies.get_mut(&cid).unwrap(); c.stock.insert("leather".into(), 10.0); }
    w.unlock_tech(1, "hunting"); w.unlock_tech(1, "tailoring");
    for _ in 0..120 { production::tick_building(&mut w, tid, 0.1, &d); } assert_eq!(w.units[&uid].equipment.get("tool").map(String::as_str), Some("leather_gloves"), "tailor should auto-equip gloves into an empty tool slot (idle: {}, gloves stock: {})", w.buildings[&tid].idle_reason, w.colonies[&cid].stock_of("leather_gloves"));
}

#[test]
fn squads_combat_and_world_travel_work() {
    let d = data(); let mut w = world(20261225, &d); let ids: Vec<u32> = w.units.keys().copied().take(3).collect(); let (a, b, c) = (ids[0], ids[1], ids[2]);
    // Put an enemy next to the first colonist and make it fragile.
    let first_adj = free_adjacent(&w, a); teleport(&mut w, a, first_adj); let adj = free_adjacent(&w, a); teleport(&mut w, b, adj); { let e = w.units.get_mut(&b).unwrap(); e.owner = 2; e.hp = 10.0; e.max_hp = 10.0; e.satiety = 1.0; }
    let formed = ex(&mut w, &d, json!({"type":"form_squad","player":1,"unit_ids":[a,c]})); assert_eq!(formed["ok"], true, "{formed}"); let squad_id = formed["squad_id"].as_u64().unwrap() as u32; assert_eq!(w.squads[&squad_id].member_ids.len(), 2);
    let hit = ex(&mut w, &d, json!({"type":"squad_attack","player":1,"unit_ids":[a,c],"params":{"squad_id":squad_id,"target_unit_id":b}})); assert_eq!(hit["ok"], true, "{hit}"); assert_eq!(w.units[&a].order_kind, ORDER_ATTACK);
    let mut guard = 0; while w.units.contains_key(&b) && guard < 300 { step(&mut w, &d, 0.1); guard += 1; }
    assert!(!w.units.contains_key(&b), "enemy should die from repeated melee rounds; hp {:?}, guard {guard}", w.units.get(&b).map(|u| u.hp)); assert!(!w.units[&a].in_combat); assert!(w.squads.contains_key(&squad_id));
    // Travel in the single world: the first colonist walks to a far target cell (sector 0).
    let mut t = world(20261225, &d); let uid = *t.units.keys().next().unwrap();
    { let u = t.units.get_mut(&uid).unwrap(); free_schedule(u); }
    let target = nearest_reachable(&t, uid, &d, |c| c.passable && c.resource.is_empty() && c.entry_blocked == false && c.occupant_kind != "building", 6, 10);
    let res = ex(&mut t, &d, json!({"type":"travel","player":1,"unit_ids":[uid],"params":{"sector_id":0,"target_cell":[target.x,target.y]}})); assert_eq!(res["ok"], true, "{res}");
    assert_eq!(t.units[&uid].order_kind, ORDER_TRAVEL);
    let mut guard = 0; while guard < 3000 { let u = &t.units[&uid]; if u.cell == target && !u.is_moving() && u.order_kind != ORDER_TRAVEL { break; } step(&mut t, &d, 0.1); guard += 1; }
    let u = &t.units[&uid]; assert_eq!(u.cell, target, "travel did not reach target {target:?} in {guard} ticks; cell {:?} order {}", u.cell, u.order_kind); assert_eq!(u.order_kind, ORDER_NONE); assert_eq!(macro_of_micro(unit_micro(u)), target); assert!(u.micro_path.is_empty());
    // A travel to a non-existent sector is rejected; a one-world `start_travel` also works.
    let bad = ex(&mut t, &d, json!({"type":"travel","player":1,"unit_ids":[uid],"params":{"sector_id":3}})); assert_eq!(bad["ok"], false);
    let mut t2 = world(20261225, &d); let uid2 = *t2.units.keys().next().unwrap();
    { let u = t2.units.get_mut(&uid2).unwrap(); free_schedule(u); }
    let tgt2 = nearest_reachable(&t2, uid2, &d, |c| c.passable && c.resource.is_empty() && c.entry_blocked == false && c.occupant_kind != "building", 5, 8);
    movement::start_travel(&mut t2, uid2, 0, tgt2, &d).expect("world travel should start");
    let mut g2 = 0; while t2.units[&uid2].cell != tgt2 && g2 < 2000 { step(&mut t2, &d, 0.1); g2 += 1; }
    assert_eq!(t2.units[&uid2].cell, tgt2, "start_travel did not reach {tgt2:?} in {g2} ticks");
}

#[test]
fn resource_regeneration_is_periodic_and_probabilistic() {
    let d = data(); let mut w = world(20261225, &d); let cycle = d.regen_cycle_ticks();
    let cell = w.planet.sectors[0].cells.iter().find(|c| c.resource == "berries" && c.amount > 0.0).map(|c| Cell::new(c.x, c.y)).expect("a berry bush");
    if let Some(c) = w.planet.sector_mut(0).unwrap().cell_mut(cell.x, cell.y) { c.amount = 0.0; }
    for _ in 0..cycle - 1 { step(&mut w, &d, 0.1); } assert_eq!(w.planet.sector(0).unwrap().cell(cell.x, cell.y).unwrap().amount, 0.0);
    step(&mut w, &d, 0.1); // cycle tick may regrow with p = p_base * weight
    let _ = world(1, &d); // smoke: another seed constructs cleanly
    assert!(dark_colony_core::systems::regen::regen_probability(0.2, 1.0, 0.0, 12.0) > 0.0); assert_eq!(dark_colony_core::systems::regen::regen_probability(0.2, 1.0, 12.0, 12.0), 0.0); assert_eq!(dark_colony_core::systems::regen::regen_probability(10.0, 4.0, 0.0, 1.0), 1.0);
}

#[test]
fn command_driven_warehouse_construction_and_physical_wood_gathering() {
    let d = data(); let mut w = world(20261225, &d); let cid = *w.colonies.keys().next().unwrap(); let ccell = w.colonies[&cid].cell; let csid = w.colonies[&cid].sector_id; let uid = *w.units.keys().next().unwrap();
    assert_eq!(csid, 0);
    let mut spot = None; for r in 0i32..=4 { for dy in -r..=r { for dx in -r..=r { if dx.abs().max(dy.abs()) != r { continue; } let p = ccell + Cell::new(dx, dy); if placement_reason(&w, cid, "warehouse", p, 0, true, 0, &d).is_empty() { spot = Some(p); break; } } if spot.is_some() { break; } } }
    let spot = spot.expect("legal warehouse spot"); let res = ex(&mut w, &d, json!({"type":"build","player":1,"unit_ids":[uid],"target_cell":[spot.x,spot.y],"params":{"colony_id":cid,"type_id":"warehouse","rotation_step":0}})); assert_eq!(res["ok"], true, "{res}"); let bid = res["building_id"].as_u64().unwrap() as u32; let task = res["task_id"].as_u64().unwrap() as u32;
    assert_eq!(w.units[&uid].order_kind, ORDER_BUILD); assert_eq!(w.units[&uid].order_task_id, task); assert_eq!(w.buildings[&bid].complete, false);
    let mut guard = 0; while !w.buildings[&bid].complete && guard < 500 { step(&mut w, &d, 0.1); guard += 1; }
    assert!(w.buildings[&bid].complete, "warehouse not completed in {guard} ticks; task work {:?} workers {:?}", w.work_tasks.get(&task).map(|t| (t.work_done, t.work_required)).unwrap_or((0.0, 0.0)), w.units[&uid].order_kind);
    assert_eq!(w.colonies[&cid].cell, spot, "first warehouse should become the colony anchor"); assert!(!w.work_tasks.contains_key(&task)); assert_eq!(w.units[&uid].order_kind, ORDER_NONE);
    // Issue a manual GATHER on a reachable wood cell and let chop + haul deliver physical wood to the colony stock.
    let before = w.player_stock_of(1, "wood");
    let tree = nearest_reachable(&w, uid, &d, |c| c.passable && c.resource == "wood" && c.amount >= 1.0 && c.occupant_kind != "building", 0, 10);
    let res = ex(&mut w, &d, json!({"type":"gather","player":1,"unit_ids":[uid],"target_cell":[tree.x,tree.y]})); assert_eq!(res["ok"], true, "{res}"); assert_eq!(w.units[&uid].order_kind, ORDER_GATHER);
    let mut guard = 0; while w.player_stock_of(1, "wood") <= before + 1e-6 && guard < 1600 { step(&mut w, &d, 0.1); guard += 1; }
    assert!(w.player_stock_of(1, "wood") > before, "wood should be chopped, carried and delivered within {guard} ticks; unit cell {:?} order {} carry {} {} chop {:.3} stock {}", w.units[&uid].cell, w.units[&uid].order_kind, w.units[&uid].carry_amount, w.units[&uid].carry_type, w.units[&uid].chop_progress, w.player_stock_of(1, "wood"));
}
