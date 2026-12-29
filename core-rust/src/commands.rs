//! Player command layer. Every mutation enters through `execute`; JSON commands from FFI use the
//! same structure as GDScript Command.to_dict(): type, player, unit_ids, target_cell, target_id, params.
use crate::data::{GameData, RecipeDef, SkillReq};
use crate::systems::gather;
use crate::systems::movement;
use crate::systems::squad as squad_sys;
use crate::world::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clock { pub paused: bool, pub speed: f64 }
impl Default for Clock { fn default() -> Self { Self { paused: false, speed: 1.0 } } }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QueuedOrder { pub kind: String, #[serde(default)] pub x: i32, #[serde(default)] pub y: i32, #[serde(default)] pub params: Map<String, Value> }

#[derive(Debug, Clone, Default)]
pub struct Command {
    pub kind: String, pub player: u32, pub unit_ids: Vec<u32>, pub target_cell: Cell, pub target_id: u32, pub target_type: String,
    pub params: Map<String, Value>, pub issued_tick: i64, pub execute_tick: Option<u64>, pub seq: u64,
}
fn array_cell(v: &Value) -> Option<Cell> { let a = v.as_array()?; if a.len() < 2 { return None; } Some(Cell::new(a[0].as_i64()? as i32, a[1].as_i64()? as i32)) }
impl Command {
    pub fn from_value(v: &Value) -> Option<Self> {
        let root = v.as_object()?; let kind = root.get("type").or_else(|| root.get("kind"))?.as_str()?.trim().to_ascii_lowercase(); if kind.is_empty() { return None; }
        let player = root.get("player").or_else(|| root.get("player_id")).and_then(|v| v.as_u64()).unwrap_or(1) as u32;
        let unit_ids = root.get("unit_ids").or_else(|| root.get("units")).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default();
        let target_cell = root.get("target_cell").and_then(array_cell).unwrap_or(Cell::new(-1, -1));
        let target_id = root.get("target_id").and_then(|v| v.as_u64()).unwrap_or(0) as u32; let target_type = root.get("target_type").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let mut params = root.get("params").and_then(|v| v.as_object()).cloned().unwrap_or_default();
        for (k, val) in root { if !["type", "kind", "player", "player_id", "unit_ids", "units", "target_cell", "target_id", "target_type", "params", "issued_tick", "execute_tick", "seq"].contains(&k.as_str()) { params.entry(k.clone()).or_insert_with(|| val.clone()); } }
        Some(Self { kind, player, unit_ids, target_cell, target_id, target_type, params, issued_tick: root.get("issued_tick").and_then(|v| v.as_i64()).unwrap_or(-1), execute_tick: root.get("execute_tick").and_then(|v| v.as_u64()), seq: root.get("seq").and_then(|v| v.as_u64()).unwrap_or(0) })
    }
    pub fn from_json(text: &str) -> Option<Self> { Self::from_value(&serde_json::from_str::<Value>(text).ok()?) }
    pub fn param(&self, key: &str) -> Option<&Value> { self.params.get(key) }
    pub fn param_u32(&self, key: &str, default: u32) -> u32 { self.params.get(key).and_then(|v| v.as_u64()).map(|v| v as u32).unwrap_or(default) }
    pub fn param_i32(&self, key: &str, default: i32) -> i32 { self.params.get(key).and_then(|v| v.as_i64()).map(|v| v as i32).unwrap_or(default) }
    pub fn param_f64(&self, key: &str, default: f64) -> f64 { self.params.get(key).and_then(|v| v.as_f64()).unwrap_or(default) }
    pub fn param_str(&self, key: &str) -> String { self.params.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string() }
    pub fn param_bool(&self, key: &str) -> bool { self.params.get(key).and_then(|v| v.as_bool()).unwrap_or(false) }
}

fn resp(cmd: &Command, result: Result<Value, String>) -> Value {
    match result { Ok(extra) => { let mut obj = match extra { Value::Object(m) => m, _ => Map::new() }; obj.insert("type".into(), json!(cmd.kind)); obj.insert("player".into(), json!(cmd.player)); obj.insert("ok".into(), json!(true)); obj.insert("reason".into(), json!("")); Value::Object(obj) }, Err(reason) => json!({"type": cmd.kind, "player": cmd.player, "ok": false, "reason": reason}) }
}
fn authorize(world: &WorldState, cmd: &Command) -> Result<(), String> { for uid in &cmd.unit_ids { match world.units.get(uid) { Some(u) if u.owner == cmd.player => {}, Some(_) => return Err("not_owner".into()), None => return Err("no unit".into()) } } Ok(()) }

fn skill_req_of(data: &GameData, path: &str) -> SkillReq {
    if path == "build" { data.colony.get("build").and_then(|v| v.get("requires")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default() }
    else if let Some((b, _)) = path.split_once('/') { data.buildings.get(b).map(|d| if path.ends_with("work") { d.work_requires.clone() } else { d.requires.clone() }).unwrap_or_default() } else { SkillReq::default() }
}
fn worker_any(world: &WorldState, ids: &[u32], req: &SkillReq, data: &GameData) -> Option<String> {
    if ids.is_empty() || req.skill.is_empty() || req.min_level <= 0 { return None; }
    let ok = ids.iter().filter_map(|id| world.units.get(id)).any(|u| !data.requirement_failed(req, u.skill_level(&req.skill)));
    if ok { None } else { Some(format!("skill_required: {} >= {}", req.skill, req.min_level)) }
}
fn assign_workers(world: &mut WorldState, ids: &[u32], task_id: u32, cell: Cell, req: &SkillReq, data: &GameData) -> usize {
    let mut count = 0; for &uid in ids { let Some(u) = world.units.get(&uid).cloned() else { continue; }; if data.requirement_failed(req, u.skill_level(&req.skill)) { continue; } gather::drop_carried(world, uid); let Some(mu) = world.units.get_mut(&uid) else { continue; }; mu.manual_disarm_sleep(); mu.clear_orders(); mu.order_kind = ORDER_BUILD.into(); mu.order_task_id = task_id; mu.order_cell = cell; mu.auto_order = false;
        if u.cell.chebyshev(cell) <= 1 || movement::issue_move(world, uid, cell, data) { count += 1; } else if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); }
    } count
}
fn assign_producers(world: &mut WorldState, ids: &[u32], bid: u32, recipe: &RecipeDef, data: &GameData) -> usize {
    let Some(b) = world.buildings.get(&bid).cloned() else { return 0; }; let wr = skill_req_of(data, &format!("{}/work", b.type_id)); let mut count = 0;
    for &uid in ids { let Some(u) = world.units.get(&uid).cloned() else { continue; }; if u.sector_id != b.sector_id || data.requirement_failed(&wr, u.skill_level(&wr.skill)) || data.requirement_failed(&recipe.requires, u.skill_level(&recipe.requires.skill)) { continue; } gather::drop_carried(world, uid); let Some(mu) = world.units.get_mut(&uid) else { continue; }; mu.manual_disarm_sleep(); mu.clear_orders(); mu.order_kind = ORDER_PRODUCE.into(); mu.order_task_id = bid; mu.order_cell = b.cell; mu.auto_order = false; if u.cell.chebyshev(b.cell) <= 1 || movement::issue_move(world, uid, b.cell, data) { count += 1; } else if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } }
    count
}
fn enable_starting_roles(world: &mut WorldState, owner: u32, data: &GameData) -> bool {
    let own: Vec<u32> = world.units.values().filter(|u| u.is_colonist() && u.owner == owner).map(|u| u.id).collect(); if own.is_empty() { return false; }
    if own.iter().any(|id| world.units.get(id).map(|u| u.priorities.values().any(|p| *p > 0)).unwrap_or(false)) { return false; }
    let qs = data.quick_start(); if qs.is_empty() { return false; }
    for (i, uid) in own.iter().enumerate() { let profile = &qs[i % qs.len()]; if let Some(pr) = profile.get("priorities").and_then(|v| v.as_object()) { if let Some(u) = world.units.get_mut(uid) { for (w, p) in pr { if let Some(pn) = p.as_i64() { u.priorities.insert(w.clone(), pn as i32); } } } } }
    true
}

/// Assign each unit in a multi-unit move order its own nearby destination cell (target first, then
/// successive land rings), choosing the nearest still-unused cell to that unit. This prevents an
/// entire selection from converging on and fighting over one macro/micro cell.
fn spread_move_destinations(world: &WorldState, sector_id: u32, target: Cell, units: &[u32]) -> Vec<Cell> {
    let Some(sec) = world.planet.sector(sector_id) else { return vec![target; units.len()]; };
    let busy: Vec<Cell> = world.units.values().filter(|u| !u.is_dead() && !units.contains(&u.id)).map(|u| u.cell).collect();
    const R: i32 = 9; let mut cand: Vec<Cell> = Vec::new();
    for dy in -R..=R { for dx in -R..=R { let p = target + Cell::new(dx, dy); if busy.contains(&p) { continue; } if let Some(c) = sec.cell(p.x, p.y) { if c.passable && c.occupant_kind != "building" { cand.push(p); } } } }
    cand.sort_by_key(|p| (p.hex_distance(target), p.y, p.x));
    if cand.is_empty() { return vec![target; units.len()]; }
    let mut used = vec![false; cand.len()]; let mut out = Vec::with_capacity(units.len());
    for (i, &uid) in units.iter().enumerate() {
        let from = world.units.get(&uid).map(|u| u.cell).unwrap_or(target); let mut best: Option<usize> = None; let mut best_key = (i64::MAX, 0i64, 0i64);
        for (ci, p) in cand.iter().enumerate() {
            if used[ci] { continue; }
            // Prefer the smallest ring around the clicked point first; within that ring take the cell nearest
            // to this unit. This keeps the group compact around the click instead of assigning far-away current cells.
            let key = if i == 0 && *p == target { (i64::MIN, 0, 0) } else { ((p.hex_distance(target) as i64) * 64 + p.hex_distance(from) as i64, p.y as i64, p.x as i64) };
            if key < best_key { best_key = key; best = Some(ci); }
        }
        if let Some(ci) = best { used[ci] = true; out.push(cand[ci]); } else { out.push(target); }
    }
    out
}

