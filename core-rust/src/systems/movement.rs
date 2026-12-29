//! Micro-grid movement: units walk from micro cell to micro cell along an A* path over the
//! 480x360 micro grid that subdivides the 160x120 macro world. Occupied micro cells and blocking
//! buildings are routed around; units re-route when their next micro cell becomes occupied.
use crate::commands::Command;
use crate::data::GameData;
use crate::pathfinding::{self, PathOptions};
use crate::world::*;

pub fn path_options(data: &GameData) -> PathOptions {
    let diag = data.config.get("pathfinding").and_then(|v| v.get("diagonal")).and_then(|v| v.as_bool()).unwrap_or(true);
    PathOptions { max_climb: data.config.get("pathfinding").and_then(|v| v.get("max_climb")).and_then(|v| v.as_i64()).unwrap_or(1) as i32,
        climb_cost_penalty: data.config.get("pathfinding").and_then(|v| v.get("climb_cost_penalty")).and_then(|v| v.as_f64()).unwrap_or(0.5),
        diagonal: diag, ..PathOptions::default() }
}

/// Issue a move to the macro cell `goal`. The path is resolved to a free micro cell of that macro
/// (or the nearest free neighbour macro when the goal itself is blocked); the unit walks the
/// micro path one 1/3-macro step at a time, occupying one micro cell.
pub fn issue_move(world: &mut WorldState, unit_id: u32, goal: Cell, data: &GameData) -> bool {
    let Some(u) = world.units.get(&unit_id).cloned() else { return false; };
    if u.is_dead() { return false; }
    let Some(sector) = world.planet.sector(u.sector_id) else { return false; };
    // Units pass through each other while walking: transit ignores unit occupancy. Destination selection
    // inside find_path_result still avoids occupied micro cells, so a stopped unit picks a free position.
    let mut opts = path_options(data); opts.allow_occupied_goal = true; opts.ignore_occupancy = true;
    let occ = pathfinding::build_occupancy(world, unit_id);
    let start_micro = unit_micro(&u);
    if u.is_moving() {
        let cur_goal_macro = u.micro_path.last().map(|m| macro_of_micro(*m));
        if cur_goal_macro == Some(goal) { if let Some(mu) = world.units.get_mut(&unit_id) { mu.blocked_ticks = 0; } return true; }
        // Re-plan from the next micro step so the unit keeps its momentum where possible.
        let next_micro = u.micro_path[0];
        let res = pathfinding::find_path_result(sector, &occ, next_micro, goal, &opts);
        if res.found {
            if let Some(mu) = world.units.get_mut(&unit_id) {
                let mut path = vec![next_micro]; path.extend(res.path);
                mu.micro_path = path; mu.blocked_ticks = 0;
                return true;
            }
        }
    }
    let res = pathfinding::find_path_result(sector, &occ, start_micro, goal, &opts);
    if !res.found { return false; }
    if let Some(mu) = world.units.get_mut(&unit_id) {
        mu.micro_path = res.path.clone(); mu.move_progress = 0.0; mu.blocked_ticks = 0;
        if mu.micro_path.is_empty() && mu.is_move_order() {
            // Already standing on the goal macro: arrive immediately.
            if mu.order_kind == ORDER_TRAVEL { mu.travel_target_sector = -1; mu.travel_target_cell = Cell::new(-1, -1); }
            mu.order_kind.clear(); mu.order_cell = Cell::new(-1, -1);
        }
    }
    true
}

fn travel_arrived(u: &Unit) -> bool {
    if u.order_kind != ORDER_TRAVEL || u.sector_id as i32 != u.travel_target_sector { return false; }
    if u.travel_target_cell.x < 0 { return true; }
    u.cell == u.travel_target_cell && u.micro_path.is_empty()
}

