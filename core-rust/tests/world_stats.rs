//! Large-world generation checks: a single macro-continent with an ocean rim, ridge-borne ore,
//! climate resources and a fertile, coastal capital start. Also sanity-checks the province partition
//! over the same continent.
use dark_colony_core::data::GameData;
use dark_colony_core::generator;
use dark_colony_core::world::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;

fn data() -> GameData { GameData::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")).unwrap() }

#[test]
fn worlds_are_one_continent_with_an_ocean_rim_not_fragmented_islands() {
    let d = data();
    for seed in [20261225u64, 777, 42, 1, 123456] {
        let p = generator::generate(seed, &d); let sec = &p.sectors[0];
        let land: BTreeSet<(i32, i32)> = sec.cells.iter().filter(|c| c.terrain != "water").map(|c| (c.x, c.y)).collect();
        let total = sec.cells.len();
        assert!(land.len() * 100 / total >= 25, "seed {seed}: too little land ({} / {total})", land.len());
        assert!(land.len() * 100 / total <= 60, "seed {seed}: too little ocean ({} / {total})", land.len());
        // Connected components of land (hex adjacency): one dominant continent plus islets.
        let mut sizes = Vec::new(); let mut seen = BTreeSet::new();
        for &start in &land { if !seen.insert(start) { continue; } let mut q = VecDeque::from([start]); let mut n = 0; while let Some((x, y)) = q.pop_front() { n += 1; let ax = Cell::new(x, y).offset_to_axial(); for d in DIRS { let nb = (ax + d).axial_to_offset(); let key = (nb.x, nb.y); if land.contains(&key) && seen.insert(key) { q.push_back(key); } } } sizes.push(n); }
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        assert!(sizes[0] >= 1500, "seed {seed}: no macro-continent, components {sizes:?}");
        assert!(sizes[0] * 100 / land.len() >= 70, "seed {seed}: land is fragmented, components {sizes:?}");
        // The province partition covers the capital's passable mainland (>= 80% of land cells).
        let prov_cells: usize = p.provinces.iter().map(|x| x.cells.len()).sum();
        assert!(prov_cells * 100 / land.len() >= 80, "seed {seed}: provinces cover only {prov_cells} of {} land cells", land.len());
        let cliffs = sec.cells.iter().filter(|c| c.terrain == "cliffs").count();
        let mountains = sec.cells.iter().filter(|c| c.terrain == "mountain").count();
        assert!(cliffs > 0, "seed {seed}: no cliffs");
        assert!(mountains > 0, "seed {seed}: no mountain passes");
        let mut resources: BTreeMap<String, usize> = BTreeMap::new();
        for c in &sec.cells { if c.amount > 0.0 && !c.resource.is_empty() { *resources.entry(c.resource.clone()).or_default() += 1; } }
        for res in ["clay", "quartz_sand", "iron", "coal", "copper_ore", "tin_ore", "gold", "metal", "wood", "berries", "stone"] { assert!(resources.get(res).copied().unwrap_or(0) > 0, "seed {seed}: no {res}"); }
        // Ore deposits sit at ridge feet.
        let ore_cells: Vec<&SectorCell> = sec.cells.iter().filter(|c| c.deposit_id > 0 && !c.surface_stone && matches!(c.resource.as_str(), "iron" | "coal" | "copper_ore" | "tin_ore" | "gold" | "metal")).collect();
        let ridge_ores = ore_cells.iter().filter(|c| DIRS.iter().any(|dir| { let n = (Cell::new(c.x, c.y).offset_to_axial() + *dir).axial_to_offset(); sec.cell(n.x, n.y).map(|nc| matches!(nc.terrain.as_str(), "cliffs" | "mountain" | "rock_peaks")).unwrap_or(false) })).count();
        assert!(ridge_ores >= 4, "seed {seed}: ore deposits must sit at ridge feet, only {ridge_ores} of {}", ore_cells.len());
        // Capital is coastal and fertile: wood, berries, clay and surface stone within two hexes.
        let cap_cell = p.capital_cell; let cc = sec.cell(cap_cell.x, cap_cell.y).unwrap();
        assert!(matches!(cc.terrain.as_str(), "land" | "lowland" | "forest"), "seed {seed}: capital cell is {}", cc.terrain);
        let mut wood = false; let mut berries = false; let mut clay = false; let mut stone = false; let mut coast = false;
        for dy in -2..=2 { for dx in -2..=2 { if let Some(c) = sec.cell(cap_cell.x + dx, cap_cell.y + dy) {
            if c.resource == "wood" { wood = true; } if c.resource == "berries" { berries = true; } if c.resource == "clay" { clay = true; }
            if c.resource == "stone" && c.surface_stone { stone = true; } if c.terrain == "water" { coast = true; }
        } } }
        assert!(coast, "seed {seed}: capital is not coastal");
        assert!(wood && berries && clay && stone, "seed {seed}: start lacks wood={wood} berries={berries} clay={clay} stone={stone}");
    }
}
