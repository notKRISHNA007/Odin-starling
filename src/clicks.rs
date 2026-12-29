//! Wrong-click blocking and the custom terminal screen. A tap is passed on to
//! the slot it was on, or dropped: never repeated, kept or moved.
use crate::draw::{AQUA, GOLD, GREEN, RED, WHITE};
use crate::terminals::{self, Kind, Mark, Stack};
use mod_api::{ContainerClickRequest, DrawContext};
use std::time::{Duration, Instant};

/// How long a click the server has not answered counts as done (Odin).
const CONFIRM: Duration = Duration::from_millis(600);
/// The last click is not taken this soon after a terminal opens (Odin).
const FINAL: Duration = Duration::from_millis(350);
const RUBIX: [&str; 5] = ["orange", "yellow", "green", "blue", "red"];
/// The bar with the terminal's name, the panel's edge and the space between squares.
const HEAD: f32 = 11.0;
const PAD: f32 = 3.0;
const GAP: f32 = 2.0;
/// "Terminal size": name and largest square.
pub const SIZES: [(&str, f32); 3] = [("Small", 24.0), ("Medium", 32.0), ("Large", 44.0)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub block_terms: bool,
    pub block_align: bool,
    pub block_simon: bool,
    pub block_start: bool,
    /// Start button presses allowed in the first round.
    pub starts: u8,
    /// "Terminal look": the custom screen in place of the overlay.
    pub term_gui: bool,
    pub size: u8,
}

impl Default for Config {
    fn default() -> Self {
        Self { block_terms: false, block_align: false, block_simon: false, block_start: false, starts: 4, term_gui: false, size: 1 }
    }
}

impl Config {
    pub fn step(&mut self, up: bool) {
        self.starts = if up { self.starts + 1 } else { self.starts - 1 }.clamp(1, 10);
    }

    pub fn step_size(&mut self, up: bool) {
        self.size = if up { self.size + 1 } else { self.size.saturating_sub(1) }.min(2);
    }

    pub fn cell(self) -> f32 {
        SIZES[usize::from(self.size.min(2))].1
    }

    pub fn serialize(self) -> String {
        format!("clicks\t{}\t{}\n", self.starts, self.size)
    }

