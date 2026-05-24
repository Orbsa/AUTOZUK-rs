use crate::constants::*;
use crate::geometry::*;
use crate::region::*;
use crate::types::*;
use crate::rng;

/// Mark mob for projectile removal
pub fn hl_mark_for_removal(mob: &mut Mob, tick: i32) {
    if mob.dead { return; }
    mob.hp = 0;
    match mob.pending_removal_tick {
        None => {
            mob.pending_removal_tick = Some(tick + 1);
            mob.dying_start_tick = tick;
        }
        Some(t) if t > tick + 1 => {
            mob.pending_removal_tick = Some(tick + 1);
            mob.dying_start_tick = tick;
        }
        _ => {}
    }
}

/// Process corpse expiry for all mobs
fn hl_process_corpse_expiry(mobs: &mut [Mob], tick: i32) {
    for mob in mobs.iter_mut() {
        if mob.dead || mob.dying <= 0 { continue; }
        let remain = mob.corpse_removal_tick.unwrap_or(tick) - tick;
        if remain <= 0 {
            mob.dead = true;
            mob.dying = 0;
            mob.corpse_removal_tick = None;
            mob.pending_removal_tick = None;
        } else {
            mob.dying = remain;
        }
    }
}

/// Process pending mob deaths, return list of death events
fn hl_process_pending_deaths(mobs: &mut [Mob], dead_mobs: &mut Vec<Mob>, player_aggro: &mut Option<usize>, player_last_attacker: &mut Option<usize>, tick: i32) -> Vec<DeathEvent> {
    let mut events = Vec::new();
    for i in 0..mobs.len() {
        if mobs[i].dead || mobs[i].dying > 0 { continue; }
        let prt = mobs[i].pending_removal_tick;
        if let Some(t) = prt {
            if t <= tick {
                mobs[i].pending_removal_tick = None;
                mobs[i].dying = DEATH_ANIM_TICKS;
                mobs[i].corpse_removal_tick = Some(tick + DEATH_ANIM_TICKS);
                let is_blob = mobs[i].is_blob;
                let mob_type = mobs[i].mob_type.clone();
                let revived_once = mobs[i].revived_once;

                if is_blob {
                    let blob = mobs[i].clone();
                    events.push(DeathEvent::BlobDeath { blob, spawn_tick: tick + 1 });
                }
                if !mob_type.starts_with("bloblet") && mob_type != "nibbler" && !revived_once {
                    dead_mobs.push(mobs[i].clone());
                }
                if *player_aggro == Some(i) { *player_aggro = None; }
                if *player_last_attacker == Some(i) { *player_last_attacker = None; }
            }
        }
    }
    events
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
enum DeathEvent {
    BlobDeath { blob: Mob, spawn_tick: i32 },
}

/// Process delayed bloblet spawns
fn hl_process_delayed_spawns(mobs: &mut Vec<Mob>, id_counter: &mut i32, delayed: &mut Vec<DelayedBlobletSpawn>, mob_init_hp: &mut std::collections::HashMap<i32, (i32, String)>, mob_map: &mut std::collections::HashMap<i32, Mob>, tick: i32) {
    if delayed.is_empty() { return; }
    let mut keep = Vec::new();
    let items: Vec<_> = delayed.drain(..).collect();
    for item in items {
        if item.tick <= tick {
            hl_spawn_bloblets(mobs, id_counter, &item.blob, mob_init_hp, mob_map);
        } else {
            keep.push(item);
        }
    }
    *delayed = keep;
}

fn hl_spawn_bloblets(mobs: &mut Vec<Mob>, id_counter: &mut i32, blob: &Mob, mob_init_hp: &mut std::collections::HashMap<i32, (i32, String)>, mob_map: &mut std::collections::HashMap<i32, Mob>) {
    let mut make = |mob_type: &str, x: i32, y: i32| -> Option<Mob> {
        let mut m = crate::types::create_mob(mob_type, x, y, *id_counter)?;
        *id_counter += 1;
        m.stunned = 0; m.frozen = 1; m.attack_delay = 4;
        m.parent_blob_id = Some(blob.id);
        mob_init_hp.insert(m.id, (m.hp, m.mob_type.clone()));
        mob_map.insert(m.id, m.clone());
        Some(m)
    };

    if let Some(bm) = make("bloblet_mage", blob.x + 2, blob.y - 2) { mobs.push(bm); }
    if let Some(br) = make("bloblet_range", blob.x + 1, blob.y - 1) { mobs.push(br); }
    if let Some(bx) = make("bloblet_melee", blob.x, blob.y) { mobs.push(bx); }
}

/// Fire attack from mob to player. `mob_idx` is the index in the mobs vec.
fn hl_fire_attack(
    mobs: &[Mob],
    mob_idx: usize,
    player: &mut Player,
    tick: i32,
    style_override: Option<&str>,
    scan_tick: i32,
    attacks: &mut Vec<AttackRecord>,
    loadout: &Loadout,
) {
    let mob = &mobs[mob_idx];
    let (style, mut is_blob) = match style_override {
        Some("blob_attack") => (None, true),
        Some(s) => (Some(s.to_string()), false),
        None => {
            let s = mob.current_style.as_deref().unwrap_or(&mob.style);
            if s == "blob" {
                (Some(mob.current_style.clone().unwrap_or_else(|| "magic".to_string())), false)
            } else {
                (Some(s.to_string()), false)
            }
        }
    };

    let mut final_style = if is_blob {
        mob.current_style.clone().unwrap_or_else(|| "magic".to_string())
    } else {
        style.clone().unwrap_or_else(|| "magic".to_string())
    };

    let mut proj_style = final_style.clone();

    if can_use_secondary_melee(&mob.mob_type, mob.x, mob.y, mob.size, player.x, player.y)
        && rng::random() < 0.5
    {
        proj_style = "melee".to_string();
        final_style = "melee".to_string();
        is_blob = false; // blob secondary melee is a normal melee attack
    }

    let delay = monster_projectile_delay(&mob.mob_type, &proj_style, player.x, player.y, mob.x, mob.y, mob.size);
    let edge_dist = dist_to_mob(player.x, player.y, mob.x, mob.y, mob.size);

    // Resolve monster attack stats for damage calculation
    let (acc, max_hit) = resolve_monster_atk_for_record(loadout, &mob.mob_type, &proj_style);

    player.incoming_projectiles.push(IncomingProjectile {
        delay: delay + 1, damage: 0,
        mob_type: mob.mob_type.clone(), mob_id: mob.id,
        style: proj_style.clone(), fire_tick: tick,
    });

    attacks.push(AttackRecord {
        tick,
        is_player_attack: false, player_dmg: 0,
        target_mob_id: 0, target_mob_type: String::new(),
        hit_tick: tick + delay,
        is_revive: false, revive_hp: 0,
        mob_id: mob.id, mob_type: mob.mob_type.clone(),
        is_scan: false,
        scan_tick: if is_blob { scan_tick } else { -1 },
        acc_roll: rng::random(), dmg_roll: rng::random(),
        style: if is_blob { None } else { Some(final_style) },
        dist_at_fire: edge_dist,
        // For blob attacks, acc/max_hit are resolved dynamically during damage calc
        // because the actual style depends on the player's prayer at scan time
        acc: if is_blob { 0.0 } else { acc },
        max_hit: if is_blob { 0 } else { max_hit },
    });
}

/// Resolve monster accuracy and max hit for a given mob type + attack style
pub fn resolve_monster_atk_for_record(loadout: &Loadout, mob_type: &str, style: &str) -> (f64, i32) {
    for (mt, kind) in &loadout.monster_atk {
        if *mt == mob_type {
            return match kind {
                MonsterAtkKind::Simple(s) => (s.acc, s.max),
                MonsterAtkKind::Blob(b) => {
                    if style == "magic" { (b.mage.acc, b.mage.max) }
                    else if style == "range" { (b.range.acc, b.range.max) }
                    else { (b.melee.acc, b.melee.max) }
                }
                MonsterAtkKind::Ranger(r) => {
                    if style == "melee" {
                        if let Some(ref m) = r.melee { (m.acc, m.max) }
                        else { (r.acc, r.max) }
                    } else {
                        (r.acc, r.max)
                    }
                }
            };
        }
    }
    (0.5, 20) // fallback
}

/// Move mob at index
fn hl_move_mob(mobs: &mut [Mob], mob_idx: usize, blocked: &[u8], px: i32, py: i32, entities: &[(i32, i32, i32)], player_aggro: &mut Option<usize>) {
    let mob = &mobs[mob_idx];
    if mob.dead || mob.dying > 0 { return; }

    let mut mx = mob.x;
    let mut my = mob.y;
    let mut atk_delay = mob.attack_delay;
    let mut frozen = mob.frozen;
    let no_los_ticks = mob.no_los_ticks;
    let mut dig_timer = mob.dig_timer;
    let mut dig_location = mob.dig_location;
    let has_dig = mob.has_dig;
    let atk_speed = mob.atk_speed;
    let size = mob.size;
    let range = mob.range;

    // Dig mechanic
    if has_dig && dig_timer > 0 {
        dig_timer -= 1;
        if dig_timer == 0 {
            if let Some((dx, dy)) = dig_location {
                mx = dx; my = dy;
            }
            atk_delay = 6;
            frozen = 2;
            dig_location = None;
            if *player_aggro == Some(mob_idx) { *player_aggro = None; }
        }
        // Apply changes
        let mob = &mut mobs[mob_idx];
        mob.x = mx; mob.y = my;
        mob.attack_delay = atk_delay;
        mob.frozen = frozen;
        mob.dig_timer = dig_timer;
        mob.dig_location = dig_location;
        return;
    }

    let had_los = mob.has_los;
    let has_los = mob_has_los(blocked, mx, my, size, range, px, py);

    let no_los_ticks = if has_los { 0 } else { no_los_ticks + 1 };

    if has_los || frozen > 0 {
        let mob = &mut mobs[mob_idx];
        mob.had_los = had_los;
        mob.has_los = has_los;
        mob.no_los_ticks = no_los_ticks;
        return;
    }

    // Dig initiation
    if has_dig && !has_los && dig_timer == 0 {
        if (atk_delay <= -38 && rng::random() < 0.1) || atk_delay <= -50 {
            crate::simulation::start_dig_internal(mobs, mob_idx, px, py, entities);
            return;
        }
    }

    let dx = mx + (px - mx).signum();
    let dy = my + (py - my).signum();

    if collision_math(mx, my, size, px, py, 1) {
        let mob = &mut mobs[mob_idx];
        mob.had_los = had_los;
        mob.has_los = has_los;
        mob.no_los_ticks = no_los_ticks;
        return;
    } else if collision_math(dx, dy, size, px, py, 1) {
        let mob = &mut mobs[mob_idx];
        mob.had_los = had_los;
        mob.has_los = has_los;
        mob.no_los_ticks = no_los_ticks;
        return;
    }

    if atk_delay > atk_speed {
        let mob = &mut mobs[mob_idx];
        mob.had_los = had_los;
        mob.has_los = has_los;
        mob.no_los_ticks = no_los_ticks;
        return;
    }

    let x_off = dx - mx;
    let y_off = my - dy;

    let both = hl_can_move_single(mobs, mob_idx, x_off, y_off, blocked);
    let can_x = if !both && x_off != 0 { hl_can_move_single(mobs, mob_idx, x_off, 0, blocked) } else { false };
    let can_y = if !both && !can_x && y_off != 0 { hl_can_move_single(mobs, mob_idx, 0, y_off, blocked) } else { false };

    if both { mx = dx; my = dy; }
    else if can_x { mx = dx; }
    else if can_y { my = dy; }

    let mob = &mut mobs[mob_idx];
    mob.x = mx; mob.y = my;
    mob.had_los = had_los;
    mob.has_los = has_los;
    mob.no_los_ticks = no_los_ticks;
}

fn hl_can_move_single(mobs: &[Mob], mob_idx: usize, x_off: i32, y_off: i32, blocked: &[u8]) -> bool {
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
            if idx < BLOCKED_GRID_SIZE && blocked[idx] != 0 { return false; }
            if !is_nib && collides_with_mobs_except(nx, ny - i, 1, mobs, Some(mob.id), true).is_some() { return false; }
        }
    } else if dx == 1 {
        let rx = nx + s - 1;
        for i in 0..s {
            let idx = ((rx << 6) | (ny - i)) as usize;
            if idx < BLOCKED_GRID_SIZE && blocked[idx] != 0 { return false; }
            if !is_nib && collides_with_mobs_except(rx, ny - i, 1, mobs, Some(mob.id), true).is_some() { return false; }
        }
    }
    if dy == 1 {
        for i in 0..s {
            let idx = (((nx + i) << 6) | ny) as usize;
            if idx < BLOCKED_GRID_SIZE && blocked[idx] != 0 { return false; }
            if !is_nib && collides_with_mobs_except(nx + i, ny, 1, mobs, Some(mob.id), true).is_some() { return false; }
        }
    } else if dy == -1 {
        let by = ny - s + 1;
        for i in 0..s {
            let idx = (((nx + i) << 6) | by) as usize;
            if idx < BLOCKED_GRID_SIZE && blocked[idx] != 0 { return false; }
            if !is_nib && collides_with_mobs_except(nx + i, by, 1, mobs, Some(mob.id), true).is_some() { return false; }
        }
    }
    true
}

