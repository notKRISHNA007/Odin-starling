//! Which dungeon room is where, and which way it faces. Ported from Odin's
//! `WorldScan` and `DungeonRoom`. Only loaded chunks can be read, so rooms
//! appear as you get near them and are remembered for the run.
use crate::data::{ROOMS, RoomDef};
use crate::rooms::{self, Cell};
use mod_api::{ClientHost, LevelRef};

pub type Pos = [i32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rotation {
    North,
    South,
    West,
    East,
}

/// A room's position and facing. `clay` is the corner with blue terracotta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub rotation: Rotation,
    pub clay: [i32; 2],
}

impl Frame {
    /// Room coordinates to world coordinates.
    pub fn real(&self, [x, y, z]: Pos) -> Pos {
        let [x, z] = match self.rotation {
            Rotation::North => [-x, -z],
            Rotation::West => [-z, x],
            Rotation::South => [x, z],
            Rotation::East => [z, -x],
        };
        [x + self.clay[0], y, z + self.clay[1]]
    }

    /// World coordinates to room coordinates.
    pub fn relative(&self, [x, y, z]: Pos) -> Pos {
        let (x, z) = (x - self.clay[0], z - self.clay[1]);
        let [x, z] = match self.rotation {
            Rotation::North => [-x, -z],
            Rotation::West => [z, -x],
            Rotation::South => [x, z],
            Rotation::East => [-z, x],
        };
        [x, y, z]
    }
}

pub struct Room {
    pub def: &'static RoomDef,
    pub cells: Vec<Cell>,
    pub frame: Option<Frame>,
    roof: i32,
    pub visited: bool,
}

pub struct Scanner {
    pub rooms: Vec<Room>,
    owner: [Option<usize>; 36],
    current: Option<usize>,
    next: usize,
    /// The player's cell when no known room matches it, for `/odin room`.
    pub unknown: Option<i32>,
}

impl Default for Scanner {
    fn default() -> Self {
        Self { rooms: Vec::new(), owner: [None; 36], current: None, next: 0, unknown: None }
    }
}

fn center(c: i32) -> i32 {
    -185 + 32 * c
}

fn size(shape: &str) -> usize {
    match shape {
        "1x1" => 1,
        "1x2" => 2,
        "1x3" | "L" => 3,
        _ => 4,
    }
}

/// Facing of a room bigger than one cell, from which cells it covers.
pub fn layout(cells: &[Cell], shape: &str) -> Option<Frame> {
    let min = [cells.iter().map(|c| c[0]).min()?, cells.iter().map(|c| c[1]).min()?];
    let max = [cells.iter().map(|c| c[0]).max()?, cells.iter().map(|c| c[1]).max()?];
    let ([west, north], [east, south]) = (min.map(center), max.map(center));
    let (rotation, clay) = if shape == "L" {
        // The empty corner of the two by two square decides it.
        if !cells.contains(&[max[0], min[1]]) {
            (Rotation::South, [west - 15, north - 15])
        } else if !cells.contains(&[min[0], max[1]]) {
            (Rotation::North, [east + 15, south + 15])
        } else if !cells.contains(&max) {
            (Rotation::West, [east + 15, north - 15])
        } else {
            (Rotation::East, [west - 15, south + 15])
        }
    } else if min[0] == max[0] {
        (Rotation::West, [west + 15, north - 15])
    } else {
        (Rotation::South, [west - 15, north - 15])
    };
    Some(Frame { rotation, clay })
}

/// The four corners a one-cell room can have its blue terracotta in.
fn corners(cell: Cell) -> [Frame; 4] {
    let [x, z] = cell.map(center);
    [
        Frame { rotation: Rotation::North, clay: [x + 15, z + 15] },
        Frame { rotation: Rotation::South, clay: [x - 15, z - 15] },
        Frame { rotation: Rotation::West, clay: [x + 15, z - 15] },
        Frame { rotation: Rotation::East, clay: [x - 15, z + 15] },
    ]
}

