//! Tic Tac Toe solver. Taken squares are item frames with a map, free ones
//! have a stone button. A client cannot read the map's picture, so whose mark
//! is whose comes from the order: the computer starts and turns alternate.
//! Display only.
use crate::draw::{self, GREEN};
use crate::scan::Pos;
use mod_api::{ClientHost, LevelRef, Tag, WorldDrawContext, WorldLine};
use std::ops::ControlFlow;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Owner {
    Computer,
    You,
}
use Owner::{Computer, You};

/// A taken square and its map's id, if readable.
type Taken = Option<Option<i32>>;

const LINES: [[usize; 3]; 8] =
    [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];

fn won(board: &[Option<Owner>; 9], who: Owner) -> bool {
    LINES.iter().any(|l| l.iter().all(|&i| board[i] == Some(who)))
}

/// Value for `who`, to move: sooner wins and later losses score higher.
fn value(board: &mut [Option<Owner>; 9], who: Owner) -> i32 {
    let other = if who == You { Computer } else { You };
    let free = board.iter().filter(|c| c.is_none()).count() as i32;
    if won(board, other) {
        return -(1 + free);
    }
    if free == 0 {
        return 0;
    }
    let mut best = -20;
    for i in 0..9 {
        if board[i].is_none() {
            board[i] = Some(who);
            best = best.max(-value(board, other));
            board[i] = None;
        }
    }
    best
}

/// The square to take, unless the game is over.
fn best_move(mut board: [Option<Owner>; 9]) -> Option<usize> {
    if won(&board, You) || won(&board, Computer) {
        return None;
    }
    let mut best: Option<(i32, usize)> = None;
    // Centre, then corners, among equal moves.
    for i in [4, 0, 2, 6, 8, 1, 3, 5, 7] {
        if board[i].is_none() {
            board[i] = Some(You);
            let v = -value(&mut board, Computer);
            board[i] = None;
            if best.is_none_or(|b| v > b.0) {
                best = Some((v, i));
            }
        }
    }
    best.map(|b| b.1)
}

/// Follows one game from reading to reading.
#[derive(Default)]
pub struct Tracker {
    seen: [Taken; 9],
    owner: [Option<Owner>; 9],
    /// An earlier reading of this game exists.
    started: bool,
    /// The square this player pressed on their turn.
    clicked: Option<usize>,
    advice: Option<usize>,
}

impl Tracker {
    fn count(&self) -> usize {
        self.seen.iter().flatten().count()
    }

    pub fn click(&mut self, square: usize) {
        if self.count() % 2 == 1 && self.seen[square].is_none() {
            self.clicked = Some(square);
        }
    }

    /// A new reading of the nine squares.
    pub fn read(&mut self, now: [Taken; 9]) {
        if self.started && now == self.seen {
            return;
        }
        // A mark that went or changed means a new game.
        if self.seen.iter().zip(&now).any(|(old, new)| old.is_some() && old != new) {
            *self = Self::default();
        }
        let new: Vec<usize> = (0..9).filter(|&i| self.seen[i].is_none() && now[i].is_some()).collect();
        let followed = self.started;
        self.seen = now;
        self.started = true;
        let n = self.count();
        // One new mark in a followed game: its turn number says whose it is.
        if followed && new.len() == 1 {
            self.owner[new[0]] = Some(if n % 2 == 1 { Computer } else { You });
        }
        if let Some(i) = self.clicked.filter(|i| new.contains(i)) {
            self.owner[i] = Some(You);
            self.clicked = None;
        }
        self.by_map(n);
        self.by_count(n);
        let have = |who| self.owner.iter().filter(|&&o| o == Some(who)).count();
        if have(Computer) > n.div_ceil(2) || have(You) > n / 2 {
            // The readings disagree with the turn order: trust none of it.
            self.owner = [None; 9];
        }
        let known = (0..9).all(|i| self.seen[i].is_none() || self.owner[i].is_some());
        self.advice = (known && n % 2 == 1).then(|| best_move(self.owner)).flatten();
    }

