//! Binary snapshot encoders for Unity (little-endian, packed, versioned; see docs/FFI.md).
//!
//! Single-world era: DCRS is the whole 160x120 macro world (sector_id = 0, legacy alias -1) and
//! DCGM is one world-sector record + the province table. Units carry macro `cell_x/cell_y` plus
//! continuous `render_x/render_y` world positions derived from their 3x3 micro-cell location.
use crate::data::GameData;
use crate::hash::ByteWriter;
use crate::world::*;
use std::collections::BTreeMap;

pub const RENDER_MAGIC: &[u8; 4] = b"DCRS";
pub const GLOBAL_MAGIC: &[u8; 4] = b"DCGM";
pub const SNAPSHOT_VERSION: u16 = 1;
pub const LOCAL_HEADER_SIZE: u16 = 48;
pub const GLOBAL_HEADER_SIZE: u16 = 48;
pub const LOCAL_CELL_SIZE: usize = 32;
pub const LOCAL_UNIT_SIZE: usize = 76;
pub const LOCAL_BUILDING_SIZE: usize = 44;
pub const GLOBAL_SECTOR_FIXED_SIZE: usize = 49;
pub const GLOBAL_CELL_SIZE: usize = 6;
pub const GLOBAL_BUILDING_SIZE: usize = 36;
pub const GLOBAL_ROUTE_FIXED_SIZE: usize = 16;
pub const GLOBAL_ROUTE_POINT_SIZE: usize = 12;
pub const PROVINCE_RECORD_SIZE: usize = 24;
/// DCRS flags: bit0 = province table present, bit1 = whole-world snapshot.
pub const WORLD_FLAGS: u32 = 0b11;

pub fn terrain_code(terrain: &str) -> u8 { match terrain { "water" => 0, "lowland" => 1, "land" => 2, "forest" => 3, "hills" => 4, "mountain" => 5, "cliffs" => 6, "rock_peaks" => 7, _ => 255 } }
pub fn order_code(kind: &str) -> u8 { match kind { "" => 0, "gather" => 1, "build" => 2, "move" => 3, "attack_move" => 4, "hold" => 5, "eat" => 6, "teach" => 7, "produce" => 8, "odd_job" => 9, "attack" => 10, "sleep" => 11, "rest" => 12, "travel" => 13, "mine" => 14, "haul" => 15, "carry" => 16, "forage_haul" => 17, "hunt" => 18, "hunt_haul" => 19, _ => 255 } }
pub fn anim_state(u: &Unit) -> u8 { if u.is_dead() { 10 } else if u.in_combat { 9 } else if u.order_kind == ORDER_SLEEP { 6 } else if u.order_kind == ORDER_REST { 7 } else if u.order_kind == ORDER_EAT { 8 } else if u.order_kind == ORDER_HAUL || u.order_kind == ORDER_HUNT_HAUL || u.order_kind == ORDER_FORAGE_HAUL { 11 } else if u.order_kind == ORDER_MINE { 12 } else if u.order_kind == ORDER_TEACH { 13 } else if u.is_moving() { 1 } else if u.order_kind == ORDER_GATHER { 2 } else if u.order_kind == ORDER_BUILD { 3 } else if u.order_kind == ORDER_PRODUCE { 4 } else { 0 } }
fn idle_code(reason: &str) -> u8 { match reason { "" => 0, "no recipe" => 1, "tech required" => 2, "no worker" => 3, "no input" => 4, "stock full" => 5, "stopped" => 6, _ => 255 } }
/// Heading in degrees from the current micro cell toward the next micro step (0 when standing).
fn heading_deg(u: &Unit) -> u16 {
    if !u.is_moving() { return 0; }
    let a = unit_micro(u); let b = u.micro_path[0];
    let dx = (b.x - a.x) as f64; let dy = (b.y - a.y) as f64;
    let mut deg = dy.atan2(dx).to_degrees(); if deg < 0.0 { deg += 360.0; }
    deg.round() as u16 % 360
}
fn unit_flags(u: &Unit) -> u8 { (u.in_combat as u8) | ((u.auto_order as u8) << 1) | ((u.forced_sleep as u8) << 2) | ((u.is_moving() as u8) << 3) | ((!u.order_kind.is_empty() as u8) << 4) }

