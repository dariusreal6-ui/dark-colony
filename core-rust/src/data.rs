//! Typed access to every balance file in `data/*.json`.
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SkillReq {
    #[serde(default)]
    pub skill: String,
    #[serde(default)]
    pub min_level: i32,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Modifiers {
    #[serde(default)]
    pub damage: f64,
    #[serde(default)]
    pub armor: f64,
    #[serde(default)]
    pub work_speed: f64,
    #[serde(default = "one")]
    pub woodcut_mult: f64,
}

fn one() -> f64 { 1.0 }

#[derive(Debug, Clone, Deserialize)]
pub struct BiomeDef {
    #[serde(default)]
    pub title: String,
    #[serde(default = "one")]
    pub weight: f64,
    #[serde(default)]
    pub threat: f64,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub deposit_types: Vec<String>,
    #[serde(default)]
    pub surface_stones: bool,
    #[serde(default)]
    pub resource_multiplier: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct BuildingDef {
    pub title: String,
    pub footprint: i32,
    pub description: String,
    pub cost: BTreeMap<String, f64>,
    pub work: f64,
    pub radius: i32,
    pub provides: BTreeMap<String, f64>,
    pub requires_tech: String,
    pub requires: SkillReq,
    pub work_requires: SkillReq,
    pub default_recipe: String,
    pub worker_slots: i32,
    pub storage_slots: i32,
    pub buildable: bool,
    pub upgrade_to: String,
    pub is_city_center: bool,
    pub research_rate: f64,
}
impl Default for BuildingDef {
    fn default() -> Self {
        Self { title: String::new(), footprint: 1, description: String::new(), cost: BTreeMap::new(), work: 0.0,
            radius: 4, provides: BTreeMap::new(), requires_tech: String::new(), requires: SkillReq::default(),
            work_requires: SkillReq::default(), default_recipe: String::new(), worker_slots: 1, storage_slots: 1,
            buildable: true, upgrade_to: String::new(), is_city_center: false, research_rate: 0.0 }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ScrapDef { #[serde(default)] pub base: f64, #[serde(default)] pub per_level: f64, #[serde(default)] pub min: f64 }
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BillDef { #[serde(default)] pub max_stock: f64 }

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct RecipeDef {
    pub title: String,
    pub building: String,
    pub input: BTreeMap<String, f64>,
    pub output: BTreeMap<String, f64>,
    pub time: f64,
    pub requires: SkillReq,
    pub requires_tech: String,
    pub bill: BillDef,
    pub scrap: ScrapDef,
    pub quality_per_level: f64,
    pub max_quality: f64,
    pub description: String,
}
impl Default for RecipeDef {
    fn default() -> Self {
        Self { title: String::new(), building: String::new(), input: BTreeMap::new(), output: BTreeMap::new(),
            time: 1.0, requires: SkillReq::default(), requires_tech: String::new(), bill: BillDef::default(),
            scrap: ScrapDef::default(), quality_per_level: 0.0, max_quality: 1.0, description: String::new() }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ResourceDef {
    pub title: String,
    pub kind: String,
    pub p_base: f64,
    pub regen_amount: f64,
    pub cell_max: f64,
    pub terrain: Vec<String>,
    pub density: f64,
    pub spawn_chance: f64,
    pub requires_tech: String,
    pub requires: SkillReq,
    pub gather_target: f64,
    pub gather_stickiness: f64,
    pub food_value: f64,
    pub joy_bonus: f64,
    pub color: String,
}
impl Default for ResourceDef {
    fn default() -> Self {
        Self { title: String::new(), kind: "produced".into(), p_base: 0.0, regen_amount: 0.0, cell_max: 0.0,
            terrain: Vec::new(), density: 0.0, spawn_chance: 0.0, requires_tech: String::new(),
            requires: SkillReq::default(), gather_target: 0.0, gather_stickiness: 0.0, food_value: 1.0,
            joy_bonus: 0.0, color: String::new() }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SkillDef {
    pub title: String,
    pub rate_per_level: f64,
    pub xp_base: f64,
    pub xp_growth: f64,
    pub max_level: i32,
}
impl Default for SkillDef {
    fn default() -> Self {
        Self { title: String::new(), rate_per_level: 0.4, xp_base: 100.0, xp_growth: 1.6, max_level: 10 }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ItemDef {
    pub title: String,
    pub slot: String,
    pub auto_equip: bool,
    pub modifiers: Modifiers,
    pub damage_skill: String,
    pub damage_type: String,
    pub resistances: BTreeMap<String, f64>,
    pub requires: SkillReq,
}
impl Default for ItemDef {
    fn default() -> Self {
        Self { title: String::new(), slot: String::new(), auto_equip: false, modifiers: Modifiers { damage: 0.0, armor: 0.0, work_speed: 0.0, woodcut_mult: 1.0 },
            damage_skill: "melee".into(), damage_type: "blunt".into(), resistances: BTreeMap::new(), requires: SkillReq::default() }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct TechDef {
    pub title: String,
    pub level: i32,
    pub cost: BTreeMap<String, f64>,
    pub time: f64,
    pub requires: Vec<String>,
    pub unlocks: Vec<String>,
    pub effects: BTreeMap<String, f64>,
    pub description: String,
}
impl Default for TechDef {
    fn default() -> Self {
        Self { title: String::new(), level: 0, cost: BTreeMap::new(), time: 1.0, requires: Vec::new(), unlocks: Vec::new(), effects: BTreeMap::new(), description: String::new() }
    }
}

#[derive(Debug, Clone)]
pub struct GameData {
    pub config: Value,
    pub biomes: BTreeMap<String, BiomeDef>,
    pub buildings: BTreeMap<String, BuildingDef>,
    pub recipes: BTreeMap<String, RecipeDef>,
    pub resources: BTreeMap<String, ResourceDef>,
    pub skills: BTreeMap<String, SkillDef>,
    pub items: BTreeMap<String, ItemDef>,
    pub techs: BTreeMap<String, TechDef>,
    pub needs: Value,
    pub schedule: Value,
    pub factions: Value,
    pub colony: Value,
    pub calendar: Value,
    pub terrain: BTreeMap<String, Value>,
    pub wildlife: Value,
    pub work_priorities: Value,
    pub settlement_actions: Value,
    pub combat: Value,
    pub colonists: BTreeMap<String, Value>,
    pub colonist_origins: Value,
    pub names: Value,
    pub visual: Value,
}

fn read_value(dir: &Path, name: &str) -> Result<Value, String> {
    let path = dir.join(name);
    let raw = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let raw = raw.trim_start_matches('\u{feff}');
    serde_json::from_str(raw).map_err(|e| format!("{}: {e}", path.display()))
}

fn parse_map<T: for<'de> Deserialize<'de>>(dir: &Path, name: &str) -> Result<BTreeMap<String, T>, String> {
    let value = read_value(dir, name)?;
    serde_json::from_value(value).map_err(|e| format!("{name}: {e}"))
}

impl GameData {
    /// Loads and validates all 22 data files. Unknown extra fields are preserved in raw Values.
    pub fn load(dir: impl AsRef<Path>) -> Result<Self, String> {
        let dir = dir.as_ref();
        let mut data = Self {
            config: read_value(dir, "config.json")?,
            biomes: parse_map(dir, "biomes.json")?,
            buildings: parse_map(dir, "buildings.json")?,
            recipes: parse_map(dir, "recipes.json")?,
            resources: parse_map(dir, "resources.json")?,
            skills: parse_map(dir, "skills.json")?,
            items: parse_map(dir, "items.json")?,
            techs: {
                let tree = read_value(dir, "tech_tree.json")?;
                let techs = tree.get("techs").cloned().ok_or_else(|| "tech_tree.json: missing techs".to_string())?;
                serde_json::from_value(techs).map_err(|e| format!("tech_tree.json: {e}"))?
            },
            needs: read_value(dir, "needs.json")?,
            schedule: read_value(dir, "schedule.json")?,
            factions: read_value(dir, "factions.json")?,
            colony: read_value(dir, "colony.json")?,
            calendar: read_value(dir, "calendar.json")?,
            terrain: parse_map(dir, "terrain.json")?,
            wildlife: read_value(dir, "wildlife.json")?,
            work_priorities: read_value(dir, "work_priorities.json")?,
            settlement_actions: read_value(dir, "settlement_actions.json")?,
            combat: read_value(dir, "combat.json")?,
            colonists: parse_map(dir, "colonists.json")?,
            colonist_origins: read_value(dir, "colonist_origins.json")?,
            names: read_value(dir, "names.json")?,
            visual: read_value(dir, "visual.json")?,
        };
        // One common build rule for every defined building: a normal building is directly buildable;
        // only an upgrade target (referenced by another building's `upgrade_to`) is upgrade-only.
        // This derives eligibility from the upgrade graph instead of per-building flags, so new data
        // entries automatically get the same rules.
        let upgrade_targets: std::collections::BTreeSet<String> = data.buildings.values()
            .filter(|b| !b.upgrade_to.is_empty()).map(|b| b.upgrade_to.clone()).collect();
        for (id, b) in data.buildings.iter_mut() { b.buildable = !upgrade_targets.contains(id); }
        // Force parsing of the remaining balance containers too.
        let _ = read_value(dir, "items.json")?;
        let _ = read_value(dir, "colonist_origins.json")?;
        let _ = read_value(dir, "names.json")?;
        let _ = read_value(dir, "visual.json")?;
        data.validate()?;
        Ok(data)
    }

    pub fn validate(&self) -> Result<(), String> {
        let mut errors = Vec::new();
        if self.buildings.len() != 17 { errors.push(format!("buildings.json: expected 17, got {}", self.buildings.len())); }
        if self.recipes.len() != 43 { errors.push(format!("recipes.json: expected 43, got {}", self.recipes.len())); }
        if self.biomes.len() != 9 { errors.push(format!("biomes.json: expected 9, got {}", self.biomes.len())); }
        for (id, b) in &self.buildings {
            if !(1..=6).contains(&b.footprint) { errors.push(format!("building {id}: footprint out of 1..6")); }
        }
        for (id, r) in &self.recipes {
            if !self.buildings.contains_key(&r.building) { errors.push(format!("recipe {id}: unknown building {}", r.building)); }
            if r.time <= 0.0 { errors.push(format!("recipe {id}: non-positive time")); }
        }
        for (id, r) in &self.resources {
            if !r.terrain.is_empty() && r.terrain.iter().any(|t| !self.terrain.contains_key(t)) { errors.push(format!("resource {id}: unknown terrain")); }
        }
        for (id, t) in &self.techs {
            for dep in &t.requires { if !self.techs.contains_key(dep) { errors.push(format!("tech {id}: unknown dependency {dep}")); } }
        }
        for (id, b) in &self.buildings {
            for rid in b.cost.keys() { if !self.resources.contains_key(rid) { errors.push(format!("building {id}: unknown cost {rid}")); } }
        }
        for (id, r) in &self.recipes {
            for rid in r.input.keys().chain(r.output.keys()) { if !self.resources.contains_key(rid) { errors.push(format!("recipe {id}: unknown resource {rid}")); } }
        }
        if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
    }

    fn cfg_u64(&self, path: &str, default: u64) -> u64 {
        let mut v = &self.config;
        for key in path.split('.') { match v.get(key) { Some(x) => v = x, None => return default } }
        v.as_u64().or_else(|| v.as_i64().map(|x| x.max(0) as u64)).or_else(|| v.as_f64().map(|x| x.max(0.0) as u64)).unwrap_or(default)
    }
    fn cfg_f64(&self, path: &str, default: f64) -> f64 {
        let mut v = &self.config;
        for key in path.split('.') { match v.get(key) { Some(x) => v = x, None => return default } }
        v.as_f64().unwrap_or(default)
    }
    pub fn default_seed(&self) -> u64 { self.cfg_u64("seed", 20261225) }
    /// Single-world dimensions in macro hexes (160x120 by default).
    pub fn world_width(&self) -> usize { self.cfg_u64("world.width", 160).clamp(8, 512) as usize }
    pub fn world_height(&self) -> usize { self.cfg_u64("world.height", 120).clamp(8, 512) as usize }
    /// Number of nominal provinces (clamped to the 24..30 design range).
    pub fn province_count(&self) -> usize { self.cfg_u64("world.provinces", 27).clamp(24, 30) as usize }
    /// Legacy aliases kept for the single-world era: one sector == the whole world.
    pub fn sector_count(&self) -> usize { 1 }
    pub fn sector_width(&self) -> usize { self.world_width() }
    pub fn sector_height(&self) -> usize { self.world_height() }
    pub fn tick_rate(&self) -> f64 { self.cfg_f64("tick.rate", 10.0).max(0.1) }
    pub fn ticks_per_day(&self) -> u64 { self.cfg_u64("ticks_per_day", 4800).max(24) }
    pub fn input_delay(&self) -> u64 { self.cfg_u64("input_delay", 2) }
    pub fn hash_interval(&self) -> u64 { self.cfg_u64("hash_interval", 10) }
    pub fn blocked_ticks(&self) -> i32 { self.cfg_u64("pathfinding.blocked_ticks", 3) as i32 }
    pub fn max_units_per_cell(&self) -> usize { self.cfg_u64("pathfinding.max_units_per_cell", 10).max(1) as usize }
    pub fn max_units_per_sector(&self) -> usize { self.cfg_u64("pathfinding.max_units_per_sector", 200).max(1) as usize }
    pub fn regen_cycle_ticks(&self) -> u64 { self.cfg_u64("resources.regen_cycle_ticks", 50).max(1) }
    pub fn unit_radius(&self) -> i32 { self.cfg_u64("visibility.unit_radius", 4) as i32 }
    pub fn colony_radius(&self) -> i32 { self.cfg_u64("visibility.colony_radius", 4) as i32 }
    pub fn building_radius(&self) -> i32 { self.cfg_u64("visibility.building_radius", 4) as i32 }
    pub fn generation_f(&self, key: &str, default: f64) -> f64 { self.cfg_f64(&format!("generation.{key}"), default) }
    pub fn start_colonists(&self) -> usize { self.cfg_u64("start.colonists", 3).max(1) as usize }
    pub fn start_stock(&self) -> BTreeMap<String, f64> {
        self.config.get("start").and_then(|v| v.get("stock")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
    }

    pub fn num(&self, section: &Value, path: &[&str], default: f64) -> f64 {
        let mut v = section;
        for key in path { match v.get(*key) { Some(x) => v = x, None => return default } }
        v.as_f64().unwrap_or(default)
    }
    pub fn needs_f(&self, key: &str, default: f64) -> f64 { self.num(&self.needs, &[key], default) }
    pub fn needs_num(&self, a: &str, b: &str, default: f64) -> f64 { self.num(&self.needs, &[a, b], default) }
    pub fn eat_sources(&self) -> Vec<String> {
        self.needs.get("eat").and_then(|v| v.get("source_order")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_else(|| vec!["food".into()])
    }
    pub fn colony_num(&self, a: &str, b: &str, default: f64) -> f64 { self.num(&self.colony, &[a, b], default) }
    pub fn colony_path_f(&self, path: &[&str], default: f64) -> f64 { self.num(&self.colony, path, default) }
    pub fn colony_cost(&self, path: &[&str]) -> BTreeMap<String, f64> {
        let mut v = &self.colony;
        for key in path { match v.get(*key) { Some(x) => v = x, None => return BTreeMap::new() } }
        serde_json::from_value(v.clone()).unwrap_or_default()
    }
    pub fn work_order(&self) -> Vec<String> {
        self.work_priorities.get("order").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
    }
    pub fn work_default(&self) -> i32 { self.num(&self.work_priorities, &["default"], 0.0) as i32 }
    pub fn quick_start(&self) -> Vec<Value> {
        self.work_priorities.get("quick_start").and_then(|v| v.as_array()).cloned().unwrap_or_default()
    }
    pub fn work_entry(&self, work_type: &str) -> Option<&Value> { self.work_priorities.get("works")?.get(work_type) }
    pub fn default_work_priorities(&self) -> BTreeMap<String, i32> {
        self.work_order().into_iter().map(|k| (k, self.work_default())).collect()
    }
    pub fn odd_job(&self, job: &str) -> Option<&Value> { self.needs.get("odd_jobs")?.get(job) }
    pub fn schedule_block_template(&self, day_kind: &str) -> Vec<String> {
        self.schedule.get("day_kinds").and_then(|v| v.get(day_kind)).and_then(|v| v.get("template")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_else(|| vec!["free".into(); 24])
    }
    pub fn default_schedule(&self) -> BTreeMap<String, Vec<String>> {
        let mut out = BTreeMap::new();
        out.insert("weekday".into(), self.schedule_block_template("weekday"));
        out.insert("weekend".into(), self.schedule_block_template("weekend"));
        out
    }
    pub fn weekend_weekday_index(&self) -> u64 {
        self.schedule.get("weekend_weekday_index").and_then(|v| v.as_u64()).unwrap_or(6)
    }
    pub fn days_per_week(&self) -> u64 { self.calendar.get("days_per_week").and_then(|v| v.as_u64()).unwrap_or(7).max(1) }
    pub fn calendar_f(&self, key: &str, default: f64) -> f64 { self.num(&self.calendar, &[key], default) }
    pub fn colonist_entry(&self, type_id: &str) -> Option<&Value> { self.colonists.get(type_id).or_else(|| self.colonists.get("settler")) }
    pub fn colonist_start_skills(&self, type_id: &str) -> BTreeMap<String, i32> {
        self.colonist_entry(type_id).and_then(|v| v.get("skills")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
    }
    pub fn colonist_consumption(&self, type_id: &str) -> f64 { self.colonist_entry(type_id).and_then(|v| v.get("consumption")).and_then(|v| v.as_f64()).unwrap_or(1.0) }
    pub fn colonist_carry_capacity(&self, type_id: &str) -> i32 { self.colonist_entry(type_id).and_then(|v| v.get("carry_capacity")).and_then(|v| v.as_i64()).unwrap_or(5) as i32 }
    pub fn names_for_gender(&self, gender: &str) -> Vec<String> {
        self.names.get(gender).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
    }
    pub fn colonist_genders(&self, type_id: &str) -> Vec<String> {
        self.colonist_entry(type_id).and_then(|v| v.get("genders")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_else(|| vec!["female".into(), "male".into()])
    }
    pub fn colonist_profiles(&self, type_id: &str) -> Vec<Value> {
        self.colonist_entry(type_id).and_then(|v| v.get("profiles")).and_then(|v| v.as_array()).cloned().unwrap_or_default()
    }
    pub fn colonist_age_range(&self, type_id: &str) -> (i32, i32) {
        let arr = self.colonist_entry(type_id).and_then(|v| v.get("age_range")).and_then(|v| v.as_array());
        match arr { Some(a) if a.len() >= 2 => (a[0].as_i64().unwrap_or(18) as i32, a[1].as_i64().unwrap_or(40) as i32), _ => (18, 40) }
    }
    pub fn faction_exists(&self, id: &str) -> bool { self.factions.get("factions").and_then(|v| v.get(id)).is_some() }
    pub fn faction_bonus(&self, faction: &str, key: &str) -> f64 {
        self.factions.get("factions").and_then(|v| v.get(faction)).and_then(|v| v.get("bonus")).and_then(|v| v.get("modifiers")).and_then(|v| v.get(key)).and_then(|v| v.as_f64()).unwrap_or(1.0)
    }
    pub fn recipe_skill<'a>(&self, r: &'a RecipeDef) -> &'a str { &r.requires.skill }
    pub fn skill_rate(&self, id: &str) -> f64 { self.skills.get(id).map(|s| s.rate_per_level).unwrap_or(0.4) }
    pub fn requirement_failed(&self, req: &SkillReq, level: i32) -> bool {
        !req.skill.is_empty() && req.min_level > 0 && level < req.min_level
    }
}
