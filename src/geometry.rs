use crate::constants::*;

/// Chebyshev distance (max of axis distances)
pub fn chebyshev(x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
    let dx = (x2 - x1).abs();
    let dy = (y2 - y1).abs();
    dx.max(dy)
}

/// Axis-aligned bounding box collision: does an s×s box at (x,y) overlap an s2×s2 box at (x2,y2)?
/// (x,y) is SW corner, so the box spans x..x+s-1, y-s+1..y
pub fn collision_math(x: i32, y: i32, s: i32, x2: i32, y2: i32, s2: i32) -> bool {
    !(x > x2 + s2 - 1 || x + s - 1 < x2 || y - s + 1 > y2 || y < y2 - s2 + 1)
}

/// Closest tile to target within a mob's footprint
pub fn closest_tile_to(mob_x: i32, mob_y: i32, mob_size: i32, tx: i32, ty: i32) -> (i32, i32) {
    let x = mob_x.max(tx.min(mob_x + mob_size - 1));
    let y = (mob_y - mob_size + 1).max(ty).min(mob_y);
    (x, y)
}

/// Chebyshev distance from point to a mob (closest tile)
pub fn dist_to_mob(px: i32, py: i32, mob_x: i32, mob_y: i32, mob_size: i32) -> i32 {
    let (cx, cy) = closest_tile_to(mob_x, mob_y, mob_size, px, py);
    chebyshev(px, py, cx, cy)
}

/// Check if a tile collides with any entity
pub fn collides_with_entities(x: i32, y: i32, s: i32, entities: &[(i32, i32, i32)]) -> bool {
    for &(ex, ey, es) in entities {
        if collision_math(x, y, s, ex, ey, es) {
            return true;
        }
    }
    false
}

/// Raycast for line of sight
pub fn raycast(blocked: &[u8], x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let dx_abs = dx.abs();
    let dy_abs = dy.abs();

    if dx_abs == 0 && dy_abs == 0 {
        return true;
    }

    if dx_abs > dy_abs {
        let x_inc = if dx > 0 { 1 } else { -1 };
        let slope = ((dy << 16) / dx_abs) as i32;
        let mut y = (y1 << 16) + 0x8000;
        if dy < 0 { y -= 1; }
        let mut x_tile = x1;
        while x_tile != x2 {
            x_tile += x_inc;
            let y_tile = (y as u32 >> 16) as i32;
            let idx = ((x_tile << 6) | y_tile) as usize;
            if idx < BLOCKED_GRID_SIZE && blocked[idx] != 0 {
                return false;
            }
            y += slope;
            let ny = (y as u32 >> 16) as i32;
            if ny != y_tile {
                let nidx = ((x_tile << 6) | ny) as usize;
                if nidx < BLOCKED_GRID_SIZE && blocked[nidx] != 0 {
                    return false;
                }
            }
        }
    } else {
        let y_inc = if dy > 0 { 1 } else { -1 };
        let slope = ((dx << 16) / dy_abs) as i32;
        let mut x = (x1 << 16) + 0x8000;
        if dx < 0 { x -= 1; }
        let mut y_tile = y1;
        while y_tile != y2 {
            y_tile += y_inc;
            let x_tile = (x as u32 >> 16) as i32;
            let idx = ((x_tile << 6) | y_tile) as usize;
            if idx < BLOCKED_GRID_SIZE && blocked[idx] != 0 {
                return false;
            }
            x += slope;
            let nx = (x as u32 >> 16) as i32;
            if nx != x_tile {
                let nidx = ((nx << 6) | y_tile) as usize;
                if nidx < BLOCKED_GRID_SIZE && blocked[nidx] != 0 {
                    return false;
                }
            }
        }
    }
    true
}

/// Line of sight check between two entities
pub fn has_line_of_sight(
    blocked: &[u8],
    x1: i32, y1: i32, s: i32,
    x2: i32, y2: i32,
    r: i32, is_npc: bool,
) -> bool {
    let idx1 = ((x1 << 6) | y1) as usize;
    let idx2 = ((x2 << 6) | y2) as usize;
    if blocked[idx1] != 0 || blocked[idx2] != 0 {
        return false;
    }
    if collision_math(x1, y1, s, x2, y2, 1) {
        return false;
    }
    if r == 1 {
        // Melee range check
        let dx = x2 - x1;
        let dy = y2 - y1;
        return (dx < s && dx >= 0 && (dy == 1 || dy == -s))
            || (dy > -s && dy <= 0 && (dx == -1 || dx == s));
    }
    if is_npc {
        let (tx, ty) = closest_tile_to(x1, y1, s, x2, y2);
        return has_line_of_sight(blocked, x2, y2, 1, tx, ty, r, false);
    }
    if (x2 - x1).abs() > r || (y2 - y1).abs() > r {
        return false;
    }
    raycast(blocked, x1, y1, x2, y2)
}