/// Whether the cell continues into a neighbour. Unknown until all of its
/// edges are loaded. Doors sit in the middle, so look well away from it.
fn joined(cell: Cell, block: &dyn Fn(Pos) -> Option<String>) -> Option<bool> {
    let [x, z] = cell.map(center);
    let mut found = false;
    for (axis, side) in [(0, 16), (0, -16), (1, 16), (1, -16)] {
        if !(0..6).contains(&(cell[axis] + side / 16)) {
            continue;
        }
        for off in [-10, 10] {
            let [px, pz] = if axis == 0 { [x + side, z + off] } else { [x + off, z + side] };
            for y in 60..=110 {
                let id = block([px, y, pz])?;
                found |= !matches!(id.as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air");
            }
        }
    }
    Some(found)
}

impl Scanner {
    pub fn room(&self) -> Option<&Room> {
        self.current.map(|i| &self.rooms[i])
    }

    /// Index of the room at a map cell.
    pub fn at(&self, [x, z]: Cell) -> Option<usize> {
        self.owner[(z * 6 + x) as usize]
    }

    fn add(&mut self, cell: Cell, def: &'static RoomDef, roof: i32) {
        // Every room appears at most once in a dungeon.
        let i = self.rooms.iter().position(|r| r.def.name == def.name).unwrap_or_else(|| {
            self.rooms.push(Room { def, cells: Vec::new(), frame: None, roof, visited: false });
            self.rooms.len() - 1
        });
        self.rooms[i].cells.push(cell);
        self.owner[(cell[1] * 6 + cell[0]) as usize] = Some(i);
    }

    /// Reads a cell. False when it is not loaded or empty.
    fn read(&mut self, cell: Cell, here: bool, block: &dyn Fn(Pos) -> Option<String>) -> bool {
        let [x, z] = cell.map(center);
        let column = |y| block([x, y, z]);
        // Skip empty or unloaded cells cheaply.
        if column(69).is_none_or(|id| id == "minecraft:void_air") {
            return false;
        }
        let Some(core) = rooms::core(column) else { return false };
        let mut defs = ROOMS.iter().filter(|r| r.cores.contains(&core));
        let mut def = defs.next();
        if let Some(other) = defs.next() {
            // Ice Fill and Withermancer share a signature; only one is a single cell.
            let Some(joined) = joined(cell, block) else { return false };
            if def.is_some_and(|d| (d.shape != "1x1") != joined) {
                def = Some(other);
            }
        }
        if here {
            self.unknown = if def.is_none() { Some(core) } else { None };
        }
        let roof = (12..=140).rev().find(|&y| {
            column(y).is_some_and(|id| {
                !matches!(id.as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:gold_block")
            })
        });
        if let (Some(def), Some(roof)) = (def, roof) {
            self.add(cell, def, roof);
        }
        true
    }

    fn face(&mut self, block: &dyn Fn(Pos) -> Option<String>) {
        for room in self.rooms.iter_mut().filter(|r| r.frame.is_none()) {
            if room.cells.len() < size(room.def.shape) {
                continue;
            }
            room.frame = if room.def.shape != "1x1" {
                layout(&room.cells, room.def.shape)
            } else if room.def.name == "Fairy" {
                // No blue terracotta; Odin always treats it as facing south.
                Some(corners(room.cells[0])[1])
            } else {
                corners(room.cells[0]).into_iter().find(|f| {
                    block([f.clay[0], room.roof, f.clay[1]]).is_some_and(|id| id == "minecraft:blue_terracotta")
                })
            };
        }
    }

    /// Reads a few unknown cells and finds the player's room.
    pub fn tick(&mut self, host: &dyn ClientHost, level: LevelRef, at: [f64; 3]) {
        self.step(at, &|p| level.block_state(host, p).and_then(|s| s.block().id(host)).map(String::from));
    }

    fn step(&mut self, at: [f64; 3], block: &dyn Fn(Pos) -> Option<String>) {
        let here = rooms::cell(at[0], at[2]);
        // The player's own cell first, then the rest in turn.
        if let Some(cell) = here.filter(|&c| self.at(c).is_none()) {
            self.read(cell, true, block);
        }
        for _ in 0..36 {
            self.next = (self.next + 1) % 36;
            let cell = [self.next as i32 % 6, self.next as i32 / 6];
            // One full read per step keeps this light on a phone.
            if self.at(cell).is_none() && Some(cell) != here && self.read(cell, false, block) {
                break;
            }
        }
        self.face(block);
        self.current = here.and_then(|c| self.at(c));
        if let Some(i) = self.current {
            self.rooms[i].visited = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn coordinates_round_trip_every_facing() {
        for frame in corners([2, 3]) {
            for p in [[0, 70, 0], [20, 69, 6], [3, 80, 29]] {
                assert_eq!(frame.relative(frame.real(p)), p, "{frame:?}");
                // Room coordinates 0 to 30 stay inside the cell.
                let [x, _, z] = frame.real(p);
                assert_eq!(rooms::cell(f64::from(x), f64::from(z)), Some([2, 3]), "{frame:?}");
            }
        }
    }

    /// However a room is turned, its cells must land on the same room coordinates.
    #[test]
    fn turned_rooms_read_the_same() {
        let shape = |cells: &[Cell], shape: &str| -> BTreeSet<Pos> {
            let f = layout(cells, shape).unwrap();
            cells.iter().map(|c| f.relative([center(c[0]), 0, center(c[1])])).collect()
        };
        let l = shape(&[[0, 0], [0, 1], [1, 1]], "L");
        assert_eq!(shape(&[[0, 0], [1, 0], [1, 1]], "L"), l);
        assert_eq!(shape(&[[0, 0], [1, 0], [0, 1]], "L"), l);
        assert_eq!(shape(&[[1, 0], [0, 1], [1, 1]], "L"), l);
        assert_eq!(shape(&[[0, 0], [1, 0]], "1x2"), shape(&[[3, 2], [3, 3]], "1x2"));
        let four = [[0, 0], [1, 0], [2, 0], [3, 0]];
        assert_eq!(shape(&four, "1x4"), shape(&four.map(|[a, b]| [b, a]), "1x4"));
    }

    #[test]
    fn finds_a_room_and_its_facing() {
        // A fake column cannot reproduce a real signature, so add the room by hand.
        for frame in corners([1, 1]) {
            let mut s = Scanner::default();
            let quiz = ROOMS.iter().find(|r| r.name == "Quiz").unwrap();
            s.add([1, 1], quiz, 90);
            let clay = [frame.clay[0], 90, frame.clay[1]];
            s.step([f64::from(center(1)), 70.0, f64::from(center(1))], &|p| {
                (p == clay).then(|| "minecraft:blue_terracotta".into())
            });
            assert_eq!(s.room().unwrap().frame, Some(frame));
        }
    }

    #[test]
    fn shared_signatures_differ_in_size() {
        for (i, a) in ROOMS.iter().enumerate() {
            for b in ROOMS[i + 1..].iter().filter(|b| b.cores.iter().any(|c| a.cores.contains(c))) {
                assert_ne!(a.shape == "1x1", b.shape == "1x1", "{} {}", a.name, b.name);
            }
        }
        let air = |_: Pos| Some("minecraft:air".to_string());
        assert_eq!(joined([2, 2], &air), Some(false));
        assert_eq!(joined([2, 2], &|_| None), None);
        let wall = |p: Pos| {
            let gap = p[0] == center(2) + 16;
            Some(if gap { "minecraft:stone" } else { "minecraft:air" }.to_string())
        };
        assert_eq!(joined([2, 2], &wall), Some(true));
        assert_eq!(joined([4, 2], &wall), Some(false));
    }
}
