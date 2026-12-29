//! Water Board. Times from Odin. The levers and gates are followed as they
//! really are: a tap is not always a pull. Display only.
use crate::data::{WATER, WATER_OPTIMIZED};
use crate::draw::{self, GOLD, GREEN};
use crate::scan::{Frame, Pos};
use mod_api::{WorldDrawContext, WorldLine};
use std::time::{Duration, Instant};

/// Room coordinates of the levers, in Odin's order.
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

/// How long the water must not have moved before the board is judged.
const CALM: Duration = Duration::from_secs(3);
/// The same, if no water was ever seen to move, counted from the last pull.
const BLIND: Duration = Duration::from_secs(15);
/// A board somebody else started is only taken over after nothing happened
/// there for this long: a teammate may be solving it. The tables have waits of
/// up to 11 seconds.
const IDLE: Duration = Duration::from_secs(12);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Pull,
    /// The last pull was a mistake or did not stick.
    Again,
    /// The run failed: shut the water off.
    Stop,
}

#[derive(Clone, Copy)]
struct Step {
    /// Seconds after the water is let in.
    time: f32,
    lever: usize,
    kind: Kind,
    since: Instant,
}

/// Block id without `minecraft:`, or nothing while the chunk is not loaded.
type Blocks<'a, 'b> = &'a dyn Fn(Pos) -> Option<&'b str>;
/// Whether the lever there is on, or nothing while the chunk is not loaded.
type Levers<'a> = &'a dyn Fn(Pos) -> Option<bool>;

#[derive(Default)]
pub struct Water {
    pattern: Option<u8>,
    /// Which solutions are loaded.
    optimized: bool,
    /// Each lever as last seen.
    on: [Option<bool>; 7],
    /// Levers that are not as they were in the untouched room.
    pulled: [bool; 7],
    /// Pulls still to make, soonest first.
    steps: Vec<Step>,
    /// When the water was let in.
    opened: Option<Instant>,
    /// Seconds after opening at which it was shut off.
    closed_at: Option<f32>,
    /// The last tap on the water lever, for the exact opening time.
    tapped: Option<Instant>,
    /// The last change of a water block.
    moved: Option<Instant>,
    last_pull: Option<Instant>,
    /// One bit per shut gate: purple, orange, blue, green, red.
    shut: u8,
    /// The shut gates the steps were planned for.
    planned: u8,
    /// All five gates were seen open since coming in.
    fresh: bool,
    /// Nobody works on the board somebody started.
    idle: bool,
    /// Just back in the room, the water lever not yet seen again.
    back: bool,
    /// The tab list has the puzzle as finished.
    done: bool,
    /// A tap would not reach the lever now.
    sneaking: bool,
}

