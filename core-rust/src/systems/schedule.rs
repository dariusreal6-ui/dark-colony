//! Automatic colonist behaviour: editable 24h schedule, work priorities, forced-sleep hysteresis
//! (>0.85 starts, <=0.45 releases) and the 100-tick pause after a final manual MOVE.
use crate::data::GameData;
use crate::systems::{movement, production, tech};
use crate::world::*;

pub const CRITICAL_NEED: f64 = 0.85;
pub const FORCED_SLEEP_RELEASE: f64 = 0.45;

pub fn block_at_tick(u: &Unit, tick: u64, data: &GameData) -> Option<String> {
    if u.schedule.is_empty() && u.weekly_schedule.is_empty() { return None; }
    let ticks_per_day = data.ticks_per_day(); let hours = 24usize; let per_hour = (ticks_per_day / hours as u64).max(1);
    let hour = ((tick % ticks_per_day) / per_hour).min(23) as usize; let day = tick / ticks_per_day; let days = data.days_per_week(); let idx = (day % days) as u32;
    if let Some(w) = u.weekly_schedule.get(&idx) { if w.len() == hours { return w.get(hour).cloned(); } }
    let kind = if day % days == data.weekend_weekday_index() % days { "weekend" } else { "weekday" };
    let template = u.schedule.get(kind).cloned().unwrap_or_else(|| data.schedule_block_template(kind));
    template.get(hour).cloned()
}
fn is_work_kind(kind: &str) -> bool { matches!(kind, ORDER_GATHER | ORDER_BUILD | ORDER_PRODUCE | ORDER_ODD_JOB | ORDER_MINE | ORDER_HAUL | ORDER_CARRY | ORDER_FORAGE_HAUL | ORDER_HUNT | ORDER_HUNT_HAUL) }
fn order_matches_block(u: &Unit, block: &str) -> bool {
    if u.order_kind == ORDER_EAT { return true; }
    match block { BLOCK_SLEEP => u.order_kind == ORDER_SLEEP, BLOCK_REST => u.order_kind == ORDER_REST, BLOCK_WORK => is_work_kind(&u.order_kind), BLOCK_FREE => u.order_kind.is_empty() && !u.is_moving() && u.patrol_points.is_empty() && u.order_queue.is_empty(), _ => true }
}
fn skill_ok(u: &Unit, res: &str, data: &GameData) -> bool {
    let Some(def) = data.resources.get(res) else { return false; }; let level = u.skill_level(&def.requires.skill); !data.requirement_failed(&def.requires, level)
}
fn sector_res_cell(world: &WorldState, sector_id: u32, cell: Cell) -> Option<&crate::world::SectorCell> { world.planet.sector(sector_id)?.cell(cell.x, cell.y) }
fn colony_for(world: &WorldState, u: &Unit) -> Option<Colony> {
    if let Some(c) = world.colonies.get(&u.colony_id) { return Some(c.clone()); }
    world.colonies.values().find(|c| c.owner == u.owner && c.sector_id == u.sector_id).cloned()
}
fn try_start(world: &mut WorldState, uid: u32, kind: &str, cell: Cell, task: u32, job: &str, skill: &str, data: &GameData) -> bool {
    let Some(u) = world.units.get(&uid).cloned() else { return false; };
    if let Some(mu) = world.units.get_mut(&uid) { mu.order_kind = kind.into(); mu.order_cell = cell; mu.order_task_id = task; mu.order_job = job.into(); mu.order_skill = skill.into(); mu.auto_order = true; mu.forced_sleep = false; }
    if u.cell.chebyshev(cell) > 1 { if !movement::issue_move(world, uid, cell, data) { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return false; } }
    true
}
fn go_to_colony(world: &mut WorldState, uid: u32, kind: &str, data: &GameData) -> bool {
    let Some(u) = world.units.get(&uid).cloned() else { return false; }; let Some(c) = colony_for(world, &u) else { return false; };
    try_start(world, uid, kind, c.cell, c.id, "", "", data)
}

