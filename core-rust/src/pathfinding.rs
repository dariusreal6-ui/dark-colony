//! Deterministic A* over a fine HEXAGONAL micro grid inside the macro hex world.
//!
//! Every macro hex contains a 3x3 axial block of 9 small hexes (`mx,my in 0..3`); the fine grid uses
//! the same six axial directions as the macro honeycomb. Units may walk through each other (transit
//! ignores unit occupancy), but a stopped unit's destination micro cell is chosen among unoccupied
//! cells so two idle/arriving units never settle in the same position.
use crate::world::*;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};

const DIRS6: [Cell; 6] = DIRS;

#[derive(Debug, Clone)]
pub struct PathOptions {
    pub ignore_occupancy: bool, pub allow_occupied_goal: bool, pub auto_adjacent_goal: bool,
    pub max_climb: i32, pub climb_cost_penalty: f64, pub diagonal: bool, pub occupancy_cost_penalty: f64,
}
impl Default for PathOptions {
    fn default() -> Self { Self { ignore_occupancy: false, allow_occupied_goal: false, auto_adjacent_goal: true, max_climb: 1, climb_cost_penalty: 0.5, diagonal: true, occupancy_cost_penalty: 1.0 } }
}
#[derive(Debug, Clone, Default)]
pub struct PathResult {
    pub found: bool,
    /// Micro cells to walk through, next step first (does not include the start micro cell).
    pub path: Vec<Cell>,
    pub cost: f64,
    /// Micro cell the path ends on (a free micro cell of the goal macro, or of its nearest free neighbour).
    pub resolved_goal: Cell,
    pub goal_adjusted: bool,
}

fn micro_bounds(sector: &Sector) -> (i32, i32, i32, i32) {
    // Axial q range of the 3x3 blocks covering all macro hexes of the sector.
    let w = sector.width; let h = sector.height; let qlo = -(((h - 1) - ((h - 1) & 1)) / 2);
    (qlo * MICRO - 1, (w - 1) * MICRO + 1, -1, (h - 1) * MICRO + 1)
}
pub fn micro_dims(sector: &Sector) -> (i32, i32) { let (qmin, qmax, rmin, rmax) = micro_bounds(sector); (qmax - qmin + 1, rmax - rmin + 1) }
pub fn micro_index(sector: &Sector, m: Cell) -> Option<usize> {
    let (qmin, qmax, rmin, rmax) = micro_bounds(sector); let (mw, _mh) = micro_dims(sector);
    if m.x < qmin || m.y < rmin || m.x > qmax || m.y > rmax { None } else { Some(((m.y - rmin) * mw + (m.x - qmin)) as usize) }
}
fn micro_from_index(sector: &Sector, idx: usize) -> Cell { let (qmin, _qmax, rmin, _rmax) = micro_bounds(sector); let (mw, _mh) = micro_dims(sector); Cell::new(qmin + (idx as i32 % mw), rmin + (idx as i32 / mw)) }
pub fn empty_occupancy(sector: &Sector) -> Vec<bool> { let (mw, mh) = micro_dims(sector); vec![false; (mw * mh) as usize] }
pub fn occupancy_index(sector: &Sector, m: Cell) -> Option<usize> { micro_index(sector, m) }

/// Occupancy mask of every non-dead unit except `ignore_unit` (the moving unit does not block itself).
pub fn build_occupancy(world: &WorldState, ignore_unit: u32) -> Vec<bool> {
    let Some(sector) = world.planet.world_sector() else { return Vec::new(); };
    let mut occ = empty_occupancy(sector);
    for u in world.units.values() {
        if u.id == ignore_unit || u.is_dead() { continue; }
        let m = unit_micro(u);
        if let Some(i) = micro_index(sector, m) { occ[i] = true; }
    }
    occ
}

fn micro_enterable(sector: &Sector, m: Cell) -> bool {
    let mc = macro_of_micro(m);
    let Some(c) = sector.cell(mc.x, mc.y) else { return false; };
    c.passable && c.occupant_kind != "building"
}
fn macro_height(sector: &Sector, m: Cell) -> i32 {
    let mc = macro_of_micro(m);
    sector.cell(mc.x, mc.y).map(|c| c.height).unwrap_or(0)
}
fn is_occ(occupied: &[bool], idx: usize) -> bool { occupied.get(idx).copied().unwrap_or(false) }