/// Single-world travel: there is only sector 0, so travelling means walking to the target cell.
pub fn start_travel(world: &mut WorldState, uid: u32, target_sector: u32, target_cell: Cell, data: &GameData) -> Result<(), String> {
    if target_sector != 0 && target_sector != u32::MAX { return Err("no sector".into()); }
    let Some(u) = world.units.get(&uid).cloned() else { return Err("no unit".into()); };
    if target_cell.x < 0 || target_cell.y < 0 { return Err("bad target".into()); }
    if u.cell == target_cell && !u.is_moving() { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return Ok(()); }
    if let Some(mu) = world.units.get_mut(&uid) {
        mu.clear_orders(); mu.order_kind = ORDER_TRAVEL.into(); mu.travel_target_sector = 0; mu.travel_target_cell = target_cell; mu.order_cell = target_cell; mu.auto_order = false;
    }
    if issue_move(world, uid, target_cell, data) { Ok(()) } else { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } Err("no path".into()) }
}

fn finish_travel(world: &mut WorldState, uid: u32, data: &GameData) {
    if let Some(mu) = world.units.get_mut(&uid) {
        mu.micro_path.clear(); mu.move_progress = 0.0; mu.blocked_ticks = 0; mu.travel_target_sector = -1; mu.travel_target_cell = Cell::new(-1, -1); mu.order_kind.clear(); mu.order_cell = Cell::new(-1, -1);
        mu.render_pos = micro_world_pos(unit_micro(mu));
    }
    let _ = take_queued_order(world, uid, data);
}

fn start_manual_move_pause(u: &mut Unit, finished_kind: &str) { if finished_kind == ORDER_MOVE && !u.auto_order && u.patrol_points.is_empty() { u.auto_pause_ticks = AUTO_PAUSE_TICKS; } }

fn take_queued_order(world: &mut WorldState, uid: u32, data: &GameData) -> bool {
    for _ in 0..16 {
        let Some(mu) = world.units.get_mut(&uid) else { return false; };
        if mu.order_queue.is_empty() { return false; }
        let next = mu.order_queue.remove(0); mu.auto_order = false;
        if next.kind == "after" {
            if let Some(raw) = next.params.get("command") { if let Some(cmd) = Command::from_value(raw) { let res = crate::commands::execute(world, data, &cmd); if res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) { if let Some(u2) = world.units.get_mut(&uid) { if u2.order_kind == ORDER_MOVE && !u2.is_moving() { u2.order_kind.clear(); u2.order_cell = Cell::new(-1, -1); } } return true; } } }
            continue;
        }
        let cell = Cell::new(next.x, next.y);
        if next.kind == ORDER_HOLD { if let Some(u2) = world.units.get_mut(&uid) { u2.order_kind = ORDER_HOLD.into(); u2.order_cell = u2.cell; } return true; }
        if next.kind == ORDER_GATHER { if let Some(u2) = world.units.get_mut(&uid) { u2.order_kind = ORDER_GATHER.into(); u2.order_cell = cell; } return true; }
        let cur = world.units.get(&uid).map(|u| u.cell).unwrap_or(cell);
        if cur == cell { continue; }
        if let Some(u2) = world.units.get_mut(&uid) { u2.order_kind = next.kind.clone(); u2.order_cell = cell; }
        if issue_move(world, uid, cell, data) { return true; }
    }
    false
}

fn try_reroute(world: &mut WorldState, uid: u32, data: &GameData) -> i32 {
    let Some(u) = world.units.get(&uid).cloned() else { return 0; }; if u.micro_path.is_empty() { return 0; }
    let blocked = u.micro_path[0]; let goal_macro = macro_of_micro(*u.micro_path.last().unwrap());
    let Some(sector) = world.planet.sector(u.sector_id) else { return 0; };
    let start = unit_micro(&u);
    let occ = pathfinding::build_occupancy(world, uid);
    let mut opts = path_options(data); opts.allow_occupied_goal = true; opts.ignore_occupancy = true;
    let res = pathfinding::find_path_result(sector, &occ, start, goal_macro, &opts);
    if !res.found { return 0; }
    if res.path.is_empty() {
        if let Some(mu) = world.units.get_mut(&uid) { mu.micro_path.clear(); mu.move_progress = 0.0; mu.blocked_ticks = 0; }
        return 2;
    }
    if res.path[0] == blocked { return 0; }
    if let Some(mu) = world.units.get_mut(&uid) { mu.micro_path = res.path; mu.move_progress = 0.0; mu.blocked_ticks = 0; }
    1
}

