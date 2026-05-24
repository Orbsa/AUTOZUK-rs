use crate::constants::*;
use crate::region::Region;

// ─── Incoming projectile ───
#[derive(Debug, Clone)]
pub struct IncomingProjectile {
    pub delay: i32,
    pub damage: i32,
    pub mob_type: String,
    pub mob_id: i32,
    pub style: String,
    pub fire_tick: i32,
}

// ─── Mob instance ───
#[derive(Debug, Clone)]
pub struct Mob {
    pub id: i32,
    pub mob_type: String,
    pub letter: char,
    pub x: i32,
    pub y: i32,
    pub size: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub atk_speed: i32,
    pub range: i32,
    pub style: String,
    pub color: String,
    pub attack_delay: i32,
    pub stunned: i32,
    pub frozen: i32,
    pub dead: bool,
    pub dying: i32,
    pub dying_start_tick: i32,
    pub corpse_removal_tick: Option<i32>,
    pub pending_removal_tick: Option<i32>,
    pub revived_once: bool,
    pub has_los: bool,
    pub had_los: bool,
    pub is_blob: bool,
    pub blob_scan_prayer: Option<String>,
    pub current_style: Option<String>,
    pub has_dig: bool,
    pub dig_timer: i32,
    pub dig_location: Option<(i32, i32)>,
    pub has_flicker: bool,
    pub flickering: bool,
    pub incoming_projectiles: Vec<IncomingProjectile>,
    pub no_los_ticks: i32,
    pub inf_num: i32,
    pub parent_blob_id: Option<i32>,
    pub aggro_target: Option<String>,
}

