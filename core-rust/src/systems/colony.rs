//! Fertility and population growth cycles (ColonySystem.gd).
use crate::data::GameData;
use crate::world::*;

pub fn fertility_step(f: f64, g: f64, d: f64, h: f64, f_max: f64) -> f64 { (f + g * (1.0 - f / f_max) - d * h.max(0.0)).clamp(0.0, f_max) }

pub fn run_fertility_cycle(world: &mut WorldState, data: &GameData) {
    let g_base = data.colony_num("fertility", "g", 0.02); let d = data.colony_num("fertility", "d", 0.03); let f_max = data.colony_num("fertility", "f_max", 1.0).max(0.001);
    let ids: Vec<u32> = world.colonies.keys().copied().collect();
    for id in ids { let (bonus, pressure) = { let c = &world.colonies[&id]; (c.fertility_bonus(world, data), c.harvest_pressure) }; if let Some(c) = world.colonies.get_mut(&id) { c.fertility = fertility_step(c.fertility, g_base + bonus, d, pressure, f_max); c.harvest_pressure = 0.0; } }
}

fn find_spawn_cell(world: &WorldState, colony: &Colony, data: &GameData) -> Option<Cell> {
    let sec = world.planet.sector(colony.sector_id)?; let maxr = sec.width.max(sec.height);
    for r in 1..maxr { for dy in -r..=r { for dx in -r..=r { if dx.abs().max(dy.abs()) != r { continue; } let p = colony.cell + Cell::new(dx, dy); if let Some(c) = sec.cell(p.x, p.y) { if c.passable && c.is_free() && !c.entry_blocked && c.can_unit_enter(data.max_units_per_cell()) { return Some(p); } } } } }
    None
}

pub fn run_growth_cycle(world: &mut WorldState, data: &GameData) {
    world.born_last_cycle = 0; let rate = data.colony_num("growth", "rate", 0.05); let min_fert = data.colony_num("growth", "min_fertility", 0.15); let f_max = data.colony_num("fertility", "f_max", 1.0).max(0.001); let days = data.needs_num("growth", "food_days_required", 3.0);
    let ids: Vec<u32> = world.colonies.keys().copied().collect();
    for id in ids {
        let Some(c) = world.colonies.get(&id).cloned() else { continue; }; if c.fertility < min_fert { continue; } if c.population >= c.housing(world, data) { continue; }
        let need_food = c.population as f64 * data.colonist_consumption("settler") * days; if c.stock_of("food") + 1e-6 < need_food { continue; }
        let chance = rate * (c.fertility / f_max); if !world.rng_for_system("colonies").chance(chance) { continue; }
        let Some(spot) = find_spawn_cell(world, &c, data) else { continue; }; let Some(uid) = world.spawn_colonist(c.owner, c.sector_id, spot, data, -1, 0) else { continue; };
        if let Some(u) = world.units.get_mut(&uid) { u.colony_id = id; } if let Some(cm) = world.colonies.get_mut(&id) { cm.population += 1; } world.born_last_cycle += 1;
    }
}

pub fn tick(world: &mut WorldState, _dt: f64, data: &GameData) {
    if world.colonies.is_empty() { return; }
    let fc = data.colony_num("fertility", "cycle_ticks", 600.0).max(1.0) as u64; let gc = data.colony_num("growth", "cycle_ticks", 3000.0).max(1.0) as u64;
    world.fertility_accum += 1; if world.fertility_accum >= fc { world.fertility_accum = 0; run_fertility_cycle(world, data); }
    world.growth_accum += 1; if world.growth_accum >= gc { world.growth_accum = 0; run_growth_cycle(world, data); }
}