fn do_move_kind(world: &mut WorldState, cmd: &Command, kind: &str, data: &GameData) -> Result<Value, String> {
    let append = cmd.param_bool("append"); let mut assigned = 0; let mut queued = 0; let mut last_err = String::new();
    let sector_id = cmd.unit_ids.iter().find_map(|uid| world.units.get(uid).map(|u| u.sector_id)).unwrap_or(0);
    let movable: Vec<u32> = cmd.unit_ids.iter().copied().filter(|uid| { let Some(u) = world.units.get(uid) else { return false; }; !u.is_dead() && !(append && (!u.order_kind.is_empty() || u.is_moving() || !u.order_queue.is_empty())) }).collect();
    let spread = if movable.len() > 1 { spread_move_destinations(world, sector_id, cmd.target_cell, &movable) } else { vec![cmd.target_cell; movable.len()] };
    let mut move_idx = 0usize;
    for &uid in &cmd.unit_ids { let Some(u) = world.units.get(&uid).cloned() else { continue; }; if u.is_dead() { last_err = "dead unit".into(); continue; }
        if append && (!u.order_kind.is_empty() || u.is_moving() || !u.order_queue.is_empty()) { if let Some(mu) = world.units.get_mut(&uid) { mu.order_queue.push(QueuedOrder { kind: kind.into(), x: cmd.target_cell.x, y: cmd.target_cell.y, params: Map::new() }); } queued += 1; assigned += 1; continue; }
        let dest = spread.get(move_idx).copied().unwrap_or(cmd.target_cell); move_idx += 1;
        gather::drop_carried(world, uid);
        if let Some(mu) = world.units.get_mut(&uid) { mu.manual_disarm_sleep(); mu.clear_orders(); mu.order_kind = kind.into(); mu.order_cell = dest; mu.auto_order = false; }
        if kind == ORDER_MOVE && u.cell == dest { if let Some(mu) = world.units.get_mut(&uid) { mu.order_kind.clear(); mu.order_cell = Cell::new(-1, -1); } assigned += 1; continue; }
        // Move/attack-move always path via the micro A*, including adjacent macro cells (a neighbour
        // hex means walking to a free micro cell of that hex); the old chebyshev<=1 shortcut left
        // the unit standing still with a stale order.
        if movement::issue_move(world, uid, dest, data) { assigned += 1; } else { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } last_err = "no path".into(); }
    }
    if assigned == 0 { Err(if last_err.is_empty() { "no units".into() } else { last_err }) } else { Ok(json!({"assigned": assigned, "queued": queued})) }
}

fn do_gather_or_hunt(world: &mut WorldState, cmd: &Command, kind: &str, data: &GameData) -> Result<Value, String> {
    if kind == ORDER_GATHER && !cmd.param_bool("append") { return do_gather_group(world, cmd, data); }
    let append = cmd.param_bool("append"); let mut assigned = 0; let mut queued = 0; let mut last_err = String::new();
    for &uid in &cmd.unit_ids { let Some(u) = world.units.get(&uid).cloned() else { continue; }; if u.is_dead() || !u.is_colonist() { last_err = "not a colonist".into(); continue; }
        if append && (!u.order_kind.is_empty() || u.is_moving() || !u.order_queue.is_empty()) { if let Some(mu) = world.units.get_mut(&uid) { mu.order_queue.push(QueuedOrder { kind: kind.into(), x: cmd.target_cell.x, y: cmd.target_cell.y, params: Map::new() }); } queued += 1; assigned += 1; continue; }
        let Some(cell) = world.planet.sector(u.sector_id).and_then(|s| s.cell(cmd.target_cell.x, cmd.target_cell.y)).cloned() else { last_err = "bad cell".into(); continue; };
        if kind == ORDER_GATHER { if cell.resource.is_empty() || cell.amount <= 0.0 { last_err = "no resource".into(); continue; } let Some(def) = data.resources.get(&cell.resource) else { last_err = "no resource".into(); continue; }; if data.requirement_failed(&def.requires, u.skill_level(&def.requires.skill)) { last_err = format!("skill_required: {} >= {}", def.requires.skill, def.requires.min_level); continue; } }
        if kind == ORDER_HUNT && !world.animals.values().any(|a| a.sector_id == u.sector_id && a.state != "dead" && a.cell == cmd.target_cell) { last_err = "no animal".into(); continue; }
        gather::drop_carried(world, uid);
        if let Some(mu) = world.units.get_mut(&uid) { mu.manual_disarm_sleep(); mu.clear_orders(); mu.order_kind = kind.into(); mu.order_cell = cmd.target_cell; mu.order_task_id = 0; mu.auto_order = false; mu.chop_progress = 0.0; }
        if u.cell.chebyshev(cmd.target_cell) <= 1 || movement::issue_move(world, uid, cmd.target_cell, data) { assigned += 1; } else { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } last_err = "no path".into(); }
    }
    if assigned == 0 { Err(if last_err.is_empty() { "no units".into() } else { last_err }) } else { Ok(json!({"assigned": assigned, "queued": queued})) }
}

fn clear_manual_for_schedule(world: &mut WorldState, uid: u32) { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); mu.auto_order = false; } }

/// Free macro cells from which a unit can reach/gather the target (chebyshev <= 1): target + 8 neighbours.
fn gather_approach_cells(world: &WorldState, sector_id: u32, resource_cell: Cell, group: &[u32], used: &HashSet<Cell>) -> Vec<Cell> {
    let Some(sec) = world.planet.sector(sector_id) else { return Vec::new(); };
    let busy: Vec<Cell> = world.units.values().filter(|u| !u.is_dead() && !group.contains(&u.id)).map(|u| u.cell).collect();
    let mut out = Vec::new();
    for dy in -1..=1 { for dx in -1..=1 {
        let p = resource_cell + Cell::new(dx, dy); if used.contains(&p) || busy.contains(&p) { continue; }
        if let Some(c) = sec.cell(p.x, p.y) { if c.passable && c.occupant_kind != "building" { out.push(p); } }
    } }
    out.sort_by_key(|p| (p.hex_distance(resource_cell), p.y, p.x)); out
}

fn assign_gather_unit(world: &mut WorldState, uid: u32, resource_cell: Cell, group: &[u32], used: &mut HashSet<Cell>, data: &GameData) -> bool {
    let Some(u) = world.units.get(&uid).cloned() else { return false; }; let sector_id = u.sector_id;
    if u.cell.chebyshev(resource_cell) <= 1 {
        used.insert(u.cell);
        if let Some(mu) = world.units.get_mut(&uid) { mu.manual_disarm_sleep(); mu.clear_orders(); mu.order_kind = ORDER_GATHER.into(); mu.order_cell = resource_cell; mu.order_task_id = 0; mu.auto_order = false; mu.chop_progress = 0.0; }
        return true;
    }
    let approaches = gather_approach_cells(world, sector_id, resource_cell, group, used);
    let Some(&approach) = approaches.iter().min_by_key(|p| (p.hex_distance(u.cell), p.hex_distance(resource_cell), p.y, p.x)) else { return false; };
    used.insert(approach);
    if let Some(mu) = world.units.get_mut(&uid) { mu.manual_disarm_sleep(); mu.clear_orders(); mu.order_kind = ORDER_GATHER.into(); mu.order_cell = resource_cell; mu.order_task_id = 0; mu.auto_order = false; mu.chop_progress = 0.0; }
    if movement::issue_move(world, uid, approach, data) { true } else { used.remove(&approach); clear_manual_for_schedule(world, uid); false }
}

/// Group gather order: each resource cell accepts only as many gatherers as there are reachable approach
/// cells around it; eligible units that do not fit search the same resource within 5 hexes of the click.
/// Units without the gather skill (or with no nearby resource free) drop the manual order and fall back to
/// their normal schedule behaviour instead of piling onto one cell.
fn do_gather_group(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let target = cmd.target_cell; let sector_id = cmd.unit_ids.iter().find_map(|uid| world.units.get(uid).map(|u| u.sector_id)).unwrap_or(0);
    let Some(target_cell) = world.planet.sector(sector_id).and_then(|s| s.cell(target.x, target.y)).cloned() else { return Err("bad cell".into()); };
    if target_cell.resource.is_empty() || target_cell.amount <= 0.0 { return Err("no resource".into()); }
    let res = target_cell.resource.clone(); let Some(def) = data.resources.get(&res).cloned() else { return Err("no resource".into()); };
    let group: Vec<u32> = cmd.unit_ids.clone(); let mut used: HashSet<Cell> = HashSet::new();
    let mut capable: Vec<u32> = Vec::new(); let mut last_err = String::new(); let mut defaulted = 0i32;
    for &uid in &group {
        let Some(u) = world.units.get(&uid).cloned() else { continue; }; if u.is_dead() || !u.is_colonist() { last_err = "not a colonist".into(); continue; }
        gather::drop_carried(world, uid);
        let level = u.skill_level(&def.requires.skill);
        if level < 1 || data.requirement_failed(&def.requires, level) { last_err = format!("skill_required: {} >= {}", def.requires.skill, def.requires.min_level.max(1)); clear_manual_for_schedule(world, uid); defaulted += 1; continue; }
        capable.push(uid);
    }
    capable.sort_by_key(|uid| { let u = &world.units[uid]; (u.cell.hex_distance(target), *uid) });
    let mut remaining: Vec<u32> = Vec::new(); let mut assigned = 0i32;
    for &uid in &capable {
        if assign_gather_unit(world, uid, target, &group, &mut used, data) { assigned += 1; } else { remaining.push(uid); }
    }
    // Same-type resource cells within 5 hexes of the clicked cell, nearest to the unit first.
    let mut alt: Vec<Cell> = Vec::new(); let Some(sec) = world.planet.sector(sector_id) else { return Ok(json!({"assigned": assigned, "defaulted": defaulted})); };
    for dy in -5..=5 { for dx in -5..=5 { let p = target + Cell::new(dx, dy); if p == target || p.hex_distance(target) > 5 { continue; } if let Some(c) = sec.cell(p.x, p.y) { if c.resource == res && c.amount > 0.0 && c.passable { alt.push(p); } } } }
    for uid in remaining {
        let from = world.units.get(&uid).map(|u| u.cell).unwrap_or(target);
        let mut candidates = alt.clone(); candidates.sort_by_key(|p| (p.hex_distance(from), p.hex_distance(target), p.y, p.x));
        let mut done = false;
        for rc in candidates { if assign_gather_unit(world, uid, rc, &group, &mut used, data) { assigned += 1; done = true; break; } }
        if !done { clear_manual_for_schedule(world, uid); defaulted += 1; }
    }
    if assigned == 0 { Err(if last_err.is_empty() { "no gatherers available".into() } else { last_err }) } else { Ok(json!({"assigned": assigned, "defaulted": defaulted})) }
}