    pub fn load(&mut self, data: &str) {
        let Some(line) = data.lines().find_map(|l| l.strip_prefix("clicks\t")) else { return };
        let mut values = line.split('\t').map(|v| v.parse::<u8>().ok());
        if let Some(starts) = values.next().flatten() {
            self.starts = starts.clamp(1, 10);
        }
        if let Some(size) = values.next().flatten() {
            self.size = size.min(2);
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

/// Where one click takes a Rubix pane. None for anything else.
fn turned(id: &str, right: bool) -> Option<String> {
    let color = id.strip_suffix("_stained_glass_pane")?;
    let at = RUBIX.iter().position(|r| *r == color)?;
    Some(format!("{}_stained_glass_pane", RUBIX[(at + if right { 4 } else { 1 }) % 5]))
}

/// How many of the oldest clicks waiting on `slot` led to `new`. One, unless a
/// Rubix pane was turned by more.
fn clicks_seen(pending: &[Pending], slot: usize, new: &Stack) -> usize {
    let mut clicks = pending.iter().filter(|p| p.slot == slot).peekable();
    let Some(mut id) = clicks.peek().map(|p| p.before.id.clone()) else { return 1 };
    for (n, p) in clicks.enumerate() {
        let Some(next) = turned(&id, p.right) else { break };
        if next == new.id {
            return n + 1;
        }
        id = next;
    }
    1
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
    /// Slots that have held a golden apple without a glint.
    apples: Vec<usize>,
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
            for (i, s) in slots.iter().enumerate() {
                if !s.glint && s.id.ends_with("golden_apple") && !self.apples.contains(&i) {
                    self.apples.push(i);
                }
            }
        }
        let early = self.opened.is_some_and(|t| now.duration_since(t) < FINAL);
        changed |= std::mem::replace(&mut self.early, early) != early;
        let waiting = self.pending.len();
        self.pending.retain(|p| now.duration_since(p.at) < CONFIRM);
        self.answered();
        changed || self.pending.len() != waiting
    }

    /// A golden apple that was chosen: "What starts with" marks one with a
    /// glint too, so only one that got its glint here is known to be done.
    /// Seen in the window itself, so it also holds when no click is counted.
    pub fn chosen(&self, slot: usize) -> bool {
        self.apples.contains(&slot) && self.settled.get(slot).is_some_and(|s| s.glint)
    }

    /// Forgets the clicks the window now shows. Several can wait on one slot,
    /// and the server answers them one at a time, oldest first.
    fn answered(&mut self) {
        let mut i = 0;
        while let Some(p) = self.pending.get(i) {
            // An empty slot is a window still loading, not an answer.
            let new = self.settled.get(p.slot).filter(|s| !s.id.is_empty() && !same(s, &p.before));
            let Some(new) = new.cloned() else {
                i += 1;
                continue;
            };
            let slot = p.slot;
            let mut done = clicks_seen(&self.pending[i..], slot, &new);
            self.pending.retain_mut(|p| {
                if p.slot != slot {
                    return true;
                }
                if done > 0 {
                    done -= 1;
                    return false;
                }
                // Still on its way: counted from what is there now.
                p.before = new.clone();
                true
            });
        }
    }

    /// The slots that take no tap with either button, one bit each. The window
    /// is solved once.
    pub fn wrong(&self, kind: &Kind, goal: &mut Option<usize>, now: Instant) -> u64 {
        let Some(view) = self.view(kind, goal, false) else { return 0 };
        (0..kind.size())
            .filter(|&slot| !self.fits(kind, &view, slot, false, now) && !self.fits(kind, &view, slot, true, now))
            .fold(0, |bits, slot| bits | 1 << slot)
    }

    /// What `slot` held when the pointer was last empty.
    pub fn settled(&self, slot: usize) -> Stack {
        self.settled.get(slot).cloned().unwrap_or_default()
    }

    /// A tap on `slot` was passed on and nothing has come back yet.
    pub fn waiting(&self, slot: usize) -> bool {
        self.pending.iter().any(|p| p.slot == slot)
    }

    /// The window as it will be once the sent clicks are answered, and what
    /// is left to click. None when that cannot be told. `left` counts Rubix
    /// in left clicks only.
    pub fn view(&self, kind: &Kind, goal: &mut Option<usize>, left: bool) -> Option<(Vec<Stack>, Vec<Mark>)> {
        let mut now = self.settled.get(..kind.size())?.to_vec();
        // Items still loading.
        if now.iter().any(|s| s.id.is_empty()) {
            return None;
        }
        let has = |id: &str| now.iter().any(|s| s.id == id);
        if *kind == Kind::Melody && !(has("magenta_stained_glass_pane") && has("lime_stained_glass_pane")) {
            return None;
        }
        let done = |count| Stack { id: "done".into(), name: String::new(), count, glint: true };
        for (i, stack) in now.iter_mut().enumerate() {
            if self.chosen(i) {
                *stack = done(stack.count);
            }
        }
        for p in &self.pending {
            let Some(stack) = now.get_mut(p.slot) else { continue };
            if *kind == Kind::Rubix {
                if let Some(next) = turned(&stack.id, p.right) {
                    stack.id = next;
                }
            } else if *kind != Kind::Melody {
                // Melody's button stays as it is: the title counts rows by it.
                *stack = done(stack.count);
            }
        }
        let marks = if left && *kind == Kind::Rubix {
            terminals::solve_left(&now, goal)
        } else {
            terminals::solve(kind, &now, goal)
        };
        (!marks.is_empty() || !self.pending.is_empty()).then_some((now, marks))
    }

    /// Whether a tap on `slot` may go through. Anything unsure may.
    pub fn allows(&self, kind: &Kind, goal: &mut Option<usize>, slot: usize, right: bool, now: Instant) -> bool {
        self.view(kind, goal, false).is_none_or(|view| self.fits(kind, &view, slot, right, now))
    }

    /// Odin's rule, on a window that was understood.
    fn fits(&self, kind: &Kind, (view, marks): &(Vec<Stack>, Vec<Mark>), slot: usize, right: bool, now: Instant) -> bool {
        let good = match kind {
            Kind::Numbers => marks.first().is_some_and(|m| m.0 == slot),
            // The mark's number says which way: below zero is a right click.
            Kind::Rubix => marks.iter().any(|m| m.0 == slot && m.2.as_ref().is_some_and(|n| n.starts_with('-') == right)),
            // The button of the row in play, marked only while the pane is in the column.
            Kind::Melody => {
                !self.waiting(slot) && marks.iter().any(|m| m.0 == slot) && view[slot].id == "lime_terracotta"
            }
            _ => marks.iter().any(|m| m.0 == slot),
        };
        let last = if *kind == Kind::Melody { slot == 34 } else { marks.len() == 1 };
        good && !(last && self.opened.is_some_and(|t| now.duration_since(t) < FINAL))
    }

    /// A tap on a square of the custom screen: the click to send, if that
    /// square is one to press and everything a click needs was read.
    pub fn press(
        &mut self,
        kind: &Kind,
        goal: &mut Option<usize>,
        slot: usize,
        window: Option<i64>,
        state_id: Option<i32>,
        cursor_empty: bool,
        now: Instant,
    ) -> Option<ContainerClickRequest> {
        let (Some(window), Some(state_id), true) = (window, state_id, cursor_empty) else { return None };
        let view = self.view(kind, goal, true)?;
        if self.waiting(slot) || !self.fits(kind, &view, slot, false, now) {
            return None;
        }
        self.clicked(slot, false, now);
        Some(request(window, state_id, slot))
    }

    /// A passed on tap that could not be sent.
    pub fn unsent(&mut self) {
        self.pending.pop();
    }

    /// A tap that was passed on.
    pub fn clicked(&mut self, slot: usize, right: bool, now: Instant) {
        if let Some(before) = self.settled.get(slot).filter(|s| !s.id.is_empty()) {
            self.pending.push(Pending { slot, right, before: before.clone(), at: now });
        }
    }
}

/// The one click the custom screen sends: a middle click, which 1.8 clients
/// sent for "pick block" in any chest and Odin sends today. Outside creative
/// it moves nothing, so there is no predicted change and nothing on the cursor.
pub fn request(container_id: i64, state_id: i32, slot: usize) -> ContainerClickRequest {
    ContainerClickRequest {
        container_id,
        state_id: i64::from(state_id),
        slot: slot as i32,
        button: 2,
        click_type: 3,
        changed_slots: Vec::new(),
        carried: None,
    }
}

/// The window number out of a menu handle's debug text, the only place a
/// client can read it. None for anything unexpected.
pub fn window_of(debug: &str) -> Option<i64> {
    let digits: String = debug.rsplit_once("window: ")?.1.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|n| (1..=127).contains(n))
}