impl Water {
    /// Every tick in the room. `done` is the tab list's word that the puzzle is finished.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, block: Blocks, lever: Levers, frame: Frame, entered: bool, optimized: bool, done: bool, sneaking: bool, now: Instant) {
        (self.done, self.sneaking) = (done, sneaking);
        if done {
            return;
        }
        let states = LEVERS.map(|l| lever(frame.real(l.1)));
        // Somebody let the water in while we were away: when is not known, so
        // the board counts as one they started.
        self.back |= entered;
        if let Some(water) = states[WATER_LEVER] {
            let let_in = water && self.on[WATER_LEVER] == Some(false) && !self.pulled[WATER_LEVER];
            if std::mem::take(&mut self.back) && let_in && self.restarts() && read_gates(block, frame) != Some(0) {
                *self = Self { moved: self.moved, sneaking, ..Self::default() };
            }
        }
        let Some(pattern) = self.pattern else {
            if entered || self.on != states {
                self.last_pull = Some(now);
            }
            self.on = states;
            let still = |since: Option<Instant>, long| since.is_none_or(|t| now.duration_since(t) >= long);
            self.idle = !entered && (self.idle || (still(self.moved, IDLE) && still(self.last_pull, IDLE)));
            // Nobody was here before us if the gates only shut now.
            self.fresh &= !entered;
            let Some(shut) = read_gates(block, frame) else { return };
            self.shut = shut;
            self.fresh |= shut == 0;
            // Pulled levers move the marker blocks, so a started board is put back first.
            let untouched = (self.fresh && shut.count_ones() == 3) || (states == [Some(false); 7] && still(self.moved, CALM));
            if shut != 0 && untouched {
                if let Some(pattern) = read_pattern(block, frame) {
                    (self.pattern, self.optimized) = (Some(pattern), optimized);
                    self.plan(pattern, now);
                }
            }
            return;
        };
        // A switched option is used at once, unless a lever was pulled.
        if self.optimized != optimized && self.pulled == [false; 7] && self.opened.is_none() {
            self.optimized = optimized;
            self.plan(pattern, now);
        }
        // Nothing is judged before it has been watched for a while.
        if entered && self.opened.is_some() {
            self.moved = Some(now);
        }
        for (i, state) in states.into_iter().enumerate() {
            let Some(state) = state else { continue };
            if self.on[i].replace(state).is_some_and(|old| old != state) {
                self.flip(i, now);
            }
        }
        let Some(shut) = read_gates(block, frame) else { return };
        self.shut = shut;
        // Water still flowing may shut a gate again, so nothing is dropped.
        if shut == 0 {
            return;
        }
        // Until the water is in, a gate that turned over changes the run.
        if self.opened.is_none() && shut != self.planned {
            self.plan(pattern, now);
        }
        let calm = match self.moved {
            Some(moved) => now.duration_since(moved) >= CALM,
            None => self.last_pull.is_some_and(|t| now.duration_since(t) >= BLIND),
        };
        if self.opened.is_none() || !calm {
            return;
        }
        if !self.pulled[WATER_LEVER] {
            // The board is dry: a new run from what is really there.
            self.optimized = optimized;
            self.plan(pattern, now);
        } else if self.steps.is_empty() {
            let time = self.elapsed(now);
            self.steps.push(Step { time, lever: WATER_LEVER, kind: Kind::Stop, since: now });
        }
    }

    /// Whether a word that changes with sneaking may be written over a lever.
    pub fn may_show(&self) -> bool {
        let put_back = self.pattern.is_none() && self.shut != 0 && self.on.contains(&Some(true));
        !self.solved() && (put_back || !self.steps.is_empty())
    }

    /// The board has been told apart.
    pub fn recognised(&self) -> bool {
        self.pattern.is_some()
    }

    /// Gates are shut on a still board with no lever on, and yet it is none we
    /// know: nothing is written anywhere.
    pub fn lost(&self, now: Instant) -> bool {
        let still = self.moved.is_none_or(|t| now.saturating_duration_since(t) >= CALM);
        self.pattern.is_none() && !self.done && self.shut != 0 && self.on == [Some(false); 7] && still
    }

    /// Every gate is open, or the puzzle is over for good.
    fn solved(&self) -> bool {
        self.done || (self.pattern.is_some() && self.shut == 0)
    }

    fn elapsed(&self, now: Instant) -> f32 {
        self.opened.map_or(0.0, |t| now.duration_since(t).as_secs_f32())
    }

    /// Lever `i` was really pulled, by anyone.
    fn flip(&mut self, i: usize, now: Instant) {
        self.pulled[i] = !self.pulled[i];
        self.last_pull = Some(now);
        // The water is about to move: watch it again before judging.
        self.moved = self.moved.map(|_| now);
        if i == WATER_LEVER {
            if self.pulled[i] {
                if self.restarts() {
                    let tap = self.tapped.filter(|&t| now.duration_since(t) <= Duration::from_secs(2));
                    self.opened = Some(tap.unwrap_or(now));
                }
                self.closed_at = None;
            } else {
                self.closed_at = Some(self.elapsed(now));
            }
        }
        let elapsed = self.elapsed(now);
        let due = |time: f32| match self.opened {
            Some(_) => time <= elapsed + 0.75,
            None => time == 0.0,
        };
        match self.steps.iter().position(|s| s.lever == i) {
            Some(n) if due(self.steps[n].time) => {
                self.steps.remove(n);
            }
            _ => self.add(Step { time: elapsed, lever: i, kind: Kind::Again, since: now }),
        }
    }

    /// Whether letting the water in now would start the clock: it is the first
    /// time, or it was shut off right after opening.
    fn restarts(&self) -> bool {
        self.opened.is_none() || self.closed_at.is_some_and(|c| c <= 1.0)
    }

    fn add(&mut self, step: Step) {
        let n = self.steps.partition_point(|s| s.time.total_cmp(&step.time).then(s.lever.cmp(&step.lever)).is_le());
        self.steps.insert(n, step);
    }

    /// A new run for the gates as they are and the levers as they stand.
    fn plan(&mut self, pattern: u8, now: Instant) {
        let slots: String = (0..5).filter(|k| target(self.shut) & (1 << k) != 0).map(|k| char::from(b'0' + k)).collect();
        let set = if self.optimized { WATER_OPTIMIZED } else { WATER };
        let Some((.., levers)) = set.iter().find(|w| w.0 == pattern && w.1 == slots) else { return };
        self.planned = self.shut;
        self.steps.clear();
        (self.opened, self.closed_at, self.moved) = (None, None, None);
        for (i, &(name, _)) in LEVERS.iter().enumerate() {
            let times = levers.iter().find(|l| l.0 == name).map_or(&[][..], |l| l.1);
            let step = |time| Step { time, lever: i, kind: Kind::Pull, since: now };
            if i == WATER_LEVER {
                times.iter().for_each(|&t| self.add(step(t)));
                continue;
            }
            // Pulls before the water only matter as odd or even.
            let early = times.iter().filter(|&&t| t == 0.0).count() + usize::from(self.pulled[i]);
            if early % 2 == 1 {
                self.add(step(0.0));
            }
            times.iter().filter(|&&t| t != 0.0).for_each(|&t| self.add(step(t)));
        }
    }

    /// The player tapped a block. Only the time of it is used.
    pub fn clicked(&mut self, frame: Frame, pos: Pos, now: Instant) {
        if pos == frame.real(LEVERS[WATER_LEVER].1) {
            self.tapped = Some(now);
        }
    }

    /// A block changed; water flowing keeps its id.
    pub fn block_changed(&mut self, frame: Frame, pos: Pos, old: &str, new: &str, now: Instant) {
        // Other rooms' water does not count.
        let [x, _, z] = frame.relative(pos);
        if (0..=31).contains(&x) && (0..=31).contains(&z) && [old, new].iter().any(|id| id.trim_start_matches("minecraft:") == "water") {
            self.moved = Some(now);
            // The run has not failed after all.
            self.steps.retain(|s| s.kind != Kind::Stop);
        }
    }

    pub fn status(&self) -> String {
        let gates = self.shut.count_ones();
        match () {
            () if self.solved() => "solved".into(),
            () if self.pattern.is_none() && self.shut != 0 && self.on.contains(&Some(true)) => {
                let what = if self.idle { "put the levers back" } else { "somebody started it" };
                format!("{what}, {gates} gates shut")
            }
            () if self.pattern.is_none() => "layout not recognised (already started?)".into(),
            () if self.steps.is_empty() => format!("waiting for the water, {gates} gates shut"),
            () => format!("{} pulls left, {gates} gates shut", self.steps.len()),
        }
    }

    /// What to write over which lever, soonest first.
    fn labels(&self, now: Instant) -> Vec<(usize, String)> {
        if self.solved() {
            return Vec::new();
        }
        let act = |label: &str| String::from(if self.sneaking { "STOP SNEAKING" } else { label });
        if self.pattern.is_none() {
            let on = |i: &usize| self.shut != 0 && self.on[*i] == Some(true);
            let on: Vec<usize> = [WATER_LEVER, 0, 1, 2, 3, 4, 5].into_iter().filter(on).collect();
            if !self.idle {
                return on.first().map(|_| (WATER_LEVER, "WAIT".into())).into_iter().collect();
            }
            return on.into_iter().map(|i| (i, act("PUT BACK"))).collect();
        }
        if self.steps.is_empty() {
            return self.opened.map(|_| (WATER_LEVER, "WAIT".into())).into_iter().collect();
        }
        let first = self.steps.iter().any(|s| s.lever != WATER_LEVER && s.time == 0.0);
        self.steps
            .iter()
            // A refused pull can flip back and forth; that must not flash.
            .filter(|s| s.kind != Kind::Again || now.duration_since(s.since) >= Duration::from_millis(400))
            .map(|s| {
                let left = s.time - self.elapsed(now);
                let label = match s.kind {
                    Kind::Again => act("CLICK AGAIN!"),
                    Kind::Stop => act("WATER OFF"),
                    Kind::Pull if left > 0.0 => format!("{left:.1}s"),
                    Kind::Pull if self.opened.is_none() && s.lever == WATER_LEVER && first => "CLICK LAST".into(),
                    Kind::Pull => act("CLICK ME!"),
                };
                (s.lever, label)
            })
            .collect()
    }

    pub fn draw(&self, draw: &mut dyn WorldDrawContext, frame: Frame, hand: [f64; 3], lines: &mut Vec<WorldLine>, now: Instant) {
        let labels = self.labels(now);
        for (n, (i, label)) in labels.iter().enumerate() {
            let at = draw::middle(frame.real(LEVERS[*i].1));
            // Stack the labels of one lever.
            let above = labels[..n].iter().filter(|l| l.0 == *i).count() as f64;
            draw::tag_far(draw, [at[0], at[1] + 1.0 + above * 0.4, at[2]], label);
            if n < 2 && label != "WAIT" {
                let color = if n == 0 { GREEN } else { GOLD };
                draw::cube(frame.real(LEVERS[*i].1), color, lines);
                if n == 0 {
                    draw::line(hand, at, color, lines);
                }
            }
        }
    }
}

