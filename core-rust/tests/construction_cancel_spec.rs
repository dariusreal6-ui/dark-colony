use dark_colony_core::commands::{self, Command};
use dark_colony_core::data::GameData;
use dark_colony_core::systems::production;
use dark_colony_core::world::*;
use serde_json::json;
use std::path::PathBuf;

fn data() -> GameData { GameData::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")).unwrap() }
fn cmd(value: serde_json::Value) -> Command { Command::from_value(&value).unwrap() }
fn ex(world: &mut WorldState, d: &GameData, value: serde_json::Value) -> serde_json::Value { let c = cmd(value); commands::execute(world, d, &c) }

#[test]
fn queued_unbuilt_building_can_be_cancelled_with_full_refund_and_builder_release() {
    // Ordinary houses are buildable without a technology; a two-hex farm is checked as well.
    let d = data();
    assert!(d.buildings.get("farm").map(|b| b.buildable).unwrap_or(false), "farm must be buildable from the build window");
    assert!(d.buildings.get("house").map(|b| b.buildable).unwrap_or(false), "house must be buildable from the build window");
    let mut w = WorldState::new(20261225, &d);
    let cid = *w.colonies.keys().next().unwrap(); let ccell = w.colonies[&cid].cell; let uid = *w.units.keys().next().unwrap();
    let wood_before = w.player_stock_of(1, "wood");
    if let Some(c) = w.colonies.get_mut(&cid) { c.add_stock("wood", 100.0); }
    let stock_after_grant = w.player_stock_of(1, "wood");
    let mut spot = None;
    for r in 0i32..=5 {
        for dy in -r..=r { for dx in -r..=r {
            if dx.abs().max(dy.abs()) != r { continue; }
            let p = ccell + Cell::new(dx, dy);
            if placement_reason(&w, cid, "farm", p, 0, true, 0, &d).is_empty() { spot = Some(p); break; }
        } if spot.is_some() { break; } }
        if spot.is_some() { break; }
    }
    let spot = spot.expect("legal two-hex farm spot");
    let res = ex(&mut w, &d, json!({"type":"build","player":1,"unit_ids":[uid],"target_cell":[spot.x,spot.y],"params":{"colony_id":cid,"type_id":"farm","rotation_step":0}}));
    assert_eq!(res["ok"], true, "{res}");
    let bid = res["building_id"].as_u64().unwrap() as u32;
    assert!(!w.buildings[&bid].complete, "fresh farm must still be a construction site");
    assert_eq!(w.buildings[&bid].cells.len(), 2, "farm occupies two hexes");
    assert_eq!(w.units[&uid].order_kind, ORDER_BUILD);

    let res = ex(&mut w, &d, json!({"type":"dismantle_building","player":1,"target_id":bid,"params":{"building_id":bid}}));
    assert_eq!(res["ok"], true, "{res}");
    assert_eq!(res["cancelled"], true, "{res}");
    assert!(!w.buildings.contains_key(&bid), "cancelled construction site must be removed");
    assert!(w.work_tasks.values().all(|t| t.building_id != Some(bid)), "construction task must be removed");
    assert_ne!(w.units[&uid].order_kind, ORDER_BUILD, "builder must be released");
    assert!((w.player_stock_of(1, "wood") - stock_after_grant).abs() < 1e-6, "unbuilt order must refund the full building cost (got {} expected {})", w.player_stock_of(1, "wood"), stock_after_grant);
    assert!(wood_before <= stock_after_grant);
}

#[test]
fn stopping_recipe_keeps_progress_hidden_and_resume_continues_it() {
    let d = data(); let mut w = WorldState::new(20261225, &d);
    let cid = *w.colonies.keys().next().unwrap(); let ccell = w.colonies[&cid].cell;
    let res = ex(&mut w, &d, json!({"type":"dev_spawn_building","player":1,"target_cell":[ccell.x, ccell.y],"params":{"building":"farm","sector":0}}));
    let bid = res["building_id"].as_u64().unwrap() as u32;
    assert!(w.buildings[&bid].complete);
    // Stop before a recipe was explicitly selected: keep the default recipe so resume can start it.
    let res = ex(&mut w, &d, json!({"type":"set_recipe","player":1,"target_id":bid,"params":{"building_id":bid,"recipe_id":""}}));
    assert_eq!(res["ok"], true, "{res}");
    let b = &w.buildings[&bid]; assert!(b.stopped); assert_eq!(b.idle_reason, "stopped"); assert_eq!(b.recipe_id, "grow_food");
    w.buildings.get_mut(&bid).unwrap().recipe_progress = 1.25;
    let before = w.buildings[&bid].recipe_progress;
    production::tick_building(&mut w, bid, 0.1, &d);
    assert!(w.buildings[&bid].stopped, "production must not restart a stopped building");
    assert!((w.buildings[&bid].recipe_progress - before).abs() < 1e-9, "stopped building must keep its progress");
    // Resume with the same recipe: progress is retained and the stopped marker clears.
    let res = ex(&mut w, &d, json!({"type":"set_recipe","player":1,"target_id":bid,"params":{"building_id":bid,"recipe_id":"grow_food"}}));
    assert_eq!(res["ok"], true, "{res}");
    let b = &w.buildings[&bid]; assert!(!b.stopped); assert_eq!(b.idle_reason, ""); assert!((b.recipe_progress - before).abs() < 1e-9, "resume must continue from saved progress");
}
