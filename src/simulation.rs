use crate::constants::*;
use crate::geometry::*;
use crate::region::*;
use crate::types::*;
use crate::spawn::parse_spawn_code;
use crate::rng;
use std::collections::HashMap;

// ─── Spawn nibblers ───
pub fn spawn_nibblers(mobs: &mut Vec<Mob>, region: &Region, id_counter: &mut i32) {
    let mut positions: Vec<(i32, i32)> = Vec::new();
    for x in 9..=11 { for y in 12..=14 { positions.push((x, y)); } }
    rng::shuffle(&mut positions);

    let mut spawned = 0;
    for (x, y) in positions {
        if spawned >= 3 { break; }
        let idx = ((x << 6) | y) as usize;
        if region.blocked.get(idx).copied().unwrap_or(0) == 0
            && collides_with_mobs(x, y, 1, mobs, None, false).is_none()
        {
            if let Some(mut nib) = create_mob("nibbler", x, y, *id_counter) {
                *id_counter += 1;
                nib.aggro_target = Some("player".to_string());
                nib.stunned = 0;
                mobs.push(nib);
                spawned += 1;
            }
        }
    }
}

// ─── Initialize sim ───
pub fn init_sim(
    spawn_code: &str, player_x: i32, player_y: i32,
    pillar_config: &[bool; 3], loadout: &Loadout,
) -> Result<SimState, String> {
    let region = create_region(pillar_config);
    let (spawns, has_index_info) = parse_spawn_code(spawn_code)?;

    let mut mobs = Vec::new();
    let mut id_counter = 0i32;

    for spawn in &spawns {
        if spawn.mob_type == "nothing" { continue; }
        if let Some(mut mob) = create_mob(&spawn.mob_type, spawn.x, spawn.y, id_counter) {
            id_counter += 1;
            mob.aggro_target = Some("player".to_string());
            mob.inf_num = spawn.inf_num;
            mobs.push(mob);
        }
    }

    if has_index_info { mobs.sort_by(|a, b| b.inf_num.cmp(&a.inf_num)); }

    let all_pillars_dead = !pillar_config[0] && !pillar_config[1] && !pillar_config[2];
    if all_pillars_dead { spawn_nibblers(&mut mobs, &region, &mut id_counter); }

    let player = create_player(player_x, player_y, loadout);

    let mut grid_mob_columns: Vec<GridMobColumn> = Vec::new();
    for m in &mobs {
        grid_mob_columns.push(GridMobColumn {
            id: m.id, letter: m.letter, color: m.color.clone(), mob_type: m.mob_type.clone(),
        });
    }
    sort_mob_columns(&mut grid_mob_columns);

    Ok(SimState {
        region, mobs, player, tick: 0, dead_mobs: Vec::new(),
        mob_id_counter: id_counter, delayed_bloblet_spawns: Vec::new(),
        tick_events: Vec::new(), tick_hits: HashMap::new(),
        grid_mob_columns,
    })
}

pub fn sort_mob_columns(cols: &mut Vec<GridMobColumn>) {
    cols.sort_by(|a, b| {
        let pa = mob_type_priority(&a.mob_type);
        let pb = mob_type_priority(&b.mob_type);
        pa.cmp(&pb).then_with(|| a.id.cmp(&b.id))
    });
}

fn mob_type_priority(mob_type: &str) -> usize {
    for (t, p) in MOB_TYPE_PRIORITY { if *t == mob_type { return *p; } }
    99
}

// ─── Mark mob for removal ───
pub fn mark_mob_for_proj_removal(mob: &mut Mob, tick: i32) {
    if mob.dead { return; }
    mob.hp = 0;
    match mob.pending_removal_tick {
        None => { mob.pending_removal_tick = Some(tick + 1); mob.dying_start_tick = tick; }
        Some(t) if t > tick + 1 => { mob.pending_removal_tick = Some(tick + 1); mob.dying_start_tick = tick; }
        _ => {}
    }
}

// ─── Corpse expiry ───
fn process_corpse_expiry(mobs: &mut [Mob], tick: i32) {
    for mob in mobs.iter_mut() {
        if mob.dead || mob.dying <= 0 { continue; }
        let remain = mob.corpse_removal_tick.unwrap_or(tick) - tick;
        if remain <= 0 {
            mob.dead = true; mob.dying = 0;
            mob.corpse_removal_tick = None; mob.pending_removal_tick = None;
        } else { mob.dying = remain; }
    }
}

