//! Pair duels, initiative/rounds, dice rolls, armor/resistances and rotation (CombatSystem.gd).
use crate::data::GameData;
use crate::rng::DetRng;
use crate::systems::tech;
use crate::world::*;

fn cfg(data: &GameData, key: &str, default: f64) -> f64 { data.combat.get(key).and_then(|v| v.as_f64()).unwrap_or(default) }
fn duel_of(world: &WorldState, uid: u32) -> Option<u32> { world.duels.values().find(|d| d.order_a.contains(&uid) || d.order_b.contains(&uid)).map(|d| d.id) }
fn reach_distance(world: &WorldState, a: &Unit, b: &Unit) -> i32 { if a.sector_id == b.sector_id { a.cell.chebyshev(b.cell) } else if world.planet.sector(a.sector_id).and_then(|_| world.planet.sector(b.sector_id)).is_some() { a.cell.chebyshev(b.cell) } else { -1 } }
fn enemy_in_reach(world: &WorldState, u: &Unit, reach: f64) -> Option<u32> {
    let mut best: Option<(i32, u32)> = None;
    for other in world.units.values() { if other.id == u.id || other.owner == u.owner || other.is_dead() { continue; } let d = reach_distance(world, u, other); if d >= 0 && d as f64 <= reach && best.map(|(bd, _)| d < bd).unwrap_or(true) { best = Some((d, other.id)); } }
    best.map(|(_, id)| id)
}

struct Profile { dmg_skill: String, accuracy: f64, evasion: f64, armor: f64, base: f64, damage_type: String, damage_mult: f64, weapon_damage: f64 }
fn profile(world: &WorldState, u: &Unit, data: &GameData) -> Profile {
    let base = cfg(data, "base_damage", 2.0); let accuracy_base = cfg(data, "accuracy_base", 4.0); let acc_per = cfg(data, "skill_accuracy_per_level", 0.5); let evasion_base = cfg(data, "evasion_base", 0.0); let armor_absorb = cfg(data, "armor_absorb", 1.0);
    let _ = armor_absorb;
    let weapon = u.equipment.get("weapon").map(String::as_str).unwrap_or(""); let item = data.items.get(weapon);
    let dmg_skill = item.map(|i| if i.damage_skill.is_empty() { "melee".to_string() } else { i.damage_skill.clone() }).unwrap_or_else(|| "melee".into());
    let weapon_damage = item.map(|i| i.modifiers.damage).unwrap_or(0.0); let damage_type = item.map(|i| i.damage_type.clone()).unwrap_or_else(|| data.combat.get("base_damage_type").and_then(|v| v.as_str()).unwrap_or("blunt").to_string());
    let accuracy = accuracy_base + acc_per * u.skill_level(&dmg_skill) as f64 + tech::accuracy_add(world, u.owner, data);
    let evasion = evasion_base + tech::evasion_add(world, u.owner, data); let mut armor = tech::armor_add(world, u.owner, data);
    for id in u.equipment.values() { if id.is_empty() { continue; } if let Some(it) = data.items.get(id) { armor += it.modifiers.armor; } }
    let mult = if dmg_skill == "shooting" { tech::ranged_damage(world, u.owner, data) } else { tech::melee_damage(world, u.owner, data) };
    Profile { dmg_skill, accuracy, evasion, armor, base, damage_type, damage_mult: mult, weapon_damage }
}