fn do_build(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let colony_id = cmd.param_u32("colony_id", 0); let Some(colony) = world.colonies.get(&colony_id).cloned() else { return Err("no colony".into()); }; if colony.owner != cmd.player { return Err("not_owner".into()); }
    let type_id = cmd.param_str("type_id"); let Some(be) = data.buildings.get(&type_id).cloned() else { return Err("unknown building".into()); }; if !be.buildable { return Err("not buildable".into()); }
    if !be.requires_tech.is_empty() && !world.has_tech(cmd.player, &be.requires_tech) { return Err("tech required".into()); }
    if let Some(e) = worker_any(world, &cmd.unit_ids, &be.requires, data) { return Err(e); }
    let rotation = cmd.param_i32("rotation_step", 0).rem_euclid(6); let reason = placement_reason(world, colony_id, &type_id, cmd.target_cell, 0, true, rotation, data); if !reason.is_empty() { return Err(reason); }
    if !world.colonies.get_mut(&colony_id).map(|c| c.pay(&be.cost)).unwrap_or(false) { return Err("not enough resources".into()); }
    let bid = world.add_building(colony_id, &type_id, colony.sector_id, cmd.target_cell, be.work, rotation, data)?; if let Some(b) = world.buildings.get_mut(&bid) { if !be.default_recipe.is_empty() { b.recipe_id = be.default_recipe.clone(); } }
    let task_id = world.add_work_task("construct", cmd.player, colony_id, cmd.target_cell, be.work, Some(bid), colony.sector_id as i32);
    let roles = enable_starting_roles(world, colony.owner, data); let workers = assign_workers(world, &cmd.unit_ids, task_id, cmd.target_cell, &be.requires, data);
    Ok(json!({"building_id": bid, "task_id": task_id, "workers": workers, "roles_booted": roles, "rotation_step": rotation}))
}

fn do_upgrade_building(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let bid = cmd.param_u32("building_id", cmd.target_id); let Some(b) = world.buildings.get(&bid).cloned() else { return Err("no building".into()); }; let Some(colony) = world.colonies.get(&b.colony_id).cloned() else { return Err("no colony".into()); }; if colony.owner != cmd.player { return Err("not_owner".into()); } if !b.complete { return Err("not built".into()); }
    let Some(be) = data.buildings.get(&b.type_id).cloned() else { return Err("unknown building".into()); };
    let target_type = be.upgrade_to.clone();
    if target_type.is_empty() { return Err("no upgrade".into()); }
    let Some(te) = data.buildings.get(&target_type).cloned() else { return Err("unknown upgrade target".into()); };
    if target_type == "town_hall" && colony.buildings_ids(world).iter().any(|id| *id != bid && world.buildings.get(id).map(|x| x.type_id == "town_hall").unwrap_or(false)) { return Err("town_hall exists".into()); }
    if world.work_tasks.values().any(|t| t.kind == "upgrade_building" && t.colony_id == colony.id) { return Err("upgrade in progress".into()); }
    if !te.requires_tech.is_empty() && !world.has_tech(cmd.player, &te.requires_tech) { return Err("tech required".into()); }
    if let Some(e) = worker_any(world, &cmd.unit_ids, &te.requires, data) { return Err(e); }
    let new_cells = footprint_cells(b.cell, te.footprint.clamp(1, 6), b.rotation_step); let Some(sec) = world.planet.sector(b.sector_id) else { return Err("no sector".into()); };
    for p in &new_cells { let Some(c) = sec.cell(p.x, p.y) else { return Err("cell occupied".into()); }; if !in_island_radius(sec, *p) || !c.passable || c.entry_blocked || !c.unit_ids.is_empty() || (c.occupant_id != 0 && c.occupant_id != bid) { return Err("cell occupied".into()); } if !b.cells.contains(p) && c.resource != "" && c.amount > 0.0 { return Err("resources on cell".into()); } }
    if !world.colonies.get_mut(&colony.id).map(|c| c.pay(&te.cost)).unwrap_or(false) { return Err("not enough resources".into()); }
    let task_id = world.add_work_task("upgrade_building", cmd.player, colony.id, b.cell, te.work, Some(bid), b.sector_id as i32); if let Some(t) = world.work_tasks.get_mut(&task_id) { t.upgrade_to = target_type.clone(); }
    if let Some(sec) = world.planet.sector_mut(b.sector_id) { for p in &b.cells { if !new_cells.contains(p) { if let Some(c) = sec.cell_mut(p.x, p.y) { if c.occupant_id == bid { c.occupant_id = 0; c.occupant_kind.clear(); c.entry_blocked = false; } } } } for p in &new_cells { if let Some(c) = sec.cell_mut(p.x, p.y) { c.occupant_id = bid; c.occupant_kind = "building".into(); } } }
    if let Some(bm) = world.buildings.get_mut(&bid) { bm.footprint = te.footprint.clamp(1, 6); bm.cells = new_cells.clone(); }
    let workers = assign_workers(world, &cmd.unit_ids, task_id, b.cell, &te.requires, data); Ok(json!({"building_id": bid, "task_id": task_id, "to": target_type, "workers": workers, "footprint": te.footprint.clamp(1, 6)}))
}
impl Colony { fn buildings_ids(&self, world: &WorldState) -> Vec<u32> { world.buildings.values().filter(|b| b.colony_id == self.id).map(|b| b.id).collect() } }

fn do_assign_build(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let bid = cmd.param_u32("building_id", cmd.target_id); let Some(b) = world.buildings.get(&bid).cloned() else { return Err("no building".into()); }; if b.complete { return Err("already built".into()); } let Some(t) = world.work_tasks.values().find(|t| t.kind == "construct" && t.building_id == Some(bid)).cloned() else { return Err("no build task".into()); }; let Some(be) = data.buildings.get(&b.type_id) else { return Err("unknown building".into()); }; if let Some(e) = worker_any(world, &cmd.unit_ids, &be.requires, data) { return Err(e); } let workers = assign_workers(world, &cmd.unit_ids, t.id, t.cell, &be.requires, data); if workers == 0 && !cmd.unit_ids.is_empty() { return Err("no suitable worker".into()); } Ok(json!({"building_id": bid, "task_id": t.id, "workers": workers}))
}

fn do_upgrade_colony(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let cid = cmd.param_u32("colony_id", 0); let Some(c) = world.colonies.get(&cid).cloned() else { return Err("no colony".into()); }; if c.owner != cmd.player { return Err("not_owner".into()); }
    let stages = data.colony.get("stages").and_then(|v| v.as_array()).cloned().unwrap_or_default(); let next = c.stage as usize + 1; let Some(entry) = stages.get(next) else { return Err("max stage".into()); };
    if world.work_tasks.values().any(|t| t.kind == "upgrade" && t.colony_id == cid) { return Err("upgrade in progress".into()); } let req = skill_req_of(data, "build"); if let Some(e) = worker_any(world, &cmd.unit_ids, &req, data) { return Err(e); }
    let cost: BTreeMap<String, f64> = entry.get("cost").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(); if !world.colonies.get_mut(&cid).map(|x| x.pay(&cost)).unwrap_or(false) { return Err("not enough resources".into()); }
    let work = entry.get("work").and_then(|v| v.as_f64()).unwrap_or(0.0); let task_id = world.add_work_task("upgrade", cmd.player, cid, c.cell, work, None, c.sector_id as i32); let workers = assign_workers(world, &cmd.unit_ids, task_id, c.cell, &req, data); Ok(json!({"task_id": task_id, "workers": workers}))
}