// ─── Process pending mob deaths ───
fn process_pending_deaths(
    mobs: &mut [Mob], dead_mobs: &mut Vec<Mob>,
    player_aggro: &mut Option<usize>, player_last_attacker: &mut Option<usize>,
    tick: i32, delayed_spawns: &mut Vec<DelayedBlobletSpawn>,
    events: &mut Vec<TickEvent>,
) {
    for i in 0..mobs.len() {
        if mobs[i].dead || mobs[i].dying > 0 { continue; }
        if let Some(prt) = mobs[i].pending_removal_tick {
            if prt <= tick {
                mobs[i].pending_removal_tick = None;
                mobs[i].dying = DEATH_ANIM_TICKS;
                mobs[i].corpse_removal_tick = Some(tick + DEATH_ANIM_TICKS);

                let is_blob = mobs[i].is_blob;
                let mob_type = mobs[i].mob_type.clone();
                let mob_id = mobs[i].id;
                let revived_once = mobs[i].revived_once;

                if is_blob {
                    let blob = mobs[i].clone();
                    delayed_spawns.push(DelayedBlobletSpawn { tick: tick + 1, blob });
                    events.push(TickEvent {
                        tick, mob_type: "blob".to_string(),
                        detail: format!("Blob died → bloblets spawn T{}", tick + 1),
                        mob_id, is_hit: false, is_scan: false, is_attack: false,
                        is_player_attack: false, is_resurrect: false, hit_tick: 0, style: String::new(),
                    });
                }

                if !mob_type.starts_with("bloblet") && mob_type != "nibbler" && !revived_once {
                    dead_mobs.push(mobs[i].clone());
                }
                if *player_aggro == Some(i) { *player_aggro = None; }
                if *player_last_attacker == Some(i) { *player_last_attacker = None; }
            }
        }
    }
}

// ─── Process incoming projectiles on mobs ───
fn process_mob_projectiles(mobs: &mut [Mob], tick: i32) {
    for i in 0..mobs.len() {
        if mobs[i].dead || mobs[i].dying > 0 { continue; }
        let mut rem = Vec::new();
        let mut should_mark = false;
        for p in &mobs[i].incoming_projectiles {
            let mut p = p.clone();
            p.delay -= 1;
            if p.delay <= 0 {
                if mobs[i].pending_removal_tick.is_none() {
                    mobs[i].hp -= p.damage;
                    if mobs[i].hp <= 0 { should_mark = true; }
                }
            } else { rem.push(p); }
        }
        mobs[i].incoming_projectiles = rem;
        if should_mark { mark_mob_for_proj_removal(&mut mobs[i], tick); }
    }
}

