use wasm_bindgen::prelude::*;

use crate::constants::*;
use crate::geometry::*;
use crate::region::*;
use crate::types::*;
use crate::headless::*;
use crate::solver::*;
use crate::spawn::parse_spawn_code;
use std::collections::HashMap;

// ─── WASM exports for the browser ───

#[wasm_bindgen]
pub fn parse_code(code: &str) -> JsValue {
    match parse_spawn_code(code) {
        Ok((spawns, has_idx)) => {
            let spawns_js: Vec<JsValue> = spawns.iter().map(|s| {
                let obj = js_sys::Object::new();
                js_sys::Reflect::set(&obj, &"type".into(), &s.mob_type.as_str().into()).unwrap();
                js_sys::Reflect::set(&obj, &"x".into(), &s.x.into()).unwrap();
                js_sys::Reflect::set(&obj, &"y".into(), &s.y.into()).unwrap();
                js_sys::Reflect::set(&obj, &"infNum".into(), &s.inf_num.into()).unwrap();
                obj.into()
            }).collect();
            let arr = js_sys::Array::new();
            for s in spawns_js { arr.push(&s); }
            let result = js_sys::Object::new();
            js_sys::Reflect::set(&result, &"spawns".into(), &arr).unwrap();
            js_sys::Reflect::set(&result, &"hasIndexInfo".into(), &has_idx.into()).unwrap();
            result.into()
        }
        Err(e) => {
            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"error".into(), &e.as_str().into()).unwrap();
            obj.into()
        }
    }
}

#[wasm_bindgen]
pub fn get_mob_defs_js() -> JsValue {
    let arr = js_sys::Array::new();
    for (name, def) in mob_defs() {
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(&obj, &"type".into(), &name.into()).unwrap();
        js_sys::Reflect::set(&obj, &"letter".into(), &def.letter.to_string().into()).unwrap();
        js_sys::Reflect::set(&obj, &"size".into(), &def.size.into()).unwrap();
        js_sys::Reflect::set(&obj, &"hp".into(), &def.hp.into()).unwrap();
        js_sys::Reflect::set(&obj, &"atkSpeed".into(), &def.atk_speed.into()).unwrap();
        js_sys::Reflect::set(&obj, &"range".into(), &def.range.into()).unwrap();
        js_sys::Reflect::set(&obj, &"style".into(), &def.style.into()).unwrap();
        js_sys::Reflect::set(&obj, &"color".into(), &def.color.into()).unwrap();
        arr.push(&obj);
    }
    arr.into()
}

#[wasm_bindgen]
pub fn get_loadouts_js() -> JsValue {
    let arr = js_sys::Array::new();
    for (key, l) in loadouts() {
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(&obj, &"key".into(), &key.into()).unwrap();
        js_sys::Reflect::set(&obj, &"name".into(), &l.name.into()).unwrap();
        js_sys::Reflect::set(&obj, &"atkSpeed".into(), &l.atk_speed.into()).unwrap();
        js_sys::Reflect::set(&obj, &"maxHit".into(), &l.max_hit.into()).unwrap();
        js_sys::Reflect::set(&obj, &"range".into(), &l.range.into()).unwrap();
        js_sys::Reflect::set(&obj, &"isBloodBarrage".into(), &l.is_blood_barrage.into()).unwrap();
        js_sys::Reflect::set(&obj, &"hasRecoil".into(), &l.has_recoil.into()).unwrap();
        arr.push(&obj);
    }
    arr.into()
}

#[wasm_bindgen]
pub fn get_spawn_locations() -> JsValue {
    let arr = js_sys::Array::new();
    for &(x, y) in &SPAWN_LOCATIONS {
        let tup = js_sys::Array::new();
        tup.push(&x.into());
        tup.push(&y.into());
        arr.push(&tup);
    }
    arr.into()
}

#[wasm_bindgen]
pub fn get_pillar_locs() -> JsValue {
    let arr = js_sys::Array::new();
    for &(key, x, y, size) in &PILLAR_LOCS {
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(&obj, &"key".into(), &key.into()).unwrap();
        js_sys::Reflect::set(&obj, &"x".into(), &x.into()).unwrap();
        js_sys::Reflect::set(&obj, &"y".into(), &y.into()).unwrap();
        js_sys::Reflect::set(&obj, &"size".into(), &size.into()).unwrap();
        arr.push(&obj);
    }
    arr.into()
}

