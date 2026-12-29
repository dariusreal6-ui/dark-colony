//! Gather -> physical carry -> storage delivery / hold-with-cargo / drop-on-new-order.
//! Uses the generated world for real terrain/pathfinding, but every scenario is small and
//! deterministic: one unit, one deposit, and at most one warehouse.
use dark_colony_core::commands::{self, Command};
use dark_colony_core::data::GameData;
use dark_colony_core::world::*;
use dark_colony_core::step;
use serde_json::json;
use std::path::PathBuf;

fn data() -> GameData { GameData::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")).unwrap() }
fn world(seed: u64, d: &GameData) -> WorldState { WorldState::new(seed, d) }
fn cmd(value: serde_json::Value) -> Command { Command::from_value(&value).unwrap() }
fn ex(world: &mut WorldState, d: &GameData, value: serde_json::Value) -> serde_json::Value { commands::execute(world, d, &cmd(value)) }

fn free_schedule(u: &mut Unit) { let v = vec!["free".to_string(); 24]; u.schedule.insert("weekday".into(), v.clone()); u.schedule.insert("weekend".into(), v); u.weekly_schedule.clear(); }

/// Put every colonist into a clean, idle, free-schedule state (so neighbouring auto workers do
/// not wander into the scenario) and give the tested unit fast mining/planting skills.
fn prepare_unit(w: &mut WorldState, uid: u32) {
    let ids: Vec<u32> = w.units.keys().copied().collect();
    for id in ids {
        let u = w.units.get_mut(&id).unwrap();
        u.clear_orders();
        u.manual_disarm_sleep();
        u.satiety = 1.0;
        u.sleep_debt = 0.0;
        u.auto_pause_ticks = 0;
        free_schedule(u);
    }
    let u = w.units.get_mut(&uid).unwrap();
    u.skills.insert("mining".into(), 5);
    u.skills.insert("plants".into(), 5);
}

/// Move a unit between macro cells, keeping macro occupancy, micro slot and render position valid.
fn teleport(world: &mut WorldState, uid: u32, to: Cell) {
    let u = world.units.get(&uid).cloned().unwrap(); let old = u.cell;
    if old != to {
        if let Some(s) = world.planet.sector_mut(u.sector_id) { if let Some(c) = s.cell_mut(old.x, old.y) { c.remove_unit(uid); } if let Some(c) = s.cell_mut(to.x, to.y) { c.add_unit(uid, 10); } }
        if let Some(mu) = world.units.get_mut(&uid) { mu.cell = to; mu.mx = 1; mu.my = 1; mu.micro_path.clear(); mu.move_progress = 0.0; mu.blocked_ticks = 0; mu.render_pos = micro_world_pos(micro_of(to, 1, 1)); }
    }
}

fn resource_candidates(w: &WorldState, res: &str, near: Cell, max_d: i32) -> Vec<Cell> {
    let Some(sec) = w.planet.sector(0) else { return Vec::new(); };
    let mut out: Vec<Cell> = sec.cells.iter().filter(|c| c.passable && c.resource == res && c.amount >= 1.0 && c.occupant_kind != "building" && c.unit_ids.is_empty())
        .map(|c| Cell::new(c.x, c.y)).filter(|p| p.chebyshev(near) <= max_d).collect();
    out.sort_by_key(|p| (p.chebyshev(near), p.y, p.x));
    out
}

/// A legal building spot within the colony radius, at least `min_dist` from `from`.
fn building_spot(w: &WorldState, d: &GameData, cid: u32, type_id: &str, check_buildable: bool, from: Cell, min_dist: i32) -> Option<Cell> {
    let ccell = w.colonies.get(&cid)?.cell;
    for r in 0i32..=4 {
        for dy in -r..=r { for dx in -r..=r {
            if dx.abs().max(dy.abs()) != r { continue; }
            let p = ccell + Cell::new(dx, dy);
            if p.chebyshev(from) < min_dist { continue; }
            if placement_reason(w, cid, type_id, p, 0, check_buildable, 0, d).is_empty() { return Some(p); }
        } }
    }
    None
}

/// A legal completed-warehouse spot within the colony radius, at least `min_dist` from `from`.
fn warehouse_spot(w: &WorldState, d: &GameData, cid: u32, from: Cell, min_dist: i32) -> Option<Cell> {
    building_spot(w, d, cid, "warehouse", true, from, min_dist)
}

/// Free passable empty macro cells (no resource/building/unit/colony), nearest first.
fn empty_cells(w: &WorldState, near: Cell, max_d: i32) -> Vec<Cell> {
    let Some(sec) = w.planet.sector(0) else { return Vec::new(); };
    let mut out: Vec<Cell> = sec.cells.iter().filter(|c| {
        let p = Cell::new(c.x, c.y);
        c.passable && c.resource.is_empty() && c.occupant_id == 0 && c.occupant_kind.is_empty() && c.unit_ids.is_empty() && c.entry_blocked == false
            && !w.colonies.values().any(|col| col.cell == p) && p.chebyshev(near) <= max_d
    }).map(|c| Cell::new(c.x, c.y)).collect();
    out.sort_by_key(|p| (p.chebyshev(near), p.y, p.x));
    out
}

fn neighbour(w: &WorldState, p: Cell) -> Option<Cell> {
    for dy in -1i32..=1 { for dx in -1i32..=1 {
        if dx == 0 && dy == 0 { continue; }
        let q = p + Cell::new(dx, dy);
        if empty_cells(w, p, 1).contains(&q) { return Some(q); }
    } }
    None
}

fn run_gather_hold(w: &mut WorldState, d: &GameData, uid: u32, res: &str, max_ticks: u32) -> (Cell, f64, i32, f64) {
    let start = w.units.get(&uid).unwrap().cell;
    let spot = resource_candidates(w, res, start, 14).into_iter().next().unwrap_or_else(|| panic!("no {res} near the start"));
    let cell_before = w.planet.sector(0).unwrap().cell(spot.x, spot.y).unwrap().amount;
    let stock_before = w.player_stock_of(1, res);
    teleport(w, uid, spot);
    let r = ex(w, d, json!({"type":"gather","player":1,"unit_ids":[uid],"target_cell":[spot.x,spot.y]}));
    assert_eq!(r["ok"], true, "gather {res}: {r}");
    let mut guard = 0;
    while guard < max_ticks {
        step(w, d, 0.1); guard += 1;
        assert!((w.player_stock_of(1, res) - stock_before).abs() < 1e-9, "tick {guard}: {res} was credited to stock without a storage building");
        let u = &w.units[&uid];
        if u.order_kind == ORDER_HOLD && u.carry_amount > 0 { break; }
    }
    (spot, cell_before, guard as i32, stock_before)
}

#[test]
fn no_storage_gather_fills_carry_and_holds_without_moving() {
    let d = data(); let mut w = world(20261225, &d);
    assert!(w.buildings.is_empty(), "the fresh start has no completed storage");
    let cid = *w.colonies.keys().next().unwrap(); let uid = *w.units.keys().next().unwrap();
    let _ = cid;
    prepare_unit(&mut w, uid);
    let (spot, cell_before, ticks, stock_before) = run_gather_hold(&mut w, &d, uid, "stone", 400);
    let u = w.units[&uid].clone();
    assert!(u.carry_amount > 0, "stone should be in hand after {ticks} ticks (order {}, chop {})", u.order_kind, u.chop_progress);
    assert!(u.carry_amount <= u.carry_capacity);
    assert_eq!(u.carry_type, "stone");
    assert_eq!(u.order_kind, ORDER_HOLD, "a colonist without a warehouse waits with the cargo");
    assert!(!u.is_moving(), "the waiting colonist must stand still");
    assert_eq!(u.cell, spot, "the colonist must not teleport away from the deposit");
    assert_eq!(w.player_stock_of(1, "stone"), stock_before, "no storage -> colony stock must not grow");
    let cell_after = w.planet.sector(0).unwrap().cell(spot.x, spot.y).unwrap().amount;
    assert!((cell_before - cell_after - u.carry_amount as f64).abs() < 1e-6, "the deposit lost exactly the carried amount: before {cell_before}, after {cell_after}, carry {}", u.carry_amount);
    // Waiting more ticks must not silently deliver or drop the cargo.
    let cargo = u.carry_amount;
    for _ in 0..30 { step(&mut w, &d, 0.1); }
    let u = w.units[&uid].clone();
    assert_eq!(u.order_kind, ORDER_HOLD);
    assert_eq!(u.carry_amount, cargo, "waiting with cargo must not change the stack");
    assert!(u.carry_amount > 0 && !u.is_moving());
    assert_eq!(w.player_stock_of(1, "stone"), stock_before);
}

#[test]
fn non_wood_resource_is_carried_not_credited_instantly() {
    // Old gather_direct credited stone/clay to colony stock on the very first tick. Now clay must
    // enter carry like wood/berries: stock stays flat while the colonist digs and then hauls.
    let d = data(); let mut w = world(20261225, &d);
    let uid = *w.units.keys().next().unwrap();
    prepare_unit(&mut w, uid);
    let start = w.units[&uid].cell;
    let spot = resource_candidates(&w, "clay", start, 14).into_iter().next().expect("clay near the start");
    let stock_before = w.player_stock_of(1, "clay");
    teleport(&mut w, uid, spot);
    let r = ex(&mut w, &d, json!({"type":"gather","player":1,"unit_ids":[uid],"target_cell":[spot.x,spot.y]}));
    assert_eq!(r["ok"], true, "{r}");
    step(&mut w, &d, 0.1);
    assert_eq!(w.player_stock_of(1, "clay"), stock_before, "clay must not be credited on the first gather tick");
    assert_eq!(w.units[&uid].order_kind, ORDER_GATHER);
    let mut guard = 0;
    while w.units[&uid].carry_amount == 0 && guard < 200 { step(&mut w, &d, 0.1); guard += 1; }
    let u = w.units[&uid].clone();
    assert!(u.carry_amount > 0, "clay should accumulate in carry within {guard} ticks (chop {})", u.chop_progress);
    assert_eq!(u.carry_type, "clay");
    assert_eq!(w.player_stock_of(1, "clay"), stock_before, "clay in hand is not stock");
}

#[test]
fn warehouse_delivery_happens_only_after_arrival() {
    let d = data(); let mut w = world(20261225, &d);
    let cid = *w.colonies.keys().next().unwrap(); let uid = *w.units.keys().next().unwrap();
    prepare_unit(&mut w, uid);
    let start = w.units[&uid].cell;
    // Pick a clay deposit and a legal warehouse spot at least 2 macro cells away from it, so the
    // colonist has to actually walk before any stock is credited.
    let mut chosen: Option<(Cell, Cell)> = None;
    for rc in resource_candidates(&w, "clay", start, 14) {
        if let Some(ws) = warehouse_spot(&w, &d, cid, rc, 2) { chosen = Some((rc, ws)); break; }
    }
    let (rc, ws) = chosen.expect("a clay deposit with a warehouse spot at distance >= 2");
    let bid = w.add_building(cid, "warehouse", w.colonies[&cid].sector_id, ws, 0.0, 0, &d).unwrap();
    assert!(w.buildings[&bid].complete && w.buildings[&bid].storage_slots > 0);
    teleport(&mut w, uid, rc);
    let stock_before = w.player_stock_of(1, "clay");
    let r = ex(&mut w, &d, json!({"type":"gather","player":1,"unit_ids":[uid],"target_cell":[rc.x,rc.y]}));
    assert_eq!(r["ok"], true, "{r}");
    let mut guard = 0; let mut saw_cargo = false; let mut saw_moving_to_storage = false; let mut cargo_before_delivery = 0;
    let mut delivered_tick = None;
    while guard < 1600 {
        step(&mut w, &d, 0.1); guard += 1;
        let u = w.units[&uid].clone();
        let stock = w.player_stock_of(1, "clay");
        if stock > stock_before + 1e-6 {
            // Delivery is only allowed while standing next to the warehouse, with the hands emptied.
            assert!(u.cell.chebyshev(ws) <= 1, "stock grew at tick {guard} while the unit was at {:?}, far from warehouse {:?}", u.cell, ws);
            assert_eq!(u.carry_amount, 0, "delivered cargo must leave the hands");
            assert!(saw_cargo, "stock grew before any resource was carried");
            delivered_tick = Some(guard);
            break;
        }
        assert!(!u.is_moving() || u.cell.chebyshev(ws) >= 1, "moving away from the warehouse while stock is unchanged is fine");
        if u.carry_amount > 0 { saw_cargo = true; cargo_before_delivery = u.carry_amount; }
        if u.is_moving() && u.order_kind == ORDER_HAUL { saw_moving_to_storage = true; }
    }
    let tick = delivered_tick.expect("warehouse should receive the clay within the time limit");
    assert!(saw_cargo, "clay should have been picked up before delivery (tick {tick})");
    assert!(cargo_before_delivery > 0);
    assert!(saw_moving_to_storage, "the colonist should physically walk to the warehouse");
    assert!((w.player_stock_of(1, "clay") - stock_before - cargo_before_delivery as f64).abs() < 1e-6,
        "exactly the carried amount arrives at once: before {stock_before}, delivered {cargo_before_delivery}, now {}", w.player_stock_of(1, "clay"));
    assert_eq!(w.units[&uid].carry_amount, 0);
    // Only the colony stock receives the cargo; the warehouse storage mirror must not double-count
    // it because production.rs already sums building storage + colony stock.
    assert_eq!(w.buildings[&bid].storage.get("clay").copied().unwrap_or(0.0), 0.0, "delivery must not be written to both colony stock and building storage");
}

#[test]
fn berries_are_carried_to_forage_haul_and_delivered() {
    let d = data(); let mut w = world(20261225, &d);
    let cid = *w.colonies.keys().next().unwrap(); let uid = *w.units.keys().next().unwrap();
    prepare_unit(&mut w, uid);
    let start = w.units[&uid].cell;
    let mut chosen: Option<(Cell, Cell)> = None;
    for rc in resource_candidates(&w, "berries", start, 14) {
        if let Some(ws) = warehouse_spot(&w, &d, cid, rc, 2) { chosen = Some((rc, ws)); break; }
    }
    let (rc, ws) = chosen.expect("a berry bush with a warehouse spot at distance >= 2");
    let _bid = w.add_building(cid, "warehouse", w.colonies[&cid].sector_id, ws, 0.0, 0, &d).unwrap();
    teleport(&mut w, uid, rc);
    let stock_before = w.player_stock_of(1, "berries");
    let cell_before = w.planet.sector(0).unwrap().cell(rc.x, rc.y).unwrap().amount;
    let r = ex(&mut w, &d, json!({"type":"gather","player":1,"unit_ids":[uid],"target_cell":[rc.x,rc.y]}));
    assert_eq!(r["ok"], true, "{r}");
    let mut guard = 0; let mut saw_forage_haul = false; let mut saw_cargo = false;
    while guard < 1600 {
        step(&mut w, &d, 0.1); guard += 1;
        let u = w.units[&uid].clone();
        if u.order_kind == ORDER_FORAGE_HAUL { saw_forage_haul = true; }
        if u.carry_amount > 0 && u.carry_type == "berries" { saw_cargo = true; }
        if w.player_stock_of(1, "berries") > stock_before + 1e-6 {
            assert!(u.cell.chebyshev(ws) <= 1, "berries credited away from the warehouse");
            break;
        }
        assert_eq!(w.player_stock_of(1, "berries"), stock_before, "berries must not be credited before arrival (tick {guard})");
    }
    assert!(saw_cargo, "berries should be in carry during the haul");
    assert!(saw_forage_haul, "berries keep the ORDER_FORAGE_HAUL travel kind");
    assert!(w.player_stock_of(1, "berries") > stock_before + 1e-6, "berries should reach the colony stock after arrival");
    let cell_after = w.planet.sector(0).unwrap().cell(rc.x, rc.y).unwrap().amount;
    assert!(cell_after <= cell_before, "berries come from the bush, not from thin air");
}

#[test]
fn new_move_order_drops_carried_resource_on_the_unit_cell() {
    let d = data(); let mut w = world(20261225, &d);
    let uid = *w.units.keys().next().unwrap();
    prepare_unit(&mut w, uid);
    // Gather stone until the no-storage hold state, then issue a manual move.
    let (spot, cell_before, _ticks, _stock_before) = run_gather_hold(&mut w, &d, uid, "stone", 400);
    let held = w.units[&uid].clone();
    assert_eq!(held.order_kind, ORDER_HOLD);
    assert!(held.carry_amount > 0);
    let held_cell_amount = w.planet.sector(0).unwrap().cell(spot.x, spot.y).unwrap().amount;
    let target = neighbour(&w, spot).expect("a free neighbour to move to");
    let r = ex(&mut w, &d, json!({"type":"move","player":1,"unit_ids":[uid],"target_cell":[target.x,target.y]}));
    assert_eq!(r["ok"], true, "{r}");
    let u = w.units[&uid].clone();
    assert_eq!(u.carry_amount, 0, "a new manual order clears the hands");
    assert!(u.carry_type.is_empty());
    assert_eq!(u.order_kind, ORDER_MOVE);
    assert_eq!(u.order_cell, target);
    let cell = w.planet.sector(0).unwrap().cell(spot.x, spot.y).unwrap();
    assert_eq!(cell.resource, "stone", "the dropped resource is placed on the unit's cell");
    assert!((cell.amount - (held_cell_amount + held.carry_amount as f64)).abs() < 1e-6,
        "the whole stack is added back to the deposit: had {held_cell_amount}, dropped {}, now {}", held.carry_amount, cell.amount);
    assert!((cell_before - cell.amount).abs() < 1e-6, "stone is back where it was mined");
    // The new order really executes: the loaded unit walks away, and nothing was credited.
    let start_cell = u.cell;
    let mut guard = 0;
    while w.units[&uid].cell == start_cell && guard < 80 { step(&mut w, &d, 0.1); guard += 1; }
    assert_ne!(w.units[&uid].cell, start_cell, "the move order should still be carried out after dropping the cargo");
    assert_eq!(w.player_stock_of(1, "stone"), 0.0);
}

#[test]
fn new_move_order_drops_carried_resource_on_an_empty_cell() {
    let d = data(); let mut w = world(20261225, &d);
    let uid = *w.units.keys().next().unwrap();
    prepare_unit(&mut w, uid);
    let start = w.units[&uid].cell;
    let cells = empty_cells(&w, start, 10);
    let (p, q) = cells.iter().find_map(|p| neighbour(&w, *p).map(|q| (*p, q))).expect("two adjacent empty cells");
    teleport(&mut w, uid, p);
    {
        let u = w.units.get_mut(&uid).unwrap();
        u.carry_type = "wood".into(); u.carry_amount = 3;
        u.order_kind = ORDER_HOLD.into(); u.order_cell = p;
    }
    let r = ex(&mut w, &d, json!({"type":"move","player":1,"unit_ids":[uid],"target_cell":[q.x,q.y]}));
    assert_eq!(r["ok"], true, "{r}");
    let u = w.units[&uid].clone();
    assert_eq!(u.carry_amount, 0);
    assert!(u.carry_type.is_empty());
    assert_eq!(u.order_kind, ORDER_MOVE);
    let cell = w.planet.sector(0).unwrap().cell(p.x, p.y).unwrap();
    assert_eq!(cell.resource, "wood", "drops on an empty cell must create the resource there");
    assert!((cell.amount - 3.0).abs() < 1e-9);
    assert!(cell.max_amount >= cell.amount, "the dropped stack must not be clamped away by max_amount");
}

#[test]
fn incomplete_and_zero_storage_buildings_are_not_storage() {
    let d = data(); let mut w = world(20261225, &d);
    let cid = *w.colonies.keys().next().unwrap(); let uid = *w.units.keys().next().unwrap();
    prepare_unit(&mut w, uid);
    let start = w.units[&uid].cell;
    let rc = resource_candidates(&w, "stone", start, 14).into_iter().next().expect("stone near the start");
    let sid = w.colonies[&cid].sector_id;
    // A warehouse that is still under construction must not accept deliveries.
    let ws = warehouse_spot(&w, &d, cid, rc, 2).expect("warehouse spot at distance >= 2");
    let building = w.add_building(cid, "warehouse", sid, ws, 10.0, 0, &d).unwrap();
    assert!(!w.buildings[&building].complete && w.buildings[&building].storage_slots > 0);
    // A completed house has `storage_slots == 0` and is not storage either.
    let hs = building_spot(&w, &d, cid, "house", false, rc, 2).expect("house spot at distance >= 2");
    let house = w.add_building(cid, "house", sid, hs, 0.0, 0, &d).unwrap();
    assert!(w.buildings[&house].complete && w.buildings[&house].storage_slots == 0);
    teleport(&mut w, uid, rc);
    let stock_before = w.player_stock_of(1, "stone");
    let r = ex(&mut w, &d, json!({"type":"gather","player":1,"unit_ids":[uid],"target_cell":[rc.x,rc.y]}));
    assert_eq!(r["ok"], true, "{r}");
    let mut guard = 0;
    while guard < 400 {
        step(&mut w, &d, 0.1); guard += 1;
        assert_eq!(w.player_stock_of(1, "stone"), stock_before, "neither an incomplete warehouse nor a house is a storage");
        let u = &w.units[&uid];
        if u.order_kind == ORDER_HOLD && u.carry_amount > 0 { break; }
    }
    let u = w.units[&uid].clone();
    assert!(u.carry_amount > 0 && u.order_kind == ORDER_HOLD, "cargo must still be held after {guard} ticks (order {}, carry {})", u.order_kind, u.carry_amount);
    assert_eq!(w.player_stock_of(1, "stone"), stock_before);
    assert!(w.buildings[&building].storage.is_empty());
    assert!(w.buildings[&house].storage.is_empty());
}

#[test]
fn new_gather_order_also_drops_carry() {
    let d = data(); let mut w = world(20261225, &d);
    let uid = *w.units.keys().next().unwrap();
    prepare_unit(&mut w, uid);
    let start = w.units[&uid].cell;
    // A unit holding cargo while idle gets a new gather order on a *different* resource.
    let cells = empty_cells(&w, start, 10);
    let (p, _) = cells.iter().find_map(|p| neighbour(&w, *p).map(|q| (*p, q))).expect("two adjacent empty cells");
    teleport(&mut w, uid, p);
    { let u = w.units.get_mut(&uid).unwrap(); u.carry_type = "wood".into(); u.carry_amount = 2; u.order_kind = ORDER_HOLD.into(); u.order_cell = p; }
    let clay = resource_candidates(&w, "clay", start, 14).into_iter().next().expect("clay near the start");
    let r = ex(&mut w, &d, json!({"type":"gather","player":1,"unit_ids":[uid],"target_cell":[clay.x,clay.y]}));
    assert_eq!(r["ok"], true, "{r}");
    let u = w.units[&uid].clone();
    assert_eq!(u.carry_amount, 0, "new gather order must drop the old stack");
    assert!(u.carry_type.is_empty());
    assert_eq!(u.order_kind, ORDER_GATHER);
    let cell = w.planet.sector(0).unwrap().cell(p.x, p.y).unwrap();
    assert_eq!(cell.resource, "wood");
    assert!((cell.amount - 2.0).abs() < 1e-9);
}
