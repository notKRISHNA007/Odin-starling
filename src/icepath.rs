//! Ice Path (silverfish) solver. The fish slides in a straight line until a
//! block stops it, so search the squares it can stop on for the way off the
//! ice. The board is read from the blocks once. Display only.
use crate::draw::{self, GOLD, GREEN};
use crate::scan::Pos;
use mod_api::{ClientHost, LevelRef, WorldDrawContext, WorldLine};
use crate::tictactoe::turned;
use std::collections::VecDeque;
use std::ops::ControlFlow;

/// Width of the ice field, in blocks.
const SIZE: i32 = 17;
/// Blocks read to each side of the room's centre.
const REACH: i32 = 15;
/// More ways out than this means the walls were not understood.
const MOST_EXITS: usize = 8;
const DIRS: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

/// A square of the floor, world x and z.
type Cell = [i32; 2];

fn add([x, z]: Cell, [dx, dz]: Cell) -> Cell {
    [x + dx, z + dz]
}

#[derive(Debug, PartialEq)]
struct Board {
    /// The field's corner with the lowest x and z.
    min: Cell,
    blocked: Vec<bool>,
    exits: Vec<Cell>,
    /// Other gaps: a fish sent there is lost.
    holes: Vec<Cell>,
}

impl Board {
    fn index(&self, [x, z]: Cell) -> Option<usize> {
        let (x, z) = (x - self.min[0], z - self.min[1]);
        ((0..SIZE).contains(&x) && (0..SIZE).contains(&z)).then(|| (z * SIZE + x) as usize)
    }

    /// Where a hit towards `dir` leaves the fish: a square, and whether that
    /// is the way out. `None` if it cannot move.
    fn slide(&self, from: Cell, dir: Cell) -> Option<(Cell, bool)> {
        let mut at = from;
        loop {
            let next = add(at, dir);
            match self.index(next) {
                Some(i) if !self.blocked[i] => at = next,
                Some(_) => break,
                None if self.exits.contains(&next) => return Some((next, true)),
                None if self.holes.contains(&next) => return None,
                None => break,
            }
        }
        (at != from).then_some((at, false))
    }

    /// The squares to visit with the fewest hits, `from` first.
    fn solve(&self, from: Cell) -> Option<Vec<Cell>> {
        let start = self.index(from)?;
        let mut came = vec![None; self.blocked.len()];
        came[start] = Some(from);
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            for dir in DIRS {
                let Some((to, out)) = self.slide(at, dir) else { continue };
                if out {
                    let mut path = vec![to, at];
                    let mut here = at;
                    while here != from {
                        here = came[self.index(here)?]?;
                        path.push(here);
                    }
                    path.reverse();
                    return Some(path);
                }
                let i = self.index(to)?;
                if came[i].is_none() {
                    came[i] = Some(at);
                    queue.push_back(to);
                }
            }
        }
        None
    }
}

/// What the blocks say about one column.
#[derive(Clone, Copy, Default)]
struct Column {
    /// Something at the fish's height.
    solid: bool,
    /// Bars or a fence there, which may be the gate.
    gate: bool,
    ice: bool,
    chest: bool,
}