fn do_found_colony(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let Some(&uid) = cmd.unit_ids.first() else { return Err("no colonist".into()); }; let Some(founder) = world.units.get(&uid).cloned() else { return Err("no colonist".into()); }; if !founder.is_colonist() { return Err("not a colonist".into()); }
    let Some(sec) = world.planet.sector(founder.sector_id) else { return Err("no sector".into()); }; if !sec.cell(cmd.target_cell.x, cmd.target_cell.y).map(|c| c.passable).unwrap_or(false) { return Err("bad cell".into()); } if founder.cell != cmd.target_cell { return Err("colonist must stand on the cell".into()); } if world.colonies.values().any(|c| c.cell == cmd.target_cell) || world.colonies.values().any(|c| c.cell.chebyshev(cmd.target_cell) < 3) { return Err("too_close".into()); }
    let Some(parent) = world.colonies.get(&founder.colony_id).cloned() else { return Err("founder has no colony".into()); }; let cost: BTreeMap<String, f64> = data.colony.get("found").and_then(|v| v.get("cost")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(); if !world.colonies.get_mut(&parent.id).map(|c| c.pay(&cost)).unwrap_or(false) { return Err("not enough resources".into()); }
    let work = data.colony.get("found").and_then(|v| v.get("work")).and_then(|v| v.as_f64()).unwrap_or(20.0); let task_id = world.add_work_task("found", cmd.player, parent.id, cmd.target_cell, work, None, founder.sector_id as i32); let req = skill_req_of(data, "build"); let workers = assign_workers(world, &cmd.unit_ids, task_id, cmd.target_cell, &req, data); Ok(json!({"task_id": task_id, "workers": workers}))
}

fn do_set_recipe(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let bid = cmd.param_u32("building_id", cmd.target_id); let Some(b) = world.buildings.get(&bid).cloned() else { return Err("unknown building".into()); }; let Some(colony) = world.colonies.get(&b.colony_id) else { return Err("no colony".into()); }; if colony.owner != cmd.player { return Err("not_owner".into()); } if !b.complete { return Err("not built".into()); }
    let recipe_id = cmd.param_str("recipe_id"); if recipe_id.is_empty() {
        // Manual stop: keep the selected recipe and its progress so "Возобновить" continues from here;
        // production::tick skips stopped buildings (empty recipe_id alone would fall back to default_recipe).
        if let Some(bm) = world.buildings.get_mut(&bid) { if bm.recipe_id.is_empty() { if let Some(dr) = data.buildings.get(&b.type_id).map(|d| d.default_recipe.clone()) { if !dr.is_empty() { bm.recipe_id = dr; } } } bm.stopped = true; bm.idle_reason = "stopped".into(); }
        let kept = world.buildings.get(&bid).map(|x| x.recipe_id.clone()).unwrap_or_default();
        return Ok(json!({"recipe_id": kept, "stopped": true, "workers": 0}));
    }
    let Some(r) = data.recipes.get(&recipe_id).cloned() else { return Err(format!("unknown recipe: {recipe_id}")); }; if r.building != b.type_id { return Err("recipe_not_for_building".into()); } if !r.requires_tech.is_empty() && !world.has_tech(cmd.player, &r.requires_tech) { return Err(format!("tech_required: {}", r.requires_tech)); } if let Some(e) = worker_any(world, &cmd.unit_ids, &r.requires, data) { return Err(e); }
    if let Some(bm) = world.buildings.get_mut(&bid) { if bm.recipe_id != recipe_id { bm.recipe_id = recipe_id.clone(); bm.recipe_progress = 0.0; } bm.stopped = false; bm.idle_reason.clear(); }
    let workers = assign_producers(world, &cmd.unit_ids, bid, &r, data); Ok(json!({"recipe_id": recipe_id, "workers": workers}))
}

fn do_odd_job(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let job = cmd.param_str("job_id"); let Some(entry) = data.odd_job(&job) else { return Err(format!("unknown job: {job}")); }; let skill = entry.get("skill").and_then(|v| v.as_str()).unwrap_or("").to_string(); let max = entry.get("max_level").and_then(|v| v.as_i64()).unwrap_or(1) as i32; let mut started = 0;
    for &uid in &cmd.unit_ids { let Some(u) = world.units.get(&uid).cloned() else { continue; }; if u.skill_level(&skill) >= max { continue; } gather::drop_carried(world, uid); if let Some(mu) = world.units.get_mut(&uid) { mu.manual_disarm_sleep(); mu.clear_orders(); mu.order_kind = ORDER_ODD_JOB.into(); mu.order_job = job.clone(); mu.order_skill = skill.clone(); mu.order_cell = mu.cell; mu.auto_order = false; } started += 1; }
    if started == 0 { Err(format!("odd_job_full: {skill} >= {max}")) } else { Ok(json!({"assigned": started, "job_id": job})) }
}

fn do_teach(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let teacher_id = cmd.param_u32("teacher_id", *cmd.unit_ids.first().unwrap_or(&0)); let student_id = cmd.param_u32("student_id", cmd.target_id); let Some(t) = world.units.get(&teacher_id).cloned() else { return Err("no teacher".into()); }; let Some(s) = world.units.get(&student_id).cloned() else { return Err("no student".into()); };
    if t.owner != cmd.player { return Err("not_owner".into()); } if t.sector_id != s.sector_id { return Err("different sectors".into()); } if teacher_id == student_id { return Err("same unit".into()); }
    let min_teacher = data.needs_num("teaching", "min_teacher_level", 3.0) as i32; let min_gap = data.needs_num("teaching", "min_level_gap", 2.0) as i32;
    let skill = { let chosen = cmd.param_str("skill"); if !chosen.is_empty() { chosen } else { let mut best = String::new(); let mut best_gap = 0; for k in data.skills.keys() { let gap = t.skill_level(k) - s.skill_level(k); if gap > best_gap { best_gap = gap; best = k.clone(); } } best } };
    if skill.is_empty() || t.skill_level(&skill) < min_teacher || t.skill_level(&skill) - s.skill_level(&skill) < min_gap { return Err("cannot teach".into()); }
    gather::drop_carried(world, teacher_id);
    if let Some(mu) = world.units.get_mut(&teacher_id) { mu.manual_disarm_sleep(); mu.clear_orders(); mu.order_kind = ORDER_TEACH.into(); mu.order_task_id = student_id; mu.order_skill = skill.clone(); mu.order_cell = s.cell; mu.auto_order = false; if t.cell.chebyshev(s.cell) > 1 { let _ = movement::issue_move(world, teacher_id, s.cell, data); } }
    Ok(json!({"teacher_id": teacher_id, "student_id": student_id, "skill": skill}))
}
pub fn teach_tick(world: &mut WorldState, dt: f64, data: &GameData) {
    let factor = data.needs_num("teaching", "xp_factor_per_second", 0.02); let min_teacher = data.needs_num("teaching", "min_teacher_level", 3.0) as i32; let min_gap = data.needs_num("teaching", "min_level_gap", 2.0) as i32;
    let teachers: Vec<Unit> = world.units.values().filter(|u| u.order_kind == ORDER_TEACH).cloned().collect(); let mut teaching: Vec<(u32, String, f64)> = Vec::new(); let mut stop: Vec<u32> = Vec::new();
    for t in teachers { let sid = t.order_task_id; let skill = t.order_skill.clone(); let Some(s) = world.units.get(&sid) else { stop.push(t.id); continue; }; if s.sector_id != t.sector_id || t.cell.chebyshev(s.cell) > 1 || t.skill_level(&skill) < min_teacher || t.skill_level(&skill) - s.skill_level(&skill) < min_gap { stop.push(t.id); continue; } teaching.push((sid, skill.clone(), factor * dt * t.skill_level(&skill).max(1) as f64)); }
    for id in stop { if let Some(t) = world.units.get_mut(&id) { t.clear_orders(); } }
    for (sid, skill, amount) in teaching { if let Some(s) = world.units.get_mut(&sid) { s.add_skill_xp(&skill, amount, data); } }
}

fn do_research_start(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let tech_id = cmd.param_str("tech_id"); let Some(entry) = data.techs.get(&tech_id).cloned() else { return Err(format!("unknown tech: {tech_id}")); }; if world.has_tech(cmd.player, &tech_id) { return Err("already researched".into()); } let q = world.research_queue.get(&cmd.player).cloned().unwrap_or_default(); if q.contains(&tech_id) { return Err("already in queue".into()); }
    for req in &entry.requires { if !world.has_tech(cmd.player, req) { return Err(format!("tech_required: {req}")); } }
    let cost: BTreeMap<String, f64> = entry.cost.iter().filter(|(k, v)| k.as_str() != "research" && **v > 0.0).map(|(k, v)| (k.clone(), *v)).collect(); if !world.player_pay(cmd.player, &cost) { return Err("not enough resources".into()); }
    world.research_queue.entry(cmd.player).or_default().push(tech_id.clone()); if world.research_queue.get(&cmd.player).map(|q| q.len() == 1).unwrap_or(false) { world.research.entry(cmd.player).or_default().insert(tech_id.clone(), 0.0); }
    let queue = world.research_queue.get(&cmd.player).cloned().unwrap_or_default(); let active = queue.first().cloned().unwrap_or_default(); Ok(json!({"tech_id": tech_id, "cost": cost, "queue": queue, "active": active, "position": queue.len().saturating_sub(1)}))
}
fn do_research_cancel(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let tech_id = cmd.param_str("tech_id"); let Some(entry) = data.techs.get(&tech_id).cloned() else { return Err("unknown tech".into()); }; let Some(pos) = world.research_queue.get(&cmd.player).and_then(|q| q.iter().position(|t| t == &tech_id)) else { return Err("not in queue".into()); };
    let was_active = pos == 0; for (res, amount) in entry.cost.iter().filter(|(k, _)| k.as_str() != "research") { world.player_add_stock(cmd.player, res, *amount); } if let Some(q) = world.research_queue.get_mut(&cmd.player) { q.remove(pos); } if let Some(r) = world.research.get_mut(&cmd.player) { r.remove(&tech_id); }
    let active = world.research_queue.get(&cmd.player).and_then(|q| q.first()).cloned().unwrap_or_default(); if was_active && !active.is_empty() { world.research.entry(cmd.player).or_default().insert(active.clone(), 0.0); } let queue = world.research_queue.get(&cmd.player).cloned().unwrap_or_default(); Ok(json!({"tech_id": tech_id, "refunded": entry.cost, "was_active": was_active, "queue": queue, "active": active}))
}
fn do_research_move(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let tech_id = cmd.param_str("tech_id"); let _ = data; let Some(q) = world.research_queue.get(&cmd.player).cloned() else { return Err("not in queue".into()); }; let Some(pos) = q.iter().position(|t| t == &tech_id) else { return Err("not in queue".into()); };
    let mut delta = cmd.param_i32("delta", 0); match cmd.param_str("direction").as_str() { "up" => delta = -1, "down" => delta = 1, _ => {} } if delta == 0 { return Err("cannot move".into()); }
    let new_pos = (pos as i32 + delta).clamp(0, q.len() as i32 - 1) as usize; if new_pos == pos { return Err("cannot move".into()); } let swapped_active = pos == 0 || new_pos == 0; let mut nq = q; let item = nq.remove(pos); nq.insert(new_pos, item); world.research_queue.insert(cmd.player, nq.clone()); if swapped_active { if let Some(r) = world.research.get_mut(&cmd.player) { r.clear(); } let active = nq.first().cloned().unwrap_or_default(); if !active.is_empty() { world.research.entry(cmd.player).or_default().insert(active.clone(), 0.0); } } Ok(json!({"tech_id": tech_id, "queue": nq, "active": nq.first().cloned().unwrap_or_default(), "position": new_pos}))
}

fn do_found_settlement(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    // Single-world founding: `sector_id` is the world sector (0); the only spatial rule is a
    // minimum overland distance from the home colony.
    let sid = cmd.param_u32("sector_id", 0); let Some(sec) = world.planet.sector(sid).cloned() else { return Err("no sector".into()); };
    let Some(home) = world.player_colonies(cmd.player).into_iter().min_by_key(|c| c.id).cloned() else { return Err("no colony".into()); };
    let min_hops = data.colony.get("found").and_then(|v| v.get("min_sector_hops")).and_then(|v| v.as_u64()).unwrap_or(2) as i32;
    let min_dist = (min_hops * 5).max(8);
    let target_cell = if cmd.target_cell.x >= 0 { cmd.target_cell } else { sec.cells.iter().find(|c| { let p = Cell::new(c.x, c.y); c.passable && c.resource.is_empty() && c.entry_blocked == false && c.unit_ids.is_empty() && c.occupant_id == 0 && p.hex_distance(home.cell) >= min_dist && !world.colonies.values().any(|x| x.cell.chebyshev(p) < 3) }).map(|c| Cell::new(c.x, c.y)).ok_or("no free cell")? };
    let Some(c) = sec.cell(target_cell.x, target_cell.y) else { return Err("bad cell".into()); }; if !c.passable || !in_island_radius(&sec, target_cell) { return Err("bad cell".into()); }
    if target_cell.hex_distance(home.cell) < min_dist { return Err("too close".into()); }
    if world.colonies.values().any(|x| x.cell.chebyshev(target_cell) < 3) { return Err("too close".into()); }
    let cost: BTreeMap<String, f64> = data.colony.get("found").and_then(|v| v.get("cost")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(); if !world.player_pay(cmd.player, &cost) { return Err("not enough resources".into()); }
    let work = data.colony.get("found").and_then(|v| v.get("work")).and_then(|v| v.as_f64()).unwrap_or(20.0); let task_id = world.add_work_task("found", cmd.player, home.id, target_cell, work, None, 0); let req = skill_req_of(data, "build"); let workers = assign_workers(world, &cmd.unit_ids, task_id, target_cell, &req, data); Ok(json!({"task_id": task_id, "sector_id": 0, "target_cell": [target_cell.x, target_cell.y], "workers": workers}))
}

fn remove_building(world: &mut WorldState, bid: u32) {
    let Some(b) = world.buildings.remove(&bid) else { return; }; if let Some(sec) = world.planet.sector_mut(b.sector_id) { for p in &b.cells { if let Some(c) = sec.cell_mut(p.x, p.y) { if c.occupant_id == bid { c.occupant_id = 0; c.occupant_kind.clear(); c.entry_blocked = false; } } } }
    for u in world.units.values_mut() { if u.order_task_id == bid && matches!(u.order_kind.as_str(), ORDER_PRODUCE | ORDER_MINE | ORDER_CARRY) { u.clear_orders(); } }
    let task_ids: Vec<u32> = world.work_tasks.values().filter(|t| t.building_id == Some(bid)).map(|t| t.id).collect(); for id in task_ids { world.work_tasks.remove(&id); }
}
fn refund_building(world: &mut WorldState, colony_id: u32, b: &Building, data: &GameData, share: f64) { let Some(be) = data.buildings.get(&b.type_id) else { return; }; if let Some(c) = world.colonies.get_mut(&colony_id) { for (res, amount) in &be.cost { c.add_stock(res, (amount * share).floor()); } } }
fn do_dismantle(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let bid = cmd.param_u32("building_id", cmd.target_id); let Some(b) = world.buildings.get(&bid).cloned() else { return Err("no building".into()); }; let Some(c) = world.colonies.get(&b.colony_id).cloned() else { return Err("no colony".into()); }; if c.owner != cmd.player { return Err("not_owner".into()); }
    if !b.complete {
        // Cancel a queued/unfinished construction site before it becomes a building: refund the full
        // building cost, release assigned builders and remove its construction task and footprint.
        let task_ids: Vec<u32> = world.work_tasks.values().filter(|t| t.building_id == Some(bid)).map(|t| t.id).collect();
        for u in world.units.values_mut() { if u.order_kind == ORDER_BUILD && (u.order_task_id == bid || task_ids.contains(&u.order_task_id)) { u.clear_orders(); } }
        refund_building(world, c.id, &b, data, 1.0); remove_building(world, bid); return Ok(json!({"building_id": bid, "cancelled": true, "refund": 1.0}));
    }
    if let Some(sec) = world.planet.sector(b.sector_id) { for p in &b.cells { if sec.cell(p.x, p.y).map(|c| !c.unit_ids.is_empty()).unwrap_or(false) { return Err("workers inside".into()); } } }
    refund_building(world, c.id, &b, data, 0.5); remove_building(world, bid); Ok(json!({"building_id": bid}))
}
fn do_move_building(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let bid = cmd.param_u32("building_id", cmd.target_id); let Some(b) = world.buildings.get(&bid).cloned() else { return Err("no building".into()); }; let Some(c) = world.colonies.get(&b.colony_id).cloned() else { return Err("no colony".into()); }; if c.owner != cmd.player { return Err("not_owner".into()); } if !b.complete { return Err("not built".into()); } if b.cell == cmd.target_cell { return Err("same cell".into()); }
    if let Some(sec) = world.planet.sector(b.sector_id) { for p in &b.cells { if sec.cell(p.x, p.y).map(|c| !c.unit_ids.is_empty()).unwrap_or(false) { return Err("workers inside".into()); } } }
    let reason = placement_reason(world, c.id, &b.type_id, cmd.target_cell, bid, false, b.rotation_step, data); if !reason.is_empty() && !(b.type_id == "mine" && reason == "mine requires ore hex") { return Err(reason); }
    let new_cells = footprint_cells(cmd.target_cell, b.footprint, b.rotation_step); if let Some(sec) = world.planet.sector_mut(b.sector_id) { for p in &b.cells { if let Some(x) = sec.cell_mut(p.x, p.y) { if x.occupant_id == bid { x.occupant_id = 0; x.occupant_kind.clear(); } } } for p in &new_cells { if let Some(x) = sec.cell_mut(p.x, p.y) { x.occupant_id = bid; x.occupant_kind = "building".into(); } } }
    if let Some(bm) = world.buildings.get_mut(&bid) { bm.cell = cmd.target_cell; bm.cells = new_cells.clone(); } Ok(json!({"building_id": bid, "from": [b.cell.x, b.cell.y], "to": [cmd.target_cell.x, cmd.target_cell.y], "cells": new_cells.iter().map(|p| json!([p.x, p.y])).collect::<Vec<_>>() }))
}

fn do_squad_command(world: &mut WorldState, cmd: &Command, kind: &str, data: &GameData) -> Result<Value, String> {
    let squad_id = cmd.param_u32("squad_id", cmd.target_id); let Some(sq) = world.squads.get(&squad_id).cloned() else { return Err("no squad".into()); }; if sq.owner != cmd.player { return Err("not_owner".into()); }
    let mut assigned = 0; let mut target_unit = cmd.param_u32("target_unit_id", cmd.target_id);
    if target_unit == squad_id { target_unit = 0; }
    if kind == "squad_attack" { if target_unit == 0 || world.units.get(&target_unit).map(|u| u.owner == sq.owner || u.is_dead()).unwrap_or(true) { let Some(t) = world.units.values().find(|u| u.owner != sq.owner && u.sector_id == sq.sector_id && !u.is_dead()) else { return Err("no target".into()); }; target_unit = t.id; } }
    let target_cell = if cmd.target_cell.x >= 0 { cmd.target_cell } else { world.units.get(&target_unit).map(|u| u.cell).unwrap_or(sq.cell) };
    let squad_dests = if kind == "squad_move" || kind == "squad_attack_move" { spread_move_destinations(world, sq.sector_id, target_cell, &sq.member_ids) } else { vec![target_cell; sq.member_ids.len()] };
    for (mi, uid) in sq.member_ids.iter().enumerate() { let Some(u) = world.units.get(uid).cloned() else { continue; }; if u.is_dead() { continue; } let dest = squad_dests.get(mi).copied().unwrap_or(target_cell); gather::drop_carried(world, *uid); let Some(mu) = world.units.get_mut(uid) else { continue; }; mu.manual_disarm_sleep(); mu.clear_orders(); mu.auto_order = false;
        match kind { "squad_move" => { mu.order_kind = ORDER_MOVE.into(); mu.order_cell = dest; }, "squad_attack_move" => { mu.order_kind = ORDER_ATTACK_MOVE.into(); mu.order_cell = dest; }, "squad_attack" => { mu.order_kind = ORDER_ATTACK.into(); mu.order_task_id = target_unit; mu.order_cell = target_cell; }, "squad_stop" => { continue; }, "squad_hold" => { mu.order_kind = ORDER_HOLD.into(); mu.order_cell = u.cell; continue; }, _ => {} }
        if kind != "squad_attack" || u.cell.chebyshev(target_cell) > 1 { let _ = movement::issue_move(world, *uid, dest, data); } assigned += 1;
    }
    let _ = data; Ok(json!({"assigned": assigned, "squad_id": squad_id}))
}

fn do_set_priority(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let uid = cmd.param_u32("unit_id", *cmd.unit_ids.first().unwrap_or(&0)); let Some(u) = world.units.get(&uid).cloned() else { return Err("no unit".into()); }; if u.owner != cmd.player { return Err("not_owner".into()); }
    let work_type = cmd.param_str("work_type"); if !data.work_order().contains(&work_type) { return Err("unknown work".into()); } let max = data.work_priorities.get("max").and_then(|v| v.as_i64()).unwrap_or(4) as i32; let value = cmd.param_i32("priority", cmd.param_i32("value", data.work_default())).clamp(0, max);
    if let Some(mu) = world.units.get_mut(&uid) { mu.priorities.insert(work_type.clone(), value); } Ok(json!({"unit_id": uid, "work_type": work_type, "priority": value}))
}
fn do_set_schedule(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let uid = cmd.param_u32("unit_id", *cmd.unit_ids.first().unwrap_or(&0)); let Some(u) = world.units.get(&uid).cloned() else { return Err("no unit".into()); }; if u.owner != cmd.player { return Err("not_owner".into()); }
    let day_kind = cmd.param_str("day_kind"); let hour = cmd.param_u32("hour", 99); let block = cmd.param_str("block"); let maxh = data.num(&data.schedule, &["hours_per_day"], 24.0) as usize; if hour as usize >= maxh || !data.schedule.get("blocks").and_then(|v| v.get(&block)).is_some() || !data.schedule.get("day_kinds").and_then(|v| v.get(&day_kind)).is_some() { return Err("invalid schedule".into()); }
    if let Some(mu) = world.units.get_mut(&uid) { let mut d = mu.schedule.get(&day_kind).cloned().unwrap_or_else(|| data.schedule_block_template(&day_kind)); if d.len() < maxh { d.resize(maxh, "free".into()); } d[hour as usize] = block.clone(); mu.schedule.insert(day_kind.clone(), d); }
    Ok(json!({"unit_id": uid, "day_kind": day_kind, "hour": hour, "block": block}))
}
fn do_set_weekly(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let uid = cmd.param_u32("unit_id", *cmd.unit_ids.first().unwrap_or(&0)); let Some(u) = world.units.get(&uid).cloned() else { return Err("no unit".into()); }; if u.owner != cmd.player { return Err("not_owner".into()); }
    let week_day = cmd.param_u32("week_day", cmd.param_u32("day_index", 99)); let hour = cmd.param_u32("hour", 99); let block = cmd.param_str("block"); let days = data.days_per_week() as u32; let maxh = data.num(&data.schedule, &["hours_per_day"], 24.0) as usize;
    if week_day >= days || hour as usize >= maxh || !data.schedule.get("blocks").and_then(|v| v.get(&block)).is_some() { return Err("invalid weekly schedule".into()); }
    if let Some(mu) = world.units.get_mut(&uid) { let mut d = mu.weekly_schedule.get(&week_day).cloned().unwrap_or_else(|| data.schedule_block_template(if week_day as u64 == data.weekend_weekday_index() { "weekend" } else { "weekday" })); if d.len() < maxh { d.resize(maxh, "free".into()); } d[hour as usize] = block.clone(); mu.weekly_schedule.insert(week_day, d); }
    Ok(json!({"unit_id": uid, "week_day": week_day, "hour": hour, "block": block}))
}

fn do_travel(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    // Single world: travelling to sector 0 (or no sector given) is simply walking to target_cell.
    let sid = cmd.param_u32("sector_id", 0); if sid != 0 && sid != u32::MAX { return Err("no sector".into()); }
    let target_cell = cmd.params.get("target_cell").and_then(array_cell).unwrap_or(cmd.target_cell); let after = cmd.params.get("after").cloned(); let mut assigned = 0; let mut last_err = String::new();
    for &uid in &cmd.unit_ids { let Some(u) = world.units.get(&uid).cloned() else { continue; }; if u.owner != cmd.player { last_err = "not_owner".into(); continue; }
        if let Some(mu) = world.units.get_mut(&uid) { mu.manual_disarm_sleep(); }
        if target_cell.x < 0 || target_cell.y < 0 { last_err = "bad target".into(); continue; }
        gather::drop_carried(world, uid);
        if u.cell == target_cell && !u.is_moving() { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } assigned += 1; continue; }
        match movement::start_travel(world, uid, 0, target_cell, data) { Ok(()) => { if let Some(a) = after.clone() { if let Some(mu) = world.units.get_mut(&uid) { mu.order_queue.push(QueuedOrder { kind: "after".into(), x: 0, y: 0, params: [("command".to_string(), a)].into_iter().collect() }); } } assigned += 1; }, Err(e) => last_err = e }
    }
    if assigned == 0 { Err(if last_err.is_empty() { "no units".into() } else { last_err }) } else { Ok(json!({"assigned": assigned, "sector_id": 0})) }
}

fn do_time_control(world: &mut WorldState, cmd: &Command) -> Result<Value, String> {
    match cmd.param_str("action").as_str() {
        "pause" => world.clock.paused = true, "resume" => world.clock.paused = false, "toggle_pause" => world.clock.paused = !world.clock.paused,
        "set_speed" => { let s = cmd.param_f64("speed", 1.0); if s <= 0.0 { world.clock.paused = true; } else { world.clock.speed = s.clamp(0.25, 8.0); world.clock.paused = false; } }
        "speed_up" => { world.clock.speed = (world.clock.speed * 2.0).clamp(0.25, 8.0); }, "speed_down" => { world.clock.speed = (world.clock.speed / 2.0).clamp(0.25, 8.0); }, _ => return Err("unknown_time_action".into()),
    }
    Ok(json!({"clock": {"paused": world.clock.paused, "speed": world.clock.speed}}))
}

fn do_explore(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    let sid = cmd.param_u32("sector_id", 0); if sid != 0 && sid != u32::MAX { return Err("no sector".into()); } world.explored.entry(cmd.player).or_default().insert(0); world.update_visibility(cmd.player, data); Ok(json!({"sector_id": 0}))
}

fn dispatch(world: &mut WorldState, cmd: &Command, data: &GameData) -> Result<Value, String> {
    #[cfg(feature = "dev_tools")]
    if let Some(result) = crate::dev_tools::try_handle(world, data, cmd) { return result; }
    match cmd.kind.as_str() {
        ORDER_MOVE | ORDER_ATTACK_MOVE => do_move_kind(world, cmd, &cmd.kind, data),
        ORDER_GATHER | ORDER_HUNT => do_gather_or_hunt(world, cmd, &cmd.kind, data),
        "stop" => { let mut n = 0; for &uid in &cmd.unit_ids { gather::drop_carried(world, uid); if let Some(u) = world.units.get_mut(&uid) { u.manual_disarm_sleep(); u.clear_orders(); n += 1; } } if n == 0 { Err("no units".into()) } else { Ok(json!({"stopped": n})) } },
        "hold_position" => { let mut n = 0; for &uid in &cmd.unit_ids { gather::drop_carried(world, uid); if let Some(u) = world.units.get_mut(&uid) { let cell = u.cell; u.manual_disarm_sleep(); u.clear_orders(); u.order_kind = ORDER_HOLD.into(); u.order_cell = cell; n += 1; } } if n == 0 { Err("no units".into()) } else { Ok(json!({"held": n})) } },
        "patrol" => { let pts: Vec<Cell> = cmd.params.get("points").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(array_cell).collect()).unwrap_or_default(); if pts.is_empty() { return Err("no patrol points".into()); } let mut n = 0; for &uid in &cmd.unit_ids { if !world.units.contains_key(&uid) { continue; } gather::drop_carried(world, uid); if let Some(mu) = world.units.get_mut(&uid) { mu.manual_disarm_sleep(); mu.clear_orders(); mu.patrol_points = pts.clone(); mu.patrol_index = 1 % pts.len(); mu.order_kind = ORDER_MOVE.into(); mu.order_cell = pts[0]; mu.auto_order = false; } if movement::issue_move(world, uid, pts[0], data) { n += 1; } else if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } } if n == 0 { Err("no path".into()) } else { Ok(json!({"assigned": n})) } },
        "attack" => { let target = cmd.target_id; let Some(t) = world.units.get(&target).cloned() else { return Err("no target".into()); }; if t.is_dead() || t.owner == cmd.player { return Err("invalid target".into()); } let mut n = 0; for &uid in &cmd.unit_ids { let Some(u) = world.units.get(&uid).cloned() else { continue; }; if u.owner != cmd.player { continue; } if u.owner == t.owner { continue; } gather::drop_carried(world, uid); if let Some(mu) = world.units.get_mut(&uid) { mu.manual_disarm_sleep(); mu.clear_orders(); mu.order_kind = ORDER_ATTACK.into(); mu.order_task_id = target; mu.order_cell = t.cell; mu.auto_order = false; } if u.cell.chebyshev(t.cell) > 1 { let _ = movement::issue_move(world, uid, t.cell, data); } n += 1; } if n == 0 { Err("no units".into()) } else { Ok(json!({"assigned": n, "target_unit_id": target})) } },
        "build" => do_build(world, cmd, data), "upgrade_building" => do_upgrade_building(world, cmd, data), "assign_build" => do_assign_build(world, cmd, data), "upgrade_colony" => do_upgrade_colony(world, cmd, data), "found_colony" => do_found_colony(world, cmd, data),
        "set_recipe" => do_set_recipe(world, cmd, data), "odd_job" => do_odd_job(world, cmd, data), "teach" => do_teach(world, cmd, data),
        "start_research" | "research" => do_research_start(world, cmd, data), "cancel_research" | "remove_research" => do_research_cancel(world, cmd, data), "move_research" => do_research_move(world, cmd, data),
        "found_settlement" => do_found_settlement(world, cmd, data),
        "explore" => do_explore(world, cmd, data), "travel" => do_travel(world, cmd, data), "time_control" => do_time_control(world, cmd),
        "set_priority" => do_set_priority(world, cmd, data), "set_schedule" => do_set_schedule(world, cmd, data), "set_weekly_block" => do_set_weekly(world, cmd, data),
        "dismantle_building" => do_dismantle(world, cmd, data), "move_building" => do_move_building(world, cmd, data),
        "form_squad" => { if cmd.unit_ids.len() < 2 { return Err("need at least 2 units".into()); } for &uid in &cmd.unit_ids { if world.units.get(&uid).map(|u| u.owner != cmd.player).unwrap_or(true) { return Err("not_owner".into()); } } let sid = squad_sys::form_squad(world, cmd.player, &cmd.unit_ids, false, &cmd.param_str("name"))?; Ok(json!({"squad_id": sid})) },
        "disband_squad" => { let sid = cmd.param_u32("squad_id", cmd.target_id); let Some(sq) = world.squads.get(&sid) else { return Err("no squad".into()); }; if sq.owner != cmd.player { return Err("not_owner".into()); } world.disband_squad(sid); Ok(json!({"squad_id": sid})) },
        "squad_move" | "squad_attack_move" | "squad_attack" | "squad_stop" | "squad_hold" => do_squad_command(world, cmd, &cmd.kind, data),
        "equip_item" => do_equip(world, cmd, data, true), "unequip_item" => do_equip(world, cmd, data, false),
        "destroy_settlement" | "rename_settlement" | "loot_settlement" | "invade_settlement" => do_settlement_action(world, cmd, data, &cmd.kind),
        "send_resources" => Err("logistics_not_implemented".into()), "set_alliance" => Err("alliances_not_implemented".into()),
        other => Err(format!("unknown_command: {other}")),
    }
}