/// Continuous render position: current micro centre lerped toward the next micro centre by
/// `move_progress` (clamped to [0,1]); standing units sit exactly on their micro cell centre.
fn micro_render_pos(u: &Unit) -> (f64, f64) {
    let (cx, cy) = micro_world_pos(unit_micro(u));
    if u.micro_path.is_empty() { return (cx, cy); }
    let (nx, ny) = micro_world_pos(u.micro_path[0]);
    let t = if u.move_progress.is_finite() { u.move_progress.clamp(0.0, 1.0) } else { 0.0 };
    (cx + (nx - cx) * t, cy + (ny - cy) * t)
}

fn write_unit(world: &mut WorldState, u: &Unit) {
    if let Some(mu) = world.units.get_mut(&u.id) {
        mu.cell = u.cell; mu.mx = u.mx; mu.my = u.my; mu.micro_path = u.micro_path.clone(); mu.move_progress = u.move_progress; mu.blocked_ticks = u.blocked_ticks;
        mu.auto_pause_ticks = u.auto_pause_ticks; mu.sector_id = u.sector_id; mu.render_pos = u.render_pos;
        mu.travel_target_sector = u.travel_target_sector; mu.travel_target_cell = u.travel_target_cell;
    }
}

pub fn tick(world: &mut WorldState, dt: f64, data: &GameData) {
    let ids: Vec<u32> = world.units.keys().copied().collect();
    // Large colonies constantly squeeze through the same colony cells. Limit path re-plans per tick and
    // stagger each unit's retry tick so 60+ blocked colonists do not all run A* in the same frame.
    let mut reroute_budget = 3i32;
    for uid in ids {
        if !world.units.contains_key(&uid) { continue; }
        let patrol_goal = world.units.get(&uid).filter(|u| !u.is_moving() && u.order_kind.is_empty() && !u.patrol_points.is_empty()).map(|u| { let idx = u.patrol_index % u.patrol_points.len(); (u.patrol_points[idx], (idx + 1) % u.patrol_points.len()) });
        if let Some((goal, next_idx)) = patrol_goal {
            if let Some(mu) = world.units.get_mut(&uid) { mu.patrol_index = next_idx; mu.order_kind = ORDER_MOVE.into(); mu.order_cell = goal; }
            if !issue_move(world, uid, goal, data) { if let Some(mu) = world.units.get_mut(&uid) { mu.order_kind.clear(); mu.order_cell = Cell::new(-1, -1); } }
        }
        step_unit(world, uid, dt, data, &mut reroute_budget);
    }
}