/// Mob has LOS to target
pub fn mob_has_los(blocked: &[u8], mob_x: i32, mob_y: i32, mob_size: i32, mob_range: i32, tx: i32, ty: i32) -> bool {
    if mob_range == 1 {
        is_within_melee_range(mob_x, mob_y, mob_size, tx, ty)
    } else {
        has_line_of_sight(blocked, mob_x, mob_y, mob_size, tx, ty, mob_range, true)
    }
}

/// Player has LOS to mob
pub fn player_has_los(blocked: &[u8], px: i32, py: i32, mob_x: i32, mob_y: i32, mob_size: i32, range: i32) -> bool {
    let (cp_x, cp_y) = closest_tile_to(mob_x, mob_y, mob_size, px, py);
    has_line_of_sight(blocked, px, py, 1, cp_x, cp_y, range, false)
}

/// Melee adjacency check
pub fn is_within_melee_range(mob_x: i32, mob_y: i32, mob_size: i32, tx: i32, ty: i32) -> bool {
    let dx = tx - mob_x;
    let dy = ty - mob_y;
    let s = mob_size;
    (dx < s && dx >= 0 && (dy == 1 || dy == -s))
        || (dy > -s && dy <= 0 && (dx == -1 || dx == s))
}

/// Secondary melee range (1 tile from footprint, including diagonals)
pub fn is_within_secondary_melee_range(mob_x: i32, mob_y: i32, mob_size: i32, tx: i32, ty: i32) -> bool {
    let (cx, cy) = closest_tile_to(mob_x, mob_y, mob_size, tx, ty);
    chebyshev(tx, ty, cx, cy) == 1
}

/// Can use secondary melee (mager/ranger/blob adjacent to player)
pub fn can_use_secondary_melee(mob_type: &str, mob_x: i32, mob_y: i32, mob_size: i32, px: i32, py: i32) -> bool {
    (mob_type == "mager" || mob_type == "ranger" || mob_type == "blob")
        && is_within_secondary_melee_range(mob_x, mob_y, mob_size, px, py)
}

/// Find closest face tile (melee-adjacent, non-diagonal) with N/S priority on ties
pub fn get_closest_face_tile(
    blocked: &[u8],
    mob_x: i32, mob_y: i32, mob_size: i32,
    px: i32, py: i32,
) -> Option<(i32, i32)> {
    let s = mob_size;
    let mx = mob_x;
    let my = mob_y;
    let mut best_dist = i32::MAX;
    let mut best_man = i32::MAX;
    let mut best_tile: Option<(i32, i32, bool)> = None; // (x, y, is_ns)

    let check = |best_dist: &mut i32, best_man: &mut i32, best_tile: &mut Option<(i32, i32, bool)>, x: i32, y: i32, is_ns: bool| {
        let idx = ((x << 6) | y) as usize;
        if idx < BLOCKED_GRID_SIZE && blocked[idx] != 0 {
            return;
        }
        let d = chebyshev(px, py, x, y);
        let m = (px - x).abs() + (py - y).abs();
        let better = d < *best_dist
            || (d == *best_dist && is_ns && best_tile.map_or(true, |bt| !bt.2))
            || (d == *best_dist && (is_ns == best_tile.map_or(true, |bt| bt.2)) && m < *best_man);
        if better {
            *best_dist = d;
            *best_man = m;
            *best_tile = Some((x, y, is_ns));
        }
    };

    // South face
    for x in mx..mx + s {
        check(&mut best_dist, &mut best_man, &mut best_tile, x, my + 1, true);
    }
    // North face
    for x in mx..mx + s {
        check(&mut best_dist, &mut best_man, &mut best_tile, x, my - s, true);
    }
    // West face
    if mx - 1 >= ARENA_X_MIN {
        for y in (my - s + 1)..=my {
            check(&mut best_dist, &mut best_man, &mut best_tile, mx - 1, y, false);
        }
    }
    // East face
    if mx + s <= ARENA_X_MAX {
        for y in (my - s + 1)..=my {
            check(&mut best_dist, &mut best_man, &mut best_tile, mx + s, y, false);
        }
    }

    best_tile.map(|(x, y, _)| (x, y))
}