fn do_equip(world: &mut WorldState, cmd: &Command, data: &GameData, equip: bool) -> Result<Value, String> {
    let uid = cmd.param_u32("unit_id", *cmd.unit_ids.first().unwrap_or(&0)); let Some(u) = world.units.get(&uid).cloned() else { return Err("no unit".into()); }; if u.owner != cmd.player { return Err("not_owner".into()); } if u.is_dead() || u.in_combat { return Err("unit busy".into()); }
    if equip { let item_id = cmd.param_str("item_id"); let Some(item) = data.items.get(&item_id).cloned() else { return Err("unknown item".into()); }; let slot = item.slot.clone(); if !["weapon", "armour", "tool", "headwear", "footwear"].contains(&slot.as_str()) { return Err("bad slot".into()); } if !u.equipment.get(&slot).map(|s| s.is_empty()).unwrap_or(true) { return Err("slot occupied".into()); } if data.requirement_failed(&item.requires, u.skill_level(&item.requires.skill)) { return Err("skill too low".into()); } let mut cost = BTreeMap::new(); cost.insert(item_id.clone(), 1.0); if !world.player_pay(cmd.player, &cost) { return Err("item not in stock".into()); } if let Some(mu) = world.units.get_mut(&uid) { mu.equipment.insert(slot.clone(), item_id.clone()); } Ok(json!({"unit_id": uid, "slot": slot, "item_id": item_id})) }
    else { let slot = cmd.param_str("slot"); let Some(item_id) = u.equipment.get(&slot).cloned() else { return Err("bad slot".into()); }; if item_id.is_empty() { return Err("slot empty".into()); } if let Some(mu) = world.units.get_mut(&uid) { mu.equipment.insert(slot.clone(), String::new()); } world.player_add_stock(cmd.player, &item_id, 1.0); Ok(json!({"unit_id": uid, "slot": slot, "item_id": item_id})) }
}