// ─── Process player projectiles ───
fn process_player_projectiles(
    mobs: &[Mob], player: &mut Player, tick: i32,
    active_prayer_seq: &[Option<String>; 4],
    events: &mut Vec<TickEvent>,
    loadout: &Loadout,
) {
    let mut rem = Vec::new();
    let mut arrived = Vec::new();
    for p in &player.incoming_projectiles {
        let mut p = p.clone();
        p.delay -= 1;
        if p.delay <= 0 { arrived.push(p); } else { rem.push(p); }
    }

    for p in &arrived {
        events.push(TickEvent {
            tick, mob_type: p.mob_type.clone(),
            detail: format!("{} hit from {} (id:{})", p.style, p.mob_type, p.mob_id),
            mob_id: p.mob_id, is_hit: true, is_scan: false, is_attack: false,
            is_player_attack: false, is_resurrect: false, hit_tick: 0,
            style: p.style.clone(),
        });

        let blocked = if let Some(pray) = &active_prayer_seq[(p.fire_tick as usize) % 4] {
            matches!((p.style.as_str(), pray.as_str()), ("magic", "mage") | ("range", "range") | ("melee", "melee"))
        } else { false };

        if !blocked {
            // Simplified damage: roll acc and dmg
            let acc_val = loadout.monster_atk.iter()
                .find(|(t, _)| *t == p.mob_type)
                .and_then(|(_, kind)| {
                    match kind {
                        MonsterAtkKind::Simple(s) => Some(s.acc),
                        MonsterAtkKind::Blob(b) => {
                            if p.style == "magic" { Some(b.mage.acc) }
                            else if p.style == "range" { Some(b.range.acc) }
                            else { Some(b.melee.acc) }
                        }
                        MonsterAtkKind::Ranger(r) => {
                            if p.style == "melee" { r.melee.as_ref().map(|m| m.acc) }
                            else { Some(r.acc) }
                        }
                    }
                })
                .unwrap_or(0.5);

            let max_hit = loadout.monster_atk.iter()
                .find(|(t, _)| *t == p.mob_type)
                .and_then(|(_, kind)| {
                    match kind {
                        MonsterAtkKind::Simple(s) => Some(s.max),
                        MonsterAtkKind::Blob(b) => {
                            if p.style == "magic" { Some(b.mage.max) }
                            else if p.style == "range" { Some(b.range.max) }
                            else { Some(b.melee.max) }
                        }
                        MonsterAtkKind::Ranger(r) => {
                            if p.style == "melee" { r.melee.as_ref().map(|m| m.max) }
                            else { Some(r.max) }
                        }
                    }
                })
                .unwrap_or(20);

            if rng::random() < acc_val {
                let dmg = (rng::random() * (max_hit as f64 + 1.0)) as i32;
                if dmg > 0 {
                    player.hp -= dmg;
                    // Recoil for blood barrage
                    if loadout.has_recoil {
                        let ring_dmg = (dmg as f64 * 0.1 + 1.0) as i32;
                        player.recoil_queue.push(RecoilEntry {
                            tick: tick + 1, mob_id: p.mob_id, damage: ring_dmg, source: "ring".to_string(),
                        });
                        let mob_dist = dist_to_mob(player.x, player.y,
                            mobs.iter().find(|m| m.id == p.mob_id).map(|m| m.x).unwrap_or(0),
                            mobs.iter().find(|m| m.id == p.mob_id).map(|m| m.y).unwrap_or(0),
                            mobs.iter().find(|m| m.id == p.mob_id).map(|m| m.size).unwrap_or(1));
                        if mob_dist <= 1 && tick >= player.echo_boots_cooldown {
                            player.recoil_queue.push(RecoilEntry {
                                tick: tick + 1, mob_id: p.mob_id, damage: 1, source: "echo".to_string(),
                            });
                            player.echo_boots_cooldown = tick + 4;
                        }
                    }
                }
            }
        }
    }

    // Auto-retaliate
    if player.auto_retaliate && !arrived.is_empty() {
        let should_retal = player.aggro.is_none() || player.aggro.map_or(true, |a| {
            mobs.get(a).map_or(true, |m| m.dead || (m.dying > 0 && tick > m.dying_start_tick))
        });
        if should_retal {
            if let Some(la) = player.last_attacker {
                if la < mobs.len() {
                    let t = &mobs[la];
                    if !t.dead && t.dying == -1 && t.pending_removal_tick.is_none() {
                        player.aggro = Some(la);
                        let fd = player.atk_speed / 2 + 1;
                        if player.attack_delay < fd { player.attack_delay = fd; }
                    }
                }
            }
        }
    }
    player.incoming_projectiles = rem;
}

// ─── Spawn bloblets ───
fn spawn_bloblets(sim: &mut SimState, blob: &Mob, tick: i32) {
    let id = &mut sim.mob_id_counter;
    let mut new_mobs = Vec::new();
    for (mob_type, dx, dy) in [("bloblet_mage", 2, -2), ("bloblet_range", 1, -1), ("bloblet_melee", 0, 0)] {
        if let Some(mut b) = create_mob(mob_type, blob.x + dx, blob.y + dy, *id) {
            *id += 1;
            b.aggro_target = Some("player".to_string());
            b.stunned = 0; b.frozen = 1; b.attack_delay = 4;
            b.parent_blob_id = Some(blob.id);
            sim.grid_mob_columns.push(GridMobColumn {
                id: b.id, letter: b.letter, color: b.color.clone(), mob_type: b.mob_type.clone(),
            });
            new_mobs.push(b);
        }
    }
    sim.mobs.extend(new_mobs);
    sort_mob_columns(&mut sim.grid_mob_columns);
    sim.tick_events.push(TickEvent {
        tick, mob_type: "blob".to_string(),
        detail: "Bloblets spawn (frozen this tick)".to_string(),
        mob_id: blob.id, is_hit: false, is_scan: false, is_attack: false,
        is_player_attack: false, is_resurrect: false, hit_tick: 0, style: String::new(),
    });
}

fn process_delayed_spawns(sim: &mut SimState, tick: i32) {
    if sim.delayed_bloblet_spawns.is_empty() { return; }
    let items: Vec<_> = sim.delayed_bloblet_spawns.drain(..).collect();
    let mut keep = Vec::new();
    for item in items {
        if item.tick <= tick { spawn_bloblets(sim, &item.blob, tick); }
        else { keep.push(item); }
    }
    sim.delayed_bloblet_spawns = keep;
}