/// OSRS-style single walk step
pub fn osrs_walk_step(blocked: &[u8], sx: i32, sy: i32, tx: i32, ty: i32) -> Option<(i32, i32)> {
    if sx == tx && sy == ty {
        return None;
    }
    let dx = tx - sx;
    let dy = ty - sy;
    let dx_abs = dx.abs();
    let dy_abs = dy.abs();
    let xs = dx.signum();
    let ys = dy.signum();

    let (nx, ny) = if dx_abs > dy_abs {
        (sx + xs, sy) // straight in X
    } else if dy_abs > dx_abs {
        (sx, sy + ys) // straight in Y
    } else {
        (sx + xs, sy + ys) // diagonal
    };

    if dx_abs == dy_abs {
        // Diagonal: check destination + both cardinal clipping tiles
        let ok = {
            let idx = ((nx << 6) | ny) as usize;
            let idx2 = (((sx + xs) << 6) | sy) as usize;
            let idx3 = ((sx << 6) | (sy + ys)) as usize;
            blocked.get(idx).map_or(false, |&b| b == 0)
                && blocked.get(idx2).map_or(false, |&b| b == 0)
                && blocked.get(idx3).map_or(false, |&b| b == 0)
        };
        if ok {
            return Some((nx, ny));
        }
    } else {
        let idx = ((nx << 6) | ny) as usize;
        if blocked.get(idx).map_or(false, |&b| b == 0) {
            return Some((nx, ny));
        }
    }

    // BFS fallback
    player_bfs(blocked, sx, sy, tx, ty)
}

/// BFS pathfinder: only entity collision, can walk through mobs
pub fn player_bfs(blocked: &[u8], sx: i32, sy: i32, tx: i32, ty: i32) -> Option<(i32, i32)> {
    if sx == tx && sy == ty {
        return None;
    }

    let mut visited = vec![0u8; BLOCKED_GRID_SIZE];
    let start_idx = ((sx << 6) | sy) as usize;
    if start_idx < BLOCKED_GRID_SIZE {
        visited[start_idx] = 1;
    }

    struct Node {
        x: i32, y: i32, parent: usize,
    }
    let mut queue: Vec<Node> = Vec::with_capacity(2000);
    queue.push(Node { x: sx, y: sy, parent: 0 });
    let mut qi: usize = 0;

    while qi < queue.len() && queue.len() < 2000 {
        let node_idx = qi;
        let node_x = queue[qi].x;
        let node_y = queue[qi].y;
        qi += 1;

        if node_x == tx && node_y == ty {
            // Backtrack to find first step
            let mut step_idx = node_idx;
            loop {
                let parent = queue[step_idx].parent;
                if step_idx == 0 || (queue[parent].x == sx && queue[parent].y == sy) {
                    return Some((queue[step_idx].x, queue[step_idx].y));
                }
                step_idx = parent;
            }
        }

        for d in 0..8 {
            let (dx, dy) = BFS_DIRS[d];
            let nx = node_x + dx;
            let ny = node_y + dy;

            if nx < ARENA_X_MIN || nx > ARENA_X_MAX || ny < ARENA_Y_MIN || ny > ARENA_Y_MAX {
                continue;
            }
            let key = ((nx << 6) | ny) as usize;
            if key >= BLOCKED_GRID_SIZE || visited[key] != 0 {
                continue;
            }
            if blocked[key] != 0 {
                continue;
            }
            // Diagonal: check both cardinal neighbors
            if d >= 4 {
                let k1 = (((node_x + dx) << 6) | node_y) as usize;
                let k2 = ((node_x << 6) | (node_y + dy)) as usize;
                if k1 < BLOCKED_GRID_SIZE && blocked[k1] != 0 { continue; }
                if k2 < BLOCKED_GRID_SIZE && blocked[k2] != 0 { continue; }
            }
            visited[key] = 1;
            queue.push(Node { x: nx, y: ny, parent: node_idx });
        }
    }

    // No path — try direct step as fallback
    let dx = (tx - sx).signum();
    let dy = (ty - sy).signum();
    let nx = sx + dx;
    let ny = sy + dy;

    if dx != 0 && dy != 0 {
        let k1 = ((nx << 6) | ny) as usize;
        let k2 = (((sx + dx) << 6) | sy) as usize;
        let k3 = ((sx << 6) | (sy + dy)) as usize;
        let ok1 = blocked.get(k1).map_or(false, |&b| b == 0);
        let ok2 = blocked.get(k2).map_or(false, |&b| b == 0);
        let ok3 = blocked.get(k3).map_or(false, |&b| b == 0);
        if ok1 && ok2 && ok3 { return Some((nx, ny)); }
        if ok2 { return Some((sx + dx, sy)); }
        if ok3 { return Some((sx, sy + dy)); }
    } else if dx != 0 {
        let k1 = ((nx << 6) | ny) as usize;
        if blocked.get(k1).map_or(false, |&b| b == 0) { return Some((nx, ny)); }
    } else if dy != 0 {
        let k1 = ((nx << 6) | ny) as usize;
        if blocked.get(k1).map_or(false, |&b| b == 0) { return Some((nx, ny)); }
    }
    None
}