// ─── Player instance ───
#[derive(Debug, Clone)]
pub struct Player {
    pub x: i32,
    pub y: i32,
    pub size: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub aggro: Option<usize>, // index into mobs vec, or None
    pub attack_delay: i32,
    pub range: i32,
    pub atk_speed: i32,
    pub incoming_projectiles: Vec<IncomingProjectile>,
    pub auto_retaliate: bool,
    pub last_hit: bool,
    pub recoil_queue: Vec<RecoilEntry>,
    pub echo_boots_cooldown: i32,
    pub last_barrage_target: Option<(i32, i32, i32)>, // (x, y, tick)
    pub last_attacker: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct RecoilEntry {
    pub tick: i32,
    pub mob_id: i32,
    pub damage: i32,
    pub source: String, // "ring" or "echo"
}

// ─── Tick event (Phase 1) ───
#[derive(Debug, Clone)]
pub struct TickEvent {
    pub tick: i32,
    pub mob_type: String,
    pub detail: String,
    pub mob_id: i32,
    pub is_hit: bool,
    pub is_scan: bool,
    pub is_attack: bool,
    pub is_player_attack: bool,
    pub is_resurrect: bool,
    pub hit_tick: i32,
    pub style: String,
}

// ─── Tick hit (for tick grid) ───
#[derive(Debug, Clone)]
pub struct TickHit {
    pub mob_id: i32,
    pub mob_type: String,
    pub color: String,
    pub letter: char,
    pub style: String,
    pub is_scan: bool,
}

// ─── Grid mob column ───
#[derive(Debug, Clone)]
pub struct GridMobColumn {
    pub id: i32,
    pub letter: char,
    pub color: String,
    pub mob_type: String,
}

// ─── Phase 1 Simulation state ───
#[derive(Debug, Clone)]
pub struct SimState {
    pub region: Region,
    pub mobs: Vec<Mob>,
    pub player: Player,
    pub tick: i32,
    pub dead_mobs: Vec<Mob>,
    pub mob_id_counter: i32,
    pub delayed_bloblet_spawns: Vec<DelayedBlobletSpawn>,
    pub tick_events: Vec<TickEvent>,
    pub tick_hits: std::collections::HashMap<i32, Vec<TickHit>>,
    pub grid_mob_columns: Vec<GridMobColumn>,
}

#[derive(Debug, Clone)]
pub struct DelayedBlobletSpawn {
    pub tick: i32,
    pub blob: Mob,
}

// ─── Phase 2: Attack record (headless) ───
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AttackRecord {
    pub tick: i32,
    #[serde(default)]
    pub is_player_attack: bool,
    #[serde(default)]
    pub player_dmg: i32,
    #[serde(default)]
    pub target_mob_id: i32,
    #[serde(default)]
    pub target_mob_type: String,
    #[serde(default)]
    pub hit_tick: i32,
    #[serde(default)]
    pub is_revive: bool,
    #[serde(default)]
    pub revive_hp: i32,
    #[serde(default)]
    pub mob_id: i32,
    #[serde(default)]
    pub mob_type: String,
    #[serde(default)]
    pub is_scan: bool,
    #[serde(default)]
    pub scan_tick: i32,
    #[serde(default)]
    pub acc_roll: f64,
    #[serde(default)]
    pub dmg_roll: f64,
    pub style: Option<String>,
    #[serde(default)]
    pub dist_at_fire: i32,
    pub acc: f64,
    pub max_hit: i32,
}

// ─── Headless simulation state ───
#[derive(Debug, Clone)]
pub struct HeadlessState {
    pub region: Region,
    pub mobs: Vec<Mob>,
    pub player: Player,
    pub tick: i32,
    pub dead_mobs: Vec<Mob>,
    pub id_counter: i32,
    pub delayed_bloblet_spawns: Vec<DelayedBlobletSpawn>,
    pub loadout: Loadout,
    pub attacks: Vec<AttackRecord>,
    pub mob_types: std::collections::HashSet<String>,
    pub mob_init_hp: std::collections::HashMap<i32, (i32, String)>, // mob_id -> (hp, type)
    pub mob_map: std::collections::HashMap<i32, Mob>,
}

// ─── Simulation result ───
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SimResult {
    pub attacks: Vec<AttackRecord>,
    pub completed_tick: i32,
    pub status: String, // "complete", "trapped", "invalid", "timeout"
    #[serde(skip)]
    pub mobs: Vec<Mob>,
    pub mob_init_hp: std::collections::HashMap<i32, (i32, String)>,
}

// ─── AUTOZUK tile result ───
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TileResult {
    pub avg_damage: f64,
    pub damages: Vec<f64>,
    pub completion_ticks: Vec<i32>,
    pub over50_pct: f64,
    pub avg_ticks: f64,
    pub avg_time: String,
    pub prayer: Vec<String>,
    pub invalid_pct: f64,
    pub total_sims: i32,
    pub death_pct: f64,
    pub marked_dead: bool,
}

// ─── Helper: create a mob ───
pub fn create_mob(mob_type: &str, x: i32, y: i32, id: i32) -> Option<Mob> {
    get_mob_def(mob_type).map(|d| Mob {
        id, mob_type: mob_type.to_string(), letter: d.letter,
        x, y, size: d.size, hp: d.hp, max_hp: d.hp,
        atk_speed: d.atk_speed, range: d.range, style: d.style.to_string(),
        color: d.color.to_string(),
        attack_delay: 0, stunned: 0, frozen: 0,
        dead: false, dying: -1, dying_start_tick: -1,
        corpse_removal_tick: None, pending_removal_tick: None,
        revived_once: false, has_los: false, had_los: false,
        is_blob: d.is_blob, blob_scan_prayer: None, current_style: None,
        has_dig: d.has_dig, dig_timer: 0, dig_location: None,
        has_flicker: d.has_flicker, flickering: false,
        incoming_projectiles: Vec::new(), no_los_ticks: 0,
        inf_num: 0, parent_blob_id: None,
        aggro_target: Some("player".to_string()),
    })
}

/// Create a headless mob (same struct, different calling convention)
pub fn hl_create_mob(mob_type: &str, x: i32, y: i32, id: i32) -> Option<Mob> {
    create_mob(mob_type, x, y, id)
}

/// Create a player
pub fn create_player(x: i32, y: i32, loadout: &Loadout) -> Player {
    Player {
        x, y, size: 1, hp: 99, max_hp: 99,
        aggro: None, attack_delay: 0,
        range: loadout.range, atk_speed: loadout.atk_speed,
        incoming_projectiles: Vec::new(), auto_retaliate: true,
        last_hit: true, recoil_queue: Vec::new(),
        echo_boots_cooldown: 0,
        last_barrage_target: None, last_attacker: None,
    }
}

/// Find a respawn location
pub fn find_respawn_location(size: i32, region: &Region, mobs: &[Mob]) -> (i32, i32) {
    for x in 16..23 {
        for y in 11..24 {
            if collides_with_mobs(x, y, size, mobs, None, false).is_none()
                && !crate::geometry::collides_with_entities(x, y, size, &region.entities)
            {
                return (x, y);
            }
        }
    }
    (11, 9)
}

/// Check collision with mobs
pub fn collides_with_mobs(x: i32, y: i32, s: i32, mobs: &[Mob], exclude: Option<i32>, skip_nibblers: bool) -> Option<&Mob> {
    for m in mobs {
        if m.dead { continue; }
        if let Some(ex) = exclude {
            if m.id == ex { continue; }
            if let Some(pbid) = m.parent_blob_id {
                if Some(pbid) == exclude && m.dying > 0 { continue; }
            }
        }
        if skip_nibblers && m.mob_type == "nibbler" { continue; }
        if crate::geometry::collision_math(x, y, s, m.x, m.y, m.size) {
            return Some(m);
        }
    }
    None
}

/// Check if player is under a mob
pub fn is_under_mob(mob: &Mob, px: i32, py: i32) -> bool {
    crate::geometry::collision_math(mob.x, mob.y, mob.size, px, py, 1)
}