/// The part of the window a terminal uses: first row and column, rows, columns.
fn region(kind: &Kind) -> [usize; 4] {
    match kind {
        Kind::Panes => [1, 2, 3, 5],
        Kind::Rubix => [1, 3, 3, 3],
        Kind::Numbers => [1, 1, 2, 7],
        Kind::Starts(_) => [1, 1, 3, 7],
        Kind::Select(_) => [1, 1, 4, 7],
        Kind::Melody => [0, 1, 5, 7],
    }
}

/// Whether every mark has a square on the custom screen.
pub fn shows_all(kind: &Kind, marks: &[Mark]) -> bool {
    let [row, col, rows, cols] = region(kind);
    marks.iter().all(|m| (row..row + rows).contains(&(m.0 / 9)) && (col..col + cols).contains(&(m.0 % 9)))
}

#[derive(Clone)]
pub struct Layout {
    pub panel: [f32; 4],
    /// Window slot and where its square is.
    pub squares: Vec<(usize, [f32; 4])>,
}

impl Layout {
    /// The slot of the square under `at`. None between and outside them.
    pub fn slot_at(&self, at: [f32; 2]) -> Option<usize> {
        self.squares.iter().find(|s| crate::ui::contains(s.1, at)).map(|s| s.0)
    }
}

