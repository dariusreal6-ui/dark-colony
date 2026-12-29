//! Deterministic single-world generation.
//!
//! One continent of 160x120 macro hexes (`sector_id = 0`) is generated as a pure function of
//! `(seed, x, y)`, then its connected land is partitioned into 24..30 contiguous nominal provinces
//! by multi-source BFS from farthest-point seeds. Resources are placed per province/biome; the
//! capital is a coastal start with wood, stone, berries and clay within two hexes.
use crate::data::GameData;
use crate::rng::DetRng;
use crate::world::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const BIOME_BY_LAT: [&str; 9] = ["volcanic_peaks", "highlands", "temperate_forest", "cliffs", "wetlands", "plains", "copper_badlands", "sandy_coast", "dunes"];
const START_BIOMES: [&str; 2] = ["temperate_forest", "plains"];

fn hash_noise(x: i32, y: i32, seed: u64) -> f64 {
    let mut z = seed ^ ((x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)) ^ ((y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 11) as f64) / ((1u64 << 53) as f64)
}
fn smooth(t: f64) -> f64 { t * t * t * (t * (t * 6.0 - 15.0) + 10.0) }
fn value_noise(x: f64, y: f64, seed: u64) -> f64 {
    let x0 = x.floor() as i32; let y0 = y.floor() as i32;
    let tx = smooth(x - x.floor()); let ty = smooth(y - y.floor());
    let a = hash_noise(x0, y0, seed); let b = hash_noise(x0 + 1, y0, seed);
    let c = hash_noise(x0, y0 + 1, seed); let d = hash_noise(x0 + 1, y0 + 1, seed);
    (a + (b - a) * tx) * (1.0 - ty) + (c + (d - c) * tx) * ty
}
fn fbm(x: f64, y: f64, seed: u64, octaves: usize) -> f64 {
    let mut amp = 0.5; let mut freq = 1.0; let mut total = 0.0; let mut norm = 0.0;
    for i in 0..octaves { total += amp * value_noise(x * freq, y * freq, seed.wrapping_add(i as u64 * 0x9E37_79B9)); norm += amp; amp *= 0.5; freq *= 2.0; }
    total / norm
}
fn ridged(x: f64, y: f64, seed: u64, octaves: usize) -> f64 { let a = fbm(x, y, seed, octaves); 1.0 - (2.0 * a - 1.0).abs() }

/// Pure terrain function: a large organic continent with an ocean rim, interior seas/bays,
/// collision ridges and climate belts. Water threshold at 0.34 keeps roughly half the map land.
pub fn terrain_fields(seed: u64, x: i32, y: i32, w: i32, h: i32, data: &GameData) -> (String, i32, bool) {
    let fx = x as f64; let fy = y as f64;
    let cx = (w as f64 - 1.0) * 0.5; let cy = (h as f64 - 1.0) * 0.5;
    // Domain-warped radial falloff gives peninsulas, bays and a ragged coastline.
    let wq = fx + (fbm(fx * 0.060 + 17.0, fy * 0.060 - 9.0, seed ^ 0x4F1B_BCDC_BFA5_1331, 3) - 0.5) * 15.0;
    let wr = fy + (fbm(fx * 0.060 - 31.0, fy * 0.060 + 23.0, seed ^ 0x94D0_49BB_1331_11EB, 3) - 0.5) * 15.0;
    let nx = (wq - cx) / (w as f64 * 0.5); let ny = (wr - cy) / (h as f64 * 0.5);
    let radial = (nx * nx + ny * ny).sqrt();
    let big = fbm(fx * 0.034 + 19.0, fy * 0.042 - 7.0, seed ^ 0x6E6F_7264_616C_6573, 5);
    let detail = fbm(fx * 0.150 - 3.0, fy * 0.150 + 11.0, seed ^ 0xB4B5_1C2D_3E4F_5061, 3);
    let wet = fbm(fx * 0.070 + 7.0, fy * 0.065 - 19.0, seed ^ 0x8EBC_6AF0_9C88_C6E3, 4);
    let ridge = ridged(fx * 0.095 + 13.0, fy * 0.095 - 5.0, seed ^ 0xE703_7ED1_A0B4_28DB, 3);
    let mut elev = 0.56 + (big - 0.5) * 1.12 + (detail - 0.5) * 0.16 - radial.powf(2.3) * 0.62;
    // Collision belt: ridged mountain chains grow where the continental noise is high.
    elev += (ridge - 0.62).max(0.0) * 0.60 * ((big - 0.42) / 0.25).clamp(0.0, 1.0);
    let water_level = 0.34;
    if elev <= water_level { return ("water".into(), terrain_height(data, "water"), false); }
    let forest_threshold = data.generation_f("forest_noise_threshold", 0.58).clamp(0.42, 0.78);
    let temp = 1.0 - (fy / (h as f64 * 0.62) - 0.82).abs().min(1.0);
    let terrain = if elev >= 0.90 { "rock_peaks" }
        else if elev >= 0.82 { "cliffs" }
        else if elev >= 0.73 { "mountain" }
        else if elev >= 0.63 { "hills" }
        else if elev < 0.43 { "lowland" }
        else if wet > 0.61 && elev < 0.49 { "lowland" }
        else if temp > 0.20 && wet > forest_threshold - 0.08 && elev < 0.64 { "forest" }
        else { "land" };
    let def = data.terrain.get(terrain);
    let height = def.and_then(|v| v.get("height")).and_then(|v| v.as_i64()).unwrap_or(1) as i32;
    let passable = def.and_then(|v| v.get("passable")).and_then(|v| v.as_bool()).unwrap_or(true);
    (terrain.into(), height, passable)
}

