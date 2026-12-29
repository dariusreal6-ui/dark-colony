//! Squads: manual formation only. Idle colonists are never bundled automatically; the player creates
//! and disbands squads explicitly.
use crate::world::*;

pub fn form_squad(world: &mut WorldState, owner: u32, unit_ids: &[u32], auto_formed: bool, name: &str) -> Result<u32, String> {
    let mut ids = unit_ids.to_vec(); ids.sort_unstable(); ids.dedup(); if ids.len() < 2 { return Err("need at least 2 units".into()); } if ids.len() > 20 { return Err("squad max 20 units".into()); }
    let Some(first) = world.units.get(&ids[0]) else { return Err("no unit".into()); }; let sector = first.sector_id; let cell = first.cell;
    for id in &ids { let Some(u) = world.units.get(id) else { return Err("no unit".into()); }; if u.owner != owner { return Err("not_owner".into()); } if u.sector_id != sector { return Err("different sectors".into()); } if u.is_dead() { return Err("dead unit".into()); } }
    for id in &ids { world.detach_from_squad(*id); }
    let sid = world.next_squad_id; world.next_squad_id += 1; let leader = ids[0];
    let sq = Squad { id: sid, owner, sector_id: sector, member_ids: ids.clone(), leader_id: leader, cell, name: name.to_string(), order_kind: String::new(), order_cell: Cell::new(-1, -1), target_unit_id: 0, in_combat: false, auto_formed };
    world.squads.insert(sid, sq); for id in ids { if let Some(u) = world.units.get_mut(&id) { u.squad_id = sid; } } Ok(sid)
}

pub fn refresh_squad_orders(world: &mut WorldState) {
    let mut remove = Vec::new();
    for (sid, sq) in world.squads.iter_mut() {
        sq.member_ids.retain(|id| world.units.get(id).map(|u| !u.is_dead() && u.owner == sq.owner && u.squad_id == *sid).unwrap_or(false));
        if sq.member_ids.len() < 2 { remove.push(*sid); continue; }
        if !sq.member_ids.contains(&sq.leader_id) { sq.leader_id = sq.member_ids[0]; }
        if let Some(leader) = world.units.get(&sq.leader_id) { sq.sector_id = leader.sector_id; sq.cell = leader.cell; sq.order_kind = leader.order_kind.clone(); sq.order_cell = leader.order_cell; sq.target_unit_id = if leader.order_kind == ORDER_ATTACK { leader.order_task_id } else { 0 }; }
        sq.in_combat = sq.member_ids.iter().any(|id| world.units.get(id).map(|u| u.in_combat).unwrap_or(false));
    }
    for sid in remove { world.disband_squad(sid); }
}

pub fn tick(world: &mut WorldState, _dt: f64) {
    refresh_squad_orders(world);
}
