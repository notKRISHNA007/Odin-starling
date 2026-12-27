//! Wrong-click blocking. A tap is left alone or dropped: nothing here makes,
//! keeps, repeats or moves a click.
use crate::terminals::{self, Kind, Mark, Stack};
use std::time::{Duration, Instant};

/// How long a click the server has not answered counts as done (Odin).
const CONFIRM: Duration = Duration::from_millis(600);
/// The last click is not taken this soon after a terminal opens (Odin).
const FINAL: Duration = Duration::from_millis(350);
const RUBIX: [&str; 5] = ["orange", "yellow", "green", "blue", "red"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub block_terms: bool,
    pub block_align: bool,
    pub block_simon: bool,
    pub block_start: bool,
    /// Start button presses allowed in the first round.
    pub starts: u8,
}

impl Default for Config {
    fn default() -> Self {
        Self { block_terms: false, block_align: false, block_simon: false, block_start: false, starts: 4 }
    }
}

impl Config {
    pub fn step(&mut self, up: bool) {
        self.starts = if up { self.starts + 1 } else { self.starts - 1 }.clamp(1, 10);
    }

    pub fn serialize(self) -> String {
        format!("clicks\t{}\n", self.starts)
    }

    pub fn load(&mut self, data: &str) {
        let starts = data.lines().find_map(|l| l.strip_prefix("clicks\t")?.parse::<u8>().ok());
        if let Some(starts) = starts {
            self.starts = starts.clamp(1, 10);
        }
    }
}

struct Pending {
    slot: usize,
    right: bool,
    before: Stack,
    at: Instant,
}

fn same(a: &Stack, b: &Stack) -> bool {
    a.id == b.id && a.count == b.count && a.glint == b.glint
}

/// What is known about the terminal being solved. It lives on while the server
/// reopens the window after a click.
#[derive(Default)]
pub struct Guard {
    pub title: String,
    opened: Option<Instant>,
    seen: Option<Instant>,
    /// The window when nothing was last on the cursor: with an item there, the
    /// window shows this client's own guess.
    settled: Vec<Stack>,
    pending: Vec<Pending>,
    /// Still too early for the last click.
    early: bool,
}

impl Guard {
    /// Each look at the window. Clicks the server has answered, and lost ones,
    /// are forgotten. True when what may be tapped can have changed.
    pub fn see(&mut self, title: &str, slots: &[Stack], holding: bool, now: Instant) -> bool {
        let mut changed = false;
        if self.title != title || self.seen.is_none_or(|t| now.duration_since(t) > Duration::from_secs(1)) {
            *self = Self { title: title.into(), opened: Some(now), ..Self::default() };
            changed = true;
        }
        self.seen = Some(now);
        if !holding && self.settled != slots {
            self.settled = slots.to_vec();
            changed = true;
        }
        let early = self.opened.is_some_and(|t| now.duration_since(t) < FINAL);
        changed |= std::mem::replace(&mut self.early, early) != early;
        let waiting = self.pending.len();
        let settled = &self.settled;
        self.pending.retain(|p| {
            now.duration_since(p.at) < CONFIRM && settled.get(p.slot).is_none_or(|s| same(s, &p.before))
        });
        changed || self.pending.len() != waiting
    }

    /// The slots that take no tap with either button, one bit each. The window
    /// is solved once.
    pub fn wrong(&self, kind: &Kind, goal: &mut Option<usize>, now: Instant) -> u64 {
        let Some(view) = self.view(kind, goal) else { return 0 };
        (0..kind.size())
            .filter(|&slot| !self.fits(kind, &view, slot, false, now) && !self.fits(kind, &view, slot, true, now))
            .fold(0, |bits, slot| bits | 1 << slot)
    }