fn do_settlement_action(world: &mut WorldState, cmd: &Command, data: &GameData, kind: &str) -> Result<Value, String> {
    let cid_param = cmd.param_u32("colony_id", 0); let sid_param = cmd.param_u32("sector_id", u32::MAX);
    let colony_id = if cid_param != 0 { Some(cid_param) } else if sid_param != u32::MAX { world.colony_in_sector(sid_param) } else { cmd.target_id.checked_sub(0).filter(|id| world.colonies.contains_key(id)) };
    let Some(cid) = colony_id else { return Err("no colony".into()); }; let Some(c) = world.colonies.get(&cid).cloned() else { return Err("no colony".into()); };
    match kind {
        "rename_settlement" => { if c.owner != cmd.player { return Err("not_owner".into()); } let max = data.settlement_actions.get("rename").and_then(|v| v.get("max_length")).and_then(|v| v.as_u64()).unwrap_or(28) as usize; let name = cmd.param_str("name").chars().take(max).collect::<String>(); if name.trim().is_empty() { return Err("empty name".into()); } if let Some(cm) = world.colonies.get_mut(&cid) { cm.name = name.clone(); } Ok(json!({"colony_id": cid, "name": name})) }
        "destroy_settlement" => { if c.owner != cmd.player { return Err("not_owner".into()); } let bids: Vec<u32> = world.buildings.values().filter(|b| b.colony_id == cid).map(|b| b.id).collect(); for bid in bids { remove_building(world, bid); } let task_ids: Vec<u32> = world.work_tasks.values().filter(|t| t.colony_id == cid).map(|t| t.id).collect(); for id in task_ids { world.work_tasks.remove(&id); } for u in world.units.values_mut() { if u.colony_id == cid { u.colony_id = 0; } } world.colonies.remove(&cid); Ok(json!({"colony_id": cid})) }
        "loot_settlement" => { if c.owner == cmd.player { return Err("not foreign".into()); } let share = data.settlement_actions.get("loot").and_then(|v| v.get("share")).and_then(|v| v.as_f64()).unwrap_or(0.2); let Some(home) = world.player_colonies(cmd.player).into_iter().min_by_key(|x| x.id).map(|x| x.id) else { return Err("no own colony".into()); }; let mut looted = Map::new(); let mut transfers = Vec::new(); if let Some(cm) = world.colonies.get_mut(&cid) { for (res, amount) in cm.stock.iter_mut() { if *amount > 0.0 { let take = (*amount * share).max(0.0); *amount -= take; if take > 0.0 { looted.insert(res.clone(), json!(take)); transfers.push((res.clone(), take)); } } } } if let Some(h) = world.colonies.get_mut(&home) { for (res, take) in transfers { h.add_stock(&res, take); } } Ok(json!({"colony_id": cid, "looted": looted})) }
        "invade_settlement" => { if c.owner == cmd.player { return Err("not foreign".into()); } let defenders: Vec<u32> = world.units.values().filter(|u| u.owner == c.owner && u.sector_id == c.sector_id && !u.is_dead()).map(|u| u.id).collect(); if defenders.is_empty() { return Err("no defenders".into()); } let mut n = 0; for &uid in &cmd.unit_ids { if world.units.get(&uid).map(|u| u.owner != cmd.player).unwrap_or(true) { continue; } if let Some(nearest) = world.units.get(&uid).map(|u| defenders.iter().copied().min_by_key(|d| world.units.get(d).map(|x| x.cell.chebyshev(u.cell)).unwrap_or(i32::MAX))).flatten() { let cell = world.units.get(&nearest).map(|u| u.cell).unwrap_or(c.cell); let Some(u) = world.units.get(&uid).cloned() else { continue; }; gather::drop_carried(world, uid); if let Some(mu) = world.units.get_mut(&uid) { mu.manual_disarm_sleep(); mu.clear_orders(); mu.order_kind = ORDER_ATTACK.into(); mu.order_task_id = nearest; mu.order_cell = cell; mu.auto_order = false; } if u.cell.chebyshev(cell) > 1 { let _ = movement::issue_move(world, uid, cell, data); } n += 1; } } Ok(json!({"assigned": n, "colony_id": cid})) }
        _ => Err("unknown settlement action".into()),
    }
}

