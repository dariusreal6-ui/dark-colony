use dark_colony_core::commands::{self, Command};
use dark_colony_core::data::GameData;
use dark_colony_core::world::*;
use serde_json::json;
use std::collections::HashSet;
use std::path::PathBuf;

fn data() -> GameData { GameData::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")).unwrap() }
fn ex(world: &mut WorldState, d: &GameData, value: serde_json::Value) -> serde_json::Value { let c = Command::from_value(&value).unwrap(); commands::execute(world, d, &c) }

#[test]
fn group_move_spreads_units_over_distinct_neighbouring_cells() {
    let d = data(); let mut w = WorldState::new(20261225, &d);
    let ccell = { let cid = *w.colonies.keys().next().unwrap(); w.colonies[&cid].cell };
    for i in 0..12 { let off = Cell::new((i % 5 - 2) * 2, (i / 5 - 1) * 2); let _ = ex(&mut w, &d, json!({"type":"dev_spawn_unit","player":1,"target_cell":[ccell.x + off.x, ccell.y + off.y],"params":{"sector":0}})); }
    let ids: Vec<u32> = w.units.keys().copied().collect(); assert!(ids.len() >= 12, "need a real crowd, got {}", ids.len());
    let sec = w.planet.sector(0).unwrap(); let mut target = None;
    for r in 6i32..=12 { for dy in -r..=r { for dx in -r..=r { if dx.abs().max(dy.abs()) != r { continue; } let p = ccell + Cell::new(dx, dy); if let Some(c) = sec.cell(p.x, p.y) { if c.passable && c.occupant_kind != "building" && c.unit_ids.is_empty() { target = Some(p); break; } } } if target.is_some() { break; } } if target.is_some() { break; } }
    let target = target.expect("open target cell away from the crowd");
    let res = ex(&mut w, &d, json!({"type":"move","player":1,"unit_ids":ids,"target_cell":[target.x, target.y]}));
    assert_eq!(res["ok"], true, "{res}");
    let mut dests: HashSet<Cell> = HashSet::new(); let mut moving = 0; let mut far = 0;
    for &uid in &ids { let u = &w.units[&uid]; if u.order_kind.is_empty() { continue; } assert_eq!(u.order_kind, ORDER_MOVE); moving += 1; assert!(u.order_cell.hex_distance(target) <= 5, "destination too far: {:?}", u.order_cell); assert!(dests.insert(u.order_cell), "two colonists were sent to the same destination {:?}", u.order_cell); if u.order_cell.hex_distance(target) >= 2 { far += 1; } }
    assert!(moving >= 10, "most of the group should receive a move order, got {moving}");
    assert!(dests.contains(&target), "the clicked cell should be used by one of the units");
    assert!(far >= 2, "crowd should spill past the first ring, unique dests={dests:?}");
}

#[test]
fn squads_accept_up_to_twenty_colonists() {
    let d = data(); let mut w = WorldState::new(20261225, &d);
    let ccell = { let cid = *w.colonies.keys().next().unwrap(); w.colonies[&cid].cell };
    for i in 0..18 { let off = Cell::new((i % 6 - 2) * 2, (i / 6 - 1) * 2); let _ = ex(&mut w, &d, json!({"type":"dev_spawn_unit","player":1,"target_cell":[ccell.x + off.x, ccell.y + off.y],"params":{"sector":0}})); }
    let ids: Vec<u32> = w.units.keys().copied().collect(); assert_eq!(ids.len(), 21);
    let twenty: Vec<u32> = ids.iter().copied().take(20).collect();
    let ok = ex(&mut w, &d, json!({"type":"form_squad","player":1,"unit_ids":twenty}));
    assert_eq!(ok["ok"], true, "{ok}");
    let too_many = ex(&mut w, &d, json!({"type":"form_squad","player":1,"unit_ids":ids}));
    assert_eq!(too_many["ok"], false, "21 colonists must not form a squad: {too_many}");
}

#[test]
fn squads_are_created_only_by_player_and_can_be_disbanded() {
    let d = data(); let mut w = WorldState::new(20261225, &d);
    dark_colony_core::tick_steps(&mut w, &d, 180);
    assert!(w.squads.is_empty(), "idle/working colonists must never be auto-formed into squads: {:?}", w.squads.keys().collect::<Vec<_>>());
    let ids: Vec<u32> = w.units.values().filter(|u| u.owner == 1 && !u.is_dead()).map(|u| u.id).take(2).collect(); assert_eq!(ids.len(), 2);
    let formed = ex(&mut w, &d, json!({"type":"form_squad","player":1,"unit_ids":ids})); assert_eq!(formed["ok"], true, "{formed}");
    let sid = formed["squad_id"].as_u64().unwrap() as u32; assert_eq!(w.squads.len(), 1);
    let disbanded = ex(&mut w, &d, json!({"type":"disband_squad","player":1,"target_id":sid,"params":{"squad_id":sid}})); assert_eq!(disbanded["ok"], true, "{disbanded}");
    assert!(w.squads.is_empty(), "player disband must remove the squad");
    assert!(w.units.values().all(|u| u.squad_id == 0), "disband must clear unit squad ids");
}
