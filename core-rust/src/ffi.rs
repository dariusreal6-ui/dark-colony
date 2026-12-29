//! C ABI for Unity (and any other host). All strings are NUL-terminated UTF-8.
//! Snapshot getters return the required byte length when the buffer is null/too small and only
//! write when `buf_cap >= required`. No Rust allocation is ever returned for the caller to free.
use crate::commands::{self, Command};
use crate::data::GameData;
use crate::snapshot;
use crate::world::WorldState;
use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

pub struct WorldHandle { world: WorldState, data: GameData }

thread_local! { static LAST_ERROR: RefCell<CString> = RefCell::new(CString::new("").unwrap()); }
fn set_error(message: impl AsRef<str>) { let clean = message.as_ref().replace('\0', " "); LAST_ERROR.with(|e| *e.borrow_mut() = CString::new(clean).unwrap_or_default()); }
fn read_cstr<'a>(ptr: *const c_char, what: &str) -> Result<&'a str, String> { if ptr.is_null() { return Err(format!("{what}: null pointer")); } unsafe { CStr::from_ptr(ptr).to_str().map_err(|e| format!("{what}: {e}")) } }
fn write_buffer(bytes: &[u8], out: *mut u8, cap: usize) -> usize { let needed = bytes.len(); if out.is_null() || cap < needed { return needed; } unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, needed); } needed }
fn json_buffer(text: &str, out: *mut u8, cap: usize) -> usize { write_buffer(text.as_bytes(), out, cap) }

#[no_mangle]
pub extern "C" fn dc_api_version() -> u32 { 0x0001_0001 }

/// Creates a complete new game: generation + starting colony + 3 colonists.
#[no_mangle]
pub extern "C" fn dc_world_create(seed: u64, data_dir_ptr: *const c_char) -> *mut WorldHandle {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let dir = read_cstr(data_dir_ptr, "data_dir_ptr")?; let data = GameData::load(Path::new(dir))?; let world = WorldState::new(seed, &data);
        Ok::<_, String>(Box::into_raw(Box::new(WorldHandle { world, data })))
    }));
    match result { Ok(Ok(ptr)) => { set_error(""); ptr }, Ok(Err(e)) => { set_error(e); std::ptr::null_mut() }, Err(_) => { set_error("panic in dc_world_create"); std::ptr::null_mut() } }
}

#[no_mangle]
pub extern "C" fn dc_world_destroy(ptr: *mut WorldHandle) {
    if ptr.is_null() { return; }
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe { drop(Box::from_raw(ptr)); }));
}

/// Enqueues a command JSON. Commands execute at `tick + input_delay` (or at their optional execute_tick).
/// Returns false for null pointers, invalid UTF-8/JSON or missing `type`; the world is not changed.
#[no_mangle]
pub extern "C" fn dc_enqueue_command_json(ptr: *mut WorldHandle, cmd_json_ptr: *const c_char) -> bool {
    if ptr.is_null() { set_error("dc_enqueue_command_json: null world"); return false; }
    let result = catch_unwind(AssertUnwindSafe(|| {
        let text = read_cstr(cmd_json_ptr, "cmd_json_ptr")?; let cmd = Command::from_json(text).ok_or_else(|| "invalid command JSON (type is required)".to_string())?;
        let handle = unsafe { &mut *ptr }; let ok = handle.world.enqueue_command(cmd, &handle.data); set_error(""); Ok::<bool, String>(ok)
    }));
    match result { Ok(Ok(ok)) => ok, Ok(Err(e)) => { set_error(e); false }, Err(_) => { set_error("panic in dc_enqueue_command_json"); false } }
}

/// Advances the fixed simulation by `steps` ticks and returns the FNV-1a state hash.
#[no_mangle]
pub extern "C" fn dc_tick(ptr: *mut WorldHandle, steps: u32) -> u64 {
    if ptr.is_null() { set_error("dc_tick: null world"); return 0; }
    match catch_unwind(AssertUnwindSafe(|| { let handle = unsafe { &mut *ptr }; crate::tick_steps(&mut handle.world, &handle.data, steps) })) { Ok(hash) => { set_error(""); hash }, Err(_) => { set_error("panic in dc_tick"); 0 } }
}

