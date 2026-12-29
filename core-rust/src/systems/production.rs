//! Building production, input payment, scrap/quality and auto-equip.
use crate::data::{GameData, RecipeDef};
use crate::systems::tech;
use crate::world::*;
use std::collections::BTreeMap;

pub fn recipe_id_of<'a>(b: &'a Building, data: &'a GameData) -> Option<&'a str> {
    if !b.recipe_id.is_empty() { Some(b.recipe_id.as_str()) } else { data.buildings.get(&b.type_id).map(|d| d.default_recipe.as_str()).filter(|s| !s.is_empty()) }
}
pub fn recipe_of<'a>(b: &'a Building, data: &'a GameData) -> Option<&'a RecipeDef> { recipe_id_of(b, data).and_then(|r| data.recipes.get(r)) }
pub fn workers_of(world: &WorldState, building_id: u32) -> Vec<u32> {
    let Some(b) = world.buildings.get(&building_id) else { return Vec::new(); };
    world.units.values().filter(|u| u.order_kind == ORDER_PRODUCE && u.order_task_id == building_id && u.sector_id == b.sector_id && u.cell.chebyshev(b.cell) <= 1 && !u.is_dead()).map(|u| u.id).collect()
}
pub fn worker_meets(u: &Unit, r: &RecipeDef, data: &GameData) -> bool {
    data.requirement_failed(&r.requires, u.skill_level(&r.requires.skill)) == false
}
fn first_key_recipe_input<'a>(r: &'a RecipeDef) -> Option<&'a str> { r.input.keys().next().map(String::as_str) }
fn stock_for_building(world: &WorldState, b: &Building, owner: u32, res: &str) -> f64 { *b.storage.get(res).unwrap_or(&0.0) + world.player_stock_of(owner, res) }

pub fn building_can_work(world: &WorldState, building_id: u32, data: &GameData) -> bool {
    let Some(b) = world.buildings.get(&building_id) else { return false; }; if !b.complete { return false; }
    let Some(r) = recipe_of(b, data) else { return false; };
    let Some(c) = world.colonies.get(&b.colony_id) else { return false; }; let owner = c.owner;
    if !r.requires_tech.is_empty() && !world.has_tech(owner, &r.requires_tech) { return false; }
    if r.bill.max_stock > 0.0 { if let Some((res, _)) = r.output.iter().next() { if world.player_stock_of(owner, res) >= r.bill.max_stock { return false; } } }
    for (res, need) in &r.input { if stock_for_building(world, b, owner, res) + 1e-6 < *need { return false; } }
    let _ = first_key_recipe_input(r); true
}
fn pay_input(world: &mut WorldState, owner: u32, building_id: u32, input: &BTreeMap<String, f64>) -> bool {
    if input.is_empty() { return true; }
    let Some(b) = world.buildings.get(&building_id).cloned() else { return false; };
    let mut from_stock = BTreeMap::new();
    for (res, need) in input { let in_b = b.storage.get(res).copied().unwrap_or(0.0).min(*need); let rest = *need - in_b; if rest > 1e-6 { from_stock.insert(res.clone(), rest); } }
    if !from_stock.is_empty() && !world.player_pay(owner, &from_stock) { return false; }
    if let Some(bm) = world.buildings.get_mut(&building_id) { for (res, need) in input { let have = bm.storage.get(res).copied().unwrap_or(0.0); let take = have.min(*need); let left = have - take; if left <= 1e-6 { bm.storage.remove(res); } else { bm.storage.insert(res.clone(), left); } } }
    true
}
fn add_output(world: &mut WorldState, owner: u32, colony_id: u32, building_id: u32, output: &BTreeMap<String, f64>, quality: f64, out_mult: f64, data: &GameData) {
    let Some(exchange) = world.buildings.get(&building_id).map(|b| b.type_id == "exchange") else { return; };
    for (res, base) in output { let amount = *base * quality * out_mult; if amount <= 0.0 { continue; } if let Some(c) = world.colonies.get_mut(&colony_id) { c.add_stock(res, amount); }
        if !exchange { if let Some(b) = world.buildings.get_mut(&building_id) { if b.storage.contains_key(res) || b.storage.len() < b.storage_slots.max(0) as usize { *b.storage.entry(res.clone()).or_insert(0.0) += amount; } } }
    }
    let _ = (owner, data);
}
fn consume_player_item(world: &mut WorldState, owner: u32, colony_id: u32, item: &str) -> bool {
    let mut cost = BTreeMap::new(); cost.insert(item.to_string(), 1.0);
    if world.player_pay(owner, &cost) { return true; }
    if let Some(c) = world.colonies.get_mut(&colony_id) { if c.stock_of(item) + 1e-6 >= 1.0 { *c.stock.entry(item.into()).or_insert(0.0) = (c.stock_of(item) - 1.0).max(0.0); return true; } }
    false
}
fn auto_equip(world: &mut WorldState, owner: u32, colony_id: u32, output: &BTreeMap<String, f64>, worker_ids: &[u32], data: &GameData) {
    for item_id in output.keys() {
        let Some(item) = data.items.get(item_id) else { continue; }; if !item.auto_equip || !["weapon", "armour", "tool", "headwear", "footwear"].contains(&item.slot.as_str()) { continue; }
        for &uid in worker_ids {
            let eligible = world.units.get(&uid).map(|u| !u.is_dead() && !u.in_combat && u.equipment.get(&item.slot).map(|s| s.is_empty()).unwrap_or(true) && !data.requirement_failed(&item.requires, u.skill_level(&item.requires.skill))).unwrap_or(false);
            if !eligible { continue; }
            if !consume_player_item(world, owner, colony_id, item_id) { continue; }
            if let Some(u) = world.units.get_mut(&uid) { u.equipment.insert(item.slot.clone(), item_id.clone()); }
            break;
        }
    }
}