/// The gates the next run is for. The water turns those over, so the three
/// shut ones, or else three that lead to a board one more run can finish.
fn target(shut: u8) -> u8 {
    if shut.count_ones() == 3 {
        return shut;
    }
    let threes = || (0..32u8).filter(|t| t.count_ones() == 3);
    threes()
        .find(|t| (shut ^ t).count_ones() == 3)
        .or_else(|| threes().find(|t| matches!((shut ^ t).count_ones(), 2 | 4)))
        .unwrap_or(shut)
}

fn read_gates(block: Blocks, frame: Frame) -> Option<u8> {
    let mut shut = 0;
    // Purple, orange, blue, green, red.
    for (i, z) in [19, 18, 17, 16, 15].into_iter().enumerate() {
        if !matches!(block(frame.real([15, 56, z]))?, "air" | "cave_air" | "void_air") {
            shut |= 1 << i;
        }
    }
    Some(shut)
}

/// Which board it is, by its marker block.
fn read_pattern(block: Blocks, frame: Frame) -> Option<u8> {
    let is = |p: Pos, wanted: &str| block(frame.real(p)).is_some_and(|id| id == wanted);
    if is([14, 77, 27], "terracotta") {
        Some(0)
    } else if is([16, 78, 27], "emerald_block") {
        Some(1)
    } else if is([14, 78, 27], "diamond_block") {
        Some(2)
    } else if is([14, 78, 27], "quartz_block") {
        Some(3)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Rotation::*;

    const FRAMES: [Frame; 4] = [
        Frame { rotation: North, clay: [-138, -138] },
        Frame { rotation: South, clay: [-168, -168] },
        Frame { rotation: West, clay: [-138, -168] },
        Frame { rotation: East, clay: [-168, -138] },
    ];
    const MARKS: [(Pos, &str); 4] =
        [([14, 77, 27], "terracotta"), ([16, 78, 27], "emerald_block"), ([14, 78, 27], "diamond_block"), ([14, 78, 27], "quartz_block")];

    /// A room with a lever state each, gates and a clock.
    struct Room {
        water: Water,
        frame: Frame,
        pattern: u8,
        levers: [bool; 7],
        gates: u8,
        optimized: bool,
        done: bool,
        sneaking: bool,
        now: Instant,
    }

    impl Room {
        fn new(frame: Frame, pattern: u8, gates: u8, optimized: bool) -> Self {
            let mut r = Room { water: Water::default(), frame, pattern, levers: [false; 7], gates, optimized, done: false, sneaking: false, now: Instant::now() };
            r.see(true);
            r
        }

        fn see(&mut self, entered: bool) {
            let (frame, gates, levers, mark) = (self.frame, self.gates, self.levers, MARKS[self.pattern as usize]);
            let block = |p: Pos| {
                let shut = (0..5).any(|k| gates & (1 << k) != 0 && p == frame.real([15, 56, 19 - k]));
                let id = if p == frame.real(mark.0) { mark.1 } else if shut { "white_wool" } else { "air" };
                Some(id)
            };
            let lever = |p: Pos| LEVERS.iter().position(|l| frame.real(l.1) == p).map(|i| levers[i]);
            self.water.tick(&block, &lever, frame, entered, self.optimized, self.done, self.sneaking, self.now);
        }

        fn wait(&mut self, secs: f32) {
            self.now += Duration::from_secs_f32(secs);
            self.see(false);
        }

        /// Time passes with the water moving.
        fn flow(&mut self, secs: f32) {
            for _ in 0..(secs / 0.5).ceil() as u32 {
                self.splash([15, 60, 15]);
                self.wait(secs / (secs / 0.5).ceil());
            }
        }

        /// Water moves at a spot in room coordinates.
        fn splash(&mut self, at: Pos) {
            self.water.block_changed(self.frame, self.frame.real(at), "minecraft:water", "minecraft:water", self.now);
        }

        fn flip(&mut self, i: usize) {
            self.levers[i] = !self.levers[i];
            self.see(false);
        }

        fn tap(&mut self, i: usize) {
            self.water.clicked(self.frame, self.frame.real(LEVERS[i].1), self.now);
        }

        fn pull(&mut self, i: usize) {
            self.tap(i);
            self.flip(i);
        }

        fn labels(&self) -> Vec<(usize, String)> {
            self.water.labels(self.now)
        }

        fn says(&self, lever: usize, label: &str) -> bool {
            self.labels().iter().any(|l| l.0 == lever && l.1 == label)
        }

        /// Pulls each lever when its label says so until no step is left.
        fn follow(&mut self) {
            for _ in 0..2000 {
                if self.water.steps.is_empty() {
                    return;
                }
                let labels = self.labels();
                let ready = |wanted: &[&str]| labels.iter().find(|l| wanted.contains(&l.1.as_str())).map(|l| l.0);
                match ready(&["CLICK ME!", "CLICK AGAIN!"]).or_else(|| ready(&["CLICK LAST"]).filter(|_| labels[0].1 == "CLICK LAST")) {
                    Some(i) => self.pull(i),
                    None if self.water.opened.is_some() => self.flow(0.1),
                    None => self.wait(0.1),
                }
            }
            panic!("steps left: {:?}", self.labels());
        }

        /// The levers stand as the table for these gates says.
        fn assert_table(&self, gates: u8) {
            let slots: String = (0..5).filter(|k| gates & (1 << k) != 0).map(|k| char::from(b'0' + k)).collect();
            let set = if self.optimized { WATER_OPTIMIZED } else { WATER };
            let (.., levers) = set.iter().find(|w| w.0 == self.pattern && w.1 == slots).unwrap();
            for (i, l) in LEVERS.iter().enumerate() {
                let pulls = levers.iter().find(|x| x.0 == l.0).map_or(0, |x| x.1.len());
                assert_eq!(self.levers[i], pulls % 2 == 1, "lever {i} pattern {} {slots}", self.pattern);
            }
        }

        /// Follows one run; the server then turns its gates over.
        fn run(&mut self) {
            let gates = target(self.gates);
            self.follow();
            self.assert_table(gates);
            self.gates ^= gates;
            self.see(false);
        }
    }

    fn bits(slots: &str) -> u8 {
        slots.bytes().fold(0, |b, c| b | 1 << (c - b'0'))
    }

    /// Pattern 0, gates purple, orange and blue: gold, quartz (twice),
    /// diamond, clay and water at the start, emerald at 7.9 s.
    fn first() -> Room {
        Room::new(FRAMES[1], 0, 0b111, false)
    }

    /// Lets the water in after the other pulls of the start.
    fn start(r: &mut Room) {
        early(r);
        assert!(r.says(WATER_LEVER, "CLICK ME!"));
        r.pull(WATER_LEVER);
    }

    /// The pulls made before the water.
    fn early(r: &mut Room) {
        while let Some(i) = r.labels().iter().find(|l| l.0 != WATER_LEVER && l.1 == "CLICK ME!").map(|l| l.0) {
            r.pull(i);
        }
    }

    #[test]
    fn every_board_both_tables_every_facing() {
        assert_eq!(WATER.len(), 40);
        assert!(WATER_OPTIMIZED.iter().zip(WATER).all(|(a, b)| (a.0, a.1) == (b.0, b.1)));
        for frame in FRAMES {
            for optimized in [false, true] {
                for (pattern, slots, _) in WATER {
                    let mut r = Room::new(frame, *pattern, bits(slots), optimized);
                    assert!(r.water.pattern.is_some() && !r.water.steps.is_empty());
                    r.run();
                    assert!(r.water.solved(), "pattern {pattern} {slots}");
                }
            }
        }
    }

    #[test]
    fn the_option_is_used_until_a_lever_is_pulled() {
        let mut r = first();
        let normal = r.labels();
        r.optimized = true;
        r.see(false);
        assert!(r.water.optimized);
        assert_ne!(r.labels(), normal);
        r.pull(r.water.steps[0].lever);
        r.optimized = false;
        r.see(false);
        assert!(r.water.optimized);
    }

    #[test]
    fn a_tap_without_a_flip_changes_nothing() {
        let mut r = first();
        let before = r.labels();
        for i in 0..7 {
            r.tap(i);
        }
        r.wait(1.0);
        assert_eq!(r.labels(), before);
        assert!(r.water.opened.is_none());
    }

    #[test]
    fn a_double_pull_asks_to_click_again() {
        let mut r = first();
        r.pull(1);
        let left = r.water.steps.len();
        r.pull(1);
        r.wait(0.5);
        assert!(r.says(1, "CLICK AGAIN!"));
        assert_eq!(r.water.steps.len(), left + 1);
        r.run();
        assert!(r.water.solved());
    }

    #[test]
    fn a_refused_pull_asks_again() {
        let mut r = first();
        r.pull(1);
        r.wait(0.2);
        r.flip(1);
        r.wait(0.5);
        assert!(r.says(1, "CLICK AGAIN!"));
        r.run();
        assert!(r.water.solved());
    }

    #[test]
    fn flip_back_flip_keeps_the_step_and_the_tap_time() {
        let mut r = first();
        early(&mut r);
        let (left, tapped) = (r.water.steps.len(), r.now);
        r.tap(WATER_LEVER);
        r.wait(0.05);
        for _ in 0..3 {
            r.flip(WATER_LEVER);
            r.wait(0.1);
            assert!(!r.labels().iter().any(|l| l.1 == "CLICK AGAIN!"));
        }
        r.wait(1.0);
        assert!(!r.labels().iter().any(|l| l.1 == "CLICK AGAIN!"));
        assert_eq!(r.water.steps.len(), left - 1);
        assert_eq!(r.water.opened, Some(tapped));
    }

    #[test]
    fn a_wrong_lever_is_pulled_back() {
        let mut r = first();
        r.pull(0);
        r.wait(0.5);
        assert!(r.says(0, "CLICK AGAIN!"));
        r.run();
        assert!(r.water.solved());
    }

    #[test]
    fn water_off_right_after_opening_restarts_the_clock() {
        let mut r = first();
        start(&mut r);
        r.wait(0.3);
        r.pull(WATER_LEVER);
        r.wait(2.5);
        let again = r.now;
        r.pull(WATER_LEVER);
        assert_eq!(r.water.opened, Some(again));
        assert!(r.says(4, "7.9s"), "{:?}", r.labels());
        r.run();
        assert!(r.water.solved());
    }

    #[test]
    fn a_failed_run_is_drained_and_planned_anew() {
        let mut r = first();
        start(&mut r);
        r.follow();
        // Only two gates opened.
        r.gates = 0b100;
        r.flow(10.0);
        assert_eq!(r.labels(), [(WATER_LEVER, "WAIT".to_string())]);
        r.wait(3.1);
        assert_eq!(r.labels(), [(WATER_LEVER, "WATER OFF".to_string())]);
        r.pull(WATER_LEVER);
        assert_eq!(r.labels(), [(WATER_LEVER, "WAIT".to_string())]);
        r.flow(4.0);
        assert_eq!(r.water.status(), "waiting for the water, 1 gates shut");
        r.wait(3.1);
        assert!(r.water.opened.is_none() && !r.water.steps.is_empty());
        while r.gates != 0 {
            r.run();
            if r.gates != 0 {
                r.flow(1.0);
                r.pull(WATER_LEVER);
                r.wait(3.1);
            }
        }
        assert!(r.water.solved());
    }

    #[test]
    fn a_gate_that_shuts_again_is_spoken_of_again() {
        let mut r = first();
        start(&mut r);
        let steps = r.water.steps.len();
        r.gates = 0;
        r.see(false);
        assert!(r.labels().is_empty());
        assert_eq!(r.water.status(), "solved");
        r.flow(1.0);
        r.gates = 0b1;
        r.see(false);
        assert_eq!(r.water.steps.len(), steps);
        assert!(!r.labels().is_empty());
        while r.gates != 0 {
            r.run();
            if r.gates != 0 {
                r.flow(1.0);
                r.pull(WATER_LEVER);
                r.wait(3.1);
            }
        }
        assert!(r.labels().is_empty());
    }

    #[test]
    fn a_finished_puzzle_stays_silent() {
        let mut r = first();
        r.done = true;
        r.pull(0);
        r.wait(20.0);
        assert!(r.labels().is_empty());
        assert_eq!(r.water.status(), "solved");
    }

    #[test]
    fn a_gate_turning_before_the_water_changes_the_plan() {
        let mut r = first();
        r.gates = 0b1011;
        r.see(false);
        assert_eq!(r.water.planned, 0b1011);
        r.run();
        assert!(r.water.solved());
    }

    #[test]
    fn water_in_another_room_does_not_count() {
        for frame in FRAMES {
            let mut r = Room::new(frame, 0, 0b111, false);
            r.splash([40, 60, 15]);
            r.splash([15, 60, -5]);
            assert!(r.water.moved.is_none());
            r.splash([0, 60, 30]);
            assert!(r.water.moved.is_some());
        }
    }

    #[test]
    fn a_started_room_is_put_back_first() {
        let mut r = first();
        r.water = Water::default();
        (r.levers[1], r.levers[3], r.levers[WATER_LEVER], r.gates) = (true, true, true, 0b11);
        r.see(true);
        // Whoever started it may still be at it.
        r.flow(20.0);
        r.flip(2);
        r.wait(11.0);
        assert_eq!(r.labels(), [(WATER_LEVER, "WAIT".to_string())]);
        assert_eq!(r.water.status(), "somebody started it, 2 gates shut");
        r.flip(2);
        r.wait(12.0);
        let back = |i| (i, "PUT BACK".to_string());
        assert_eq!(r.labels(), [back(WATER_LEVER), back(1), back(3)]);
        assert_eq!(r.water.status(), "put the levers back, 2 gates shut");
        r.flip(WATER_LEVER);
        // Draining does not hide what is left to do.
        r.flow(2.0);
        assert_eq!(r.labels(), [back(1), back(3)]);
        r.flip(1);
        r.flip(3);
        r.wait(3.0);
        assert!(r.water.pattern.is_some());
        while r.gates != 0 {
            r.run();
            if r.gates != 0 {
                r.flow(1.0);
                r.pull(WATER_LEVER);
                r.wait(3.1);
            }
        }
        assert!(r.water.solved());
    }

    #[test]
    fn five_open_gates_are_not_solved() {
        let mut r = first();
        r.water = Water::default();
        r.gates = 0;
        r.see(true);
        assert!(r.labels().is_empty() && !r.water.solved());
        r.gates = 0b111;
        r.see(false);
        assert!(r.water.pattern.is_some() && !r.labels().is_empty());
    }

    #[test]
    fn sneaking_is_told_instead_of_a_click() {
        let mut r = first();
        r.sneaking = true;
        r.see(false);
        assert!(r.says(1, "STOP SNEAKING") && r.says(4, "7.9s"));
        assert!(!r.says(1, "CLICK ME!"));
    }

    #[test]
    fn a_pulled_lever_cannot_be_misread_as_another_board() {
        let mut r = first();
        r.water = Water::default();
        r.levers[1] = true;
        // The lever shows another board's marker.
        r.pattern = 2;
        r.see(true);
        r.wait(12.0);
        assert_eq!(r.labels(), [(1, "PUT BACK".to_string())]);
        r.pattern = 0;
        r.flip(1);
        assert_eq!(r.water.pattern, Some(0));
        r.run();
        assert!(r.water.solved());
    }

    #[test]
    fn the_first_player_sees_the_gates_shut() {
        for left in [false, true] {
            let mut r = first();
            r.water = Water::default();
            r.gates = 0;
            r.see(true);
            r.levers[1] = true;
            if left {
                r.see(true);
                r.gates = 0b111;
                r.see(true);
            } else {
                r.gates = 0b111;
                r.see(false);
            }
            // Coming back does not count as being first.
            assert_eq!(r.water.pattern.is_some(), !left);
        }
    }

    #[test]
    fn every_gate_state_ends_in_three_runs() {
        for state in 1..32u8 {
            let mut left = state;
            let mut runs = 0;
            while left != 0 {
                assert_eq!(target(left).count_ones(), 3);
                left ^= target(left);
                runs += 1;
                assert!(runs <= 3, "{state}");
            }
        }
    }

    #[test]
    fn a_teammate_pulls_without_a_tap() {
        let mut r = first();
        let left = r.water.steps.len();
        r.flip(1);
        assert_eq!(r.water.steps.len(), left - 1);
        r.wait(1.0);
        let now = r.now;
        r.flip(WATER_LEVER);
        assert_eq!(r.water.opened, Some(now));
    }

    #[test]
    fn coming_back_in_the_middle_of_a_run() {
        let mut r = first();
        start(&mut r);
        r.splash([15, 60, 15]);
        let left = r.water.steps.len();
        // A teammate makes the 7.9 s pull while we are away.
        r.levers[4] = !r.levers[4];
        r.now += Duration::from_secs(20);
        r.see(true);
        assert_eq!(r.water.steps.len(), left - 1);
        assert!(!r.says(WATER_LEVER, "WATER OFF"));
        r.wait(3.1);
        assert!(r.water.opened.is_some());
    }

    #[test]
    fn a_last_pull_after_still_water_gives_no_water_off() {
        let mut r = first();
        start(&mut r);
        r.wait(7.9);
        r.pull(4);
        r.flow(1.0);
        r.wait(8.0);
        r.pull(2);
        assert!(r.water.steps.is_empty());
        assert_eq!(r.labels(), [(WATER_LEVER, "WAIT".to_string())]);
        r.wait(2.9);
        assert!(!r.says(WATER_LEVER, "WATER OFF"));
        r.wait(0.2);
        assert!(r.says(WATER_LEVER, "WATER OFF"));
        // Water that moves after all takes the words back.
        r.splash([15, 60, 15]);
        assert!(!r.says(WATER_LEVER, "WATER OFF"));
        r.wait(3.1);
        assert!(r.says(WATER_LEVER, "WATER OFF"));
    }

    /// Every board: the water rests from each pull until the next one is due.
    /// Only with the source shut in the middle of a run does it keep draining.
    #[test]
    fn a_resting_board_is_never_given_up_while_pulls_are_left() {
        for optimized in [false, true] {
            for (pattern, slots, _) in WATER {
                let mut r = Room::new(FRAMES[0], *pattern, bits(slots), optimized);
                let what = format!("optimized {optimized} pattern {pattern} {slots}");
                start_any(&mut r);
                let opened = r.water.opened;
                while !r.water.steps.is_empty() {
                    let (left, next) = (r.water.steps.len(), r.water.steps[0]);
                    assert_eq!(next.kind, Kind::Pull, "{what}");
                    while r.water.elapsed(r.now) < next.time {
                        let secs = (next.time - r.water.elapsed(r.now)).min(0.25) + 0.001;
                        if r.levers[WATER_LEVER] {
                            r.wait(secs);
                        } else {
                            r.flow(secs);
                        }
                        assert!(!r.says(WATER_LEVER, "WATER OFF"), "{what}: {:?}", r.labels());
                        assert_eq!((r.water.opened, r.water.steps.len()), (opened, left), "{what}");
                    }
                    r.pull(next.lever);
                    assert!(!r.says(next.lever, "WATER OFF"), "{what} after {} s", next.time);
                    assert_eq!((r.water.opened, r.water.steps.len()), (opened, left - 1), "{what} after {} s", next.time);
                    // The water starts to move a moment later.
                    r.splash([15, 60, 15]);
                }
                r.assert_table(bits(slots));
            }
        }
    }

    /// The pulls of the start, then the water, on boards where it is not last.
    fn start_any(r: &mut Room) {
        while r.water.steps.first().is_some_and(|s| s.time == 0.0 && s.lever != WATER_LEVER) {
            r.pull(r.water.steps[0].lever);
        }
        // Two levers may share a time: the water goes last.
        while let Some(i) = r.water.steps.iter().find(|s| s.time == 0.0 && s.lever != WATER_LEVER).map(|s| s.lever) {
            r.pull(i);
        }
        r.pull(WATER_LEVER);
        r.splash([15, 60, 15]);
    }

    #[test]
    fn water_let_in_while_away_is_somebody_elses_run() {
        let mut r = first();
        early(&mut r);
        r.levers[WATER_LEVER] = true;
        r.now += Duration::from_secs(10);
        r.see(true);
        assert!(r.water.pattern.is_none());
        assert_eq!(r.labels(), [(WATER_LEVER, "WAIT".to_string())]);
        r.wait(12.0);
        assert!(r.says(WATER_LEVER, "PUT BACK"), "{:?}", r.labels());
    }

    #[test]
    fn an_option_switched_after_a_pull_is_used_by_the_next_run() {
        let mut r = first();
        start(&mut r);
        r.optimized = true;
        r.flow(1.0);
        r.pull(WATER_LEVER);
        assert!(!r.water.optimized);
        r.wait(3.1);
        assert!(r.water.opened.is_none() && r.water.optimized);
    }

    #[test]
    fn only_a_board_with_nothing_on_it_is_lost() {
        let r = first();
        assert!(r.water.may_show() && r.water.recognised() && !r.water.lost(r.now));
        // No marker block we know, all levers off, gates shut.
        let mut r = first();
        r.water = Water::default();
        let frame = r.frame;
        let block = |p: Pos| Some(if p == frame.real([15, 56, 19]) { "white_wool" } else { "air" });
        r.water.tick(&block, &|_| Some(false), frame, true, false, false, false, r.now);
        assert!(!r.water.may_show() && r.water.labels(r.now).is_empty());
        assert!(!r.water.recognised() && r.water.lost(r.now));
        // Somebody else's board says WAIT, which is not nothing.
        let mut r = first();
        r.water = Water::default();
        r.levers[1] = true;
        r.see(true);
        assert!(r.water.may_show() && !r.water.lost(r.now));
    }

    #[test]
    fn no_water_off_while_water_moves() {
        let mut r = first();
        start(&mut r);
        r.follow();
        r.flow(30.0);
        assert_eq!(r.labels(), [(WATER_LEVER, "WAIT".to_string())]);
    }
}
