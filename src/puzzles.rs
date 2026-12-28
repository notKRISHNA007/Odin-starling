//! Puzzles that need the room's position: Boulder, Ice Fill, Creeper Beams,
//! Water Board and Teleport Maze. Ported from Odin. Display only.
use crate::data::{BEAMS, BOULDER, ICE_EASY, ICE_HARD, ICE_ID, WATER, WATER_OPTIMIZED};
use crate::draw::{self, AQUA, GOLD, GREEN, RED, WHITE};
use crate::icepath::IcePath;
use crate::scan::{Frame, Pos};
use crate::tictactoe::TicTacToe;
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
type Blocks<'a> = &'a dyn Fn(Pos) -> Option<String>;

/// Room coordinates of the water board levers, in Odin's order.
const LEVERS: [(&str, Pos); 7] = [
    ("coal_block", [20, 61, 10]),
    ("gold_block", [20, 61, 15]),
    ("quartz_block", [20, 61, 20]),
    ("diamond_block", [10, 61, 20]),
    ("emerald_block", [10, 61, 15]),
    ("hardened_clay", [10, 61, 10]),
    ("water", [15, 60, 5]),
];
const WATER_LEVER: usize = 6;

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
struct Water {
    /// Times in seconds for each lever, in `LEVERS` order.
    times: [Vec<f32>; 7],
    clicked: [usize; 7],
    opened: Option<Instant>,
    found: bool,
    /// Which solutions were loaded.
    optimized: bool,
}

impl Water {
    fn load(&mut self, pattern: u8, slots: &str, optimized: bool) {
        let set = if optimized { WATER_OPTIMIZED } else { WATER };
        let Some((.., levers)) = set.iter().find(|w| w.0 == pattern && w.1 == slots) else { return };
        for (name, times) in levers.iter() {
            if let Some(i) = LEVERS.iter().position(|l| l.0 == *name) {
                self.times[i] = times.to_vec();
            }
        }
        self.found = true;
        self.optimized = optimized;
    }

    /// Clicks still to make as `(seconds, lever)`, soonest first.
    fn remaining(&self) -> Vec<(f32, usize)> {
        let mut out: Vec<(f32, usize)> = (0..7)
            .flat_map(|i| self.times[i].iter().skip(self.clicked[i]).map(move |&t| (t, i)))
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        out
    }
}