    /// The window as it will be once the sent clicks are answered, and what
    /// is left to click. None when that cannot be told.
    fn view(&self, kind: &Kind, goal: &mut Option<usize>) -> Option<(Vec<Stack>, Vec<Mark>)> {
        let mut now = self.settled.get(..kind.size())?.to_vec();
        // Items still loading.
        if now.iter().any(|s| s.id.is_empty()) {
            return None;
        }
        let has = |id: &str| now.iter().any(|s| s.id == id);
        if *kind == Kind::Melody && !(has("magenta_stained_glass_pane") && has("lime_stained_glass_pane")) {
            return None;
        }
        for p in &self.pending {
            let Some(stack) = now.get_mut(p.slot) else { continue };
            if *kind == Kind::Rubix {
                let color = stack.id.strip_suffix("_stained_glass_pane");
                if let Some(at) = color.and_then(|c| RUBIX.iter().position(|r| *r == c)) {
                    let next = (at + if p.right { 4 } else { 1 }) % 5;
                    stack.id = format!("{}_stained_glass_pane", RUBIX[next]);
                }
            } else {
                *stack = Stack { id: "done".into(), name: String::new(), count: stack.count, glint: true };
            }
        }
        let marks = terminals::solve(kind, &now, goal);
        (!marks.is_empty() || !self.pending.is_empty()).then_some((now, marks))
    }

    /// Whether a tap on `slot` may go through. Anything unsure may.
    pub fn allows(&self, kind: &Kind, goal: &mut Option<usize>, slot: usize, right: bool, now: Instant) -> bool {
        self.view(kind, goal).is_none_or(|view| self.fits(kind, &view, slot, right, now))
    }

    fn fits(&self, kind: &Kind, (view, marks): &(Vec<Stack>, Vec<Mark>), slot: usize, right: bool, now: Instant) -> bool {
        let good = match kind {
            Kind::Numbers => marks.first().is_some_and(|m| m.0 == slot),
            // The mark's number says which way: below zero is a right click.
            Kind::Rubix => marks.iter().any(|m| m.0 == slot && m.2.as_ref().is_some_and(|n| n.starts_with('-') == right)),
            // The button of the row in play, marked only while the pane is in the column.
            Kind::Melody => marks.iter().any(|m| m.0 == slot) && view[slot].id == "lime_terracotta",
            _ => marks.iter().any(|m| m.0 == slot),
        };
        let last = if *kind == Kind::Melody { slot == 34 } else { marks.len() == 1 };
        good && !(last && self.opened.is_some_and(|t| now.duration_since(t) < FINAL))
    }

