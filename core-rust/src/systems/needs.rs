//! Satiety, eating, starvation, fatigue and joy (NeedsSystem.gd).
use crate::data::GameData;
use crate::systems::{movement, tech};
use crate::world::*;

fn colony_of(world: &WorldState, u: &Unit) -> Option<Colony> {
    if let Some(c) = world.colonies.get(&u.colony_id) { return Some(c.clone()); }
    world.colonies.values().find(|c| c.owner == u.owner && c.sector_id == u.sector_id).cloned()
}
fn has_food(colony: &Colony, data: &GameData) -> bool {
    let gain = data.needs_num("eat", "satiety_gain", 0.25); let per = data.needs_num("eat", "food_per_satiety", 1.0); let cost = gain * per;
    data.eat_sources().iter().any(|r| data.resources.get(r).map(|d| d.food_value > 0.0 && colony.stock_of(r) + 1e-6 >= cost / d.food_value).unwrap_or(false))
}

fn start_eat(world: &mut WorldState, uid: u32, data: &GameData) {
    let Some(u) = world.units.get(&uid).cloned() else { return; };
    let Some(colony) = colony_of(world, &u) else { return; };
    if !has_food(&colony, data) { return; }
    let resume = EatResume { kind: u.order_kind.clone(), cell: u.order_cell, task: u.order_task_id, job: u.order_job.clone(), skill: u.order_skill.clone(), auto: u.auto_order };
    if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); mu.eat_resume = Some(resume); mu.order_kind = ORDER_EAT.into(); mu.order_task_id = colony.id; mu.order_cell = colony.cell; }
    if u.cell.chebyshev(colony.cell) > 1 { let _ = movement::issue_move(world, uid, colony.cell, data); }
}

fn resume(world: &mut WorldState, uid: u32, data: &GameData) {
    let Some(mu) = world.units.get_mut(&uid) else { return; };
    let resume = mu.eat_resume.take(); mu.order_kind.clear(); mu.order_cell = Cell::new(-1, -1); mu.order_task_id = 0; mu.order_job.clear(); mu.order_skill.clear();
    let Some(r) = resume else { return; };
    if r.kind.is_empty() || r.kind == ORDER_EAT { return; }
    mu.order_kind = r.kind.clone(); mu.order_cell = r.cell; mu.order_task_id = r.task; mu.order_job = r.job; mu.order_skill = r.skill; mu.auto_order = r.auto;
    let work = matches!(r.kind.as_str(), ORDER_GATHER | ORDER_BUILD | ORDER_PRODUCE | ORDER_HAUL | ORDER_MINE | ORDER_FORAGE_HAUL | ORDER_HUNT | ORDER_HUNT_HAUL | ORDER_CARRY);
    if work && mu.cell.chebyshev(r.cell) > 1 { let _ = movement::issue_move(world, uid, r.cell, data); }
}

fn tick_eat(world: &mut WorldState, uid: u32, data: &GameData) {
    let Some(u) = world.units.get(&uid).cloned() else { return; };
    let Some(colony) = world.colonies.get(&u.order_task_id).cloned() else { if let Some(mu) = world.units.get_mut(&uid) { mu.clear_orders(); } return; };
    if u.cell.chebyshev(colony.cell) > 1 {
        if !u.is_moving() { let _ = movement::issue_move(world, uid, colony.cell, data); }
        return;
    }
    let gain = data.needs_num("eat", "satiety_gain", 0.25); let cost = gain * data.needs_num("eat", "food_per_satiety", 1.0);
    let mut paid = false; let mut joy_bonus = 0.0;
    for rid in data.eat_sources() {
        let Some(def) = data.resources.get(&rid) else { continue; }; if def.food_value <= 0.0 { continue; }
        let need = cost / def.food_value;
        if colony.stock_of(&rid) + 1e-6 < need { continue; }
        if let Some(c) = world.colonies.get_mut(&colony.id) { let mut pay = std::collections::BTreeMap::new(); pay.insert(rid.clone(), need); if c.pay(&pay) { paid = true; joy_bonus = def.joy_bonus * tech::joy_bonus(world, u.owner, data); break; } }
    }
    if !paid { resume(world, uid, data); return; }
    if let Some(mu) = world.units.get_mut(&uid) { mu.satiety = (mu.satiety + gain).clamp(0.0, 1.0); mu.joy = (mu.joy + joy_bonus).clamp(1.0, 100.0); }
    resume(world, uid, data);
}