// ─── Record tick hit ───
fn record_tick_hit(sim: &mut SimState, tick: i32, mob_id: i32, mob_type: &str, style: &str, is_scan: bool) {
    let hits = sim.tick_hits.entry(tick).or_default();
    let color = get_mob_def(mob_type).map(|d| d.color.to_string()).unwrap_or_else(|| "#888".to_string());
    let letter = get_mob_def(mob_type).map(|d| d.letter).unwrap_or('?');
    hits.push(TickHit { mob_id, mob_type: mob_type.to_string(), color: color.clone(), letter, style: style.to_string(), is_scan });
    if !sim.grid_mob_columns.iter().any(|c| c.id == mob_id) {
        sim.grid_mob_columns.push(GridMobColumn { id: mob_id, letter, color, mob_type: mob_type.to_string() });
        sort_mob_columns(&mut sim.grid_mob_columns);
    }
}

// ─── Mob attack ───
fn mob_attack(sim: &mut SimState, mob_idx: usize, tick: i32, _loadout: &Loadout) {
    let blocked = sim.region.blocked.clone();
    let player_x = sim.player.x;
    let player_y = sim.player.y;

    if sim.mobs[mob_idx].dead || sim.mobs[mob_idx].dying > 0 || sim.mobs[mob_idx].stunned > 0 { return; }

    let mob = &mut sim.mobs[mob_idx];
    mob.had_los = mob.has_los;
    mob.has_los = mob_has_los(&blocked, mob.x, mob.y, mob.size, mob.range, player_x, player_y);

    let has_flicker = mob.has_flicker;
    let is_blob = mob.is_blob;
    let has_los = mob.has_los;
    let had_los = mob.had_los;
    let atk_delay = mob.attack_delay;
    let atk_speed = mob.atk_speed;
    let _mob_x = mob.x;
    let _mob_y = mob.y;
    let _mob_size = mob.size;
    let mob_id = mob.id;
    let _mob_type = mob.mob_type.clone();

    // Flicker (mager)
    if has_flicker {
        mob.flickering = atk_delay == 1 && has_los;
        if !has_los || atk_delay > 0 || is_under_mob(mob, player_x, player_y) { return; }

        if rng::random() < 0.1 && !sim.dead_mobs.is_empty() {
            let mut to_res = sim.dead_mobs.remove(0);
            to_res.revived_once = true;
            to_res.hp = to_res.max_hp / 2;
            to_res.dead = false; to_res.dying = -1;
            to_res.pending_removal_tick = None; to_res.corpse_removal_tick = None;
            to_res.attack_delay = to_res.atk_speed + 1; to_res.stunned = 0; to_res.frozen = 0;
            let loc = find_respawn_location(to_res.size, &sim.region, &sim.mobs);
            to_res.x = loc.0; to_res.y = loc.1;
            to_res.aggro_target = Some("player".to_string());
            let res_id = to_res.id;
            let res_letter = to_res.letter;
            let res_color = to_res.color.clone();
            let res_type = to_res.mob_type.clone();
            if !sim.mobs.iter().any(|m| m.id == res_id) {
                if !sim.grid_mob_columns.iter().any(|c| c.id == res_id) {
                    sim.grid_mob_columns.push(GridMobColumn { id: res_id, letter: res_letter, color: res_color, mob_type: res_type.clone() });
                    sort_mob_columns(&mut sim.grid_mob_columns);
                }
                sim.mobs.push(to_res);
            }
            sim.mobs[mob_idx].attack_delay = atk_speed * 2;
            sim.tick_events.push(TickEvent {
                tick, mob_type: "mager".to_string(),
                detail: "Mager resurrected a mob!".to_string(),
                mob_id, is_hit: false, is_scan: false, is_attack: false,
                is_player_attack: false, is_resurrect: true, hit_tick: 0, style: String::new(),
            });
            return;
        }

        fire_attack(sim, mob_idx, tick);
        sim.mobs[mob_idx].attack_delay = atk_speed;
        return;
    }

    // Blob
    if is_blob {
        if !has_los && sim.mobs[mob_idx].blob_scan_prayer.is_none() { return; }

        if has_los && (!had_los || (sim.mobs[mob_idx].blob_scan_prayer.is_none() && atk_delay <= 0)) {
            sim.mobs[mob_idx].blob_scan_prayer = Some("scanned".to_string());
            sim.mobs[mob_idx].attack_delay = atk_speed;
            let style = if rng::random() < 0.5 { "magic" } else { "range" };
            sim.mobs[mob_idx].current_style = Some(style.to_string());
            sim.tick_events.push(TickEvent {
                tick, mob_type: "blob".to_string(),
                detail: format!("Blob SCAN (id:{}) → {}", mob_id, style),
                mob_id, is_hit: false, is_scan: true, is_attack: false,
                is_player_attack: false, is_resurrect: false, hit_tick: 0,
                style: style.to_string(),
            });
            record_tick_hit(sim, tick, mob_id, "blob", &style, true);
            return;
        }

        if sim.mobs[mob_idx].blob_scan_prayer.is_some() && atk_delay <= 0 {
            fire_attack(sim, mob_idx, tick);
            sim.mobs[mob_idx].blob_scan_prayer = None;
            sim.mobs[mob_idx].attack_delay = atk_speed;
            return;
        }
        return;
    }

    // Normal mob
    if !has_los || atk_delay > 0 || is_under_mob(&sim.mobs[mob_idx], player_x, player_y) { return; }
    fire_attack(sim, mob_idx, tick);
    sim.mobs[mob_idx].attack_delay = atk_speed;
}

