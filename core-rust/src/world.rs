//! Pure simulation state. No Godot/Unity types live here.
//!
//! World model (single-grid era): ONE `Sector` of 160x120 macro hexes (`sector_id = 0`) and a
//! separate table of nominal `Province` regions carved out of its land cells. Each macro hex is
//! split into a 3x3 micro grid (480x360 micro cells) that units actually walk on.
use crate::commands::{Clock, Command, QueuedOrder};
use crate::data::{GameData, SkillReq};
use crate::generator;
use crate::hash::HashWriter;
use crate::rng::DetRng;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Add, Sub};

/// Number of micro cells per macro hex on each axis (3x3).
pub const MICRO: i32 = 3;
/// Deterministic micro-cell slots used to spread the starting colonists inside different macro cells.
pub const START_MICRO: [(i32, i32); 3] = [(1, 2), (0, 1), (2, 1)];
pub const AUTO_PAUSE_TICKS: i32 = 100;
pub const DIRS: [Cell; 6] = [Cell { x: 1, y: 0 }, Cell { x: 1, y: -1 }, Cell { x: 0, y: -1 }, Cell { x: -1, y: 0 }, Cell { x: -1, y: 1 }, Cell { x: 0, y: 1 }];
pub const FOOTPRINT_SHAPES: [&[Cell]; 6] = [
    &[Cell { x: 0, y: 0 }],
    &[Cell { x: 0, y: 0 }, Cell { x: 1, y: 0 }],
    &[Cell { x: 0, y: 0 }, Cell { x: 1, y: 0 }, Cell { x: 0, y: 1 }],
    &[Cell { x: 0, y: 0 }, Cell { x: 1, y: 0 }, Cell { x: 0, y: 1 }, Cell { x: -1, y: 1 }],
    &[Cell { x: 0, y: 0 }, Cell { x: 1, y: 0 }, Cell { x: 1, y: -1 }, Cell { x: 0, y: -1 }, Cell { x: -1, y: 0 }],
    &[Cell { x: 0, y: 0 }, Cell { x: 1, y: 0 }, Cell { x: 1, y: -1 }, Cell { x: 0, y: -1 }, Cell { x: -1, y: 0 }, Cell { x: -1, y: 1 }],
];
pub const ORE_RESOURCES: [&str; 4] = ["iron", "metal", "coal", "gold"];
pub const ORDER_NONE: &str = "";
pub const ORDER_GATHER: &str = "gather";
pub const ORDER_BUILD: &str = "build";
pub const ORDER_MOVE: &str = "move";
pub const ORDER_ATTACK_MOVE: &str = "attack_move";
pub const ORDER_HOLD: &str = "hold";
pub const ORDER_EAT: &str = "eat";
pub const ORDER_TEACH: &str = "teach";
pub const ORDER_PRODUCE: &str = "produce";
pub const ORDER_ODD_JOB: &str = "odd_job";
pub const ORDER_ATTACK: &str = "attack";
pub const ORDER_SLEEP: &str = "sleep";
pub const ORDER_REST: &str = "rest";
pub const ORDER_TRAVEL: &str = "travel";
pub const ORDER_MINE: &str = "mine";
pub const ORDER_HAUL: &str = "haul";
pub const ORDER_CARRY: &str = "carry";
pub const ORDER_FORAGE_HAUL: &str = "forage_haul";
pub const ORDER_HUNT: &str = "hunt";
pub const ORDER_HUNT_HAUL: &str = "hunt_haul";
pub const BLOCK_SLEEP: &str = "sleep";
pub const BLOCK_WORK: &str = "work";
pub const BLOCK_REST: &str = "rest";
pub const BLOCK_FREE: &str = "free";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Cell { pub x: i32, pub y: i32 }
impl Cell {
    pub const fn new(x: i32, y: i32) -> Self { Self { x, y } }
    pub fn offset_to_axial(self) -> Cell { Cell::new(self.x - (self.y - (self.y & 1)) / 2, self.y) }
    pub fn axial_to_offset(self) -> Cell { Cell::new(self.x + (self.y - (self.y & 1)) / 2, self.y) }
    pub fn hex_distance(self, other: Cell) -> i32 {
        let (dq, dr) = (self.x - other.x, self.y - other.y);
        (dq.abs() + (dq + dr).abs() + dr.abs()) / 2
    }
    pub fn chebyshev(self, other: Cell) -> i32 { (self.x - other.x).abs().max((self.y - other.y).abs()) }
    pub fn signum(self) -> Cell { Cell::new(self.x.signum(), self.y.signum()) }
}
pub fn in_bounds(cell: Cell, w: i32, h: i32) -> bool { cell.x >= 0 && cell.y >= 0 && cell.x < w && cell.y < h }
impl Add for Cell { type Output = Cell; fn add(self, rhs: Cell) -> Cell { Cell::new(self.x + rhs.x, self.y + rhs.y) } }
impl Sub for Cell { type Output = Cell; fn sub(self, rhs: Cell) -> Cell { Cell::new(self.x - rhs.x, self.y - rhs.y) } }
pub fn axial_to_offset(ax: Cell) -> Cell { ax.axial_to_offset() }
pub fn offset_to_axial(off: Cell) -> Cell { off.offset_to_axial() }
pub fn hex_distance(a: Cell, b: Cell) -> i32 { a.hex_distance(b) }
pub fn cube_dot(p: Cell, d: Cell) -> i32 { p.x * d.x + (-p.x - p.y) * (-d.x - d.y) + p.y * d.y }

pub fn rotate_axial(mut v: Cell, step: i32) -> Cell {
    for _ in 0..step.rem_euclid(6) { v = Cell::new(-v.y, v.x + v.y); }
    v
}
pub fn footprint_cells(center: Cell, size: i32, rotation_step: i32) -> Vec<Cell> {
    let size = size.clamp(1, 6) as usize;
    let cax = center.offset_to_axial();
    FOOTPRINT_SHAPES[size - 1].iter().map(|p| (cax + rotate_axial(*p, rotation_step)).axial_to_offset()).collect()
}
pub fn terrain_height(data: &GameData, terrain: &str) -> i32 { data.terrain.get(terrain).and_then(|v| v.get("height")).and_then(|v| v.as_i64()).unwrap_or(0) as i32 }

/// The old island-radius restriction is gone: the single world contains all playable space.
pub fn in_island_radius(sector: &Sector, cell: Cell) -> bool { in_bounds(cell, sector.width, sector.height) }
pub fn in_island(sector: &Sector, cell: Cell) -> bool {
    sector.cell(cell.x, cell.y).map(|c| c.terrain != "water" && c.terrain != "river" && c.terrain != "lake").unwrap_or(false)
}

// ---------------------------------------------------------------------------------------------
// Hexagonal micro-grid helpers: every macro hex is a 3x3 block in axial coordinates (9 small hexes),
// i.e. local micro cells `mx,my in 0..3` map to axial offsets (mx-1, my-1). `micro` cells returned by
// `micro_of` are global axial coordinates on this finer honeycomb; the six movement directions are the
// same `DIRS` as on the macro hex grid.
// ---------------------------------------------------------------------------------------------
pub fn micro_of(cell: Cell, mx: i32, my: i32) -> Cell { let a = cell.offset_to_axial(); Cell::new(a.x * MICRO + (mx - 1), a.y * MICRO + (my - 1)) }
pub fn macro_of_micro(m: Cell) -> Cell { let q = (m.x + 1).div_euclid(MICRO); let r = (m.y + 1).div_euclid(MICRO); Cell::new(q, r).axial_to_offset() }
pub fn micro_in_macro(m: Cell) -> (i32, i32) { let q = (m.x + 1).div_euclid(MICRO); let r = (m.y + 1).div_euclid(MICRO); (m.x - q * MICRO + 1, m.y - r * MICRO + 1) }
/// Continuous render position (in macro-cell coordinates) of a micro hex centre. Local axial offset
/// (dq,dr) maps to world (sqrt3/3*(dq+dr/2), 0.5*dr); expressed in macro-cell x/z units this is
/// (dq+dr/2)/3 and dr/3 from the macro centre.
pub fn micro_world_pos(m: Cell) -> (f64, f64) {
    let macro_cell = macro_of_micro(m); let (mx, my) = micro_in_macro(m); let dq = (mx - 1) as f64; let dr = (my - 1) as f64;
    (macro_cell.x as f64 + (dq + dr * 0.5) / MICRO as f64, macro_cell.y as f64 + dr / MICRO as f64)
}
pub fn unit_micro(u: &Unit) -> Cell { micro_of(u.cell, u.mx, u.my) }

