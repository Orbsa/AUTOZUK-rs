use crate::constants::*;
use crate::geometry::*;
use crate::region::*;
use crate::types::*;
use crate::spawn::parse_spawn_code;
use std::collections::{HashMap, HashSet};

// ─── Tile exclusion ───
pub fn check_tile_excluded(x: i32, y: i32, mobs: &[(i32, i32, i32, &str, i32)], region: &Region) -> bool {
    // Physical blockers: pillar tiles
    for p in &region.pillars {
        if collision_math(p.x, p.y, p.size, x, y, 1) { return true; }
    }
    // Directly under an enemy footprint
    for &(mx, my, ms, _, _) in mobs {
        if collision_math(mx, my, ms, x, y, 1) { return true; }
    }
    // Initial spawn attack-range overlap exclusions
    let mut types = HashSet::new();
    for &(mx, my, ms, mtype, mrange) in mobs {
        if mtype == "mager" || mtype == "ranger" || mtype == "meleer" {
            let has = if mrange == 1 {
                is_within_melee_range(mx, my, ms, x, y)
            } else {
                has_line_of_sight(&region.blocked, mx, my, ms, x, y, mrange, true)
            };
            if has { types.insert(mtype); }
        }
    }
    if types.contains("mager") && types.contains("ranger") { return true; }
    if types.contains("ranger") && types.contains("meleer") { return true; }
    if types.contains("mager") && types.contains("meleer") { return true; }
    false
}

pub fn optimize_prayer(
    all_sim_results: &[SimResult],
    spawn_code: &str,
    loadout: Option<&Loadout>,
) -> Result<PrayerResult, String> {
    let (spawns, _) = parse_spawn_code(spawn_code)?;
    let mob_types: HashSet<&str> = spawns.iter()
        .filter(|s| s.mob_type != "nothing")
        .map(|s| s.mob_type.as_str())
        .collect();

    let has_mager = mob_types.contains("mager");
    let has_ranger = mob_types.contains("ranger");
    let has_meleer = mob_types.contains("meleer");

    // Find big3 attack slots
    let mut slots: [Option<String>; 4] = [None, None, None, None];
    let mut slot_votes: HashMap<&str, HashMap<usize, i32>> = HashMap::new();
    slot_votes.insert("mager", HashMap::new());
    slot_votes.insert("ranger", HashMap::new());
    slot_votes.insert("meleer", HashMap::new());

    for result in all_sim_results {
        let mut found = HashSet::new();
        for atk in &result.attacks {
            if atk.is_scan { continue; }
            let slot = (atk.tick as usize) % 4;

            if atk.mob_type == "mager" && has_mager && !found.contains("mager") {
                *slot_votes.get_mut("mager").unwrap().entry(slot).or_insert(0) += 1;
                found.insert("mager");
            }
            if atk.mob_type == "ranger" && has_ranger && !found.contains("ranger") {
                *slot_votes.get_mut("ranger").unwrap().entry(slot).or_insert(0) += 1;
                found.insert("ranger");
            }
            if atk.mob_type == "meleer" && has_meleer && !found.contains("meleer") {
                *slot_votes.get_mut("meleer").unwrap().entry(slot).or_insert(0) += 1;
                found.insert("meleer");
            }
        }
    }

    let get_best_slot = |votes: &HashMap<usize, i32>| -> Option<usize> {
        let mut best: Option<usize> = None;
        let mut best_count = 0;
        for (&s, &c) in votes {
            if c > best_count || best.is_none() {
                best_count = c;
                best = Some(s);
            }
        }
        best
    };

    if has_mager {
        if let Some(s) = get_best_slot(slot_votes.get("mager").unwrap()) {
            slots[s] = Some("mage".to_string());
        }
    }
    if has_ranger {
        if let Some(s) = get_best_slot(slot_votes.get("ranger").unwrap()) {
            if slots[s].is_none() { slots[s] = Some("range".to_string()); }
        }
    }
    if has_meleer {
        if let Some(s) = get_best_slot(slot_votes.get("meleer").unwrap()) {
            if slots[s].is_none() { slots[s] = Some("melee".to_string()); }
        }
    }

    // Generate all possible sequences for unknown slots (mage/range only)
    let mut unknowns: Vec<usize> = Vec::new();
    for i in 0..4 {
        if slots[i].is_none() { unknowns.push(i); }
    }

    let mut best_seq: [String; 4] = [
        slots[0].clone().unwrap_or_else(|| "mage".to_string()),
        slots[1].clone().unwrap_or_else(|| "mage".to_string()),
        slots[2].clone().unwrap_or_else(|| "mage".to_string()),
        slots[3].clone().unwrap_or_else(|| "mage".to_string()),
    ];
    let mut best_dmg = f64::INFINITY;
    let combos = 1 << unknowns.len();

    for c in 0..combos {
        let mut seq = best_seq.clone();
        for i in 0..unknowns.len() {
            seq[unknowns[i]] = if (c >> i) & 1 != 0 { "range".to_string() } else { "mage".to_string() };
        }

        let total_dmg: f64 = all_sim_results.iter()
            .map(|r| calc_sim_damage_from_attacks(&r.attacks, &seq, loadout, None).damage as f64)
            .sum();
        let avg_dmg = total_dmg / all_sim_results.len() as f64;
        if avg_dmg < best_dmg {
            best_dmg = avg_dmg;
            best_seq = seq;
        }
    }

    Ok(PrayerResult {
        sequence: best_seq.to_vec(),
        avg_damage: best_dmg,
    })
}