fn fire_attack(sim: &mut SimState, mob_idx: usize, tick: i32) {
    let player_x = sim.player.x;
    let player_y = sim.player.y;
    let mob = &sim.mobs[mob_idx];
    let mob_type = mob.mob_type.clone();
    let mob_id = mob.id;
    let mob_x = mob.x;
    let mob_y = mob.y;
    let mob_size = mob.size;

    let current_style = mob.current_style.clone();
    let style_str = mob.style.clone();
    let mut final_style = current_style.as_deref().unwrap_or(&style_str).to_string();
    if final_style == "blob" { final_style = current_style.unwrap_or_else(|| "magic".to_string()); }

    if can_use_secondary_melee(&mob_type, mob_x, mob_y, mob_size, player_x, player_y) && rng::random() < 0.5 {
        final_style = "melee".to_string();
    }

    let delay = monster_projectile_delay(&mob_type, &final_style, player_x, player_y, mob_x, mob_y, mob_size);

    sim.player.incoming_projectiles.push(IncomingProjectile {
        delay: delay + 1, damage: 0,
        mob_type: mob_type.clone(), mob_id,
        style: final_style.clone(), fire_tick: tick,
    });

    // Set last_attacker
    if sim.player.aggro.is_none() || sim.player.aggro.map_or(true, |a| {
        sim.mobs.get(a).map_or(true, |am| am.dead || am.id == mob_id)
    }) {
        sim.player.last_attacker = Some(mob_idx);
    }

    record_tick_hit(sim, tick, mob_id, &mob_type, &final_style, false);
    sim.tick_events.push(TickEvent {
        tick, mob_type: mob_type.clone(),
        detail: format!("{} attacks ({}), pray T{}", mob_type, final_style, tick),
        mob_id, is_hit: false, is_scan: false, is_attack: true,
        is_player_attack: false, is_resurrect: false, hit_tick: tick + delay,
        style: final_style,
    });
}