pub fn tick(world: &mut WorldState, dt: f64, data: &GameData) {
    let ids: Vec<u32> = world.units.keys().copied().collect(); let tpd = data.ticks_per_day() as f64;
    let hunger = data.needs_num("satiety", "hunger_threshold", 0.6); let eat_gain = data.needs_num("eat", "satiety_gain", 0.25);
    let hours_per_sec = data.tick_rate() * 24.0 / tpd; let f_hours = dt * hours_per_sec;
    let awake = data.needs_num("schedule", "fatigue", 0.05);
    let awake_h = data.num(&data.schedule, &["fatigue", "awake_per_hour"], 0.05); let sleep_h = data.num(&data.schedule, &["fatigue", "sleep_per_hour"], 0.14); let rest_h = data.num(&data.schedule, &["fatigue", "rest_per_hour"], 0.07);
    let _ = awake;
    for uid in ids {
        let Some(u) = world.units.get(&uid).cloned() else { continue; }; if !u.is_colonist() || u.is_dead() { continue; }
        let consumption = data.colonist_consumption(&u.type_id);
        if let Some(mu) = world.units.get_mut(&uid) { mu.satiety = (mu.satiety - consumption / tpd).clamp(0.0, 1.0); }
        let u = world.units.get(&uid).cloned().unwrap();
        if u.satiety <= 0.0 {
            let loss = data.needs_num("health", "hp_loss_per_second_at_zero", 0.5) * dt;
            if let Some(mu) = world.units.get_mut(&uid) { mu.hp = (mu.hp - loss).max(0.0); }
            if world.units.get(&uid).map(|x| x.is_dead()).unwrap_or(false) { world.remove_unit(uid); continue; }
        }
        let u = world.units.get(&uid).cloned().unwrap();
        if u.order_kind != ORDER_EAT && u.satiety < hunger { start_eat(world, uid, data); }
        let u = world.units.get(&uid).cloned().unwrap();
        if u.order_kind == ORDER_EAT { tick_eat(world, uid, data); }
        let Some(mut u) = world.units.get(&uid).cloned() else { continue; };
        match u.order_kind.as_str() { ORDER_SLEEP => u.sleep_debt = (u.sleep_debt - sleep_h * f_hours).max(0.0), ORDER_REST => u.sleep_debt = (u.sleep_debt - rest_h * f_hours).max(0.0), _ => u.sleep_debt = (u.sleep_debt + awake_h * f_hours).min(1.0) }
        let hp_frac = (u.hp / u.max_hp.max(1.0)).clamp(0.0, 1.0);
        let mut joy_target = 45.0 + (u.satiety - 0.5) * 36.0 + (hp_frac - 0.5) * 30.0;
        let fatigue_joy = data.num(&data.schedule, &["fatigue", "joy_penalty"], 30.0);
        joy_target -= u.sleep_debt * fatigue_joy;
        match u.order_kind.as_str() { ORDER_SLEEP => joy_target += 10.0, ORDER_REST => joy_target += 7.0, ORDER_EAT => joy_target += 5.0, ORDER_NONE | ORDER_HOLD => joy_target += 2.0, _ => {} }
        if u.satiety < hunger { joy_target -= 10.0; } if u.in_combat { joy_target -= 12.0; }
        joy_target = joy_target.clamp(1.0, 100.0); u.joy = (u.joy + (joy_target - u.joy) * 0.04).clamp(1.0, 100.0);
        if let Some(mu) = world.units.get_mut(&uid) { mu.sleep_debt = u.sleep_debt; mu.joy = u.joy; }
        let _ = eat_gain;
    }
}