fn current_work_type(world: &WorldState, u: &Unit, data: &GameData) -> String {
    match u.order_kind.as_str() {
        ORDER_GATHER => { let res = sector_res_cell(world, u.sector_id, u.order_cell).map(|c| c.resource.as_str()).unwrap_or(""); if res == "berries" { "foraging".into() } else { "mining".into() } },
        ORDER_MINE | ORDER_HAUL => "mining".into(), ORDER_BUILD => "construction".into(), ORDER_FORAGE_HAUL => "foraging".into(), ORDER_HUNT | ORDER_HUNT_HAUL => "hunting".into(),
        ORDER_ODD_JOB => if u.order_job == "odd_clean" { "clean".into() } else { "haul".into() }, ORDER_CARRY => "haul".into(),
        ORDER_PRODUCE => { let skill = world.buildings.get(&u.order_task_id).and_then(|b| production::recipe_of(b, data)).map(|r| r.requires.skill.as_str()).unwrap_or(""); match skill { "crafting" => "crafting".into(), "plants" => "plants".into(), "cooking" => "cooking".into(), "intellectual" => "research".into(), "medicine" => "medicine".into(), "animals" => "animals".into(), _ => String::new() } },
        _ => String::new(),
    }
}
fn auto_order_valid(world: &WorldState, uid: u32, block: &str, data: &GameData) -> bool {
    let Some(u) = world.units.get(&uid) else { return false; };
    let base_ok = match u.order_kind.as_str() {
        ORDER_SLEEP => block == BLOCK_SLEEP && world.colonies.get(&u.order_task_id).map(|c| c.owner == u.owner).unwrap_or(false),
        ORDER_REST => block == BLOCK_REST && world.colonies.get(&u.order_task_id).map(|c| c.owner == u.owner).unwrap_or(false),
        ORDER_GATHER => { let good = block == BLOCK_WORK && sector_res_cell(world, u.sector_id, u.order_cell).map(|c| c.has_resource() && world.is_resource_unlocked(&c.resource, data, u.owner) && skill_ok(u, &c.resource, data)).unwrap_or(false); if !good { false } else { let res = &sector_res_cell(world, u.sector_id, u.order_cell).unwrap().resource; let target = data.resources.get(res).map(|d| d.gather_target).unwrap_or(0.0); target <= 0.0 || u.carry_amount > 0 || world.player_stock_of(u.owner, res) < target - 1e-6 } },
        ORDER_BUILD => block == BLOCK_WORK && world.work_tasks.get(&u.order_task_id).map(|t| !t.is_complete() && world.colonies.get(&t.colony_id).map(|c| c.owner == u.owner).unwrap_or(false)).unwrap_or(false),
        ORDER_PRODUCE => block == BLOCK_WORK && production::building_can_work(world, u.order_task_id, data) && world.buildings.get(&u.order_task_id).map(|b| production::recipe_of(b, data).map(|r| production::worker_meets(u, r, data) && b.sector_id == u.sector_id).unwrap_or(false)).unwrap_or(false),
        ORDER_ODD_JOB => { let job = data.odd_job(&u.order_job); block == BLOCK_WORK && job.map(|j| { let sk = j.get("skill").and_then(|v| v.as_str()).unwrap_or(""); let max = j.get("max_level").and_then(|v| v.as_i64()).unwrap_or(1) as i32; u.skill_level(sk) < max }).unwrap_or(false) },
        ORDER_HUNT => block == BLOCK_WORK && world.has_tech(u.owner, "hunting") && world.animals.values().any(|a| a.sector_id == u.sector_id && a.state != "dead" && a.cell.chebyshev(u.order_cell) <= 1),
        ORDER_HAUL | ORDER_CARRY | ORDER_FORAGE_HAUL | ORDER_HUNT_HAUL => block == BLOCK_WORK && u.carry_amount > 0,
        _ => false,
    };
    if !base_ok { return false; }
    if is_work_kind(&u.order_kind) { let current = current_work_type(world, u, data); if current.is_empty() || u.priority_of(&current) <= 0 { return false; } }
    true
}