/// Check collision with mobs (excluding a specific mob)
pub fn collides_with_mobs_except(x: i32, y: i32, s: i32, mobs: &[Mob], exclude_id: Option<i32>, skip_nibblers: bool) -> Option<&Mob> {
    for m in mobs {
        if m.dead || m.dying > 0 { continue; }
        if let Some(ex) = exclude_id {
            if m.id == ex { continue; }
        }
        if skip_nibblers && m.mob_type == "nibbler" { continue; }
        if collision_math(x, y, s, m.x, m.y, m.size) {
            return Some(m);
        }
    }
    None
}

/// Move player (2-step running)
fn hl_move_player(player: &mut Player, target: &Mob, blocked: &[u8]) {
    let dist = dist_to_mob(player.x, player.y, target.x, target.y, target.size);
    if dist <= player.range && player_has_los(blocked, player.x, player.y, target.x, target.y, target.size, player.range) {
        return;
    }
    let dest = match get_closest_face_tile(blocked, target.x, target.y, target.size, player.x, player.y) {
        Some(d) => d, None => return,
    };
    let step1 = match osrs_walk_step(blocked, player.x, player.y, dest.0, dest.1) {
        Some(s) => s, None => return,
    };
    player.x = step1.0;
    player.y = step1.1;
    if player.x == dest.0 && player.y == dest.1 { return; }
    if let Some(step2) = osrs_walk_step(blocked, player.x, player.y, dest.0, dest.1) {
        player.x = step2.0;
        player.y = step2.1;
    }
}