/// The panel for a screen of this size, squares no larger than `most`. None if
/// it cannot fit.
pub fn layout(kind: &Kind, [width, height]: [f32; 2], most: f32) -> Option<Layout> {
    let [row, col, rows, cols] = region(kind);
    let fit = |space: f32, count: usize| ((space - (count - 1) as f32 * GAP) / count as f32).floor();
    let cell = most.min(fit(width - 2.0 * PAD, cols)).min(fit(height - HEAD - 2.0 * PAD, rows));
    if cell < 8.0 {
        return None;
    }
    let span = |count: usize| count as f32 * (cell + GAP) - GAP;
    let (w, h) = (span(cols).max(150.0_f32.min(width - 2.0 * PAD)), span(rows));
    let panel = [((width - w) / 2.0 - PAD).floor(), ((height - h - HEAD) / 2.0 - PAD).floor(), w + 2.0 * PAD, h + HEAD + 2.0 * PAD];
    let left = ((width - span(cols)) / 2.0).floor();
    let top = panel[1] + PAD + HEAD;
    let squares = (0..rows * cols)
        .map(|i| {
            let (r, c) = (i / cols, i % cols);
            let at = |start: f32, n: usize| start + n as f32 * (cell + GAP);
            ((row + r) * 9 + col + c, [at(left, c), at(top, r), cell, cell])
        })
        .collect();
    Some(Layout { panel, squares })
}

/// Half as bright.
fn half(color: u32) -> u32 {
    (color & 0xFF00_0000) | ((color >> 1) & 0x007F_7F7F)
}

/// Three quarters as bright: easy to spot, and white numbers show on it.
fn shade(color: u32) -> u32 {
    half(color) + (half(half(color)) & 0x00FF_FFFF)
}

/// The panel's title, with what is left to do.
pub fn heading(kind: &Kind, view: &[Stack], marks: &[Mark]) -> String {
    let left = marks.len();
    match kind {
        Kind::Panes => format!("Panes: {left} left"),
        Kind::Numbers => format!("Numbers: {left} left"),
        Kind::Rubix => {
            let clicks: u32 = marks.iter().filter_map(|m| m.2.as_ref()?.parse::<i32>().ok()).map(i32::unsigned_abs).sum();
            format!("Colors: {clicks} clicks")
        }
        Kind::Starts(letter) => format!("Starts with {letter}: {left} left"),
        Kind::Select(color) => format!("{}: {left} left", color.to_ascii_uppercase()),
        Kind::Melody => {
            let row = view.iter().position(|s| s.id == "lime_terracotta").map_or(0, |i| i / 9);
            format!("Melody: row {row} of 3")
        }
    }
}

/// Colour and number of each square, in the order of the layout's.
pub fn faces(kind: &Kind, squares: &[(usize, [f32; 4])], view: &[Stack], marks: &[Mark]) -> Vec<(u32, String)> {
    let row_of = |id: &str| view.iter().rposition(|s| s.id == id);
    let (target, moving) = (row_of("magenta_stained_glass_pane"), row_of("lime_stained_glass_pane"));
    squares
        .iter()
        .map(|&(slot, _)| {
            let mark = marks.iter().position(|m| m.0 == slot);
            let number = || mark.and_then(|n| marks[n].2.clone()).unwrap_or_default();
            let plain = 0xFF2A2A32;
            match kind {
                Kind::Numbers => {
                    let color = match mark { Some(0) => shade(GREEN), Some(1) => shade(AQUA), _ => plain };
                    (color, number())
                }
                Kind::Rubix => {
                    let label = number();
                    let color = if label.starts_with('-') { shade(RED) } else { shade(GREEN) };
                    (if mark.is_some() { color } else { plain }, label)
                }
                Kind::Melody => {
                    let (r, c) = (slot / 9, slot % 9);
                    let column = target.is_some_and(|t| t % 9 == c);
                    let row = moving.is_some_and(|m| m / 9 == r);
                    let color = match view.get(slot).map_or("", |s| s.id.as_str()) {
                        "magenta_stained_glass_pane" => shade(GOLD),
                        "lime_stained_glass_pane" => shade(AQUA),
                        "lime_terracotta" if mark.is_some() => GREEN,
                        "lime_terracotta" => shade(GOLD),
                        "black_stained_glass_pane" => 0xFF18181C,
                        _ if c == 7 => plain,
                        // The column to hit and the row in play.
                        _ if column => half(half(GOLD)) | 0x0010_1010,
                        _ if row => 0xFF45454F,
                        _ => plain,
                    };
                    (color, String::new())
                }
                _ => (if mark.is_some() { shade(GREEN) } else { plain }, String::new()),
            }
        })
        .collect()
}