/// Finds the field and its ways out. `y` is the fish's height and `fish` its
/// square; `middle` the room's centre.
fn read_board(block: &dyn Fn(Pos) -> Option<String>, middle: Cell, y: i32, fish: Cell) -> Option<Board> {
    let width = 2 * REACH + 1;
    let low = [middle[0] - REACH, middle[1] - REACH];
    let mut columns = vec![Column::default(); (width * width) as usize];
    for z in 0..width {
        for x in 0..width {
            let at = |dy| block([low[0] + x, y + dy, low[1] + z]);
            let here = at(0)?;
            let air = matches!(here.as_str(), "air" | "cave_air" | "void_air");
            columns[(z * width + x) as usize] = Column {
                solid: !air,
                gate: here == "iron_bars" || here.ends_with("fence"),
                ice: at(-1)?.ends_with("ice"),
                chest: [-1, 0, 1, 2].into_iter().any(|dy| at(dy).is_some_and(|id| id.ends_with("chest"))),
            };
        }
    }
    let column = |c: Cell| {
        let (x, z) = (c[0] - low[0], c[1] - low[1]);
        let inside = (0..width).contains(&x) && (0..width).contains(&z);
        if inside { columns[(z * width + x) as usize] } else { Column { solid: true, ..Column::default() } }
    };
    // The field: the 17 by 17 around the fish with the most open ice.
    let mut best: Option<((i32, i32), Cell)> = None;
    for dz in 0..SIZE {
        for dx in 0..SIZE {
            let min = [fish[0] - dx, fish[1] - dz];
            let open = (0..SIZE * SIZE)
                .map(|i| column(add(min, [i % SIZE, i / SIZE])))
                .filter(|c| c.ice && !c.solid)
                .count() as i32;
            let half = SIZE / 2;
            let off = (min[0] + half - middle[0]).abs() + (min[1] + half - middle[1]).abs();
            if best.is_none_or(|b| (open, -off) > b.0) {
                best = Some(((open, -off), min));
            }
        }
    }
    let ((open, _), min) = best?;
    if open < SIZE * SIZE / 2 {
        return None;
    }
    // Gaps in the ring of wall around the field.
    let ring = |side: Cell| {
        (0..SIZE).map(move |n| match side {
            [1, 0] => [min[0] + SIZE, min[1] + n],
            [-1, 0] => [min[0] - 1, min[1] + n],
            [0, 1] => [min[0] + n, min[1] + SIZE],
            _ => [min[0] + n, min[1] - 1],
        })
    };
    let gaps = |test: &dyn Fn(Column) -> bool| -> Vec<(Cell, Cell)> {
        DIRS.into_iter().flat_map(|side| ring(side).map(move |c| (side, c))).filter(|g| test(column(g.1))).collect()
    };
    let mut exits = gaps(&|c| !c.solid);
    if exits.is_empty() {
        exits = gaps(&|c| c.gate);
    }
    let open_gaps: Vec<Cell> = exits.iter().map(|g| g.1).collect();
    // Keep the side the chest is on, when one is found.
    let chests: Vec<Cell> = (0..width * width)
        .map(|i| add(low, [i % width, i / width]))
        .filter(|&c| column(c).chest)
        .collect();
    let beyond = |side: Cell| {
        let centre = add(min, [SIZE / 2, SIZE / 2]);
        chests.iter().map(|c| (c[0] - centre[0]) * side[0] + (c[1] - centre[1]) * side[1]).max()
    };
    let near = exits.iter().filter_map(|g| beyond(g.0)).max().filter(|&d| d > SIZE / 2);
    if let Some(far) = near {
        exits.retain(|g| beyond(g.0) == Some(far));
    }
    let exits: Vec<Cell> = exits.into_iter().map(|g| g.1).collect();
    if exits.is_empty() || exits.len() > MOST_EXITS {
        return None;
    }
    let holes = open_gaps.into_iter().filter(|c| !exits.contains(c)).collect();
    let blocked = (0..SIZE * SIZE).map(|i| column(add(min, [i % SIZE, i / SIZE])).solid).collect();
    Some(Board { min, blocked, exits, holes })
}

/// The height the fish and the blocks in its way are at.
const FLOOR: i32 = 67;