pub fn placement_reason(world: &WorldState, colony_id: u32, type_id: &str, center: Cell, ignore_building: u32, check_buildable: bool, rotation_step: i32, data: &GameData) -> String {
    let Some(colony) = world.colonies.get(&colony_id) else { return "no colony".into(); };
    let Some(entry) = data.buildings.get(type_id) else { return "unknown building".into(); };
    if check_buildable && !entry.buildable { return "not buildable".into(); }
    let Some(sector) = world.planet.sector(colony.sector_id) else { return "no sector".into(); };
    let cells = footprint_cells(center, entry.footprint, rotation_step);
    let center_cell = sector.cell(center.x, center.y);
    if center_cell.is_none() || !in_island_radius(sector, center) || !center_cell.unwrap().passable { return "bad cell".into(); }
    if type_id == "mine" {
        let c = center_cell.unwrap();
        if !ORE_RESOURCES.contains(&c.resource.as_str()) { return "mine requires ore hex".into(); }
        if c.amount <= 0.0 { return "ore depleted".into(); }
    }
    for &pos in &cells {
        let Some(c) = sector.cell(pos.x, pos.y) else { return "bad cell".into(); };
        if !in_island_radius(sector, pos) || !c.passable { return "bad cell".into(); }
        if c.entry_blocked { return "cell occupied".into(); }
        if !c.unit_ids.is_empty() { return "cell occupied".into(); }
        if c.occupant_id != 0 && c.occupant_id != ignore_building { return "cell occupied".into(); }
        if !c.occupant_kind.is_empty() && c.occupant_id == 0 { return "cell occupied".into(); }
    }
    if center.chebyshev(colony.cell) > entry.radius { return "out of colony radius".into(); }
    for &pos in &cells {
        let c = sector.cell(pos.x, pos.y).unwrap();
        if pos == center && type_id == "mine" { continue; }
        if c.resource != "" && c.amount > 0.0 { return "resources on cell".into(); }
    }
    if cells.len() > 1 {
        let mut mn = f64::INFINITY; let mut mx = f64::NEG_INFINITY;
        for &pos in &cells { if let Some(c) = sector.cell(pos.x, pos.y) { let v = (1 + terrain_height(data, &c.terrain)).max(0) as f64 * 0.55; mn = mn.min(v); mx = mx.max(v); } }
        if mx - mn > 0.95 { return "too steep".into(); }
    }
    String::new()
}

#[derive(Debug, Clone)]
pub struct SectorCell {
    pub x: i32, pub y: i32, pub terrain: String, pub height: i32, pub passable: bool,
    pub resource: String, pub amount: f64, pub max_amount: f64, pub weight: f64,
    pub deposit_id: u32, pub deposit_size: i32, pub surface_stone: bool,
    pub occupant_id: u32, pub occupant_kind: String, pub unit_ids: Vec<u32>, pub entry_blocked: bool,
    pub explored_by: Vec<u32>, pub visible_by: Vec<u32>, pub dropped_items: Vec<String>,
    /// Nominal province id this cell belongs to; 0 = unassigned (ocean / unsettled island).
    pub province_id: u32,
}
impl SectorCell {
    pub fn new(x: i32, y: i32) -> Self { Self { x, y, terrain: "water".into(), height: 0, passable: false, resource: String::new(), amount: 0.0, max_amount: 0.0, weight: 1.0, deposit_id: 0, deposit_size: 0, surface_stone: false, occupant_id: 0, occupant_kind: String::new(), unit_ids: Vec::new(), entry_blocked: false, explored_by: Vec::new(), visible_by: Vec::new(), dropped_items: Vec::new(), province_id: 0 } }
    pub fn has_resource(&self) -> bool { !self.resource.is_empty() && self.amount > 0.0 }
    pub fn take_resource(&mut self, requested: f64) -> f64 { let taken = requested.max(0.0).min(self.amount.max(0.0)); self.amount = (self.amount - taken).max(0.0); taken }
    pub fn add_resource(&mut self, add: f64) -> f64 { let want = add.max(0.0); if self.max_amount <= 0.0 { return 0.0; } let added = want.min((self.max_amount - self.amount).max(0.0)); self.amount = (self.amount + added).min(self.max_amount); added }
    pub fn is_free(&self) -> bool { self.occupant_id == 0 && self.unit_ids.is_empty() }
    pub fn can_unit_enter(&self, limit: usize) -> bool { self.passable && !self.entry_blocked && self.unit_ids.len() < limit.max(1) }
    pub fn add_unit(&mut self, id: u32, limit: usize) -> bool { if id == 0 || !self.can_unit_enter(limit) { return false; } if self.unit_ids.contains(&id) { return true; } self.unit_ids.push(id); if self.occupant_kind.is_empty() { self.occupant_kind = "unit".into(); self.occupant_id = self.unit_ids[0]; } true }
    pub fn remove_unit(&mut self, id: u32) { self.unit_ids.retain(|v| *v != id); if self.occupant_kind == "unit" { if self.unit_ids.is_empty() { self.occupant_id = 0; self.occupant_kind.clear(); } else { self.occupant_id = self.unit_ids[0]; } } }
    pub fn clear_resource(&mut self) { self.resource.clear(); self.amount = 0.0; self.max_amount = 0.0; self.weight = 1.0; self.deposit_id = 0; self.deposit_size = 0; self.surface_stone = false; }
}

#[derive(Debug, Clone, Default)]
pub struct Den { pub id: u32, pub sector_id: u32, pub cell: Cell, pub spawn_timer: f64 }
#[derive(Debug, Clone)]
pub struct Animal { pub id: u32, pub species: String, pub sector_id: u32, pub cell: Cell, pub den_id: u32, pub state: String, pub hp: f64, pub max_hp: f64, pub timer: f64, pub hop_timer: f64 }

/// The single world grid: 160x120 macro hexes. `id` is always 0 (kept for API compatibility).
#[derive(Debug, Clone)]
pub struct Sector {
    pub id: u32, pub grid_pos: Cell, pub hex_pos: Cell, pub biome: String, pub width: i32, pub height: i32,
    pub cells: Vec<SectorCell>, pub threat: f64, pub base_resources: BTreeMap<String, f64>, pub dens: Vec<Den>,
}
impl Sector {
    pub fn index(&self, x: i32, y: i32) -> Option<usize> { if in_bounds(Cell::new(x, y), self.width, self.height) { Some((y * self.width + x) as usize) } else { None } }
    pub fn cell(&self, x: i32, y: i32) -> Option<&SectorCell> { self.index(x, y).map(|i| &self.cells[i]) }
    pub fn cell_mut(&mut self, x: i32, y: i32) -> Option<&mut SectorCell> { self.index(x, y).map(|i| &mut self.cells[i]) }
    pub fn total_resource(&self, res: &str) -> f64 { self.cells.iter().filter(|c| c.resource == res).map(|c| c.amount).sum() }
    pub fn province_id_at(&self, cell: Cell) -> u32 { self.cell(cell.x, cell.y).map(|c| c.province_id).unwrap_or(0) }
}