#[wasm_bindgen]
pub fn get_arena_dims() -> JsValue {
    let obj = js_sys::Object::new();
    js_sys::Reflect::set(&obj, &"xMin".into(), &ARENA_X_MIN.into()).unwrap();
    js_sys::Reflect::set(&obj, &"xMax".into(), &ARENA_X_MAX.into()).unwrap();
    js_sys::Reflect::set(&obj, &"yMin".into(), &ARENA_Y_MIN.into()).unwrap();
    js_sys::Reflect::set(&obj, &"yMax".into(), &ARENA_Y_MAX.into()).unwrap();
    js_sys::Reflect::set(&obj, &"width".into(), &ARENA_W.into()).unwrap();
    js_sys::Reflect::set(&obj, &"height".into(), &ARENA_H.into()).unwrap();
    obj.into()
}

#[wasm_bindgen]
pub fn get_big3_thresholds() -> JsValue {
    let obj = js_sys::Object::new();
    js_sys::Reflect::set(&obj, &"atkSpeed".into(), &PLAYER_ATK_SPEED.into()).unwrap();
    js_sys::Reflect::set(&obj, &"range".into(), &PLAYER_RANGE.into()).unwrap();
    js_sys::Reflect::set(&obj, &"deathAnimTicks".into(), &DEATH_ANIM_TICKS.into()).unwrap();
    obj.into()
}

#[wasm_bindgen]
pub fn chebyshev_js(x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
    chebyshev(x1, y1, x2, y2)
}

#[wasm_bindgen]
pub fn collision_math_js(x: i32, y: i32, s: i32, x2: i32, y2: i32, s2: i32) -> bool {
    collision_math(x, y, s, x2, y2, s2)
}

#[wasm_bindgen]
pub fn check_tile_excluded_js(x: i32, y: i32, spawn_code: &str, pillar_s: bool, pillar_w: bool, pillar_n: bool) -> bool {
    let pillar_config = [pillar_s, pillar_w, pillar_n];
    let region = create_region(&pillar_config);

    let parsed = match parse_spawn_code(spawn_code) {
        Ok((s, _)) => s,
        Err(_) => return false,
    };

    let mobs: Vec<(i32, i32, i32, String, i32)> = parsed.iter()
        .filter(|s| s.mob_type != "nothing")
        .map(|s| {
            let def = get_mob_def(&s.mob_type).unwrap();
            (s.x, s.y, def.size, s.mob_type.clone(), def.range)
        })
        .collect();

    let mob_refs: Vec<(i32, i32, i32, &str, i32)> = mobs.iter()
        .map(|(x, y, s, t, r)| (*x, *y, *s, t.as_str(), *r))
        .collect();

    check_tile_excluded(x, y, &mob_refs, &region)
}

#[wasm_bindgen]
pub fn run_headless_sim(
    spawn_code: &str,
    player_x: i32,
    player_y: i32,
    pillar_s: bool,
    pillar_w: bool,
    pillar_n: bool,
    loadout_key: &str,
    max_ticks: i32,
) -> JsValue {
    let pillar_config = [pillar_s, pillar_w, pillar_n];
    let loadout = get_loadout(loadout_key);
    let region = create_region(&pillar_config);

    let full_max_ticks = if loadout.is_blood_barrage { max_ticks + 50 } else { max_ticks };

    match hl_run_sim(spawn_code, player_x, player_y, &pillar_config, &loadout, full_max_ticks, Some(region)) {
        Some(result) => {
            let attacks_js = serde_json::to_value(&result.attacks).unwrap();
            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"attacks".into(), &JsValue::from_str(&attacks_js.to_string())).unwrap();
            js_sys::Reflect::set(&obj, &"completedTick".into(), &result.completed_tick.into()).unwrap();
            js_sys::Reflect::set(&obj, &"status".into(), &result.status.as_str().into()).unwrap();
            let mob_init_hp_js = serde_json::to_value(&result.mob_init_hp).unwrap();
            js_sys::Reflect::set(&obj, &"mobInitHp".into(), &JsValue::from_str(&mob_init_hp_js.to_string())).unwrap();
            obj.into()
        }
        None => JsValue::null(),
    }
}

