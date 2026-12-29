use dark_colony_core::data::GameData;
use dark_colony_core::systems::movement;
use dark_colony_core::world::*;
use std::path::PathBuf;

fn data() -> GameData { GameData::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")).unwrap() }

#[test]
fn movement_path_uses_six_hexagonal_micro_directions() {
    let d = data(); let mut w = WorldState::new(20261225, &d); let uid = *w.units.keys().next().unwrap();
    let start = w.units[&uid].cell; let sec = w.planet.sector(0).unwrap(); let mut target = None;
    for dy in -4i32..=4 { for dx in -4i32..=4 { if dx.abs().max(dy.abs()) != 4 { continue; } let p = start + Cell::new(dx, dy); if let Some(c) = sec.cell(p.x, p.y) { if c.passable && c.occupant_kind != "building" { target = Some(p); break; } } } if target.is_some() { break; } }
    let target = target.expect("passable target");
    assert!(movement::issue_move(&mut w, uid, target, &d), "path should exist");
    let mut prev = unit_micro(&w.units[&uid]); let path = w.units[&uid].micro_path.clone(); assert!(path.len() >= 3, "expected a multi-step micro path, got {path:?}");
    for m in &path { let delta = *m - prev; assert!(DIRS.contains(&delta), "non-hex micro step {delta:?} from {prev:?} to {m:?}"); prev = *m; }
    assert_eq!(macro_of_micro(*path.last().unwrap()), target);
}

#[test]
fn walking_units_pass_through_each_other() {
    let d = data(); let mut w = WorldState::new(20261225, &d); let ids: Vec<u32> = w.units.keys().copied().take(2).collect(); let a = ids[0]; let b = ids[1];
    let ma = unit_micro(&w.units[&a]); let mb = unit_micro(&w.units[&b]); assert_ne!(ma, mb);
    for (uid, other) in [(a, mb), (b, ma)] { let u = w.units.get_mut(&uid).unwrap(); u.order_kind = ORDER_MOVE.into(); u.order_cell = macro_of_micro(other); u.micro_path = vec![other]; u.move_progress = 1.0; u.blocked_ticks = 0; }
    movement::tick(&mut w, 0.05, &d);
    assert_eq!(unit_micro(&w.units[&a]), mb, "unit A must walk through B's cell");
    assert_eq!(unit_micro(&w.units[&b]), ma, "unit B must walk through A's cell");
}

#[test]
fn units_stopping_on_same_cell_spread_to_free_micro_positions() {
    let d = data(); let mut w = WorldState::new(20261225, &d); let ids: Vec<u32> = w.units.keys().copied().take(2).collect(); let a = ids[0]; let b = ids[1];
    let cell = w.units[&a].cell; let same = micro_of(cell, 1, 1);
    for &uid in &ids { let u = w.units.get_mut(&uid).unwrap(); u.order_kind.clear(); u.micro_path.clear(); u.move_progress = 0.0; u.blocked_ticks = 0; u.cell = cell; u.mx = 1; u.my = 1; u.render_pos = micro_world_pos(same); }
    assert_eq!(unit_micro(&w.units[&a]), unit_micro(&w.units[&b]));
    for _ in 0..40 { movement::tick(&mut w, 0.05, &d); }
    assert_ne!(unit_micro(&w.units[&a]), unit_micro(&w.units[&b]), "two stopped units must not share one micro position");
    assert_eq!(macro_of_micro(unit_micro(&w.units[&a])), cell);
    assert_eq!(macro_of_micro(unit_micro(&w.units[&b])), cell);
}
