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

/// None when the chunk is not loaded.
fn passable(host: &dyn ClientHost, level: LevelRef, at: [i32; 3]) -> Option<bool> {
    let id = block_id(host, level, at)?;
    if id.ends_with(":air") || id.ends_with("_air") || thin(id) {
        return Some(true);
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
    let camera = host.camera()?;
    let (yaw, pitch) = (f64::from(camera.yaw).to_radians(), f64::from(camera.pitch).to_radians());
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
            let blocked = block_id(host, level, above).is_some_and(|id| {
                thin(id) && !id.ends_with("_button") && !id.ends_with("lever")
            });
            !blocked && passable(host, level, above) == Some(true)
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
}
