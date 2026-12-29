//! Gathering, chopping, berry picking, mining and physical hauling (GatherSystem.gd).
//!
//! Every gather order fills the colonist's hands (`carry_type` / `carry_amount`) instead of
//! crediting the colony immediately. When the hands are full or the deposit is exhausted the
//! colonist hauls the cargo to a real storage building (a completed building with
//! `storage_slots > 0`); only on arrival is the resource added to `colony.stock`. Without a
//! storage building the colonist keeps the cargo and waits (`ORDER_HOLD`) until a new order.
use crate::data::GameData;
use crate::systems::{movement, production, tech};
use crate::world::*;

fn is_main_storage(type_id: &str) -> bool { matches!(type_id, "warehouse" | "town_hall") }

/// Completed storage buildings of the unit's colony/owner/sector, best first: main storage
/// (warehouse/town hall) before other storage buildings, then by distance and id.
fn storage_candidates(world: &WorldState, u: &Unit) -> Vec<(u32, Cell)> {
    let mut out: Vec<(u32, Cell)> = world.buildings.values()
        .filter(|b| b.complete && b.storage_slots > 0 && b.sector_id == u.sector_id)
        .filter(|b| world.colonies.get(&b.colony_id).map(|c| c.owner == u.owner && (u.colony_id == 0 || c.id == u.colony_id)).unwrap_or(false))
        .map(|b| (b.id, b.cell))
        .collect();
    out.sort_by_key(|(bid, cell)| {
        let main = world.buildings.get(bid).map(|b| is_main_storage(&b.type_id)).unwrap_or(false);
        (if main { 0 } else { 1 }, u.cell.chebyshev(*cell), *bid)
    });
    out
}

fn haul_kind(res: &str) -> &'static str { if res == "berries" { ORDER_FORAGE_HAUL } else { ORDER_HAUL } }

fn claim_carried(world: &mut WorldState, uid: u32) -> (String, i32) {
    if let Some(u) = world.units.get_mut(&uid) { let res = u.carry_type.clone(); let amt = u.carry_amount; u.carry_type.clear(); u.carry_amount = 0; (res, amt) } else { (String::new(), 0) }
}

fn stock_target(_world: &WorldState, _owner: u32, res: &str, data: &GameData) -> f64 { data.resources.get(res).map(|d| d.gather_target).unwrap_or(0.0) }

/// Keep the cargo in hand and wait on the current cell for the next order. Deliberately does not
/// touch `carry_type` / `carry_amount`.
fn hold_with_cargo(world: &mut WorldState, uid: u32) {
    if let Some(mu) = world.units.get_mut(&uid) {
        let cell = mu.cell;
        mu.clear_orders();
        mu.order_kind = ORDER_HOLD.into();
        mu.order_cell = cell;
        mu.auto_order = false;
        mu.chop_progress = 0.0;
    }
}

/// Route a carrying colonist to the best reachable storage building. `source` is the deposit cell
/// to resume from after delivery. If there is no storage (or no reachable one) the colonist stays
/// put and waits with the cargo.
fn assign_haul_destination(world: &mut WorldState, uid: u32, data: &GameData, source: Cell) -> bool {
    let Some(u) = world.units.get(&uid).cloned() else { return false; };
    if u.carry_amount <= 0 || u.carry_type.is_empty() { return false; }
    let candidates = storage_candidates(world, &u);
    if candidates.is_empty() { hold_with_cargo(world, uid); return false; }
    let kind = haul_kind(&u.carry_type);
    for (_, dest) in candidates {
        if let Some(mu) = world.units.get_mut(&uid) {
            mu.haul_source_cell = source;
            mu.order_kind = kind.into();
            mu.order_task_id = 0;
            mu.order_cell = dest;
            mu.chop_progress = 0.0;
            mu.patrol_points.clear();
            mu.blocked_ticks = 0;
        }
        if u.cell.chebyshev(dest) <= 1 { return true; }
        if movement::issue_move(world, uid, dest, data) { return true; }
    }
    hold_with_cargo(world, uid);
    false
}

fn start_haul(world: &mut WorldState, uid: u32, data: &GameData) -> bool {
    let Some(u) = world.units.get(&uid).cloned() else { return false; };
    if u.carry_amount <= 0 || u.carry_type.is_empty() { return false; }
    assign_haul_destination(world, uid, data, u.order_cell)
}