fn move_mob_action(sim: &mut SimState, mob_idx: usize) {
    let blocked = sim.region.blocked.clone();
    let player_x = sim.player.x;
    let player_y = sim.player.y;
    let entities = sim.region.entities.clone();
    let player_aggro_val = sim.player.aggro;

    if sim.mobs[mob_idx].dead || sim.mobs[mob_idx].dying > 0 { return; }

    // Extract all mutable state we need
    let has_dig = sim.mobs[mob_idx].has_dig;
    let dig_timer = sim.mobs[mob_idx].dig_timer;

    // Dig mechanic
    if has_dig && dig_timer > 0 {
        sim.mobs[mob_idx].dig_timer -= 1;
        if sim.mobs[mob_idx].dig_timer == 0 {
            if let Some((dx, dy)) = sim.mobs[mob_idx].dig_location {
                sim.mobs[mob_idx].x = dx;
                sim.mobs[mob_idx].y = dy;
            }
            sim.mobs[mob_idx].attack_delay = 6;
            sim.mobs[mob_idx].frozen = 2;
            sim.mobs[mob_idx].dig_location = None;
            if player_aggro_val == Some(mob_idx) { sim.player.aggro = None; }
        }
        return;
    }

    // Compute LOS
    let mob_clone = sim.mobs[mob_idx].clone();
    let had_los = mob_clone.has_los;
    let has_los = mob_has_los(&blocked, mob_clone.x, mob_clone.y, mob_clone.size, mob_clone.range, player_x, player_y);

    sim.mobs[mob_idx].had_los = had_los;
    sim.mobs[mob_idx].has_los = has_los;

    let no_los_ticks = if has_los { 0 } else { mob_clone.no_los_ticks + 1 };
    sim.mobs[mob_idx].no_los_ticks = no_los_ticks;

    if has_los || mob_clone.frozen > 0 { return; }

    if has_dig && !has_los && dig_timer == 0 {
        if (mob_clone.attack_delay <= -38 && rng::random() < 0.1) || mob_clone.attack_delay <= -50 {
            start_dig_internal(&mut sim.mobs, mob_idx, player_x, player_y, &entities);
            return;
        }
    }

    let dx = mob_clone.x + (player_x - mob_clone.x).signum();
    let dy = mob_clone.y + (player_y - mob_clone.y).signum();

    if collision_math(mob_clone.x, mob_clone.y, mob_clone.size, player_x, player_y, 1) { return; }
    else if collision_math(dx, dy, mob_clone.size, player_x, player_y, 1) { return; }

    if mob_clone.attack_delay > mob_clone.atk_speed { return; }

    let x_off = dx - mob_clone.x;
    let y_off = mob_clone.y - dy;

    // Now compute movement possibilities using immutable borrows
    let both = can_move_tiles_single(&sim.mobs, mob_idx, x_off, y_off, &sim.region);
    let can_x = if !both && x_off != 0 { can_move_tiles_single(&sim.mobs, mob_idx, x_off, 0, &sim.region) } else { false };
    let can_y = if !both && !can_x && y_off != 0 { can_move_tiles_single(&sim.mobs, mob_idx, 0, y_off, &sim.region) } else { false };

    // Apply
    if both { sim.mobs[mob_idx].x = dx; sim.mobs[mob_idx].y = dy; }
    else if can_x { sim.mobs[mob_idx].x = dx; }
    else if can_y { sim.mobs[mob_idx].y = dy; }
}

fn can_move_tiles_single(mobs: &[Mob], mob_idx: usize, x_off: i32, y_off: i32, region: &Region) -> bool {
    if x_off == 0 && y_off == 0 { return true; }
    let mob = &mobs[mob_idx];
    let s = mob.size;
    let dx = x_off;
    let dy = -y_off;
    let nx = mob.x + dx;
    let ny = mob.y + dy;
    let is_nib = mob.mob_type == "nibbler";

    if dx == -1 {
        for i in 0..s {
            let idx = ((nx << 6) | (ny - i)) as usize;
            if idx < BLOCKED_GRID_SIZE && region.blocked[idx] != 0 { return false; }
            if !is_nib && collides_with_mobs(nx, ny - i, 1, mobs, Some(mob.id), true).is_some() { return false; }
        }
    } else if dx == 1 {
        let rx = nx + s - 1;
        for i in 0..s {
            let idx = ((rx << 6) | (ny - i)) as usize;
            if idx < BLOCKED_GRID_SIZE && region.blocked[idx] != 0 { return false; }
            if !is_nib && collides_with_mobs(rx, ny - i, 1, mobs, Some(mob.id), true).is_some() { return false; }
        }
    }
    if dy == 1 {
        for i in 0..s {
            let idx = (((nx + i) << 6) | ny) as usize;
            if idx < BLOCKED_GRID_SIZE && region.blocked[idx] != 0 { return false; }
            if !is_nib && collides_with_mobs(nx + i, ny, 1, mobs, Some(mob.id), true).is_some() { return false; }
        }
    } else if dy == -1 {
        let by = ny - s + 1;
        for i in 0..s {
            let idx = (((nx + i) << 6) | by) as usize;
            if idx < BLOCKED_GRID_SIZE && region.blocked[idx] != 0 { return false; }
            if !is_nib && collides_with_mobs(nx + i, by, 1, mobs, Some(mob.id), true).is_some() { return false; }
        }
    }
    true
}

/// Public dig starter (used by headless too)
pub fn start_dig_internal(mobs: &mut [Mob], mob_idx: usize, px: i32, py: i32, entities: &[(i32, i32, i32)]) {
    let s = mobs[mob_idx].size;
    mobs[mob_idx].frozen = 6;
    mobs[mob_idx].dig_timer = 6;

    let candidates = [(px - s + 1, py + s - 1), (px, py), (px - s + 1, py), (px, py + s - 1), (px - 1, py + 1)];
    for &(cx, cy) in &candidates {
        if !collides_with_entities(cx, cy, s, entities) {
            mobs[mob_idx].dig_location = Some((cx, cy));
            return;
        }
    }
}

