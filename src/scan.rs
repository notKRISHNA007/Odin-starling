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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DoorKind {
    Normal,
    Wither,
    Blood,
}

/// A door between two rooms. A wither or blood door turns normal once opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    pub cells: [Cell; 2],
    pub kind: DoorKind,
}

/// Two per cell: the gap to the east and the gap to the south.
const PAIRS: usize = 72;
/// Door gaps looked at in one step.
const LOOKS: u32 = 2;
/// Steps before a cell matching no room is read again. The player's own is
/// sooner, for `/odin room`.
const RETRY_HERE: u32 = 8;
const RETRY_OTHER: u32 = 120;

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
    /// The player's cell when no known room matches it, for `/odin room`.
    pub unknown: Option<i32>,
    /// Doors found, kept for the run.
    pub doors: Vec<Door>,
    /// Gaps known to have no door.
    walls: [bool; PAIRS],
    next_pair: usize,
    /// Unmatched cells: the signature, and the step it was last read.
    misses: [Option<(Option<i32>, u32)>; 36],
    last_here: Option<Cell>,
    steps: u32,
}

impl Default for Scanner {
    fn default() -> Self {
        Self {
            rooms: Vec::new(),
            owner: [None; 36],
            current: None,
            unknown: None,
            doors: Vec::new(),
            walls: [false; PAIRS],
            next_pair: 0,
            misses: [None; 36],
            last_here: None,
            steps: 0,
        }
    }
}

fn center(c: i32) -> i32 {
    -185 + 32 * c
}

fn index([x, z]: Cell) -> usize {
    (z * 6 + x) as usize
}

/// The two cells on either side of a gap.
fn pair(i: usize) -> Option<[Cell; 2]> {
    let a = [(i / 2 % 6) as i32, (i / 12) as i32];
    let b = if i % 2 == 0 { [a[0] + 1, a[1]] } else { [a[0], a[1] + 1] };
    (b[0] < 6 && b[1] < 6).then_some([a, b])
}

/// What is in the middle of the gap between two cells: a door, or nothing
/// (`Some(None)`). Unknown while the column is not loaded.
fn gap([a, b]: [Cell; 2], block: &dyn Fn(Pos) -> Option<String>) -> Option<Option<DoorKind>> {
    let [x, z] = [0, 1].map(|i| (center(a[i]) + center(b[i])) / 2);
    let (mut loaded, mut solid, mut kind) = (false, false, DoorKind::Normal);
    for y in 66..=73 {
        match block([x, y, z])?.as_str() {
            "minecraft:void_air" => continue,
            "minecraft:air" | "minecraft:cave_air" => {}
            id => {
                solid = true;
                if (69..=72).contains(&y) && id == "minecraft:coal_block" {
                    kind = DoorKind::Wither;
                } else if (69..=72).contains(&y) && id == "minecraft:red_terracotta" {
                    kind = DoorKind::Blood;
                }
            }
        }
        loaded = true;
    }
    loaded.then_some(solid.then_some(kind))
}

pub fn size(shape: &str) -> usize {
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
                // Void air is a chunk not there yet, not an empty gap.
                let id = block([px, y, pz]).filter(|id| id != "minecraft:void_air")?;
                found |= !matches!(id.as_str(), "minecraft:air" | "minecraft:cave_air");
            }
        }
    }
    Some(found)
}

impl Scanner {
    pub fn room(&self) -> Option<&Room> {
        self.current.map(|i| &self.rooms[i])
    }

    /// The room the player stands in, even before its facing is known, for the
    /// map and `/odin room`. In a doorway or an unread cell, the held one.
    pub fn here_room(&self) -> Option<(usize, &Room)> {
        let i = self.last_here.and_then(|c| self.at(c)).or(self.current)?;
        Some((i, &self.rooms[i]))
    }

    /// Whether a block column lies in a room other than the held one.
    pub fn elsewhere(&self, [x, _, z]: Pos) -> bool {
        rooms::cell(f64::from(x), f64::from(z)).is_some_and(|c| self.at(c) != self.current)
    }

    /// Index of the room at a map cell.
    pub fn at(&self, [x, z]: Cell) -> Option<usize> {
        self.owner[index([x, z])]
    }

    /// The Fairy room's cell, once scanned.
    pub fn fairy(&self) -> Option<Cell> {
        self.rooms.iter().find(|r| r.def.name == "Fairy").map(|r| r.cells[0])
    }