fn in_set_series(res: &str) -> bool { matches!(res, "clay" | "healing_herbs" | "quartz_sand" | "salt" | "peat" | "stone") }

/// BFS over passable hex neighbours starting at `from`; returns a row-major mask.
fn land_component(sec: &Sector, from: Cell) -> Vec<bool> {
    let n = (sec.width * sec.height) as usize; let mut seen = vec![false; n];
    let Some(c0) = sec.cell(from.x, from.y) else { return seen; };
    if !c0.passable { return seen; }
    let mut q = VecDeque::new(); q.push_back(from); seen[(from.y * sec.width + from.x) as usize] = true;
    while let Some(c) = q.pop_front() {
        let ax = c.offset_to_axial();
        for d in DIRS { let nb = (ax + d).axial_to_offset(); if !in_bounds(nb, sec.width, sec.height) { continue; } let i = (nb.y * sec.width + nb.x) as usize; if seen[i] || !sec.cells[i].passable { continue; } seen[i] = true; q.push_back(nb); }
    }
    seen
}

/// Coastal capital: 3x3 flat passable footprint, plenty of passable ring-2 cells, near the centre.
fn choose_capital(sec: &Sector, seed: u64) -> Cell {
    let center_cell = Cell::new((sec.width - 1) / 2, (sec.height - 1) / 2);
    let mut best: Option<((i32, i32, i32, i64), Cell)> = None;
    for pass in 0..3 {
        for y in 3..sec.height - 3 { for x in 3..sec.width - 3 {
            let c = Cell::new(x, y);
            let mut ring1 = true; let mut pass2 = 0i32; let mut coast = false; let mut forest = false;
            for dy in -2..=2 { for dx in -2..=2 {
                let p = c + Cell::new(dx, dy);
                let Some(sc) = sec.cell(p.x, p.y) else { if dx.abs() <= 1 && dy.abs() <= 1 { ring1 = false; } continue; };
                if dx.abs() <= 1 && dy.abs() <= 1 { if !sc.passable || sc.height > 2 { ring1 = false; } }
                if dx.abs().max(dy.abs()) == 2 { if sc.passable { pass2 += 1; } if sc.terrain == "water" { coast = true; } if sc.terrain == "forest" { forest = true; } }
            } }
            if !ring1 { continue; }
            let ok = match pass { 0 => coast && pass2 >= 14, 1 => coast && pass2 >= 10, _ => pass2 >= 8 };
            if !ok { continue; }
            let dist = c.hex_distance(center_cell);
            let within = if dist <= 46 { 0 } else { 1 };
            let no_forest = if forest { 0 } else { 1 };
            let tie = (hash_noise(x, y, seed ^ 0x51ED_270B_5F36_1D93) * 1_000_000.0) as i64;
            let score = (within, no_forest, dist, tie);
            if best.as_ref().map(|b| score < b.0).unwrap_or(true) { best = Some((score, c)); }
        } }
        if best.is_some() { break; }
    }
    best.map(|b| b.1).unwrap_or(center_cell)
}

fn flatten_start(sec: &mut Sector, cap: Cell, data: &GameData) {
    let land_h = terrain_height(data, "land");
    for dy in -1..=1 { for dx in -1..=1 { if let Some(c) = sec.cell_mut(cap.x + dx, cap.y + dy) {
        c.terrain = "land".into(); c.height = land_h; c.passable = true; c.clear_resource(); c.entry_blocked = false; c.occupant_id = 0; c.occupant_kind.clear();
    } } }
}

