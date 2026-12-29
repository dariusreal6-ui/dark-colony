//! Technology modifier helpers (mirrors TechnologyEffects.gd).
use crate::data::GameData;
use crate::world::WorldState;

pub fn multiplier(world: &WorldState, owner: u32, key: &str, data: &GameData) -> f64 {
    world.techs.get(&owner).map(|set| set.iter().filter_map(|id| data.techs.get(id)).filter_map(|t| t.effects.get(key)).product::<f64>()).unwrap_or(1.0)
}
pub fn bonus(world: &WorldState, owner: u32, key: &str, data: &GameData) -> f64 {
    world.techs.get(&owner).map(|set| set.iter().filter_map(|id| data.techs.get(id)).filter_map(|t| t.effects.get(key)).sum::<f64>()).unwrap_or(0.0)
}
pub fn gather_mult(world: &WorldState, owner: u32, res: &str, data: &GameData) -> f64 {
    match res { "wood" => multiplier(world, owner, "wood_yield_mult", data), "iron" | "metal" | "coal" => multiplier(world, owner, "ore_mult", data), "berries" => multiplier(world, owner, "forage_yield_mult", data), _ => 1.0 }
}
pub fn recipe_output_mult(world: &WorldState, owner: u32, recipe_id: &str, data: &GameData) -> f64 {
    let Some(r) = data.recipes.get(recipe_id) else { return 1.0; };
    if recipe_id == "tan_hides" { return multiplier(world, owner, "leather_yield_mult", data); }
    match r.building.as_str() {
        "farm" => multiplier(world, owner, "farm_output_mult", data),
        "research_center" => multiplier(world, owner, "research_output_mult", data),
        "workshop" => if r.output.keys().next().map(|k| data.items.contains_key(k)).unwrap_or(false) { 1.0 } else { multiplier(world, owner, "craft_yield_mult", data) },
        "sawmill" => multiplier(world, owner, "sawmill_output_mult", data),
        "cookhouse" => multiplier(world, owner, "cookhouse_output_mult", data),
        _ => 1.0,
    }
}
pub fn recipe_quality_bonus(world: &WorldState, owner: u32, recipe_id: &str, data: &GameData) -> f64 {
    if data.recipes.get(recipe_id).map(|r| r.building == "workshop").unwrap_or(false) { bonus(world, owner, "craft_quality_bonus", data) } else { 0.0 }
}
pub fn build_speed(world: &WorldState, owner: u32, data: &GameData) -> f64 { multiplier(world, owner, "build_speed_mult", data) }
pub fn research_speed(world: &WorldState, owner: u32, data: &GameData) -> f64 { multiplier(world, owner, "research_speed_mult", data) }
pub fn melee_damage(world: &WorldState, owner: u32, data: &GameData) -> f64 { multiplier(world, owner, "melee_damage_mult", data) }
pub fn ranged_damage(world: &WorldState, owner: u32, data: &GameData) -> f64 { multiplier(world, owner, "ranged_damage_mult", data) }
pub fn armor_add(world: &WorldState, owner: u32, data: &GameData) -> f64 { bonus(world, owner, "armor_add", data) }
pub fn accuracy_add(world: &WorldState, owner: u32, data: &GameData) -> f64 { bonus(world, owner, "combat_accuracy_add", data) }
pub fn evasion_add(world: &WorldState, owner: u32, data: &GameData) -> f64 { bonus(world, owner, "combat_evasion_add", data) }
pub fn joy_bonus(world: &WorldState, owner: u32, data: &GameData) -> f64 { multiplier(world, owner, "tavern_joy_bonus", data) }
pub fn hunt_yield(world: &WorldState, owner: u32, data: &GameData) -> f64 { multiplier(world, owner, "hunt_yield_mult", data) }