struct Tables { resource: BTreeMap<String, u16>, recipes: BTreeMap<String, u16>, buildings: BTreeMap<String, u16>, biomes: BTreeMap<String, u8> }
fn tables(data: &GameData) -> Tables { Tables { resource: data.resources.keys().enumerate().map(|(i, k)| (k.clone(), i as u16 + 1)).collect(), recipes: data.recipes.keys().enumerate().map(|(i, k)| (k.clone(), i as u16 + 1)).collect(), buildings: data.buildings.keys().enumerate().map(|(i, k)| (k.clone(), i as u16 + 1)).collect(), biomes: data.biomes.keys().enumerate().map(|(i, k)| (k.clone(), i as u8)).collect() } }
fn write_resource_table(w: &mut ByteWriter, data: &GameData) { for key in data.resources.keys() { w.str_u16(key); } }

fn write_province_table(out: &mut ByteWriter, world: &WorldState) {
    out.u32(world.planet.provinces.len() as u32);
    for p in &world.planet.provinces {
        out.u32(p.id); out.u32(p.owner); out.u32(p.contesting_faction_id);
        out.f32(p.control_progress); out.f32(p.owner_presence); out.f32(p.challenger_presence);
    }
}

fn write_unit_record(out: &mut ByteWriter, u: &Unit, t: &Tables) {
    let next = u.next_cell();
    out.u32(u.id); out.u32(u.owner); out.u32(u.sector_id); out.i32(u.cell.x); out.i32(u.cell.y); out.i32(next.x); out.i32(next.y);
    out.u16(order_code(&u.order_kind) as u16); out.u8(anim_state(u)); out.u8(unit_flags(u)); out.u16(heading_deg(u));
    out.u16(if u.carry_type.is_empty() { 0 } else { *t.resource.get(&u.carry_type).unwrap_or(&0) });
    out.f32(u.move_progress as f32); out.f32(u.hp as f32); out.f32(u.max_hp as f32); out.f32(u.satiety as f32); out.f32(u.sleep_debt as f32); out.f32(u.joy as f32);
    out.f32(u.render_pos.0 as f32); out.f32(u.render_pos.1 as f32); out.u32(u.squad_id); out.u16(u.carry_amount.clamp(0, i32::MAX as i32) as u16); out.u16(0);
}