fn per_hex_amount(seed: u64, data: &GameData, res: &str) -> f64 {
    let def = data.resources.get(res); let cell_max = def.map(|d| d.cell_max).unwrap_or(20.0);
    let mut hr = DetRng::new(crate::hash::fnv1a_32_str(&format!("{seed}|deposit|{res}")) as u64);
    cell_max * (0.55 + 0.40 * hr.f64())
}

fn place_stone(sec: &mut Sector, base: Cell, data: &GameData, next_deposit: &mut u32) -> bool {
    let Some(c) = sec.cell_mut(base.x, base.y) else { return false; };
    if !c.passable || !c.resource.is_empty() || c.surface_stone { return false; }
    let Some(def) = data.resources.get("stone") else { return false; };
    if !def.terrain.iter().any(|t| t == &c.terrain) { return false; }
    let amount = 3.0 + (hash_noise(base.x, base.y, *next_deposit as u64 + 77) * 4.0).floor().min(3.0);
    c.resource = "stone".into(); c.amount = amount; c.max_amount = amount; c.weight = 1.0; c.deposit_id = *next_deposit; *next_deposit += 1; c.deposit_size = 1; c.surface_stone = true;
    true
}

fn place_deposit_from_seeds(sec: &Sector, res: &str, want: usize, rng: &mut DetRng, forbidden: &BTreeSet<Cell>, data: &GameData, mut seeds: Vec<Cell>, ridge_only: bool) -> Vec<Cell> {
    let Some(def) = data.resources.get(res) else { return Vec::new(); };
    let valid = |p: Cell| sec.cell(p.x, p.y).map(|c| {
        if !c.passable || !c.resource.is_empty() || forbidden.contains(&p) || !def.terrain.iter().any(|t| t == &c.terrain) { return false; }
        if ridge_only { DIRS.iter().any(|d| { let n = (p.offset_to_axial() + *d).axial_to_offset(); sec.cell(n.x, n.y).map(|nc| nc.terrain == "cliffs" || nc.terrain == "mountain" || nc.terrain == "rock_peaks").unwrap_or(false) }) } else { true }
    }).unwrap_or(false);
    seeds.retain(|p| valid(*p)); rng.shuffle(&mut seeds);
    for seed_cell in seeds.into_iter().take(120) {
        let mut chosen = vec![seed_cell]; let mut frontier = vec![seed_cell];
        while chosen.len() < want && !frontier.is_empty() {
            let pos = frontier.remove(rng.range_usize(0, frontier.len())); let ax = pos.offset_to_axial();
            let mut neigh: Vec<Cell> = DIRS.iter().map(|d| (ax + *d).axial_to_offset()).collect(); rng.shuffle(&mut neigh);
            for n in neigh { if chosen.len() >= want { break; } if chosen.contains(&n) || !valid(n) { continue; } chosen.push(n); frontier.push(n); }
        }
        if chosen.len() == want { return chosen; }
    }
    Vec::new()
}

fn deposit_cells(sec: &mut Sector, cells: &[Cell], res: &str, amount: f64, max_amount: f64, deposit_id: u32, surface_stone: bool) {
    for p in cells { if let Some(c) = sec.cell_mut(p.x, p.y) { c.resource = res.into(); c.amount = amount; c.max_amount = max_amount; c.weight = 1.0; c.deposit_id = deposit_id; c.deposit_size = cells.len() as i32; c.surface_stone = surface_stone; } }
}

/// Ridge-foot ore clusters: finite 1..3-cell deposits with identical per-hex stock per resource.
fn place_ridge_ores(sec: &mut Sector, seed: u64, data: &GameData, per_hex: &BTreeMap<String, f64>, next_deposit: &mut u32, cap_zone: &BTreeSet<Cell>, capital_province_cells: &BTreeSet<Cell>) {
    let mut rng = DetRng::new(seed ^ 0x0F0E_0D0C_0B0A_0908);
    let mut size_cycle = 0usize;
    let wants: [(&str, usize); 6] = [("iron", 5), ("coal", 5), ("copper_ore", 3), ("tin_ore", 3), ("metal", 4), ("gold", 3)];
    for (res, count_want) in wants {
        let Some(def) = data.resources.get(res) else { continue; };
        for _ in 0..count_want {
            let mut forbidden = cap_zone.clone();
            if res == "iron" || res == "gold" { forbidden.extend(capital_province_cells.iter().copied()); }
            let mut ridge_seeds = Vec::new(); let mut all_seeds = Vec::new();
            for c in &sec.cells {
                if !c.passable || !c.resource.is_empty() { continue; }
                let p = Cell::new(c.x, c.y); if forbidden.contains(&p) || !def.terrain.iter().any(|t| t == &c.terrain) { continue; }
                all_seeds.push(p);
                let near_ridge = DIRS.iter().any(|d| { let n = (p.offset_to_axial() + *d).axial_to_offset(); sec.cell(n.x, n.y).map(|nc| nc.terrain == "cliffs" || nc.terrain == "mountain" || nc.terrain == "rock_peaks").unwrap_or(false) });
                if near_ridge { ridge_seeds.push(p); }
            }
            let want = 1 + (size_cycle % 3); size_cycle += 1;
            let mut cells = place_deposit_from_seeds(sec, res, want, &mut rng, &forbidden, data, ridge_seeds, true);
            if cells.is_empty() { cells = place_deposit_from_seeds(sec, res, want, &mut rng, &forbidden, data, all_seeds, false); }
            if cells.is_empty() { continue; }
            let amount = *per_hex.get(res).unwrap_or(&def.cell_max);
            let deposit_id = *next_deposit; *next_deposit += 1;
            deposit_cells(sec, &cells, res, amount, def.cell_max, deposit_id, false);
        }
    }
}

