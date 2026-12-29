use dark_colony_core::data::GameData;
use dark_colony_core::systems::province;
use dark_colony_core::world::*;
use std::path::PathBuf;

fn data() -> GameData { GameData::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")).unwrap() }

fn teleport_unit(world: &mut WorldState, uid: u32, cell: Cell) {
    let u = world.units.get(&uid).cloned().unwrap(); let old = u.cell;
    if old != cell {
        if let Some(sec) = world.planet.sector_mut(u.sector_id) {
            if let Some(c) = sec.cell_mut(old.x, old.y) { c.remove_unit(uid); }
            if let Some(c) = sec.cell_mut(cell.x, cell.y) { c.add_unit(uid, 10); }
        }
        if let Some(mu) = world.units.get_mut(&uid) {
            mu.cell = cell; mu.mx = 1; mu.my = 1; mu.micro_path.clear(); mu.move_progress = 0.0; mu.blocked_ticks = 0;
            mu.render_pos = micro_world_pos(micro_of(cell, 1, 1)); mu.order_kind.clear(); mu.order_cell = Cell::new(-1, -1);
            mu.travel_target_sector = -1; mu.travel_target_cell = Cell::new(-1, -1);
        }
    }
}

fn free_cell_in(world: &WorldState, pid: u32) -> Cell {
    let prov = world.planet.province(pid).expect("province");
    prov.cells.iter().copied().find(|c| {
        let sc = world.planet.sectors[0].cell(c.x, c.y).unwrap();
        sc.passable && sc.resource.is_empty() && sc.unit_ids.is_empty() && sc.occupant_id == 0 && !sc.entry_blocked
            && !world.units.values().any(|u| u.cell == *c) && !world.colonies.values().any(|col| col.cell == *c)
    }).expect("free cell in province")
}

/// Keep a guard unit from walking home to sleep at night so it can hold a province.
fn free_schedule(u: &mut Unit) { let v = vec!["free".to_string(); 24]; u.schedule.insert("weekday".into(), v.clone()); u.schedule.insert("weekend".into(), v); u.weekly_schedule.clear(); }

fn read_u32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn read_u16(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
fn read_f32(b: &[u8], o: usize) -> f32 { f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn skip_table(b: &[u8], pos: &mut usize, count: usize) { for _ in 0..count { let n = read_u16(b, *pos) as usize; *pos += 2 + n; } }

/// Parses the DCRS province table straight out of the binary snapshot.
fn dcr_provinces(b: &[u8]) -> Vec<(u32, u32, u32, f32, f32, f32)> {
    assert_eq!(&b[..4], b"DCRS");
    let w = read_u16(b, 20) as usize; let h = read_u16(b, 22) as usize; let cells = read_u32(b, 24) as usize; let units = read_u32(b, 28) as usize; let builds = read_u32(b, 32) as usize; let deposits = read_u32(b, 36) as usize;
    let mut pos = 48usize; skip_table(b, &mut pos, read_u16(b, 40) as usize); pos += cells * 32 + units * 76 + builds * 44;
    for _ in 0..deposits { let n = read_u16(b, pos + 20) as usize; pos += 24 + n * 4; }
    let pc = read_u32(b, pos) as usize; pos += 4;
    let mut out = Vec::new();
    for _ in 0..pc { out.push((read_u32(b, pos), read_u32(b, pos + 4), read_u32(b, pos + 8), read_f32(b, pos + 12), read_f32(b, pos + 16), read_f32(b, pos + 20))); pos += 24; }
    assert_eq!(pos, b.len(), "DCRS province table must end the buffer");
    let _ = (w, h);
    out
}

#[test]
fn province_is_captured_in_one_day_of_presence_advantage() {
    let d = data(); let mut w = WorldState::new(20261225, &d);
    let cap_prov = w.planet.capital_province_id;
    let target = w.planet.provinces.iter().find(|p| p.owner == 0 && p.id != cap_prov).expect("neutral province").id;
    let cell = free_cell_in(&w, target);
    let uid = w.units.values().find(|u| u.owner == 1).unwrap().id;
    { let u = w.units.get_mut(&uid).unwrap(); free_schedule(u); }
    teleport_unit(&mut w, uid, cell);
    assert_eq!(w.planet.province_id_of_cell(cell), target);
    assert_eq!(w.planet.province(target).unwrap().owner, 0);
    let dt = 1.0 / d.tick_rate();
    for _ in 0..120 { dark_colony_core::step(&mut w, &d, dt); }
    let mid = w.planet.province(target).unwrap();
    assert_eq!(mid.contesting_faction_id, 1);
    assert!(mid.control_progress > 0.35 && mid.control_progress < 0.65, "half-day progress {}", mid.control_progress);
    assert_eq!(mid.owner, 0, "owner must not change before full capture");
    assert!((mid.owner_presence - 0.0).abs() < 1e-5, "neutral owner has no presence; got {}", mid.owner_presence);
    assert!((mid.challenger_presence - 1.0).abs() < 1e-5, "challenger presence {}", mid.challenger_presence);
    for _ in 120..240 { dark_colony_core::step(&mut w, &d, dt); }
    let done = w.planet.province(target).unwrap();
    assert_eq!(done.owner, 1, "after 240 ticks the province must be annexed");
    assert_eq!(done.contesting_faction_id, 0);
    assert!(done.control_progress < 0.01, "progress after annexation {}", done.control_progress);
    // Losing the advantage makes the remaining progress slip back.
    let target2 = w.planet.provinces.iter().find(|p| p.owner == 0 && p.id != cap_prov).expect("second neutral province").id;
    let cell2 = free_cell_in(&w, target2);
    teleport_unit(&mut w, uid, cell2);
    for _ in 0..100 { dark_colony_core::step(&mut w, &d, dt); }
    let before = w.planet.province(target2).unwrap().control_progress; assert!(before > 0.3, "before={before}");
    let cap_cell = w.planet.capital_cell;
    let all: Vec<u32> = w.units.values().filter(|u| u.owner == 1).map(|u| u.id).collect();
    for u in all { teleport_unit(&mut w, u, cap_cell); }
    for _ in 0..30 { dark_colony_core::step(&mut w, &d, dt); }
    let after = w.planet.province(target2).unwrap().control_progress;
    assert!(after < before, "progress should fall without presence advantage ({before} -> {after})");
}

#[test]
fn presence_weights_and_snapshots_carry_province_state() {
    let d = data(); let mut w = WorldState::new(20261225, &d);
    let cap_prov = w.planet.capital_province_id;
    let p = province::presence(&w);
    let units = w.units.values().filter(|u| u.owner == 1 && w.planet.province_id_of_cell(u.cell) == cap_prov && !u.is_dead()).count() as f64;
    assert!(units >= 3.0);
    assert!((p[&cap_prov].get(&1).copied().unwrap_or(0.0) - units).abs() < 1e-9, "capital province presence should equal the colonist count {units}");
    assert_eq!(p[&cap_prov].get(&0).copied().unwrap_or(0.0), 0.0);
    // A squad fighter weighs 1.5; a normal building adds 0.5 for the colony owner.
    let target = w.planet.provinces.iter().find(|x| x.owner == 0 && x.id != cap_prov && x.cells.len() >= 20).unwrap().id;
    let cell = free_cell_in(&w, target);
    let uid = w.units.values().find(|u| u.owner == 1).unwrap().id;
    { let u = w.units.get_mut(&uid).unwrap(); free_schedule(u); }
    teleport_unit(&mut w, uid, cell);
    assert_eq!(province::presence(&w)[&target].get(&1).copied().unwrap_or(0.0), 1.0);
    w.units.get_mut(&uid).unwrap().squad_id = 999;
    assert_eq!(province::presence(&w)[&target].get(&1).copied().unwrap_or(0.0), 1.5);
    w.units.get_mut(&uid).unwrap().squad_id = 0;
    // Add a completed building inside the target province: +0.5 presence for its owner.
    let bcell = free_cell_in(&w, target);
    let bid = w.add_building(1, "warehouse", 0, bcell, 0.0, 0, &d).unwrap();
    assert!(w.buildings[&bid].complete);
    assert!((province::presence(&w)[&target].get(&1).copied().unwrap_or(0.0) - 1.5).abs() < 1e-9);
    for _ in 0..90 { dark_colony_core::step(&mut w, &d, 0.1); }
    assert_eq!(w.planet.province(target).unwrap().contesting_faction_id, 1);
    assert!(w.planet.province(target).unwrap().control_progress > 0.0);
    // DCRS province table mirrors live province state and uses 1-based ids.
    let r = dark_colony_core::snapshot::render_snapshot(&w, &d, 0).expect("world DCRS");
    assert_eq!(dark_colony_core::snapshot::header_size(&r), Some(48));
    assert_eq!(read_u16(&r, 20) as usize, 160); assert_eq!(read_u16(&r, 22) as usize, 120);
    let provs = dcr_provinces(&r);
    assert!((24..=30).contains(&provs.len()));
    assert_eq!(provs.len(), w.planet.provinces.len());
    let entry = provs.iter().find(|x| x.0 == target).expect("target province row");
    let live = w.planet.province(target).unwrap();
    assert_eq!(entry.1, live.owner); assert_eq!(entry.2, live.contesting_faction_id);
    assert!((entry.3 - live.control_progress).abs() < 1e-5);
    assert_eq!(entry.1, 0); assert_eq!(entry.2, 1);
    let g = dark_colony_core::snapshot::global_map_snapshot(&w, &d);
    assert_eq!(&g[..4], b"DCGM"); assert!(g.len() > 48);
    // Legacy alias -1 also returns the same world snapshot.
    let r2 = dark_colony_core::snapshot::render_snapshot(&w, &d, -1).expect("alias -1");
    assert_eq!(r, r2);
    assert!(dark_colony_core::snapshot::render_snapshot(&w, &d, 7).is_none());
}