#[wasm_bindgen]
pub fn simulate_tile_batch(
    spawn_code: &str,
    player_x: i32,
    player_y: i32,
    pillar_s: bool,
    pillar_w: bool,
    pillar_n: bool,
    loadout_key: &str,
    max_ticks: i32,
    max_sims: i32,
) -> JsValue {
    let pillar_config = [pillar_s, pillar_w, pillar_n];
    let loadout = get_loadout(loadout_key);
    let region = create_region(&pillar_config);
    let full_max_ticks = if loadout.is_blood_barrage { max_ticks + 50 } else { max_ticks };

    let mut all_attacks: Vec<Vec<AttackRecord>> = Vec::with_capacity(max_sims as usize);
    let mut completion_ticks: Vec<i32> = Vec::with_capacity(max_sims as usize);
    let mut statuses: Vec<String> = Vec::with_capacity(max_sims as usize);
    let mut mob_init_hps: Vec<std::collections::HashMap<i32, (i32, String)>> = Vec::with_capacity(max_sims as usize);

    for _ in 0..max_sims {
        match hl_run_sim(spawn_code, player_x, player_y, &pillar_config, &loadout, full_max_ticks, Some(region.clone())) {
            Some(result) => {
                // Early death termination after 3 sims
                if all_attacks.len() == 2 && all_attacks.len() >= 2 {
                    let mut test: Vec<Vec<AttackRecord>> = all_attacks.clone();
                    test.push(result.attacks.clone());
                    if let Ok(pr) = optimize_prayer_from_attacks(&test, spawn_code, Some(&loadout)) {
                        let arr = vec_to_arr4(&pr.sequence);
                        let all_dead = test.iter().all(|attacks| {
                            calc_sim_damage_from_attacks(attacks, &arr, Some(&loadout), None).died
                        });
                        if all_dead { break; }
                    }
                }
                // Early skip after 10 sims
                if all_attacks.len() == 9 {
                    let mut test: Vec<Vec<AttackRecord>> = all_attacks.clone();
                    test.push(result.attacks.clone());
                    if let Ok(pr) = optimize_prayer_from_attacks(&test, spawn_code, Some(&loadout)) {
                        let arr = vec_to_arr4(&pr.sequence);
                        let total: f64 = test.iter()
                            .map(|attacks| calc_sim_damage_from_attacks(attacks, &arr, Some(&loadout), None).damage as f64)
                            .sum();
                        if total / test.len() as f64 > 80.0 { break; }
                    }
                }
                all_attacks.push(result.attacks);
                completion_ticks.push(result.completed_tick);
                statuses.push(result.status);
                mob_init_hps.push(result.mob_init_hp);
            }
            None => {}
        }
    }

    if all_attacks.is_empty() {
        return JsValue::null();
    }

    // Optimize prayer
    let pray_seq = match optimize_prayer_from_attacks(&all_attacks, spawn_code, Some(&loadout)) {
        Ok(pr) => pr.sequence,
        Err(_) => vec!["mage".to_string(), "mage".to_string(), "mage".to_string(), "mage".to_string()],
    };

    // Convert to fixed-size array for calc_sim_damage_from_attacks
    let pray_arr: [String; 4] = vec_to_arr4(&pray_seq);

    // Calculate damage for each sim
    let mut damages: Vec<f64> = Vec::with_capacity(all_attacks.len());
    let mut death_count = 0;
    let mut invalid_count = 0;

    for i in 0..all_attacks.len() {
        if statuses[i] == "invalid" {
            invalid_count += 1;
            continue;
        }
        let dmg_result = calc_sim_damage_from_attacks(
            &all_attacks[i], &pray_arr, Some(&loadout), mob_init_hps.get(i)
        );
        if dmg_result.died { death_count += 1; }
        damages.push(dmg_result.damage as f64);
    }

    let n = damages.len();
    if n == 0 {
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(&obj, &"avgDamage".into(), &999.0_f64.into()).unwrap();
        js_sys::Reflect::set(&obj, &"markedDead".into(), &true.into()).unwrap();
        return obj.into();
    }

    let avg_dmg: f64 = damages.iter().sum::<f64>() / n as f64;
    let over50_pct = damages.iter().filter(|&&d| d > 50.0).count() as f64 / n as f64 * 100.0;
    let death_pct = death_count as f64 / n as f64 * 100.0;
    let invalid_pct = invalid_count as f64 / all_attacks.len() as f64 * 100.0;
    let avg_ticks = if completion_ticks.is_empty() { max_ticks as f64 }
        else { completion_ticks.iter().sum::<i32>() as f64 / completion_ticks.len() as f64 };

    let obj = js_sys::Object::new();
    js_sys::Reflect::set(&obj, &"x".into(), &player_x.into()).unwrap();
    js_sys::Reflect::set(&obj, &"y".into(), &player_y.into()).unwrap();
    js_sys::Reflect::set(&obj, &"avgDamage".into(), &avg_dmg.into()).unwrap();
    js_sys::Reflect::set(&obj, &"over50Pct".into(), &over50_pct.into()).unwrap();
    js_sys::Reflect::set(&obj, &"avgTicks".into(), &avg_ticks.into()).unwrap();
    js_sys::Reflect::set(&obj, &"avgTime".into(), &((avg_ticks * 0.6 * 10.0).round() / 10.0).to_string().into()).unwrap();
    js_sys::Reflect::set(&obj, &"deathPct".into(), &death_pct.into()).unwrap();
    js_sys::Reflect::set(&obj, &"invalidPct".into(), &invalid_pct.into()).unwrap();
    js_sys::Reflect::set(&obj, &"totalSims".into(), &(all_attacks.len() as i32).into()).unwrap();
    js_sys::Reflect::set(&obj, &"markedDead".into(), &(death_pct > 30.0).into()).unwrap();

    // Prayer sequence
    let seq_arr = js_sys::Array::new();
    for s in &pray_seq { seq_arr.push(&s.as_str().into()); }
    js_sys::Reflect::set(&obj, &"prayer".into(), &seq_arr).unwrap();

    // Damage distribution (send as Float64Array for efficiency)
    let dmg_arr = js_sys::Float64Array::new_with_length(damages.len() as u32);
    for (i, &d) in damages.iter().enumerate() {
        dmg_arr.set_index(i as u32, d);
    }
    js_sys::Reflect::set(&obj, &"damages".into(), &dmg_arr).unwrap();

    obj.into()
}

