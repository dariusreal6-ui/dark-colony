//! Dark Colony simulation core: pure Rust, deterministic, Godot-free.
pub mod commands;
#[cfg(feature = "dev_tools")]
pub mod dev_tools;
pub mod data;
pub mod ffi;
pub mod generator;
pub mod hash;
pub mod pathfinding;
pub mod rng;
pub mod snapshot;
pub mod systems;
pub mod world;

pub use data::GameData;
pub use world::WorldState;

pub fn version() -> &'static str { env!("CARGO_PKG_VERSION") }

/// One fixed simulation step (dt is the fixed tick delta). Commands scheduled for this tick run first.
pub fn step(world: &mut WorldState, data: &GameData, dt: f64) {
    world.tick += 1;
    commands::process_due_commands(world, data);
    systems::regen::tick(world, dt, data);
    systems::movement::tick(world, dt, data);
    systems::needs::tick(world, dt, data);
    systems::schedule::tick(world, data);
    systems::wildlife::tick(world, dt, data);
    systems::gather::tick(world, dt, data);
    // Skills: gather/build/hunt/combat add XP directly in their systems. Teaching is handled in commands::teach_tick.
    commands::teach_tick(world, dt, data);
    systems::combat::tick(world, dt, data);
    systems::construction::tick(world, dt, data);
    systems::production::tick(world, dt, data);
    systems::research::tick(world, dt, data);
    systems::colony::tick(world, dt, data);
    let mut pids: Vec<u32> = world.player_ids.clone(); for c in world.colonies.values() { if !pids.contains(&c.owner) { pids.push(c.owner); } } for u in world.units.values() { if !pids.contains(&u.owner) { pids.push(u.owner); } } pids.sort_unstable(); pids.dedup();
    for pid in pids { world.update_visibility(pid, data); }
    systems::squad::tick(world, dt);
    systems::province::tick(world, dt, data);
}

pub fn tick_steps(world: &mut WorldState, data: &GameData, steps: u32) -> u64 {
    let dt = 1.0 / data.tick_rate();
    for _ in 0..steps { step(world, data, dt); }
    world.state_hash()
}