    /// Where the same map id means the same sign.
    fn by_map(&mut self, n: usize) {
        let id = |i: usize| self.seen[i].flatten();
        // A square whose owner is known lends it to others with its map.
        for i in 0..9 {
            if let (None, Some(map)) = (self.owner[i], id(i)) {
                let mut owners = (0..9).filter(|&k| id(k) == Some(map)).filter_map(|k| self.owner[k]);
                if let Some(first) = owners.next() {
                    if owners.all(|o| o == first) {
                        self.owner[i] = Some(first);
                    }
                }
            }
        }
        // Exactly two maps, in the numbers the turns allow: the bigger group
        // is the computer's.
        let mut maps: Vec<i32> = (0..9).filter_map(id).collect();
        if maps.len() != n || n % 2 == 0 {
            return;
        }
        maps.sort_unstable();
        maps.dedup();
        let [a, b] = maps[..] else { return };
        let size = |map| (0..9).filter(|&i| id(i) == Some(map)).count();
        let computer = if size(a) == n.div_ceil(2) && size(b) == n / 2 {
            a
        } else if size(b) == n.div_ceil(2) && size(a) == n / 2 {
            b
        } else {
            return;
        };
        for i in 0..9 {
            if let Some(map) = id(i) {
                self.owner[i] = Some(if map == computer { Computer } else { You });
            }
        }
    }

    /// Once one side has all its marks, the rest are the other's.
    fn by_count(&mut self, n: usize) {
        let have = |who| self.owner.iter().filter(|&&o| o == Some(who)).count();
        let rest = if have(Computer) == n.div_ceil(2) {
            You
        } else if have(You) == n / 2 {
            Computer
        } else {
            return;
        };
        for i in 0..9 {
            if self.seen[i].is_some() && self.owner[i].is_none() {
                self.owner[i] = Some(rest);
            }
        }
    }

    pub fn advice(&self) -> Option<usize> {
        self.advice
    }
}

/// The nine squares of the wall through `seed`, row by row: the only 3 by 3
/// upright block of frames and buttons that holds it.
fn find_grid(seed: Pos, frames: &[Pos], button: &dyn Fn(Pos) -> bool) -> Option<[Pos; 9]> {
    let mut found = None;
    for axis in [0, 2] {
        let at = |h: i32, v: i32| {
            let mut p = seed;
            p[axis] += h;
            p[1] += v;
            p
        };
        let filled: [[bool; 5]; 5] = std::array::from_fn(|v| {
            std::array::from_fn(|h| {
                let p = at(h as i32 - 2, v as i32 - 2);
                frames.contains(&p) || button(p)
            })
        });
        for v in 0..3 {
            for h in 0..3 {
                if (0..9).all(|i| filled[v + i / 3][h + i % 3]) {
                    if found.is_some() {
                        return None;
                    }
                    found = Some(std::array::from_fn(|i| {
                        at((h + i % 3) as i32 - 2, (v + i / 3) as i32 - 2)
                    }));
                }
            }
        }
    }
    found
}

/// An offset from the room's centre column, turned `quarters` times.
pub fn turned([x, z]: [i32; 2], quarters: u8) -> [i32; 2] {
    (0..quarters).fold([x, z], |[x, z], _| [-z, x])
}

/// Where the nine squares are known to be, turned: row by row, with the step
/// from a square into the wall behind it.
fn known_grid(middle: Pos, quarters: u8) -> ([Pos; 9], [i32; 2]) {
    let grid = std::array::from_fn(|i| {
        let [x, z] = turned([-7, i as i32 % 3], quarters);
        [middle[0] + x, 70 + i as i32 / 3, middle[2] + z]
    });
    (grid, turned([-1, 0], quarters))
}