/// The field as it is known to be: 17 by 17 from 8 west and 7 north of the
/// centre, open three wide 10 south, walled elsewhere. The room may be turned:
/// None unless the blocks fit one way of turning it.
fn read_known(block: &dyn Fn(Pos) -> Option<String>, middle: Cell) -> Option<Board> {
    (0..4).find_map(|q| {
        let at = |dx, dz| add(middle, turned([dx, dz], q));
        let solid = |c: Cell| Some(!matches!(block([c[0], FLOOR, c[1]])?.as_str(), "air" | "cave_air" | "void_air"));
        let exits = vec![at(-1, 10), at(0, 10), at(1, 10)];
        let ring = (0..SIZE).flat_map(|n| [at(-9, n - 7), at(9, n - 7), at(n - 8, -8), at(n - 8, 10)]);
        for c in ring {
            if solid(c)? == exits.contains(&c) {
                return None;
            }
        }
        let corners = [at(-8, -7), at(8, 9)];
        let min = [corners[0][0].min(corners[1][0]), corners[0][1].min(corners[1][1])];
        let blocked = (0..SIZE * SIZE).map(|i| solid(add(min, [i % SIZE, i / SIZE]))).collect::<Option<_>>()?;
        Some(Board { min, blocked, exits, holes: Vec::new() })
    })
}

#[derive(Default)]
pub struct IcePath {
    /// Whether the board came from the known positions.
    known: bool,
    /// The block under the fish, for `/odin room`.
    under: String,
    /// The board and the fish's height, once read.
    board: Option<(Option<Board>, i32)>,
    /// Looks since a read that failed.
    failed: u8,
    /// The fish at the last look.
    last: Option<[f64; 3]>,
    /// The square the path was worked out from.
    from: Option<Cell>,
    path: Vec<Cell>,
}

impl IcePath {
    /// Every few ticks in the room; `middle` is its centre column.
    pub fn tick(&mut self, host: &dyn ClientHost, level: LevelRef, middle: Pos) {
        let min = [f64::from(middle[0] - REACH), 50.0, f64::from(middle[2] - REACH)];
        let max = [f64::from(middle[0] + REACH + 1), 100.0, f64::from(middle[2] + REACH + 1)];
        let block = |p: Pos| {
            let id = level.block_state(host, p)?.block().id(host)?;
            Some(id.trim_start_matches("minecraft:").to_string())
        };
        let mut fish = None;
        let _ = level.visit_entities_in(host, min, max, &mut |e| {
            if e.kind(host).and_then(|k| k.id(host)).is_some_and(|id| id == "minecraft:silverfish") {
                if let Some(at) = e.position(host) {
                    // The puzzle's stands at the field's height, or on ice.
                    let y = (at[1] + 0.1).floor() as i32;
                    let below = [at[0].floor() as i32, y - 1, at[2].floor() as i32];
                    if y == FLOOR || block(below).is_some_and(|id| id.ends_with("ice")) {
                        fish = Some(at);
                        return ControlFlow::Break(());
                    }
                }
            }
            ControlFlow::Continue(())
        });
        self.look(fish, [middle[0], middle[2]], &block);
    }

    fn look(&mut self, fish: Option<[f64; 3]>, middle: Cell, block: &dyn Fn(Pos) -> Option<String>) {
        let Some(at) = fish else {
            (self.last, self.from) = (None, None);
            self.path.clear();
            return;
        };
        let still = self
            .last
            .replace(at)
            .is_some_and(|old| (0..3).all(|i| (old[i] - at[i]).abs() < 0.05));
        // Wait while it slides.
        if !still {
            return;
        }
        let cell = [at[0].floor() as i32, at[2].floor() as i32];
        let y = (at[1] + 0.1).floor() as i32;
        // A failed read (chunk not there yet) is tried again about every 2 s.
        if matches!(self.board, Some((None, _))) {
            self.failed += 1;
            if self.failed >= 8 {
                (self.board, self.from) = (None, None);
            }
        }
        if self.board.is_none() {
            self.failed = 0;
            let known = read_known(block, middle);
            self.known = known.is_some();
            self.board = Some(match known {
                Some(board) => (Some(board), FLOOR),
                None => (read_board(block, middle, y, cell), y),
            });
        }
        self.under = block([cell[0], y - 1, cell[1]]).unwrap_or_else(|| "not loaded".into());
        if self.from != Some(cell) {
            self.from = Some(cell);
            let board = self.board.as_ref().and_then(|b| b.0.as_ref());
            self.path = board.and_then(|b| b.solve(cell)).unwrap_or_default();
        }
    }