fn generate_resources(sec: &mut Sector, provinces: &[Province], seed: u64, data: &GameData, capital_cell: Cell, capital_province_id: u32, next_deposit: &mut u32) {
    let per_hex_by_res: BTreeMap<String, f64> = data.resources.iter().filter(|(_, d)| d.kind == "finite").map(|(res, _)| (res.clone(), per_hex_amount(seed, data, res))).collect();
    let cap_zone: BTreeSet<Cell> = { let mut s = BTreeSet::new(); for dy in -2..=2 { for dx in -2..=2 { s.insert(capital_cell + Cell::new(dx, dy)); } } s };
    let capital_province_cells: BTreeSet<Cell> = provinces.iter().find(|p| p.id == capital_province_id).map(|p| p.cells.iter().copied().collect()).unwrap_or_default();
    place_ridge_ores(sec, seed, data, &per_hex_by_res, next_deposit, &cap_zone, &capital_province_cells);
    // Every forest cell carries wood (dense forest cover).
    let wood_max = data.resources.get("wood").map(|d| d.cell_max).unwrap_or(20.0);
    for c in &mut sec.cells { if c.terrain == "forest" && c.passable { c.resource = "wood".into(); c.max_amount = wood_max; c.amount = wood_max * (0.65 + 0.35 * hash_noise(c.x, c.y, seed ^ 0x5700_D000)); c.weight = 1.0; c.deposit_id = 0; c.deposit_size = 0; c.surface_stone = false; } }
    // Per-province surface series (clay, quartz sand, salt, herbs, peat...) keyed by province biome.
    for prov in provinces {
        let mut set_res: Vec<String> = data.biomes.get(&prov.biome).map(|b| b.deposit_types.iter().filter(|r| data.resources.get(*r).map(|d| d.kind == "finite").unwrap_or(false) && in_set_series(r) && *r != "stone").cloned().collect()).unwrap_or_default();
        for r in ["clay", "quartz_sand"] { if data.resources.get(r).is_some() && !set_res.iter().any(|x| x == r) { set_res.push(r.to_string()); } }
        let mut rng = DetRng::new(crate::hash::fnv1a_32_str(&format!("{seed}|province|{}", prov.id)) as u64);
        let prov_cells: BTreeSet<Cell> = prov.cells.iter().copied().collect();
        let mut forbidden = cap_zone.clone(); forbidden.extend(prov_cells.iter().filter(|p| !prov_cells.contains(*p)));
        for res in &set_res {
            let count_want = if res == "clay" { 2 } else { 1 };
            for k in 0..count_want {
                let want_size = 1 + ((prov.id as usize + k + res.len()) % 2);
                let near_water_only = res == "quartz_sand" || res == "salt";
                let Some(def) = data.resources.get(res) else { continue; };
                let mut coastal: Vec<Cell> = Vec::new(); let mut all: Vec<Cell> = Vec::new();
                for p in &prov.cells {
                    if forbidden.contains(p) { continue; }
                    let Some(c) = sec.cell(p.x, p.y) else { continue; };
                    if !c.passable || !c.resource.is_empty() || !def.terrain.iter().any(|t| t == &c.terrain) { continue; }
                    let near_water = DIRS.iter().any(|d| { let n = (p.offset_to_axial() + *d).axial_to_offset(); sec.cell(n.x, n.y).map(|nc| nc.terrain == "water").unwrap_or(false) });
                    if near_water || c.terrain == "lowland" { coastal.push(*p); }
                    all.push(*p);
                }
                let seeds = if !coastal.is_empty() { coastal } else if near_water_only { Vec::new() } else { all };
                if seeds.is_empty() { continue; }
                let cells = place_deposit_from_seeds(sec, res, want_size, &mut rng, &forbidden, data, seeds, false);
                if cells.is_empty() { continue; }
                let per_cell = *per_hex_by_res.get(res).unwrap_or(&def.cell_max); let deposit_id = *next_deposit; *next_deposit += 1;
                deposit_cells(sec, &cells, res, per_cell, def.cell_max, deposit_id, false);
            }
        }
        // Rare surface stones on this province's valid terrain (singleton deposit, 3..6 units).
        let surface_allowed = data.biomes.get(&prov.biome).map(|b| b.surface_stones).unwrap_or(false);
        let stone_terrain: Vec<String> = data.resources.get("stone").map(|d| d.terrain.clone()).unwrap_or_default();
        if surface_allowed {
            let mut candidates: Vec<Cell> = prov.cells.iter().copied().filter(|p| { let Some(c) = sec.cell(p.x, p.y) else { return false; }; c.passable && c.resource.is_empty() && !c.surface_stone && stone_terrain.iter().any(|t| t == &c.terrain) && !cap_zone.contains(p) }).collect();
            rng.shuffle(&mut candidates); let mut placed = 0;
            for p in &candidates { if placed >= 2 { break; } if rng.chance(0.06) { if place_stone(sec, *p, data, next_deposit) { placed += 1; } } }
            if placed == 0 { for p in &candidates { if place_stone(sec, *p, data, next_deposit) { break; } } }
        }
    }
    // Berry bushes (renewable layer) and wildlife dens are distributed over the whole world.
    let berr_cfg = data.wildlife.get("berries").cloned().unwrap_or(Value::Null);
    let berr_chance = berr_cfg.get("chance").and_then(|v| v.as_f64()).unwrap_or(0.16);
    let berr_min = berr_cfg.get("min_per_sector").and_then(|v| v.as_u64()).unwrap_or(3) as usize * 4;
    let berr_max = berr_cfg.get("max_per_sector").and_then(|v| v.as_u64()).unwrap_or(9) as usize * 4;
    let bmax = data.resources.get("berries").map(|d| d.cell_max).unwrap_or(12.0);
    let berr_terrain: Vec<String> = data.resources.get("berries").map(|d| d.terrain.clone()).unwrap_or_default();
    let mut brng = DetRng::new(crate::hash::fnv1a_32_str(&format!("{seed}|berries")) as u64);
    let mut eligible: Vec<Cell> = sec.cells.iter().filter(|c| c.passable && c.resource.is_empty() && berr_terrain.iter().any(|t| t == &c.terrain)).map(|c| Cell::new(c.x, c.y)).filter(|p| !cap_zone.contains(p)).collect();
    brng.shuffle(&mut eligible);
    let mut placed = 0usize;
    for p in eligible { if placed >= berr_max { break; } if brng.chance(berr_chance) { let frac = { let v = berr_cfg.get("initial_min_fraction").and_then(|v| v.as_f64()).unwrap_or(0.7); let mx = berr_cfg.get("initial_max_fraction").and_then(|v| v.as_f64()).unwrap_or(1.0); v + (mx - v) * brng.f64() }; if let Some(c) = sec.cell_mut(p.x, p.y) { c.resource = "berries".into(); c.amount = bmax * frac; c.max_amount = bmax; c.deposit_id = 0; c.deposit_size = 0; c.surface_stone = false; placed += 1; } } }
    if placed < berr_min {
        let mut extra: Vec<Cell> = sec.cells.iter().filter(|c| c.passable && c.resource.is_empty() && berr_terrain.iter().any(|t| t == &c.terrain)).map(|c| Cell::new(c.x, c.y)).filter(|p| !cap_zone.contains(p)).collect();
        extra.sort_by_key(|p| (p.hex_distance(capital_cell), p.y, p.x));
        for p in extra { if placed >= berr_min { break; } if let Some(c) = sec.cell_mut(p.x, p.y) { c.resource = "berries".into(); c.amount = bmax; c.max_amount = bmax; c.deposit_id = 0; c.deposit_size = 0; c.surface_stone = false; placed += 1; } }
    }
    // Dens: separate deterministic layer, never on resources or near the capital.
    let den_cfg = data.wildlife.get("dens").cloned().unwrap_or(Value::Null);
    let dmin = den_cfg.get("min_per_sector").and_then(|v| v.as_u64()).unwrap_or(2) as usize * 4; let dmax = den_cfg.get("max_per_sector").and_then(|v| v.as_u64()).unwrap_or(4) as usize * 4;
    let allowed_den: Vec<String> = den_cfg.get("allowed_terrain").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_else(|| vec!["land".into(), "forest".into(), "lowland".into()]);
    let clearance = den_cfg.get("capital_clearance").and_then(|v| v.as_u64()).unwrap_or(2) as i32;
    let mut drng = DetRng::new(crate::hash::fnv1a_32_str(&format!("{seed}|dens")) as u64);
    let want = drng.range_usize(dmin, dmax + 1);
    let mut dens = Vec::new();
    let mut candidates: Vec<Cell> = sec.cells.iter().filter(|c| c.passable && c.resource.is_empty() && allowed_den.iter().any(|t| t == &c.terrain) && Cell::new(c.x, c.y).chebyshev(capital_cell) > clearance).map(|c| Cell::new(c.x, c.y)).collect();
    drng.shuffle(&mut candidates);
    for p in candidates { if dens.len() >= want { break; } if let Some(c) = sec.cell_mut(p.x, p.y) { if c.resource.is_empty() && c.passable { dens.push(Den { id: 0, sector_id: 0, cell: p, spawn_timer: 0.0 }); } } }
    for (i, d) in dens.iter_mut().enumerate() { d.id = (i + 1) as u32; }
    sec.dens = dens;
}