/// DCRS: the whole world grid (160x120 macro cells), world-coordinate units/buildings/deposits and
/// the province table. `sector_id` must be 0 (or the legacy alias -1).
pub fn render_snapshot(world: &WorldState, data: &GameData, sector_id: i32) -> Option<Vec<u8>> {
    if sector_id != 0 && sector_id != -1 { return None; }
    let planet = &world.planet; let sec = planet.world_sector()?; let t = tables(data);
    let w = sec.width; let h = sec.height; let cells = &sec.cells;
    let units: Vec<&Unit> = world.units.values().collect(); let buildings: Vec<&Building> = world.buildings.values().collect();
    struct Dep { res: u16, size: u8, stone: bool, x: i32, y: i32, amount: f32, cells: Vec<(i16, i16)> }
    let mut deposits: BTreeMap<u32, Dep> = BTreeMap::new();
    for c in cells { if c.deposit_id == 0 { continue; } deposits.entry(c.deposit_id).or_insert_with(|| Dep { res: *t.resource.get(&c.resource).unwrap_or(&0), size: c.deposit_size.clamp(0, 255) as u8, stone: c.surface_stone, x: c.x, y: c.y, amount: c.amount as f32, cells: Vec::new() }).cells.push((c.x as i16, c.y as i16)); }
    let mut out = ByteWriter::with_capacity(4096);
    out.raw(RENDER_MAGIC); out.u16(SNAPSHOT_VERSION); out.u16(LOCAL_HEADER_SIZE); out.u64(world.tick); out.i32(0); out.u16(w as u16); out.u16(h as u16); out.u32(cells.len() as u32); out.u32(units.len() as u32); out.u32(buildings.len() as u32); out.u32(deposits.len() as u32); out.u16(data.resources.len() as u16); out.u16(1); out.u32(WORLD_FLAGS);
    debug_assert_eq!(out.len(), LOCAL_HEADER_SIZE as usize);
    write_resource_table(&mut out, data);
    for c in cells {
        let flags = (c.has_resource() as u8) | ((c.deposit_id > 0) as u8) << 1 | ((c.visible_by.contains(&1)) as u8) << 2 | ((c.explored_by.contains(&1)) as u8) << 3 | ((c.occupant_kind == "building") as u8) << 4 | (c.entry_blocked as u8) << 5;
        let fog_mask = world.player_ids.iter().enumerate().fold(0u8, |m, (i, pid)| if i < 8 && (c.explored_by.contains(pid) || c.visible_by.contains(pid)) { m | (1u8 << i) } else { m });
        out.u8(terrain_code(&c.terrain)); out.u8(c.height.clamp(0, 255) as u8); out.bool(c.passable); out.u8(flags);
        out.u16(if c.resource.is_empty() { 0 } else { *t.resource.get(&c.resource).unwrap_or(&0) }); out.u8(c.deposit_size.clamp(0, 255) as u8); out.bool(c.surface_stone);
        out.f32(c.amount as f32); out.f32(c.max_amount as f32); out.f32(c.weight as f32); out.u32(c.deposit_id);
        out.u32(if c.occupant_kind == "building" { c.occupant_id } else { 0 }); out.u16(c.unit_ids.len().min(u16::MAX as usize) as u16); out.u8(fog_mask);
        // offset 31: province_id 1..N (0 = ocean / unassigned island)
        out.u8(c.province_id.min(255) as u8);
    }
    for u in &units { write_unit_record(&mut out, u, &t); }
    for b in &buildings {
        let owner = world.colonies.get(&b.colony_id).map(|c| c.owner).unwrap_or(0);
        out.u32(b.id); out.u32(b.colony_id); out.u32(owner); out.u16(*t.buildings.get(&b.type_id).unwrap_or(&0)); out.u16(if b.recipe_id.is_empty() { 0 } else { *t.recipes.get(&b.recipe_id).unwrap_or(&0) });
        out.i32(b.cell.x); out.i32(b.cell.y); out.u8(b.footprint.clamp(0, 255) as u8); out.u8(b.rotation_step.rem_euclid(6) as u8); out.bool(b.complete); out.u8(idle_code(&b.idle_reason)); out.u8(b.exhausted as u8); out.u8(0); out.u16(0);
        out.f32(b.recipe_progress as f32); out.f32(b.work_done as f32); out.f32(b.work_required as f32);
    }
    for (did, d) in &deposits { out.u32(*did); out.u16(d.res); out.u8(d.size); out.bool(d.stone); out.i32(d.x); out.i32(d.y); out.f32(d.amount); out.u16(d.cells.len().min(u16::MAX as usize) as u16); out.u16(0); for (x, y) in &d.cells { out.i16(*x); out.i16(*y); } }
    write_province_table(&mut out, world);
    Some(out.bytes)
}