/// Nominal province carved out of the world land cells. Ownership is tracked here, completely
/// separately from the (single) world grid sector.
#[derive(Debug, Clone)]
pub struct Province {
    pub id: u32, pub owner: u32, pub contesting_faction_id: u32, pub control_progress: f32,
    pub owner_presence: f32, pub challenger_presence: f32,
    pub is_capital: bool, pub biome: String, pub threat: f64,
    /// Seed/central cell of the province.
    pub center: Cell, pub min_x: i32, pub min_y: i32, pub max_x: i32, pub max_y: i32,
    /// Every land cell belonging to the province (contiguous by hex adjacency).
    pub cells: Vec<Cell>,
    /// Adjacent provinces (province graph is connected over the mainland).
    pub neighbors: Vec<u32>,
}
impl Province {
    pub fn contains(&self, cell: Cell) -> bool { cell.x >= self.min_x && cell.x <= self.max_x && cell.y >= self.min_y && cell.y <= self.max_y && self.cells.contains(&cell) }
}

#[derive(Debug, Clone)]
pub struct Planet {
    pub seed_value: u64, pub columns: i32, pub rows: i32, pub width: i32, pub height: i32,
    /// Exactly one Sector with id == 0.
    pub sectors: Vec<Sector>,
    /// 24..30 nominal provinces, indexed by `Province.id`.
    pub provinces: Vec<Province>,
    pub capital_sector_id: i32, pub capital_cell: Cell, pub start_cell: Cell, pub start_sector_id: i32,
    pub capital_province_id: u32, pub start_province_id: u32,
}
impl Planet {
    pub fn sector(&self, id: u32) -> Option<&Sector> { self.sectors.get(id as usize) }
    pub fn sector_mut(&mut self, id: u32) -> Option<&mut Sector> { self.sectors.get_mut(id as usize) }
    pub fn world_sector(&self) -> Option<&Sector> { self.sectors.first() }
    /// Provinces are 1-based (`id` 0 means "no province"), stored at index `id - 1`.
    pub fn province(&self, id: u32) -> Option<&Province> { if id == 0 { return None; } self.provinces.get((id - 1) as usize).filter(|p| p.id == id) }
    pub fn province_mut(&mut self, id: u32) -> Option<&mut Province> { if id == 0 { return None; } self.provinces.get_mut((id - 1) as usize).filter(|p| p.id == id) }
    pub fn province_of_cell(&self, cell: Cell) -> Option<&Province> { let id = self.world_sector()?.province_id_at(cell); self.province(id) }
    pub fn province_id_of_cell(&self, cell: Cell) -> u32 { self.world_sector().map(|s| s.province_id_at(cell)).unwrap_or(0) }
    pub fn owner_of_cell(&self, cell: Cell) -> u32 { self.province_of_cell(cell).map(|p| p.owner).unwrap_or(0) }
    pub fn total_resource(&self, res: &str) -> f64 { self.sectors.iter().map(|s| s.total_resource(res)).sum() }
}

