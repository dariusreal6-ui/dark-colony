//! Isolated developer cheats. Fully compiled out with `--no-default-features` (dev_tools off).
use crate::commands::Command;
use crate::data::GameData;
use crate::world::*;
use serde_json::{json, Value};

pub fn try_handle(world: &mut WorldState, data: &GameData, cmd: &Command) -> Option<Result<Value, String>> {
    match cmd.kind.as_str() {
        "dev_reveal_all" => {
            let player = if cmd.player == 0 { 1 } else { cmd.player };
            let all_revealed = world.planet.sectors.iter().all(|s| s.cells.iter().all(|c| c.explored_by.contains(&player)));
            if all_revealed {
                world.explored.remove(&player);
                for s in world.planet.sectors.iter_mut() { for c in s.cells.iter_mut() { c.explored_by.retain(|p| *p != player); c.visible_by.retain(|p| *p != player); } }
            } else {
                world.explored.insert(player, [0u32].into_iter().collect());
                for s in world.planet.sectors.iter_mut() { for c in s.cells.iter_mut() { if !c.explored_by.contains(&player) { c.explored_by.push(player); } if !c.visible_by.contains(&player) { c.visible_by.push(player); } } }
            }
            Some(Ok(json!({"revealed": !all_revealed})))
        }
        "dev_add_resources" => {
            let player = if cmd.player == 0 { 1 } else { cmd.player };
            for res in data.resources.keys() { world.player_add_stock(player, res, 500.0); }
            Some(Ok(json!({"ok": true, "added": 500, "player": player})))
        }
        "dev_spawn_unit" => {
            let player = if cmd.player == 0 { 1 } else { cmd.player };
            let sector = cmd.params.get("sector").and_then(|v| v.as_u64()).unwrap_or(0) as u32; let anchor = cmd.target_cell;
            if sector != 0 { return Some(Err("bad sector".into())); }
            let cell = world.find_colony_cell(0, anchor).unwrap_or(anchor);
            match world.spawn_colonist(player, sector, cell, data, 0, 1) { Some(id) => Some(Ok(json!({"unit_id": id, "sector_id": sector, "cell": [cell.x, cell.y]}))), None => Some(Err("cannot spawn here".into())) }
        }
        "dev_spawn_building" => {
            let player = if cmd.player == 0 { 1 } else { cmd.player };
            let type_id = cmd.params.get("building").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if !data.buildings.contains_key(&type_id) { return Some(Err("unknown building".into())); }
            let Some(colony) = world.colonies.values().filter(|c| c.owner == player).min_by_key(|c| c.id).cloned() else { return Some(Err("no colony".into())); };
            let sector = cmd.params.get("sector").and_then(|v| v.as_u64()).unwrap_or(0) as u32; let anchor = cmd.target_cell;
            if sector != 0 { return Some(Err("bad sector".into())); }
            match world.add_building(colony.id, &type_id, sector, anchor, 0.0, 0, data) {
                Ok(id) => Some(Ok(json!({"building_id": id, "type": type_id, "cell": [anchor.x, anchor.y]}))),
                Err(e) => Some(Err(e)),
            }
        }
        _ => None,
    }
}