fn ensure_start_resources(sec: &mut Sector, data: &GameData, next_deposit: &mut u32, seed: u64, cap: Cell) -> bool {
    let positions: Vec<Cell> = { let mut v: Vec<Cell> = Vec::new(); for dy in -2i32..=2 { for dx in -2i32..=2 { if dx.abs().max(dy.abs()) == 2 { v.push(cap + Cell::new(dx, dy)); } } } v.sort_by_key(|p| (p.chebyshev(cap), p.y, p.x)); v };
    let has = |sec: &Sector, res: &str| positions.iter().any(|p| sec.cell(p.x, p.y).map(|c| c.resource == res && c.amount > 0.0).unwrap_or(false));
    // 1) Surface stone within radius 2 (or repurpose a ring-2 land/forest cell).
    if !positions.iter().any(|p| sec.cell(p.x, p.y).map(|c| c.surface_stone && c.resource == "stone" && c.amount > 0.0).unwrap_or(false)) {
        let mut done = false;
        for p in &positions { if place_stone(sec, *p, data, next_deposit) { done = true; break; } }
        if !done { for p in &positions { let ok = sec.cell(p.x, p.y).map(|c| c.passable && c.resource.is_empty()).unwrap_or(false); if ok { if let Some(c) = sec.cell_mut(p.x, p.y) { c.terrain = "land".into(); c.height = terrain_height(data, "land"); c.clear_resource(); } if place_stone(sec, *p, data, next_deposit) { done = true; break; } } } }
        if !done { return false; }
    }
    // 2) At least one berry bush within radius 2.
    if !has(sec, "berries") {
        let bmax = data.resources.get("berries").map(|d| d.cell_max).unwrap_or(12.0); let mut done = false;
        for p in &positions { let ok = sec.cell(p.x, p.y).map(|c| c.passable && c.resource.is_empty()).unwrap_or(false); if !ok { continue; } let is_good = sec.cell(p.x, p.y).map(|c| matches!(c.terrain.as_str(), "land" | "forest" | "lowland")).unwrap_or(false); if !is_good { continue; } if let Some(c) = sec.cell_mut(p.x, p.y) { c.resource = "berries".into(); c.amount = bmax; c.max_amount = bmax; c.deposit_id = 0; c.deposit_size = 0; c.surface_stone = false; done = true; break; } }
        if !done { for p in &positions { let ok = sec.cell(p.x, p.y).map(|c| c.passable && c.resource.is_empty()).unwrap_or(false); if ok { if let Some(c) = sec.cell_mut(p.x, p.y) { c.terrain = "land".into(); c.height = terrain_height(data, "land"); c.clear_resource(); c.resource = "berries".into(); c.amount = bmax; c.max_amount = bmax; done = true; break; } } } }
        if !done { return false; }
    }
    // 3) Wood within radius 2.
    if !has(sec, "wood") {
        let wmax = data.resources.get("wood").map(|d| d.cell_max).unwrap_or(20.0); let mut done = false;
        for p in &positions { let ok = sec.cell(p.x, p.y).map(|c| c.passable && c.resource.is_empty() && matches!(c.terrain.as_str(), "forest" | "land" | "lowland")).unwrap_or(false); if !ok { continue; } if let Some(c) = sec.cell_mut(p.x, p.y) { c.terrain = "forest".into(); c.height = terrain_height(data, "forest"); c.clear_resource(); c.resource = "wood".into(); c.max_amount = wmax; c.amount = wmax; c.deposit_id = 0; c.deposit_size = 0; c.surface_stone = false; done = true; break; } }
        if !done { for p in &positions { let ok = sec.cell(p.x, p.y).map(|c| c.passable && c.resource.is_empty()).unwrap_or(false); if ok { if let Some(c) = sec.cell_mut(p.x, p.y) { c.terrain = "forest".into(); c.height = terrain_height(data, "forest"); c.clear_resource(); c.resource = "wood".into(); c.max_amount = wmax; c.amount = wmax; done = true; break; } } } }
        if !done { return false; }
    }
    // 4) Clay in a lowland/land cell within radius 2 (fertile waterfront start).
    if !has(sec, "clay") {
        if let Some(def) = data.resources.get("clay") {
            let amount = per_hex_amount(seed, data, "clay");
            let mut done = false;
            for p in &positions { let ok = sec.cell(p.x, p.y).map(|c| c.passable && c.resource.is_empty() && matches!(c.terrain.as_str(), "lowland" | "land")).unwrap_or(false); if ok { if let Some(c) = sec.cell_mut(p.x, p.y) { let id = *next_deposit; *next_deposit += 1; c.clear_resource(); c.resource = "clay".into(); c.max_amount = def.cell_max; c.amount = amount; c.weight = 1.0; c.deposit_id = id; c.deposit_size = 1; c.surface_stone = false; done = true; break; } } }
            if !done { for p in &positions { let ok = sec.cell(p.x, p.y).map(|c| c.passable && c.resource.is_empty()).unwrap_or(false); if ok { if let Some(c) = sec.cell_mut(p.x, p.y) { let id = *next_deposit; *next_deposit += 1; c.terrain = "lowland".into(); c.height = terrain_height(data, "lowland"); c.clear_resource(); c.resource = "clay".into(); c.max_amount = def.cell_max; c.amount = amount; c.weight = 1.0; c.deposit_id = id; c.deposit_size = 1; c.surface_stone = false; done = true; break; } } } }
            if !done { return false; }
        }
    }
    true
}

