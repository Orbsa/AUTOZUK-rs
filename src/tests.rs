#[cfg(test)]
mod tests {
    use crate::constants::*;
    use crate::constants::get_loadout;
    use crate::headless::*;
    use crate::headless::hl_run_sim;
    use crate::types::*;
    use crate::solver::*;
    use crate::solver::{optimize_prayer_from_attacks, calc_sim_damage_from_attacks};
    use crate::spawn::parse_spawn_code;
    use crate::region::create_region;

    /// Test data integrity and specific invariants
    #[test]
    fn test_mob_type_consistency() {
        let defs = mob_defs();
        let loads = loadouts();
        for (_, loadout) in &loads {
            for (mob_type, _) in &loadout.player_acc {
                assert!(defs.iter().any(|(t, _)| t == mob_type),
                    "Loadout player_acc refs unknown: {}", mob_type);
            }
            for (mob_type, _) in &loadout.monster_atk {
                assert!(defs.iter().any(|(t, _)| t == mob_type),
                    "Loadout monster_atk refs unknown: {}", mob_type);
            }
        }
    }

    #[test]
    fn test_resolve_monster_atk() {
        let loadout = get_loadout("magetank");
        let cases = [
            ("mager", "magic", 0.8589, 70), ("mager", "melee", 0.1734, 52),
            ("ranger", "range", 0.1987, 46), ("ranger", "melee", 0.0662, 19),
            ("meleer", "melee", 0.098, 49),
            ("blob", "magic", 0.6592, 29), ("blob", "range", 0.1359, 29), ("blob", "melee", 0.0751, 29),
            ("bat", "range", 0.0894, 19), ("nibbler", "melee", 1.0, 4),
        ];
        for (mt, style, exp_acc, exp_max) in &cases {
            let (acc, max_hit) = resolve_monster_atk_for_record(&loadout, mt, style);
            assert!((acc - exp_acc).abs() < 0.001, "{} {} acc: {} != {}", mt, style, acc, exp_acc);
            assert_eq!(max_hit, *exp_max, "{} {} max: {} != {}", mt, style, max_hit, exp_max);
        }
    }

    #[test]
    fn test_blowpipe_atk() {
        let loadout = get_loadout("blowpipe");
        let (acc, max_hit) = resolve_monster_atk_for_record(&loadout, "mager", "magic");
        assert!((acc - 0.7273).abs() < 0.001); assert_eq!(max_hit, 70);
        let (acc, max_hit) = resolve_monster_atk_for_record(&loadout, "bat", "range");
        assert!((acc - 0.2462).abs() < 0.001); assert_eq!(max_hit, 19);
    }

    #[test]
    fn test_blood_barrage_atk() {
        let loadout = get_loadout("blood_barrage");
        let (acc, max_hit) = resolve_monster_atk_for_record(&loadout, "mager", "magic");
        assert!((acc - 0.8322).abs() < 0.001); assert_eq!(max_hit, 70);
        let (acc, max_hit) = resolve_monster_atk_for_record(&loadout, "blob", "magic");
        assert!((acc - 0.5946).abs() < 0.001); assert_eq!(max_hit, 29);
    }

    #[test]
    fn test_parse_spawn_code() {
        let (spawns, _) = parse_spawn_code("YooMXoRoB").unwrap();
        assert_eq!(spawns.len(), 9);
        let types: Vec<&str> = spawns.iter().map(|s| s.mob_type.as_str()).collect();
        assert_eq!(types, ["bat", "nothing", "nothing", "mager", "meleer", "nothing", "ranger", "nothing", "blob"]);
    }