/// Generic gather tick for every resource type. Resource is taken from the deposit into the
/// colonist's carry; the deposit cell is never credited to the colony directly.
fn gather_tick(world: &mut WorldState, uid: u32, dt: f64, data: &GameData) {
    let Some(u) = world.units.get(&uid).cloned() else { return; };
    let Some(cell) = world.planet.sector(u.sector_id).and_then(|s| s.cell(u.order_cell.x, u.order_cell.y)).cloned() else { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; };
    if u.colony_id == 0 || world.colonies.get(&u.colony_id).is_none() { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; }
    let usable = !cell.resource.is_empty() && cell.amount > 0.0 && world.is_resource_unlocked(&cell.resource, data, u.owner);
    if !usable {
        // Deposit vanished / locked: haul whatever is already in hand, otherwise drop the order.
        if u.carry_amount > 0 { let _ = start_haul(world, uid, data); } else if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); }
        return;
    }
    let res = cell.resource.clone();
    if u.carry_amount > 0 && u.carry_type != res { return; }
    if u.carry_amount >= u.carry_capacity { let _ = start_haul(world, uid, data); return; }
    if u.cell.chebyshev(u.order_cell) > 1 { return; }
    let def = data.resources.get(&res).cloned().unwrap_or_default(); let level = u.skill_level(&def.requires.skill); if data.requirement_failed(&def.requires, level) { return; }
    if def.gather_target > 0.0 && world.player_stock_of(u.owner, &res) >= def.gather_target - 1e-6 {
        if u.carry_amount > 0 { let _ = start_haul(world, uid, data); } else if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); }
        return;
    }
    let mut rate = data.skill_rate(&def.requires.skill) * level as f64 * u.work_speed(data) * tech::gather_mult(world, u.owner, &res, data);
    if res == "wood" { rate *= 1.0 + u.item_mod(data, "woodcut_mult"); }
    let mut chop = u.chop_progress + rate * dt;
    let room = (u.carry_capacity - u.carry_amount).max(0);
    let whole = (chop + 1e-6).floor() as i32;
    let want = whole.min(room);
    let mut put = 0;
    if want > 0 {
        let avail = cell.amount + 1e-6;
        let take_units = if avail >= 1.0 { want.min(avail.floor() as i32) } else if cell.amount > 0.0 { 1 } else { 0 };
        if take_units > 0 {
            let take_frac = if avail >= 1.0 { take_units as f64 } else { cell.amount };
            if let Some(sc) = world.planet.sector_mut(u.sector_id).and_then(|s| s.cell_mut(u.order_cell.x, u.order_cell.y)) { sc.take_resource(take_frac); }
            put = take_units.min(room);
            chop = (chop - put as f64).max(0.0);
            if let Some(mu) = world.units.get_mut(&uid) { mu.carry_type = res.clone(); mu.carry_amount += put; mu.add_skill_xp(&def.requires.skill, put as f64, data); }
            if let Some(c) = world.colonies.get_mut(&u.colony_id) { c.harvest_pressure += put as f64; }
        }
    }
    let exhausted = world.planet.sector(u.sector_id).and_then(|s| s.cell(u.order_cell.x, u.order_cell.y)).map(|c| c.amount <= 1e-6).unwrap_or(false);
    if let Some(mu) = world.units.get_mut(&uid) { mu.chop_progress = if exhausted { 0.0 } else { chop }; }
    if exhausted {
        let Some(u2) = world.units.get(&uid).cloned() else { return; };
        if u2.carry_amount > 0 { let _ = start_haul(world, uid, data); } else if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); }
        return;
    }
    let Some(u2) = world.units.get(&uid).cloned() else { return; };
    if u2.carry_amount >= u2.carry_capacity { let _ = start_haul(world, uid, data); }
    let _ = put;
}

