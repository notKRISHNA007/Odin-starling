//! Puzzles that need the room's position: Boulder, Ice Fill, Creeper Beams,
//! Water Board and Teleport Maze. Ported from Odin. Display only.
use crate::data::{BEAMS, BOULDER, ICE_EASY, ICE_HARD, ICE_ID};
use crate::draw::{self, AQUA, GOLD, GREEN, RED, WHITE};
use crate::icepath::IcePath;
use crate::scan::{Frame, Pos};
use crate::tictactoe::TicTacToe;
use crate::water::Water;
use mod_api::{ClientHost, LevelRef, WorldDrawContext, WorldLine};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub struct Config {
    pub boulder: bool,
    pub icefill: bool,
    pub beams: bool,
    pub water: bool,
    pub tpmaze: bool,
    pub tictactoe: bool,
    pub icepath: bool,
    /// Odin's optimized water and ice solutions.
    pub water_opt: bool,
    pub ice_opt: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            boulder: true,
            icefill: true,
            beams: true,
            water: true,
            tpmaze: true,
            tictactoe: true,
            icepath: true,
            water_opt: false,
            ice_opt: false,
        }
    }
}

/// Block id without `minecraft:`, or nothing while the chunk is not loaded.
type Blocks<'a, 'b> = &'a dyn Fn(Pos) -> Option<&'b str>;

/// How long a room is watched before a solver that shows nothing says why.
const PATIENCE: Duration = Duration::from_secs(3);

/// Teleport pads, four to a small room; the last two are the start and end.
const PADS: [[i32; 2]; 30] = [
    [4, 12], [4, 6], [10, 12], [10, 6], [4, 20], [4, 14], [10, 20], [10, 14], [4, 28], [4, 22],
    [10, 28], [10, 22], [12, 28], [12, 22], [18, 28], [18, 22], [20, 28], [20, 22], [26, 28], [26, 22],
    [26, 20], [26, 14], [20, 20], [20, 14], [26, 12], [26, 6], [20, 12], [20, 6], [15, 14], [15, 12],
];

/// A tapped step comes back unless its button has moved within this time.
const TAP: Duration = Duration::from_secs(2);

struct Step {
    /// The box to push and the button that pushes it.
    target: Pos,
    button: Pos,
    /// A button has been seen there, so the step ends when it goes.
    seen: bool,
    tapped: Option<Instant>,
}

struct Boulder {
    steps: Vec<Step>,
    /// What the boxes are made of.
    boxes: Vec<String>,
}

impl Boulder {
    fn is_button(&self, id: &str) -> bool {
        !is_air(id) && !self.boxes.iter().any(|b| b == id)
    }

    /// The steps still to show.
    fn left(&self) -> impl Iterator<Item = &Step> {
        self.steps.iter().filter(|s| s.tapped.is_none())
    }

    /// A button that goes took its box with it, whoever pushed. A later step
    /// is only dropped when nothing is left in its place.
    fn block_changed(&mut self, pos: Pos, old: &str, new: &str) {
        if old == new {
            return;
        }
        // So does the box itself leaving, should its button stay behind.
        if is_air(new) && self.steps.first().is_some_and(|s| s.target == pos) {
            self.steps.remove(0);
            return;
        }
        let button = self.is_button(new);
        let Some(i) = self.steps.iter().position(|s| s.button == pos) else { return };
        if self.is_button(old) && (i == 0 || is_air(new)) {
            self.steps.remove(i);
        } else {
            self.steps[i].seen |= button;
        }
    }

    fn clicked(&mut self, pos: Pos) {
        let Some(i) = self.steps.iter().position(|s| s.button == pos) else { return };
        if self.steps[i].seen {
            self.steps[i].tapped.get_or_insert_with(Instant::now);
        } else {
            // Nothing to watch, so the tap is all there is.
            self.steps.remove(i);
        }
    }
}