    /// A block changed: read the board again if it is part of it.
    pub fn block_changed(&mut self, [x, y, z]: Pos) {
        let Some((board, level)) = &self.board else { return };
        let near = board.as_ref().is_none_or(|b| {
            (-1..=SIZE).contains(&(x - b.min[0])) && (-1..=SIZE).contains(&(z - b.min[1]))
        });
        if near && (y == *level || y == *level - 1) {
            (self.board, self.from) = (None, None);
        }
    }

    pub fn status(&self) -> String {
        let next = match &self.board {
            None => return "fish not seen".into(),
            Some((None, _)) => "board not recognised".into(),
            // Gone, or out through the gap: not a dead end.
            Some(_) if self.from.is_none() => "fish not seen".into(),
            Some(_) if self.path.is_empty() => "no way out from here".into(),
            Some(_) => format!("{} hits to go", self.path.len() - 1),
        };
        let how = if self.known { "known field" } else { "searched field" };
        format!("{next} ({how}; under the fish: {})", self.under)
    }

    pub fn draw(&self, draw: &mut dyn WorldDrawContext) {
        let (Some((_, y)), [from, next, ..]) = (&self.board, self.path.as_slice()) else { return };
        let up = |c: Cell, dy: f64| [f64::from(c[0]) + 0.5, f64::from(*y) + dy, f64::from(c[1]) + 0.5];
        let mut lines: Vec<WorldLine> = Vec::new();
        for leg in self.path.windows(2) {
            draw::line(up(leg[0], 0.1), up(leg[1], 0.1), GREEN, &mut lines);
        }
        let min = [f64::from(next[0]), f64::from(*y), f64::from(next[1])];
        draw::outline(min, [min[0] + 1.0, min[1] + 0.5, min[2] + 1.0], GREEN, &mut lines);
        // An arrow from behind the fish: stand there and hit it that way.
        let dir = [(next[0] - from[0]).signum(), (next[1] - from[1]).signum()].map(f64::from);
        let fish = up(*from, 0.6);
        let point = |along: f64, side: f64| {
            [fish[0] + dir[0] * along - dir[1] * side, fish[1], fish[2] + dir[1] * along + dir[0] * side]
        };
        draw::line(point(-1.8, 0.0), point(-0.5, 0.0), GOLD, &mut lines);
        draw::line(point(-0.9, 0.3), point(-0.5, 0.0), GOLD, &mut lines);
        draw::line(point(-0.9, -0.3), point(-0.5, 0.0), GOLD, &mut lines);
        draw::tag_far(draw, point(-1.8, 0.0), "Hit");
        let _ = draw.lines(&lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A walled 17 by 17 field with its corner at 0, 0. `.` ice, `#` block.
    fn board(rocks: &[Cell], exits: &[Cell]) -> Board {
        let mut blocked = vec![false; (SIZE * SIZE) as usize];
        for r in rocks {
            blocked[(r[1] * SIZE + r[0]) as usize] = true;
        }
        Board { min: [0, 0], blocked, exits: exits.to_vec(), holes: vec![[-1, 8]] }
    }

    #[test]
    fn slides_stop_at_walls_and_blocks() {
        let b = board(&[[5, 0]], &[[17, 8]]);
        assert_eq!(b.slide([0, 0], [1, 0]), Some(([4, 0], false)));
        assert_eq!(b.slide([0, 0], [0, 1]), Some(([0, 16], false)));
        // Into a wall or a block: no move.
        assert_eq!(b.slide([0, 0], [-1, 0]), None);
        assert_eq!(b.slide([4, 0], [1, 0]), None);
        // Off the edge only through the opening.
        assert_eq!(b.slide([3, 8], [1, 0]), Some(([17, 8], true)));
        assert_eq!(b.slide([3, 7], [1, 0]), Some(([16, 7], false)));
        // Never out through another gap.
        assert_eq!(b.slide([3, 8], [-1, 0]), None);
    }

    #[test]
    fn finds_the_fewest_hits() {
        let b = board(&[], &[[17, 8]]);
        assert_eq!(b.solve([2, 8]), Some(vec![[2, 8], [17, 8]]));
        // A rock stops the fish level with the opening.
        let b = board(&[[0, 9]], &[[17, 8]]);
        assert_eq!(b.solve([0, 0]), Some(vec![[0, 0], [0, 8], [17, 8]]));
        // Nothing stops it on that row or column: no path.
        assert_eq!(board(&[], &[[17, 8]]).solve([0, 0]), None);
        // The fish outside the field.
        assert_eq!(b.solve([30, 30]), None);
    }

    /// A room around the field: walls on the ring but for one gap, a second gap
    /// opposite, and a chest past the first.
    fn room(gap: &str, chest: bool) -> HashMap<Pos, String> {
        let mut world = HashMap::new();
        for x in -1..=17 {
            for z in -1..=17 {
                world.insert([x, 65, z], "packed_ice".to_string());
                if x == -1 || z == -1 || x == 17 || z == 17 {
                    world.insert([x, 66, z], "stone_bricks".to_string());
                }
            }
        }
        world.insert([17, 66, 8], gap.to_string());
        world.insert([-1, 66, 8], gap.to_string());
        world.insert([0, 66, 9], "polished_andesite".to_string());
        if chest {
            world.insert([22, 66, 8], "chest".to_string());
        }
        world
    }

    fn reader(world: &HashMap<Pos, String>) -> impl Fn(Pos) -> Option<String> + '_ {
        |p| Some(world.get(&p).cloned().unwrap_or_else(|| "air".into()))
    }

    #[test]
    fn reads_the_field_and_the_chest_side() {
        for gap in ["air", "iron_bars"] {
            let world = room(gap, true);
            let b = read_board(&reader(&world), [8, 8], 66, [3, 3]).unwrap();
            assert_eq!((b.min, b.exits.as_slice()), ([0, 0], &[[17, 8]][..]), "{gap}");
            assert!(b.blocked[(9 * SIZE) as usize]);
            assert_eq!(b.blocked.iter().filter(|&&c| c).count(), 1);
        }
        // Without a chest both gaps count.
        let world = room("air", false);
        let b = read_board(&reader(&world), [8, 8], 66, [3, 3]).unwrap();
        assert_eq!(b.exits.len(), 2);
        // No walls, or no ice: not a board.
        assert_eq!(read_board(&reader(&HashMap::new()), [8, 8], 66, [3, 3]), None);
        let mut open = room("air", true);
        open.retain(|p, _| p[1] == 65);
        assert_eq!(read_board(&reader(&open), [8, 8], 66, [3, 3]), None);
    }

    #[test]
    fn waits_for_the_fish_and_follows_it() {
        let world = room("air", true);
        let read = reader(&world);
        let mut p = IcePath::default();
        let at = |x: i32, z: i32| Some([f64::from(x) + 0.5, 66.0, f64::from(z) + 0.5]);
        p.look(at(0, 0), [8, 8], &read);
        assert!(p.path.is_empty() && p.board.is_none());
        p.look(at(0, 0), [8, 8], &read);
        assert_eq!(p.path, [[0, 0], [0, 8], [17, 8]]);
        // Sliding: the old path stays until it stops.
        p.look(at(0, 4), [8, 8], &read);
        assert_eq!(p.path.len(), 3);
        p.look(at(0, 8), [8, 8], &read);
        p.look(at(0, 8), [8, 8], &read);
        assert_eq!(p.path, [[0, 8], [17, 8]]);
        assert_eq!(p.status(), "1 hits to go (searched field; under the fish: packed_ice)");
        p.block_changed([40, 66, 40]);
        assert!(p.board.is_some());
        p.block_changed([3, 66, 3]);
        assert!(p.board.is_none());
        p.look(None, [8, 8], &read);
        assert!(p.path.is_empty());
    }

    #[test]
    fn a_game_with_mishits() {
        let mut world = room("air", true);
        // A pocket the fish cannot be hit out of.
        for [x, z] in [[7, 3], [9, 3], [8, 2], [8, 4]] {
            world.insert([x, 66, z], "polished_andesite".to_string());
        }
        let read = reader(&world);
        let mut p = IcePath::default();
        let rest = |p: &mut IcePath, x: i32, z: i32| {
            let at = Some([f64::from(x) + 0.5, 66.0, f64::from(z) + 0.5]);
            p.look(at, [8, 8], &read);
            p.look(at, [8, 8], &read);
        };
        rest(&mut p, 0, 0);
        // A hit that did not move it, then one the wrong way into a dead end.
        rest(&mut p, 0, 0);
        assert_eq!(p.path.len(), 3);
        rest(&mut p, 8, 3);
        assert!(p.path.is_empty() && p.status().starts_with("no way out"));
        // A teammate hits it back.
        rest(&mut p, 0, 0);
        assert_eq!(p.path.len(), 3);
        p.look(None, [8, 8], &read);
        assert!(p.path.is_empty() && p.status().starts_with("fish not seen"));
        rest(&mut p, 0, 8);
        assert_eq!(p.path, [[0, 8], [17, 8]]);
    }

    #[test]
    fn takes_the_known_field_however_the_room_is_turned() {
        let middle = [100, 200];
        for q in 0..4 {
            let at = |dx, dz| add(middle, turned([dx, dz], q));
            for floor in ["packed_ice", "stone"] {
                let mut world = HashMap::new();
                let mut put = |c: Cell, y, id: &str| world.insert([c[0], y, c[1]], id.to_string());
                for x in -9..=9 {
                    for z in -8..=10 {
                        put(at(x, z), FLOOR - 1, floor);
                        let gap = z == 10 && (-1..=1).contains(&x);
                        if (x.abs() == 9 || z == -8 || z == 10) && !gap {
                            put(at(x, z), FLOOR, "stone_bricks");
                        }
                    }
                }
                put(at(3, 0), FLOOR, "polished_andesite");
                let read = reader(&world);
                let b = read_known(&read, middle).unwrap();
                assert_eq!(b.exits, [at(-1, 10), at(0, 10), at(1, 10)], "{q}");
                assert_eq!(b.blocked.iter().filter(|&&c| c).count(), 1);
                assert!(b.index(at(-8, -7)).is_some() && b.index(at(8, 9)).is_some() && b.index(at(0, 10)).is_none());
                // The fish straight up from the middle gap: one hit.
                let start = at(0, 0);
                let fish = Some([f64::from(start[0]) + 0.5, f64::from(FLOOR), f64::from(start[1]) + 0.5]);
                let mut p = IcePath::default();
                p.look(fish, middle, &read);
                p.look(fish, middle, &read);
                assert_eq!(p.path, [start, at(0, 10)], "{q}");
                assert_eq!(p.status(), format!("1 hits to go (known field; under the fish: {floor})"));
            }
        }
    }

    #[test]
    fn a_board_that_could_not_be_read_is_tried_again() {
        let world = room("air", true);
        let read = reader(&world);
        let mut p = IcePath::default();
        let at = Some([0.5, 66.0, 0.5]);
        let nothing = |_: Pos| None;
        p.look(at, [8, 8], &nothing);
        p.look(at, [8, 8], &nothing);
        // The blocks are there now, but not yet time to look.
        for _ in 0..7 {
            p.look(at, [8, 8], &read);
            assert!(p.path.is_empty());
        }
        p.look(at, [8, 8], &read);
        assert_eq!(p.path, [[0, 0], [0, 8], [17, 8]]);
    }
}