    #[test]
    fn test_headless_sim_runs() {
        let pillar_config = [true, true, true];
        let loadout = get_loadout("magetank");
        let result = hl_run_sim("YooMXoRoB", 2, 2, &pillar_config, &loadout, 400, None);
        assert!(result.is_some());
        let r = result.unwrap();
        assert!(r.attacks.len() > 0, "Sim should have attack records");
        assert!(r.status == "complete" || r.status == "trapped" || r.status == "invalid" || r.status == "timeout");

        for atk in &r.attacks {
            if atk.is_player_attack || atk.is_scan || atk.is_revive { continue; }
            // Blob attacks have acc=0 (resolved dynamically from prayer in damage calc)
            if atk.mob_type == "blob" && atk.style.is_none() { continue; }
            assert!(atk.acc > 0.0, "{} attack acc=0 at tick {}", atk.mob_type, atk.tick);
            assert!(atk.max_hit > 0, "{} attack max_hit=0 at tick {}", atk.mob_type, atk.tick);
            if let Some(ref s) = atk.style {
                assert!(s == "magic" || s == "range" || s == "melee",
                    "Bad style '{}' for {} at tick {}", s, atk.mob_type, atk.tick);
            }
        }
    }

    #[test]
    fn test_sim_batch_completes() {
        let pillar_config = [true, true, true];
        let loadout = get_loadout("magetank");
        let all_attacks: Vec<Vec<AttackRecord>> = (0..5)
            .filter_map(|_| hl_run_sim("YooMXoRoB", 2, 2, &pillar_config, &loadout, 400, None).map(|r| r.attacks))
            .collect();
        assert!(all_attacks.len() >= 1);
        let pr = optimize_prayer_from_attacks(&all_attacks, "YooMXoRoB", Some(&loadout)).unwrap();
        assert_eq!(pr.sequence.len(), 4);
        for s in &pr.sequence { assert!(s == "mage" || s == "range" || s == "melee"); }
        let pa: [String; 4] = [pr.sequence[0].clone(), pr.sequence[1].clone(), pr.sequence[2].clone(), pr.sequence[3].clone()];
        let mut damages = Vec::new();
        for a in &all_attacks {
            let d = calc_sim_damage_from_attacks(a, &pa, Some(&loadout), None);
            damages.push(d.damage);
        }
        let avg = damages.iter().sum::<i32>() as f64 / damages.len() as f64;
        assert!(avg >= 0.0 && avg <= 99.0, "avg damage {} out of range", avg);
    }

    #[test]
    fn test_tile_exclusion() {
        let pillar_config = [true, true, true];
        let region = create_region(&pillar_config);
        let (spawns, _) = parse_spawn_code("YooMXoRoB").unwrap();
        let mobs: Vec<(i32, i32, i32, &str, i32)> = spawns.iter()
            .filter(|s| s.mob_type != "nothing")
            .map(|s| {
                let def = get_mob_def(&s.mob_type).unwrap();
                (s.x, s.y, def.size, s.mob_type.as_str(), def.range)
            }).collect();
        assert!(check_tile_excluded(11, 24, &mobs, &region), "Pillar should be excluded");
        assert!(!check_tile_excluded(2, 2, &mobs, &region), "Tile (2,2) should be eligible");
    }

