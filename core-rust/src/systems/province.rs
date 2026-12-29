//! Nominal province control.
//!
//! Presence is counted per **province** from the province id of the cell each unit/building stands
//! on: peaceful unit +1, squad fighter +1.5, normal building +0.5, town hall +3. A faction with a
//! presence advantage captures in exactly one game day (240 ticks at 10 Hz); losing the advantage
//! slowly reduces control progress (twice as fast).
use crate::data::GameData;
use crate::world::*;
use std::collections::BTreeMap;

pub const CAPTURE_TICKS: f32 = 240.0;

/// Presence per province id -> (faction -> strength). Provinces without presence still get an entry.
pub fn presence(world: &WorldState) -> BTreeMap<u32, BTreeMap<u32, f64>> {
    let mut p: BTreeMap<u32, BTreeMap<u32, f64>> = world.planet.provinces.iter().map(|pr| (pr.id, BTreeMap::new())).collect();
    for u in world.units.values() {
        if u.is_dead() { continue; }
        let pid = world.planet.province_id_of_cell(u.cell);
        if pid == 0 { continue; }
        let strength = if u.squad_id != 0 { 1.5 } else { 1.0 };
        *p.entry(pid).or_default().entry(u.owner).or_insert(0.0) += strength;
    }
    for b in world.buildings.values() {
        let Some(col) = world.colonies.get(&b.colony_id) else { continue; };
        let pid = world.planet.province_id_of_cell(b.cell);
        if pid == 0 { continue; }
        let strength = if b.type_id == "town_hall" { 3.0 } else { 0.5 };
        *p.entry(pid).or_default().entry(col.owner).or_insert(0.0) += strength;
    }
    p
}

pub fn tick(world: &mut WorldState, dt: f64, _data: &GameData) {
    let press = presence(world);
    let rate = (dt * 10.0 / CAPTURE_TICKS as f64) as f32; // one game day == 240 ticks at 10 Hz
    for prov in world.planet.provinces.iter_mut() {
        let empty = BTreeMap::new();
        let map = press.get(&prov.id).unwrap_or(&empty);
        let owner = prov.owner;
        let owner_pres = map.get(&owner).copied().unwrap_or(0.0);
        let mut challenger = 0u32; let mut challenger_pres = 0.0f64;
        for (&faction, &strength) in map {
            if faction != owner && faction != 0 && strength > challenger_pres + 1e-9 { challenger = faction; challenger_pres = strength; }
        }
        let mut progress = prov.control_progress; let mut contest = prov.contesting_faction_id;
        if challenger != 0 && challenger_pres > owner_pres + 1e-9 {
            if contest != challenger { if progress > 0.0 { progress *= 0.5; } contest = challenger; }
            progress += rate;
            if progress >= 0.9999 {
                // Formal annexation: the challenger becomes the province owner, progress resets.
                prov.owner = challenger; progress = 0.0; contest = 0;
            }
        } else if progress > 0.0 {
            // Advantage lost: control slips smoothly, twice as fast, until it reaches zero.
            progress -= rate * 2.0;
            if progress <= 0.0 { progress = 0.0; contest = 0; }
        } else { contest = 0; }
        prov.control_progress = progress.clamp(0.0, 1.0);
        prov.contesting_faction_id = contest;
        prov.owner_presence = if prov.owner == owner { owner_pres as f32 } else { challenger_pres as f32 };
        prov.challenger_presence = if prov.owner == owner { challenger_pres as f32 } else { 0.0 };
    }
}