/// Physical haul of gathered cargo (wood, berries and every other resource). Delivery is credited
/// to `colony.stock` only when the colonist has arrived next to the storage building.
fn haul_tick(world: &mut WorldState, uid: u32, data: &GameData) {
    let Some(u) = world.units.get(&uid).cloned() else { return; };
    if u.carry_amount <= 0 || u.carry_type.is_empty() { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; }
    if world.colonies.get(&u.colony_id).is_none() { hold_with_cargo(world, uid); return; }
    // The building we were heading to may have been removed; re-plan to another real storage.
    if !storage_candidates(world, &u).iter().any(|(_, c)| *c == u.order_cell) {
        if !assign_haul_destination(world, uid, data, u.haul_source_cell) { return; }
    }
    // Re-read: routing may have redirected us to a different storage building above.
    let Some(u) = world.units.get(&uid).cloned() else { return; };
    let destination = u.order_cell;
    if u.cell.chebyshev(destination) > 1 {
        if !u.is_moving() {
            if !movement::issue_move(world, uid, destination, data) {
                let _ = assign_haul_destination(world, uid, data, u.haul_source_cell);
            }
        }
        return;
    }
    // Arrived at the storage: only now does the resource reach the colony stock.
    let (claimed_res, amount) = claim_carried(world, uid);
    if amount <= 0 { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; }
    if let Some(c) = world.colonies.get_mut(&u.colony_id) { c.add_stock(&claimed_res, amount as f64); }
    let source = u.haul_source_cell;
    let target = stock_target(world, u.owner, &claimed_res, data);
    let still_needed = target <= 0.0 || world.player_stock_of(u.owner, &claimed_res) < target - 1e-6;
    let (src_res, src_amount) = world.planet.sector(u.sector_id).and_then(|s| s.cell(source.x, source.y)).map(|c| (c.resource.clone(), c.amount)).unwrap_or_default();
    let src_ok = src_res == claimed_res && src_amount > 0.0 && world.is_resource_unlocked(&src_res, data, u.owner);
    let auto = u.auto_order;
    if let Some(mu) = world.units.get_mut(&uid) {
        mu.clear_orders();
        mu.haul_source_cell = source;
        if src_ok && still_needed {
            mu.order_kind = ORDER_GATHER.into();
            mu.order_cell = source;
            mu.order_task_id = 0;
            mu.auto_order = auto;
        }
    }
    if src_ok && still_needed && u.cell.chebyshev(source) > 1 {
        if !movement::issue_move(world, uid, source, data) { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } }
    }
}

/// Put the whole carried stack on the ground. Normally that is the unit's current cell; if that
/// cell already holds a different resource type (the single deposit layer cannot hold two types),
/// the nearest passable empty/same-type cell is used instead so no resource is lost. Returns true
/// when the cargo was placed and the hands were cleared.
pub fn drop_carried(world: &mut WorldState, uid: u32) -> bool {
    let Some(u) = world.units.get(&uid).cloned() else { return false; };
    if u.carry_amount <= 0 || u.carry_type.is_empty() { return false; }
    let res = u.carry_type.clone();
    let amount = u.carry_amount as f64;
    let Some(sector) = world.planet.sector(u.sector_id) else { return false; };
    let compatible = |c: &SectorCell| c.passable && (c.resource.is_empty() || c.resource == res);
    let free_for_drop = |c: &SectorCell| compatible(c) && c.occupant_kind != "building" && c.unit_ids.is_empty();
    let mut target: Option<Cell> = sector.cell(u.cell.x, u.cell.y).filter(|c| compatible(c)).map(|_| u.cell);
    if target.is_none() {
        let mut best: Option<(i32, i32, i32, Cell)> = None;
        for c in &sector.cells {
            if !free_for_drop(c) { continue; }
            let d = u.cell.chebyshev(Cell::new(c.x, c.y));
            let key = (d, c.y, c.x, Cell::new(c.x, c.y));
            if best.map(|b| key < b).unwrap_or(true) { best = Some(key); }
        }
        target = best.map(|(_, _, _, p)| p);
    }
    let Some(tc) = target else { return false; };
    let Some(cell) = world.planet.sector_mut(u.sector_id).and_then(|s| s.cell_mut(tc.x, tc.y)) else { return false; };
    if cell.resource.is_empty() {
        cell.resource = res.clone();
        cell.amount = 0.0;
        cell.max_amount = 0.0;
        cell.weight = 1.0;
        cell.deposit_id = 0;
        cell.deposit_size = 0;
        cell.surface_stone = false;
    }
    cell.amount += amount;
    if cell.max_amount < cell.amount { cell.max_amount = cell.amount; }
    if let Some(mu) = world.units.get_mut(&uid) { mu.carry_type.clear(); mu.carry_amount = 0; }
    true
}