fn available_work(world: &WorldState, u: &Unit, work_type: &str, data: &GameData) -> bool {
    match work_type {
        "mining" | "foraging" => world.planet.sector(u.sector_id).map(|s| s.cells.iter().any(|c| c.passable && c.amount > 0.0 && (if work_type == "foraging" { c.resource == "berries" } else { c.resource != "berries" && !c.resource.is_empty() }) && world.is_resource_unlocked(&c.resource, data, u.owner) && skill_ok(u, &c.resource, data) && { let target = data.resources.get(&c.resource).map(|d| d.gather_target).unwrap_or(0.0); target <= 0.0 || world.player_stock_of(u.owner, &c.resource) < target - 1e-6 })).unwrap_or(false),
        "construction" => world.work_tasks.values().any(|t| t.owner == u.owner && t.sector_id == u.sector_id as i32 && !t.is_complete() && { let req = data.colony.get("build").and_then(|v| v.get("requires")); serde_json::from_value::<crate::data::SkillReq>(req.cloned().unwrap_or(serde_json::Value::Null)).map(|r| !data.requirement_failed(&r, u.skill_level("construction"))).unwrap_or(true) }),
        "haul" | "clean" => data.work_entry(work_type).and_then(|w| w.get("odd_job")).and_then(|j| j.as_str()).and_then(|j| data.odd_job(j)).map(|j| { let sk = j.get("skill").and_then(|v| v.as_str()).unwrap_or(""); u.skill_level(sk) < j.get("max_level").and_then(|v| v.as_i64()).unwrap_or(1) as i32 }).unwrap_or(false),
        "hunting" => world.has_tech(u.owner, "hunting") && u.skill_level("animals") >= 1 && world.animals.values().any(|a| a.sector_id == u.sector_id && a.state != "dead"),
        _ => { let req_skill = data.work_entry(work_type).and_then(|w| w.get("requires")).and_then(|r| r.get("skill")).and_then(|v| v.as_str()).unwrap_or(""); world.buildings.values().any(|b| b.complete && b.sector_id == u.sector_id && world.colonies.get(&b.colony_id).map(|c| c.owner == u.owner).unwrap_or(false) && production::recipe_of(b, data).map(|r| r.requires.skill == req_skill && production::worker_meets(u, r, data) && production::building_can_work(world, b.id, data) && producers(world, b.id) < b.worker_slots).unwrap_or(false)) }
    }
}
fn producers(world: &WorldState, building_id: u32) -> i32 { world.units.values().filter(|u| !u.is_dead() && u.order_kind == ORDER_PRODUCE && u.order_task_id == building_id).count() as i32 }