fn find_target(world: &WorldState, u: &Unit, cfg_: &CombatCfg) -> Option<u32> {
    if u.order_kind == ORDER_ATTACK { let t = u.order_task_id; return world.units.get(&t).filter(|x| !x.is_dead() && x.owner != u.owner).map(|_| t); }
    if u.order_kind == ORDER_ATTACK_MOVE { return enemy_in_reach(world, u, cfg_.attack_move_range); }
    None
}
struct CombatCfg { range_melee: f64, attack_move_range: f64, engagement_radius: i32, round_ticks: u64, max_pairs: usize, rotation_hp_ratio: f64, hit_dc: f64, dice_sides: i32, miss_face: i32, crit_face: i32, crit_multiplier: f64, damage_dice: i32, armor_absorb: f64, min_damage: f64, xp_per_damage: f64 }
fn combat_cfg(data: &GameData) -> CombatCfg { CombatCfg { range_melee: cfg(data, "range_melee", 1.0), attack_move_range: cfg(data, "attack_move_range", 1.0), engagement_radius: cfg(data, "engagement_radius", 1.0) as i32, round_ticks: cfg(data, "round_ticks", 10.0) as u64, max_pairs: cfg(data, "max_pairs", 10.0) as usize, rotation_hp_ratio: cfg(data, "rotation_hp_ratio", 0.2), hit_dc: cfg(data, "hit_dc", 10.0), dice_sides: cfg(data, "dice_sides", 20.0) as i32, miss_face: cfg(data, "miss_face", 1.0) as i32, crit_face: cfg(data, "crit_face", 20.0) as i32, crit_multiplier: cfg(data, "crit_multiplier", 2.0), damage_dice: cfg(data, "damage_dice", 6.0) as i32, armor_absorb: cfg(data, "armor_absorb", 1.0), min_damage: cfg(data, "min_damage", 1.0), xp_per_damage: cfg(data, "xp_per_damage", 1.0) } }

fn add_unique(out: &mut Vec<u32>, id: u32) { if !out.contains(&id) && out.len() < 10 { out.push(id); } }
fn side_for_anchor(world: &WorldState, anchor: &Unit, cfg_: &CombatCfg, exclude_duels: bool) -> Vec<u32> {
    let mut out = vec![anchor.id];
    if anchor.squad_id != 0 { if let Some(sq) = world.squads.get(&anchor.squad_id) { if sq.owner == anchor.owner && sq.sector_id == anchor.sector_id { for id in &sq.member_ids { if let Some(u) = world.units.get(id) { if u.id != anchor.id && !u.is_dead() && u.owner == anchor.owner && u.sector_id == anchor.sector_id && u.cell.chebyshev(anchor.cell) <= cfg_.engagement_radius && (!exclude_duels || duel_of(world, u.id).is_none()) { add_unique(&mut out, u.id); } } } } } }
    else { for u in world.units.values() { if u.id == anchor.id || u.is_dead() || u.owner != anchor.owner || u.sector_id != anchor.sector_id || u.squad_id != 0 || u.cell.chebyshev(anchor.cell) > cfg_.engagement_radius || (exclude_duels && duel_of(world, u.id).is_some()) { continue; } add_unique(&mut out, u.id); } }
    out
}

fn prune(world: &mut WorldState) {
    let keys: Vec<u32> = world.duels.keys().copied().collect();
    for id in keys { let Some(d) = world.duels.get(&id).cloned() else { continue; }; let oa: Vec<u32> = d.order_a.iter().copied().filter(|u| world.units.get(u).map(|x| !x.is_dead() && x.owner == d.owner_a).unwrap_or(false)).collect(); let ob: Vec<u32> = d.order_b.iter().copied().filter(|u| world.units.get(u).map(|x| !x.is_dead() && x.owner == d.owner_b).unwrap_or(false)).collect(); if oa.is_empty() || ob.is_empty() { world.duels.remove(&id); } else if let Some(dm) = world.duels.get_mut(&id) { dm.order_a = oa; dm.order_b = ob; } }
}
fn reinforce(world: &mut WorldState, cfg_: &CombatCfg) {
    let keys: Vec<u32> = world.duels.keys().copied().collect();
    for id in keys { let Some(mut d) = world.duels.get(&id).cloned() else { continue; }; for side in 0..2 { let (order, owner, squad_id) = if side == 0 { (d.order_a.clone(), d.owner_a, d.squad_a) } else { (d.order_b.clone(), d.owner_b, d.squad_b) }; if order.len() >= 10 { continue; } let Some(anchor) = order.first().and_then(|u| world.units.get(u)).cloned() else { continue; }; let mut candidates: Vec<u32> = Vec::new();
            if squad_id != 0 && anchor.squad_id == squad_id { if let Some(sq) = world.squads.get(&squad_id) { if sq.owner == owner && sq.sector_id == anchor.sector_id { for m in &sq.member_ids { if let Some(u) = world.units.get(m) { if u.id != anchor.id && u.owner == owner && u.sector_id == anchor.sector_id && u.cell.chebyshev(anchor.cell) <= cfg_.engagement_radius && duel_of(world, u.id).is_none() { candidates.push(u.id); } } } } } }
            else { for u in world.units.values() { if u.id != anchor.id && !u.is_dead() && u.owner == owner && u.sector_id == anchor.sector_id && u.squad_id == 0 && u.cell.chebyshev(anchor.cell) <= cfg_.engagement_radius && duel_of(world, u.id).is_none() { candidates.push(u.id); } } }
            candidates.sort_unstable(); for c in candidates { if order.len() >= 10 { break; } add_unique(&mut order.clone(), c); if !(if side == 0 { &d.order_a } else { &d.order_b }).contains(&c) { if side == 0 { if d.order_a.len() < 10 { d.order_a.push(c); } } else if d.order_b.len() < 10 { d.order_b.push(c); } } }
        } world.duels.insert(id, d);
    }
}