pub fn generate(seed: u64, data: &GameData) -> Planet {
    let width = data.world_width() as i32; let height = data.world_height() as i32;
    let count = data.province_count();
    let mut cells = Vec::with_capacity((width * height) as usize);
    for y in 0..height { for x in 0..width {
        let mut c = SectorCell::new(x, y);
        let (terrain, h, pass) = terrain_fields(seed, x, y, width, height, data);
        c.terrain = terrain; c.height = h; c.passable = pass; cells.push(c);
    } }
    let mut sec = Sector { id: 0, grid_pos: Cell::default(), hex_pos: Cell::default(), biome: START_BIOMES[0].into(), width, height, cells, threat: 0.25, base_resources: BTreeMap::new(), dens: Vec::new() };
    let capital_cell = choose_capital(&sec, seed);
    flatten_start(&mut sec, capital_cell, data);
    // Mainland: the passable component containing the capital.
    let main = land_component(&sec, capital_cell);
    let main_cells: Vec<Cell> = (0..height).flat_map(|y| (0..width).map(move |x| Cell::new(x, y))).filter(|p| main[(p.y * width + p.x) as usize]).collect();
    // Farthest-point seeds: capital first, then the land cell farthest from every existing seed.
    let mut seeds: Vec<Cell> = vec![capital_cell];
    while seeds.len() < count {
        let mut best: Option<(i64, Cell)> = None;
        for p in &main_cells {
            if seeds.contains(p) { continue; }
            let d = seeds.iter().map(|s| s.hex_distance(*p)).min().unwrap_or(0);
            let tie = (hash_noise(p.x, p.y, seed ^ 0xA11C_E5) * 1000.0) as i64;
            let score = d as i64 * 1000 + tie;
            if best.as_ref().map(|b| score > b.0).unwrap_or(true) { best = Some((score, *p)); }
        }
        match best { Some((_, p)) => seeds.push(p), None => break }
    }
    // Multi-source BFS partitions the mainland into contiguous provinces (1-based ids).
    let mut owner: Vec<u32> = vec![0; (width * height) as usize];
    let mut q: VecDeque<Cell> = VecDeque::new();
    for (i, s) in seeds.iter().enumerate() { let idx = (s.y * width + s.x) as usize; owner[idx] = (i + 1) as u32; q.push_back(*s); }
    while let Some(c) = q.pop_front() {
        let pid = owner[(c.y * width + c.x) as usize];
        let ax = c.offset_to_axial();
        for d in DIRS {
            let nb = (ax + d).axial_to_offset();
            if !in_bounds(nb, width, height) { continue; }
            let ni = (nb.y * width + nb.x) as usize;
            if owner[ni] != 0 || !main[ni] { continue; }
            owner[ni] = pid; q.push_back(nb);
        }
    }
    for i in 0..sec.cells.len() { sec.cells[i].province_id = owner[i]; }
    // Province metadata (bounds, cells, adjacency).
    let mut provinces: Vec<Province> = seeds.iter().enumerate().map(|(i, s)| {
        Province { id: (i + 1) as u32, owner: 0, contesting_faction_id: 0, control_progress: 0.0, owner_presence: 0.0, challenger_presence: 0.0,
            is_capital: i == 0, biome: START_BIOMES[i % START_BIOMES.len()].into(), threat: 0.0, center: *s,
            min_x: s.x, min_y: s.y, max_x: s.x, max_y: s.y, cells: Vec::new(), neighbors: Vec::new() }
    }).collect();
    for p in &main_cells { let pid = owner[(p.y * width + p.x) as usize]; if pid == 0 { continue; } let prov = &mut provinces[(pid - 1) as usize]; prov.cells.push(*p); prov.min_x = prov.min_x.min(p.x); prov.min_y = prov.min_y.min(p.y); prov.max_x = prov.max_x.max(p.x); prov.max_y = prov.max_y.max(p.y); }
    let mut nb_sets: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); provinces.len()];
    for p in &main_cells {
        let pid = owner[(p.y * width + p.x) as usize]; if pid == 0 { continue; }
        let ax = p.offset_to_axial();
        for d in DIRS { let nb = (ax + d).axial_to_offset(); if !in_bounds(nb, width, height) { continue; } let npid = owner[(nb.y * width + nb.x) as usize]; if npid != 0 && npid != pid { nb_sets[(pid - 1) as usize].insert(npid); } }
    }
    for (i, set) in nb_sets.into_iter().enumerate() { provinces[i].neighbors = set.into_iter().collect(); }
    // Latitudinal biome belts: sort provinces by centre row and cycle all nine biomes.
    let mut order: Vec<usize> = (0..provinces.len()).collect();
    order.sort_by_key(|&i| (provinces[i].center.y, provinces[i].center.x, provinces[i].id));
    for (rank, &i) in order.iter().enumerate() { provinces[i].biome = BIOME_BY_LAT[rank % BIOME_BY_LAT.len()].to_string(); }
    let cap_idx = (provinces.iter().position(|p| p.is_capital).unwrap_or(0)).min(provinces.len().saturating_sub(1));
    if let Some(p) = provinces.get_mut(cap_idx) { p.biome = "temperate_forest".into(); }
    let mut trng = DetRng::new(seed ^ 0x7A11_7EAD);
    for p in &mut provinces { let base_threat = data.biomes.get(&p.biome).map(|b| b.threat).unwrap_or(0.1); p.threat = (base_threat * (0.6 + 0.8 * trng.f64())).clamp(0.0, 1.0); }
    let capital_province_id = provinces[cap_idx].id;
    // Resources depend on province biomes, so place them after the partition.
    let mut next_deposit = 1u32;
    generate_resources(&mut sec, &provinces, seed, data, capital_cell, capital_province_id, &mut next_deposit);
    ensure_start_resources(&mut sec, data, &mut next_deposit, seed, capital_cell);
    // Capital cell itself is always empty land.
    if let Some(c) = sec.cell_mut(capital_cell.x, capital_cell.y) { c.clear_resource(); if c.terrain == "forest" { c.terrain = "land".into(); c.height = terrain_height(data, "land"); } }
    sec.biome = provinces[cap_idx].biome.clone();
    sec.threat = provinces.iter().map(|p| p.threat).sum::<f64>() / provinces.len().max(1) as f64;
    sec.base_resources = data.resources.keys().map(|r| (r.clone(), sec.total_resource(r))).collect();
    Planet { seed_value: seed, columns: width, rows: height, width, height, sectors: vec![sec], provinces,
        capital_sector_id: 0, capital_cell, start_cell: capital_cell, start_sector_id: 0,
        capital_province_id, start_province_id: capital_province_id }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn data() -> GameData { GameData::load(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data")).unwrap() }
    #[test]
    fn generation_is_deterministic_and_seeded() {
        let d = data(); let a = generate(20261225, &d); let b = generate(20261225, &d); let c = generate(777, &d);
        let sig = |p: &Planet| p.sectors[0].cells.iter().map(|c| (c.terrain.clone(), c.height, c.resource.clone(), c.deposit_id, c.province_id, c.amount.to_bits())).collect::<Vec<_>>();
        assert_eq!(sig(&a), sig(&b)); assert_ne!(sig(&a), sig(&c));
        assert_eq!(a.provinces.len(), d.province_count());
        assert_eq!(a.sectors.len(), 1);
        assert_eq!(a.width, 160); assert_eq!(a.height, 120);
    }
}