    fn add(&mut self, cell: Cell, def: &'static RoomDef, roof: i32) {
        // Every room appears at most once in a dungeon.
        let i = self.rooms.iter().position(|r| r.def.name == def.name).unwrap_or_else(|| {
            self.rooms.push(Room { def, cells: Vec::new(), frame: None, roof, visited: false });
            self.rooms.len() - 1
        });
        self.rooms[i].cells.push(cell);
        self.owner[index(cell)] = Some(i);
    }

    /// Whether an unmatched cell has waited long enough to be read again.
    fn due(&self, cell: Cell, wait: u32) -> bool {
        self.misses[index(cell)].is_none_or(|(_, read)| self.steps.wrapping_sub(read) >= wait)
    }

    /// Reads a cell. False when nothing was fully read.
    fn read(&mut self, cell: Cell, block: &dyn Fn(Pos) -> Option<String>) -> bool {
        let [x, z] = cell.map(center);
        let column = |y| block([x, y, z]);
        // Skip empty or unloaded cells cheaply.
        if column(69).is_none_or(|id| id == "minecraft:void_air") {
            return false;
        }
        let Some(core) = rooms::core(column) else {
            self.misses[index(cell)] = Some((None, self.steps));
            return true;
        };
        let mut defs = ROOMS.iter().filter(|r| r.cores.contains(&core));
        let mut def = defs.next();
        if let Some(other) = defs.next() {
            // Ice Fill and Withermancer share a signature; only one is a single cell.
            let Some(joined) = joined(cell, block) else { return false };
            if def.is_some_and(|d| (d.shape != "1x1") != joined) {
                def = Some(other);
            }
        }
        let roof = || {
            (12..=140).rev().find(|&y| {
                column(y).is_some_and(|id| {
                    !matches!(id.as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:gold_block")
                })
            })
        };
        if let Some((def, roof)) = def.and_then(|d| Some((d, roof()?))) {
            self.add(cell, def, roof);
        } else {
            self.misses[index(cell)] = Some((def.is_none().then_some(core), self.steps));
        }
        true
    }

    #[cfg(test)]
    pub fn test_stand(&mut self, cell: Cell) {
        self.last_here = Some(cell);
    }

    #[cfg(test)]
    pub fn test_add(&mut self, cell: Cell, def: &'static RoomDef) {
        self.add(cell, def, 90);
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

    /// Looks at a few gaps between known rooms, and now and then at a shut
    /// door, which may have opened.
    fn find_doors(&mut self, block: &dyn Fn(Pos) -> Option<String>) {
        let mut looked = 0;
        for _ in 0..PAIRS {
            if looked == LOOKS {
                break;
            }
            self.next_pair = (self.next_pair + 1) % PAIRS;
            let Some(cells) = pair(self.next_pair).filter(|_| !self.walls[self.next_pair]) else { continue };
            let (Some(a), Some(b)) = (self.at(cells[0]), self.at(cells[1])) else { continue };
            if a == b || self.doors.iter().any(|d| d.cells == cells) {
                continue;
            }
            looked += 1;
            match gap(cells, block) {
                Some(Some(kind)) => self.doors.push(Door { cells, kind }),
                Some(None) => self.walls[self.next_pair] = true,
                None => {}
            }
        }
        if self.steps % 4 != 0 {
            return;
        }
        let shut: Vec<usize> =
            (0..self.doors.len()).filter(|&i| self.doors[i].kind != DoorKind::Normal).collect();
        if let Some(&i) = shut.get((self.steps / 4) as usize % shut.len().max(1)) {
            if let Some(Some(kind)) = gap(self.doors[i].cells, block) {
                self.doors[i].kind = kind;
            }
        }
    }

    /// Reads a few unknown cells and finds the player's room.
    pub fn tick(&mut self, host: &dyn ClientHost, level: LevelRef, at: [f64; 3]) {
        self.step(at, &|p| level.block_state(host, p).and_then(|s| s.block().id(host)).map(String::from));
    }

    fn step(&mut self, at: [f64; 3], block: &dyn Fn(Pos) -> Option<String>) {
        let here = rooms::cell(at[0], at[2]);
        self.steps = self.steps.wrapping_add(1);
        let entered = std::mem::replace(&mut self.last_here, here) != here;
        // The player's own cell first, then the rest, the nearest first.
        if let Some(cell) = here.filter(|&c| self.at(c).is_none()) {
            if entered || self.due(cell, RETRY_HERE) {
                self.read(cell, block);
            }
        }
        let mut order: [usize; 36] = std::array::from_fn(|i| i);
        if let Some([x, z]) = here {
            order.sort_unstable_by_key(|&i| (i as i32 % 6 - x).pow(2) + (i as i32 / 6 - z).pow(2));
        }
        for i in order {
            let cell = [i as i32 % 6, i as i32 / 6];
            // One full read per step keeps this light on a phone.
            if self.at(cell).is_none() && Some(cell) != here && self.due(cell, RETRY_OTHER) && self.read(cell, block) {
                break;
            }
        }
        self.face(block);
        self.find_doors(block);
        self.unknown = here.filter(|&c| self.at(c).is_none()).and_then(|c| self.misses[index(c)]?.0);
        // As Odin: a doorway or a room not known yet keeps the last one.
        if let Some(i) = here.and_then(|c| self.at(c)) {
            self.rooms[i].visited = true;
            if self.rooms[i].frame.is_some() {
                self.current = Some(i);
            }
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

    fn room(name: &str) -> &'static RoomDef {
        ROOMS.iter().find(|r| r.name == name).unwrap()
    }

    fn steps(s: &mut Scanner, n: usize, block: &dyn Fn(Pos) -> Option<String>) {
        for _ in 0..n {
            s.step([0.0, 70.0, 0.0], block);
        }
    }

    #[test]
    fn doors_are_classified_and_remembered() {
        let mut s = Scanner::default();
        for (cell, name) in [([0, 0], "Quiz"), ([1, 0], "Altar"), ([2, 0], "Fairy"), ([3, 0], "Blood")] {
            s.add(cell, room(name), 90);
        }
        // Two cells of one room are never a door.
        s.add([3, 1], room("Blood"), 90);
        assert_eq!(s.fairy(), Some([2, 0]));
        let gap_x = |c: i32| center(c) + 16;
        let world = |wither: &'static str, loaded: bool| {
            move |p: Pos| {
                let id = match p {
                    _ if !loaded => "void_air",
                    [x, 68, -185] if x == gap_x(0) || x == gap_x(1) => "stone",
                    [x, 70, -185] if x == gap_x(1) => wither,
                    [x, 70, -185] if x == gap_x(2) => "red_terracotta",
                    _ => "air",
                };
                Some(format!("minecraft:{id}"))
            }
        };
        // Nothing is decided while unloaded.
        steps(&mut s, 80, &world("coal_block", false));
        assert!(s.doors.is_empty() && s.walls.iter().all(|w| !w));
        steps(&mut s, 80, &world("coal_block", true));
        let kind = |s: &Scanner, x: i32| s.doors.iter().find(|d| d.cells == [[x, 0], [x + 1, 0]]).map(|d| d.kind);
        assert_eq!(s.doors.len(), 3);
        assert_eq!(kind(&s, 0), Some(DoorKind::Normal));
        assert_eq!(kind(&s, 1), Some(DoorKind::Wither));
        assert_eq!(kind(&s, 2), Some(DoorKind::Blood));
        steps(&mut s, 80, &world("air", false));
        assert_eq!(kind(&s, 1), Some(DoorKind::Wither));
        steps(&mut s, 80, &world("air", true));
        assert_eq!(kind(&s, 1), Some(DoorKind::Normal));
        assert_eq!(s.doors.len(), 3);
    }

    #[test]
    fn empty_gaps_settle_without_a_door() {
        let mut s = Scanner::default();
        s.add([0, 0], room("Quiz"), 90);
        s.add([0, 1], room("Altar"), 90);
        steps(&mut s, 80, &|_| Some("minecraft:air".into()));
        assert!(s.doors.is_empty());
        assert!(s.walls[1]);
    }

    #[test]
    fn unmatched_cells_back_off() {
        let reads = std::cell::Cell::new(0);
        let block = |p: Pos| {
            // Count the tops of full column reads.
            reads.set(reads.get() + u32::from(p[1] == 140));
            Some("minecraft:stone".to_string())
        };
        let mut s = Scanner::default();
        let at = [f64::from(center(0)), 70.0, f64::from(center(0))];
        for _ in 0..36 {
            s.step(at, &block);
        }
        // Every cell once, and the player's own a few times more.
        assert_eq!(reads.get(), 36 + 4);
        assert!(s.unknown.is_some());
        // Walking into another unmatched cell reports it at once.
        s.step([f64::from(center(1)), 70.0, at[2]], &block);
        assert!(s.unknown.is_some());
    }

    #[test]
    fn the_nearest_unknown_cells_are_read_first() {
        let read = std::cell::RefCell::new(Vec::new());
        let block = |p: Pos| {
            // The top of a full column read names the cell.
            if p[1] == 140 {
                read.borrow_mut().push(rooms::cell(f64::from(p[0]), f64::from(p[2])).unwrap());
            }
            Some("minecraft:stone".to_string())
        };
        let mut s = Scanner::default();
        for _ in 0..4 {
            s.step([f64::from(center(3)), 70.0, f64::from(center(3))], &block);
        }
        let read = read.borrow();
        assert_eq!(read[0], [3, 3]);
        // One each step after that: its neighbours.
        assert_eq!(read.len(), 5);
        assert!(read[1..].iter().all(|c| (c[0] - 3).abs() + (c[1] - 3).abs() == 1), "{read:?}");
    }

    #[test]
    fn the_last_room_stays_until_another_faces() {
        let mut s = Scanner::default();
        s.add([0, 0], room("Quiz"), 90);
        s.add([1, 0], room("Altar"), 90);
        let block = |p: Pos| {
            let clay = corners([0, 0]).iter().chain(&corners([2, 0])).any(|f| p == [f.clay[0], 90, f.clay[1]]);
            Some(if clay { "minecraft:blue_terracotta" } else { "minecraft:air" }.to_string())
        };
        let at = |c: i32| [f64::from(center(c)), 70.0, f64::from(center(0))];
        let name = |s: &Scanner| s.room().map(|r| r.def.name);
        s.step(at(0), &block);
        assert_eq!(name(&s), Some("Quiz"));
        // The doorway counts as the next cell, whose room has no facing yet.
        s.step([f64::from(center(0) + 16), 70.0, at(0)[2]], &block);
        assert_eq!(name(&s), Some("Quiz"));
        assert!(s.rooms[1].visited);
        assert_eq!(s.here_room().map(|r| r.1.def.name), Some("Altar"));
        // A cell with no room, and off the grid.
        s.step(at(3), &block);
        s.step([50.0, 70.0, 50.0], &block);
        assert_eq!(name(&s), Some("Quiz"));
        // Only the cells of other rooms, or of none, are elsewhere.
        let column = |c: i32| [center(c), 70, center(0)];
        assert!(!s.elsewhere(column(0)) && s.elsewhere(column(1)) && s.elsewhere(column(3)));
        s.add([2, 0], room("Boulder"), 90);
        s.step(at(2), &block);
        assert_eq!(name(&s), Some("Boulder"));
    }

    /// A block name that makes a column of only it, at the bottom, hash to `core`.
    fn block_for(core: i32) -> String {
        let hash = |t: &str| t.bytes().fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(c.into()));
        let prefix = format!("{}Block{{", "0".repeat(128));
        let zeros = hash(&format!("{prefix}AAAAAAA}}"));
        // Seven base 31 digits cover every difference.
        let mut left = (core as u32).wrapping_sub(zeros).wrapping_mul(0xBDEF_7BDF);
        let mut name = [b'A'; 7];
        for c in name.iter_mut().rev() {
            *c += (left % 31) as u8;
            left /= 31;
        }
        String::from_utf8(name.to_vec()).unwrap()
    }

    #[test]
    fn a_shared_signature_waits_for_its_neighbours() {
        let id = block_for(1_140_917_779);
        assert_eq!(rooms::core(|y| Some(if y == 12 { id.clone() } else { "minecraft:air".into() })), Some(1_140_917_779));
        for (gap, expected) in [("stone", "Withermancer"), ("air", "Ice Fill")] {
            let world = |loaded: bool| {
                let id = &id;
                move |p: Pos| {
                    Some(match p {
                        [x, _, _] if x > center(2) + 15 && !loaded => "minecraft:void_air".into(),
                        [x, 12, z] if x == center(2) && z == center(2) => id.clone(),
                        [x, ..] if x == center(2) + 16 => format!("minecraft:{gap}"),
                        _ => "minecraft:air".into(),
                    })
                }
            };
            let mut s = Scanner::default();
            let at = [f64::from(center(2)), 70.0, f64::from(center(2))];
            s.step(at, &world(false));
            assert!(s.at([2, 2]).is_none());
            s.step(at, &world(true));
            assert_eq!(s.at([2, 2]).map(|i| s.rooms[i].def.name), Some(expected));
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