fn assign_gather(world: &mut WorldState, uid: u32, berries: bool, data: &GameData) -> bool {
    let Some(u) = world.units.get(&uid).cloned() else { return false; }; let Some(sec) = world.planet.sector(u.sector_id) else { return false; }; let mut best: Option<(i32, Cell)> = None;
    for c in &sec.cells {
        if !c.passable || c.amount <= 0.0 || c.resource.is_empty() { continue; } if (c.resource == "berries") != berries { continue; } if !world.is_resource_unlocked(&c.resource, data, u.owner) || !skill_ok(&u, &c.resource, data) { continue; }
        let target = data.resources.get(&c.resource).map(|d| d.gather_target).unwrap_or(0.0); if target > 0.0 && world.player_stock_of(u.owner, &c.resource) >= target - 1e-6 { continue; }
        let p = Cell::new(c.x, c.y); let d = p.chebyshev(u.cell); if best.map(|(bd, _)| d < bd).unwrap_or(true) { best = Some((d, p)); }
    }
    if let Some((_, p)) = best { return try_start(world, uid, ORDER_GATHER, p, 0, "", "", data); }
    false
}
fn assign_construction(world: &mut WorldState, uid: u32, data: &GameData) -> bool {
    let Some(u) = world.units.get(&uid).cloned() else { return false; }; let req: crate::data::SkillReq = data.colony.get("build").and_then(|v| v.get("requires")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    if data.requirement_failed(&req, u.skill_level("construction")) { return false; }
    let mut ids: Vec<u32> = world.work_tasks.values().filter(|t| t.owner == u.owner && !t.is_complete()).map(|t| t.id).collect(); ids.sort_unstable(); ids.sort_by_key(|id| world.work_tasks.get(id).map(|t| t.cell.chebyshev(u.cell)).unwrap_or(i32::MAX));
    for id in ids { if let Some(t) = world.work_tasks.get(&id).cloned() { if try_start(world, uid, ORDER_BUILD, t.cell, t.id, "", "construction", data) { return true; } } }
    false
}
fn assign_production(world: &mut WorldState, uid: u32, work_type: &str, data: &GameData) -> bool {
    let Some(u) = world.units.get(&uid).cloned() else { return false; }; let req_skill = data.work_entry(work_type).and_then(|w| w.get("requires")).and_then(|r| r.get("skill")).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mut candidates: Vec<(i32, u32, Cell)> = Vec::new();
    for b in world.buildings.values() { if !b.complete || b.sector_id != u.sector_id { continue; } if !world.colonies.get(&b.colony_id).map(|c| c.owner == u.owner).unwrap_or(false) { continue; } if producers(world, b.id) >= b.worker_slots { continue; } let Some(r) = production::recipe_of(b, data) else { continue; }; if r.requires.skill != req_skill || !production::worker_meets(&u, r, data) || !production::building_can_work(world, b.id, data) { continue; } candidates.push((b.cell.chebyshev(u.cell), b.id, b.cell)); }
    candidates.sort_by_key(|c| (c.0, c.1)); for (_, bid, cell) in candidates { if try_start(world, uid, ORDER_PRODUCE, cell, bid, "", &req_skill, data) { return true; } }
    false
}
fn assign_odd(world: &mut WorldState, uid: u32, work_type: &str, data: &GameData) -> bool {
    let Some(u) = world.units.get(&uid).cloned() else { return false; }; let Some(colony) = colony_for(world, &u) else { return false; }; let Some(job) = data.work_entry(work_type).and_then(|w| w.get("odd_job")).and_then(|v| v.as_str()).map(str::to_string) else { return false; }; let Some(entry) = data.odd_job(&job) else { return false; };
    let skill = entry.get("skill").and_then(|v| v.as_str()).unwrap_or(""); let max = entry.get("max_level").and_then(|v| v.as_i64()).unwrap_or(1) as i32; if u.skill_level(skill) >= max { return false; }
    try_start(world, uid, ORDER_ODD_JOB, colony.cell, 0, &job, skill, data)
}
fn assign_hunt(world: &mut WorldState, uid: u32, data: &GameData) -> bool {
    let Some(u) = world.units.get(&uid).cloned() else { return false; }; if !world.has_tech(u.owner, "hunting") || u.skill_level("animals") < data.resources.get("meat").map(|_| 1).unwrap_or(1) { return false; }
    let mut best: Option<(i32, Cell)> = None; for a in world.animals.values() { if a.sector_id != u.sector_id || a.state == "dead" { continue; } let d = a.cell.chebyshev(u.cell); if best.map(|(bd, _)| d < bd).unwrap_or(true) { best = Some((d, a.cell)); } }
    if let Some((_, p)) = best { return try_start(world, uid, ORDER_HUNT, p, 0, "", "animals", data); } false
}

fn choose_work(world: &mut WorldState, uid: u32, data: &GameData) {
    let Some(u) = world.units.get(&uid).cloned() else { return; }; let order = data.work_order();
    let mut options: Vec<(i32, usize, String)> = order.iter().enumerate().filter_map(|(i, w)| { let p = u.priority_of(w); if p > 0 { Some((p, i, w.clone())) } else { None } }).collect();
    options.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, _, work_type) in options {
        if !available_work(world, &u, &work_type, data) { continue; }
        let assigned = match work_type.as_str() {
            "mining" => assign_gather(world, uid, false, data), "foraging" => assign_gather(world, uid, true, data), "construction" => assign_construction(world, uid, data), "haul" | "clean" => assign_odd(world, uid, &work_type, data), "hunting" => assign_hunt(world, uid, data), _ => assign_production(world, uid, &work_type, data),
        };
        if assigned { return; }
    }
}