/// The custom screen over a dimmed world.
pub fn draw_panel(draw: &mut dyn DrawContext, title: &str, layout: &Layout, faces: &[(u32, String)]) {
    let [width, height] = draw.size();
    draw.fill([0.0, 0.0, width, height], 0x90000000);
    draw.fill(layout.panel, 0xF00E0E12);
    let [x, y, w, _] = layout.panel;
    let short: String = title.chars().take((w / 6.0) as usize).collect();
    draw.text(&short, [x + PAD, y + PAD], WHITE, true);
    for (&(_, rect), (color, label)) in layout.squares.iter().zip(faces) {
        draw.fill(rect, *color);
        if !label.is_empty() {
            let middle = [rect[0] + (rect[2] - 6.0 * label.len() as f32) / 2.0, rect[1] + (rect[3] - 8.0) / 2.0];
            draw.text(label, [middle[0].floor(), middle[1].floor()], WHITE, true);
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
    fn a_chosen_golden_apple_is_done() {
        let (kind, title) = (Kind::Starts('G'), "What starts with: 'G'?");
        let item = |id: &str, glint| Stack { glint, ..stack(id, 1) };
        for apple in ["golden_apple", "enchanted_golden_apple"] {
            let name = |glint| Stack { name: "Golden Apple".into(), ..item(apple, glint) };
            let slots = window(&kind, &[(11, name(false)), (12, item("gold_ingot", false))]);
            let (mut guard, now) = seen(title, &slots);
            guard.clicked(11, false, now);
            // No answer: still to be clicked.
            let later = now + Duration::from_millis(600);
            guard.see(title, &slots, false, later);
            assert!(!guard.chosen(11) && ask(&guard, &kind, 11, false, later));
            // Gone while the window reloads, then back with the glint.
            let mut after = slots.clone();
            after[11] = Stack::default();
            guard.see(title, &after, false, later);
            after[11] = name(true);
            guard.see(title, &after, false, later);
            assert!(guard.chosen(11));
            assert!(!ask(&guard, &kind, 11, false, later) && ask(&guard, &kind, 12, false, later));
            let marks = guard.view(&kind, &mut None, true).unwrap().1;
            assert_eq!(marks.iter().map(|m| m.0).collect::<Vec<_>>(), [12]);
            // Another terminal starts over.
            guard.see("What starts with: 'A'?", &after, false, later);
            assert!(!guard.chosen(11));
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
    fn a_waiting_melody_tap_keeps_the_row() {
        let kind = Kind::Melody;
        let (mut guard, now) = seen("m", &melody(3));
        assert!(guard.press(&kind, &mut None, 16, Some(1), Some(1), true, now).is_some());
        let (view, marks) = guard.view(&kind, &mut None, true).unwrap();
        assert_eq!(heading(&kind, &view, &marks), "Melody: row 1 of 3");
        assert!(guard.press(&kind, &mut None, 16, Some(1), Some(1), true, now).is_none());
        assert!(!ask(&guard, &kind, 16, false, now));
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
            c.step_size(true);
        }
        let mut back = Config::default();
        back.load(&c.serialize());
        assert_eq!((back.starts, back.size, back.cell()), (10, 2, 44.0));
        back.load("clicks\t0\t9\n");
        assert_eq!((back.starts, back.size), (1, 2));
        // A save from before sizes.
        back.load("clicks\t3\n");
        assert_eq!((back.starts, back.size), (3, 2));
    }

    #[test]
    fn the_packet_is_a_bare_middle_click() {
        let r = request(5, 7, 13);
        assert_eq!((r.container_id, r.state_id, r.slot, r.button, r.click_type), (5, 7, 13, 2, 3));
        assert!(r.changed_slots.is_empty() && r.carried.is_none());
    }

    #[test]
    fn the_window_number_is_read_or_refused() {
        let handle = |w: &str| format!("MenuRef {{ player: PlayerRef {{ uuid: 1 }}, window: {w}, generation: 4 }}");
        assert_eq!(window_of(&handle("1")), Some(1));
        assert_eq!(window_of(&handle("127")), Some(127));
        for bad in ["0", "128", "-3", "x", ""] {
            assert_eq!(window_of(&handle(bad)), None, "{bad}");
        }
        assert_eq!(window_of("MenuRef { .. }"), None);
    }

    fn all() -> [Kind; 6] {
        [Kind::Panes, Kind::Rubix, Kind::Numbers, Kind::Starts('a'), Kind::Select("red".into()), Kind::Melody]
    }

    #[test]
    fn a_tap_maps_to_its_square_at_both_screen_sizes() {
        for screen in [[427.0, 240.0], [240.0, 135.0]] {
            for kind in &all() {
                for (_, most) in SIZES {
                    let l = layout(kind, screen, most).unwrap();
                    let [px, py, pw, ph] = l.panel;
                    assert!(px >= 0.0 && py >= 0.0 && px + pw <= screen[0] && py + ph <= screen[1], "{kind:?} {screen:?} {most}");
                    for &(slot, [x, y, w, h]) in &l.squares {
                        assert!(slot < kind.size() && x >= px && y >= py && x + w <= px + pw && y + h <= py + ph);
                        assert_eq!(l.slot_at([x + w / 2.0, y + h / 2.0]), Some(slot));
                        // Between squares and outside the panel: nothing.
                        assert_eq!(l.slot_at([x + w + 1.0, y + h / 2.0]), None);
                    }
                    assert_eq!(l.slot_at([0.0, 0.0]), None);
                    assert!(l.squares.windows(2).all(|p| p[0].0 < p[1].0 && (p[0].1[1], p[0].1[0]) < (p[1].1[1], p[1].1[0])));
                }
            }
        }
        // At least 24 where they fit.
        let select = Kind::Select("red".into());
        assert_eq!(layout(&select, [427.0, 240.0], 32.0).unwrap().squares[0].1[2], 32.0);
        assert!(layout(&select, [240.0, 135.0], 32.0).unwrap().squares[0].1[2] >= 24.0);
        assert!(layout(&Kind::Panes, [40.0, 30.0], 32.0).is_none());
        // A mark with no square for it: the window is shown as it is.
        assert!(shows_all(&Kind::Panes, &[(11, 0, None)]) && !shows_all(&Kind::Panes, &[(11, 0, None), (0, 0, None)]));
    }

    /// A window of each type with slot `0` to press and `1` not to.
    fn playable(kind: &Kind) -> (Vec<Stack>, usize, usize) {
        let item = |name: &str| Stack { id: "x".into(), name: name.into(), count: 1, glint: false };
        let (set, good, bad): (Vec<(usize, Stack)>, _, _) = match kind {
            Kind::Panes => (vec![(11, pane("red")), (12, pane("lime")), (13, pane("red"))], 11, 12),
            Kind::Starts(_) => (vec![(11, item("Apple")), (12, item("Bread")), (13, item("Anvil"))], 11, 12),
            Kind::Select(_) => (vec![(11, item("Red Wool")), (12, item("Blue Wool")), (13, item("Red Dye"))], 11, 12),
            Kind::Numbers => (vec![(10, stack("red_stained_glass_pane", 1)), (11, stack("red_stained_glass_pane", 2))], 10, 11),
            Kind::Rubix => {
                let mut set: Vec<_> = (1..4).flat_map(|r| (3..6).map(move |c| (r * 9 + c, pane("green")))).collect();
                set[0].1 = pane("orange");
                (set, 12, 13)
            }
            Kind::Melody => return (melody(3), 16, 25),
        };
        (window(kind, &set), good, bad)
    }

    #[test]
    fn one_tap_sends_at_most_one_click() {
        for kind in all() {
            let (slots, good, bad) = playable(&kind);
            let (mut guard, now) = seen("p", &slots);
            let mut goal = None;
            let mut press = |guard: &mut Guard, slot, window, state, empty, now| guard.press(&kind, &mut goal, slot, window, state, empty, now);
            assert!(press(&mut guard, bad, Some(3), Some(9), true, now).is_none(), "{kind:?}");
            // Something that cannot be read, or an item on the cursor.
            for (window, state, empty) in [(None, Some(9), true), (Some(3), None, true), (Some(3), Some(9), false)] {
                assert!(press(&mut guard, good, window, state, empty, now).is_none(), "{kind:?}");
            }
            let r = press(&mut guard, good, Some(3), Some(9), true, now).unwrap_or_else(|| panic!("{kind:?}"));
            assert_eq!((r.container_id, r.state_id, r.slot, r.button, r.click_type), (3, 9, good as i32, 2, 3));
            assert!(r.changed_slots.is_empty() && r.carried.is_none());
            // Unanswered: the same square is dropped, for 600 ms.
            let soon = now + Duration::from_millis(599);
            guard.see("p", &slots, false, soon);
            assert!(press(&mut guard, good, Some(3), Some(9), true, soon).is_none(), "{kind:?}");
            let later = now + Duration::from_millis(600);
            guard.see("p", &slots, false, later);
            assert!(press(&mut guard, good, Some(3), Some(9), true, later).is_some(), "{kind:?}");
        }
    }

    #[test]
    fn other_squares_are_pressed_while_one_waits() {
        let kind = Kind::Panes;
        let (slots, ..) = playable(&kind);
        let (mut guard, now) = seen("p", &slots);
        let mut press = |slot| guard.press(&kind, &mut None, slot, Some(1), Some(1), true, now).is_some();
        assert!(press(11) && press(13) && !press(11) && !press(13));
    }

    #[test]
    fn one_answer_forgets_one_click_of_a_pane() {
        let kind = Kind::Rubix;
        let cells: Vec<usize> = (1..4).flat_map(|r| (3..6).map(move |c| r * 9 + c)).collect();
        let mut set: Vec<(usize, Stack)> = cells.iter().map(|&i| (i, pane("green"))).collect();
        set[0].1 = pane("orange"); // two left clicks
        let mut slots = window(&kind, &set);
        let (mut guard, now) = seen("r", &slots);
        guard.clicked(cells[0], false, now);
        guard.clicked(cells[0], false, now);
        // Loading is no answer.
        let mut loading = slots.clone();
        loading[cells[0]] = Stack::default();
        guard.see("r", &loading, false, now);
        assert_eq!(guard.pending.len(), 2);
        slots[cells[0]] = pane("yellow");
        guard.see("r", &slots, false, now);
        assert_eq!(guard.pending.len(), 1);
        assert!(!ask(&guard, &kind, cells[0], false, now), "a third click");
        slots[cells[0]] = pane("green");
        guard.see("r", &slots, false, now);
        assert!(guard.pending.is_empty());
    }

    #[test]
    fn one_answer_can_hold_two_turns() {
        let slots = window(&Kind::Rubix, &[(12, pane("red"))]);
        let (mut guard, now) = seen("r", &slots);
        // Back twice from red: green, past blue.
        for _ in 0..3 {
            guard.clicked(12, true, now);
        }
        guard.see("r", &window(&Kind::Rubix, &[(12, pane("green"))]), false, now);
        assert_eq!(guard.pending.len(), 1);
        // A change that no clicks lead to answers one.
        guard.clicked(12, true, now);
        guard.see("r", &window(&Kind::Rubix, &[(12, pane("lime"))]), false, now);
        assert_eq!(guard.pending.len(), 1);
    }

    #[test]
    fn rubix_on_the_panel_counts_left_clicks() {
        let kind = Kind::Rubix;
        let cells: Vec<usize> = (1..4).flat_map(|r| (3..6).map(move |c| r * 9 + c)).collect();
        let mut set: Vec<(usize, Stack)> = cells.iter().map(|&i| (i, pane("green"))).collect();
        set[0].1 = pane("blue"); // one right click, or four left
        let slots = window(&kind, &set);
        let (mut guard, now) = seen("r", &slots);
        let view = guard.view(&kind, &mut None, true).unwrap();
        assert!(view.1.iter().all(|m| !m.2.as_ref().unwrap().starts_with('-')));
        assert_eq!(heading(&kind, &view.0, &view.1), "Colors: 4 clicks");
        assert!(guard.fits(&kind, &view, cells[0], false, now));
        assert!(!guard.fits(&kind, &view, cells[1], false, now));
        guard.clicked(cells[0], false, now);
        assert!(guard.waiting(cells[0]) && !guard.waiting(cells[1]));
        guard.see("r", &slots, false, now + Duration::from_millis(600));
        assert!(!guard.waiting(cells[0]));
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
