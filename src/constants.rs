use serde::{Deserialize, Serialize};

// ─── Arena dimensions ───
pub const ARENA_X_MIN: i32 = 1;
pub const ARENA_X_MAX: i32 = 29;
pub const ARENA_Y_MIN: i32 = 1;
pub const ARENA_Y_MAX: i32 = 30;
pub const ARENA_W: i32 = ARENA_X_MAX - ARENA_X_MIN + 1;
pub const ARENA_H: i32 = ARENA_Y_MAX - ARENA_Y_MIN + 1;
pub const BLOCKED_GRID_SIZE: usize = 4096; // 64×64

// ─── Spawn locations (game coords, 1-indexed) ───
pub const SPAWN_LOCATIONS: [(i32, i32); 9] = [
    (2, 6), (23, 6), (4, 12), (24, 13), (17, 18),
    (6, 24), (24, 26), (2, 29), (16, 29),
];

// ─── Pillar locations ───
pub const PILLAR_LOCS: [(&str, i32, i32, i32); 3] = [
    ("S", 11, 24, 3),
    ("W", 1, 10, 3),
    ("N", 18, 8, 3),
];

// ─── BFS directions: cardinal first, then diagonals ───
pub const BFS_DIRS: [(i32, i32); 8] = [
    (-1, 0), (1, 0), (0, 1), (0, -1),
    (-1, 1), (1, 1), (-1, -1), (1, -1),
];

// ─── Death animation ticks ───
pub const DEATH_ANIM_TICKS: i32 = 3;

// ─── Player defaults ───
pub const PLAYER_ATK_SPEED: i32 = 5;
pub const PLAYER_RANGE: i32 = 6;
pub const PLAYER_DAMAGE: i32 = 10;

// ─── Mob type priority for sorting ───
pub const MOB_TYPE_PRIORITY: &[(&str, usize)] = &[
    ("mager", 0),
    ("ranger", 1),
    ("meleer", 2),
    ("blob", 3),
    ("bat", 4),
    ("nibbler", 5),
    ("bloblet_mage", 6),
    ("bloblet_range", 7),
    ("bloblet_melee", 8),
];

// ─── Mob definitions ───
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobDef {
    pub letter: char,
    pub size: i32,
    pub hp: i32,
    pub atk_speed: i32,
    pub range: i32,
    pub style: &'static str,
    pub color: &'static str,
    pub has_flicker: bool,
    pub has_dig: bool,
    pub is_blob: bool,
}

// Use phf or lazy_static for a const map? For WASM, we'll use a fn.
pub fn mob_defs() -> Vec<(&'static str, MobDef)> {
    vec![
        ("mager", MobDef { letter: 'M', size: 4, hp: 220, atk_speed: 4, range: 15, style: "magic", color: "#4F86E8", has_flicker: true, has_dig: false, is_blob: false }),
        ("ranger", MobDef { letter: 'R', size: 3, hp: 125, atk_speed: 4, range: 15, style: "range", color: "#43A85B", has_flicker: false, has_dig: false, is_blob: false }),
        ("meleer", MobDef { letter: 'X', size: 4, hp: 75, atk_speed: 4, range: 1, style: "melee", color: "#3E434B", has_flicker: false, has_dig: true, is_blob: false }),
        ("blob", MobDef { letter: 'B', size: 3, hp: 40, atk_speed: 3, range: 15, style: "blob", color: "#D9C24A", has_flicker: false, has_dig: false, is_blob: true }),
        ("bat", MobDef { letter: 'Y', size: 2, hp: 25, atk_speed: 3, range: 4, style: "range", color: "#B3FAB6", has_flicker: false, has_dig: false, is_blob: false }),
        ("nibbler", MobDef { letter: 'N', size: 1, hp: 10, atk_speed: 4, range: 1, style: "melee", color: "#aaaaaa", has_flicker: false, has_dig: false, is_blob: false }),
        ("bloblet_mage", MobDef { letter: 'a', size: 1, hp: 15, atk_speed: 4, range: 15, style: "magic", color: "#ff8844", has_flicker: false, has_dig: false, is_blob: false }),
        ("bloblet_range", MobDef { letter: 'b', size: 1, hp: 15, atk_speed: 4, range: 15, style: "range", color: "#ffaa66", has_flicker: false, has_dig: false, is_blob: false }),
        ("bloblet_melee", MobDef { letter: 'c', size: 1, hp: 15, atk_speed: 4, range: 1, style: "melee", color: "#cc6622", has_flicker: false, has_dig: false, is_blob: false }),
    ]
}