pub fn tick(world: &mut WorldState, data: &GameData) {
    let ids: Vec<u32> = world.units.keys().copied().collect();
    for uid in ids {
        let Some(u) = world.units.get(&uid).cloned() else { continue; }; if !u.is_colonist() || u.is_dead() || u.in_combat { continue; }
        let Some(block) = block_at_tick(&u, world.tick, data) else { continue; }; if block.is_empty() { continue; }
        let prev = world.last_blocks.insert(uid, block.clone()).unwrap_or_default();
        let critical_fatigue = u.sleep_debt > CRITICAL_NEED; let critical_hunger = (1.0 - u.satiety) > CRITICAL_NEED;
        if u.order_kind == ORDER_EAT { continue; }
        if !critical_fatigue { if let Some(mu) = world.units.get_mut(&uid) { mu.sleep_force_armed = true; } }
        let Some(u) = world.units.get(&uid).cloned() else { continue; };
        if u.forced_sleep {
            if u.order_kind == ORDER_SLEEP {
                if u.sleep_debt > FORCED_SLEEP_RELEASE && !critical_hunger { continue; }
                if let Some(mu) = world.units.get_mut(&uid) { mu.forced_sleep = false; if critical_hunger { mu.sleep_force_armed = false; } }
            } else if let Some(mu) = world.units.get_mut(&uid) { mu.forced_sleep = false; mu.sleep_force_armed = false; }
        }
        let Some(u) = world.units.get(&uid).cloned() else { continue; };
        if u.auto_pause_ticks > 0 {
            if !u.auto_order && (!u.patrol_points.is_empty() || (!u.order_kind.is_empty() && u.order_kind != ORDER_EAT)) { if let Some(mu) = world.units.get_mut(&uid) { mu.auto_pause_ticks = 0; } }
            else { continue; }
        }
        let Some(u) = world.units.get(&uid).cloned() else { continue; };
        if critical_fatigue && u.sleep_force_armed && block != BLOCK_SLEEP {
            if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); }
            if go_to_colony(world, uid, ORDER_SLEEP, data) { if let Some(mu) = world.units.get_mut(&uid) { if mu.order_kind == ORDER_SLEEP { mu.forced_sleep = true; mu.sleep_force_armed = false; } } }
            continue;
        }
        if !prev.is_empty() && prev != block && !critical_hunger && u.auto_order && !order_matches_block(&u, &block) { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } }
        let Some(u) = world.units.get(&uid).cloned() else { continue; };
        if u.auto_order {
            if auto_order_valid(world, uid, &block, data) { continue; }
            if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); }
        }
        let Some(u) = world.units.get(&uid).cloned() else { continue; };
        if !u.order_kind.is_empty() || u.is_moving() || !u.patrol_points.is_empty() || !u.order_queue.is_empty() { continue; }
        match block.as_str() {
            BLOCK_SLEEP => { let _ = go_to_colony(world, uid, ORDER_SLEEP, data); }
            BLOCK_REST => { let _ = go_to_colony(world, uid, ORDER_REST, data); }
            BLOCK_WORK => choose_work(world, uid, data),
            _ => {}
        }
        let _ = tech::gather_mult;
    }
}