/// Executes a command through the authority layer and records its public JSON result.
pub fn execute(world: &mut WorldState, data: &GameData, cmd: &Command) -> Value {
    let result = if let Err(e) = authorize(world, cmd) { resp(cmd, Err(e)) } else { let r = dispatch(world, cmd, data); resp(cmd, r) };
    world.last_result = Some(result.clone()); world.command_results.push(result.clone()); if world.command_results.len() > 256 { world.command_results.remove(0); } result
}

/// Runs commands whose execute_tick has arrived, sorted by (execute_tick, player, seq).
pub fn process_due_commands(world: &mut WorldState, data: &GameData) {
    let now = world.tick; let mut due: Vec<Command> = Vec::new(); let mut rest: Vec<Command> = Vec::new();
    for cmd in world.command_queue.drain(..) { if cmd.execute_tick.unwrap_or(now) <= now { due.push(cmd); } else { rest.push(cmd); } } world.command_queue = rest;
    due.sort_by_key(|c| (c.execute_tick.unwrap_or(0), c.player, c.seq));
    for cmd in due { if cmd.execute_tick.unwrap_or(now) < now { let mut obj = Map::new(); obj.insert("type".into(), json!(cmd.kind)); obj.insert("player".into(), json!(cmd.player)); obj.insert("ok".into(), json!(false)); obj.insert("reason".into(), json!("late_command")); let res = Value::Object(obj); world.last_result = Some(res.clone()); world.command_results.push(res); } else { let _ = execute(world, data, &cmd); } }
}

