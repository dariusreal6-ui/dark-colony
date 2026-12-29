use dark_colony_core::commands::{self, Command};
use dark_colony_core::data::GameData;
use dark_colony_core::world::*;
use serde_json::json;
use std::path::PathBuf;

fn data() -> GameData { GameData::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")).unwrap() }
fn ex(world: &mut WorldState, d: &GameData, value: serde_json::Value) -> serde_json::Value { let c = Command::from_value(&value).unwrap(); commands::execute(world, d, &c) }

fn nearest_resource(w: &WorldState, from: Cell) -> Cell {
    let sec = w.planet.sector(0).unwrap(); let mut best: Option<(i32, Cell)> = None;
    for c in &sec.cells { if c.resource.is_empty() || c.amount <= 0.0 { continue; } let p = Cell::new(c.x, c.y); let d = p.hex_distance(from); let key = (d, p); if best.map(|(bd, bp)| key < (bd, bp)).unwrap_or(true) { best = Some((d, p)); } }
    best.expect("start area has resources").1
}

#[test]
fn group_gather_limits_first_resource_and_spreads_or_falls_back() {
    let d = data(); let mut w = WorldState::new(20261225, &d);
    let ccell = { let cid = *w.colonies.keys().next().unwrap(); w.colonies[&cid].cell };
    for i in 0..12 { let off = Cell::new((i % 5 - 2) * 2, (i / 5 - 1) * 2); let _ = ex(&mut w, &d, json!({"type":"dev_spawn_unit","player":1,"target_cell":[ccell.x + off.x, ccell.y + off.y],"params":{"sector":0}})); }
    let target = nearest_resource(&w, ccell); let res = w.planet.sector(0).unwrap().cell(target.x, target.y).unwrap().resource.clone(); let skill = d.resources[&res].requires.skill.clone();
    let ids: Vec<u32> = w.units.values().filter(|u| u.owner == 1).map(|u| u.id).collect(); assert!(ids.len() >= 12);
    for u in w.units.values_mut() { if u.owner == 1 { u.skills.insert(skill.clone(), 3); } }
    let result = ex(&mut w, &d, json!({"type":"gather","player":1,"unit_ids":ids,"target_cell":[target.x, target.y]}));
    assert_eq!(result["ok"], true, "{result}");
    let mut at_target = 0; let mut elsewhere = 0; let mut free = 0;
    for &uid in &ids {
        let u = &w.units[&uid];
        if u.order_kind == ORDER_GATHER {
            assert_eq!(w.planet.sector(0).unwrap().cell(u.order_cell.x, u.order_cell.y).unwrap().resource, res);
            assert!(u.order_cell.hex_distance(target) <= 5, "secondary resource must be within 5 hexes of the click: {:?}", u.order_cell);
            if u.order_cell == target { at_target += 1; } else { elsewhere += 1; }
        } else { free += 1; }
    }
    assert!((1..=9).contains(&at_target), "at most the 9 approach cells may gather the clicked resource, got {at_target}");
    assert_eq!(at_target + elsewhere + free, ids.len());
    assert!(elsewhere > 0, "overflow units should look for the same resource within 5 hexes when one exists");
    // With a rich start area all overflow units may find a second resource; any leftovers would be in `free`.
}

#[test]
fn group_gather_rejects_zero_skill_and_accepts_skill_one() {
    let d = data(); let mut w = WorldState::new(20261225, &d);
    let ccell = { let cid = *w.colonies.keys().next().unwrap(); w.colonies[&cid].cell }; let target = nearest_resource(&w, ccell);
    let res = w.planet.sector(0).unwrap().cell(target.x, target.y).unwrap().resource.clone(); let skill = d.resources[&res].requires.skill.clone();
    let ids: Vec<u32> = w.units.values().filter(|u| u.owner == 1).map(|u| u.id).collect();
    for u in w.units.values_mut() { if u.owner == 1 { u.skills.insert(skill.clone(), 0); } }
    let rejected = ex(&mut w, &d, json!({"type":"gather","player":1,"unit_ids":ids,"target_cell":[target.x, target.y]}));
    assert_eq!(rejected["ok"], false, "skill 0 must not be allowed to gather: {rejected}");
    assert!(w.units.values().all(|u| u.order_kind != ORDER_GATHER), "unskilled units must not keep a gather order");
    let one = ids[0];
    w.units.get_mut(&one).unwrap().skills.insert(skill.clone(), 1);
    let accepted = ex(&mut w, &d, json!({"type":"gather","player":1,"unit_ids":[one],"target_cell":[target.x, target.y]}));
    assert_eq!(accepted["ok"], true, "skill 1 must be allowed to gather: {accepted}");
    assert_eq!(w.units[&one].order_kind, ORDER_GATHER);
    assert_eq!(w.units[&one].order_cell, target);
}
