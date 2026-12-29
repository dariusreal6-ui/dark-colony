//! Hares, dens, wandering and hunting (WildlifeSystem.gd, deterministic subset with the same data).
use crate::data::GameData;
use crate::systems::{movement, tech};
use crate::world::*;

fn f(data: &GameData, section: &str, key: &str, default: f64) -> f64 { data.wildlife.get(section).and_then(|v| v.get(key)).and_then(|v| v.as_f64()).unwrap_or(default) }

pub fn tick(world: &mut WorldState, dt: f64, data: &GameData) {
    let mut rng = world.rng_for_system("wildlife").clone();
    // Dens spawn and timers.
    let mut spawns: Vec<(u32, u32, Cell)> = Vec::new(); let mut sector_counts: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new(); let mut den_counts: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
    for a in world.animals.values() { if a.state != "dead" { *sector_counts.entry(a.sector_id).or_default() += 1; *den_counts.entry(a.den_id).or_default() += 1; } }
    let max_sector = f(data, "hare", "max_per_sector", 5.0) as usize; let max_den = f(data, "hare", "max_per_den", 2.0).max(1.0) as usize;
    let spawn_min = f(data, "hare", "spawn_interval_min", 20.0); let spawn_max = f(data, "hare", "spawn_interval_max", 40.0);
    let den_count = world.planet.sectors.iter().map(|s| s.dens.len()).sum::<usize>(); let _ = den_count;
    for s in &mut world.planet.sectors { for d in &mut s.dens { d.spawn_timer -= dt; if d.spawn_timer <= 0.0 { let sc = *sector_counts.get(&s.id).unwrap_or(&0); let dc = *den_counts.get(&d.id).unwrap_or(&0); if sc < max_sector && dc < max_den { spawns.push((s.id, d.id, d.cell)); *sector_counts.entry(s.id).or_default() += 1; *den_counts.entry(d.id).or_default() += 1; } d.spawn_timer = spawn_min + (spawn_max - spawn_min).max(0.0) * rng.f64(); } } }
    for (sid, did, cell) in spawns { let id = world.next_animal_id; world.next_animal_id += 1; let hp = f(data, "hare", "hp", 8.0); world.animals.insert(id, Animal { id, species: "hare".into(), sector_id: sid, cell, den_id: did, state: "idle".into(), hp, max_hp: hp, timer: 0.0, hop_timer: f(data, "hare", "hop_interval_min", 2.5) + 0.5 }); }
    // Wandering.
    let hop_min = f(data, "hare", "hop_interval_min", 2.5); let hop_max = f(data, "hare", "hop_interval_max", 6.0); let radius = f(data, "hare", "hop_radius", 2.0).max(0.0) as i32;
    let aids: Vec<u32> = world.animals.keys().copied().collect();
    for aid in aids { let Some(a) = world.animals.get(&aid).cloned() else { continue; }; if a.state == "dead" { continue; } let mut na = a.clone(); na.timer = (na.timer - dt).max(0.0); na.hop_timer -= dt; if na.timer <= 0.0 && na.state == "hop" { na.state = "idle".into(); }
        if na.hop_timer <= 0.0 { na.hop_timer = hop_min + (hop_max - hop_min).max(0.0) * rng.f64(); let d = Cell::new(rng.range_i32(-radius, radius), rng.range_i32(-radius, radius)); let target = na.cell + d; if na.cell.chebyshev(target) <= radius { if let Some(sec) = world.planet.sector(na.sector_id) { if let Some(c) = sec.cell(target.x, target.y) { if c.passable { na.cell = target; na.state = "hop".into(); na.timer = 0.4; } } } } }
        world.animals.insert(aid, na);
    }
    // Hunters.
    let uids: Vec<u32> = world.units.keys().copied().collect();
    for uid in uids { let Some(u) = world.units.get(&uid).cloned() else { continue; }; if u.order_kind != ORDER_HUNT || u.is_dead() { continue; }
        // target animal at/near order_cell (or closest living if exact cell moved).
        let mut target: Option<Animal> = world.animals.values().filter(|a| a.sector_id == u.sector_id && a.state != "dead" && a.cell == u.order_cell).min_by_key(|a| a.id).cloned(); if target.is_none() { target = world.animals.values().filter(|a| a.sector_id == u.sector_id && a.state != "dead" && a.cell.chebyshev(u.order_cell) <= 1).min_by_key(|a| (a.cell.chebyshev(u.cell), a.id)).cloned(); }
        let Some(t) = target else { if !u.is_moving() { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } } continue; };
        if u.cell.chebyshev(t.cell) > 1 { if !u.is_moving() { let _ = movement::issue_move(world, uid, t.cell, data); } continue; }
        let mut cd = (u.hunt_cooldown - dt).max(0.0); if cd > 0.0 { if let Some(mu) = world.units.get_mut(&uid) { mu.hunt_cooldown = cd; } continue; }
        let level = u.skill_level("animals"); let damage = f(data, "hunt", "damage_base", 2.0) + f(data, "hunt", "damage_per_skill_level", 1.0) * level as f64;
        let new_hp = (t.hp - damage).max(0.0);
        if new_hp <= 0.0 { world.animals.remove(&t.id); let mult = tech::hunt_yield(world, u.owner, data); let meat_min = f(data, "hare", "meat_min", 1.0); let meat_max = f(data, "hare", "meat_max", 2.0); let hides_min = f(data, "hare", "hides_min", 1.0); let hides_max = f(data, "hare", "hides_max", 1.0); let meat = ((meat_min + (meat_max - meat_min) * rng.f64()) * mult).round().max(1.0); let hides = ((hides_min + (hides_max - hides_min) * rng.f64()) * mult).round().max(1.0); if let Some(c) = world.colonies.get_mut(&u.colony_id) { c.add_stock("meat", meat); c.add_stock("hides", hides); } if let Some(mu) = world.units.get_mut(&uid) { mu.add_skill_xp("animals", f(data, "hunt", "xp_per_kill", 10.0), data); mu.hunt_cooldown = 0.0; mu.clear_orders(); } }
        else { if let Some(a) = world.animals.get_mut(&t.id) { a.hp = new_hp; a.state = "flee".into(); a.timer = 0.2; if let Some(sec) = world.planet.sector(a.sector_id) { let away = (a.cell.offset_to_axial() - u.cell.offset_to_axial()).signum(); let p = (a.cell.offset_to_axial() + away).axial_to_offset(); if sec.cell(p.x, p.y).map(|c| c.passable).unwrap_or(false) { a.cell = p; } } } if let Some(mu) = world.units.get_mut(&uid) { mu.hunt_cooldown = f(data, "hunt", "attack_interval", 1.0); mu.add_skill_xp("animals", f(data, "hunt", "xp_per_hit", 0.5), data); } }
        cd = 0.0; let _ = cd;
    }
    world.system_rngs.insert("wildlife".into(), rng);
}