/// Free micro cells inside `goal` macro ordered by distance from `from` (nearest first, centre preferred).
fn micro_candidates(sector: &Sector, occupied: &[bool], from: Cell, goal: Cell, opts: &PathOptions) -> Vec<Cell> {
    if !in_bounds(goal, sector.width, sector.height) { return Vec::new(); }
    let mut v: Vec<Cell> = Vec::new();
    for my in 0..MICRO { for mx in 0..MICRO {
        let m = micro_of(goal, mx, my);
        let Some(idx) = micro_index(sector, m) else { continue; };
        if !micro_enterable(sector, m) { continue; }
        if !opts.ignore_occupancy && is_occ(occupied, idx) { continue; }
        v.push(m);
    } }
    v.sort_by_key(|m| { let (mx, my) = micro_in_macro(*m); (from.chebyshev(*m), (mx - 1).abs() + (my - 1).abs(), my, mx) });
    v
}

/// Resolve the macro goal to an actual free micro cell. If the goal macro is fully blocked (all
/// micro cells occupied, building, water, cliff) the nearest reachable macro neighbour is used
/// (breadth-first over macro cells) when `auto_adjacent_goal` is set.
fn resolve_goal(sector: &Sector, occupied: &[bool], from: Cell, goal_macro: Cell, opts: &PathOptions) -> Option<(Cell, bool)> {
    if !in_bounds(goal_macro, sector.width, sector.height) { return None; }
    let direct = micro_candidates(sector, occupied, from, goal_macro, opts);
    if let Some(&c) = direct.first() { return Some((c, false)); }
    if !opts.auto_adjacent_goal { return None; }
    let mut seen = vec![false; (sector.width * sector.height) as usize];
    let mut q = VecDeque::new(); seen[(goal_macro.y * sector.width + goal_macro.x) as usize] = true; q.push_back(goal_macro);
    while let Some(cur) = q.pop_front() {
        for d in DIRS6 {
            let nb = (cur.offset_to_axial() + d).axial_to_offset();
            if !in_bounds(nb, sector.width, sector.height) { continue; }
            let ni = (nb.y * sector.width + nb.x) as usize;
            if seen[ni] { continue; }
            seen[ni] = true;
            if let Some(&c) = micro_candidates(sector, occupied, from, nb, opts).first() { return Some((c, true)); }
            q.push_back(nb);
        }
    }
    None
}

/// A* on the micro grid from `start` (a micro cell) to the macro goal `goal_macro`.
pub fn find_path_result(sector: &Sector, occupied: &[bool], start: Cell, goal_macro: Cell, opts: &PathOptions) -> PathResult {
    let (mw, mh) = micro_dims(sector);
    if micro_index(sector, start).is_none() { return PathResult::default(); }
    let _ = (mw, mh);
    if !micro_enterable(sector, start) { return PathResult::default(); }
    // Goal selection always respects occupancy so a unit never stops on an occupied micro cell;
    // transit A* may ignore unit occupancy (walking through other units) when the caller asks for it.
    let mut goal_opts = opts.clone(); goal_opts.ignore_occupancy = false;
    let Some((goal_micro, adjusted)) = resolve_goal(sector, occupied, start, goal_macro, &goal_opts) else {
        return PathResult { resolved_goal: micro_of(goal_macro, 1, 1), ..Default::default() };
    };
    if goal_micro == start { return PathResult { found: true, path: Vec::new(), cost: 0.0, resolved_goal: goal_micro, goal_adjusted: adjusted }; }
    match astar(sector, occupied, start, goal_micro, opts) {
        Some((path, cost)) => PathResult { found: true, path, cost, resolved_goal: goal_micro, goal_adjusted: adjusted },
        None => PathResult { resolved_goal: goal_micro, ..Default::default() },
    }
}

pub fn find_path(sector: &Sector, occupied: &[bool], start: Cell, goal_macro: Cell, opts: &PathOptions) -> Vec<Cell> {
    let r = find_path_result(sector, occupied, start, goal_macro, opts); if r.found { r.path } else { Vec::new() }
}

#[derive(Copy, Clone)]
struct Open { f: f64, idx: usize }
impl PartialEq for Open { fn eq(&self, other: &Self) -> bool { self.f == other.f && self.idx == other.idx } }
impl Eq for Open {}
impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        // reversed f: BinaryHeap is a max-heap, we want the smallest f first; tie-break by smaller index.
        other.f.partial_cmp(&self.f).unwrap_or(Ordering::Equal).then_with(|| other.idx.cmp(&self.idx))
    }
}
impl PartialOrd for Open { fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) } }