// ─── Move player ───
fn move_player_action(sim: &mut SimState) {
    let aggro_idx = match sim.player.aggro {
        Some(i) if i < sim.mobs.len() => i,
        _ => { sim.player.aggro = None; return; }
    };

    let target_dead = sim.mobs[aggro_idx].dead || sim.mobs[aggro_idx].dying > 0 || sim.mobs[aggro_idx].pending_removal_tick.is_some();
    if target_dead { sim.player.aggro = None; return; }

    let target = &sim.mobs[aggro_idx];
    let dist = dist_to_mob(sim.player.x, sim.player.y, target.x, target.y, target.size);
    if dist <= sim.player.range
        && player_has_los(&sim.region.blocked, sim.player.x, sim.player.y, target.x, target.y, target.size, sim.player.range)
    { return; }

    let dest = match get_closest_face_tile(&sim.region.blocked, target.x, target.y, target.size, sim.player.x, sim.player.y) {
        Some(d) => d, None => return,
    };

    let step1 = match osrs_walk_step(&sim.region.blocked, sim.player.x, sim.player.y, dest.0, dest.1) {
        Some(s) => s, None => return,
    };
    sim.player.x = step1.0;
    sim.player.y = step1.1;
    if sim.player.x == dest.0 && sim.player.y == dest.1 { return; }
    if let Some(step2) = osrs_walk_step(&sim.region.blocked, sim.player.x, sim.player.y, dest.0, dest.1) {
        sim.player.x = step2.0;
        sim.player.y = step2.1;
    }
}

fn player_attack_action(sim: &mut SimState, tick: i32, loadout: &Loadout) {
    let aggro_idx = match sim.player.aggro {
        Some(i) if i < sim.mobs.len() => i,
        _ => { sim.player.aggro = None; return; }
    };

    if sim.player.attack_delay > 0 { return; }
    if sim.mobs[aggro_idx].pending_removal_tick.is_some() { return; }

    // Clone target data so we don't hold a borrow
    let target_x = sim.mobs[aggro_idx].x;
    let target_y = sim.mobs[aggro_idx].y;
    let target_size = sim.mobs[aggro_idx].size;
    let target_mob_type = sim.mobs[aggro_idx].mob_type.clone();
    let target_id = sim.mobs[aggro_idx].id;

    if !player_has_los(&sim.region.blocked, sim.player.x, sim.player.y, target_x, target_y, target_size, loadout.range) { return; }

    let delay = player_projectile_delay(loadout.atk_speed, loadout.is_blood_barrage, sim.player.x, sim.player.y, target_x, target_y, target_size);

    let acc_arr = loadout.player_acc.iter()
        .find(|(t, _)| *t == target_mob_type)
        .map(|(_, a)| a).unwrap_or(&[0.5, 0.5]);
    let acc = if sim.player.last_hit { acc_arr[0] } else { acc_arr[1] };
    let hit = rng::random() < acc;
    let dmg = if hit { sim.player.last_hit = true; (rng::random() * (loadout.max_hit as f64 + 1.0)) as i32 }
    else { sim.player.last_hit = false; 0 };

    sim.mobs[aggro_idx].incoming_projectiles.push(IncomingProjectile {
        delay, damage: dmg, mob_type: "player".to_string(), mob_id: -1,
        style: "player".to_string(), fire_tick: tick,
    });

    // Blood barrage
    if loadout.is_blood_barrage && dmg > 0 {
        if sim.player.hp < sim.player.max_hp {
            sim.player.hp = sim.player.max_hp.min(sim.player.hp + (dmg as f64 * 0.25) as i32);
        }
        let aoe = [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)];
        let mut hc = 1;

        for &(ox, oy) in &aoe {
            if hc >= 9 { break; }
            let ax = target_x + ox; let ay = target_y + oy;
            // Collect mob indices that match this position
            let aoe_targets: Vec<usize> = (0..sim.mobs.len())
                .filter(|&mi| mi != aggro_idx
                    && !sim.mobs[mi].dead && sim.mobs[mi].dying <= 0
                    && sim.mobs[mi].x == ax && sim.mobs[mi].y == ay)
                .collect();
            for mi in aoe_targets {
                hc += 1;
                let aoe_mob_type = sim.mobs[mi].mob_type.clone();
                let s_acc = loadout.player_acc.iter()
                    .find(|(t, _)| *t == aoe_mob_type)
                    .map(|(_, a)| if sim.player.last_hit { a[0] } else { a[1] })
                    .unwrap_or(0.5);
                let s_hit = rng::random() < s_acc;
                let s_dmg = if s_hit { (rng::random() * (loadout.max_hit as f64 + 1.0)) as i32 } else { 0 };
                let aoe_x = sim.mobs[mi].x;
                let aoe_y = sim.mobs[mi].y;
                let aoe_size = sim.mobs[mi].size;
                let s_delay = player_projectile_delay(loadout.atk_speed, loadout.is_blood_barrage, sim.player.x, sim.player.y, aoe_x, aoe_y, aoe_size);
                sim.mobs[mi].incoming_projectiles.push(IncomingProjectile {
                    delay: s_delay, damage: s_dmg,
                    mob_type: "player".to_string(), mob_id: -1,
                    style: "player".to_string(), fire_tick: tick,
                });
                if s_dmg > 0 && sim.player.hp < sim.player.max_hp {
                    sim.player.hp = sim.player.max_hp.min(sim.player.hp + (s_dmg as f64 * 0.25) as i32);
                }
                if hc >= 9 { break; }
            }
        }
    }

    sim.player.attack_delay = loadout.atk_speed;
    sim.tick_events.push(TickEvent {
        tick, mob_type: "player-atk".to_string(),
        detail: format!("Player → {} #{}, {}dmg hits T{}", target_mob_type, target_id, dmg, tick + delay),
        mob_id: target_id, is_hit: false, is_scan: false, is_attack: false,
        is_player_attack: true, is_resurrect: false, hit_tick: tick + delay,
        style: String::new(),
    });
}