    /// TRACE TEST: dump attack records for a single sim to compare against JS
    #[test]
    fn test_trace_single_sim() {
        let pillar_config = [true, true, true];
        let loadout = get_loadout("magetank");
        let result = hl_run_sim("YooMXoRoB", 2, 2, &pillar_config, &loadout, 400, None).unwrap();

        println!("\n=== SIM TRACE ===");
        println!("Status: {}", result.status);
        println!("Completed tick: {}", result.completed_tick);
        println!("Total attacks: {}", result.attacks.len());

        // Count mob types
        let mut mob_counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for atk in &result.attacks {
            if atk.is_player_attack { continue; }
            if atk.is_scan { continue; }
            if atk.is_revive { continue; }
            *mob_counts.entry(atk.mob_type.clone()).or_insert(0) += 1;
        }
        println!("Mob attack counts: {:?}", mob_counts);

        // Show first 20 attacks
        println!("\nFirst 20 mob attacks:");
        let mut count = 0;
        for atk in &result.attacks {
            if atk.is_player_attack || atk.is_scan || atk.is_revive { continue; }
            if count >= 20 { break; }
            println!("  T{:3} | {:10} | style={:5?} | acc={:.4} | max={:2} | acc_roll={:.4} | dmg_roll={:.4}",
                atk.tick, atk.mob_type, atk.style, atk.acc, atk.max_hit, atk.acc_roll, atk.dmg_roll);
            count += 1;
        }

        // Verify: no mager attack should have style="magic" with melee-level acc
        for atk in &result.attacks {
            if atk.mob_type == "mager" && !atk.is_scan && !atk.is_revive && !atk.is_player_attack {
                if let Some(ref style) = atk.style {
                    if style == "melee" {
                        assert!((atk.acc - 0.1734).abs() < 0.01,
                            "Mager melee should have acc=0.1734, got {}", atk.acc);
                        assert_eq!(atk.max_hit, 52,
                            "Mager melee should have max=52, got {}", atk.max_hit);
                    } else if style == "magic" {
                        assert!((atk.acc - 0.8589).abs() < 0.01,
                            "Mager magic should have acc=0.8589, got {}", atk.acc);
                        assert_eq!(atk.max_hit, 70,
                            "Mager magic should have max=70, got {}", atk.max_hit);
                    }
                }
            }
        }

        // Run damage calc with optimal prayer
        let all_attacks = vec![result.attacks.clone()];
        let pr = optimize_prayer_from_attacks(&all_attacks, "YooMXoRoB", Some(&loadout)).unwrap();
        let pa: [String; 4] = [
            pr.sequence[0].clone(), pr.sequence[1].clone(),
            pr.sequence[2].clone(), pr.sequence[3].clone(),
        ];
        let dmg = calc_sim_damage_from_attacks(&result.attacks, &pa, Some(&loadout), None);
        println!("\nPrayer: {:?}", pr.sequence);
        println!("Damage: {} (died: {}, min_hp: {})", dmg.damage, dmg.died, dmg.min_hp);
    }

    #[test]
    fn test_trace_tile_8_9() {
        let pillar_config = [true, true, true];
        let loadout = get_loadout("magetank");
        
        // Verify loadout identity
        assert!(!loadout.is_blood_barrage, "Loadout should NOT be blood barrage");
        assert_eq!(loadout.name, "Mage Tank");
        assert_eq!(loadout.atk_speed, 3);
        assert_eq!(loadout.max_hit, 39);
        
        let result = hl_run_sim("YooMXoRoB", 8, 9, &pillar_config, &loadout, 400, None).unwrap();
        
        println!("\n=== TILE (8,9) TRACE ===");
        println!("Status: {}  Ticks: {}  Attacks: {}", result.status, result.completed_tick, result.attacks.len());
        
        // Count player vs mob attacks
        let player_attacks: Vec<_> = result.attacks.iter().filter(|a| a.is_player_attack).collect();
        let mob_attacks: Vec<_> = result.attacks.iter().filter(|a| !a.is_player_attack && !a.is_scan && !a.is_revive).collect();
        println!("Player attacks: {}  Mob attacks: {}", player_attacks.len(), mob_attacks.len());
        
        // Count alive mobs at end
        let alive: Vec<_> = result.mobs.iter().filter(|m| !m.dead).collect();
        println!("Mobs still alive: {} ({:?})", alive.len(), alive.iter().map(|m| format!("{}#{}", m.mob_type, m.id)).collect::<Vec<_>>());
        
        // Show first 5 player attacks
        println!("\nFirst 5 player attacks:");
        for (i, atk) in player_attacks.iter().take(5).enumerate() {
            println!("  T{:3} | dmg={:2} | target={}", atk.tick, atk.player_dmg, atk.target_mob_type);
        }
        
        // Show last 5 player attacks  
        if player_attacks.len() > 5 {
            println!("Last 5 player attacks:");
            for atk in player_attacks.iter().rev().take(5) {
                println!("  T{:3} | dmg={:2} | target={}", atk.tick, atk.player_dmg, atk.target_mob_type);
            }
        }
        
        // Optimize and calc damage
        let all_attacks = vec![result.attacks.clone()];
        let pr = optimize_prayer_from_attacks(&all_attacks, "YooMXoRoB", Some(&loadout)).unwrap();
        let pa: [String; 4] = [pr.sequence[0].clone(), pr.sequence[1].clone(), pr.sequence[2].clone(), pr.sequence[3].clone()];
        let dmg = calc_sim_damage_from_attacks(&result.attacks, &pa, Some(&loadout), None);
        println!("\nPrayer: {:?}", pr.sequence);
        println!("Damage: {} (died: {}, min_hp: {})", dmg.damage, dmg.died, dmg.min_hp);
    }