/// Optimize prayer directly from attack record lists (used by WASM bindings)
pub fn optimize_prayer_from_attacks(
    attacks_list: &[Vec<AttackRecord>],
    spawn_code: &str,
    loadout: Option<&Loadout>,
) -> Result<PrayerResult, String> {
    let results: Vec<SimResult> = attacks_list.iter().map(|attacks| SimResult {
        attacks: attacks.clone(),
        completed_tick: 0,
        status: "complete".to_string(),
        mobs: Vec::new(),
        mob_init_hp: std::collections::HashMap::new(),
    }).collect();
    optimize_prayer(&results, spawn_code, loadout)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PrayerResult {
    pub sequence: Vec<String>,
    pub avg_damage: f64,
}

// ─── Damage calculator ───
#[derive(Debug, Clone)]
pub struct DamageResult {
    pub damage: i32,
    pub died: bool,
    pub min_hp: i32,
}

pub fn calc_sim_damage_from_attacks(
    attacks: &[AttackRecord],
    prayer_seq: &[String; 4],
    loadout: Option<&Loadout>,
    mob_init_hp: Option<&HashMap<i32, (i32, String)>>,
) -> DamageResult {
    let mut hp = 99i32;
    let max_hp = 99;
    let mut min_hp = 99;
    let mut died = false;

    let has_recoil = loadout.map_or(false, |l| l.has_recoil) && mob_init_hp.is_some();
    let mut mob_hp: HashMap<i32, i32> = HashMap::new();
    let mut dead_mobs: HashSet<i32> = HashSet::new();
    let mut echo_cooldown = 0i32;
    let mut pending_recoil: Vec<RecoilPending> = Vec::new();
    let mut pending_player_hits: Vec<PlayerHitPending> = Vec::new();
    let mut pending_mob_removals: Vec<MobRemovalPending> = Vec::new();

    if has_recoil {
        for (&id, &(hp_val, _)) in mob_init_hp.unwrap() {
            mob_hp.insert(id, hp_val);
        }
    }

    struct RecoilPending { tick: i32, mob_id: i32, damage: i32 }
    struct PlayerHitPending { tick: i32, mob_id: i32, damage: i32 }
    struct MobRemovalPending { tick: i32, mob_id: i32 }

    let apply_pending_deaths = |dead_mobs: &mut HashSet<i32>, pending: &mut Vec<MobRemovalPending>, ct: i32| {
        let mut i = pending.len();
        while i > 0 {
            i -= 1;
            if pending[i].tick <= ct {
                dead_mobs.insert(pending[i].mob_id);
                pending.remove(i);
            }
        }
    };

    let schedule_removal = |dead_mobs: &HashSet<i32>, pending: &mut Vec<MobRemovalPending>, mob_id: i32, hit_tick: i32| {
        if dead_mobs.contains(&mob_id) { return; }
        let remove_tick = hit_tick + 1;
        if let Some(existing) = pending.iter_mut().find(|r| r.mob_id == mob_id) {
            existing.tick = existing.tick.min(remove_tick);
        } else {
            pending.push(MobRemovalPending { tick: remove_tick, mob_id });
        }
    };

    let apply_player_hits = |dead_mobs: &HashSet<i32>, mob_hp: &mut HashMap<i32, i32>, pending: &mut Vec<PlayerHitPending>, ct: i32| {
        let mut i = pending.len();
        while i > 0 {
            i -= 1;
            if pending[i].tick <= ct {
                let h = &pending[i];
                if !dead_mobs.contains(&h.mob_id) {
                    if let Some(mhp) = mob_hp.get_mut(&h.mob_id) {
                        if *mhp > 0 {
                            *mhp -= h.damage;
                            if *mhp <= 0 {
                                schedule_removal(dead_mobs, &mut Vec::new(), h.mob_id, h.tick);
                            }
                        }
                    }
                }
                pending.remove(i);
            }
        }
    };

    for atk in attacks {
        apply_player_hits(&dead_mobs, &mut mob_hp, &mut pending_player_hits, atk.tick);
        apply_pending_deaths(&mut dead_mobs, &mut pending_mob_removals, atk.tick);

        // Apply pending recoil
        if has_recoil {
            let mut i = pending_recoil.len();
            while i > 0 {
                i -= 1;
                if pending_recoil[i].tick <= atk.tick {
                    let r = &pending_recoil[i];
                    if !dead_mobs.contains(&r.mob_id) {
                        if let Some(mhp) = mob_hp.get_mut(&r.mob_id) {
                            if *mhp > 0 {
                                *mhp -= r.damage;
                                if *mhp <= 0 {
                                    schedule_removal(&dead_mobs, &mut pending_mob_removals, r.mob_id, r.tick);
                                }
                            }
                        }
                    }
                    pending_recoil.remove(i);
                }
            }
            apply_pending_deaths(&mut dead_mobs, &mut pending_mob_removals, atk.tick);
        }

        // Player attack
        if atk.is_player_attack {
            if loadout.map_or(false, |l| l.is_blood_barrage) && atk.player_dmg > 0 && hp < max_hp {
                hp = max_hp.min(hp + (atk.player_dmg as f64 * 0.25) as i32);
            }
            if has_recoil && atk.target_mob_id != 0 {
                pending_player_hits.push(PlayerHitPending {
                    tick: if atk.hit_tick != 0 { atk.hit_tick } else { atk.tick },
                    mob_id: atk.target_mob_id,
                    damage: atk.player_dmg,
                });
            }
            continue;
        }

        if atk.is_revive {
            if has_recoil {
                dead_mobs.remove(&atk.mob_id);
                let revive_hp = if atk.revive_hp != 0 {
                    atk.revive_hp
                } else if let Some(&(hp_val, _)) = mob_init_hp.unwrap().get(&atk.mob_id) {
                    hp_val / 2
                } else {
                    0
                };
                mob_hp.insert(atk.mob_id, revive_hp);
                pending_mob_removals.retain(|r| r.mob_id != atk.mob_id);
                pending_player_hits.retain(|h| h.mob_id != atk.mob_id);
                pending_recoil.retain(|r| r.mob_id != atk.mob_id);
            }
            continue;
        }

        if atk.is_scan { continue; }
        if has_recoil && dead_mobs.contains(&atk.mob_id) { continue; }

        let pray_on_tick = &prayer_seq[(atk.tick as usize) % 4];
        let atk_style: String = match &atk.style {
            Some(s) => s.clone(),
            None => {
                // Blob: determine style from prayer on scan tick
                let pray_on_scan = &prayer_seq[(atk.scan_tick.max(0) as usize) % 4];
                if pray_on_scan == "mage" { "range".to_string() } else { "magic".to_string() }
            }
        };

        // Check prayer block
        let blocked = match (atk_style.as_str(), pray_on_tick.as_str()) {
            ("magic", "mage") => true,
            ("range", "range") => true,
            ("melee", "melee") => true,
            _ => false,
        };
        if blocked { continue; }

        // For blob attacks (acc=0), resolve acc/max_hit from loadout based on prayer
        let (acc, max_h) = if atk.acc > 0.0 {
            (atk.acc, atk.max_hit)
        } else if let Some(l) = loadout {
            // Resolve from loadout using the prayer-determined style
            let (a, m) = resolve_blob_stats(l, &atk.mob_type, &atk_style);
            (a, if m > 0 { m } else { 20 })
        } else {
            (0.5, 20) // fallback if no loadout available
        };
        if atk.acc_roll < acc {
            let dmg = (atk.dmg_roll * (max_h as f64 + 1.0)) as i32;
            if dmg > 0 {
                hp -= dmg;
                if hp < min_hp { min_hp = hp; }
                // Schedule recoil for blood barrage
                if has_recoil {
                    let recoil_tick = (if atk.hit_tick != 0 { atk.hit_tick } else { atk.tick + 1 }) + 1;
                    let ring_dmg = (dmg as f64 * 0.1 + 1.0) as i32;
                    pending_recoil.push(RecoilPending { tick: recoil_tick, mob_id: atk.mob_id, damage: ring_dmg });
                    let dist = atk.dist_at_fire;
                    if dist <= 1 && recoil_tick >= echo_cooldown {
                        pending_recoil.push(RecoilPending { tick: recoil_tick, mob_id: atk.mob_id, damage: 1 });
                        echo_cooldown = recoil_tick + 4;
                    }
                }
            }
            if hp <= 0 { died = true; break; }
        }
    }

    // Apply remaining pending
    if has_recoil {
        apply_player_hits(&dead_mobs, &mut mob_hp, &mut pending_player_hits, i32::MAX);
        for r in &pending_recoil {
            if !dead_mobs.contains(&r.mob_id) {
                if let Some(mhp) = mob_hp.get_mut(&r.mob_id) {
                    if *mhp > 0 {
                        *mhp -= r.damage;
                    }
                }
            }
        }
    }

    let damage = if died { 99 } else if loadout.map_or(false, |l| l.is_blood_barrage) {
        (99 - min_hp).max(0)
    } else {
        (99 - hp).max(0)
    };

    DamageResult { damage, died, min_hp }
}

// ─── Heatmap color ───
pub fn heatmap_color(avg_dmg: f64, alpha: f64) -> String {
    if avg_dmg.is_nan() || avg_dmg < 0.0 {
        return format!("rgba(40,40,40,{})", alpha.max(0.0).min(1.0));
    }
    let a = alpha.max(0.0).min(1.0);
    let dmg = avg_dmg.max(0.0);
    let (r, g, b) = heatmap_rgb(dmg);
    format!("rgba({},{},{},{})", r, g, b, a)
}

pub fn heatmap_rgb(dmg: f64) -> (i32, i32, i32) {
    if dmg >= 80.0 { return (0, 0, 0); }
    if dmg <= 20.0 {
        let t = dmg / 20.0;
        ((25.0 + t * 65.0) as i32, (175.0 + t * 45.0) as i32, (35.0 - t * 10.0) as i32)
    } else if dmg <= 26.0 {
        let t = (dmg - 20.0) / 6.0;
        ((90.0 + t * 140.0) as i32, 220, (25.0 - t * 25.0) as i32)
    } else if dmg <= 39.0 {
        let t = (dmg - 26.0) / 13.0;
        ((230.0 + t * 25.0) as i32, (220.0 - t * 25.0) as i32, 0)
    } else if dmg <= 50.0 {
        let t = (dmg - 39.0) / 11.0;
        (255, (195.0 - t * 105.0) as i32, 0)
    } else if dmg <= 60.0 {
        let t = (dmg - 50.0) / 10.0;
        ((255.0 - t * 35.0) as i32, (90.0 - t * 90.0) as i32, 0)
    } else {
        let t = (dmg - 60.0) / 20.0;
        ((220.0 - t * 220.0) as i32, 0, 0)
}
}


/// Resolve blob attack stats based on the prayer-determined style
fn resolve_blob_stats(loadout: &Loadout, mob_type: &str, style: &str) -> (f64, i32) {
    for (mt, kind) in &loadout.monster_atk {
        if *mt == mob_type {
            if let MonsterAtkKind::Blob(b) = kind {
                return if style == "magic" {
                    (b.mage.acc, b.mage.max)
                } else if style == "range" {
                    (b.range.acc, b.range.max)
                } else {
                    (b.melee.acc, b.melee.max)
                };
            }
        }
    }
    (0.5, 20)
}