fn join_duel(world: &mut WorldState, uid: u32, duel_id: u32) { if let Some(d) = world.duels.get_mut(&duel_id) { if let Some(u) = world.units.get(&uid) { if u.owner == d.owner_a { add_unique(&mut d.order_a, uid); } else if u.owner == d.owner_b { add_unique(&mut d.order_b, uid); } } } }
fn form_new_duels(world: &mut WorldState, cc: &CombatCfg) {
    let ids: Vec<u32> = world.units.keys().copied().collect();
    for uid in ids { let Some(u) = world.units.get(&uid).cloned() else { continue; }; if u.is_dead() || !(u.order_kind == ORDER_ATTACK || u.order_kind == ORDER_ATTACK_MOVE) || duel_of(world, uid).is_some() { continue; }
        let Some(target_id) = find_target(world, &u, cc) else { continue; }; let Some(target) = world.units.get(&target_id).cloned() else { continue; }; if u.order_kind == ORDER_ATTACK { let d = reach_distance(world, &u, &target); let reach = (cc.range_melee.ceil() as i32).max(1); if d < 0 || d > reach { continue; } }
        if let Some(did) = duel_of(world, target_id) { join_duel(world, uid, did); continue; }
        let mut a = side_for_anchor(world, &u, cc, true); let mut b = side_for_anchor(world, &target, cc, true); a.sort_unstable(); b.sort_unstable(); if a.is_empty() || b.is_empty() { continue; }
        let id = world.next_duel_id; world.next_duel_id += 1; let duel = Duel { id, sector_id: u.sector_id, owner_a: u.owner, owner_b: target.owner, squad_a: u.squad_id, squad_b: target.squad_id, order_a: a, order_b: b, round: 1, next_round_tick: world.tick, started_tick: world.tick };
        world.duels.insert(id, duel);
    }
}

fn roll_attack(world: &mut WorldState, attacker: u32, target: u32, cc: &CombatCfg, rng: &mut DetRng, data: &GameData) -> f64 {
    let Some(a) = world.units.get(&attacker).cloned() else { return 0.0; }; let Some(t) = world.units.get(&target).cloned() else { return 0.0; }; if a.is_dead() || t.is_dead() { return 0.0; }
    let ap = profile(world, &a, data); let tp = profile(world, &t, data); let die = rng.range_i32(1, cc.dice_sides); if die == cc.miss_face { return 0.0; }
    let crit = die == cc.crit_face; if !crit && die as f64 + ap.accuracy < cc.hit_dc + tp.evasion { return 0.0; }
    let resist: f64 = t.equipment.values().filter(|id| !id.is_empty()).filter_map(|id| data.items.get(id)).filter_map(|it| it.resistances.get(&ap.damage_type)).sum::<f64>().min(cfg(data, "max_resistance", 0.85));
    let damage_die = rng.range_i32(1, cc.damage_dice); let raw = (ap.base + ap.weapon_damage + damage_die as f64) * if crit { cc.crit_multiplier } else { 1.0 } * ap.damage_mult * a.satiety_multiplier(data) * (1.0 - resist);
    let damage = (raw - tp.armor * cc.armor_absorb).max(cc.min_damage).max(0.0); let dealt = damage.min(t.hp); if let Some(tm) = world.units.get_mut(&target) { tm.hp = (tm.hp - damage).max(0.0); } if let Some(am) = world.units.get_mut(&attacker) { am.add_skill_xp(&ap.dmg_skill, dealt * cc.xp_per_damage, data); } dealt
}