fn vec_to_arr4(v: &[String]) -> [String; 4] {
    [
        v.get(0).cloned().unwrap_or_else(|| "mage".to_string()),
        v.get(1).cloned().unwrap_or_else(|| "mage".to_string()),
        v.get(2).cloned().unwrap_or_else(|| "mage".to_string()),
        v.get(3).cloned().unwrap_or_else(|| "mage".to_string()),
    ]
}

#[wasm_bindgen]
pub fn calc_damage_js(
    attacks_json: &str,
    prayer_seq_0: &str,
    prayer_seq_1: &str,
    prayer_seq_2: &str,
    prayer_seq_3: &str,
    is_blood_barrage: bool,
    has_recoil: bool,
    mob_init_hp_json: &str,
) -> JsValue {
    let attacks: Vec<AttackRecord> = match serde_json::from_str(attacks_json) {
        Ok(a) => a,
        Err(e) => {
            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"error".into(), &e.to_string().into()).unwrap();
            return obj.into();
        }
    };

    let prayer_seq: [String; 4] = [
        prayer_seq_0.to_string(),
        prayer_seq_1.to_string(),
        prayer_seq_2.to_string(),
        prayer_seq_3.to_string(),
    ];

    let mob_init_hp: Option<HashMap<i32, (i32, String)>> = if has_recoil && !mob_init_hp_json.is_empty() {
        serde_json::from_str(mob_init_hp_json).ok()
    } else {
        None
    };

    let loadout = Loadout {
        name: "",
        atk_speed: 4,
        max_hit: 30,
        range: 8,
        is_blood_barrage,
        has_recoil,
        player_acc: Vec::new(),
        monster_atk: Vec::new(),
    };

    let result = calc_sim_damage_from_attacks(&attacks, &prayer_seq, Some(&loadout), mob_init_hp.as_ref());

    let obj = js_sys::Object::new();
    js_sys::Reflect::set(&obj, &"damage".into(), &result.damage.into()).unwrap();
    js_sys::Reflect::set(&obj, &"died".into(), &result.died.into()).unwrap();
    js_sys::Reflect::set(&obj, &"minHp".into(), &result.min_hp.into()).unwrap();
    obj.into()
}