/// Binary DCRS snapshot of the whole 160x120 world. `sector_id` must be 0 (the single world sector;
/// -1 is accepted as a legacy alias). Query with (`null`, 0) for the required size.
#[no_mangle]
pub extern "C" fn dc_get_render_snapshot(ptr: *mut WorldHandle, sector_id: i32, out_buf_ptr: *mut u8, buf_cap: usize) -> usize {
    if ptr.is_null() { set_error("dc_get_render_snapshot: null world"); return 0; }
    let result = catch_unwind(AssertUnwindSafe(|| { let handle = unsafe { &*ptr }; snapshot::render_snapshot(&handle.world, &handle.data, sector_id) }));
    match result { Ok(Some(bytes)) => { set_error(""); write_buffer(&bytes, out_buf_ptr, buf_cap) }, Ok(None) => { set_error(format!("unknown sector {sector_id} (expected 0 or -1 for the world snapshot)")); 0 }, Err(_) => { set_error("panic in dc_get_render_snapshot"); 0 } }
}

/// Binary global-map snapshot (DCGM): one world-sector record + province table. Query with (`null`, 0) for the required size.
#[no_mangle]
pub extern "C" fn dc_get_global_map_snapshot(ptr: *mut WorldHandle, out_buf_ptr: *mut u8, buf_cap: usize) -> usize {
    if ptr.is_null() { set_error("dc_get_global_map_snapshot: null world"); return 0; }
    let result = catch_unwind(AssertUnwindSafe(|| { let handle = unsafe { &*ptr }; snapshot::global_map_snapshot(&handle.world, &handle.data) }));
    match result { Ok(bytes) => { set_error(""); write_buffer(&bytes, out_buf_ptr, buf_cap) }, Err(_) => { set_error("panic in dc_get_global_map_snapshot"); 0 } }
}

#[no_mangle]
pub extern "C" fn dc_world_tick(ptr: *const WorldHandle) -> u64 { if ptr.is_null() { 0 } else { unsafe { (&*ptr).world.tick } } }
#[no_mangle]
pub extern "C" fn dc_world_seed(ptr: *const WorldHandle) -> u64 { if ptr.is_null() { 0 } else { unsafe { (&*ptr).world.planet.seed_value } } }
#[no_mangle]
pub extern "C" fn dc_state_hash(ptr: *const WorldHandle) -> u64 { if ptr.is_null() { 0 } else { unsafe { (&*ptr).world.state_hash() } } }

/// `query_actions` serialized as a UTF-8 JSON array; same buffer-size contract as snapshots.
#[no_mangle]
pub extern "C" fn dc_get_query_actions_json(ptr: *mut WorldHandle, player_id: u32, sector_id: u32, out_buf_ptr: *mut u8, buf_cap: usize) -> usize {
    if ptr.is_null() { set_error("dc_get_query_actions_json: null world"); return 0; }
    let result = catch_unwind(AssertUnwindSafe(|| { let handle = unsafe { &*ptr }; serde_json::to_string(&commands::query_actions(&handle.world, &handle.data, player_id, sector_id)).unwrap_or_else(|_| "[]".into()) }));
    match result { Ok(text) => { set_error(""); json_buffer(&text, out_buf_ptr, buf_cap) }, Err(_) => { set_error("panic in dc_get_query_actions_json"); 0 } }
}

/// Additive Stage-2 helper: compact UI state (stocks, clock, colonies, local units/buildings, research, metadata).
#[no_mangle]
pub extern "C" fn dc_get_ui_state_json(ptr: *mut WorldHandle, player_id: u32, sector_id: u32, out_buf_ptr: *mut u8, buf_cap: usize) -> usize {
    if ptr.is_null() { set_error("dc_get_ui_state_json: null world"); return 0; }
    let result = catch_unwind(AssertUnwindSafe(|| { let handle = unsafe { &*ptr }; serde_json::to_string(&commands::ui_state_json(&handle.world, &handle.data, player_id, sector_id)).unwrap_or_else(|_| "{}".into()) }));
    match result { Ok(text) => { set_error(""); json_buffer(&text, out_buf_ptr, buf_cap) }, Err(_) => { set_error("panic in dc_get_ui_state_json"); 0 } }
}
#[no_mangle]
pub extern "C" fn dc_get_last_result_json(ptr: *const WorldHandle, out_buf_ptr: *mut u8, buf_cap: usize) -> usize {
    if ptr.is_null() { return 0; } let result = catch_unwind(AssertUnwindSafe(|| { let handle = unsafe { &*ptr }; serde_json::to_string(&handle.world.last_result.clone().unwrap_or(serde_json::Value::Null)).unwrap_or_else(|_| "null".into()) }));
    match result { Ok(text) => json_buffer(&text, out_buf_ptr, buf_cap), Err(_) => 0 }
}
#[no_mangle]
pub extern "C" fn dc_last_error() -> *const c_char { LAST_ERROR.with(|e| e.borrow().as_ptr()) }