fn resolve_round(world: &mut WorldState, duel_id: u32, cc: &CombatCfg, rng: &mut DetRng, data: &GameData) {
    let Some(d) = world.duels.get(&duel_id).cloned() else { return; }; let mut oa = d.order_a.clone(); let mut ob = d.order_b.clone();
    // Rotation: swap a low-HP active unit with a fresh reserve (index >= 10).
    for order in [&mut oa, &mut ob] { let active = order.len().min(10); for i in 0..active { let low = world.units.get(&order[i]).map(|u| u.hp / u.max_hp.max(1.0) < cc.rotation_hp_ratio).unwrap_or(false); if !low { continue; } if let Some(j) = (10..order.len()).find(|j| world.units.get(&order[*j]).map(|u| u.hp / u.max_hp.max(1.0) >= cc.rotation_hp_ratio).unwrap_or(false)) { order.swap(i, j); } } }
    if let Some(dm) = world.duels.get_mut(&duel_id) { dm.order_a = oa.clone(); dm.order_b = ob.clone(); }
    let pairs = oa.len().min(ob.len()).min(cc.max_pairs.max(1));
    for i in 0..pairs { let a = oa[i]; let b = ob[i]; let _ = roll_attack(world, a, b, cc, rng, data); let _ = roll_attack(world, b, a, cc, rng, data); }
    let dead: Vec<u32> = world.units.values().filter(|u| u.is_dead()).map(|u| u.id).collect(); for id in dead { world.remove_unit(id); }
    if let Some(dm) = world.duels.get_mut(&duel_id) { dm.round += 1; dm.next_round_tick = world.tick + cc.round_ticks.max(1); }
}

pub fn tick(world: &mut WorldState, _dt: f64, data: &GameData) {
    for u in world.units.values_mut() { u.in_combat = false; } for s in world.squads.values_mut() { s.in_combat = false; }
    let cc = combat_cfg(data);
    // Validate attack orders without an active duel.
    let ids: Vec<u32> = world.units.keys().copied().collect(); for uid in ids { let u = &world.units[&uid]; if u.is_dead() || u.order_kind != ORDER_ATTACK { continue; } let target_ok = world.units.get(&u.order_task_id).map(|t| !t.is_dead() && t.owner != u.owner).unwrap_or(false); if !target_ok && duel_of(world, uid).is_none() { if let Some(mu) = world.units.get_mut(&uid) { mu.order_kind.clear(); mu.order_task_id = 0; mu.order_cell = Cell::new(-1, -1); } } }
    prune(world); reinforce(world, &cc); form_new_duels(world, &cc);
    let mut rng = world.rng_for_system("combat").clone(); let dids: Vec<u32> = world.duels.keys().copied().collect();
    for did in dids { if world.duels.get(&did).map(|d| world.tick >= d.next_round_tick).unwrap_or(false) { resolve_round(world, did, &cc, &mut rng, data); } }
    world.system_rngs.insert("combat".into(), rng); prune(world);
    for d in world.duels.values() { for id in d.order_a.iter().chain(d.order_b.iter()) { if let Some(u) = world.units.get_mut(id) { u.in_combat = true; } } }
    for s in world.squads.values_mut() { s.in_combat = s.member_ids.iter().any(|id| world.units.get(id).map(|u| u.in_combat).unwrap_or(false)); }
    crate::systems::squad::refresh_squad_orders(world);
}

/// Public helper for tests/UI: calculate raw hit damage before armor, using a deterministic damage die.
pub fn calc_raw(atk_damage: f64, weapon_damage: f64, damage_die: f64, crit: bool, damage_mult: f64, cc_crit_multiplier: f64) -> f64 { (atk_damage + weapon_damage + damage_die) * if crit { cc_crit_multiplier } else { 1.0 } * damage_mult }