/// Process a single headless tick. Returns true if all mobs are dead.
pub fn hl_tick(state: &mut HeadlessState) -> bool {
    state.tick += 1;
    let t = state.tick;
    let loadout = state.loadout.clone();

    // Phase 1: Corpse expiry and pending deaths
    hl_process_corpse_expiry(&mut state.mobs, t);
    let _death_events = hl_process_pending_deaths(
        &mut state.mobs, &mut state.dead_mobs,
        &mut state.player.aggro, &mut state.player.last_attacker, t,
    );

    // Phase 2: Delayed bloblet spawns
    hl_process_delayed_spawns(
        &mut state.mobs, &mut state.id_counter,
        &mut state.delayed_bloblet_spawns,
        &mut state.mob_init_hp, &mut state.mob_map, t,
    );

    // Phase 3: Move mobs (can access mobs independently via index)
    let blocked = state.region.blocked.clone();
    let px = state.player.x;
    let py = state.player.y;
    let entities = state.region.entities.clone();

    for i in 0..state.mobs.len() {
        if state.mobs[i].dead || state.mobs[i].dying > 0 { continue; }
        if state.mobs[i].stunned > 0 { state.mobs[i].stunned -= 1; continue; }
        if state.mobs[i].frozen > 0 { state.mobs[i].frozen -= 1; continue; }
        hl_move_mob(&mut state.mobs, i, &blocked, px, py, &entities, &mut state.player.aggro);
    }

    // Phase 4: Mob attacks — snapshot mob data, then fire attacks
    let mob_snapshots: Vec<(usize, MobSnapshot)> = state.mobs.iter().enumerate()
        .filter_map(|(i, m)| {
            if m.dead || m.dying > 0 || m.stunned > 0 { return None; }
            Some((i, MobSnapshot {
                has_flicker: m.has_flicker,
                is_blob: m.is_blob,
                flickering: m.flickering,
                has_los: m.has_los,
                had_los: m.had_los,
                attack_delay: m.attack_delay - 1, // decrement
                blob_scan_prayer: m.blob_scan_prayer.clone(),
                current_style: m.current_style.clone(),
                style: m.style.clone(),
                atk_speed: m.atk_speed,
                size: m.size,
                range: m.range,
                x: m.x, y: m.y,
                id: m.id,
                mob_type: m.mob_type.clone(),
            }))
        })
        .collect();

    // Apply attack delay decrements
    for (i, _) in &mob_snapshots {
        state.mobs[*i].attack_delay -= 1;
    }

    // Process mob attacks using snapshots
    for (i, snap) in &mob_snapshots {
        let idx = *i;
        // Update LOS
        state.mobs[idx].had_los = state.mobs[idx].has_los;
        state.mobs[idx].has_los = mob_has_los(&blocked, snap.x, snap.y, snap.size, snap.range, px, py);

        // Extract values we need (avoid holding borrow)
        let mob_has_los = state.mobs[idx].has_los;
        let mob_atk_delay = state.mobs[idx].attack_delay;
        let mob_had_los = state.mobs[idx].had_los;
        let mob_x = state.mobs[idx].x;
        let mob_y = state.mobs[idx].y;
        let mob_size = state.mobs[idx].size;

        if snap.has_flicker {
            state.mobs[idx].flickering = mob_atk_delay == 1 && mob_has_los;
            if !mob_has_los || mob_atk_delay > 0 || is_under_mob_at(mob_x, mob_y, mob_size, px, py) { continue; }

            if rng::random() < 0.1 && !state.dead_mobs.is_empty() {
                // Resurrection
                let mut to_res = state.dead_mobs.remove(0);
                to_res.revived_once = true;
                let revive_hp = to_res.max_hp / 2;
                to_res.hp = revive_hp;
                to_res.dead = false;
                to_res.dying = -1;
                to_res.pending_removal_tick = None;
                to_res.corpse_removal_tick = None;
                to_res.attack_delay = to_res.atk_speed + 1;
                to_res.stunned = 0;
                to_res.frozen = 0;
                let loc = find_respawn_location(to_res.size, &state.region, &state.mobs);
                to_res.x = loc.0;
                to_res.y = loc.1;
                let res_id = to_res.id;
                let res_type = to_res.mob_type.clone();
                if !state.mobs.iter().any(|m| m.id == res_id) {
                    state.mobs.push(to_res);
                }
                state.mobs[idx].attack_delay = state.mobs[idx].atk_speed * 2;
                state.attacks.push(AttackRecord {
                    tick: t,
                    is_player_attack: false, player_dmg: 0,
                    target_mob_id: 0, target_mob_type: String::new(),
                    hit_tick: 0,
                    is_revive: true, revive_hp,
                    mob_id: res_id, mob_type: res_type,
                    is_scan: false, scan_tick: -1,
                    acc_roll: 0.0, dmg_roll: 0.0,
                    style: None, dist_at_fire: 0, acc: 0.0, max_hit: 0,
                });
                continue;
            }

            hl_fire_attack(&state.mobs, idx, &mut state.player, t, None, -1, &mut state.attacks, &state.loadout);
            state.mobs[idx].attack_delay = state.mobs[idx].atk_speed;
            // Set last_attacker
            if state.player.aggro.is_none() || state.player.aggro.map_or(true, |a| {
                state.mobs.get(a).map_or(true, |am| am.dead || am.id == state.mobs[idx].id)
            }) {
                state.player.last_attacker = Some(idx);
            }
            continue;
        }

        if snap.is_blob {
            if !mob_has_los && state.mobs[idx].blob_scan_prayer.is_none() { continue; }

            if mob_has_los && (!mob_had_los || (state.mobs[idx].blob_scan_prayer.is_none() && mob_atk_delay <= 0)) {
                state.mobs[idx].blob_scan_prayer = Some("scanned".to_string());
                state.mobs[idx].attack_delay = snap.atk_speed;
                let style: String = if rng::random() < 0.5 { "magic".to_string() } else { "range".to_string() };
                state.mobs[idx].current_style = Some(style);
                state.attacks.push(AttackRecord {
                    tick: t,
                    is_player_attack: false, player_dmg: 0,
                    target_mob_id: 0, target_mob_type: String::new(),
                    hit_tick: 0, is_revive: false, revive_hp: 0,
                    mob_id: state.mobs[idx].id, mob_type: "blob".to_string(),
                    is_scan: true, scan_tick: t,
                    acc_roll: 0.0, dmg_roll: 0.0,
                    style: None, dist_at_fire: 0, acc: 0.0, max_hit: 0,
                });
                continue;
            }

            if state.mobs[idx].blob_scan_prayer.is_some() && mob_atk_delay <= 0 {
                let scan_tick = t - 3;
                hl_fire_attack(&state.mobs, idx, &mut state.player, t, Some("blob_attack"), scan_tick, &mut state.attacks, &state.loadout);
                state.mobs[idx].blob_scan_prayer = None;
                state.mobs[idx].attack_delay = snap.atk_speed;
                if state.player.aggro.is_none() || state.player.aggro.map_or(true, |a| {
                    state.mobs.get(a).map_or(true, |am| am.dead || am.id == state.mobs[idx].id)
                }) {
                    state.player.last_attacker = Some(idx);
                }
                continue;
            }
            continue;
        }

        // Normal mob attack
        if !mob_has_los || mob_atk_delay > 0 || is_under_mob_at(mob_x, mob_y, mob_size, px, py) { continue; }
        hl_fire_attack(&state.mobs, idx, &mut state.player, t, None, -1, &mut state.attacks, &state.loadout);
        state.mobs[idx].attack_delay = snap.atk_speed;
        if state.player.aggro.is_none() || state.player.aggro.map_or(true, |a| {
            state.mobs.get(a).map_or(true, |am| am.dead || am.id == state.mobs[idx].id)
        }) {
            state.player.last_attacker = Some(idx);
        }
    }

    // Phase 5: Process incoming projectiles on mobs
    for i in 0..state.mobs.len() {
        if state.mobs[i].dead || state.mobs[i].dying > 0 { continue; }
        let projs: Vec<IncomingProjectile> = state.mobs[i].incoming_projectiles.drain(..).collect();
        let mut rem = Vec::new();
        let mut should_mark = false;
        for mut p in projs {
            p.delay -= 1;
            if p.delay <= 0 {
                if state.mobs[i].pending_removal_tick.is_none() {
                    state.mobs[i].hp -= p.damage;
                    if state.mobs[i].hp <= 0 { should_mark = true; }
                }
            } else {
                rem.push(p);
            }
        }
        state.mobs[i].incoming_projectiles = rem;
        if should_mark {
            hl_mark_for_removal(&mut state.mobs[i], t);
        }
    }

    // Phase 6: Process player incoming projectiles
    {
        let mut rem = Vec::new();
        let mut arrived = Vec::new();
        for p in &state.player.incoming_projectiles {
            let mut p = p.clone();
            p.delay -= 1;
            if p.delay <= 0 { arrived.push(p); }
            else { rem.push(p); }
        }

        if state.player.auto_retaliate && !arrived.is_empty() {
            let should_retal = state.player.aggro.is_none() || state.player.aggro.map_or(true, |a| {
                state.mobs.get(a).map_or(true, |m| m.dead || (m.dying > 0 && t > m.dying_start_tick))
            });
            if should_retal {
                if let Some(la) = state.player.last_attacker {
                    if la < state.mobs.len() {
                        let target = &state.mobs[la];
                        if !target.dead && target.dying == -1 && target.pending_removal_tick.is_none() {
                            state.player.aggro = Some(la);
                            let fd = state.player.atk_speed / 2 + 1;
                            if state.player.attack_delay < fd { state.player.attack_delay = fd; }
                        }
                    }
                }
            }
        }
        state.player.incoming_projectiles = rem;
    }

    // Phase 7: Player attack delay
    state.player.attack_delay -= 1;

    // Phase 8: Player movement
    {
        let aggro_idx = match state.player.aggro {
            Some(i) if i < state.mobs.len() => i,
            _ => {
                state.player.aggro = None;
                // Still attempt attack if somehow aggro exists
                let aggro_idx_2 = state.player.aggro;
                if let Some(ai) = aggro_idx_2 {
                    if ai < state.mobs.len() && !state.mobs[ai].dead && state.mobs[ai].dying <= 0 {
                        hl_player_attack(state, ai, t, &loadout);
                    }
                }
                // Check all dead
                return state.mobs.iter().all(|m| m.dead);
            }
        };

        let target_idx = aggro_idx;
        let target_dead = state.mobs[target_idx].dead || state.mobs[target_idx].dying > 0 || state.mobs[target_idx].pending_removal_tick.is_some();

        if target_dead {
            state.player.aggro = None;
        } else {
            let target = &state.mobs[target_idx];
            let dist = dist_to_mob(state.player.x, state.player.y, target.x, target.y, target.size);
            let has_los = player_has_los(&blocked, state.player.x, state.player.y, target.x, target.y, target.size, state.player.range);
            if dist > state.player.range || !has_los {
                let target_clone = target.clone();
                hl_move_player(&mut state.player, &target_clone, &blocked);
            }
        }

        // Attempt player attack
        if let Some(ai) = state.player.aggro {
            if ai < state.mobs.len() && !state.mobs[ai].dead && state.mobs[ai].dying <= 0 {
                hl_player_attack(state, ai, t, &loadout);
            }
        }
    }

    state.mobs.iter().all(|m| m.dead)
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
struct MobSnapshot {
    has_flicker: bool,
    is_blob: bool,
    flickering: bool,
    has_los: bool,
    had_los: bool,
    attack_delay: i32,
    blob_scan_prayer: Option<String>,
    current_style: Option<String>,
    style: String,
    atk_speed: i32,
    size: i32,
    range: i32,
    x: i32, y: i32,
    id: i32,
    mob_type: String,
}

fn hl_player_attack(state: &mut HeadlessState, target_idx: usize, t: i32, loadout: &Loadout) {
    if state.player.attack_delay > 0 { return; }
    if state.mobs[target_idx].pending_removal_tick.is_some() { return; }

    // Clone target data
    let target_x = state.mobs[target_idx].x;
    let target_y = state.mobs[target_idx].y;
    let target_size = state.mobs[target_idx].size;
    let target_mob_type = state.mobs[target_idx].mob_type.clone();
    let target_id = state.mobs[target_idx].id;

    if !player_has_los(&state.region.blocked, state.player.x, state.player.y, target_x, target_y, target_size, loadout.range) { return; }

    let delay = player_projectile_delay(loadout.atk_speed, loadout.is_blood_barrage, state.player.x, state.player.y, target_x, target_y, target_size);

    let acc_arr = loadout.player_acc.iter()
        .find(|(tp, _)| *tp == target_mob_type)
        .map(|(_, a)| a).unwrap_or(&[0.5, 0.5]);
    let acc = if state.player.last_hit { acc_arr[0] } else { acc_arr[1] };
    let hit = rng::random() < acc;
    let dmg = if hit {
        state.player.last_hit = true;
        (rng::random() * (loadout.max_hit as f64 + 1.0)) as i32
    } else {
        state.player.last_hit = false;
        0
    };

    state.mobs[target_idx].incoming_projectiles.push(IncomingProjectile {
        delay, damage: dmg,
        mob_type: "player".to_string(), mob_id: -1,
        style: "player".to_string(), fire_tick: t,
    });

    state.attacks.push(AttackRecord {
        tick: t,
        is_player_attack: true,
        player_dmg: dmg,
        target_mob_id: target_id,
        target_mob_type: target_mob_type.clone(),
        hit_tick: t + delay,
        is_revive: false, revive_hp: 0,
        mob_id: 0, mob_type: String::new(),
        is_scan: false, scan_tick: -1,
        acc_roll: 0.0, dmg_roll: 0.0,
        style: None, dist_at_fire: 0, acc: 0.0, max_hit: 0,
    });

    // Blood barrage AOE + heal
    if loadout.is_blood_barrage && dmg > 0 {
        if state.player.hp < state.player.max_hp {
            state.player.hp = state.player.max_hp.min(state.player.hp + (dmg as f64 * 0.25) as i32);
        }
        let aoe = [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)];
        let mut hc = 1;
        let tx = target_x;
        let ty = target_y;
        for &(ox, oy) in &aoe {
            if hc >= 9 { break; }
            let ax = tx + ox;
            let ay = ty + oy;
            for mi in 0..state.mobs.len() {
                if mi == target_idx { continue; }
                if state.mobs[mi].dead || state.mobs[mi].dying > 0 { continue; }
                if state.mobs[mi].pending_removal_tick.is_some() { continue; }
                if state.mobs[mi].x == ax && state.mobs[mi].y == ay {
                    hc += 1;
                    let s_acc = loadout.player_acc.iter()
                        .find(|(tp, _)| *tp == state.mobs[mi].mob_type)
                        .map(|(_, a)| if state.player.last_hit { a[0] } else { a[1] })
                        .unwrap_or(0.5);
                    let s_hit = rng::random() < s_acc;
                    let s_dmg = if s_hit { (rng::random() * (loadout.max_hit as f64 + 1.0)) as i32 } else { 0 };
                    let s_delay = player_projectile_delay(loadout.atk_speed, loadout.is_blood_barrage, state.player.x, state.player.y, state.mobs[mi].x, state.mobs[mi].y, state.mobs[mi].size);
                    state.mobs[mi].incoming_projectiles.push(IncomingProjectile {
                        delay: s_delay, damage: s_dmg,
                        mob_type: "player".to_string(), mob_id: -1,
                        style: "player".to_string(), fire_tick: t,
                    });
                    state.attacks.push(AttackRecord {
                        tick: t, is_player_attack: true, player_dmg: s_dmg,
                        target_mob_id: state.mobs[mi].id,
                        target_mob_type: state.mobs[mi].mob_type.clone(),
                        hit_tick: t + s_delay,
                        is_revive: false, revive_hp: 0,
                        mob_id: 0, mob_type: String::new(),
                        is_scan: false, scan_tick: -1,
                        acc_roll: 0.0, dmg_roll: 0.0,
                        style: None, dist_at_fire: 0, acc: 0.0, max_hit: 0,
                    });
                    if s_dmg > 0 && state.player.hp < state.player.max_hp {
                        state.player.hp = state.player.max_hp.min(state.player.hp + (s_dmg as f64 * 0.25) as i32);
                    }
                    break;
                }
            }
        }
    }
    state.player.attack_delay = loadout.atk_speed;
}

