use crate::constants::*;

#[derive(Debug, Clone)]
pub struct SpawnEntry {
    pub mob_type: String, // "mager", "ranger", etc. or "nothing"
    pub x: i32,
    pub y: i32,
    pub inf_num: i32, // infernoscouter index number (1-based)
}

/// Parse a spawn code string like "YooMXoRoB" into spawn entries.
/// Returns (spawns, has_index_info, error_message)
pub fn parse_spawn_code(code: &str) -> Result<(Vec<SpawnEntry>, bool), String> {
    let code = code.trim().to_uppercase();
    if code.is_empty() {
        return Err("Enter a spawn code".to_string());
    }

    let mut spawns: Vec<SpawnEntry> = Vec::new();
    let chars: Vec<char> = code.chars().collect();
    let mut i = 0;
    let mut pos = 0;

    while i < chars.len() && pos < 9 {
        let ch = chars[i];
        let mob_type = match ch {
            'M' => "mager",
            'R' => "ranger",
            'X' => "meleer",
            'B' => "blob",
            'Y' => "bat",
            'O' => "nothing",
            _ => return Err(format!("Unknown '{}' at position {}", ch, i + 1)),
        };
        i += 1;

        // Optional infernoscouter index digit after mob char
        let mut inf_num = 0;
        if i < chars.len() && chars[i] >= '1' && chars[i] <= '9' {
            inf_num = chars[i].to_digit(10).unwrap() as i32;
            i += 1;
        }

        let (sx, sy) = SPAWN_LOCATIONS[pos];
        spawns.push(SpawnEntry { mob_type: mob_type.to_string(), x: sx, y: sy, inf_num });
        pos += 1;
    }

    // Assign implied infernoscouter numbers
    let non_nothing: Vec<&SpawnEntry> = spawns.iter().filter(|s| s.mob_type != "nothing").collect();
    let has_explicit = non_nothing.iter().any(|s| s.inf_num > 0);

    if has_explicit {
        let used_nums: std::collections::HashSet<i32> = non_nothing.iter()
            .filter(|s| s.inf_num > 0)
            .map(|s| s.inf_num)
            .collect();
        let mut remaining: Vec<i32> = (1..=non_nothing.len() as i32)
            .filter(|n| !used_nums.contains(n))
            .collect();
        remaining.sort_by(|a, b| b.cmp(a)); // assign highest remaining first

        let mut ri = 0;
        for s in spawns.iter_mut() {
            if s.mob_type == "nothing" { continue; }
            if s.inf_num == 0 && ri < remaining.len() {
                s.inf_num = remaining[ri];
                ri += 1;
            }
        }
    }

    Ok((spawns, has_explicit))
}
