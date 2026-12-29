//! Periodic resource regeneration / finite vein re-spawning (ResourceRegenSystem.gd).
use crate::data::GameData;
use crate::world::*;

pub fn regen_probability(p_base: f64, weight: f64, amount: f64, max_amount: f64) -> f64 {
    if max_amount <= 0.0 { return 0.0; }
    let fill = (1.0 - amount / max_amount).clamp(0.0, 1.0);
    (p_base * weight * fill).clamp(0.0, 1.0)
}

pub fn tick(world: &mut WorldState, _dt: f64, data: &GameData) {
    world.regen_accum += 1;
    if world.regen_accum < data.regen_cycle_ticks() { return; }
    world.regen_accum = 0; run_cycle(world, data);
}

pub fn run_cycle(world: &mut WorldState, data: &GameData) {
    let mut rng = world.rng_for_system("resources").clone(); let mut grown = 0u32; let mut spawned = 0u32;
    let seed = world.planet.seed_value;
    for sid in 0..world.planet.sectors.len() {
        for (res, def) in &data.resources {
            if !world.is_resource_unlocked(res, data, 1) { continue; }
            if def.p_base <= 0.0 && def.spawn_chance <= 0.0 { continue; }
            let biome = world.planet.sectors[sid].biome.clone(); let biome_mult = data.biomes.get(&biome).and_then(|b| b.resource_multiplier.get(res)).copied().unwrap_or(1.0);
            let sec = &mut world.planet.sectors[sid];
            for cell in &mut sec.cells {
                if !cell.passable { continue; }
                if cell.resource == *res {
                    if cell.amount >= cell.max_amount { continue; }
                    let p = regen_probability(def.p_base, cell.weight, cell.amount, cell.max_amount);
                    if rng.chance(p) { cell.add_resource(def.regen_amount); grown += 1; }
                } else if cell.resource.is_empty() && def.kind == "finite" && def.terrain.iter().any(|t| t == &cell.terrain) && def.spawn_chance > 0.0 {
                    if rng.chance((def.spawn_chance * biome_mult).min(1.0)) {
                        cell.resource = res.clone(); cell.max_amount = def.cell_max; cell.amount = def.regen_amount; cell.weight = 1.0;
                        cell.deposit_id = (sid as u32) * 1_000_000 + 900_000 + cell.y as u32 * sec.width.max(1) as u32 + cell.x as u32; cell.deposit_size = 1; cell.surface_stone = false; spawned += 1;
                    }
                }
            }
        }
    }
    world.system_rngs.insert("resources".into(), rng);
    let _ = (grown, spawned, seed);
}