#[wasm_bindgen]
pub fn optimize_prayer_js(attacks_json: &str, spawn_code: &str) -> JsValue {
    // Accept either Vec<SimResult> or Vec<Vec<AttackRecord>>
    // Try Vec<SimResult> first (full result objects)
    let attacks_list: Vec<Vec<AttackRecord>> = match serde_json::from_str::<Vec<SimResult>>(attacks_json) {
        Ok(results) => results.into_iter().map(|r| r.attacks).collect(),
        Err(_) => {
            // Try raw attacks arrays
            match serde_json::from_str::<Vec<Vec<AttackRecord>>>(attacks_json) {
                Ok(attacks) => attacks,
                Err(e) => {
                    let obj = js_sys::Object::new();
                    js_sys::Reflect::set(&obj, &"error".into(), &e.to_string().into()).unwrap();
                    return obj.into();
                }
            }
        }
    };

    match optimize_prayer_from_attacks(&attacks_list, spawn_code, None) {
        Ok(pr) => {
            let seq_arr = js_sys::Array::new();
            for s in &pr.sequence { seq_arr.push(&s.as_str().into()); }

            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"sequence".into(), &seq_arr).unwrap();
            js_sys::Reflect::set(&obj, &"avgDamage".into(), &pr.avg_damage.into()).unwrap();
            obj.into()
        }
        Err(e) => {
            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"error".into(), &e.as_str().into()).unwrap();
            obj.into()
        }
    }
}

#[wasm_bindgen]
pub fn heatmap_color_js(avg_dmg: f64, alpha: f64) -> String {
    heatmap_color(avg_dmg, alpha)
}

#[wasm_bindgen]
pub fn heatmap_rgb_js(dmg: f64) -> JsValue {
    let (r, g, b) = heatmap_rgb(dmg);
    let arr = js_sys::Array::new();
    arr.push(&r.into());
    arr.push(&g.into());
    arr.push(&b.into());
    arr.into()
}

#[wasm_bindgen(start)]
pub fn main_js() {
    console_error_panic_hook::set_once();
}

// ══════════════════════════════════════
// PHASE 1: Interactive simulation exports
// ══════════════════════════════════════

use crate::simulation::*;

// Store the global Phase 1 sim state
static mut PHASE1_SIM: Option<SimState> = None;

#[wasm_bindgen]
pub fn phase1_init(spawn_code: &str, player_x: i32, player_y: i32, pillar_s: bool, pillar_w: bool, pillar_n: bool, loadout_key: &str) -> JsValue {
    let pillar_config = [pillar_s, pillar_w, pillar_n];
    let loadout = get_loadout(loadout_key);

    match init_sim(spawn_code, player_x, player_y, &pillar_config, &loadout) {
        Ok(state) => {
            let mob_count = state.mobs.iter().filter(|m| !m.dead).count();
            unsafe { PHASE1_SIM = Some(state); }

            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"ok".into(), &true.into()).unwrap();
            js_sys::Reflect::set(&obj, &"mobCount".into(), &(mob_count as i32).into()).unwrap();
            obj.into()
        }
        Err(e) => {
            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"ok".into(), &false.into()).unwrap();
            js_sys::Reflect::set(&obj, &"error".into(), &e.as_str().into()).unwrap();
            obj.into()
        }
    }
}

