use crate::constants::*;

/// A pillar entity
#[derive(Debug, Clone)]
pub struct Pillar {
    pub x: i32,
    pub y: i32,
    pub size: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub is_pillar: bool,
    pub dead: bool,
    pub id: String,
}

/// The arena region: entities, pillars, and precomputed blocked tile grid
#[derive(Debug, Clone)]
pub struct Region {
    pub entities: Vec<(i32, i32, i32)>, // (x, y, size) for collision
    pub pillars: Vec<Pillar>,
    pub blocked: Vec<u8>, // 64×64 = 4096 bytes, index = (x << 6) | y
}

/// Create a region with the given pillar configuration
pub fn create_region(pillar_config: &[bool; 3]) -> Region {
    let mut entities: Vec<(i32, i32, i32)> = Vec::new();

    // Arena border walls
    for x in (ARENA_X_MIN - 1)..=(ARENA_X_MAX + 1) {
        entities.push((x, ARENA_Y_MIN - 1, 1));
        entities.push((x, ARENA_Y_MAX + 1, 1));
    }
    for y in ARENA_Y_MIN..=ARENA_Y_MAX {
        entities.push((ARENA_X_MIN - 1, y, 1));
        entities.push((ARENA_X_MAX + 1, y, 1));
    }

    let mut pillars = Vec::new();
    for (i, &(key, px, py, psize)) in PILLAR_LOCS.iter().enumerate() {
        if pillar_config[i] {
            let p = Pillar {
                x: px, y: py, size: psize,
                hp: 255, max_hp: 255,
                is_pillar: true, dead: false,
                id: format!("pillar{}", key),
            };
            pillars.push(p);
        }
    }

    // Build blocked tile grid
    let mut blocked = vec![0u8; BLOCKED_GRID_SIZE];
    // Border entities
    for &(ex, ey, es) in &entities {
        let ex1 = ex + es - 1;
        let ey0 = ey - es + 1;
        for bx in ex..=ex1 {
            for by in ey0..=ey {
                let idx = ((bx << 6) | by) as usize;
                if idx < BLOCKED_GRID_SIZE {
                    blocked[idx] = 1;
                }
            }
        }
    }
    // Pillars
    for p in &pillars {
        let ex1 = p.x + p.size - 1;
        let ey0 = p.y - p.size + 1;
        for bx in p.x..=ex1 {
            for by in ey0..=p.y {
                let idx = ((bx << 6) | by) as usize;
                if idx < BLOCKED_GRID_SIZE {
                    blocked[idx] = 1;
                }
            }
        }
    }

    Region { entities, pillars, blocked }
}