    #[test]
    fn test_trace_tile_8_10() {
        let pillar_config = [true, true, true];
        let loadout = get_loadout("magetank");
        let result = hl_run_sim("YooMXoRoB", 8, 10, &pillar_config, &loadout, 400, None).unwrap();
        
        println!("\n=== TILE (8,10) TRACE ===");
        println!("Status: {}  Ticks: {}  Attacks: {}", result.status, result.completed_tick, result.attacks.len());
        
        let player_attacks: Vec<_> = result.attacks.iter().filter(|a| a.is_player_attack).collect();
        let mob_attacks: Vec<_> = result.attacks.iter().filter(|a| !a.is_player_attack && !a.is_scan && !a.is_revive).collect();
        println!("Player attacks: {}  Mob attacks: {}", player_attacks.len(), mob_attacks.len());
        
        // Show first 15 mob attacks with style, acc, acc_roll
        println!("\nFirst 15 mob attacks:");
        for (i, atk) in mob_attacks.iter().take(15).enumerate() {
            println!("  T{:3} | {:10} | style={:5?} | acc={:.4} | acc_roll={:.4} | dmg_roll={:.4}",
                atk.tick, atk.mob_type, atk.style, atk.acc, atk.acc_roll, atk.dmg_roll);
        }
        
        // Show player attacks
        println!("\nPlayer attacks (first 10):");
        for atk in player_attacks.iter().take(10) {
            println!("  T{:3} | dmg={:2} | target={}", atk.tick, atk.player_dmg, atk.target_mob_type);
        }
        
        // Mobs still alive
        let alive: Vec<_> = result.mobs.iter().filter(|m| !m.dead).collect();
        println!("\nMobs alive: {}", alive.len());
        for m in &alive {
            println!("  {}#{} at ({},{}) hp={}/{}", m.mob_type, m.id, m.x, m.y, m.hp, m.max_hp);
        }
        
        let all_attacks = vec![result.attacks.clone()];
        let pr = optimize_prayer_from_attacks(&all_attacks, "YooMXoRoB", Some(&loadout)).unwrap();
        let pa: [String; 4] = [pr.sequence[0].clone(), pr.sequence[1].clone(), pr.sequence[2].clone(), pr.sequence[3].clone()];
        let dmg = calc_sim_damage_from_attacks(&result.attacks, &pa, Some(&loadout), None);
        println!("\nPrayer: {:?}", pr.sequence);
        println!("Damage: {} (died: {}, min_hp: {})", dmg.damage, dmg.died, dmg.min_hp);
    }