// ─── Initialize headless state ───
pub fn hl_init_state(
    spawn_code: &str, player_x: i32, player_y: i32,
    pillar_config: &[bool; 3], loadout: &Loadout,
    cached_region: Option<Region>,
) -> Result<HeadlessState, String> {
    let region = cached_region.unwrap_or_else(|| create_region(pillar_config));
    let (spawns, has_index_info) = crate::spawn::parse_spawn_code(spawn_code)?;

    let mut mobs = Vec::new();
    let mut id_counter = 0i32;

    for spawn in &spawns {
        if spawn.mob_type == "nothing" { continue; }
        if let Some(mut m) = crate::types::create_mob(&spawn.mob_type, spawn.x, spawn.y, id_counter) {
            id_counter += 1;
            m.inf_num = spawn.inf_num;
            mobs.push(m);
        }
    }

    if has_index_info {
        mobs.sort_by(|a, b| b.inf_num.cmp(&a.inf_num));
    }

    let all_pillars_dead = !pillar_config[0] && !pillar_config[1] && !pillar_config[2];
    if all_pillars_dead {
        // Spawn nibblers
        let mut positions: Vec<(i32, i32)> = Vec::new();
        for x in 9..=11 { for y in 12..=14 { positions.push((x, y)); } }
        rng::shuffle(&mut positions);
        let mut spawned = 0;
        for (x, y) in positions {
            if spawned >= 3 { break; }
            let idx = ((x << 6) | y) as usize;
            if region.blocked.get(idx).copied().unwrap_or(0) == 0
                && collides_with_mobs_except(x, y, 1, &mobs, None, false).is_none()
            {
                if let Some(mut nib) = crate::types::create_mob("nibbler", x, y, id_counter) {
                    id_counter += 1;
                    nib.aggro_target = Some("player".to_string());
                    nib.stunned = 0;
                    mobs.push(nib);
                    spawned += 1;
                }
            }
        }
    }

    let player = create_player(player_x, player_y, loadout);

    let mut mob_init_hp = std::collections::HashMap::new();
    let mut mob_map = std::collections::HashMap::new();
    let mut mob_types_set = std::collections::HashSet::new();

    for m in &mobs {
        mob_init_hp.insert(m.id, (m.hp, m.mob_type.clone()));
        mob_map.insert(m.id, m.clone());
        mob_types_set.insert(m.mob_type.clone());
    }

    Ok(HeadlessState {
        region, mobs, player, tick: 0,
        dead_mobs: Vec::new(), id_counter,
        delayed_bloblet_spawns: Vec::new(),
        loadout: loadout.clone(),
        attacks: Vec::new(),
        mob_types: mob_types_set,
        mob_init_hp, mob_map,
    })
}

