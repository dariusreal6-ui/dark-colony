//! Starting roles, deterministic starting skills (1..=5) and autonomous work from the schedule.
use dark_colony_core::commands::{self, Command};
use dark_colony_core::data::GameData;
use dark_colony_core::rng::DetRng;
use dark_colony_core::world::*;
use dark_colony_core::step;
use serde_json::json;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn data() -> GameData { GameData::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")).unwrap() }

fn sorted_colonists(world: &WorldState) -> Vec<&Unit> {
    let mut units: Vec<&Unit> = world.units.values().filter(|u| u.is_colonist()).collect();
    units.sort_by_key(|u| u.id);
    units
}

fn work_tick(data: &GameData) -> u64 {
    let per_hour = (data.ticks_per_day() / 24).max(1);
    let hour = data.schedule_block_template("weekday").iter().position(|b| b == BLOCK_WORK).expect("weekday has a work block");
    hour as u64 * per_hour
}

fn is_work_order(kind: &str) -> bool {
    matches!(kind, ORDER_GATHER | ORDER_BUILD | ORDER_PRODUCE | ORDER_ODD_JOB | ORDER_MINE | ORDER_HAUL | ORDER_CARRY | ORDER_FORAGE_HAUL | ORDER_HUNT | ORDER_HUNT_HAUL)
}

fn resource_at(world: &WorldState, u: &Unit) -> String {
    world.planet.sector(u.sector_id).and_then(|s| s.cell(u.order_cell.x, u.order_cell.y)).map(|c| c.resource.clone()).unwrap_or_default()
}

/// Role -> work priorities and key skills that must be high (4..=5).
const ROLES: [(&str, &[&str], &[&str]); 3] = [
    ("farmer", &["plants", "cooking"], &["cooking", "plants", "foraging"]),
    ("gatherer", &["mining", "construction"], &["mining", "construction"]),
    ("researcher", &["intellectual", "crafting"], &["research", "crafting"]),
];

#[test]
fn starting_roles_roll_random_skills_and_nonzero_priorities() {
    let d = data();
    let w = WorldState::new(20261225, &d);
    let qs = d.quick_start();
    assert_eq!(qs.len(), 3, "quick_start must define the three starting roles");
    let units = sorted_colonists(&w);
    assert_eq!(units.len(), 3, "a new game starts with exactly three colonists");

    let mut seen_roles = BTreeSet::new();
    for (i, u) in units.iter().enumerate() {
        let profile = &qs[i];
        let role = profile.get("role").and_then(|v| v.as_str()).expect("quick_start entry has a role");
        assert_eq!(u.role_id, role, "unit {} must receive quick_start role {}", u.id, role);
        assert!(seen_roles.insert(role.to_string()), "each starting colonist gets a distinct role");
        let (_, key_skills, role_priorities) = ROLES.iter().find(|(r, _, _)| *r == role).expect("known starting role");

        // Every starting skill is a random value in 1..=5; the role's key skills are 4 or 5.
        assert_eq!(u.skills.len(), d.colonist_start_skills("settler").len());
        assert!(u.skills.values().all(|v| (1..=5).contains(v)), "{role}: starting skills must stay in 1..=5: {:?}", u.skills);
        for skill in *key_skills {
            let level = u.skill_level(skill);
            assert!((4..=5).contains(&level), "{role}: key skill {skill} must be 4..=5, got {level} ({:?})", u.skills);
        }

        // Quick-start priorities are already active at spawn and every work type is non-zero.
        let order = d.work_order();
        assert_eq!(u.priorities.len(), order.len(), "{role}: all work types must be present in priorities");
        for work in &order {
            let p = u.priority_of(work);
            assert!((1..=4).contains(&p), "{role}: priority for {work} must be non-zero (1..=4), got {p}");
        }
        for work in *role_priorities {
            assert!(u.priority_of(work) > 0, "{role}: role work {work} must have a non-zero priority");
        }
        assert!(u.has_any_priority());
        assert_eq!(u.role_id, role, "role id is stored on the unit");
    }
    let expected: BTreeSet<String> = ["farmer", "gatherer", "researcher"].into_iter().map(String::from).collect();
    assert_eq!(seen_roles, expected, "three start colonists: farmer, gatherer and researcher");
}

#[test]
fn starting_skills_are_deterministic_from_world_seed_and_unit_id_without_global_rng() {
    let d = data();
    let a = WorldState::new(20261225, &d);
    let same = WorldState::new(20261225, &d);
    let other = WorldState::new(777, &d);
    let ua = sorted_colonists(&a);
    let ub = sorted_colonists(&same);
    let uo = sorted_colonists(&other);
    let mut different = false;
    for i in 0..3 {
        assert_eq!(ua[i].role_id, ub[i].role_id);
        assert_eq!(ua[i].role_id, uo[i].role_id, "role order does not depend on the world seed");
        assert_eq!(ua[i].skills, ub[i].skills, "same seed must reproduce starting skills");
        assert_eq!(ua[i].priorities, ub[i].priorities, "same seed must reproduce priorities");
        assert!(uo[i].skills.values().all(|v| (1..=5).contains(v)), "seed 777: skills stay in 1..=5: {:?}", uo[i].skills);
        let (_, key_skills, _) = ROLES.iter().find(|(r, _, _)| *r == uo[i].role_id.as_str()).expect("known role");
        for skill in *key_skills {
            assert!((4..=5).contains(&uo[i].skill_level(skill)), "seed 777, {}: {skill} must be 4..=5", uo[i].role_id);
        }
        if ua[i].skills != uo[i].skills { different = true; }
    }
    assert!(different, "a different world seed must produce a different random skill spread");

    // The pure roll is keyed by (world seed, unit id, role): changing either seed or unit id changes it.
    let base = d.colonist_start_skills("settler");
    let role_skills: Vec<String> = vec!["plants".into(), "cooking".into()];
    let one = roll_starting_skills(20261225, 1, "farmer", &base, &role_skills, &d);
    let same_again = roll_starting_skills(20261225, 1, "farmer", &base, &role_skills, &d);
    let other_unit = roll_starting_skills(20261225, 2, "farmer", &base, &role_skills, &d);
    let other_seed = roll_starting_skills(20261226, 1, "farmer", &base, &role_skills, &d);
    assert_eq!(one, same_again);
    assert_ne!(one, other_unit, "unit id must be part of the starting-skill seed");
    assert_ne!(one, other_seed, "world seed must be part of the starting-skill seed");

    // Starting skill rolls use a local DetRng and never consume the world's global RNG stream.
    assert_eq!(a.rng.state(), DetRng::new(20261225 ^ 0x5A5A_5A5A).state());
    assert_eq!(other.rng.state(), DetRng::new(777 ^ 0x5A5A_5A5A).state());
}

#[test]
fn starting_colonists_auto_work_from_schedule_and_keep_manual_orders() {
    let d = data();
    let mut w = WorldState::new(20261225, &d);
    assert!(w.command_queue.is_empty() && w.command_results.is_empty(), "a new game needs no player command");

    // Tick through the first day: sleep/rest/free blocks execute normally, then the first work block
    // (08:00 by the default weekday template) must assign all three colonists without any command.
    let wt = work_tick(&d);
    while w.tick < wt { step(&mut w, &d, 0.1); }
    assert_eq!(w.tick, wt);
    let units: Vec<Unit> = sorted_colonists(&w).into_iter().cloned().collect();
    for u in &units {
        assert!(u.auto_order, "{} ({}) must be auto-assigned at the first work block, order={:?}", u.name, u.role_id, u.order_kind);
        assert!(is_work_order(&u.order_kind), "{} ({}) must have a work order, got {:?}", u.name, u.role_id, u.order_kind);
    }

    // The priorities steer the first work block along the roles: farmer -> berries, gatherer -> wood/stone/clay.
    let farmer = units.iter().find(|u| u.role_id == "farmer").cloned().expect("farmer");
    let gatherer = units.iter().find(|u| u.role_id == "gatherer").cloned().expect("gatherer");
    assert_eq!(farmer.order_kind, ORDER_GATHER, "farmer should start foraging");
    assert_eq!(resource_at(&w, &farmer), "berries", "farmer's highest available role work is foraging berries");
    assert_eq!(gatherer.order_kind, ORDER_GATHER, "gatherer should start mining/gathering");
    let gathered_res = resource_at(&w, &gatherer);
    assert!(matches!(gathered_res.as_str(), "wood" | "stone" | "clay"), "gatherer should target a start-zone mining resource, got {gathered_res:?}");
    assert!(!farmer.is_moving(), "farmer can gather berries from an adjacent start-zone cell");

    // Give the farmer a manual MOVE order while auto work is running; the schedule must not replace it.
    let manual_uid = farmer.id;
    let origin = farmer.cell;
    let candidates: Vec<Cell> = {
        let sec = w.planet.sector(farmer.sector_id).unwrap();
        let mut cells = Vec::new();
        for dist in 12..=18i32 {
            for dy in -dist..=dist { for dx in -dist..=dist {
                if dx.abs().max(dy.abs()) != dist { continue; }
                let p = origin + Cell::new(dx, dy);
                if let Some(c) = sec.cell(p.x, p.y) {
                    if c.passable && !c.entry_blocked && c.occupant_kind != "building" && c.occupant_id == 0 && c.unit_ids.is_empty() && c.resource.is_empty() { cells.push(p); }
                }
            } }
        }
        cells
    };
    assert!(!candidates.is_empty(), "the start area must have free cells 12..18 macro cells away");
    let mut target = None;
    for p in candidates {
        let cmd = Command::from_value(&json!({"type": "move", "player": 1, "unit_ids": [manual_uid], "target_cell": [p.x, p.y]})).unwrap();
        let res = commands::execute(&mut w, &d, &cmd);
        if res.get("ok").and_then(|v| v.as_bool()) == Some(true) { target = Some(p); break; }
    }
    let target = target.expect("a reachable manual move target");
    assert_ne!(target, origin);
    let manual = w.units.get(&manual_uid).unwrap().clone();
    assert_eq!(manual.order_kind, ORDER_MOVE);
    assert!(!manual.auto_order, "manual order must be marked as manual");
    assert!(manual.is_moving(), "manual move must install a micro path");

    for _ in 0..20 { step(&mut w, &d, 0.1); }
    let manual = w.units.get(&manual_uid).unwrap().clone();
    assert_eq!(manual.order_kind, ORDER_MOVE, "schedule must not override a manual move order with auto work");
    assert!(!manual.auto_order);
    assert_ne!(manual.cell, origin, "the manually moved colonist must have started walking");

    // Let the two auto workers do their job; by tick +80 at least one resource is in their hands
    // (no warehouse exists yet, so the physical-carry model keeps it in carry) or already delivered.
    while w.tick < wt + 80 { step(&mut w, &d, 0.1); }
    let stock: f64 = w.colonies.values().flat_map(|c| c.stock.values().copied()).sum();
    let carried: Vec<(String, i32, f64)> = sorted_colonists(&w).iter().filter(|u| u.id != manual_uid).map(|u| (u.role_id.clone(), u.carry_amount, u.chop_progress)).collect();
    assert!(stock > 0.0 || carried.iter().any(|(_, carry, chop)| *carry > 0 || *chop > 0.0), "auto workers must actually gather something: stock={stock}, carried={carried:?}");
    assert!(w.units[&manual_uid].cell.chebyshev(origin) >= 2, "manual target must be far enough to observe the move order, target={target:?}");

    let manual = w.units.get(&manual_uid).unwrap().clone();
    assert!(!manual.auto_order, "manual move must never flip back to auto_order while walking");
    assert!(manual.order_kind == ORDER_MOVE || manual.auto_pause_ticks > 0, "manual order must still take precedence over auto work: order={:?}, pause={}", manual.order_kind, manual.auto_pause_ticks);
}

#[test]
fn later_colonists_inherit_quick_start_priorities_without_starting_role_skills() {
    let d = data();
    let mut w = WorldState::new(20261225, &d);
    let colony_cell = w.colonies.values().next().unwrap().cell;
    let spot = {
        let sec = w.planet.sector(0).unwrap();
        let mut found = None;
        for r in 2..=4i32 {
            for dy in -r..=r { for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r { continue; }
                let p = colony_cell + Cell::new(dx, dy);
                if let Some(c) = sec.cell(p.x, p.y) {
                    if c.passable && !c.entry_blocked && c.unit_ids.is_empty() && c.occupant_kind.is_empty() && c.resource.is_empty() && !w.colonies.values().any(|col| col.cell == p) { found = Some(p); break; }
                }
            } if found.is_some() { break; } }
            if found.is_some() { break; }
        }
        found
    };
    let spot = spot.expect("a free cell near the colony for a later colonist");
    let uid = w.spawn_colonist(1, 0, spot, &d, -1, 0).expect("a later colonist can spawn");
    let u = &w.units[&uid];
    assert!(u.role_id.is_empty(), "later colonists are not given a starting role id");
    assert!(u.skills.values().all(|v| *v == 1), "later colonists keep the settler baseline skills: {:?}", u.skills);
    assert!(u.has_any_priority(), "later colonists must not stand idle: they inherit quick_start work priorities");
    for work in d.work_order() { assert!(u.priority_of(&work) > 0, "later colonist priority for {work} must be non-zero"); }
}