#[wasm_bindgen]
pub fn phase1_tick(active_prayer_0: &str, active_prayer_1: &str, active_prayer_2: &str, active_prayer_3: &str) -> JsValue {
    unsafe {
        let sim_ptr = &raw mut PHASE1_SIM;
        match &mut *sim_ptr {
            Some(sim) => {
                let prayer_seq: [Option<String>; 4] = [
                    if active_prayer_0.is_empty() { None } else { Some(active_prayer_0.to_string()) },
                    if active_prayer_1.is_empty() { None } else { Some(active_prayer_1.to_string()) },
                    if active_prayer_2.is_empty() { None } else { Some(active_prayer_2.to_string()) },
                    if active_prayer_3.is_empty() { None } else { Some(active_prayer_3.to_string()) },
                ];

                let loadout = get_loadout("magetank"); // default — actual loadout stored elsewhere
                let all_dead = simulate_tick(sim, &loadout, &prayer_seq);

                // Build JSON result
                let mobs_js = js_sys::Array::new();
                for mob in &sim.mobs {
                    let m = js_sys::Object::new();
                    js_sys::Reflect::set(&m, &"id".into(), &mob.id.into()).unwrap();
                    js_sys::Reflect::set(&m, &"type".into(), &mob.mob_type.as_str().into()).unwrap();
                    js_sys::Reflect::set(&m, &"letter".into(), &mob.letter.to_string().into()).unwrap();
                    js_sys::Reflect::set(&m, &"x".into(), &mob.x.into()).unwrap();
                    js_sys::Reflect::set(&m, &"y".into(), &mob.y.into()).unwrap();
                    js_sys::Reflect::set(&m, &"size".into(), &mob.size.into()).unwrap();
                    js_sys::Reflect::set(&m, &"hp".into(), &mob.hp.into()).unwrap();
                    js_sys::Reflect::set(&m, &"maxHp".into(), &mob.max_hp.into()).unwrap();
                    js_sys::Reflect::set(&m, &"color".into(), &mob.color.as_str().into()).unwrap();
                    js_sys::Reflect::set(&m, &"dead".into(), &mob.dead.into()).unwrap();
                    js_sys::Reflect::set(&m, &"dying".into(), &mob.dying.into()).unwrap();
                    mobs_js.push(&m);
                }

                let p = js_sys::Object::new();
                js_sys::Reflect::set(&p, &"x".into(), &sim.player.x.into()).unwrap();
                js_sys::Reflect::set(&p, &"y".into(), &sim.player.y.into()).unwrap();
                js_sys::Reflect::set(&p, &"hp".into(), &sim.player.hp.into()).unwrap();
                js_sys::Reflect::set(&p, &"maxHp".into(), &sim.player.max_hp.into()).unwrap();

                // Tick events (new since last tick)
                let events_js = js_sys::Array::new();
                for evt in &sim.tick_events {
                    let e = js_sys::Object::new();
                    js_sys::Reflect::set(&e, &"tick".into(), &evt.tick.into()).unwrap();
                    js_sys::Reflect::set(&e, &"type".into(), &evt.mob_type.as_str().into()).unwrap();
                    js_sys::Reflect::set(&e, &"detail".into(), &evt.detail.as_str().into()).unwrap();
                    js_sys::Reflect::set(&e, &"mobId".into(), &evt.mob_id.into()).unwrap();
                    js_sys::Reflect::set(&e, &"isHit".into(), &evt.is_hit.into()).unwrap();
                    js_sys::Reflect::set(&e, &"isScan".into(), &evt.is_scan.into()).unwrap();
                    js_sys::Reflect::set(&e, &"isPlayerAttack".into(), &evt.is_player_attack.into()).unwrap();
                    js_sys::Reflect::set(&e, &"style".into(), &evt.style.as_str().into()).unwrap();
                    events_js.push(&e);
                }

                // Tick hits
                let hits_js = js_sys::Array::new();
                for (tick, hits) in &sim.tick_hits {
                    for hit in hits {
                        let h = js_sys::Object::new();
                        js_sys::Reflect::set(&h, &"tick".into(), &(*tick as i32).into()).unwrap();
                        js_sys::Reflect::set(&h, &"mobId".into(), &hit.mob_id.into()).unwrap();
                        js_sys::Reflect::set(&h, &"mobType".into(), &hit.mob_type.as_str().into()).unwrap();
                        js_sys::Reflect::set(&h, &"color".into(), &hit.color.as_str().into()).unwrap();
                        js_sys::Reflect::set(&h, &"letter".into(), &hit.letter.to_string().into()).unwrap();
                        js_sys::Reflect::set(&h, &"style".into(), &hit.style.as_str().into()).unwrap();
                        js_sys::Reflect::set(&h, &"isScan".into(), &hit.is_scan.into()).unwrap();
                        hits_js.push(&h);
                    }
                }

                // Grid mob columns
                let cols_js = js_sys::Array::new();
                for col in &sim.grid_mob_columns {
                    let c = js_sys::Object::new();
                    js_sys::Reflect::set(&c, &"id".into(), &col.id.into()).unwrap();
                    js_sys::Reflect::set(&c, &"letter".into(), &col.letter.to_string().into()).unwrap();
                    js_sys::Reflect::set(&c, &"color".into(), &col.color.as_str().into()).unwrap();
                    js_sys::Reflect::set(&c, &"type".into(), &col.mob_type.as_str().into()).unwrap();
                    cols_js.push(&c);
                }

                let obj = js_sys::Object::new();
                js_sys::Reflect::set(&obj, &"tick".into(), &sim.tick.into()).unwrap();
                js_sys::Reflect::set(&obj, &"allDead".into(), &all_dead.into()).unwrap();
                js_sys::Reflect::set(&obj, &"mobs".into(), &mobs_js).unwrap();
                js_sys::Reflect::set(&obj, &"player".into(), &p).unwrap();
                js_sys::Reflect::set(&obj, &"events".into(), &events_js).unwrap();
                js_sys::Reflect::set(&obj, &"hits".into(), &hits_js).unwrap();
                js_sys::Reflect::set(&obj, &"columns".into(), &cols_js).unwrap();
                obj.into()
            }
            None => JsValue::null()
        }
    }
}

#[wasm_bindgen]
pub fn phase1_reset() {
    unsafe { PHASE1_SIM = None; }
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    pub fn log(s: &str);
}