fn heuristic(a: Cell, b: Cell, diagonal: bool) -> f64 {
    let _ = diagonal; let dq = (a.x - b.x).abs(); let dr = (a.y - b.y).abs();
    ((dq + dr + (dq + dr).abs()) / 2) as f64
}

fn astar(sector: &Sector, occupied: &[bool], start: Cell, goal: Cell, opts: &PathOptions) -> Option<(Vec<Cell>, f64)> {
    let (mw, mh) = micro_dims(sector); let n = (mw * mh) as usize;
    let si = micro_index(sector, start)?; let gi = micro_index(sector, goal)?;
    let mut g = vec![f64::INFINITY; n]; let mut came = vec![u32::MAX; n]; let mut closed = vec![false; n];
    let mut open: BinaryHeap<Open> = BinaryHeap::new();
    g[si] = 0.0; open.push(Open { f: heuristic(start, goal, opts.diagonal), idx: si });
    let dirs: &[Cell] = &DIRS6;
    let _ = opts.occupancy_cost_penalty; // occupied micro cells are hard-blocked; kept for API compatibility
    while let Some(Open { idx: cur, .. }) = open.pop() {
        if closed[cur] { continue; }
        if cur == gi { break; }
        closed[cur] = true;
        let cp = micro_from_index(sector, cur);
        let ch = macro_height(sector, cp);
        for d in dirs {
            let np = cp + *d;
            let Some(ni) = micro_index(sector, np) else { continue; };
            if closed[ni] { continue; }
            if !micro_enterable(sector, np) { continue; }
            if !opts.ignore_occupancy && is_occ(occupied, ni) { continue; }
            let nh = macro_height(sector, np);
            let dh = (nh - ch).abs();
            if dh > opts.max_climb { continue; }
            let step = 1.0 + dh as f64 * opts.climb_cost_penalty;
            let ng = g[cur] + step;
            if ng + 1e-12 < g[ni] {
                g[ni] = ng; came[ni] = cur as u32; closed[ni] = false;
                open.push(Open { f: ng + heuristic(np, goal, opts.diagonal), idx: ni });
            }
        }
    }
    if !g[gi].is_finite() { return None; }
    let mut path = Vec::new(); let mut at = gi;
    while at != si && at != u32::MAX as usize { let p = micro_from_index(sector, at); path.push(p); at = came[at] as usize; }
    if at != si { return None; }
    path.reverse(); Some((path, g[gi]))
}

/// All micro cells reachable from `start` under the given options (row-major deterministic order).
pub fn reachable_cells(sector: &Sector, occupied: &[bool], start: Cell, opts: &PathOptions) -> Vec<Cell> {
    let (mw, mh) = micro_dims(sector);
    if micro_index(sector, start).is_none() || !micro_enterable(sector, start) { return Vec::new(); }
    let Some(si) = micro_index(sector, start) else { return Vec::new(); };
    let n = (mw * mh) as usize; let mut seen = vec![false; n]; let mut q = VecDeque::new();
    seen[si] = true; q.push_back(start);
    while let Some(cur) = q.pop_front() {
        let ch = macro_height(sector, cur);
        for d in DIRS6 {
            let np = cur + d;
            let Some(ni) = micro_index(sector, np) else { continue; }; if seen[ni] { continue; }
            if !micro_enterable(sector, np) { continue; }
            if !opts.ignore_occupancy && is_occ(occupied, ni) { continue; }
            let dh = (macro_height(sector, np) - ch).abs(); if dh > opts.max_climb { continue; }
            seen[ni] = true; q.push_back(np);
        }
    }
    let mut out = Vec::new();
    for idx in 0..n { if seen[idx] { out.push(micro_from_index(sector, idx)); } }
    out
}

/// Convenience for callers that only need the resolved macro cell of a movement target.
pub fn resolved_macro(res: &PathResult) -> Cell { macro_of_micro(res.resolved_goal) }

/// Hex distance helper used by macro-level adjacency fallback tests.
pub fn macro_adjacent(a: Cell, b: Cell) -> bool { a.chebyshev(b) == 1 && DIRS6.iter().any(|d| a + *d == b) }