fn step_unit(world: &mut WorldState, uid: u32, dt: f64, data: &GameData, reroute_budget: &mut i32) {
    let Some(mut u) = world.units.get(&uid).cloned() else { return; };
    if u.auto_pause_ticks > 0 { u.auto_pause_ticks -= 1; }
    if u.is_dead() { u.render_pos = micro_world_pos(unit_micro(&u)); write_unit(world, &u); return; }
    if u.micro_path.is_empty() {
        // If two units came to rest in the same micro position, only the higher id steps aside to a
        // nearby free micro cell (the lower id keeps the spot). This prevents identical stop positions
        // while still allowing units to walk through each other in transit.
        let here = unit_micro(&u);
        let occupied_by_lower = world.units.values().any(|o| o.id != uid && !o.is_dead() && o.id < uid && unit_micro(o) == here);
        if occupied_by_lower && issue_move(world, uid, u.cell, data) { if let Some(nu) = world.units.get(&uid).cloned() { u = nu; } }
    }
    if u.micro_path.is_empty() {
        if u.order_kind == ORDER_TRAVEL {
            if u.travel_target_cell.x >= 0 && u.cell != u.travel_target_cell {
                u.render_pos = micro_world_pos(unit_micro(&u)); write_unit(world, &u);
                if issue_move(world, uid, u.travel_target_cell, data) { if let Some(mu) = world.units.get_mut(&uid) { mu.order_cell = u.travel_target_cell; mu.travel_target_sector = 0; mu.travel_target_cell = u.travel_target_cell; } return; }
                finish_travel(world, uid, data); return;
            }
            write_unit(world, &u); finish_travel(world, uid, data); return;
        }
        if matches!(u.order_kind.as_str(), ORDER_MOVE | ORDER_ATTACK_MOVE) && u.order_cell.x >= 0 && u.order_cell == u.cell {
            let manual = !u.auto_order && u.patrol_points.is_empty() && u.order_kind == ORDER_MOVE;
            u.order_kind.clear(); u.order_cell = Cell::new(-1, -1);
            if manual { u.auto_pause_ticks = AUTO_PAUSE_TICKS; }
        }
        u.render_pos = micro_world_pos(unit_micro(&u));
        write_unit(world, &u); return;
    }
    let terrain = world.planet.sector(u.sector_id).and_then(|s| s.cell(u.cell.x, u.cell.y)).map(|c| c.terrain.clone()).unwrap_or_default();
    let speed_mult = data.terrain.get(&terrain).and_then(|v| v.get("move_cost_mult")).and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.1, 1.0);
    // One micro step is 1/3 of a macro cell, so progress accumulates 3x faster than macro speed.
    u.move_progress += u.speed * speed_mult * dt * MICRO as f64;
    let mut guard = 0; let max_units = data.max_units_per_cell();
    while u.move_progress >= 1.0 && !u.micro_path.is_empty() && guard < 64 {
        guard += 1;
        let next = u.micro_path[0]; let next_macro = macro_of_micro(next);
        let Some(ncell) = world.planet.sector(u.sector_id).and_then(|s| s.cell(next_macro.x, next_macro.y)).cloned() else { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; };
        let blocked_by_building = ncell.occupant_kind == "building";
        if !ncell.passable || blocked_by_building {
            u.blocked_ticks += 1; u.move_progress = 1.0;
            let stagger = 4 + (uid % 8) as i32;
            let due = u.blocked_ticks >= stagger && ((u.blocked_ticks - stagger) % 4 == 0);
            if due && *reroute_budget > 0 {
                *reroute_budget -= 1;
                write_unit(world, &u);
                let outcome = try_reroute(world, uid, data);
                let Some(newu) = world.units.get(&uid).cloned() else { return; };
                u = newu;
                if outcome != 0 { u.blocked_ticks = 0; }
                break;
            }
            break;
        }
        // Enter the next micro cell; macro-cell occupancy lists follow the macro cell change.
        if u.cell != next_macro {
            if let Some(sec) = world.planet.sector_mut(u.sector_id) {
                if let Some(c) = sec.cell_mut(u.cell.x, u.cell.y) { c.remove_unit(uid); }
                if let Some(c) = sec.cell_mut(next_macro.x, next_macro.y) { c.add_unit(uid, max_units); }
            }
        }
        u.set_micro(next);
        u.micro_path.remove(0); u.move_progress -= 1.0; u.blocked_ticks = 0;
    }
    if u.micro_path.is_empty() && u.move_progress >= 1.0 { u.move_progress = 0.0; }
    u.render_pos = micro_render_pos(&u);
    write_unit(world, &u);
    if u.micro_path.is_empty() && u.is_move_order() {
        if travel_arrived(&u) { finish_travel(world, uid, data); return; }
        let finished_kind = u.order_kind.clone();
        if !take_queued_order(world, uid, data) {
            if let Some(mu) = world.units.get_mut(&uid) {
                if finished_kind == ORDER_MOVE { start_manual_move_pause(mu, ORDER_MOVE); }
                mu.order_kind.clear(); mu.order_cell = Cell::new(-1, -1); mu.travel_target_sector = -1; mu.travel_target_cell = Cell::new(-1, -1);
            }
        }
    }
}