/// DCGM: one world-sector record (160x120 mini cells, reserved byte = province id), then the
/// province table, then global buildings, units and routes.
pub fn global_map_snapshot(world: &WorldState, data: &GameData) -> Vec<u8> {
    let t = tables(data); let planet = &world.planet; let sec = &planet.sectors[0];
    let units: Vec<&Unit> = world.units.values().collect(); let buildings: Vec<&Building> = world.buildings.values().collect();
    struct RoutePoint { macro_cell: Cell, micro: Cell }
    struct Route { unit_id: u32, owner: u32, target_sector: i32, points: Vec<RoutePoint> }
    let mut routes: Vec<Route> = Vec::new();
    for u in &units {
        let mut points = vec![RoutePoint { macro_cell: u.cell, micro: Cell::new(u.mx, u.my) }];
        for m in u.micro_path.iter().take(16) { points.push(RoutePoint { macro_cell: macro_of_micro(*m), micro: Cell::new(m.x.rem_euclid(MICRO), m.y.rem_euclid(MICRO)) }); }
        routes.push(Route { unit_id: u.id, owner: u.owner, target_sector: 0, points });
    }
    let primary_colony = world.colonies.values().min_by_key(|c| c.id);
    let cap = world.planet.province(capital_province_of(world));
    let mut out = ByteWriter::with_capacity(4096);
    out.raw(GLOBAL_MAGIC); out.u16(SNAPSHOT_VERSION); out.u16(GLOBAL_HEADER_SIZE); out.u64(world.tick);
    out.u32(1); out.u16(sec.width as u16); out.u16(sec.height as u16); out.i32(0);
    out.u16(data.resources.len() as u16); out.u16(data.buildings.len() as u16); out.u32(world.colonies.len() as u32); out.u32(buildings.len() as u32); out.u32(units.len() as u32); out.u32(routes.len() as u32);
    debug_assert_eq!(out.len(), GLOBAL_HEADER_SIZE as usize);
    write_resource_table(&mut out, data); for key in data.buildings.keys() { out.str_u16(key); }
    // One world-sector record (fixed 49 bytes, no neighbours, then width*height mini cells of 6 bytes).
    let explored = world.sector_explored(1, 0);
    out.u32(0); out.i16(0); out.i16(0); out.u8(*t.biomes.get(&sec.biome).unwrap_or(&0));
    out.u32(cap.map(|p| p.owner).unwrap_or(0)); out.f32(sec.threat as f32); out.bool(true); out.bool(explored); out.u8(0); out.u8(0);
    out.u32(primary_colony.map(|c| c.id).unwrap_or(0)); out.i16(primary_colony.map(|c| c.cell.x).unwrap_or(0).clamp(i16::MIN as i32, i16::MAX as i32) as i16); out.i16(primary_colony.map(|c| c.cell.y).unwrap_or(0).clamp(i16::MIN as i32, i16::MAX as i32) as i16);
    out.u8(primary_colony.map(|c| c.stage.clamp(0, 255)).unwrap_or(0) as u8); out.u8(0); out.u16(primary_colony.map(|c| c.population.clamp(0, u16::MAX as i32)).unwrap_or(0) as u16);
    out.u32(cap.map(|p| p.contesting_faction_id).unwrap_or(0)); out.f32(cap.map(|p| p.owner_presence).unwrap_or(0.0)); out.f32(cap.map(|p| p.challenger_presence).unwrap_or(0.0)); out.f32(cap.map(|p| p.control_progress).unwrap_or(0.0));
    for c in &sec.cells {
        out.u8(terrain_code(&c.terrain)); out.u8(c.height.clamp(0, 255) as u8); out.u8((c.height.max(0) * 42).min(255) as u8);
        out.bool(c.explored_by.contains(&1)); out.bool(c.visible_by.contains(&1));
        // reserved byte of the global mini cell: province id 1..N (0 = ocean / unassigned)
        out.u8(c.province_id.min(255) as u8);
    }
    write_province_table(&mut out, world);
    for b in &buildings {
        let owner = world.colonies.get(&b.colony_id).map(|c| c.owner).unwrap_or(0);
        let wp = if b.work_required > 0.0 { (b.work_done / b.work_required).clamp(0.0, 1.0) as f32 } else if b.complete { 1.0 } else { 0.0 };
        out.u32(b.id); out.u32(b.colony_id); out.u32(owner); out.u32(b.sector_id); out.i16(b.cell.x.clamp(i16::MIN as i32, i16::MAX as i32) as i16); out.i16(b.cell.y.clamp(i16::MIN as i32, i16::MAX as i32) as i16);
        out.u16(*t.buildings.get(&b.type_id).unwrap_or(&0)); out.bool(b.complete); out.u8(0); out.f32(wp); out.f32(b.recipe_progress as f32);
        out.u16(b.worker_slots.clamp(0, u16::MAX as i32) as u16); out.u16(b.storage_slots.clamp(0, u16::MAX as i32) as u16);
    }
    for u in &units { write_unit_record(&mut out, u, &t); }
    for r in &routes {
        out.u32(r.unit_id); out.u32(r.owner); out.i32(r.target_sector); out.u16(r.points.len().min(u16::MAX as usize) as u16); out.u16(0);
        for p in &r.points { out.u32(0); out.i16(p.macro_cell.x.clamp(i16::MIN as i32, i16::MAX as i32) as i16); out.i16(p.macro_cell.y.clamp(i16::MIN as i32, i16::MAX as i32) as i16); out.i16(p.micro.x as i16); out.i16(p.micro.y as i16); }
    }
    out.bytes
}

fn capital_province_of(world: &WorldState) -> u32 {
    let pid = world.planet.capital_province_id;
    if pid != 0 { return pid; }
    world.planet.province_id_of_cell(world.planet.capital_cell)
}

/// First `u16` after the 8-byte magic+version+header-size prefix (used by tests and C# sanity checks).
pub fn header_size(bytes: &[u8]) -> Option<u16> { if bytes.len() < 8 { None } else { Some(u16::from_le_bytes([bytes[6], bytes[7]])) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes_are_stable() { assert_eq!(terrain_code("water"), 0); assert_eq!(terrain_code("cliffs"), 6); assert_eq!(order_code("travel"), 13); assert_eq!(LOCAL_UNIT_SIZE, 76); assert_eq!(PROVINCE_RECORD_SIZE, 24); }
}