/// Delays for monster projectiles
pub fn delay_from_hit_tick_list(list: &[i32], dist: i32) -> i32 {
    let d = dist.max(1);
    let hit_tick = list[d.min(list.len() as i32) as usize - 1];
    hit_tick - 1
}

/// Monster projectile origin (tile from which projectile fires)
pub fn monster_projectile_origin(mob_type: &str, mob_x: i32, mob_y: i32) -> (i32, i32) {
    match mob_type {
        "mager" => (mob_x + 2, mob_y - 2),      // NE tile of central 2x2
        "bat" => (mob_x, mob_y),                  // SW tile of 2x2
        "ranger" | "blob" => (mob_x + 1, mob_y - 1), // center tile of 3x3
        _ => (mob_x, mob_y),
    }
}

/// Monster projectile distance from origin to player
pub fn monster_projectile_distance(px: i32, py: i32, mob_type: &str, mob_x: i32, mob_y: i32) -> i32 {
    let (ox, oy) = monster_projectile_origin(mob_type, mob_x, mob_y);
    chebyshev(px, py, ox, oy)
}

/// Delay for monster projectile
pub fn monster_projectile_delay(mob_type: &str, style: &str, px: i32, py: i32, mob_x: i32, mob_y: i32, mob_size: i32) -> i32 {
    if style == "melee" { return 1; }
    let origin_dist = monster_projectile_distance(px, py, mob_type, mob_x, mob_y);

    match mob_type {
        "mager" => delay_from_hit_tick_list(PROJ_HIT_TICKS_MAGER, origin_dist),
        "ranger" => delay_from_hit_tick_list(PROJ_HIT_TICKS_RANGER, origin_dist),
        "bat" => delay_from_hit_tick_list(PROJ_HIT_TICKS_BAT, origin_dist),
        "blob" => {
            let list = if style == "range" { PROJ_HIT_TICKS_BLOB_RANGE } else { PROJ_HIT_TICKS_BLOB_MAGE };
            delay_from_hit_tick_list(list, origin_dist)
        }
        _ => {
            let edge_dist = dist_to_mob(px, py, mob_x, mob_y, mob_size);
            match mob_type {
                "bloblet_range" => magic_delay(edge_dist),
                _ if style == "range" => ranged_delay(edge_dist),
                _ => magic_delay(edge_dist),
            }
        }
    }
}

fn ranged_delay(dist: i32) -> i32 {
    if dist <= 4 { 2 } else if dist <= 8 { 3 } else if dist <= 11 { 4 } else { 5 }
}

fn magic_delay(dist: i32) -> i32 {
    if dist <= 6 { 2 } else if dist <= 10 { 3 } else if dist <= 14 { 4 } else { 5 }
}

/// Player projectile delays
pub fn player_blowpipe_delay() -> i32 { 2 }
pub fn player_ayak_delay(dist: i32) -> i32 { if dist <= 2 { 2 } else { 3 } }
pub fn player_barrage_delay(dist: i32) -> i32 {
    if dist <= 1 { 2 } else if dist <= 3 { 3 } else if dist <= 7 { 4 } else { 5 }
}

pub fn player_projectile_delay(atk_speed: i32, is_blood_barrage: bool, px: i32, py: i32, target_x: i32, target_y: i32, target_size: i32) -> i32 {
    if atk_speed == 2 {
        return player_blowpipe_delay(); // blowpipe
    }
    if is_blood_barrage {
        let sw_dist = chebyshev(px, py, target_x, target_y);
        return player_barrage_delay(sw_dist);
    }
    let dist = dist_to_mob(px, py, target_x, target_y, target_size);
    player_ayak_delay(dist) // mage tank
}

/// Resolve monster attack stats from loadout
pub fn resolve_monster_atk_stats(stats: &crate::constants::MonsterAtkKind, style: &str) -> Option<crate::constants::MonsterAtkStats> {
    match stats {
        crate::constants::MonsterAtkKind::Simple(s) => Some(s.clone()),
        crate::constants::MonsterAtkKind::Blob(b) => {
            if style == "magic" { Some(b.mage.clone()) }
            else if style == "range" { Some(b.range.clone()) }
            else { Some(b.range.clone()) }
        }
        crate::constants::MonsterAtkKind::Ranger(r) => {
            if style == "melee" { r.melee.clone() }
            else { Some(crate::constants::MonsterAtkStats { max: r.max, acc: r.acc }) }
        }
    }
}