// ─── Monster projectile hit tick tables ───
// Entry 0 is distance 1 from projectile origin; value = hitsplat tick if attack initiated on tick 1
pub const PROJ_HIT_TICKS_BAT: &[i32] = &[2, 2, 2, 3, 3];
pub const PROJ_HIT_TICKS_BLOB_RANGE: &[i32] = &[2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 5, 5, 5, 5, 6, 6];
pub const PROJ_HIT_TICKS_BLOB_MAGE: &[i32] = &[2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 6];
pub const PROJ_HIT_TICKS_RANGER: &[i32] = &[3, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 6, 6, 6, 6];
pub const PROJ_HIT_TICKS_MAGER: &[i32] = &[2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 6];

// ─── Loadout data ───
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonsterAtkStats {
    pub max: i32,
    pub acc: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlobAtkStats {
    pub mage: MonsterAtkStats,
    pub range: MonsterAtkStats,
    pub melee: MonsterAtkStats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RangerAtkStats {
    pub max: i32,
    pub acc: f64,
    pub melee: Option<MonsterAtkStats>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Loadout {
    pub name: &'static str,
    pub atk_speed: i32,
    pub max_hit: i32,
    pub range: i32,
    pub is_blood_barrage: bool,
    pub has_recoil: bool,
    /// Per-mob accuracy: [after_hit, after_miss] for Confliction Gauntlets,
    /// or [acc, acc] for single-accuracy weapons.
    pub player_acc: Vec<(&'static str, [f64; 2])>,
    /// Per-mob monster attack stats
    pub monster_atk: Vec<(&'static str, MonsterAtkKind)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MonsterAtkKind {
    Simple(MonsterAtkStats),
    Blob(BlobAtkStats),
    Ranger(RangerAtkStats),
}

pub fn loadouts() -> Vec<(&'static str, Loadout)> {
    vec![
        ("magetank", Loadout {
            name: "Mage Tank",
            atk_speed: 3, max_hit: 39, range: 8,
            is_blood_barrage: false, has_recoil: false,
            player_acc: vec![
                ("nibbler", [0.9772, 0.9993]),
                ("bat", [0.8779, 0.9801]),
                ("blob", [0.6764, 0.8604]),
                ("bloblet_melee", [0.9862, 0.9997]),
                ("bloblet_mage", [0.753, 0.9187]),
                ("bloblet_range", [0.9862, 0.9997]),
                ("meleer", [0.7391, 0.9093]),
                ("ranger", [0.8637, 0.9752]),
                ("mager", [0.5746, 0.7587]),
            ],
            monster_atk: vec![
                ("nibbler", MonsterAtkKind::Simple(MonsterAtkStats { max: 4, acc: 1.0 })),
                ("bat", MonsterAtkKind::Simple(MonsterAtkStats { max: 19, acc: 0.0894 })),
                ("blob", MonsterAtkKind::Blob(BlobAtkStats {
                    mage: MonsterAtkStats { max: 29, acc: 0.6592 },
                    range: MonsterAtkStats { max: 29, acc: 0.1359 },
                    melee: MonsterAtkStats { max: 29, acc: 0.0751 },
                })),
                ("bloblet_melee", MonsterAtkKind::Simple(MonsterAtkStats { max: 18, acc: 0.0602 })),
                ("bloblet_mage", MonsterAtkKind::Simple(MonsterAtkStats { max: 18, acc: 0.4572 })),
                ("bloblet_range", MonsterAtkKind::Simple(MonsterAtkStats { max: 18, acc: 0.0847 })),
                ("meleer", MonsterAtkKind::Simple(MonsterAtkStats { max: 49, acc: 0.098 })),
                ("ranger", MonsterAtkKind::Ranger(RangerAtkStats {
                    max: 46, acc: 0.1987,
                    melee: Some(MonsterAtkStats { max: 19, acc: 0.0662 }),
                })),
                ("mager", MonsterAtkKind::Ranger(RangerAtkStats {
                    max: 70, acc: 0.8589,
                    melee: Some(MonsterAtkStats { max: 52, acc: 0.1734 }),
                })),
            ],
        }),
        ("blowpipe", Loadout {
            name: "Max Blowpipe",
            atk_speed: 2, max_hit: 32, range: 5,
            is_blood_barrage: false, has_recoil: false,
            player_acc: vec![
                ("nibbler", [0.9852, 0.9852]),
                ("bat", [0.9025, 0.9025]),
                ("blob", [0.8706, 0.8706]),
                ("bloblet_melee", [0.907, 0.907]),
                ("bloblet_mage", [0.907, 0.907]),
                ("bloblet_range", [0.8706, 0.8706]),
                ("meleer", [0.7945, 0.7945]),
                ("ranger", [0.9383, 0.9383]),
                ("mager", [0.7594, 0.7594]),
            ],
            monster_atk: vec![
                ("nibbler", MonsterAtkKind::Simple(MonsterAtkStats { max: 4, acc: 1.0 })),
                ("bat", MonsterAtkKind::Simple(MonsterAtkStats { max: 19, acc: 0.2462 })),
                ("blob", MonsterAtkKind::Blob(BlobAtkStats {
                    mage: MonsterAtkStats { max: 29, acc: 0.3796 },
                    range: MonsterAtkStats { max: 29, acc: 0.374 },
                    melee: MonsterAtkStats { max: 29, acc: 0.1614 },
                })),
                ("bloblet_melee", MonsterAtkKind::Simple(MonsterAtkStats { max: 18, acc: 0.1486 })),
                ("bloblet_mage", MonsterAtkKind::Simple(MonsterAtkStats { max: 18, acc: 0.2366 })),
                ("bloblet_range", MonsterAtkKind::Simple(MonsterAtkStats { max: 18, acc: 0.2331 })),
                ("meleer", MonsterAtkKind::Simple(MonsterAtkStats { max: 49, acc: 0.283 })),
                ("ranger", MonsterAtkKind::Ranger(RangerAtkStats {
                    max: 46, acc: 0.5428,
                    melee: Some(MonsterAtkStats { max: 19, acc: 0.1423 }),
                })),
                ("mager", MonsterAtkKind::Ranger(RangerAtkStats {
                    max: 70, acc: 0.7273,
                    melee: Some(MonsterAtkStats { max: 52, acc: 0.3936 }),
                })),
            ],
        }),
        ("blood_barrage", Loadout {
            name: "Blood Barrage",
            atk_speed: 5, max_hit: 40, range: 10,
            is_blood_barrage: true, has_recoil: true,
            player_acc: vec![
                ("nibbler", [0.9716, 0.9989]),
                ("bat", [0.8476, 0.969]),
                ("blob", [0.5962, 0.7826]),
                ("bloblet_melee", [0.9828, 0.9996]),
                ("bloblet_mage", [0.6917, 0.8733]),
                ("bloblet_range", [0.9828, 0.9996]),
                ("meleer", [0.6744, 0.8587]),
                ("ranger", [0.8299, 0.9614]),
                ("mager", [0.4709, 0.6278]),
            ],
            monster_atk: vec![
                ("nibbler", MonsterAtkKind::Simple(MonsterAtkStats { max: 4, acc: 1.0 })),
                ("bat", MonsterAtkKind::Simple(MonsterAtkStats { max: 19, acc: 0.0838 })),
                ("blob", MonsterAtkKind::Blob(BlobAtkStats {
                    mage: MonsterAtkStats { max: 29, acc: 0.5946 },
                    range: MonsterAtkStats { max: 29, acc: 0.1273 },
                    melee: MonsterAtkStats { max: 29, acc: 0.0754 },
                })),
                ("bloblet_melee", MonsterAtkKind::Simple(MonsterAtkStats { max: 18, acc: 0.0576 })),
                ("bloblet_mage", MonsterAtkKind::Simple(MonsterAtkStats { max: 18, acc: 0.3843 })),
                ("bloblet_range", MonsterAtkKind::Simple(MonsterAtkStats { max: 18, acc: 0.0793 })),
                ("meleer", MonsterAtkKind::Simple(MonsterAtkStats { max: 49, acc: 0.094 })),
                ("ranger", MonsterAtkKind::Ranger(RangerAtkStats {
                    max: 46, acc: 0.1862,
                    melee: Some(MonsterAtkStats { max: 19, acc: 0.0665 }),
                })),
                ("mager", MonsterAtkKind::Ranger(RangerAtkStats {
                    max: 70, acc: 0.8322,
                    melee: Some(MonsterAtkStats { max: 52, acc: 0.1737 }),
                })),
            ],
        }),
    ]
}

/// Find loadout by key, or fall back to magetank
pub fn get_loadout(key: &str) -> Loadout {
    for (k, l) in loadouts() {
        if k == key { return l; }
    }
    // Default to magetank
    loadouts().into_iter().find(|(k, _)| *k == "magetank").unwrap().1
}

/// Find mob def by type name
pub fn get_mob_def(mob_type: &str) -> Option<MobDef> {
    for (k, d) in mob_defs() {
        if k == mob_type { return Some(d); }
    }
    None
}