// ─── Full tick ───
pub fn simulate_tick(sim: &mut SimState, loadout: &Loadout, active_prayer_seq: &[Option<String>; 4]) -> bool {
    sim.tick += 1;
    let tick = sim.tick;

    process_corpse_expiry(&mut sim.mobs, tick);
    process_pending_deaths(
        &mut sim.mobs, &mut sim.dead_mobs,
        &mut sim.player.aggro, &mut sim.player.last_attacker,
        tick, &mut sim.delayed_bloblet_spawns, &mut sim.tick_events,
    );
    process_delayed_spawns(sim, tick);

    // Recoil queue
    if !sim.player.recoil_queue.is_empty() {
        let mut rem = Vec::new();
        for r in &sim.player.recoil_queue {
            if r.tick <= tick {
                let mob_id = r.mob_id;
                let dmg = r.damage;
                let source = r.source.clone();
                if let Some(mob) = sim.mobs.iter_mut().find(|m| m.id == mob_id && !m.dead && m.dying <= 0 && m.pending_removal_tick.is_none()) {
                    if mob.dying == -1 {
                        mob.hp -= dmg;
                        if mob.hp <= 0 { mark_mob_for_proj_removal(mob, tick); }
                        sim.tick_events.push(TickEvent {
                            tick, mob_type: mob.mob_type.clone(),
                            detail: format!("{} recoil {} → {} #{}", source, dmg, mob.mob_type, mob.id),
                            mob_id, is_hit: true, is_scan: false, is_attack: false,
                            is_player_attack: false, is_resurrect: false, hit_tick: 0, style: String::new(),
                        });
                    }
                }
            } else { rem.push(r.clone()); }
        }
        sim.player.recoil_queue = rem;
    }

    // Collect indices of mobs to process (avoid holding immutable + mutable refs)
    let mob_indices: Vec<usize> = (0..sim.mobs.len()).collect();

    // Move mobs
    for &i in &mob_indices {
        if sim.mobs[i].dead || sim.mobs[i].dying > 0 { continue; }
        if sim.mobs[i].stunned > 0 { sim.mobs[i].stunned -= 1; continue; }
        if sim.mobs[i].frozen > 0 { sim.mobs[i].frozen -= 1; continue; }
        move_mob_action(sim, i);
    }

    // Mob attacks
    let loadout_clone = loadout.clone();
    for &i in &mob_indices {
        if sim.mobs[i].dead || sim.mobs[i].dying > 0 { continue; }
        if sim.mobs[i].stunned > 0 { continue; }
        sim.mobs[i].attack_delay -= 1;
        mob_attack(sim, i, tick, &loadout_clone);
    }

    // Process mob projectiles
    process_mob_projectiles(&mut sim.mobs, tick);

    // Process player projectiles
    process_player_projectiles(&sim.mobs.clone(), &mut sim.player, tick, active_prayer_seq, &mut sim.tick_events, loadout);

    // Player movement + attack
    sim.player.attack_delay -= 1;
    move_player_action(sim);
    player_attack_action(sim, tick, loadout);

    sim.mobs.iter().all(|m| m.dead)
}