    /// A tap that was passed on.
    pub fn clicked(&mut self, slot: usize, right: bool, now: Instant) {
        if let Some(before) = self.settled.get(slot).filter(|s| !s.id.is_empty()) {
            self.pending.push(Pending { slot, right, before: before.clone(), at: now });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(id: &str, count: u32) -> Stack {
        Stack { id: id.into(), name: id.replace('_', " "), count, glint: false }
    }

    fn pane(color: &str) -> Stack {
        stack(&format!("{color}_stained_glass_pane"), 1)
    }

    fn window(kind: &Kind, set: &[(usize, Stack)]) -> Vec<Stack> {
        let mut slots = vec![pane("black"); kind.size()];
        for (i, s) in set {
            slots[*i] = s.clone();
        }
        slots
    }

    /// A guard that opened long enough ago for the last click.
    fn seen(title: &str, slots: &[Stack]) -> (Guard, Instant) {
        let start = Instant::now();
        let mut guard = Guard::default();
        guard.see(title, slots, false, start);
        let now = start + Duration::from_millis(400);
        guard.see(title, slots, false, now);
        (guard, now)
    }

    /// Whether a tap would pass, with the window as last seen.
    fn ask(guard: &Guard, kind: &Kind, slot: usize, right: bool, now: Instant) -> bool {
        guard.allows(kind, &mut None, slot, right, now)
    }

    #[test]
    fn panes_starts_and_select() {
        let item = |name: &str, glint| Stack { id: "x".into(), name: name.into(), count: 1, glint };
        let cases = [
            (Kind::Panes, pane("red"), pane("lime")),
            (Kind::Starts('a'), item("Apple", false), item("Apple", true)),
            (Kind::Select("red".into()), item("Red Wool", false), item("Blue Wool", false)),
        ];
        for (kind, right, wrong) in cases {
            let slots = window(&kind, &[(11, right.clone()), (12, wrong), (13, right)]);
            let (mut guard, now) = seen("t", &slots);
            assert!(ask(&guard, &kind, 11, false, now), "{kind:?}");
            assert!(ask(&guard, &kind, 11, true, now), "{kind:?}");
            assert!(!ask(&guard, &kind, 12, false, now), "{kind:?}");
            assert!(!ask(&guard, &kind, 0, false, now), "{kind:?}");
            // Clicked and not answered: done. The client has picked the item up.
            guard.clicked(11, false, now);
            let mut picked = slots.clone();
            picked[11] = Stack::default();
            guard.see("t", &picked, true, now);
            assert!(!ask(&guard, &kind, 11, false, now), "{kind:?}");
            assert!(ask(&guard, &kind, 13, false, now), "{kind:?}");
            assert!(!ask(&guard, &kind, 12, false, now), "{kind:?}");
            // Lost: after 600 ms it can be clicked again.
            let later = now + Duration::from_millis(600);
            guard.see("t", &slots, false, later);
            assert!(ask(&guard, &kind, 11, false, later), "{kind:?}");
        }
    }

    #[test]
    fn numbers_in_order() {
        let kind = Kind::Numbers;
        let slots = window(&kind, &[(10, stack("red_stained_glass_pane", 2)), (11, stack("red_stained_glass_pane", 1)), (12, stack("red_stained_glass_pane", 3))]);
        let (mut guard, now) = seen("n", &slots);
        assert!(ask(&guard, &kind, 11, false, now));
        assert!(!ask(&guard, &kind, 10, false, now));
        guard.clicked(11, false, now);
        assert!(!ask(&guard, &kind, 11, false, now));
        assert!(ask(&guard, &kind, 10, false, now));
        assert!(!ask(&guard, &kind, 12, false, now));
        // The server's answer ends the wait.
        let mut done = slots.clone();
        done[11] = stack("lime_stained_glass_pane", 1);
        guard.see("n", &done, false, now);
        assert!(guard.pending.is_empty());
        assert!(ask(&guard, &kind, 10, false, now));
    }

    #[test]
    fn rubix_only_the_right_way() {
        let kind = Kind::Rubix;
        let cells: Vec<usize> = (1..4).flat_map(|r| (3..6).map(move |c| r * 9 + c)).collect();
        let mut set: Vec<(usize, Stack)> = cells.iter().map(|&i| (i, pane("green"))).collect();
        set[0].1 = pane("yellow"); // one left click
        set[1].1 = pane("blue"); // one right click
        set[2].1 = pane("orange"); // two left clicks
        let slots = window(&kind, &set);
        let (mut guard, now) = seen("r", &slots);
        let mut goal = None;
        assert!(guard.allows(&kind, &mut goal, cells[0], false, now));
        assert!(!guard.allows(&kind, &mut goal, cells[0], true, now));
        assert!(guard.allows(&kind, &mut goal, cells[1], true, now));
        assert!(!guard.allows(&kind, &mut goal, cells[1], false, now));
        assert!(!guard.allows(&kind, &mut goal, cells[3], false, now));
        // Two clicks needed: two are taken, not three.
        for _ in 0..2 {
            assert!(guard.allows(&kind, &mut goal, cells[2], false, now));
            guard.clicked(cells[2], false, now);
        }
        assert!(!guard.allows(&kind, &mut goal, cells[2], false, now));
    }

    fn melody(at: usize) -> Vec<Stack> {
        let mut set = vec![(3, pane("magenta")), (39, pane("magenta")), (9 + at, pane("lime"))];
        set.extend([(16, stack("lime_terracotta", 1)), (25, stack("red_terracotta", 1)), (34, stack("red_terracotta", 1))]);
        window(&Kind::Melody, &set)
    }

    #[test]
    fn melody_only_when_on() {
        let kind = Kind::Melody;
        let off = melody(2);
        let (mut guard, now) = seen("m", &off);
        assert!(!ask(&guard, &kind, 16, false, now));
        assert!(!ask(&guard, &kind, 3, false, now));
        let on = melody(3);
        guard.see("m", &on, false, now);
        assert!(ask(&guard, &kind, 16, false, now));
        assert!(!ask(&guard, &kind, 25, false, now));
        guard.clicked(16, false, now);
        assert!(!ask(&guard, &kind, 16, false, now));
        // No moving pane to be seen: unsure.
        let mut blind = on.clone();
        blind[12] = pane("white");
        guard.see("m", &blind, false, now);
        assert!(ask(&guard, &kind, 16, false, now));
    }

    #[test]
    fn unsure_lets_the_tap_through() {
        for kind in [Kind::Panes, Kind::Rubix, Kind::Numbers, Kind::Starts('a'), Kind::Select("red".into()), Kind::Melody] {
            let mut loading = window(&kind, &[]);
            loading[20] = Stack::default();
            let (guard, now) = seen("u", &loading);
            assert!(ask(&guard, &kind, 11, false, now), "{kind:?}");
            // Nothing recognised either, or a short window.
            let strange = window(&kind, &[]);
            for slots in [&strange[..], &strange[..20]] {
                let (guard, now) = seen("u", slots);
                assert!(ask(&guard, &kind, 11, false, now), "{kind:?}");
            }
        }
    }

    #[test]
    fn the_last_click_waits_after_opening() {
        let slots = window(&Kind::Panes, &[(11, pane("red"))]);
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let mut guard = Guard::default();
        guard.see("t", &slots, false, start);
        assert!(!ask(&guard, &Kind::Panes, 11, false, after(349)));
        assert!(ask(&guard, &Kind::Panes, 11, false, after(350)));
        // A reopened window of the same terminal keeps the opening time.
        guard.see("t", &slots, false, after(400));
        assert!(ask(&guard, &Kind::Panes, 11, false, after(400)));
        // Another one, or the same much later, is a new opening.
        guard.see("t", &slots, false, after(5000));
        assert!(!ask(&guard, &Kind::Panes, 11, false, after(5000)));
    }

    #[test]
    fn settings_are_kept_within_range() {
        let mut c = Config::default();
        for _ in 0..20 {
            c.step(true);
        }
        let mut back = Config::default();
        back.load(&c.serialize());
        assert_eq!(back.starts, 10);
        back.load("clicks\t0\n");
        assert_eq!(back.starts, 1);
    }
    #[test]
    fn the_wrong_slots_are_worked_out_in_one_go() {
        let kind = Kind::Panes;
        let slots = window(&kind, &[(11, pane("red")), (12, pane("lime")), (13, pane("red"))]);
        let (mut guard, now) = seen("p", &slots);
        let bits = guard.wrong(&kind, &mut None, now);
        for slot in 0..kind.size() {
            assert_eq!(bits >> slot & 1 == 1, !guard.allows(&kind, &mut None, slot, false, now), "{slot}");
        }
        assert!(bits >> 12 & 1 == 1 && bits >> 11 & 1 == 0 && bits >> kind.size() == 0);
        // Nothing new: nothing to solve again.
        let later = now + Duration::from_millis(400);
        assert!(!guard.see("p", &slots, false, later));
        // Opened just now, then late enough for the last click: solve again.
        let mut fresh = Guard::default();
        assert!(fresh.see("p", &slots, false, now));
        assert!(!fresh.see("p", &slots, false, now + Duration::from_millis(349)));
        assert!(fresh.see("p", &slots, false, now + Duration::from_millis(350)));
        assert!(!guard.see("p", &slots, false, later + Duration::from_millis(16)));
        guard.clicked(11, false, later);
        assert!(!guard.see("p", &slots, false, later + Duration::from_millis(32)));
        assert!(guard.see("p", &slots, false, later + Duration::from_millis(700)), "the click was lost");
    }

}