/// JSON query for Unity/UI: available high-level actions in a sector for a player.
pub fn query_actions(world: &WorldState, data: &GameData, player: u32, sector_id: u32) -> Vec<Value> {
    let sector_id = if sector_id == u32::MAX { 0 } else { sector_id };
    let mut out = Vec::new(); let own_units: Vec<u32> = world.units.values().filter(|u| u.owner == player && u.sector_id == sector_id && !u.is_dead()).map(|u| u.id).collect();
    if !own_units.is_empty() { out.push(json!({"type": "move", "unit_ids": own_units, "group": "orders"})); out.push(json!({"type": "stop", "unit_ids": own_units, "group": "orders"})); out.push(json!({"type": "hold_position", "unit_ids": own_units, "group": "orders"})); out.push(json!({"type": "gather", "unit_ids": own_units, "group": "orders"})); if world.has_tech(player, "hunting") { out.push(json!({"type": "hunt", "unit_ids": own_units, "group": "orders"})); } }
    for c in world.player_colonies(player).into_iter().filter(|c| c.sector_id == sector_id) {
        let buildable: Vec<Value> = data.buildings.iter().filter(|(_, b)| b.buildable && (b.requires_tech.is_empty() || world.has_tech(player, &b.requires_tech))).map(|(id, b)| json!({"id": id, "title": b.title, "cost": b.cost, "affordable": c.can_afford(&b.cost)})).collect(); out.push(json!({"type": "build", "colony_id": c.id, "options": buildable, "group": "colony"}));
        let own = world.units.values().filter(|u| u.owner == player && u.is_colonist()).map(|u| json!({"id": u.id, "name": u.name, "sector_id": u.sector_id, "cell": [u.cell.x, u.cell.y], "order": u.order_kind, "satiety": u.satiety, "sleep_debt": u.sleep_debt, "skills": u.skills})).collect::<Vec<_>>(); out.push(json!({"type": "colonists", "colonists": own, "group": "colony"}));
        let queued = world.research_queue.get(&player).cloned().unwrap_or_default(); let techs: Vec<Value> = data.techs.iter().filter(|(id, t)| !world.has_tech(player, id) && !queued.contains(id) && t.requires.iter().all(|r| world.has_tech(player, r))).map(|(id, t)| json!({"id": id, "title": t.title, "cost": t.cost, "time": t.time, "affordable": world.player_can_pay(player, &t.cost)})).collect(); out.push(json!({"type": "research", "active": queued.first(), "queue": queued, "options": techs, "group": "research"}));
    }
    out
}

/// Compact state for uGUI (stocks, clock, colonies, local units/buildings, research). This is an
/// additive FFI helper: snapshots stay the only rendering contract and no Rust pointers escape.
/// Human-readable current/planned action for the dev overlay above a colonist.
fn unit_activity_label(world: &WorldState, u: &Unit, data: &GameData) -> String {
    if u.is_dead() { return "мёртв".into(); }
    if u.forced_sleep && u.order_kind != ORDER_SLEEP { return "принудительный сон".into(); }
    let target = if u.order_cell.x >= 0 { format!(" ({},{})", u.order_cell.x, u.order_cell.y) } else { String::new() };
    let base = match u.order_kind.as_str() {
        ORDER_GATHER => {
            let res = world.planet.sector(u.sector_id).and_then(|s| s.cell(u.order_cell.x, u.order_cell.y)).map(|c| c.resource.clone()).unwrap_or_default();
            let title = data.resources.get(&res).map(|r| r.title.clone()).filter(|t| !t.is_empty()).unwrap_or(res);
            if title.is_empty() { "добыча".into() } else { format!("добыча: {title}") }
        }
        ORDER_BUILD => "стройка".into(), ORDER_PRODUCE => "производство".into(),
        ORDER_MOVE => if !u.patrol_points.is_empty() { "патруль".into() } else { format!("идёт{target}") },
        ORDER_ATTACK_MOVE => "атака-марш".into(), ORDER_ATTACK => "атака".into(), ORDER_EAT => "еда".into(),
        ORDER_SLEEP => "сон".into(), ORDER_REST => "отдых".into(), ORDER_HOLD => "удержание".into(),
        ORDER_ODD_JOB => if u.order_job.is_empty() { "подработка".into() } else { format!("подработка: {}", u.order_job) },
        ORDER_TRAVEL => "путь".into(), ORDER_MINE => "добыча у шахты".into(), ORDER_HAUL | ORDER_FORAGE_HAUL | ORDER_CARRY => "переноска груза".into(),
        ORDER_HUNT | ORDER_HUNT_HAUL => "охота".into(), ORDER_TEACH => "обучение".into(),
        "" => if u.is_moving() { "движение".into() } else if u.auto_pause_ticks > 0 { "пауза после приказа".into() } else { "свободен".into() },
        other => other.to_string(),
    };
    if u.auto_order && !u.order_kind.is_empty() { format!("{base} · авто") } else { base }
}

pub fn ui_state_json(world: &WorldState, data: &GameData, player: u32, sector_id: u32) -> Value {
    let sector_id = if sector_id == u32::MAX { 0 } else { sector_id };
    let stock: BTreeMap<String, f64> = data.resources.keys().map(|r| (r.clone(), world.player_stock_of(player, r))).collect();
    let colonies: Vec<Value> = world.colonies.values().map(|c| json!({
        "id": c.id, "owner": c.owner, "sector_id": c.sector_id, "name": c.name, "stage": c.stage,
        "population": c.population, "fertility": c.fertility, "cell": [c.cell.x, c.cell.y],
        "stock": c.stock, "faction": world.player_factions.get(&c.owner).cloned().unwrap_or_else(|| "human".into())
    })).collect();
    let buildings: Vec<Value> = world.buildings.values().filter(|b| b.sector_id == sector_id).map(|b| json!({
        "id": b.id, "colony_id": b.colony_id, "type_id": b.type_id, "sector_id": b.sector_id, "cell": [b.cell.x, b.cell.y],
        "footprint": b.footprint, "rotation_step": b.rotation_step, "complete": b.complete, "work_done": b.work_done,
        "work_required": b.work_required, "recipe_id": b.recipe_id, "idle_reason": b.idle_reason,
        "recipe_progress": b.recipe_progress, "exhausted": b.exhausted, "worker_slots": b.worker_slots,
        "storage_slots": b.storage_slots, "storage": b.storage,
        "owner": world.colonies.get(&b.colony_id).map(|c| c.owner).unwrap_or(0)
    })).collect();
    let units: Vec<Value> = world.units.values().filter(|u| u.sector_id == sector_id).map(|u| json!({
        "id": u.id, "owner": u.owner, "name": u.name, "gender": u.gender, "age": u.age, "type_id": u.type_id,
        "colony_id": u.colony_id, "sector_id": u.sector_id, "squad_id": u.squad_id, "cell": [u.cell.x, u.cell.y],
        "hp": u.hp, "max_hp": u.max_hp, "satiety": u.satiety, "joy": u.joy, "sleep_debt": u.sleep_debt,
        "order_kind": u.order_kind, "order_cell": [u.order_cell.x, u.order_cell.y], "order_task_id": u.order_task_id,
        "order_job": u.order_job, "order_skill": u.order_skill, "auto_order": u.auto_order,
        "auto_pause_ticks": u.auto_pause_ticks, "forced_sleep": u.forced_sleep, "in_combat": u.in_combat,
        "skills": u.skills, "equipment": u.equipment, "priorities": u.priorities, "schedule": u.schedule,
        "carry_type": u.carry_type, "carry_amount": u.carry_amount, "carry_capacity": u.carry_capacity,
        "activity": unit_activity_label(world, u, data), "path": u.micro_path.iter().map(|m| [m.x, m.y]).collect::<Vec<_>>()
    })).collect();
    let queue = world.research_queue.get(&player).cloned().unwrap_or_default(); let active = queue.first().cloned().unwrap_or_default();
    let research_progress = world.research.get(&player).and_then(|r| r.get(&active)).copied().unwrap_or(0.0);
    let techs: Vec<String> = world.techs.get(&player).map(|t| t.iter().cloned().collect()).unwrap_or_default();
    let squads: Vec<Value> = world.squads.values().filter(|s| s.sector_id == sector_id).map(|s| json!({
        "id": s.id, "owner": s.owner, "sector_id": s.sector_id, "leader_id": s.leader_id,
        "member_ids": s.member_ids, "cell": [s.cell.x, s.cell.y], "order_kind": s.order_kind,
        "order_cell": [s.order_cell.x, s.order_cell.y], "target_unit_id": s.target_unit_id,
        "in_combat": s.in_combat, "auto_formed": s.auto_formed, "name": s.name
    })).collect();
    let ticks_per_day = data.ticks_per_day().max(1); let day = world.tick / ticks_per_day; let hour = ((world.tick % ticks_per_day) * 24 / ticks_per_day) as u32;
    json!({
        "tick": world.tick, "hash": format!("{:016x}", world.state_hash()), "player": player, "sector_id": sector_id,
        "day": day + 1, "hour": hour, "ticks_per_day": ticks_per_day, "tick_rate": data.tick_rate(),
        "clock": {"paused": world.clock.paused, "speed": world.clock.speed},
        "stock": stock, "colonies": colonies, "buildings": buildings, "units": units, "squads": squads,
        "research": {"queue": queue, "active": active, "progress": research_progress, "techs": techs},
        "resources_meta": data.resources.iter().map(|(id, r)| (id.clone(), json!({"title": r.title, "kind": r.kind, "color": r.color}))).collect::<BTreeMap<_, _>>(),
        "buildings_meta": data.buildings.iter().map(|(id, b)| (id.clone(), json!({"title": b.title, "description": b.description, "footprint": b.footprint, "cost": b.cost, "radius": b.radius, "worker_slots": b.worker_slots, "requires_tech": b.requires_tech, "buildable": b.buildable, "default_recipe": b.default_recipe}))).collect::<BTreeMap<_, _>>(),
        "techs_meta": data.techs.iter().map(|(id, t)| (id.clone(), json!({"title": t.title, "cost": t.cost, "time": t.time, "requires": t.requires, "effects": t.effects}))).collect::<BTreeMap<_, _>>()
    })
}
