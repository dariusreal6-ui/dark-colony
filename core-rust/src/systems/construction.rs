//! Construction tasks, building upgrades, colony upgrades and founding (ConstructionSystem.gd).
use crate::data::{GameData, SkillReq};
use crate::systems::tech;
use crate::world::*;

fn task_sector(world: &WorldState, t: &WorkTask) -> i32 { if t.sector_id >= 0 { t.sector_id } else if let Some(c) = world.colonies.get(&t.colony_id) { c.sector_id as i32 } else if let Some(b) = t.building_id.and_then(|id| world.buildings.get(&id)) { b.sector_id as i32 } else { -1 } }
fn collect_work(world: &mut WorldState, task_id: u32, dt: f64, data: &GameData) -> f64 {
    let Some(t) = world.work_tasks.get(&task_id).cloned() else { return 0.0; }; let ts = task_sector(world, &t); let owner = if t.owner > 0 { t.owner } else { world.colonies.get(&t.colony_id).map(|c| c.owner).unwrap_or(0) };
    let build_mult = tech::build_speed(world, owner, data); let req: SkillReq = data.colony.get("build").and_then(|v| v.get("requires")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let mut total = 0.0; let ids: Vec<u32> = world.units.keys().copied().collect();
    for uid in ids { let Some(u) = world.units.get(&uid).cloned() else { continue; }; if u.order_kind != ORDER_BUILD || u.order_task_id != task_id || u.sector_id as i32 != ts || u.cell.chebyshev(t.cell) > 1 { continue; } let level = u.skill_level("construction"); if data.requirement_failed(&req, level) || level <= 0 { continue; } let rate = data.skill_rate("construction") * level as f64 * u.work_speed(data); let gained = rate * dt * build_mult; total += gained; if let Some(mu) = world.units.get_mut(&uid) { mu.add_skill_xp("construction", rate * dt, data); } }
    total
}
fn finish_task(world: &mut WorldState, task_id: u32, data: &GameData) {
    let Some(t) = world.work_tasks.get(&task_id).cloned() else { return; };
    match t.kind.as_str() {
        "upgrade" => { if let Some(c) = world.colonies.get_mut(&t.colony_id) { c.stage += 1; } }
        "found" => {
            if let Some(parent) = world.colonies.get(&t.colony_id).cloned() {
                let pop = data.colony.get("found").and_then(|v| v.get("population")).and_then(|v| v.as_i64()).unwrap_or(1).max(1) as i32;
                if let Some(p) = world.colonies.get_mut(&parent.id) { p.population = (p.population - pop).max(0); }
                let nid = world.create_colony(parent.owner, t.sector_id as u32, t.cell); let f = data.colony_num("fertility", "f_start", 0.5); if let Some(c) = world.colonies.get_mut(&nid) { c.fertility = f; c.population = pop; }
                if let Some(uid) = world.units.values().filter(|u| u.is_colonist() && u.colony_id == parent.id && u.sector_id == t.sector_id as u32).map(|u| u.id).min() { if let Some(u) = world.units.get_mut(&uid) { u.colony_id = nid; } }
            }
        }
        "upgrade_building" => {
            if let Some(bid) = t.building_id {
                if let Some(old) = world.buildings.get(&bid).cloned() {
                    if let Some(be) = data.buildings.get(&t.upgrade_to).cloned() {
                        let new_cells = footprint_cells(old.cell, be.footprint.clamp(1, 6), old.rotation_step);
                        if let Some(sec) = world.planet.sector_mut(old.sector_id) { for p in &old.cells { if !new_cells.contains(p) { if let Some(c) = sec.cell_mut(p.x, p.y) { if c.occupant_id == bid { c.occupant_id = 0; c.occupant_kind.clear(); c.entry_blocked = false; } } } } for p in &new_cells { if let Some(c) = sec.cell_mut(p.x, p.y) { c.occupant_id = bid; c.occupant_kind = "building".into(); c.entry_blocked = false; } } }
                        if let Some(b) = world.buildings.get_mut(&bid) { b.type_id = t.upgrade_to.clone(); b.worker_slots = be.worker_slots.max(1); b.storage_slots = be.storage_slots.max(0); b.recipe_id = be.default_recipe.clone(); b.recipe_progress = 0.0; b.exhausted = false; b.work_required = t.work_required; b.work_done = t.work_done; b.footprint = be.footprint.clamp(1, 6); b.cells = new_cells; b.complete = true; }
                    }
                }
            }
        }
        _ => {
            if let Some(bid) = t.building_id { if let Some(b) = world.buildings.get(&bid).cloned() { let had_center = world.city_center(b.colony_id).is_some(); if let Some(bm) = world.buildings.get_mut(&bid) { bm.complete = true; bm.work_done = bm.work_required; } if !had_center && b.type_id == "warehouse" { if let Some(c) = world.colonies.get_mut(&b.colony_id) { if c.sector_id == b.sector_id { c.cell = b.cell; } } } } }
        }
    }
    for u in world.units.values_mut() { if u.order_kind == ORDER_BUILD && u.order_task_id == task_id { u.clear_orders(); } }
    world.work_tasks.remove(&task_id);
}

pub fn tick(world: &mut WorldState, dt: f64, data: &GameData) {
    if world.work_tasks.is_empty() { return; } let ids: Vec<u32> = world.work_tasks.keys().copied().collect();
    for id in ids { if !world.work_tasks.contains_key(&id) { continue; } let progress = collect_work(world, id, dt, data); if progress > 0.0 { if let Some(t) = world.work_tasks.get_mut(&id) { t.work_done = (t.work_done + progress).min(t.work_required); } } if world.work_tasks.get(&id).map(|t| t.is_complete()).unwrap_or(false) { finish_task(world, id, data); } }
}