// ─── Run headless simulation ───
pub fn hl_run_sim(
    spawn_code: &str, player_x: i32, player_y: i32,
    pillar_config: &[bool; 3], loadout: &Loadout,
    max_ticks: i32, cached_region: Option<Region>,
) -> Option<SimResult> {
    let mut state = hl_init_state(spawn_code, player_x, player_y, pillar_config, loadout, cached_region).ok()?;

    for _ in 0..max_ticks {
        let all_dead = hl_tick(&mut state);

        if all_dead {
            return Some(SimResult {
                attacks: state.attacks,
                completed_tick: state.tick,
                mobs: state.mobs,
                status: "complete".to_string(),
                mob_init_hp: state.mob_init_hp,
            });
        }

        // Check trapped
        if state.player.aggro.is_none() {
            let mut all_no_los = true;
            let mut trapped_big: Vec<&Mob> = Vec::new();
            for m in &state.mobs {
                if m.dead || m.dying > 0 { continue; }
                if m.no_los_ticks < 20 { all_no_los = false; break; }
                if m.mob_type != "nibbler" && !m.mob_type.starts_with("bloblet") {
                    trapped_big.push(m);
                }
            }
            let dead_count = state.mobs.iter().filter(|m| m.dead).count();
            if all_no_los && dead_count < state.mobs.len() {
                let valid = check_trapped_valid(&trapped_big);
                return Some(SimResult {
                    attacks: state.attacks,
                    completed_tick: state.tick,
                    mobs: state.mobs,
                    status: if valid { "trapped".to_string() } else { "invalid".to_string() },
                    mob_init_hp: state.mob_init_hp,
                });
            }
        }
    }

    Some(SimResult {
        attacks: state.attacks,
        completed_tick: max_ticks,
        mobs: state.mobs,
        status: "timeout".to_string(),
        mob_init_hp: state.mob_init_hp,
    })
}

fn check_trapped_valid(trapped: &[&Mob]) -> bool {
    if trapped.is_empty() { return true; }
    if trapped.len() > 2 { return false; }
    if trapped.iter().any(|m| m.mob_type == "mager") { return false; }
    if trapped.len() == 1 { return true; }
    let mut types: Vec<&str> = trapped.iter().map(|m| m.mob_type.as_str()).collect();
    types.sort();
    let key = types.join("+");
    key == "blob+blob" || key == "bat+bat" || key == "bat+ranger"
}

/// Check if a point is under a mob's footprint without needing a Mob reference
fn is_under_mob_at(mob_x: i32, mob_y: i32, mob_size: i32, px: i32, py: i32) -> bool {
    crate::geometry::collision_math(mob_x, mob_y, mob_size, px, py, 1)
}