#[derive(Default)]
pub struct Puzzles {
    pub config: Config,
    room: Option<(&'static str, Frame)>,
    /// When the room was entered.
    since: Option<Instant>,
    /// The solver has shown something, or said why not, on this visit.
    settled: bool,
    /// Boxes to push. Kept for the run so progress stays.
    boulder: Option<Boulder>,
    /// The room was just entered, so the boulders are looked at again.
    entered: bool,
    /// The path of each floor, empty until that floor is recognised.
    ice: [Vec<Pos>; 3],
    /// Whether `ice` holds the optimized paths.
    ice_opt: bool,
    ttt: TicTacToe,
    path: IcePath,
    beams: Vec<(usize, Pos, Pos)>,
    /// A lantern was lit, so the blocks are read again on the next tick.
    reread: bool,
    /// Creeper Beams is finished for this run.
    beams_done: bool,
    water: Water,
    /// The tab list has Water Board as finished.
    pub water_done: bool,
    pads: Vec<Pos>,
    visited: Vec<Pos>,
    correct: Vec<Pos>,
    best: Option<Pos>,
    last: Option<[f64; 3]>,
    /// Ticks left to look for the jump after a teleport packet.
    teleport: u8,
}

fn is_air(id: &str) -> bool {
    matches!(id, "air" | "cave_air" | "void_air")
}

/// Whether looking along `yaw`/`pitch` (degrees) from `from` crosses the box
/// within 32 blocks. Only the horizontal directions matter, as in Odin.
fn ray_hits(from: [f64; 3], yaw: f64, pitch: f64, min: [f64; 2], max: [f64; 2]) -> bool {
    let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
    let dir = [-yaw.sin() * pitch.cos(), yaw.cos() * pitch.cos()];
    let from = [from[0], from[2]];
    let (mut near, mut far) = (0.0f64, 32.0f64);
    for i in 0..2 {
        if dir[i].abs() < 1e-9 {
            if from[i] < min[i] || from[i] > max[i] {
                return false;
            }
            continue;
        }
        let (a, b) = ((min[i] - from[i]) / dir[i], (max[i] - from[i]) / dir[i]);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    near <= far
}

/// One colour for each Creeper Beams pair. None of them turns white.
pub(crate) const PAIR_COLORS: [u32; 11] = [
    RED, GREEN, draw::PINK, draw::BLUE, draw::YELLOW, draw::ORANGE, WHITE, draw::PURPLE, draw::TEAL, draw::BROWN,
    draw::LEAF,
];

impl Puzzles {
    pub fn leave(&mut self) {
        *self = Self { config: self.config, ..Default::default() };
    }

    /// The server is about to move the player.
    pub fn teleport_packet(&mut self) {
        self.teleport = 3;
    }

    /// Runs right after packets are handled and again after the tick, so a
    /// teleport is seen before the player walks on.
    pub fn follow(&mut self, at: [f64; 3], [yaw, pitch]: [f32; 2]) {
        let previous = self.last.replace(at);
        if self.teleport == 0 {
            return;
        }
        self.teleport -= 1;
        let Some(from) = previous.filter(|p| (p[0] - at[0]).hypot(p[2] - at[2]) > 1.5) else { return };
        if (at[1] - 69.5).abs() < 0.6 && self.room.is_some_and(|r| r.0 == "Teleport Maze") {
            self.teleport = 0;
            self.teleported(from, at, f64::from(yaw), f64::from(pitch));
        }
    }

    /// Every tick while clearing. `room` is the room the player is in.
    pub fn tick(&mut self, host: &dyn ClientHost, level: LevelRef, room: Option<(&'static str, Frame)>, ticks: u32, now: Instant) {
        let entered = self.enter_room(room);
        if entered {
            (self.since, self.settled) = (Some(now), false);
        }
        self.expire_taps(Instant::now());
        let reread = std::mem::take(&mut self.reread);
        // The entity readers need the room's centre only.
        if let Some((name, frame)) = room.filter(|_| ticks % 5 == 0) {
            let middle = frame.real([15, 70, 15]);
            match name {
                "Tic Tac Toe" if self.config.tictactoe => self.ttt.tick(host, level, middle),
                "Ice Path" if self.config.icepath => self.path.tick(host, level, middle),
                _ => {}
            }
        }
        let block = |p| {
            let id = level.block_state(host, p)?.block().id(host)?;
            Some(id.trim_start_matches("minecraft:"))
        };
        // Water Board follows its levers every tick.
        if let Some(("Water Board", frame)) = room {
            let lever = |p| level.block_property(host, p, "powered").map(|v| v == "true");
            // The inventory is only looked at while a word over a lever may need it.
            let sneaking = self.water.may_show() && crate::world::skips_block(host);
            self.water.tick(&block, &lever, frame, entered, self.config.water_opt, self.water_done, sneaking, now);
        }
        // Reading blocks once a second is plenty.
        if entered || reread || ticks % 20 == 0 {
            self.read(&block);
        }
    }

    fn enter_room(&mut self, room: Option<(&'static str, Frame)>) -> bool {
        let entered = self.room != room;
        self.room = room;
        self.entered |= entered;
        entered
    }

    /// The puzzle and why nothing of it can be shown, once per visit. Only for
    /// a solver that is on.
    pub fn trouble(&mut self, now: Instant) -> Option<(&'static str, &'static str)> {
        let (name, _) = self.room?;
        if self.settled || now.saturating_duration_since(self.since?) < PATIENCE {
            return None;
        }
        let c = self.config;
        // Whether the solver is on, has something to show, and is stuck.
        let (on, shows, stuck) = match name {
            "Boulder" => (c.boulder, self.boulder.is_some(), self.boulder.is_none()),
            "Ice Fill" => {
                let none = self.ice.iter().all(Vec::is_empty);
                (c.icefill, !none, none)
            }
            "Creeper Beams" => {
                let none = self.beams.is_empty() && !self.beams_done;
                (c.beams, !none, none)
            }
            // WAIT and PUT BACK are words on the board, so they do not count.
            "Water Board" => (c.water, self.water.recognised(), self.water.lost(now)),
            "Tic Tac Toe" => {
                let none = self.ttt.status() == "board not found";
                (c.tictactoe, !none, none)
            }
            "Ice Path" => {
                let status = self.path.status();
                let none = status.starts_with("fish not seen") || status == "board not recognised";
                (c.icepath, !none, none)
            }
            _ => return None,
        };
        if !on || !(shows || stuck) {
            return None;
        }
        self.settled = true;
        stuck.then_some((name, "layout not recognised"))
    }

    /// The tab list has Creeper Beams as finished.
    pub fn beams_solved(&mut self) {
        self.beams_done = true;
        self.beams.clear();
    }

    fn expire_taps(&mut self, now: Instant) {
        for step in self.boulder.iter_mut().flat_map(|b| &mut b.steps) {
            step.tapped = step.tapped.filter(|&t| now.saturating_duration_since(t) < TAP);
        }
    }

    fn read(&mut self, block: Blocks) {
        let Some((name, frame)) = self.room else { return };
        let entered = std::mem::take(&mut self.entered);
        if self.ice_opt != self.config.ice_opt {
            self.ice = Default::default();
            self.ice_opt = self.config.ice_opt;
        }
        match name {
            // An unknown layout keeps what we have.
            "Boulder" if entered || self.boulder.is_none() => {
                if let Some(fresh) = read_boulder(block, frame) {
                    self.boulder = Some(fresh);
                }
            }
            "Ice Fill" if self.ice.iter().any(Vec::is_empty) => {
                let paths = if self.ice_opt { &ICE_HARD } else { &ICE_EASY };
                for (floor, path) in read_ice(block, frame, paths).into_iter().enumerate() {
                    if self.ice[floor].is_empty() {
                        self.ice[floor] = path;
                    }
                }
            }
            "Creeper Beams" if !self.beams_done => {
                let lit = |p| block(p).is_some_and(|id| id == "sea_lantern");
                self.beams = BEAMS
                    .iter()
                    .enumerate()
                    .map(|(i, b)| (i, frame.real([b[0], b[1], b[2]]), frame.real([b[3], b[4], b[5]])))
                    .filter(|b| lit(b.1) && lit(b.2))
                    .collect();
            }
            "Teleport Maze" if self.pads.is_empty() => {
                self.pads = PADS.iter().map(|&[x, z]| frame.real([x, 69, z])).collect();
            }
            _ => {}
        }
    }

    fn teleported(&mut self, from: [f64; 3], at: [f64; 3], yaw: f64, pitch: f64) {
        let by = |who: [f64; 3], p: &Pos| {
            let m = draw::middle(*p);
            (who[0] - m[0]).abs() < 1.8 && (who[2] - m[2]).abs() < 1.8
        };
        let near = |p: &Pos| by(at, p);
        // The pad stepped on is used up too, as well as the one landed by.
        for &pad in self.pads.iter().filter(|p| near(p) || by(from, p)) {
            if !self.visited.contains(&pad) {
                self.visited.push(pad);
            }
        }
        // Each landing faces the exit, so only pads in every view stay.
        let among = if self.correct.is_empty() { &self.pads } else { &self.correct };
        self.correct = among
            .iter()
            .copied()
            .filter(|p| {
                let [x, _, z] = p.map(f64::from);
                !self.visited.contains(p) && ray_hits(at, yaw, pitch, [x - 0.75, z - 0.75], [x + 1.75, z + 1.75])
            })
            .collect();
        self.best = None;
        let Some(index) = self.pads.iter().position(near).filter(|&i| i < 28) else { return };
        let start = index / 4 * 4;
        let turn = |p: &Pos| {
            let m = draw::middle(*p);
            let to = (m[2] - at[2]).atan2(m[0] - at[0]).to_degrees() - 90.0;
            ((to - yaw + 180.0).rem_euclid(360.0) - 180.0).abs()
        };
        let open: Vec<Pos> =
            self.pads[start..start + 4].iter().copied().filter(|p| !self.visited.contains(p)).collect();
        self.best = open
            .iter()
            .find(|p| self.correct.contains(p))
            .or_else(|| open.iter().min_by(|a, b| turn(a).total_cmp(&turn(b))))
            .copied();
    }

    /// A block changed. The level may not show it yet, so go by `new`.
    pub fn block_changed(&mut self, pos: Pos, old: &str, new: &str, now: Instant) {
        if let Some(("Water Board", frame)) = self.room {
            self.water.block_changed(frame, pos, old, new, now);
        }
        if self.room.is_some_and(|r| r.0 == "Ice Path") {
            self.path.block_changed(pos);
        }
        let [old, new] = [old, new].map(|id| id.trim_start_matches("minecraft:"));
        // A teammate may push while we are in another room.
        if let Some(boulder) = &mut self.boulder {
            boulder.block_changed(pos, old, new);
        }
        let Some(("Creeper Beams", frame)) = self.room else { return };
        if new == "chest" && is_air(old) && pos == frame.real([15, 69, 15]) {
            // The reward chest: the puzzle is done.
            self.beams_done = true;
            self.beams.clear();
        } else if new == "sea_lantern" {
            self.reread = true;
        } else {
            self.beams.retain(|b| b.1 != pos && b.2 != pos);
        }
    }

    /// The player right-clicked a block.
    pub fn clicked(&mut self, pos: Pos, now: Instant) {
        let Some((name, frame)) = self.room else { return };
        if name == "Tic Tac Toe" {
            self.ttt.clicked(pos);
        } else if name == "Boulder" {
            if let Some(boulder) = &mut self.boulder {
                boulder.clicked(pos);
            }
        } else if name == "Water Board" {
            self.water.clicked(frame, pos, now);
        }
    }

    /// What `/odin room` reports about the current puzzle.
    pub fn status(&self) -> Option<String> {
        Some(match self.room?.0 {
            "Boulder" => match &self.boulder {
                Some(b) => format!("{} boxes left", b.left().count()),
                None => "layout not recognised".into(),
            },
            "Ice Fill" if self.ice.iter().all(Vec::is_empty) => "layout not recognised".into(),
            "Ice Fill" => {
                let mut out = format!("path of {} points", self.ice.iter().map(Vec::len).sum::<usize>());
                for (floor, _) in self.ice.iter().enumerate().filter(|f| f.1.is_empty()) {
                    out += &format!(" (floor {} not recognised)", floor + 1);
                }
                out
            }
            "Creeper Beams" if self.beams_done => "solved".into(),
            "Creeper Beams" => format!("{} lit pairs", self.beams.len()),
            "Water Board" => self.water.status(),
            "Teleport Maze" => format!("{} pads used, {} possible", self.visited.len(), self.correct.len()),
            "Tic Tac Toe" => self.ttt.status(),
            "Ice Path" => self.path.status(),
            _ => return None,
        })
    }

    pub fn draw(&self, draw: &mut dyn WorldDrawContext, eye: [f64; 3], now: Instant) {
        let Some((name, frame)) = self.room else { return };
        let c = self.config;
        let mut lines: Vec<WorldLine> = Vec::new();
        let hand = [eye[0], eye[1] - 0.3, eye[2]];
        match name {
            "Tic Tac Toe" if c.tictactoe => self.ttt.draw(draw),
            "Ice Path" if c.icepath => self.path.draw(draw),
            "Boulder" if c.boulder => {
                for (i, step) in self.boulder.iter().flat_map(Boulder::left).enumerate() {
                    let color = if i == 0 { GREEN } else { GOLD };
                    draw::cube(step.target, color, &mut lines);
                    // A label sits half a block over its point.
                    let [x, y, z] = draw::middle(step.button);
                    draw::tag_far(draw, [x, y - 0.4, z], &(i + 1).to_string());
                }
            }
            "Ice Fill" if c.icefill => {
                let up = |p: Pos| [f64::from(p[0]) + 0.5, f64::from(p[1]) + 0.1, f64::from(p[2]) + 0.5];
                for (from, to) in ice_lines(&self.ice) {
                    draw::line(up(from), up(to), GREEN, &mut lines);
                }
            }
            "Creeper Beams" if c.beams => {
                for &(i, a, b) in &self.beams {
                    let color = PAIR_COLORS[i % PAIR_COLORS.len()];
                    draw::cube(a, color, &mut lines);
                    draw::cube(b, color, &mut lines);
                    draw::line(draw::middle(a), draw::middle(b), color, &mut lines);
                }
            }
            "Water Board" if c.water => self.water.draw(draw, frame, hand, &mut lines, now),
            "Teleport Maze" if c.tpmaze => {
                for pad in &self.pads {
                    let color = match () {
                        () if self.correct.contains(pad) && self.correct.len() == 1 => GREEN,
                        () if self.correct.contains(pad) => GOLD,
                        () if self.visited.contains(pad) => RED,
                        () => continue,
                    };
                    draw::cube(*pad, color, &mut lines);
                }
                if let Some(best) = self.best {
                    draw::line(hand, draw::middle(best), AQUA, &mut lines);
                }
            }
            _ => {}
        }
        if !lines.is_empty() {
            let _ = draw.lines(&lines);
        }
    }
}

fn read_boulder(block: Blocks, frame: Frame) -> Option<Boulder> {
    let mut layout = String::new();
    let mut boxes = Vec::new();
    for z in [24, 21, 18, 15, 12, 9] {
        for x in [24, 21, 18, 15, 12, 9, 6] {
            let top = block(frame.real([x, 66, z]))?;
            layout.push(if is_air(top) { '0' } else { '1' });
            if !is_air(top) {
                let below = block(frame.real([x, 65, z])).filter(|id| !is_air(id));
                boxes.extend([Some(top), below].into_iter().flatten().map(str::to_string));
            }
        }
    }
    let (_, steps) = BOULDER.iter().find(|b| b.0 == layout)?;
    let mut boulder = Boulder { steps: Vec::new(), boxes };
    for s in steps.iter() {
        let button = frame.real([s[2], 65, s[3]]);
        let seen = block(button).is_some_and(|id| boulder.is_button(id));
        boulder.steps.push(Step { target: frame.real([s[0], 65, s[1]]), button, seen, tapped: None });
    }
    Some(boulder)
}

/// The path of each floor that is recognised, empty for the others.
fn read_ice(block: Blocks, frame: Frame, paths: &[&[&[Pos]]; 3]) -> [Vec<Pos>; 3] {
    let air = |p: Pos| block(frame.real(p)).map(is_air);
    std::array::from_fn(|floor| {
        ICE_ID[floor]
            .iter()
            .position(|[a, b]| air(*a) == Some(true) && air(*b) == Some(false))
            .map_or_else(Vec::new, |layout| paths[floor][layout].iter().map(|&p| frame.real(p)).collect())
    })
}

/// The pieces of line to draw: along each floor, and up to the next floor when
/// that one is known too.
fn ice_lines(floors: &[Vec<Pos>; 3]) -> Vec<(Pos, Pos)> {
    let mut out: Vec<(Pos, Pos)> = floors.iter().flat_map(|f| f.windows(2).map(|w| (w[0], w[1]))).collect();
    out.extend(floors.windows(2).filter_map(|w| Some((*w[0].last()?, *w[1].first()?))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Rotation::*;
    use std::collections::HashMap;

    const FRAMES: [Frame; 4] = [
        Frame { rotation: North, clay: [-138, -138] },
        Frame { rotation: South, clay: [-168, -168] },
        Frame { rotation: West, clay: [-138, -168] },
        Frame { rotation: East, clay: [-168, -138] },
    ];

    /// Builds a room from room coordinates, turned by `frame`, and enters it.
    fn enter(name: &'static str, frame: Frame, room: &[(Pos, &str)]) -> Puzzles {
        let world: HashMap<Pos, String> = room.iter().map(|(p, id)| (frame.real(*p), id.to_string())).collect();
        let mut p = Puzzles { room: Some((name, frame)), ..Default::default() };
        p.read(&|at| Some(world.get(&at).map_or("air", String::as_str)));
        p
    }

    #[test]
    fn every_boulder_layout_in_every_facing() {
        for frame in FRAMES {
            for (layout, steps) in BOULDER {
                let mut spots = Vec::new();
                for z in [24, 21, 18, 15, 12, 9] {
                    for x in [24, 21, 18, 15, 12, 9, 6] {
                        spots.push([x, 66, z]);
                    }
                }
                assert_eq!(layout.len(), spots.len());
                let room: Vec<(Pos, &str)> =
                    spots.into_iter().zip(layout.chars()).filter(|s| s.1 == '1').map(|s| (s.0, "birch_planks")).collect();
                let mut p = enter("Boulder", frame, &room);
                assert_eq!(p.boulder.as_ref().map(|b| b.steps.len()), Some(steps.len()), "{layout}");
                for s in steps.iter() {
                    p.clicked(frame.real([s[2], 65, s[3]]), Instant::now());
                }
                assert_eq!(p.status().as_deref(), Some("0 boxes left"));
            }
        }
    }

    /// Every block a path passes over.
    fn walk(path: &[Pos]) -> Vec<Pos> {
        let mut out = vec![path[0]];
        for leg in path.windows(2) {
            let d: [i32; 3] = std::array::from_fn(|i| leg[1][i] - leg[0][i]);
            assert!(d[0] == 0 || d[2] == 0, "not walkable: {leg:?}");
            for n in 1..=d[0].abs().max(d[2].abs()) {
                let last = leg[0];
                out.push([last[0] + d[0].signum() * n, last[1], last[2] + d[2].signum() * n]);
            }
        }
        out
    }

    #[test]
    fn every_ice_floor_in_every_facing() {
        // Everything on a floor that a layout's path avoids is an obstacle.
        let solid = |floor: usize, layout: usize| -> Vec<(Pos, &'static str)> {
            let own = walk(ICE_EASY[floor][layout]);
            let all = ICE_EASY[floor].iter().flat_map(|p| walk(p));
            all.filter(|p| !own.contains(p)).map(|p| (p, "polished_andesite")).collect()
        };
        for frame in FRAMES {
            for floor in 0..3 {
                assert_eq!(ICE_ID[floor].len(), ICE_EASY[floor].len());
                for layout in 0..ICE_ID[floor].len() {
                    let path = walk(ICE_EASY[floor][layout]);
                    // Stepping on melted ice fails the puzzle.
                    assert!(path.iter().enumerate().all(|(i, p)| !path[..i].contains(p)));
                    // The other floors use their first layout.
                    let pick = |f: usize| if f == floor { layout } else { 0 };
                    let room: Vec<_> = (0..3).flat_map(|f| solid(f, pick(f))).collect();
                    let want: Vec<Pos> =
                        (0..3).flat_map(|f| ICE_EASY[f][pick(f)].iter().map(|&q| frame.real(q))).collect();
                    assert_eq!(enter("Ice Fill", frame, &room).ice.concat(), want, "floor {floor} layout {layout}");
                }
            }
        }
    }

    #[test]
    fn optimized_routes_can_be_switched_on() {
        let frame = FRAMES[0];
        // The same floors are recognised, with the other paths.
        let room: Vec<(Pos, &str)> = (0..3).map(|f| (ICE_ID[f][0][1], "polished_andesite")).collect();
        let mut p = enter("Ice Fill", frame, &room);
        let easy = p.ice.concat();
        assert!(!easy.is_empty());
        p.config.ice_opt = true;
        let world: HashMap<Pos, &str> = room.iter().map(|w| (frame.real(w.0), w.1)).collect();
        p.read(&|at| Some(world.get(&at).copied().unwrap_or("air")));
        assert_eq!(p.ice.concat(), (0..3).flat_map(|f| ICE_HARD[f][0]).map(|&q| frame.real(q)).collect::<Vec<_>>());
        assert_ne!(p.ice.concat(), easy);
    }

    /// The layout with two boulders to push, and the blocks of its room.
    fn two_steps(frame: Frame) -> (HashMap<Pos, &'static str>, [Pos; 2]) {
        let (layout, steps) = BOULDER.iter().find(|b| b.1.len() == 2).unwrap();
        let mut world = HashMap::new();
        for (i, _) in layout.chars().enumerate().filter(|c| c.1 == '1') {
            let [x, z] = [24 - 3 * (i as i32 % 7), 24 - 3 * (i as i32 / 7)];
            world.insert(frame.real([x, 66, z]), "birch_planks");
        }
        let buttons = [0, 1].map(|i| frame.real([steps[i][2], 65, steps[i][3]]));
        world.extend(buttons.map(|b| (b, "stone_button")));
        (world, buttons)
    }

    fn look(p: &mut Puzzles, world: &HashMap<Pos, &str>) {
        p.read(&|at| Some(world.get(&at).copied().unwrap_or("air")));
    }

    fn left(p: &Puzzles) -> usize {
        p.status().unwrap().split(' ').next().unwrap().parse().unwrap()
    }

    fn goes(p: &mut Puzzles, button: Pos) {
        p.block_changed(button, "minecraft:stone_button", "minecraft:air", Instant::now());
    }

    #[test]
    fn a_box_that_left_ends_its_step_even_if_the_button_stays() {
        for frame in FRAMES {
            let (world, [first, second]) = two_steps(frame);
            let mut p = Puzzles::default();
            p.enter_room(Some(("Boulder", frame)));
            look(&mut p, &world);
            let [a, b] = [0, 1].map(|i| p.boulder.as_ref().unwrap().steps[i].target);
            // The other box is not this step's, and a repainted one is still there.
            p.block_changed(b, "minecraft:birch_planks", "minecraft:air", Instant::now());
            p.block_changed(a, "minecraft:birch_planks", "minecraft:oak_planks", Instant::now());
            assert_eq!(left(&p), 2);
            p.clicked(first, Instant::now());
            p.block_changed(a, "minecraft:birch_planks", "minecraft:air", Instant::now());
            p.expire_taps(Instant::now() + TAP);
            assert_eq!(left(&p), 1);
            p.clicked(second, Instant::now());
            p.block_changed(b, "minecraft:birch_planks", "minecraft:air", Instant::now());
            assert_eq!(left(&p), 0);
        }
    }

    #[test]
    fn a_lost_or_double_tap_brings_the_boulder_step_back() {
        for frame in FRAMES {
            let (world, [first, _]) = two_steps(frame);
            let mut p = Puzzles::default();
            p.enter_room(Some(("Boulder", frame)));
            look(&mut p, &world);
            p.clicked(first, Instant::now());
            p.clicked(first, Instant::now());
            assert_eq!(left(&p), 1);
            // Pressing only powers the button.
            p.block_changed(first, "minecraft:stone_button", "minecraft:stone_button", Instant::now());
            p.expire_taps(Instant::now() + TAP);
            assert_eq!(left(&p), 2);
            p.clicked(first, Instant::now());
            goes(&mut p, first);
            p.expire_taps(Instant::now() + TAP);
            assert_eq!(left(&p), 1);
        }
    }

    #[test]
    fn boulder_steps_follow_the_buttons_whoever_pushes() {
        let frame = FRAMES[1];
        let (world, [first, second]) = two_steps(frame);
        let mut p = Puzzles::default();
        p.enter_room(Some(("Boulder", frame)));
        look(&mut p, &world);
        // Out of order: a box moving into the later button's place proves nothing.
        p.block_changed(second, "minecraft:stone_button", "minecraft:birch_planks", Instant::now());
        assert_eq!(left(&p), 2);
        // A teammate pushes while we are elsewhere.
        p.enter_room(None);
        goes(&mut p, first);
        p.enter_room(Some(("Boulder", frame)));
        assert_eq!(left(&p), 1);
        // A box leaving a later step's place is not its button.
        p.block_changed(second, "minecraft:birch_planks", "minecraft:air", Instant::now());
        assert_eq!(left(&p), 1);
        p.block_changed(second, "minecraft:air", "minecraft:stone_button", Instant::now());
        goes(&mut p, second);
        assert_eq!(left(&p), 0);
    }

    #[test]
    fn a_later_button_that_vanishes_is_done() {
        let frame = FRAMES[2];
        let (world, [first, second]) = two_steps(frame);
        let mut p = Puzzles::default();
        p.enter_room(Some(("Boulder", frame)));
        look(&mut p, &world);
        p.clicked(second, Instant::now());
        goes(&mut p, second);
        p.expire_taps(Instant::now() + TAP);
        assert_eq!(left(&p), 1);
        p.clicked(first, Instant::now());
        p.expire_taps(Instant::now() + TAP);
        assert_eq!(left(&p), 1);
    }

    #[test]
    fn entering_boulder_again_reads_a_known_layout_only() {
        let frame = FRAMES[3];
        let (mut world, [first, _]) = two_steps(frame);
        let mut p = Puzzles::default();
        p.enter_room(Some(("Boulder", frame)));
        look(&mut p, &world);
        goes(&mut p, first);
        let again = |p: &mut Puzzles, world: &HashMap<Pos, &str>| {
            p.enter_room(None);
            p.enter_room(Some(("Boulder", frame)));
            look(p, world);
        };
        // The boxes were put back: the whole solution again.
        look(&mut p, &world);
        assert_eq!(left(&p), 1);
        again(&mut p, &world);
        assert_eq!(left(&p), 2);
        goes(&mut p, first);
        // No layout is empty, so this keeps what we have.
        world.clear();
        again(&mut p, &world);
        assert_eq!(left(&p), 1);
    }

    #[test]
    fn every_beam_pair_has_its_own_colour() {
        let all: Vec<(Pos, &str)> = BEAMS
            .iter()
            .flat_map(|b| [([b[0], b[1], b[2]], "sea_lantern"), ([b[3], b[4], b[5]], "sea_lantern")])
            .collect();
        let p = enter("Creeper Beams", FRAMES[0], &all);
        let mut shown: Vec<u32> = p.beams.iter().map(|b| PAIR_COLORS[b.0 % PAIR_COLORS.len()]).collect();
        shown.sort_unstable();
        shown.dedup();
        assert_eq!(shown.len(), BEAMS.len());
    }

    #[test]
    fn beams_follow_the_lanterns() {
        for frame in FRAMES {
            let all: Vec<(Pos, &str)> = BEAMS
                .iter()
                .flat_map(|b| [([b[0], b[1], b[2]], "sea_lantern"), ([b[3], b[4], b[5]], "sea_lantern")])
                .collect();
            assert_eq!(enter("Creeper Beams", frame, &all).beams.len(), BEAMS.len());
            // A shot lantern turns to prismarine and its pair goes away.
            let mut shot = all.clone();
            shot[0].1 = "prismarine";
            assert_eq!(enter("Creeper Beams", frame, &shot).beams.len(), BEAMS.len() - 1);
        }
    }

    #[test]
    fn beams_go_at_once_and_stay_gone_when_solved() {
        for frame in FRAMES {
            let all: Vec<(Pos, &str)> = BEAMS
                .iter()
                .flat_map(|b| [([b[0], b[1], b[2]], "sea_lantern"), ([b[3], b[4], b[5]], "sea_lantern")])
                .collect();
            let mut p = enter("Creeper Beams", frame, &all);
            let (_, a, b) = p.beams[0];
            p.block_changed(b, "minecraft:sea_lantern", "minecraft:prismarine", Instant::now());
            assert_eq!(p.beams.len(), BEAMS.len() - 1);
            assert!(p.beams.iter().all(|x| x.1 != a));
            p.block_changed(b, "minecraft:prismarine", "minecraft:sea_lantern", Instant::now());
            assert!(p.reread);
            let chest = frame.real([15, 69, 15]);
            p.block_changed(chest, "minecraft:stone", "minecraft:chest", Instant::now());
            assert!(!p.beams_done);
            p.block_changed(chest, "minecraft:air", "minecraft:chest", Instant::now());
            assert!(p.beams.is_empty());
            // Lanterns still lit are not drawn again.
            p.read(&|_| Some("sea_lantern"));
            assert!(p.beams.is_empty());
            assert_eq!(p.status().as_deref(), Some("solved"));
            p.leave();
            assert!(!p.beams_done);
        }
    }

    #[test]
    fn maze_narrows_to_the_exit_in_every_facing() {
        for frame in FRAMES {
            let mut p = enter("Teleport Maze", frame, &[]);
            let exit = draw::middle(frame.real([26, 69, 6]));
            // Land on two pads, each time looking at the exit pad, while walking.
            for [x, z] in [[4, 12], [10, 28]] {
                let middle = draw::middle(frame.real([15, 69, 20]));
                p.follow([middle[0], 69.5, middle[2]], [0.0, 0.0]);
                let mut at = draw::middle(frame.real([x, 69, z]));
                at[1] = 69.5;
                at[0] += 0.13;
                let yaw = (exit[2] - at[2]).atan2(exit[0] - at[0]).to_degrees() - 90.0;
                p.teleport_packet();
                p.follow(at, [yaw as f32, 0.0]);
            }
            assert_eq!(p.visited.len(), 2);
            assert!(p.correct.contains(&frame.real([26, 69, 6])), "{frame:?}");
            assert!(p.correct.len() <= 3, "{:?}", p.correct);
            let best = p.best.unwrap();
            assert!(p.pads[8..12].contains(&best) && !p.visited.contains(&best));
        }
    }

    #[test]
    fn a_whole_maze_run_uses_up_both_ends_of_every_jump() {
        for frame in FRAMES {
            let mut p = enter("Teleport Maze", frame, &[]);
            let pad = |[x, z]: [i32; 2]| frame.real([x, 69, z]);
            let stand = |xz: [i32; 2]| {
                let m = draw::middle(pad(xz));
                [m[0], 69.5, m[2]]
            };
            let exit = stand([26, 6]);
            // Each jump as the pad stepped on and the pad landed by. The third
            // one is a wrong pad, which leads back to the middle.
            let jumps = [
                ([15, 12], [4, 12]),
                ([4, 6], [10, 28]),
                ([10, 22], [15, 14]),
                ([15, 12], [20, 28]),
                ([18, 22], [26, 12]),
                ([26, 6], [15, 14]),
            ];
            for (n, (on, to)) in jumps.into_iter().enumerate() {
                p.follow(stand(on), [0.0, 0.0]);
                let mut at = stand(to);
                at[0] += 0.13;
                let yaw = (exit[2] - at[2]).atan2(exit[0] - at[0]).to_degrees() - 90.0;
                p.teleport_packet();
                // One jump is only seen a call late.
                if n == 1 {
                    p.follow(stand(on), [0.0, 0.0]);
                }
                p.follow(at, [yaw as f32, 0.0]);
                for used in [on, to] {
                    assert!(p.visited.contains(&pad(used)), "{frame:?} jump {n}");
                    assert!(!p.correct.contains(&pad(used)), "{frame:?} jump {n}");
                }
                assert!(p.best.is_none_or(|b| !p.visited.contains(&b)), "{frame:?} jump {n}");
                if n < 5 {
                    assert!(p.correct.contains(&pad([26, 6])), "{frame:?} jump {n}");
                }
            }
        }
    }

    #[test]
    fn a_solver_that_shows_nothing_says_why_once() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let visit = |name| Puzzles { room: Some((name, FRAMES[0])), since: Some(start), ..Default::default() };
        for name in ["Boulder", "Ice Fill", "Creeper Beams", "Tic Tac Toe", "Ice Path"] {
            let mut p = visit(name);
            assert_eq!(p.trouble(at(2900)), None, "{name}");
            assert_eq!(p.trouble(at(3000)), Some((name, "layout not recognised")));
            assert_eq!(p.trouble(at(4000)), None, "{name}");
        }
        // Switched off: nothing to explain.
        let mut p = visit("Boulder");
        p.config.boulder = false;
        assert_eq!(p.trouble(at(5000)), None);
        // Something has been shown: losing it later is no trouble.
        let mut p = visit("Creeper Beams");
        p.beams = vec![(0, [0; 3], [1; 3])];
        assert_eq!(p.trouble(at(3000)), None);
        p.beams.clear();
        assert_eq!(p.trouble(at(9000)), None);
        // Other rooms have nothing to say.
        assert_eq!(visit("Teleport Maze").trouble(at(5000)), None);
        // Water is only lost once its gates and levers have been read.
        assert_eq!(visit("Water Board").trouble(at(5000)), None);
    }

    #[test]
    fn creeper_beams_marked_in_the_tab_are_done() {
        let lit: Vec<(Pos, &str)> = BEAMS.iter().flat_map(|b| [[b[0], b[1], b[2]], [b[3], b[4], b[5]]]).map(|p| (p, "sea_lantern")).collect();
        let mut p = enter("Creeper Beams", FRAMES[0], &lit);
        assert!(!p.beams.is_empty());
        p.beams_solved();
        assert!(p.beams.is_empty());
        p.read(&|_| Some("sea_lantern"));
        assert!(p.beams.is_empty());
        assert_eq!(p.status().as_deref(), Some("solved"));
    }

    #[test]
    fn ice_floors_show_as_they_are_recognised() {
        for frame in FRAMES {
            let room: HashMap<Pos, &str> = (0..3).map(|f| (frame.real(ICE_ID[f][1][1]), "polished_andesite")).collect();
            let want: [Vec<Pos>; 3] = std::array::from_fn(|f| ICE_EASY[f][1].iter().map(|&q| frame.real(q)).collect());
            // Ice already walked over does not matter to the layout.
            let walked: Vec<Pos> = walk(ICE_EASY[0][1]).into_iter().map(|q| frame.real([q[0], q[1] - 1, q[2]])).collect();
            let block = |hidden: Option<Pos>| {
                let (room, walked) = (&room, &walked);
                move |at: Pos| {
                    let id = if walked.contains(&at) { "packed_ice" } else { room.get(&at).copied().unwrap_or("air") };
                    (hidden != Some(at)).then_some(id)
                }
            };
            for missing in 0..3 {
                let mut p = enter("Ice Fill", frame, &[]);
                p.read(&block(Some(frame.real(ICE_ID[missing][1][1]))));
                for floor in 0..3 {
                    let shown: &[Pos] = if floor == missing { &[] } else { &want[floor] };
                    assert_eq!(p.ice[floor], shown, "{frame:?} {missing}");
                }
                // No line jumps over the missing floor.
                let points: usize = p.ice.iter().map(Vec::len).sum();
                let pieces = if missing == 1 { points - 2 } else { points - 1 };
                assert_eq!(ice_lines(&p.ice).len(), pieces);
                let status = p.status().unwrap();
                assert!(status.ends_with(&format!("(floor {} not recognised)", missing + 1)), "{status}");
                p.read(&block(None));
                assert_eq!(p.ice, want);
            }
            // All known: one line through every point, as before.
            let all = want.concat();
            let mut drawn = ice_lines(&want);
            let mut before: Vec<(Pos, Pos)> = all.windows(2).map(|w| (w[0], w[1])).collect();
            drawn.sort();
            before.sort();
            assert_eq!(drawn, before);
        }
    }
}
