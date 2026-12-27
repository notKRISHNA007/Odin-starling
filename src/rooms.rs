//! Which dungeon room the player is in, so only its doors are shown.
//! Rooms sit on a 32 block grid. Two cells of one large room are joined by
//! blocks across the gap; separate rooms leave the gap empty beside the door.
use mod_api::{ClientHost, LevelRef};

pub type Cell = [i32; 2];

pub fn cell(x: f64, z: f64) -> Option<Cell> {
    let at = |v: f64| (v.floor() as i32 + 201).div_euclid(32);
    let c = [at(x), at(z)];
    c.iter().all(|v| (0..6).contains(v)).then_some(c)
}

fn center(c: i32) -> i32 {
    -185 + 32 * c
}

/// All cells joined to `start`. Rooms are at most four cells.
pub fn flood(start: Cell, joined: impl Fn(Cell, Cell) -> bool) -> Vec<Cell> {
    let mut room = vec![start];
    let mut next = 0;
    while next < room.len() && room.len() < 4 {
        let here = room[next];
        next += 1;
        for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            let there = [here[0] + dx, here[1] + dz];
            if there.iter().all(|v| (0..6).contains(v))
                && !room.contains(&there)
                && room.len() < 4
                && joined(here, there)
            {
                room.push(there);
            }
        }
    }
    room
}

/// Odin's room signature for the fairy room (rooms.json).
const FAIRY: i32 = -645_035_252;

/// Java's `String.hashCode`, which Odin's signatures use.
fn java_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0, |h: i32, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}

/// Odin's `getRoomCore`: the blocks down the middle of a cell, as text.
pub fn core(block: impl Fn(i32) -> Option<String>) -> Option<i32> {
    let mut out = String::new();
    let (mut found, mut bedrock) = (false, 0);
    for y in (12..=140).rev() {
        let id = block(y)?;
        let air = matches!(id.as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air");
        if !found {
            if !air && id != "minecraft:gold_block" {
                found = true;
            } else {
                out.push('0');
            }
        }
        if found {
            if air && bedrock >= 2 && y < 69 {
                out.extend(std::iter::repeat_n('0', (y - 11) as usize));
                break;
            }
            if id == "minecraft:bedrock" {
                bedrock += 1;
            } else {
                bedrock = 0;
                if matches!(id.as_str(), "minecraft:oak_planks" | "minecraft:trapped_chest" | "minecraft:chest") {
                    continue;
                }
            }
            out += "Block{";
            out += &id;
            out.push('}');
        }
    }
    found.then(|| java_hash(&out))
}

/// Looks through the loaded cells for the fairy room.
pub fn find_fairy(host: &dyn ClientHost, level: LevelRef) -> Option<Cell> {
    (0..36).map(|i| [i % 6, i / 6]).find(|&[cx, cz]| {
        let block = |y| {
            level
                .block_state(host, [center(cx), y, center(cz)])
                .and_then(|s| s.block().id(host))
                .map(String::from)
        };
        // Skip empty or unloaded cells cheaply.
        block(69).is_some_and(|id| id != "minecraft:void_air") && core(block) == Some(FAIRY)
    })
}

/// Whether the door belongs to the fairy room and the player is next to it.
pub fn fairy_door(room: &[Cell], fairy: Option<Cell>, door: [i32; 2]) -> bool {
    fairy.is_some_and(|f| {
        touches(&[f], door) && room.iter().any(|c| (c[0] - f[0]).abs() + (c[1] - f[1]).abs() <= 1)
    })
}

pub fn scan(host: &dyn ClientHost, level: LevelRef, start: Cell) -> Vec<Cell> {
    flood(start, |a, b| {
        // Sample the gap well away from the middle, where doors are.
        [-10, 10].into_iter().any(|off| {
            let (x, z) = if a[0] != b[0] {
                ((center(a[0]) + center(b[0])) / 2, center(a[1]) + off)
            } else {
                (center(a[0]) + off, (center(a[1]) + center(b[1])) / 2)
            };
            (60..=110).any(|y| {
                level
                    .block_state(host, [x, y, z])
                    .and_then(|s| s.block().id(host))
                    .is_some_and(|id| !matches!(id, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"))
            })
        })
    })
}

/// Whether the door column at `[x, z]` is on the edge of one of these cells.
pub fn touches(room: &[Cell], [x, z]: [i32; 2]) -> bool {
    room.iter().any(|c| {
        let (dx, dz) = ((x - center(c[0])).abs(), (z - center(c[1])).abs());
        (dx, dz) == (16, 0) || (dx, dz) == (0, 16)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_own_doors() {
        assert_eq!(cell(-185.0, -185.0), Some([0, 0]));
        assert_eq!(cell(-169.5, -185.0), Some([0, 0]));
        assert_eq!(cell(-168.0, -185.0), Some([1, 0]));
        assert_eq!(cell(10.0, 0.0), None);
        let room = [[1, 1]];
        assert!(touches(&room, [center(1) + 16, center(1)]));
        assert!(touches(&room, [center(1), center(1) - 16]));
        assert!(!touches(&room, [center(2) + 16, center(1)]));
    }

    #[test]
    fn fairy_exit_shows_from_next_door() {
        assert_eq!(java_hash("hello"), 99_162_322);
        let fairy = Some([2, 2]);
        let exit = [center(2) + 16, center(2)];
        assert!(fairy_door(&[[1, 2]], fairy, exit));
        assert!(!fairy_door(&[[0, 2]], fairy, exit));
        assert!(!fairy_door(&[[1, 2]], None, exit));
    }

    #[test]
    fn large_rooms_join() {
        // An L: (0,0), (1,0), (1,1).
        let l = [[0, 0], [1, 0], [1, 1]];
        let got = flood([0, 0], |a, b| l.contains(&a) && l.contains(&b));
        assert_eq!(got.len(), 3);
        assert!(touches(&got, [center(1), center(1) + 16]));
    }
}
