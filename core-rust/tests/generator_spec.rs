use dark_colony_core::data::GameData;
use dark_colony_core::generator;
use dark_colony_core::world::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;

fn data() -> GameData { GameData::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data")).unwrap() }

#[test]
fn balance_files_have_expected_counts_and_shapes() {
    let d = data();
    assert_eq!(d.buildings.len(), 17);
    assert_eq!(d.recipes.len(), 43);
    assert_eq!(d.biomes.len(), 9);
    assert_eq!(d.resources.len(), 40);
    assert_eq!(d.skills.len(), 12);
    assert_eq!(d.techs.len(), 13);
    assert_eq!(d.factions.get("factions").unwrap().as_object().unwrap().len(), 3);
    // One common rule for all current and future buildings: only upgrade targets are not directly buildable.
    let upgrade_targets: BTreeSet<&str> = d.buildings.values().filter(|b| !b.upgrade_to.is_empty()).map(|b| b.upgrade_to.as_str()).collect();
    for (id, b) in &d.buildings { assert_eq!(b.buildable, !upgrade_targets.contains(id.as_str()), "{id} must follow the shared upgrade-target build rule"); }
    assert!(d.buildings["warehouse"].buildable);
    assert!(!d.buildings["town_hall"].buildable);
    assert_eq!(d.buildings["workshop"].default_recipe, "planks");
    assert_eq!(d.world_width(), 160); assert_eq!(d.world_height(), 120); assert_eq!(d.province_count(), 27);
}

fn province_connected(_p: &Planet, prov: &Province) -> bool {
    let set: BTreeSet<Cell> = prov.cells.iter().copied().collect();
    let Some(&first) = set.iter().next() else { return false; };
    let mut seen = BTreeSet::new(); let mut q = VecDeque::from([first]); seen.insert(first);
    while let Some(c) = q.pop_front() {
        for d in DIRS { let nb = (c.offset_to_axial() + d).axial_to_offset(); if set.contains(&nb) && seen.insert(nb) { q.push_back(nb); } }
    }
    seen.len() == set.len()
}

#[test]
fn single_world_is_160x120_with_24_to_30_connected_provinces() {
    let d = data();
    for seed in [20261225u64, 777, 42] {
        let p = generator::generate(seed, &d);
        assert_eq!(p.width, 160, "seed {seed}"); assert_eq!(p.height, 120, "seed {seed}");
        assert_eq!(p.sectors.len(), 1, "single world sector");
        assert_eq!(p.sectors[0].id, 0);
        assert_eq!(p.sectors[0].cells.len(), 160 * 120);
        assert!((24..=30).contains(&p.provinces.len()), "seed {seed}: {} provinces", p.provinces.len());
        assert_eq!(p.provinces.len(), d.province_count());
        assert_eq!(p.capital_sector_id, 0); assert_eq!(p.start_sector_id, 0);
        // Province ids are 1..=N, every cell's province_id points at its province (0 = ocean/unassigned).
        let mut by_id: BTreeMap<u32, &Province> = BTreeMap::new();
        for (i, prov) in p.provinces.iter().enumerate() {
            assert_eq!(prov.id, i as u32 + 1, "seed {seed}: province ids must be 1..=N");
            by_id.insert(prov.id, prov);
            assert!(!prov.cells.is_empty(), "seed {seed}: empty province {}", prov.id);
            assert!(province_connected(&p, prov), "seed {seed}: province {} is not hex-connected", prov.id);
            for c in &prov.cells {
                let cell = p.sectors[0].cell(c.x, c.y).unwrap();
                assert!(cell.passable, "seed {seed}: province {} contains impassable {:?}", prov.id, c);
                assert_eq!(cell.province_id, prov.id, "seed {seed}: cell {:?} province id mismatch", c);
                assert_eq!(cell.terrain != "water", true);
            }
            assert!(prov.owner == 0, "seed {seed}: generator leaves ownership to WorldState");
            assert!(prov.neighbors.iter().all(|n| *n != prov.id && by_id_contains(&p, *n)), "seed {seed}: bad neighbour in province {}", prov.id);
        }
        // Adjacency is symmetric and the province graph is connected (all 24..30 provinces linked).
        for prov in &p.provinces { for nb in &prov.neighbors { assert!(by_id[&nb].neighbors.contains(&prov.id), "seed {seed}: asymmetric adjacency {} <-> {}", prov.id, nb); } }
        let mut seen = BTreeSet::new(); let mut q = VecDeque::from([1u32]); seen.insert(1u32);
        while let Some(id) = q.pop_front() { for nb in &by_id[&id].neighbors { if seen.insert(*nb) { q.push_back(*nb); } } }
        assert_eq!(seen.len(), p.provinces.len(), "seed {seed}: province graph is not connected");
        // Ocean cells carry province_id 0; land belongs to provinces.
        let sec = &p.sectors[0];
        let ocean = sec.cells.iter().filter(|c| c.terrain == "water").count();
        assert!(sec.cells.iter().filter(|c| c.terrain == "water").all(|c| c.province_id == 0), "seed {seed}: ocean cell assigned to a province");
        let assigned = sec.cells.iter().filter(|c| c.province_id > 0).count();
        assert_eq!(assigned, p.provinces.iter().map(|x| x.cells.len()).sum::<usize>());
        // The capital province is the one containing the capital cell.
        assert_eq!(p.province_id_of_cell(p.capital_cell), p.capital_province_id);
        let cap = p.province(p.capital_province_id).unwrap();
        assert!(cap.is_capital); assert!(cap.cells.contains(&p.capital_cell));
        assert!(matches!(cap.biome.as_str(), "temperate_forest" | "plains"));
        // All nine biomes appear across the provinces.
        let biomes: BTreeSet<&str> = p.provinces.iter().map(|x| x.biome.as_str()).collect();
        assert_eq!(biomes.len(), 9, "seed {seed}: expected all 9 biomes, got {biomes:?}");
        // Land share stays in the "large continent with ocean rim" band.
        let land = sec.cells.len() - ocean;
        assert!(land * 100 / sec.cells.len() >= 25, "seed {seed}: too little land {land}/{}", sec.cells.len());
        assert!(land * 100 / sec.cells.len() <= 60, "seed {seed}: too much land {land}/{}", sec.cells.len());
        let _ = assigned;
    }
}

fn by_id_contains(p: &Planet, id: u32) -> bool { p.provinces.iter().any(|x| x.id == id) }

#[test]
fn province_count_follows_config_within_the_24_to_30_range() {
    let d = data();
    for count in [24usize, 30] {
        let mut c = d.clone(); c.config["world"]["provinces"] = serde_json::json!(count);
        let p = generator::generate(20261225, &c);
        assert_eq!(p.provinces.len(), count);
        assert_eq!(p.provinces.iter().map(|x| x.id).collect::<BTreeSet<_>>().len(), count);
        let biomes: BTreeSet<&str> = p.provinces.iter().map(|x| x.biome.as_str()).collect();
        assert_eq!(biomes.len(), 9, "count {count}: all nine biomes should still appear");
        for prov in &p.provinces { assert!(province_connected(&p, prov)); }
    }
}

#[test]
fn world_resources_respect_invariants() {
    let d = data();
    for seed in [20261225u64, 777, 42] {
        let p = generator::generate(seed, &d); let sec = &p.sectors[0];
        let mut cliffs = 0usize; let mut mountains = 0usize; let mut stones = 0usize;
        let mut resources_by_res: BTreeMap<String, usize> = BTreeMap::new();
        let mut groups: BTreeMap<u32, Vec<&SectorCell>> = BTreeMap::new();
        for c in &sec.cells {
            let allowed: Vec<&str> = if c.resource.is_empty() { Vec::new() } else { d.resources[&c.resource].terrain.iter().map(String::as_str).collect() };
            if !c.resource.is_empty() { assert!(allowed.contains(&c.terrain.as_str()), "seed {seed}: {} on invalid terrain {}", c.resource, c.terrain); assert!(c.amount > 0.0 && c.amount <= c.max_amount + 1e-6); }
            if c.terrain == "cliffs" { cliffs += 1; assert!(!c.passable); assert!(c.height >= 5); }
            if c.terrain == "rock_peaks" { assert!(!c.passable); }
            if c.terrain == "mountain" { mountains += 1; }
            if c.terrain == "forest" { assert_eq!(c.resource, "wood", "seed {seed}: forest without wood at {:?}", (c.x, c.y)); assert!(c.amount > 0.0 && c.max_amount > 0.0); }
            if c.surface_stone { stones += 1; assert_eq!(c.resource, "stone"); assert!((3.0..=6.0).contains(&c.amount)); assert!(c.max_amount <= 6.0); assert_eq!(c.deposit_size, 1); assert!(c.deposit_id > 0); }
            if c.deposit_id > 0 { groups.entry(c.deposit_id).or_default().push(c); }
            if !c.resource.is_empty() { *resources_by_res.entry(c.resource.clone()).or_default() += 1; }
        }
        assert!(cliffs > 0, "seed {seed}: no cliffs generated");
        assert!(mountains > 0, "seed {seed}: no mountains generated");
        assert!(stones > 0, "seed {seed}: no surface stones");
        for res in ["iron", "coal", "copper_ore", "tin_ore", "metal", "gold", "clay", "quartz_sand", "berries", "wood", "stone"] { assert!(resources_by_res.get(res).copied().unwrap_or(0) > 0, "seed {seed}: no {res}"); }
        let mut sizes = BTreeSet::new(); let mut first_by_res: BTreeMap<String, f64> = BTreeMap::new();
        for (id, cells) in &groups {
            let first = cells[0]; let size = cells.len();
            assert!((1..=3).contains(&size), "seed {seed}: deposit {id} has size {size}");
            assert_eq!(first.deposit_size as usize, size);
            let mut positions = BTreeSet::new();
            for c in cells { positions.insert(Cell::new(c.x, c.y)); assert_eq!(c.resource, first.resource); assert_eq!(c.deposit_size as usize, size); assert!((c.amount - first.amount).abs() < 1e-6, "seed {seed}: deposit {id} per-hex amount differs"); }
            if !first.surface_stone {
                sizes.insert(size);
                if let Some(prev) = first_by_res.insert(first.resource.clone(), first.amount) { assert!((prev - first.amount).abs() < 1e-6, "seed {seed}: {} deposit per-hex amounts must match", first.resource); }
            }
            let mut seen = BTreeSet::new(); let mut stack = vec![*positions.iter().next().unwrap()];
            while let Some(cur) = stack.pop() { if !seen.insert(cur) { continue; } let ax = cur.offset_to_axial(); for dd in DIRS { let nb = (ax + dd).axial_to_offset(); if positions.contains(&nb) { stack.push(nb); } } }
            assert_eq!(seen.len(), size, "seed {seed}: deposit {id} is not hex-connected");
        }
        assert_eq!(sizes, BTreeSet::from([1usize, 2, 3]), "seed {seed}: deposit sizes must include 1, 2 and 3");
        for (r, total) in &sec.base_resources { assert!((sec.total_resource(r) - total).abs() < 1e-6, "seed {seed}: base_resources mismatch {r}"); }
        for den in &sec.dens { let c = sec.cell(den.cell.x, den.cell.y).unwrap(); assert!(c.passable && c.resource.is_empty(), "seed {seed}: den on invalid cell"); }
        // Countryside provides all core ores with a ridge-foot bias.
        let ore_cells: Vec<&SectorCell> = sec.cells.iter().filter(|c| c.deposit_id > 0 && !c.surface_stone && matches!(c.resource.as_str(), "iron" | "coal" | "copper_ore" | "tin_ore" | "gold" | "metal")).collect();
        let ridge = ore_cells.iter().filter(|c| DIRS.iter().any(|d| { let n = (Cell::new(c.x, c.y).offset_to_axial() + *d).axial_to_offset(); sec.cell(n.x, n.y).map(|nc| matches!(nc.terrain.as_str(), "cliffs" | "mountain" | "rock_peaks")).unwrap_or(false) })).count();
        assert!(ridge >= 4, "seed {seed}: ore deposits must sit at ridge feet, only {ridge} of {}", ore_cells.len());
    }
}

#[test]
fn capital_start_is_coastal_flat_and_has_wood_stone_berries_clay() {
    let d = data();
    for seed in [20261225u64, 777, 42, 1, 123456] {
        let p = generator::generate(seed, &d); let sec = &p.sectors[0]; let cap = p.capital_cell;
        let cc = sec.cell(cap.x, cap.y).unwrap();
        assert!(cc.passable && cc.resource.is_empty(), "seed {seed}: capital cell not empty land");
        assert!(matches!(cc.terrain.as_str(), "land" | "lowland" | "forest"), "seed {seed}: capital cell terrain {}", cc.terrain);
        // The whole 3x3 start block is passable, flat enough and free of resources/buildings.
        for dy in -1..=1 { for dx in -1..=1 { let c = sec.cell(cap.x + dx, cap.y + dy).unwrap(); assert!(c.passable, "seed {seed}: 3x3 start cell not passable"); assert!(c.resource.is_empty(), "seed {seed}: 3x3 start cell has resource {}", c.resource); assert!(c.height <= 2); assert!(c.unit_ids.is_empty()); } }
        // Start resources within radius 2.
        let mut wood = false; let mut stone = false; let mut berries = false; let mut clay = false; let mut coast = false;
        for dy in -2..=2 { for dx in -2..=2 { if let Some(c) = sec.cell(cap.x + dx, cap.y + dy) {
            if c.resource == "wood" && c.amount > 0.0 { wood = true; } if c.surface_stone && c.resource == "stone" { stone = true; }
            if c.resource == "berries" && c.amount > 0.0 { berries = true; } if c.resource == "clay" && c.amount > 0.0 { clay = true; }
            if c.terrain == "water" { coast = true; }
        } } }
        assert!(coast, "seed {seed}: capital is not coastal");
        assert!(wood && stone && berries && clay, "seed {seed}: start lacks wood={wood} stone={stone} berries={berries} clay={clay}");
        // The starting province stays peaceful: no iron/gold ore in it.
        let prov = p.province(p.capital_province_id).unwrap();
        let iron_gold: usize = prov.cells.iter().filter(|c| { let x = sec.cell(c.x, c.y).unwrap(); x.resource == "iron" || x.resource == "gold" }).count();
        assert_eq!(iron_gold, 0, "seed {seed}: capital province contains iron/gold");
    }
}

#[test]
fn generation_is_deterministic_and_seeded() {
    let d = data();
    let sig = |p: &Planet| p.sectors[0].cells.iter().map(|c| (c.terrain.clone(), c.height, c.resource.clone(), c.deposit_id, c.province_id, c.amount.to_bits())).collect::<Vec<_>>();
    let a = generator::generate(20261225, &d); let b = generator::generate(20261225, &d); let c = generator::generate(777, &d);
    assert_eq!(sig(&a), sig(&b)); assert_ne!(sig(&a), sig(&c));
    assert_eq!(a.provinces.iter().map(|p| (&p.cells, p.neighbors.clone())).collect::<Vec<_>>(), b.provinces.iter().map(|p| (&p.cells, p.neighbors.clone())).collect::<Vec<_>>());
}