#[derive(Default)]
pub struct Puzzles {
    pub config: Config,
    room: Option<(&'static str, Frame)>,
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
    pub fn tick(&mut self, host: &dyn ClientHost, level: LevelRef, room: Option<(&'static str, Frame)>, ticks: u32) {
        let entered = self.enter_room(room);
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
        // Reading blocks once a second is plenty.
        if entered || reread || ticks % 20 == 0 {
            self.read(&|p| {
                let id = level.block_state(host, p)?.block().id(host)?;
                Some(id.trim_start_matches("minecraft:").to_string())
            });
        }
    }

    fn enter_room(&mut self, room: Option<(&'static str, Frame)>) -> bool {
        let entered = self.room != room;
        self.room = room;
        self.entered |= entered;
        entered
    }

    fn expire_taps(&mut self, now: Instant) {
        for step in self.boulder.iter_mut().flat_map(|b| &mut b.steps) {
            step.tapped = step.tapped.filter(|&t| now.saturating_duration_since(t) < TAP);
        }
    }

    fn read(&mut self, block: Blocks) {
        let Some((name, frame)) = self.room else { return };
        let entered = std::mem::take(&mut self.entered);
        // A switched option is read again, unless a lever was pulled.
        if self.water.found && self.water.optimized != self.config.water_opt && self.water.clicked == [0; 7] {
            self.water = Water::default();
        }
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
            "Water Board" if !self.water.found => {
                if let Some((pattern, slots)) = read_water(block, frame) {
                    self.water.load(pattern, &slots, self.config.water_opt);
                }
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
    pub fn block_changed(&mut self, pos: Pos, old: &str, new: &str) {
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
    pub fn clicked(&mut self, pos: Pos) {
        let Some((name, frame)) = self.room else { return };
        if name == "Tic Tac Toe" {
            self.ttt.clicked(pos);
        } else if name == "Boulder" {
            if let Some(boulder) = &mut self.boulder {
                boulder.clicked(pos);
            }
        } else if name == "Water Board" && self.water.found {
            if let Some(i) = LEVERS.iter().position(|l| frame.real(l.1) == pos) {
                if i == WATER_LEVER {
                    self.water.opened.get_or_insert_with(Instant::now);
                }
                self.water.clicked[i] += 1;
            }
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
            "Water Board" if !self.water.found => "layout not recognised (already started?)".into(),
            "Water Board" => format!("{} clicks left", self.water.remaining().len()),
            "Teleport Maze" => format!("{} pads used, {} possible", self.visited.len(), self.correct.len()),
            "Tic Tac Toe" => self.ttt.status(),
            "Ice Path" => self.path.status(),
            _ => return None,
        })
    }

    pub fn draw(&self, draw: &mut dyn WorldDrawContext, eye: [f64; 3]) {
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
                    draw::tag_far(draw, draw::middle(step.button), &(i + 1).to_string());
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
            "Water Board" if c.water => {
                let steps = self.water.remaining();
                for (n, &(time, i)) in steps.iter().enumerate() {
                    let at = draw::middle(frame.real(LEVERS[i].1));
                    let left = self.water.opened.map_or(time, |t| time - t.elapsed().as_secs_f32());
                    let label = if left > 0.0 { format!("{left:.1}s") } else { "CLICK ME!".into() };
                    // Stack the labels of one lever.
                    let above = steps[..n].iter().filter(|s| s.1 == i).count() as f64;
                    draw::tag_far(draw, [at[0], at[1] + 1.0 + above * 0.4, at[2]], &label);
                    if n < 2 {
                        let color = if n == 0 { GREEN } else { GOLD };
                        draw::cube(frame.real(LEVERS[i].1), color, &mut lines);
                        if n == 0 {
                            draw::line(hand, at, color, &mut lines);
                        }
                    }
                }
            }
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
            layout.push(if is_air(&top) { '0' } else { '1' });
            if !is_air(&top) {
                boxes.extend([Some(top), block(frame.real([x, 65, z])).filter(|id| !is_air(id))].into_iter().flatten());
            }
        }
    }
    let (_, steps) = BOULDER.iter().find(|b| b.0 == layout)?;
    let mut boulder = Boulder { steps: Vec::new(), boxes };
    for s in steps.iter() {
        let button = frame.real([s[2], 65, s[3]]);
        let seen = block(button).is_some_and(|id| boulder.is_button(&id));
        boulder.steps.push(Step { target: frame.real([s[0], 65, s[1]]), button, seen, tapped: None });
    }
    Some(boulder)
}

/// The path of each floor that is recognised, empty for the others.
fn read_ice(block: Blocks, frame: Frame, paths: &[&[&[Pos]]; 3]) -> [Vec<Pos>; 3] {
    let air = |p: Pos| block(frame.real(p)).map(|id| is_air(&id));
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

/// The board pattern and which three wool gates are shut.
fn read_water(block: Blocks, frame: Frame) -> Option<(u8, String)> {
    let mut slots = String::new();
    // Purple, orange, blue, green, red.
    for (i, z) in [19, 18, 17, 16, 15].into_iter().enumerate() {
        if !is_air(&block(frame.real([15, 56, z]))?) {
            slots += &i.to_string();
        }
    }
    let is = |p: Pos, wanted: &str| block(frame.real(p)).is_some_and(|id| id == wanted);
    let pattern = if is([14, 77, 27], "terracotta") {
        0
    } else if is([16, 78, 27], "emerald_block") {
        1
    } else if is([14, 78, 27], "diamond_block") {
        2
    } else if is([14, 78, 27], "quartz_block") {
        3
    } else {
        return None;
    };
    (slots.len() == 3).then_some((pattern, slots))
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
        p.read(&|at| Some(world.get(&at).cloned().unwrap_or_else(|| "air".into())));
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
                    p.clicked(frame.real([s[2], 65, s[3]]));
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
        let water = [([14, 77, 27], "terracotta"), ([15, 56, 19], "white_wool"), ([15, 56, 18], "white_wool"), ([15, 56, 17], "white_wool")];
        let mut p = enter("Water Board", frame, &water);
        let normal = p.water.remaining();
        p.config.water_opt = true;
        let world: HashMap<Pos, &str> = water.iter().map(|w| (frame.real(w.0), w.1)).collect();
        p.read(&|at| Some(world.get(&at).copied().unwrap_or("air").to_string()));
        assert!(p.water.optimized);
        assert_ne!(p.water.remaining(), normal);
        assert_eq!(WATER_OPTIMIZED.len(), WATER.len());
        assert!(WATER_OPTIMIZED.iter().zip(WATER).all(|(a, b)| (a.0, a.1) == (b.0, b.1)));
        // Ice: the same floors are recognised, with the other paths.
        let room: Vec<(Pos, &str)> = (0..3).map(|f| (ICE_ID[f][0][1], "polished_andesite")).collect();
        let mut p = enter("Ice Fill", frame, &room);
        let easy = p.ice.concat();
        assert!(!easy.is_empty());
        p.config.ice_opt = true;
        let world: HashMap<Pos, &str> = room.iter().map(|w| (frame.real(w.0), w.1)).collect();
        p.read(&|at| Some(world.get(&at).copied().unwrap_or("air").to_string()));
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
        p.read(&|at| Some(world.get(&at).copied().unwrap_or("air").to_string()));
    }

    fn left(p: &Puzzles) -> usize {
        p.status().unwrap().split(' ').next().unwrap().parse().unwrap()
    }

    fn goes(p: &mut Puzzles, button: Pos) {
        p.block_changed(button, "minecraft:stone_button", "minecraft:air");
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
            p.block_changed(b, "minecraft:birch_planks", "minecraft:air");
            p.block_changed(a, "minecraft:birch_planks", "minecraft:oak_planks");
            assert_eq!(left(&p), 2);
            p.clicked(first);
            p.block_changed(a, "minecraft:birch_planks", "minecraft:air");
            p.expire_taps(Instant::now() + TAP);
            assert_eq!(left(&p), 1);
            p.clicked(second);
            p.block_changed(b, "minecraft:birch_planks", "minecraft:air");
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
            p.clicked(first);
            p.clicked(first);
            assert_eq!(left(&p), 1);
            // Pressing only powers the button.
            p.block_changed(first, "minecraft:stone_button", "minecraft:stone_button");
            p.expire_taps(Instant::now() + TAP);
            assert_eq!(left(&p), 2);
            p.clicked(first);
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
        p.block_changed(second, "minecraft:stone_button", "minecraft:birch_planks");
        assert_eq!(left(&p), 2);
        // A teammate pushes while we are elsewhere.
        p.enter_room(None);
        goes(&mut p, first);
        p.enter_room(Some(("Boulder", frame)));
        assert_eq!(left(&p), 1);
        // A box leaving a later step's place is not its button.
        p.block_changed(second, "minecraft:birch_planks", "minecraft:air");
        assert_eq!(left(&p), 1);
        p.block_changed(second, "minecraft:air", "minecraft:stone_button");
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
        p.clicked(second);
        goes(&mut p, second);
        p.expire_taps(Instant::now() + TAP);
        assert_eq!(left(&p), 1);
        p.clicked(first);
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
            p.block_changed(b, "minecraft:sea_lantern", "minecraft:prismarine");
            assert_eq!(p.beams.len(), BEAMS.len() - 1);
            assert!(p.beams.iter().all(|x| x.1 != a));
            p.block_changed(b, "minecraft:prismarine", "minecraft:sea_lantern");
            assert!(p.reread);
            let chest = frame.real([15, 69, 15]);
            p.block_changed(chest, "minecraft:stone", "minecraft:chest");
            assert!(!p.beams_done);
            p.block_changed(chest, "minecraft:air", "minecraft:chest");
            assert!(p.beams.is_empty());
            // Lanterns still lit are not drawn again.
            p.read(&|_| Some("sea_lantern".into()));
            assert!(p.beams.is_empty());
            assert_eq!(p.status().as_deref(), Some("solved"));
            p.leave();
            assert!(!p.beams_done);
        }
    }

    #[test]
    fn every_water_board_in_every_facing() {
        let marks = [([14, 77, 27], "terracotta"), ([16, 78, 27], "emerald_block"), ([14, 78, 27], "diamond_block"), ([14, 78, 27], "quartz_block")];
        assert_eq!(WATER.len(), 40);
        for frame in FRAMES {
            for (pattern, slots, levers) in WATER {
                let mut room = vec![marks[*pattern as usize]];
                for c in slots.chars() {
                    room.push(([15, 56, 19 - c.to_digit(10).unwrap() as i32], "white_wool"));
                }
                let mut p = enter("Water Board", frame, &room);
                let total: usize = levers.iter().map(|l| l.1.len()).sum();
                let steps = p.water.remaining();
                assert_eq!(steps.len(), total, "pattern {pattern} {slots}");
                assert!(steps.windows(2).all(|s| s[0].0 <= s[1].0));
                for (_, lever) in steps {
                    p.clicked(frame.real(LEVERS[lever].1));
                }
                assert!(p.water.remaining().is_empty());
                assert!(p.water.opened.is_some());
            }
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
                    (hidden != Some(at)).then(|| id.to_string())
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