/// The known wall that holds the map frames, when one turn holds the most.
fn known_wall(middle: Pos, frames: &[Pos]) -> Option<([Pos; 9], [i32; 2])> {
    let walls: [_; 4] = std::array::from_fn(|q| known_grid(middle, q as u8));
    let held = walls.map(|w| frames.iter().filter(|f| w.0.contains(f)).count());
    let most = *held.iter().max()?;
    let one = most > 0 && held.iter().filter(|&&n| n == most).count() == 1;
    one.then(|| walls[held.iter().position(|&n| n == most).unwrap_or(0)])
}

/// A frame holding a map: its block and the map's id.
fn map_frame(tag: &mod_api::Compound, at: [f64; 3]) -> Option<(Pos, Option<i32>)> {
    let Some(Tag::Compound(item)) = tag.get(&"Item".into()) else { return None };
    let Some(Tag::String(id)) = item.get(&"id".into()) else { return None };
    if id.to_string_lossy() != "minecraft:filled_map" {
        return None;
    }
    let map = match item.get(&"components".into()) {
        Some(Tag::Compound(c)) => match c.get(&"minecraft:map_id".into()) {
            Some(Tag::Int(map)) => Some(*map),
            _ => None,
        },
        _ => None,
    };
    let block = match tag.get(&"block_pos".into()) {
        Some(Tag::IntArray(p)) if p.len() == 3 => [p[0], p[1], p[2]],
        _ => at.map(|v| v.floor() as i32),
    };
    Some((block, map))
}

#[derive(Default)]
pub struct TicTacToe {
    grid: Option<[Pos; 9]>,
    /// The step into the wall, when the known positions were used.
    back: Option<[i32; 2]>,
    /// What the free squares hold, for `/odin room`.
    free: String,
    game: Tracker,
}

impl TicTacToe {
    /// Every few ticks in the room; `middle` is its centre column.
    pub fn tick(&mut self, host: &dyn ClientHost, level: LevelRef, middle: Pos) {
        let (min, max) = match self.grid {
            Some(grid) => {
                let min: Pos = std::array::from_fn(|a| grid.iter().map(|p| p[a]).min().unwrap_or(0));
                let max: Pos = std::array::from_fn(|a| grid.iter().map(|p| p[a]).max().unwrap_or(0));
                (min.map(f64::from), max.map(|v| f64::from(v + 1)))
            }
            None => (
                [f64::from(middle[0] - 15), 50.0, f64::from(middle[2] - 15)],
                [f64::from(middle[0] + 16), 110.0, f64::from(middle[2] + 16)],
            ),
        };
        let mut frames = Vec::new();
        let _ = level.visit_entities_in(host, min, max, &mut |e| {
            if e.kind(host).and_then(|k| k.id(host)).is_some_and(|id| id == "minecraft:item_frame") {
                if let (Some(tag), Some(at)) = (e.client_nbt(host), e.position(host)) {
                    frames.extend(map_frame(&tag, at));
                }
            }
            ControlFlow::Continue(())
        });
        self.update(&frames, middle, &|p| {
            let id = level.block_state(host, p)?.block().id(host)?;
            Some(id.trim_start_matches("minecraft:").to_string())
        });
    }

    fn update(&mut self, frames: &[(Pos, Option<i32>)], middle: Pos, block: &dyn Fn(Pos) -> Option<String>) {
        if self.grid.is_none() {
            let spots: Vec<Pos> = frames.iter().map(|f| f.0).collect();
            if let Some((grid, back)) = known_wall(middle, &spots) {
                (self.grid, self.back) = (Some(grid), Some(back));
            } else {
                // Not where expected: look for a wall of frames and buttons.
                let button = |p| block(p).is_some_and(|id| id == "stone_button");
                self.grid = spots.iter().find_map(|&seed| find_grid(seed, &spots, &button));
            }
        }
        let Some(grid) = self.grid else { return };
        let mut free: Vec<String> = grid
            .iter()
            .filter(|&&p| !frames.iter().any(|f| f.0 == p))
            .map(|&p| block(p).unwrap_or_else(|| "not loaded".into()))
            .collect();
        free.sort();
        free.dedup();
        self.free = free.join(", ");
        self.game.read(grid.map(|p| frames.iter().find(|f| f.0 == p).map(|f| f.1)));
    }