fn mine_one(world: &mut WorldState, uid: u32, dt: f64, data: &GameData) {
    let Some(u) = world.units.get(&uid).cloned() else { return; }; let Some(b) = world.buildings.get(&u.order_task_id).cloned() else { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; };
    if u.sector_id != b.sector_id || u.cell.chebyshev(b.cell) > 1 { if !u.is_moving() && u.sector_id == b.sector_id { let _ = movement::issue_move(world, uid, b.cell, data); } return; }
    let Some(cell) = world.planet.sector(b.sector_id).and_then(|s| s.cell(b.cell.x, b.cell.y)).cloned() else { return; }; if cell.resource.is_empty() || cell.amount <= 0.0 { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; }
    let def = data.resources.get(&cell.resource).cloned().unwrap_or_default(); let level = u.skill_level("mining"); if data.requirement_failed(&def.requires, level) { return; }
    let rate = data.skill_rate("mining") * level as f64 * u.work_speed(data) * tech::gather_mult(world, u.owner, &cell.resource, data);
    let taken = world.planet.sector_mut(b.sector_id).and_then(|s| s.cell_mut(b.cell.x, b.cell.y)).map(|c| c.take_resource(rate * dt)).unwrap_or(0.0); if taken <= 0.0 { return; }
    let res = cell.resource.clone(); if let Some(c) = world.colonies.get_mut(&b.colony_id) { c.add_stock(&res, taken); c.harvest_pressure += taken; } if let Some(mu) = world.units.get_mut(&uid) { mu.add_skill_xp("mining", taken, data); }
    let depleted = world.planet.sector(b.sector_id).and_then(|s| s.cell(b.cell.x, b.cell.y)).map(|c| c.amount <= 1e-6).unwrap_or(false);
    if depleted { if let Some(sc) = world.planet.sector_mut(b.sector_id).and_then(|s| s.cell_mut(b.cell.x, b.cell.y)) { sc.amount = 0.0; } if let Some(bm) = world.buildings.get_mut(&b.id) { bm.exhausted = true; } if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } }
}

/// Production input run: take from colony stock and physically carry it to a production building.
fn carry_tick(world: &mut WorldState, uid: u32, data: &GameData) {
    let Some(u) = world.units.get(&uid).cloned() else { return; }; let Some(colony) = world.colonies.get(&u.colony_id).cloned() else { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; };
    if u.order_job.is_empty() || u.order_cell.x < 0 { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; }
    let destination = u.order_cell;
    if u.carry_amount <= 0 {
        if u.cell.chebyshev(colony.cell) > 1 { let _ = movement::issue_move(world, uid, colony.cell, data); return; }
        let Some(bid) = world.buildings.values().find(|b| b.complete && b.sector_id == u.sector_id && b.cell == destination).map(|b| b.id) else { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; };
        let need = world.buildings.get(&bid).and_then(|b| production::recipe_of(b, data)).and_then(|r| r.input.get(&u.order_job).copied()).map(|n| n - world.buildings[&bid].storage.get(&u.order_job).copied().unwrap_or(0.0)).unwrap_or(0.0).max(0.0);
        let take = need.min(u.carry_capacity as f64).min(colony.stock_of(&u.order_job)).floor() as i32; if take <= 0 { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; }
        if let Some(c) = world.colonies.get_mut(&colony.id) { *c.stock.entry(u.order_job.clone()).or_insert(0.0) = (c.stock_of(&u.order_job) - take as f64).max(0.0); }
        if let Some(mu) = world.units.get_mut(&uid) { mu.carry_type = u.order_job.clone(); mu.carry_amount = take; }
        let _ = movement::issue_move(world, uid, destination, data);
    } else {
        if u.cell.chebyshev(destination) > 1 { if !u.is_moving() { let _ = movement::issue_move(world, uid, destination, data); } return; }
        let Some(bid) = world.buildings.values().find(|b| b.complete && b.sector_id == u.sector_id && b.cell == destination).map(|b| b.id) else { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; };
        let (res, amt) = claim_carried(world, uid); if let Some(b) = world.buildings.get_mut(&bid) { *b.storage.entry(res).or_insert(0.0) += amt as f64; } if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); }
    }
}

pub fn tick(world: &mut WorldState, dt: f64, data: &GameData) {
    let ids: Vec<u32> = world.units.keys().copied().collect();
    for uid in ids {
        let Some(u) = world.units.get(&uid).cloned() else { continue; };
        match u.order_kind.as_str() {
            ORDER_CARRY => carry_tick(world, uid, data),
            ORDER_HAUL | ORDER_FORAGE_HAUL => haul_tick(world, uid, data),
            ORDER_MINE => mine_one(world, uid, dt, data),
            ORDER_GATHER => gather_tick(world, uid, dt, data),
            _ => {}
        }
    }
}