pub fn tick_building(world: &mut WorldState, building_id: u32, dt: f64, data: &GameData) {
    let Some(b) = world.buildings.get(&building_id).cloned() else { return; }; if !b.complete || b.stopped { return; }
    let mut recipe_id = b.recipe_id.clone();
    if recipe_id.is_empty() { if let Some(dr) = data.buildings.get(&b.type_id).map(|d| d.default_recipe.clone()) { if !dr.is_empty() { recipe_id = dr.clone(); if let Some(bm) = world.buildings.get_mut(&building_id) { bm.recipe_id = dr; } } } }
    if recipe_id.is_empty() { if let Some(bm) = world.buildings.get_mut(&building_id) { bm.idle_reason = "no recipe".into(); } return; }
    let Some(r) = data.recipes.get(&recipe_id).cloned() else { if let Some(bm) = world.buildings.get_mut(&building_id) { bm.idle_reason = "no recipe".into(); } return; };
    let Some(colony) = world.colonies.get(&b.colony_id).cloned() else { return; }; let owner = colony.owner;
    if !r.requires_tech.is_empty() && !world.has_tech(owner, &r.requires_tech) { if let Some(bm) = world.buildings.get_mut(&building_id) { bm.idle_reason = "tech required".into(); } return; }
    let worker_ids = workers_of(world, building_id); let skill = r.requires.skill.clone(); let mut total_rate = 0.0; let mut best_level = 0;
    for &uid in &worker_ids { let Some(u) = world.units.get(&uid) else { continue; }; let level = if skill.is_empty() { 0 } else { u.skill_level(&skill) }; if data.requirement_failed(&r.requires, level) { continue; } let base_rate = if skill.is_empty() { 0.4 } else { data.skill_rate(&skill) }; total_rate += base_rate * level.max(1) as f64 * u.work_speed(data); best_level = best_level.max(level); }
    if total_rate <= 0.0 { if let Some(bm) = world.buildings.get_mut(&building_id) { bm.idle_reason = "no worker".into(); } return; }
    let mut progress = world.buildings.get(&building_id).map(|b| b.recipe_progress).unwrap_or(0.0);
    if progress <= 0.0 {
        if r.bill.max_stock > 0.0 { if let Some((out_res, _)) = r.output.iter().next() { if world.player_stock_of(owner, out_res) >= r.bill.max_stock { if let Some(bm) = world.buildings.get_mut(&building_id) { bm.idle_reason = "stock full".into(); } return; } } }
        if !pay_input(world, owner, building_id, &r.input) { if let Some(bm) = world.buildings.get_mut(&building_id) { bm.idle_reason = "no input".into(); } return; }
        if let Some(bm) = world.buildings.get_mut(&building_id) { bm.idle_reason.clear(); }
    }
    progress += total_rate * dt;
    let needed = r.time.max(0.001);
    if progress < needed { if let Some(bm) = world.buildings.get_mut(&building_id) { bm.recipe_progress = progress; } return; }
    if let Some(bm) = world.buildings.get_mut(&building_id) { bm.recipe_progress = 0.0; }
    let scrap_chance = (r.scrap.base - r.scrap.per_level * best_level as f64).max(r.scrap.min);
    if scrap_chance > 0.0 && world.rng_for_system("production").chance(scrap_chance) { return; }
    let quality_bonus = tech::recipe_quality_bonus(world, owner, &recipe_id, data); let quality = (1.0 + r.quality_per_level * (best_level - 1).max(0) as f64 + quality_bonus).clamp(1.0, r.max_quality.max(1.0));
    let out_mult = tech::recipe_output_mult(world, owner, &recipe_id, data);
    add_output(world, owner, colony.id, building_id, &r.output, quality, out_mult, data);
    auto_equip(world, owner, colony.id, &r.output, &worker_ids, data);
}

pub fn tick(world: &mut WorldState, dt: f64, data: &GameData) {
    let ids: Vec<u32> = world.buildings.keys().copied().collect(); for id in ids { tick_building(world, id, dt, data); }
}