#[derive(Debug, Clone)]
pub struct Colony {
    pub id: u32, pub owner: u32, pub sector_id: u32, pub cell: Cell, pub stage: i32, pub population: i32,
    pub fertility: f64, pub stock: BTreeMap<String, f64>, pub harvest_pressure: f64, pub founded_tick: u64,
    pub stockpile_id: u32, pub name: String,
}
impl Colony {
    pub fn stock_of(&self, res: &str) -> f64 { *self.stock.get(res).unwrap_or(&0.0) }
    pub fn add_stock(&mut self, res: &str, amount: f64) -> f64 { let add = amount.max(0.0); if add > 0.0 { *self.stock.entry(res.to_string()).or_insert(0.0) += add; } add }
    pub fn can_afford(&self, cost: &BTreeMap<String, f64>) -> bool { cost.iter().all(|(r, n)| self.stock_of(r) + 1e-6 >= *n) }
    pub fn pay(&mut self, cost: &BTreeMap<String, f64>) -> bool { if !self.can_afford(cost) { return false; } for (r, n) in cost { let v = (self.stock_of(r) - *n).max(0.0); self.stock.insert(r.clone(), v); } true }
    pub fn housing(&self, world: &WorldState, data: &GameData) -> i32 {
        let mut cap = data.colony.get("stages").and_then(|v| v.get(self.stage.max(0) as usize)).and_then(|v| v.get("housing")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        for b in world.colony_buildings(self.id) { if b.complete { cap += data.buildings.get(&b.type_id).and_then(|d| d.provides.get("housing")).copied().unwrap_or(0.0) as i32; } }
        cap
    }
    pub fn fertility_bonus(&self, world: &WorldState, data: &GameData) -> f64 {
        world.colony_buildings(self.id).into_iter().filter(|b| b.complete).filter_map(|b| data.buildings.get(&b.type_id)).filter_map(|d| d.provides.get("fertility_g")).sum()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Building {
    pub id: u32, pub colony_id: u32, pub type_id: String, pub sector_id: u32, pub cell: Cell, pub footprint: i32,
    pub cells: Vec<Cell>, pub rotation_step: i32, pub complete: bool, pub work_done: f64, pub work_required: f64,
    pub recipe_id: String, pub idle_reason: String, pub recipe_progress: f64, pub exhausted: bool, pub stopped: bool,
    pub worker_slots: i32, pub storage_slots: i32, pub storage: BTreeMap<String, f64>,
}

#[derive(Debug, Clone)]
pub struct WorkTask {
    pub id: u32, pub kind: String, pub owner: u32, pub colony_id: u32, pub sector_id: i32, pub building_id: Option<u32>,
    pub cell: Cell, pub work_required: f64, pub work_done: f64, pub upgrade_to: String,
}
impl WorkTask { pub fn is_complete(&self) -> bool { self.work_done >= self.work_required } }

#[derive(Debug, Clone)]
pub struct Squad {
    pub id: u32, pub owner: u32, pub sector_id: u32, pub member_ids: Vec<u32>, pub leader_id: u32, pub cell: Cell,
    pub name: String, pub order_kind: String, pub order_cell: Cell, pub target_unit_id: u32, pub in_combat: bool, pub auto_formed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct EatResume { pub kind: String, pub cell: Cell, pub task: u32, pub job: String, pub skill: String, pub auto: bool }

#[derive(Debug, Clone)]
pub struct Unit {
    pub id: u32, pub owner: u32, pub sector_id: u32, pub squad_id: u32, pub type_id: String, pub colony_id: u32,
    /// Starting role profile id from `work_priorities.json: quick_start` ("farmer"/"gatherer"/"researcher"); empty for later colonists.
    pub role_id: String,
    /// Macro cell the unit currently occupies (derived from micro position).
    pub cell: Cell,
    /// Micro cell inside the macro cell: 0..2 on each axis.
    pub mx: i32, pub my: i32,
    /// A* path over global micro cells (480x360 grid), next step first. Empty when standing.
    pub micro_path: Vec<Cell>,
    pub move_progress: f64, pub blocked_ticks: i32, pub speed: f64, pub render_pos: (f64, f64),
    pub hp: f64, pub max_hp: f64, pub satiety: f64, pub joy: f64, pub sleep_debt: f64,
    pub equipment: BTreeMap<String, String>, pub in_combat: bool, pub idle_ticks: i32, pub idle_cell: Cell,
    pub skills: BTreeMap<String, i32>, pub skill_xp: BTreeMap<String, f64>,
    pub order_kind: String, pub order_cell: Cell, pub order_task_id: u32, pub order_job: String, pub order_skill: String,
    pub eat_resume: Option<EatResume>, pub patrol_points: Vec<Cell>, pub patrol_index: usize, pub order_queue: Vec<QueuedOrder>,
    pub name: String, pub gender: String, pub age: i32, pub schedule: BTreeMap<String, Vec<String>>, pub weekly_schedule: BTreeMap<u32, Vec<String>>,
    pub priorities: BTreeMap<String, i32>, pub auto_order: bool, pub auto_pause_ticks: i32, pub forced_sleep: bool, pub sleep_force_armed: bool,
    pub travel_target_sector: i32, pub travel_target_cell: Cell, pub carry_type: String, pub carry_amount: i32, pub carry_capacity: i32,
    pub origin_id: String, pub origin_title: String, pub traits: Vec<String>, pub trait_points: i32,
    pub chop_progress: f64, pub haul_source_cell: Cell, pub hunt_cooldown: f64, pub hunt_hides_pending: i32,
}
impl Unit {
    pub fn new(id: u32, owner: u32, sector_id: u32, cell: Cell) -> Self {
        Self { id, owner, sector_id, squad_id: 0, type_id: String::new(), colony_id: 0, role_id: String::new(), cell, mx: 1, my: 1, micro_path: Vec::new(), move_progress: 0.0,
            blocked_ticks: 0, speed: 2.0, render_pos: micro_world_pos(micro_of(cell, 1, 1)), hp: 100.0, max_hp: 100.0, satiety: 1.0, joy: 50.0,
            sleep_debt: 0.0, equipment: [("weapon", ""), ("armour", ""), ("tool", ""), ("headwear", ""), ("footwear", "")].into_iter().map(|(a, b)| (a.into(), b.into())).collect(),
            in_combat: false, idle_ticks: 0, idle_cell: Cell::new(-1, -1), skills: BTreeMap::new(), skill_xp: BTreeMap::new(),
            order_kind: ORDER_NONE.into(), order_cell: Cell::new(-1, -1), order_task_id: 0, order_job: String::new(), order_skill: String::new(),
            eat_resume: None, patrol_points: Vec::new(), patrol_index: 0, order_queue: Vec::new(), name: String::new(), gender: String::new(), age: 0,
            schedule: BTreeMap::new(), weekly_schedule: BTreeMap::new(), priorities: BTreeMap::new(), auto_order: false, auto_pause_ticks: 0,
            forced_sleep: false, sleep_force_armed: true, travel_target_sector: -1, travel_target_cell: Cell::new(-1, -1), carry_type: String::new(),
            carry_amount: 0, carry_capacity: 5, origin_id: String::new(), origin_title: String::new(), traits: Vec::new(), trait_points: 0,
            chop_progress: 0.0, haul_source_cell: Cell::new(-1, -1), hunt_cooldown: 0.0, hunt_hides_pending: 0 }
    }
    pub fn is_moving(&self) -> bool { !self.micro_path.is_empty() }
    pub fn is_colonist(&self) -> bool { !self.type_id.is_empty() }
    pub fn is_dead(&self) -> bool { self.hp <= 0.0 }
    pub fn is_move_order(&self) -> bool { matches!(self.order_kind.as_str(), ORDER_MOVE | ORDER_ATTACK_MOVE | ORDER_TRAVEL) }
    pub fn is_idle(&self) -> bool { !self.is_moving() && self.order_kind.is_empty() && self.patrol_points.is_empty() && self.order_queue.is_empty() }
    /// Next macro cell on the micro path (current macro cell when standing).
    pub fn next_cell(&self) -> Cell { self.micro_path.first().map(|m| macro_of_micro(*m)).unwrap_or(self.cell) }
    /// Next micro cell on the path (current micro cell when standing).
    pub fn next_micro(&self) -> Cell { self.micro_path.first().copied().unwrap_or_else(|| unit_micro(self)) }
    pub fn current_micro(&self) -> Cell { unit_micro(self) }
    pub fn set_micro(&mut self, m: Cell) { self.cell = macro_of_micro(m); let (mx, my) = micro_in_macro(m); self.mx = mx; self.my = my; }
    pub fn skill_level(&self, id: &str) -> i32 { *self.skills.get(id).unwrap_or(&0) }
    pub fn skill_xp_of(&self, id: &str) -> f64 { *self.skill_xp.get(id).unwrap_or(&0.0) }
    pub fn add_skill_xp(&mut self, id: &str, amount: f64, data: &GameData) -> bool {
        if amount <= 0.0 { return false; }
        let def = data.skills.get(id).cloned().unwrap_or_default();
        let max_level = def.max_level.max(1);
        let mut level = self.skill_level(id).clamp(0, max_level);
        if level >= max_level { return false; }
        let mut xp = self.skill_xp_of(id) + amount;
        let mut need = def.xp_base * def.xp_growth.powi(level);
        let mut leveled = false;
        while xp >= need && level < max_level { xp -= need; level += 1; need = def.xp_base * def.xp_growth.powi(level); leveled = true; }
        self.skill_xp.insert(id.into(), if level < max_level { xp } else { 0.0 });
        self.skills.insert(id.into(), level);
        leveled
    }
    pub fn satiety_multiplier(&self, data: &GameData) -> f64 {
        let th = data.needs_num("work", "threshold", 0.6); let minm = data.needs_num("work", "min_multiplier", 0.4);
        if th <= 0.0 { 1.0 } else { minm + (1.0 - minm) * (self.satiety / th).clamp(0.0, 1.0) }
    }
    pub fn item_mod(&self, data: &GameData, key: &str) -> f64 {
        let mut total = 0.0;
        for item in self.equipment.values() { if item.is_empty() { continue; } if let Some(d) = data.items.get(item) { total += match key { "damage" => d.modifiers.damage, "armor" => d.modifiers.armor, "work_speed" => d.modifiers.work_speed, "woodcut_mult" => d.modifiers.woodcut_mult - 1.0, _ => 0.0 }; } }
        total
    }
    pub fn work_speed(&self, data: &GameData) -> f64 { self.satiety_multiplier(data) * (1.0 + self.item_mod(data, "work_speed")) }
    pub fn clear_orders(&mut self) {
        self.micro_path.clear(); self.move_progress = 0.0; self.blocked_ticks = 0; self.order_kind.clear(); self.order_cell = Cell::new(-1, -1);
        self.order_task_id = 0; self.order_job.clear(); self.order_skill.clear(); self.patrol_points.clear(); self.patrol_index = 0;
        self.travel_target_sector = -1; self.travel_target_cell = Cell::new(-1, -1); self.auto_order = false; self.in_combat = false;
    }
    pub fn manual_disarm_sleep(&mut self) { self.forced_sleep = false; self.sleep_force_armed = self.sleep_debt <= 0.85; }
    pub fn priority_of(&self, work_type: &str) -> i32 { *self.priorities.get(work_type).unwrap_or(&0) }
    pub fn has_any_priority(&self) -> bool { self.priorities.values().any(|p| *p > 0) }
}

/// Deterministic starting skill roll: base skills are random in `starting_skills.min..=max`, while
/// the role's key skills are guaranteed in `role_min..=role_max` (4..=5 by default). The local RNG
/// is seeded only from the world seed, unit id and role, so it never consumes the global RNG stream.
pub fn roll_starting_skills(seed: u64, unit_id: u32, role_id: &str, base_skills: &BTreeMap<String, i32>, role_skills: &[String], data: &GameData) -> BTreeMap<String, i32> {
    let cfg = data.work_priorities.get("starting_skills");
    let num = |key: &str, default: i64| cfg.and_then(|v| v.get(key)).and_then(|v| v.as_i64()).unwrap_or(default);
    let lo = num("min", 1).clamp(1, 5) as i32;
    let hi = num("max", 5).clamp(lo as i64, 5) as i32;
    let role_lo = num("role_min", 4).clamp(lo as i64, hi as i64) as i32;
    let role_hi = num("role_max", 5).clamp(role_lo as i64, hi as i64) as i32;
    let mut rng = DetRng::new(crate::hash::fnv1a_64(format!("{}|start-skills|{}|{}", seed, unit_id, role_id).as_bytes()));
    let mut out = BTreeMap::new();
    for (skill, base) in base_skills {
        let is_role = role_skills.iter().any(|r| r == skill);
        let rolled = if is_role { rng.range_i32(role_lo, role_hi) } else { rng.range_i32(lo, hi) };
        out.insert(skill.clone(), rolled.max(*base).clamp(lo, hi));
    }
    for skill in role_skills {
        if out.contains_key(skill) { continue; }
        out.insert(skill.clone(), rng.range_i32(role_lo, role_hi));
    }
    out
}

#[derive(Debug, Clone, Default)]
pub struct PlayerSlot { pub index: usize, pub player_id: u32, pub faction: String, pub nickname: String }

#[derive(Debug, Clone, Default)]
pub struct Duel {
    pub id: u32, pub sector_id: u32, pub owner_a: u32, pub owner_b: u32, pub squad_a: u32, pub squad_b: u32,
    pub order_a: Vec<u32>, pub order_b: Vec<u32>, pub round: u32, pub next_round_tick: u64, pub started_tick: u64,
}

#[derive(Debug, Clone)]
pub struct WorldState {
    pub tick: u64, pub planet: Planet, pub rng: DetRng, pub system_rngs: BTreeMap<String, DetRng>,
    pub clock: Clock, pub player_ids: Vec<u32>, pub player_factions: BTreeMap<u32, String>, pub slots: Vec<PlayerSlot>,
    pub next_colony_id: u32, pub next_building_id: u32, pub next_unit_id: u32, pub next_squad_id: u32, pub next_task_id: u32,
    pub next_duel_id: u32, pub next_animal_id: u32, pub next_den_id: u32, pub next_command_seq: u64,
    pub colonies: BTreeMap<u32, Colony>, pub units: BTreeMap<u32, Unit>, pub buildings: BTreeMap<u32, Building>,
    pub squads: BTreeMap<u32, Squad>, pub work_tasks: BTreeMap<u32, WorkTask>,
    pub techs: BTreeMap<u32, BTreeSet<String>>, pub research_queue: BTreeMap<u32, Vec<String>>, pub research: BTreeMap<u32, BTreeMap<String, f64>>,
    pub explored: BTreeMap<u32, BTreeSet<u32>>, pub duels: BTreeMap<u32, Duel>, pub animals: BTreeMap<u32, Animal>,
    pub command_queue: Vec<Command>, pub command_results: Vec<Value>, pub last_result: Option<Value>,
    pub regen_accum: u64, pub fertility_accum: u64, pub growth_accum: u64, pub born_last_cycle: i32,
    /// Per-unit previous schedule block (memory only, excluded from save/hash).
    pub last_blocks: BTreeMap<u32, String>,
}

impl WorldState {
    pub fn new(seed: u64, data: &GameData) -> Self {
        let planet = generator::generate(seed, data);
        let mut w = Self {
            tick: 0, planet, rng: DetRng::new(seed ^ 0x5A5A_5A5A), system_rngs: BTreeMap::new(), clock: Clock::default(),
            player_ids: vec![1], player_factions: BTreeMap::from([(1, "human".into())]),
            slots: vec![PlayerSlot { index: 0, player_id: 1, faction: "human".into(), nickname: "Игрок 1".into() }],
            next_colony_id: 1, next_building_id: 1, next_unit_id: 1, next_squad_id: 1, next_task_id: 1, next_duel_id: 1, next_animal_id: 1, next_den_id: 1, next_command_seq: 1,
            colonies: BTreeMap::new(), units: BTreeMap::new(), buildings: BTreeMap::new(), squads: BTreeMap::new(), work_tasks: BTreeMap::new(),
            techs: BTreeMap::new(), research_queue: BTreeMap::new(), research: BTreeMap::new(), explored: BTreeMap::new(), duels: BTreeMap::new(),
            animals: BTreeMap::new(), command_queue: Vec::new(), command_results: Vec::new(), last_result: None,
            regen_accum: 0, fertility_accum: 0, growth_accum: 0, born_last_cycle: 0,
            last_blocks: BTreeMap::new(),
        };
        w.spawn_starting_settlement(data);
        w.update_visibility(1, data);
        w
    }

    pub fn spawn_starting_settlement(&mut self, data: &GameData) {
        let cap = self.planet.capital_sector_id as u32;
        if self.planet.sector(cap).is_none() { return; }
        let anchor = self.planet.start_cell;
        let colony_cell = self.find_colony_cell(cap, anchor).unwrap_or(anchor);
        let colony_id = self.create_colony(1, cap, colony_cell);
        let f_start = data.colony_num("fertility", "f_start", 0.5);
        if let Some(c) = self.colonies.get_mut(&colony_id) { c.fertility = f_start; c.population = 1; for (r, a) in data.start_stock() { c.add_stock(&r, a); } }
        // The starting province (the one containing the colony) belongs to the player.
        let cap_prov = self.planet.province_id_of_cell(colony_cell);
        if let Some(p) = self.planet.province_mut(cap_prov) { p.owner = 1; p.is_capital = true; p.contesting_faction_id = 0; p.control_progress = 0.0; }
        self.planet.capital_province_id = cap_prov; self.planet.start_province_id = cap_prov;
        // Spread the starting colonists over distinct, adjacent, free macro cells, each on a distinct
        // micro cell of that macro hex.
        let start_count = data.start_colonists();
        let mut spots: Vec<Cell> = Vec::new();
        for ring in 1..=3i32 {
            let sec = self.planet.sector(cap).unwrap();
            let mut cands: Vec<Cell> = sec.cells.iter().filter(|c| {
                let p = Cell::new(c.x, c.y);
                p.chebyshev(colony_cell) == ring && c.passable && c.entry_blocked == false && c.unit_ids.is_empty() && c.occupant_id == 0 && c.occupant_kind.is_empty() && c.resource.is_empty()
            }).map(|c| Cell::new(c.x, c.y)).collect();
            cands.sort_by_key(|p| (p.y, p.x));
            for p in cands { if !spots.contains(&p) { spots.push(p); if spots.len() >= start_count { break; } } }
            if spots.len() >= start_count { break; }
        }
        for i in 0..start_count {
            let cell = spots.get(i).copied().unwrap_or(colony_cell);
            let (mx, my) = if cell == colony_cell { (1, 1) } else { START_MICRO[i % START_MICRO.len()] };
            if let Some(u) = self.spawn_colonist_at(1, cap, cell, mx, my, data, i as i32, start_count) {
                self.apply_starting_role(u, i, data);
                if let Some(unit) = self.units.get_mut(&u) { unit.colony_id = colony_id; }
            }
        }
    }

    /// Applies the quick_start role profile at `profile_index` to an already spawned unit: role id,
    /// deterministic starting skills (1..=5, role skills 4..=5) and non-zero work priorities. Called
    /// while spawning the starting settlement, so `schedule.rs` can assign autonomous work from the
    /// first work block without waiting for a player build command. Manual orders are untouched:
    /// they set `auto_order = false` and therefore are never cleared by the schedule's priority logic.
    pub fn apply_starting_role(&mut self, unit_id: u32, profile_index: usize, data: &GameData) -> bool {
        let profiles = data.quick_start();
        let profile = if profiles.is_empty() { None } else { Some(&profiles[profile_index % profiles.len()]) };
        let role = profile.and_then(|p| p.get("role").or_else(|| p.get("id"))).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let role_skills: Vec<String> = profile.and_then(|p| p.get("role_skills")).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let Some(u) = self.units.get(&unit_id) else { return false; };
        let base = data.colonist_start_skills(&u.type_id);
        let skills = roll_starting_skills(self.planet.seed_value, unit_id, &role, &base, &role_skills, data);
        let max_p = data.work_priorities.get("max").and_then(|v| v.as_i64()).unwrap_or(4) as i32;
        let mut priorities = data.default_work_priorities();
        if let Some(pr) = profile.and_then(|p| p.get("priorities")).and_then(|v| v.as_object()) {
            for (work, value) in pr { if let Some(n) = value.as_i64() { priorities.insert(work.clone(), (n as i32).clamp(0, max_p)); } }
        }
        if let Some(u) = self.units.get_mut(&unit_id) { u.role_id = role; u.skills = skills; u.priorities = priorities; true } else { false }
    }

    /// First free, passable macro cell near `anchor` (anchor itself included).
    pub fn find_colony_cell(&self, sector_id: u32, anchor: Cell) -> Option<Cell> {
        let sec = self.planet.sector(sector_id)?;
        let maxr = sec.width.max(sec.height);
        for pass in 0..2 {
            for r in 0..maxr {
                for dy in -r..=r { for dx in -r..=r {
                    if dx.abs().max(dy.abs()) != r { continue; }
                    let p = anchor + Cell::new(dx, dy);
                    let Some(c) = sec.cell(p.x, p.y) else { continue; };
                    if c.passable && c.is_free() && !c.entry_blocked && (pass == 1 || c.resource.is_empty()) { return Some(p); }
                } }
            }
        }
        None
    }

    pub fn create_colony(&mut self, owner: u32, sector_id: u32, cell: Cell) -> u32 {
        let id = self.next_colony_id; self.next_colony_id += 1;
        let c = Colony { id, owner, sector_id, cell, stage: 0, population: 1, fertility: 0.5, stock: BTreeMap::new(), harvest_pressure: 0.0, founded_tick: self.tick, stockpile_id: id, name: format!("Поселение {id}") };
        self.colonies.insert(id, c);
        let pid = self.planet.province_id_of_cell(cell);
        if let Some(p) = self.planet.province_mut(pid) { if p.owner == 0 { p.owner = owner; } }
        let is_capital = self.planet.capital_province_id == pid;
        if let Some(p) = self.planet.province_mut(pid) { p.is_capital = is_capital; }
        self.explored.entry(owner).or_default().insert(sector_id);
        id
    }

    /// Spawn a colonist on the center micro cell (1,1) of `cell`, or the first free micro cell.
    pub fn spawn_colonist(&mut self, owner: u32, sector_id: u32, cell: Cell, data: &GameData, profile_index: i32, start_count: usize) -> Option<u32> {
        let (mx, my) = self.free_micro_in_cell(cell, Some((1, 1)))?;
        self.spawn_colonist_at(owner, sector_id, cell, mx, my, data, profile_index, start_count)
    }

    /// First micro slot in `cell` not occupied by a living unit (tries `prefer` first).
    pub fn free_micro_in_cell(&self, cell: Cell, prefer: Option<(i32, i32)>) -> Option<(i32, i32)> {
        let mut order: Vec<(i32, i32)> = Vec::with_capacity(9);
        if let Some(p) = prefer { order.push(p); }
        for my in 0..MICRO { for mx in 0..MICRO { if Some((mx, my)) != prefer { order.push((mx, my)); } } }
        for (mx, my) in order { let m = micro_of(cell, mx, my); if !self.units.values().any(|u| !u.is_dead() && unit_micro(u) == m) { return Some((mx, my)); } }
        None
    }

    pub fn spawn_colonist_at(&mut self, owner: u32, sector_id: u32, cell: Cell, mx: i32, my: i32, data: &GameData, profile_index: i32, _start_count: usize) -> Option<u32> {
        let sector = self.planet.sector(sector_id)?;
        let c = sector.cell(cell.x, cell.y)?;
        if !c.can_unit_enter(data.max_units_per_cell()) { return None; }
        if !(0..MICRO).contains(&mx) || !(0..MICRO).contains(&my) { return None; }
        let target_micro = micro_of(cell, mx, my);
        if self.units.values().any(|u| !u.is_dead() && unit_micro(u) == target_micro) { return None; }
        let id = self.next_unit_id; self.next_unit_id += 1;
        let mut u = Unit::new(id, owner, sector_id, cell);
        u.mx = mx; u.my = my; u.render_pos = micro_world_pos(target_micro);
        let type_id = if data.colonists.contains_key("settler") { "settler" } else { data.colonists.keys().next()?.as_str() };
        u.type_id = type_id.to_string();
        if let Some(entry) = data.colonist_entry(type_id) {
            u.max_hp = entry.get("hp").and_then(|v| v.as_f64()).unwrap_or(60.0); u.hp = u.max_hp;
            u.speed = entry.get("speed").and_then(|v| v.as_f64()).unwrap_or(1.35);
            u.carry_capacity = entry.get("carry_capacity").and_then(|v| v.as_i64()).unwrap_or(5) as i32;
        }
        for (skill, lvl) in data.colonist_start_skills(type_id) { u.skills.insert(skill, lvl); }
        u.schedule = data.default_schedule(); u.priorities = data.default_work_priorities();
        // Later colonists (population growth / dev spawn) also inherit the quick_start work
        // priorities, so the schedule never leaves them idle now that the starting settlement
        // boots its roles itself. Their skills stay at the settler baseline; the full role profile
        // (including rolled role skills) is applied only to the starting colonists.
        let qs = data.quick_start();
        if !qs.is_empty() {
            let idx = if profile_index >= 0 { profile_index as usize } else { id as usize };
            let profile = &qs[idx % qs.len()];
            let max_p = data.work_priorities.get("max").and_then(|v| v.as_i64()).unwrap_or(4) as i32;
            if let Some(pr) = profile.get("priorities").and_then(|v| v.as_object()) { for (work, value) in pr { if let Some(n) = value.as_i64() { u.priorities.insert(work.clone(), (n as i32).clamp(0, max_p)); } } }
        }
        // Names/profile RNG is local: never shifts world/system RNG streams.
        let mut rng = DetRng::new(crate::hash::fnv1a_32_str(&format!("{}|unit|{}", self.planet.seed_value, id)) as u64);
        let profiles = data.colonist_profiles(type_id);
        let prof = if profile_index >= 0 { profiles.get(profile_index as usize) } else { None };
        let mut gender = prof.and_then(|p| p.get("gender")).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let genders = data.colonist_genders(type_id);
        if gender.is_empty() && !genders.is_empty() { gender = genders[rng.range_usize(0, genders.len())].clone(); }
        let mut age = prof.and_then(|p| p.get("age")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        if age <= 0 { let (lo, hi) = data.colonist_age_range(type_id); age = rng.range_i32(lo.max(18), hi.max(lo.max(18))); }
        u.gender = gender.clone(); u.age = age;
        let names = data.names_for_gender(&gender);
        if !names.is_empty() { u.name = names[rng.range_usize(0, names.len())].clone(); }
        self.units.insert(id, u);
        if let Some(sec) = self.planet.sector_mut(sector_id) { if let Some(sc) = sec.cell_mut(cell.x, cell.y) { sc.add_unit(id, data.max_units_per_cell()); } }
        Some(id)
    }

    pub fn remove_unit(&mut self, id: u32) {
        let Some(u) = self.units.remove(&id) else { return; };
        self.detach_from_squad(id);
        if let Some(sec) = self.planet.sector_mut(u.sector_id) {
            if let Some(c) = sec.cell_mut(u.cell.x, u.cell.y) {
                c.remove_unit(id);
                for item in u.equipment.values() { if !item.is_empty() { c.dropped_items.push(item.clone()); } }
            }
        }
        self.clear_duels_with_dead();
    }

    pub fn add_building(&mut self, colony_id: u32, type_id: &str, sector_id: u32, cell: Cell, work_required: f64, rotation_step: i32, data: &GameData) -> Result<u32, String> {
        let be = data.buildings.get(type_id).ok_or_else(|| "unknown building".to_string())?.clone();
        let id = self.next_building_id; self.next_building_id += 1;
        let footprint = be.footprint.clamp(1, 6); let cells = footprint_cells(cell, footprint, rotation_step);
        let b = Building { id, colony_id, type_id: type_id.into(), sector_id, cell, footprint, cells: cells.clone(), rotation_step: rotation_step.rem_euclid(6), work_done: 0.0, work_required: work_required.max(0.0), complete: work_required <= 0.0, recipe_id: String::new(), idle_reason: String::new(), recipe_progress: 0.0, exhausted: false, stopped: false, worker_slots: be.worker_slots.max(1), storage_slots: be.storage_slots.max(0), storage: BTreeMap::new() };
        self.buildings.insert(id, b);
        if let Some(sec) = self.planet.sector_mut(sector_id) { for p in cells { if let Some(c) = sec.cell_mut(p.x, p.y) { c.occupant_id = id; c.occupant_kind = "building".into(); } } }
        Ok(id)
    }

    pub fn add_work_task(&mut self, kind: &str, owner: u32, colony_id: u32, cell: Cell, work_required: f64, building_id: Option<u32>, sector_id: i32) -> u32 {
        let id = self.next_task_id; self.next_task_id += 1;
        self.work_tasks.insert(id, WorkTask { id, kind: kind.into(), owner, colony_id, sector_id, building_id, cell, work_required: work_required.max(0.0), work_done: 0.0, upgrade_to: String::new() });
        id
    }

    pub fn colony_buildings(&self, colony_id: u32) -> Vec<&Building> { self.buildings.values().filter(|b| b.colony_id == colony_id).collect() }
    pub fn city_center(&self, colony_id: u32) -> Option<u32> { self.colony_buildings(colony_id).into_iter().find(|b| b.complete && b.type_id == "town_hall").map(|b| b.id).or_else(|| self.colony_buildings(colony_id).into_iter().find(|b| b.complete && b.type_id == "warehouse").map(|b| b.id)) }
    /// Colony standing on a specific macro cell (multiple colonies may share the single world).
    pub fn colony_at_cell(&self, cell: Cell) -> Option<u32> { self.colonies.values().find(|c| c.cell == cell).map(|c| c.id) }
    pub fn colony_in_sector(&self, sector_id: u32) -> Option<u32> { self.colonies.values().find(|c| c.sector_id == sector_id).map(|c| c.id) }
    pub fn player_colonies(&self, owner: u32) -> Vec<&Colony> { self.colonies.values().filter(|c| c.owner == owner).collect() }
    pub fn player_stock_of(&self, owner: u32, res: &str) -> f64 { self.colonies.values().filter(|c| c.owner == owner).map(|c| c.stock_of(res)).sum() }
    pub fn player_can_pay(&self, owner: u32, cost: &BTreeMap<String, f64>) -> bool { cost.iter().all(|(r, n)| self.player_stock_of(owner, r) + 1e-6 >= *n) }
    pub fn player_pay(&mut self, owner: u32, cost: &BTreeMap<String, f64>) -> bool {
        if !self.player_can_pay(owner, cost) { return false; }
        for (res, need) in cost { let mut left = *need; for c in self.colonies.values_mut().filter(|c| c.owner == owner) { if left <= 0.0 { break; } let have = c.stock_of(res); let take = have.min(left); c.stock.insert(res.clone(), have - take); left -= take; } }
        true
    }
    pub fn player_add_stock(&mut self, owner: u32, res: &str, amount: f64) { if let Some(c) = self.colonies.values_mut().filter(|c| c.owner == owner).min_by_key(|c| c.id) { c.add_stock(res, amount); } }
    pub fn has_tech(&self, owner: u32, tech: &str) -> bool { self.techs.get(&owner).map(|t| t.contains(tech)).unwrap_or(false) }
    pub fn is_resource_unlocked(&self, res: &str, data: &GameData, owner: u32) -> bool { let tech = data.resources.get(res).map(|r| r.requires_tech.as_str()).unwrap_or(""); tech.is_empty() || self.has_tech(owner, tech) }
    pub fn unlock_tech(&mut self, owner: u32, tech: &str) {
        self.techs.entry(owner).or_default().insert(tech.into());
        if let Some(res) = self.research.get_mut(&owner) { res.remove(tech); }
        let mut next_active = false;
        if let Some(q) = self.research_queue.get_mut(&owner) { if let Some(pos) = q.iter().position(|t| t == tech) { q.remove(pos); next_active = pos == 0 && !q.is_empty(); } }
        if next_active { if let Some(t) = self.research_queue.get(&owner).and_then(|q| q.first()).cloned() { self.research.entry(owner).or_default().insert(t, 0.0); } }
    }
    pub fn can_owner_enter_sector(&self, owner: u32, sector_id: u32, data: &GameData) -> bool { self.units.values().filter(|u| u.owner == owner && u.sector_id == sector_id && !u.is_dead()).count() < data.max_units_per_sector() }
    pub fn rng_for_system(&mut self, name: &str) -> &mut DetRng {
        let seed = self.planet.seed_value;
        self.system_rngs.entry(name.into()).or_insert_with(|| DetRng::new(crate::hash::fnv1a_32_str(&format!("{seed}|{name}")) as u64))
    }

    pub fn update_visibility(&mut self, player_id: u32, data: &GameData) {
        let mut sources: Vec<(u32, Cell, i32)> = Vec::new();
        for u in self.units.values() { if u.owner == player_id && !u.is_dead() { sources.push((u.sector_id, u.cell, data.unit_radius())); } }
        for c in self.colonies.values() { if c.owner == player_id { sources.push((c.sector_id, c.cell, data.colony_radius())); } }
        for b in self.buildings.values() { if self.colonies.get(&b.colony_id).map(|c| c.owner == player_id).unwrap_or(false) { sources.push((b.sector_id, b.cell, data.building_radius())); } }
        let mut touched = BTreeSet::new();
        for s in &mut self.planet.sectors { for c in &mut s.cells { c.visible_by.retain(|p| *p != player_id); } }
        for (sid, center, radius) in sources {
            touched.insert(sid);
            let Some(sec) = self.planet.sector_mut(sid) else { continue; };
            let cax = center.offset_to_axial();
            for dq in -radius..=radius { for dr in -radius..=radius { if dq.abs().max(dr.abs()).max((dq + dr).abs()) > radius { continue; } let p = (cax + Cell::new(dq, dr)).axial_to_offset(); if let Some(c) = sec.cell_mut(p.x, p.y) { if !c.visible_by.contains(&player_id) { c.visible_by.push(player_id); } if !c.explored_by.contains(&player_id) { c.explored_by.push(player_id); } } } }
        }
        for &sid in &touched { self.explored.entry(player_id).or_default().insert(sid); }
        for s in &mut self.planet.sectors { for c in &mut s.cells { c.visible_by.sort_unstable(); c.explored_by.sort_unstable(); } }
    }

    pub fn detach_from_squad(&mut self, unit_id: u32) {
        let Some(sid) = self.units.get(&unit_id).map(|u| u.squad_id) else { return; };
        if sid == 0 { return; }
        if let Some(u) = self.units.get_mut(&unit_id) { u.squad_id = 0; }
        let mut disband = false;
        if let Some(s) = self.squads.get_mut(&sid) { s.member_ids.retain(|id| *id != unit_id); if s.member_ids.len() < 2 { disband = true; } }
        if disband { self.disband_squad(sid); }
    }
    pub fn disband_squad(&mut self, squad_id: u32) {
        if let Some(s) = self.squads.remove(&squad_id) { for id in s.member_ids { if let Some(u) = self.units.get_mut(&id) { u.squad_id = 0; } } }
    }
    pub fn clear_duels_with_dead(&mut self) {
        let mut remove = Vec::new();
        for (did, d) in &self.duels { let a = d.order_a.iter().any(|id| self.units.get(id).map(|u| !u.is_dead()).unwrap_or(false)); let b = d.order_b.iter().any(|id| self.units.get(id).map(|u| !u.is_dead()).unwrap_or(false)); if !a || !b { remove.push(*did); } }
        for did in remove { self.duels.remove(&did); }
    }

    pub fn enqueue_command(&mut self, mut cmd: Command, data: &GameData) -> bool {
        if cmd.seq == 0 { cmd.seq = self.next_command_seq; self.next_command_seq += 1; }
        let due = cmd.execute_tick.unwrap_or(self.tick + data.input_delay());
        cmd.execute_tick = Some(due.max(self.tick));
        self.command_queue.push(cmd);
        true
    }

    /// Deterministic FNV-1a hash of all gameplay-relevant state. Visual-only names are excluded.
    pub fn state_hash(&self) -> u64 {
        let mut h = HashWriter::new();
        h.u64(self.planet.seed_value); h.u64(self.tick); h.q(self.clock.speed); h.bool(self.clock.paused);
        h.u32(self.player_ids.len() as u32); for p in &self.player_ids { h.u32(*p); h.str(self.player_factions.get(p).map(String::as_str).unwrap_or("")); }
        let mut sids: Vec<u32> = self.planet.sectors.iter().map(|s| s.id).collect(); sids.sort_unstable();
        for sid in sids { let s = &self.planet.sectors[sid as usize]; h.u32(sid); h.str(&s.biome); h.q(s.threat);
            for c in &s.cells { h.i32(c.x); h.i32(c.y); h.str(&c.terrain); h.i32(c.height); h.bool(c.passable); h.u32(c.province_id); h.str(&c.resource); h.q(c.amount); h.q(c.max_amount); h.q(c.weight); h.u32(c.deposit_id); h.i32(c.deposit_size); h.bool(c.surface_stone); h.bool(c.entry_blocked); for u in &c.unit_ids { h.u32(*u); } }
            for d in &s.dens { h.u32(d.id); h.u32(d.cell.x as u32); h.u32(d.cell.y as u32); h.q(d.spawn_timer); }
        }
        h.u32(self.planet.provinces.len() as u32);
        for p in &self.planet.provinces { h.u32(p.id); h.u32(p.owner); h.u32(p.contesting_faction_id); h.q(p.control_progress as f64); h.q(p.owner_presence as f64); h.q(p.challenger_presence as f64); h.bool(p.is_capital); h.str(&p.biome); h.q(p.threat); for c in &p.cells { h.i32(c.x); h.i32(c.y); } }
        for a in self.animals.values() { h.u32(a.id); h.str(&a.species); h.u32(a.sector_id); h.i32(a.cell.x); h.i32(a.cell.y); h.u32(a.den_id); h.str(&a.state); h.q(a.hp); h.q(a.max_hp); h.q(a.timer); h.q(a.hop_timer); }
        for u in self.units.values() {
            h.u32(u.id); h.u32(u.owner); h.u32(u.sector_id); h.u32(u.squad_id); h.i32(u.cell.x); h.i32(u.cell.y); h.i32(u.mx); h.i32(u.my); for m in &u.micro_path { h.i32(m.x); h.i32(m.y); } h.q(u.hp); h.q(u.max_hp); h.q(u.satiety); h.q(u.joy); h.str(&u.type_id); h.str(&u.role_id); h.bool(u.in_combat); h.i32(u.idle_ticks); h.i32(u.idle_cell.x); h.i32(u.idle_cell.y);
            h.str(&u.order_kind); h.i32(u.order_cell.x); h.i32(u.order_cell.y); h.u32(u.order_task_id); h.str(&u.order_job); h.str(&u.order_skill); h.bool(u.auto_order); h.i32(u.auto_pause_ticks); h.bool(u.forced_sleep); h.bool(u.sleep_force_armed);
            h.q(u.sleep_debt); h.str(&u.carry_type); h.i32(u.carry_amount); h.i32(u.carry_capacity); h.i32(u.travel_target_sector); h.i32(u.travel_target_cell.x); h.i32(u.travel_target_cell.y); h.i32(u.hunt_hides_pending); h.q(u.hunt_cooldown); h.q(u.chop_progress); h.q(u.move_progress); h.q(u.blocked_ticks as f64);
            for (k, v) in &u.skills { h.str(k); h.i32(*v); } for (k, v) in &u.skill_xp { h.str(k); h.q(*v); } for (k, v) in &u.equipment { h.str(k); h.str(v); }
            for (k, v) in &u.schedule { h.str(k); h.u32(v.len() as u32); for b in v { h.str(b); } } for (k, v) in &u.weekly_schedule { h.u32(*k); for b in v { h.str(b); } }
            for (k, v) in &u.priorities { h.str(k); h.i32(*v); } for p in &u.patrol_points { h.i32(p.x); h.i32(p.y); } h.u32(u.patrol_index as u32); h.u32(u.order_queue.len() as u32);
        }
        for c in self.colonies.values() { h.u32(c.id); h.u32(c.owner); h.u32(c.sector_id); h.i32(c.cell.x); h.i32(c.cell.y); h.i32(c.stage); h.i32(c.population); h.q(c.fertility); h.q(c.harvest_pressure); for (r, a) in &c.stock { h.str(r); h.q(*a); } }
        for b in self.buildings.values() { h.u32(b.id); h.u32(b.colony_id); h.str(&b.type_id); h.u32(b.sector_id); h.i32(b.cell.x); h.i32(b.cell.y); h.i32(b.footprint); h.i32(b.rotation_step); h.bool(b.complete); h.q(b.work_done); h.q(b.work_required); h.str(&b.recipe_id); h.str(&b.idle_reason); h.q(b.recipe_progress); h.bool(b.exhausted); h.bool(b.stopped); h.i32(b.worker_slots); h.i32(b.storage_slots); for c in &b.cells { h.i32(c.x); h.i32(c.y); } for (r, a) in &b.storage { h.str(r); h.q(*a); } }
        for t in self.work_tasks.values() { h.u32(t.id); h.str(&t.kind); h.u32(t.colony_id); h.i32(t.sector_id); h.u32(t.building_id.unwrap_or(0)); h.i32(t.cell.x); h.i32(t.cell.y); h.q(t.work_done); h.q(t.work_required); h.str(&t.upgrade_to); }
        for s in self.squads.values() { h.u32(s.id); h.u32(s.owner); h.u32(s.sector_id); h.u32(s.leader_id); h.i32(s.cell.x); h.i32(s.cell.y); h.str(&s.order_kind); h.i32(s.order_cell.x); h.i32(s.order_cell.y); h.u32(s.target_unit_id); h.bool(s.in_combat); h.bool(s.auto_formed); for id in &s.member_ids { h.u32(*id); } }
        for d in self.duels.values() { h.u32(d.id); h.u32(d.sector_id); h.u32(d.owner_a); h.u32(d.owner_b); h.u32(d.squad_a); h.u32(d.squad_b); h.u32(d.round); h.u64(d.next_round_tick); h.u64(d.started_tick); for u in d.order_a.iter().chain(d.order_b.iter()) { h.u32(*u); } }
        for p in &self.player_ids { let techs = self.techs.get(p); h.u32(*p); if let Some(ts) = techs { for t in ts { h.str(t); } } if let Some(q) = self.research_queue.get(p) { for t in q { h.str(t); } } if let Some(r) = self.research.get(p) { for (k, v) in r { h.str(k); h.q(*v); } } if let Some(e) = self.explored.get(p) { for sid in e { h.u32(*sid); } } }
        for c in &self.command_queue { h.str(&c.kind); h.u32(c.player); h.u32(c.unit_ids.len() as u32); for u in &c.unit_ids { h.u32(*u); } h.u64(c.execute_tick.unwrap_or(0)); h.u64(c.seq); }
        h.finish()
    }

    pub fn sector_explored(&self, player: u32, sector_id: u32) -> bool {
        self.explored.get(&player).map(|e| e.contains(&sector_id)).unwrap_or(false)
            || self.planet.sector(sector_id).map(|s| s.cells.iter().any(|c| c.explored_by.contains(&player))).unwrap_or(false)
    }
}

pub fn skill_req_failed(req: &SkillReq, level: i32) -> bool { !req.skill.is_empty() && req.min_level > 0 && level < req.min_level }