    pub fn clicked(&mut self, pos: Pos) {
        // With nothing on a free square the click lands on the wall behind it.
        let [bx, bz] = self.back.unwrap_or_default();
        let hit = |p: Pos| p == pos || [p[0] + bx, p[1], p[2] + bz] == pos;
        if let Some(i) = self.grid.and_then(|g| g.iter().position(|&p| hit(p))) {
            self.game.click(i);
        }
    }

    pub fn status(&self) -> String {
        if self.grid.is_none() {
            return "board not found".into();
        }
        let how = if self.back.is_some() { "known squares" } else { "searched squares" };
        let next = self.game.advice().map_or("nothing to show".into(), |i| format!("take square {}", i + 1));
        format!("{} marks, {next} ({how}; free squares hold: {})", self.game.count(), self.free)
    }

    pub fn draw(&self, draw: &mut dyn WorldDrawContext) {
        let (Some(grid), Some(i)) = (self.grid, self.game.advice()) else { return };
        let mut lines: Vec<WorldLine> = Vec::new();
        draw::cube(grid[i], GREEN, &mut lines);
        let _ = draw.lines(&lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(board: &[Option<Owner>; 9], maps: impl Fn(usize, Owner) -> Option<i32>) -> [Taken; 9] {
        std::array::from_fn(|i| board[i].map(|o| maps(i, o)))
    }

    /// Every game the computer can play against the advice, read after each
    /// move or only on the player's turns (with the click known).
    fn play(board: [Option<Owner>; 9], game: &Tracker, every: bool, games: &mut u32) {
        for c in 0..9 {
            if board[c].is_some() {
                continue;
            }
            let mut board = board;
            board[c] = Some(Computer);
            let mut game = Tracker { ..*game };
            // Every frame has its own map: order alone must do.
            game.read(frames(&board, |i, _| Some(i as i32)));
            assert!(!won(&board, Computer), "lost: {board:?}");
            if board.iter().all(Option::is_some) {
                *games += 1;
                continue;
            }
            let i = game.advice().expect("advice on every turn");
            assert!(board[i].is_none());
            game.click(i);
            board[i] = Some(You);
            if won(&board, You) {
                *games += 1;
                continue;
            }
            if every {
                game.read(frames(&board, |i, _| Some(i as i32)));
                assert_eq!(game.advice(), None);
            }
            play(board, &game, every, games);
        }
    }

    #[test]
    fn never_loses_any_game() {
        for every in [true, false] {
            let mut start = Tracker::default();
            start.read([None; 9]);
            let mut games = 0;
            play([None; 9], &start, every, &mut games);
            assert!(games > 100);
        }
    }

    #[test]
    fn wins_at_once_and_blocks() {
        let (c, y) = (Some(Computer), Some(You));
        assert_eq!(best_move([y, y, None, c, c, None, c, None, None]), Some(2));
        assert_eq!(best_move([c, c, None, None, y, None, None, None, None]), Some(2));
        assert_eq!(best_move([c, c, c, y, y, None, None, None, None]), None);
    }

    #[test]
    fn entering_mid_game_needs_shared_maps() {
        let (c, y) = (Some(Computer), Some(You));
        let board = [c, c, None, None, y, None, None, None, None];
        // A map of its own per frame: undecidable, and stays so.
        let mut t = Tracker::default();
        t.read(frames(&board, |i, _| Some(i as i32)));
        assert_eq!(t.advice(), None);
        let mut next = board;
        next[2] = y;
        t.read(frames(&next, |i, _| Some(i as i32)));
        next[5] = c;
        t.read(frames(&next, |i, _| Some(i as i32)));
        assert_eq!(t.advice(), None);
        // One map per sign: decided at once. Without ids: nothing.
        let mut t = Tracker::default();
        t.read(frames(&board, |_, o| Some(o as i32 + 7)));
        assert_eq!(t.advice(), Some(2));
        let mut t = Tracker::default();
        t.read(frames(&board, |_, _| None));
        assert_eq!(t.advice(), None);
        // The computer's one opening mark is always clear.
        let mut t = Tracker::default();
        t.read(frames(&[None, None, None, None, c, None, None, None, None], |_, _| None));
        assert_eq!(t.advice(), Some(0));
    }

    #[test]
    fn two_new_marks_and_a_new_game() {
        let (c, y) = (Some(Computer), Some(You));
        let unique = |i: usize, _| Some(i as i32);
        let first = [None, None, None, None, c, None, None, None, None];
        let two = [y, c, None, None, c, None, None, None, None];
        // Someone else clicked, so which is which is unknown.
        let mut t = Tracker::default();
        t.read(frames(&first, unique));
        t.read(frames(&two, unique));
        assert_eq!(t.advice(), None);
        // Our own click settles it.
        let mut t = Tracker::default();
        t.read(frames(&first, unique));
        t.click(0);
        t.read(frames(&two, unique));
        assert_eq!(t.advice(), Some(7));
        // The board is cleared: a fresh game.
        t.read([None; 9]);
        assert_eq!(t.advice(), None);
        t.read(frames(&first, unique));
        assert_eq!(t.advice(), Some(0));
    }

    #[test]
    fn finds_the_wall_on_either_axis() {
        for axis in [0usize, 2] {
            let cells: [Pos; 9] = std::array::from_fn(|i| {
                let mut p = [10, 70 + i as i32 / 3, 20];
                p[axis] += i as i32 % 3;
                p
            });
            // A button elsewhere must not matter.
            let stray = [cells[0][0], 68, cells[0][2]];
            for taken in 0..9 {
                let mut t = TicTacToe::default();
                let buttons = |p| {
                    let button = p != cells[taken] && (cells.contains(&p) || p == stray);
                    Some(if button { "stone_button" } else { "air" }.to_string())
                };
                t.update(&[(cells[taken], None)], [500, 70, 500], &buttons);
                assert_eq!(t.grid, Some(cells), "axis {axis} seed {taken}");
                assert_eq!(t.game.count(), 1);
                assert!(t.game.advice().is_some());
            }
        }
        // Not a full wall: nothing.
        let mut t = TicTacToe::default();
        t.update(&[([0, 70, 0], None)], [500, 70, 500], &|p| Some(if p == [1, 70, 0] { "stone_button" } else { "air" }.into()));
        assert!(t.grid.is_none());
    }

    #[test]
    fn takes_the_known_squares_however_the_room_is_turned() {
        let middle = [100, 70, 200];
        assert_eq!(turned([-7, 2], 1), [-2, -7]);
        for q in 0..4 {
            let at = |dx: i32, y: i32, dz: i32| {
                let [x, z] = turned([dx, dz], q);
                [middle[0] + x, y, middle[2] + z]
            };
            for free in ["air", "stone_button", "stone_bricks"] {
                let mut t = TicTacToe::default();
                t.update(&[(at(-7, 71, 1), Some(3))], middle, &|_| Some(free.to_string()));
                assert_eq!(t.grid.map(|g| [g[0], g[4], g[8]]), Some([at(-7, 70, 0), at(-7, 71, 1), at(-7, 72, 2)]));
                assert_eq!(t.status(), format!("1 marks, take square 1 (known squares; free squares hold: {free})"), "{q}");
                // A click on the square, or on the wall behind it, is ours.
                for hit in [at(-7, 70, 0), at(-8, 70, 0)] {
                    t.game.clicked = None;
                    t.clicked(hit);
                    assert_eq!(t.game.clicked, Some(0));
                }
            }
        }
    }
}
