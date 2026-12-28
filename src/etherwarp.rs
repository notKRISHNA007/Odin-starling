//! Etherwarp target preview (display only).
use crate::items::Gear;
use mod_api::{ClientHost, LevelRef};

pub struct Target {
    pub at: [i32; 3],
    pub ok: bool,
}

fn block_id<'a>(host: &'a dyn ClientHost, level: LevelRef, at: [i32; 3]) -> Option<&'a str> {
    level.block_state(host, at)?.block().id(host)
}

/// Blocks Etherwarp passes through although they have a shape.
fn thin(id: &str) -> bool {
    ["_head", "_skull", "ladder", "flower_pot", "_button", "lever", "repeater", "comparator",
        "redstone_torch"]
        .iter()
        .any(|s| id.ends_with(s))
        || id.starts_with("minecraft:potted_")
}

/// Blocks that stop the ray, as they are what gets clicked, but leave room to
/// stand in (Odin's `noHitbox`).
fn no_hitbox(id: &str) -> bool {
    ["_sign", "_banner", "_pressure_plate", "tripwire_hook"].iter().any(|s| id.ends_with(s))
}

/// Blocks the ray passes through that still leave no room to stand (Odin's
/// `blocksFeet`).
fn blocks_feet(id: &str) -> bool {
    // A piston's head is not a skull.
    let head = id.ends_with("_head") && !id.ends_with("piston_head");
    head || ["_skull", "ladder", "flower_pot", "repeater", "comparator"].iter().any(|s| id.ends_with(s))
        || id.starts_with("minecraft:potted_")
}

/// What a block's name says about the ray passing; None to ask its shape.
fn passes(id: &str) -> Option<bool> {
    if no_hitbox(id) {
        Some(false)
    } else if id.ends_with(":air") || id.ends_with("_air") || thin(id) {
        Some(true)
    } else {
        None
    }
}

/// Whether the cell above a target has room for the player.
fn leaves_room(id: &str, passable: bool) -> bool {
    no_hitbox(id) || passable && !blocks_feet(id)
}

/// None when the chunk is not loaded.
fn passable(host: &dyn ClientHost, level: LevelRef, at: [i32; 3]) -> Option<bool> {
    let id = block_id(host, level, at)?;
    if let Some(known) = passes(id) {
        return Some(known);
    }
    let [x, y, z] = at.map(f64::from);
    let cell = [x + 0.01, y + 0.01, z + 0.01, x + 0.99, y + 0.99, z + 0.99];
    Some(!level.has_collisions(host, cell)?)
}

/// The cells a ray crosses, in order.
pub fn cells(start: [f64; 3], dir: [f64; 3], length: f64) -> impl Iterator<Item = [i32; 3]> {
    let mut cell = start.map(|v| v.floor() as i32);
    let step = dir.map(|d| if d < 0.0 { -1 } else { 1 });
    let delta = dir.map(|d| (1.0 / d).abs());
    let mut next: [f64; 3] = std::array::from_fn(|i| {
        if dir[i] == 0.0 {
            return f64::INFINITY;
        }
        let edge = f64::from(cell[i] + i32::from(step[i] > 0));
        (edge - start[i]).abs() * delta[i]
    });
    let mut travelled = 0.0;
    std::iter::from_fn(move || {
        if travelled > length {
            return None;
        }
        let out = cell;
        let axis = (0..3).min_by(|&a, &b| next[a].total_cmp(&next[b]))?;
        travelled = next[axis];
        next[axis] += delta[axis];
        cell[axis] += step[axis];
        Some(out)
    })
}

/// The eye position and look direction, and the level they are in.
fn sight(host: &dyn ClientHost, sneaking: bool) -> Option<(LevelRef, [f64; 3], [f64; 3])> {
    let entity = host.local_player()?.entity();
    let [x, y, z] = entity.position_at(host, 1.0)?;
    let level = entity.level(host)?;
    // The player's look, not the camera's: the front view turns that round.
    let [yaw, pitch] = entity.rotation(host)?;
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    let dir = [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()];
    Some((level, [x, y + if sneaking { 1.27 } else { 1.62 }, z], dir))
}

/// The first block in the way within `range`.
pub fn looked_at(host: &dyn ClientHost, range: f64, sneaking: bool) -> Option<[i32; 3]> {
    let (level, eye, dir) = sight(host, sneaking)?;
    for at in cells(eye, dir, range) {
        if !passable(host, level, at)? {
            return Some(at);
        }
    }
    None
}

pub fn target(host: &dyn ClientHost, gear: &Gear) -> Option<Target> {
    let held = &gear.held;
    let conduit = held.id == "ETHERWARP_CONDUIT";
    if !(conduit || held.ethermerge && gear.sneaking) {
        return None;
    }
    let (level, eye, dir) = sight(host, gear.sneaking)?;
    for at in cells(eye, dir, 57.0 + f64::from(held.tuned)) {
        if passable(host, level, at)? {
            continue;
        }
        let id = block_id(host, level, at)?;
        let tall = id.ends_with("_fence") || id.ends_with("_wall") || id.ends_with("fence_gate");
        let feet = at[1] + if tall { 2 } else { 1 };
        let clear = |y: i32| {
            let above = [at[0], y, at[2]];
            let open = passable(host, level, above) == Some(true);
            block_id(host, level, above).is_some_and(|id| leaves_room(id, open))
        };
        return Some(Target { at, ok: clear(feet) && clear(feet + 1) });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_walks_cells_in_order() {
        let got: Vec<_> = cells([0.5, 0.5, 0.5], [1.0, 0.0, 0.0], 2.0).collect();
        assert_eq!(got, [[0, 0, 0], [1, 0, 0], [2, 0, 0]]);
    }

    #[test]
    fn signs_and_plates_stop_the_ray_but_leave_room() {
        for id in ["oak_sign", "oak_wall_hanging_sign", "white_wall_banner", "stone_pressure_plate", "tripwire_hook"] {
            let id = format!("minecraft:{id}");
            assert_eq!(passes(&id), Some(false), "{id}");
            assert!(leaves_room(&id, false), "{id}");
        }
        assert_eq!(passes("minecraft:tripwire"), None);
    }

    #[test]
    fn only_some_thin_blocks_leave_no_room() {
        let thin_ones = ["player_head", "wither_skeleton_wall_skull", "comparator", "repeater", "flower_pot", "potted_poppy", "ladder"];
        for id in thin_ones {
            let id = format!("minecraft:{id}");
            assert_eq!(passes(&id), Some(true), "{id}");
            assert!(!leaves_room(&id, true), "{id}");
        }
        for id in ["air", "stone_button", "lever", "redstone_torch", "piston_head"] {
            let id = format!("minecraft:{id}");
            assert_eq!(passes(&id), Some(true), "{id}");
            assert!(leaves_room(&id, true), "{id}");
        }
        assert!(!leaves_room("minecraft:stone", false));
    }
}
