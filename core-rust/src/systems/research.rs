//! Research queue progress (ResearchSystem.gd). Materials are paid when queued.
use crate::data::GameData;
use crate::systems::tech;
use crate::world::*;
use std::collections::BTreeSet;

pub fn research_rate(world: &WorldState, owner: u32, data: &GameData) -> f64 {
    let mut total = 0.0;
    for c in world.player_colonies(owner) { for b in world.buildings.values().filter(|b| b.colony_id == c.id && b.complete) {
        let Some(be) = data.buildings.get(&b.type_id) else { continue; }; if be.research_rate <= 0.0 { continue; }
        let req = &be.work_requires; let mut workers = 0.0;
        for u in world.units.values() { if !u.is_dead() && u.order_kind == ORDER_PRODUCE && u.order_task_id == b.id && u.sector_id == b.sector_id && u.cell.chebyshev(b.cell) <= 1 && !data.requirement_failed(req, u.skill_level(&req.skill)) { workers += 1.0; } }
        if workers > 0.0 { total += be.research_rate * workers; }
    } }
    total * tech::research_speed(world, owner, data)
}

pub fn tick(world: &mut WorldState, dt: f64, data: &GameData) {
    let mut players: BTreeSet<u32> = world.research.keys().copied().collect(); players.extend(world.research_queue.keys().copied());
    for owner in players {
        let Some(tech_id) = world.research_queue.get(&owner).and_then(|q| q.first()).cloned() else { continue; };
        let Some(entry) = data.techs.get(&tech_id).cloned() else { continue; };
        let rate = research_rate(world, owner, data) * dt; if rate <= 0.0 { continue; }
        let progress = world.research.get(&owner).and_then(|r| r.get(&tech_id)).copied().unwrap_or(0.0) + rate;
        if progress >= entry.time.max(0.001) { world.unlock_tech(owner, &tech_id); }
        else { world.research.entry(owner).or_default().insert(tech_id, progress); }
    }
}