    #[test]
    fn test_trace_tile_26_5() {
        let pillar_config = [true, true, true];
        let loadout = get_loadout("magetank");
        let result = hl_run_sim("YooMXoRoB", 26, 5, &pillar_config, &loadout, 400, None).unwrap();

        println!("\n=== TILE (26,5) DETAILED ===");
        println!("Status: {}  Ticks: {}  Total attacks: {}", result.status, result.completed_tick, result.attacks.len());

        let default_prayer: [String; 4] = ["mage".into(), "mage".into(), "mage".into(), "mage".into()];

        // Count hit/miss/blocked for each mob type
        let mut stats: std::collections::HashMap<String, (i32,i32,i32)> = std::collections::HashMap::new();
        for atk in &result.attacks {
            if atk.is_player_attack || atk.is_scan || atk.is_revive { continue; }
            let style = match &atk.style { Some(s) => s.clone(), None => "magic".into() };
            let pray = &default_prayer[(atk.tick as usize) % 4];
            let blocked = (style == "magic" && pray == "mage") || (style == "range" && pray == "range") || (style == "melee" && pray == "melee");
            let e = stats.entry(atk.mob_type.clone()).or_insert((0,0,0));
            if blocked { e.0 += 1; } else if atk.acc_roll < atk.acc { e.1 += 1; } else { e.2 += 1; }
        }
        for (mt, (b, h, m)) in &stats {
            println!("  {}: {} blocked, {} hits, {} misses", mt, b, h, m);
        }

        // Show first 20 mager attacks
        println!("\nMager attacks:");
        let mut count = 0;
        for atk in &result.attacks {
            if atk.is_player_attack || atk.is_scan || atk.is_revive { continue; }
            if atk.mob_type != "mager" { continue; }
            if count >= 20 { break; }
            let style = match &atk.style { Some(s) => s.clone(), None => "?".into() };
            let pray = &default_prayer[(atk.tick as usize) % 4];
            let blocked = (style == "magic" && pray == "mage") || (style == "range" && pray == "range") || (style == "melee" && pray == "melee");
            let hit = !blocked && atk.acc_roll < atk.acc;
            let dmg = if hit { (atk.dmg_roll * (atk.max_hit as f64 + 1.0)) as i32 } else { 0 };
            println!("  T{:3} | {} | acc={:.4} roll={:.4} | {} dmg={}", atk.tick, style, atk.acc, atk.acc_roll, if blocked {"BLK"} else if hit {"HIT"} else {"MIS"}, dmg);
            count += 1;
        }

        // Player attacks
        println!("\nPlayer attacks:");
        count = 0;
        for atk in &result.attacks {
            if !atk.is_player_attack { continue; }
            if count >= 15 { break; }
            println!("  T{:3} | dmg={:2} | target={}", atk.tick, atk.player_dmg, atk.target_mob_type);
            count += 1;
        }

        let all_attacks = vec![result.attacks.clone()];
        let pr = optimize_prayer_from_attacks(&all_attacks, "YooMXoRoB", Some(&loadout)).unwrap();
        let pa: [String; 4] = [pr.sequence[0].clone(), pr.sequence[1].clone(), pr.sequence[2].clone(), pr.sequence[3].clone()];
        let dmg = calc_sim_damage_from_attacks(&result.attacks, &pa, Some(&loadout), None);
        println!("\nPrayer: {:?}  Damage: {} (died: {})", pr.sequence, dmg.damage, dmg.died);
    }

    #[test]
    fn test_bb_mobs_die() {
        let pillar_config = [true, false, false];
        let loadout = get_loadout("blood_barrage");
        let mut timeouts = 0;
        let mut total = 0;
        for ty in (1..=30).step_by(3) {
            for tx in (1..=29).step_by(3) {
                total += 1;
                let result = hl_run_sim("YooMXoRoB", tx, ty, &pillar_config, &loadout, 650, None);
                if let Some(r) = result {
                    if r.status == "timeout" {
                        timeouts += 1;
                        println!("TIMEOUT ({},{}): tick={} dead={}/{}", tx, ty, r.completed_tick,
                            r.mobs.iter().filter(|m| m.dead).count(), r.mobs.len());
                    }
                }
            }
        }
        println!("Timeouts: {}/{} tiles", timeouts, total);
        assert!(timeouts == 0, "{} tiles timed out!", timeouts);
    }
}
