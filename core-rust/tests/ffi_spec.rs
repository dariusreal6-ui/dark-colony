use dark_colony_core::ffi::*;
use std::collections::BTreeSet;
use std::ffi::CString;
use std::ptr::null_mut;

fn data_dir() -> CString { CString::new(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data").to_string_lossy().as_bytes()).unwrap() }
fn read_u16(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
fn read_i16(b: &[u8], o: usize) -> i16 { i16::from_le_bytes([b[o], b[o + 1]]) }
fn read_u32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn read_i32(b: &[u8], o: usize) -> i32 { i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn read_f32(b: &[u8], o: usize) -> f32 { f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn read_u64(b: &[u8], o: usize) -> u64 { let mut a = [0u8; 8]; a.copy_from_slice(&b[o..o + 8]); u64::from_le_bytes(a) }
fn skip_table(b: &[u8], pos: &mut usize, count: usize) { for _ in 0..count { let n = read_u16(b, *pos) as usize; *pos += 2 + n; } }

fn validate_local_layout(b: &[u8]) -> usize {
    let w = read_u16(b, 20) as usize; let h = read_u16(b, 22) as usize; let cells = read_u32(b, 24) as usize; let units = read_u32(b, 28) as usize; let builds = read_u32(b, 32) as usize; let deposits = read_u32(b, 36) as usize; assert_eq!(cells, w * h);
    let flags = read_u32(b, 44); assert_eq!(flags, 3, "world snapshot must carry province table + world flag");
    let mut pos = 48usize; skip_table(b, &mut pos, read_u16(b, 40) as usize); pos += cells * 32 + units * 76 + builds * 44;
    for _ in 0..deposits { let n = read_u16(b, pos + 20) as usize; pos += 24 + n * 4; }
    assert_eq!(pos + 4, b.len() - read_u32(b, pos) as usize * 24, "province table must end the DCRS buffer");
    let pc = read_u32(b, pos) as usize; pos += 4 + pc * 24;
    assert_eq!(pos, b.len(), "local snapshot layout must consume the whole buffer");
    pc
}
fn validate_global_layout(b: &[u8]) -> usize {
    let w = read_u16(b, 20) as usize; let h = read_u16(b, 22) as usize; let sectors = read_u32(b, 16) as usize; let builds = read_u32(b, 36) as usize; let units = read_u32(b, 40) as usize; let routes = read_u32(b, 44) as usize;
    let mut pos = 48usize; skip_table(b, &mut pos, read_u16(b, 28) as usize); skip_table(b, &mut pos, read_u16(b, 30) as usize);
    for _ in 0..sectors { let n = b[pos + 19] as usize; pos += 49 + n * 4 + w * h * 6; }
    let pc = read_u32(b, pos) as usize; pos += 4 + pc * 24; // province table follows the world-sector record
    pos += builds * 36 + units * 76;
    for _ in 0..routes { let n = read_u16(b, pos + 12) as usize; pos += 16 + n * 12; }
    assert_eq!(pos, b.len(), "global snapshot layout must consume the whole buffer");
    pc
}

#[test]
fn c_abi_creates_ticks_commands_and_world_snapshots() {
    assert_eq!(dc_world_create(1, std::ptr::null()), null_mut::<WorldHandle>());
    assert_eq!(dc_tick(null_mut(), 1), 0); dc_world_destroy(null_mut());
    let dir = data_dir(); let seed = 20261225u64;
    let h1 = dc_world_create(seed, dir.as_ptr()); let h2 = dc_world_create(seed, dir.as_ptr()); assert!(!h1.is_null() && !h2.is_null());
    assert_eq!(dc_world_seed(h1), seed); assert_eq!(dc_world_tick(h1), 0);
    {
        let hash1 = dc_tick(h1, 20); let hash2 = dc_tick(h2, 20); assert_ne!(hash1, 0); assert_eq!(hash1, hash2); assert_eq!(dc_state_hash(h1), hash1); assert_eq!(dc_world_tick(h1), 20);
        let bad = CString::new("{not json").unwrap(); assert!(!dc_enqueue_command_json(h1, bad.as_ptr())); assert!(!dc_enqueue_command_json(h1, std::ptr::null()));
        let cmd = CString::new(r#"{"type":"hold_position","player":1,"unit_ids":[1]}"#).unwrap(); assert!(dc_enqueue_command_json(h1, cmd.as_ptr())); assert!(dc_enqueue_command_json(h1, cmd.as_ptr()));
        let _ = dc_tick(h1, 6);
        let mut last = vec![0u8; 4096]; let n = dc_get_last_result_json(h1, last.as_mut_ptr(), last.len()); assert!(n > 0 && n <= last.len()); let text = std::str::from_utf8(&last[..n]).unwrap(); assert!(text.contains("\"ok\":true"), "command result: {text}"); assert!(text.contains("hold_position"), "{text}");
        let mut q = vec![0u8; 65536]; let qn = dc_get_query_actions_json(h1, 1, 0, q.as_mut_ptr(), q.len()); assert!(qn > 2, "query_actions should not be empty"); let qt = std::str::from_utf8(&q[..qn]).unwrap(); assert!(qt.starts_with('[')); assert!(qt.contains("\"type\""));
        let ui_required = dc_get_ui_state_json(h1, 1, 0, null_mut(), 0); assert!(ui_required > 100); let mut ui = vec![0u8; ui_required]; assert_eq!(dc_get_ui_state_json(h1, 1, 0, ui.as_mut_ptr(), ui.len()), ui_required); let ut = std::str::from_utf8(&ui).unwrap(); assert!(ut.starts_with('{') && ut.contains("\"stock\"") && ut.contains("\"buildings_meta\"") && ut.contains("\"squads\"") && ut.contains("\"colonies\""), "ui state: {}", &ut[..ut.len().min(200)]);
        let _ = h2;
    }
    // DCRS: the whole 160x120 world; sector_id 0 is the single world sector, -1 is a legacy alias.
    let required = dc_get_render_snapshot(h1, 0, null_mut(), 0); assert!(required > 48 + 19200 * 32, "required world snapshot bytes {required}");
    let mut buf = vec![0u8; required]; assert_eq!(dc_get_render_snapshot(h1, 0, buf.as_mut_ptr(), required - 1), required); assert!(buf.iter().all(|b| *b == 0), "undersized buffer must not be written");
    assert_eq!(dc_get_render_snapshot(h1, 0, buf.as_mut_ptr(), required), required); assert_eq!(&buf[..4], b"DCRS"); assert_eq!(read_u16(&buf, 4), 1); assert_eq!(read_u16(&buf, 6), 48); assert_eq!(read_u64(&buf, 8), dc_world_tick(h1));
    assert_eq!(read_i32(&buf, 16), 0, "world snapshot sector_id"); let gw = read_u16(&buf, 20) as usize; let gh = read_u16(&buf, 22) as usize; assert_eq!((gw, gh), (160, 120)); assert_eq!(read_u32(&buf, 24) as usize, 19200); assert_eq!(read_u32(&buf, 44), 3);
    let pc = validate_local_layout(&buf); assert!((24..=30).contains(&pc), "province count {pc}");
    // Legacy alias -1 returns the identical world snapshot; an unknown sector id is an error.
    let mut alias = vec![0u8; required]; assert_eq!(dc_get_render_snapshot(h1, -1, alias.as_mut_ptr(), required), required); assert_eq!(alias, buf);
    assert_eq!(dc_get_render_snapshot(h1, 9999, buf.as_mut_ptr(), required), 0);
    // Cells: reserved byte (offset 31) = province id 1..N, 0 only for ocean/unassigned cells.
    let mut pos = 48usize; let resource_count = read_u16(&buf, 40) as usize; skip_table(&mut buf, &mut pos, resource_count);
    let mut pids = BTreeSet::new(); let mut ocean = 0usize; let mut unassigned_land = 0usize;
    for _ in 0..19200 { let terrain = buf[pos]; let pid = buf[pos + 31]; assert!(pid <= pc as u8, "province id {pid} out of range"); if terrain == 0 { ocean += 1; assert_eq!(pid, 0, "ocean cells must not belong to a province"); } else if pid == 0 { unassigned_land += 1; } else { pids.insert(pid); } pos += 32; }
    assert_eq!(pids, (1..=pc as u8).collect::<BTreeSet<_>>(), "every province id must be present in the cell grid");
    assert!(ocean > 0); let _ = unassigned_land;
    // Units: 3 start colonists on distinct macro cells and distinct micro positions, with continuous render_x/render_y.
    let unit_count = read_u32(&buf, 28) as usize; let bld_count = read_u32(&buf, 32) as usize; let dep_count = read_u32(&buf, 36) as usize;
    let upos = pos; pos += unit_count * 76 + bld_count * 44;
    assert!(unit_count >= 3); let mut cells = BTreeSet::new(); let mut renders = BTreeSet::new();
    for i in 0..unit_count {
        let o = upos + i * 76; let cx = read_i32(&buf, o + 12); let cy = read_i32(&buf, o + 16); let nx = read_i32(&buf, o + 20); let ny = read_i32(&buf, o + 24); let flags = buf[o + 31]; let rx = read_f32(&buf, o + 60); let ry = read_f32(&buf, o + 64);
        assert!((0..160).contains(&cx) && (0..120).contains(&cy)); assert!((0..160).contains(&nx) && (0..120).contains(&ny));
        assert!((rx - cx as f32).abs() <= 0.34 + 1e-4, "render_x {rx} must stay inside macro cell {cx}"); assert!((ry - cy as f32).abs() <= 0.34 + 1e-4, "render_y {ry} must stay inside macro cell {cy}");
        if i < 3 {
            assert_eq!(flags & 8, 0, "idle colonist must not be flagged moving");
            // Hex micro grid: render_x/render_y = macro centre + local axial (dq+dr/2, dr)/3 for dq,dr in -1..1.
            let ox = (rx - cx as f32) * 3.0; let oy = (ry - cy as f32) * 3.0; let dr = oy.round(); let dq = ox - dr * 0.5;
            assert!((dq - dq.round()).abs() < 1e-4 && (dr - oy).abs() < 1e-4, "render offset ({ox},{oy}) must be a hex micro slot");
            assert!((-1.0..=1.0).contains(&dq.round()) && (-1.0..=1.0).contains(&dr), "render offset ({ox},{oy}) out of the hex micro grid");
            cells.insert((cx, cy)); renders.insert((rx.to_bits(), ry.to_bits()));
        }
    }
    assert_eq!(cells.len(), 3, "3 starting colonists must occupy 3 different macro cells");
    assert_eq!(renders.len(), 3, "3 starting colonists must occupy different micro cells");
    for _ in 0..dep_count { let n = read_u16(&buf, pos + 20) as usize; pos += 24 + n * 4; }
    let dcr_provinces = read_u32(&buf, pos) as usize; assert_eq!(dcr_provinces, pc);
    // DCGM: one world-sector record + province table + buildings/units/routes.
    let global_required = dc_get_global_map_snapshot(h1, null_mut(), 0); assert!(global_required > 48); let mut gbuf = vec![0u8; global_required]; assert_eq!(dc_get_global_map_snapshot(h1, gbuf.as_mut_ptr(), global_required - 1), global_required); assert!(gbuf.iter().all(|b| *b == 0)); assert_eq!(dc_get_global_map_snapshot(h1, gbuf.as_mut_ptr(), global_required), global_required);
    assert_eq!(&gbuf[..4], b"DCGM"); assert_eq!(read_u16(&gbuf, 4), 1); assert_eq!(read_u16(&gbuf, 6), 48); assert_eq!(read_u64(&gbuf, 8), dc_world_tick(h1));
    assert_eq!(read_u32(&gbuf, 16), 1, "DCGM must describe exactly one world sector"); assert_eq!(read_u16(&gbuf, 20) as usize, 160); assert_eq!(read_u16(&gbuf, 22) as usize, 120); assert_eq!(read_i32(&gbuf, 24), 0, "capital_sector_id");
    assert_eq!(read_u32(&gbuf, 32), 1, "one starting colony"); assert!(read_u32(&gbuf, 40) >= 3); let g_routes = read_u32(&gbuf, 44) as usize; assert_eq!(g_routes, read_u32(&gbuf, 40) as usize, "every unit has a route record (idle units have a one-point route)");
    let gpc = validate_global_layout(&gbuf); assert_eq!(gpc, pc, "province table count must match DCRS");
    // Walk the DCGM prefix to inspect the world-sector record and province table.
    let mut gp = 48usize; let g_res_count = read_u16(&gbuf, 28) as usize; let g_bld_count = read_u16(&gbuf, 30) as usize; skip_table(&mut gbuf, &mut gp, g_res_count); skip_table(&mut gbuf, &mut gp, g_bld_count);
    assert_eq!(read_u32(&gbuf, gp), 0, "world-sector id"); assert_eq!(gbuf[gp + 19], 0, "no neighbour sectors"); assert_eq!(gbuf[gp + 17], 1, "world sector is the capital"); assert_eq!(gbuf[gp + 18], 1, "world sector explored");
    gp += 49; let mut gids = BTreeSet::new();
    for _ in 0..19200 { let mini = gp + 5; let pid = gbuf[mini]; if gbuf[gp] != 0 && pid != 0 { gids.insert(pid); } gp += 6; }
    assert_eq!(gids, (1..=pc as u8).collect::<BTreeSet<_>>(), "DCGM mini cells carry province ids in the reserved byte");
    assert_eq!(read_u32(&gbuf, gp) as usize, pc); gp += 4 + pc * 24;
    gp += bld_count * 36 + unit_count * 76;
    for i in 0..g_routes {
        let pts = read_u16(&gbuf, gp + 12) as usize; assert!(pts >= 1, "route {i} must have at least a current position");
        let mut p = gp + 16;
        for _ in 0..pts { assert_eq!(read_u32(&gbuf, p), 0, "route point sector_id"); let q = read_i16(&gbuf, p + 4); let r = read_i16(&gbuf, p + 6); let lx = read_i16(&gbuf, p + 8); let ly = read_i16(&gbuf, p + 10); assert!((0..160).contains(&q) && (0..120).contains(&r)); assert!((0..3).contains(&lx) && (0..3).contains(&ly), "micro local coords {lx},{ly}"); p += 12; }
        gp += 16 + pts * 12;
    }
    assert_eq!(gp, gbuf.len(), "DCGM layout must consume the whole buffer");
    dc_world_destroy(h1); dc_world_destroy(h2);
}

#[test]
fn invalid_world_and_sector_are_safe() {
    assert_eq!(dc_world_tick(std::ptr::null()), 0); assert_eq!(dc_state_hash(std::ptr::null()), 0); assert_eq!(dc_get_render_snapshot(null_mut(), 0, null_mut(), 0), 0); assert_eq!(dc_get_global_map_snapshot(null_mut(), null_mut(), 0), 0);
    let dir = data_dir(); let h = dc_world_create(42, dir.as_ptr()); assert!(!h.is_null()); assert_eq!(dc_get_render_snapshot(h, 77, null_mut(), 0), 0); assert!(dc_get_render_snapshot(h, 0, null_mut(), 0) > 0); assert!(dc_get_render_snapshot(h, -1, null_mut(), 0) > 0); dc_world_destroy(h);
}
