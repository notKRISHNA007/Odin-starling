//! Port of Odin's terminal simulator, drawn on the mod's own screen. Answers are
//! judged on a copy of the terminal's window, the same shape `terminals::solve`
//! reads. Nothing here touches a real terminal. Melody moves on the game's ticks.
use crate::menu::{Action, Button, Look};
use crate::clicks;
use crate::terminals::{Kind, Stack, solve, solve_left};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// The key each best time is saved under. Numbers is new-sized, so its key is new too.
const SAVED: [&str; 6] = ["panes", "rubix", "numbers-14", "starts", "select", "melody"];
pub const NAMES: [(&str, &str); 6] = [
    ("panes", "Panes"),
    ("rubix", "Rubix"),
    ("numbers", "Numbers"),
    ("starts", "Starts with"),
    ("select", "Select all"),
    ("melody", "Melody"),
];
/// The most practice ping in milliseconds, and one step of it.
const PING: (u16, u16) = (500, 50);
/// The chooser's ping buttons, sent as slots no terminal has.
const PING_DOWN: usize = usize::MAX - 1;
const PING_UP: usize = usize::MAX;
const BLACK: &str = "black_stained_glass_pane";
const RED: &str = "red_stained_glass_pane";
const LIME: &str = "lime_stained_glass_pane";
const RUBIX: [(&str, u32); 5] = [
    ("orange", 0xFFF9801D),
    ("yellow", 0xFFFED83D),
    ("green", 0xFF5E7C16),
    ("blue", 0xFF3C44AA),
    ("red", 0xFFB02E26),
];
const DYES: [(&str, u32); 16] = [
    ("White", 0xFFF9FFFE),
    ("Orange", 0xFFF9801D),
    ("Magenta", 0xFFC74EBD),
    ("Light Blue", 0xFF3AB3DA),
    ("Yellow", 0xFFFED83D),
    ("Lime", 0xFF80C71F),
    ("Pink", 0xFFF38BAA),
    ("Gray", 0xFF474F52),
    ("Light Gray", 0xFF9D9D97),
    ("Cyan", 0xFF169C9C),
    ("Purple", 0xFF8932B8),
    ("Blue", 0xFF3C44AA),
    ("Brown", 0xFF835432),
    ("Green", 0xFF5E7C16),
    ("Red", 0xFFB02E26),
    ("Black", 0xFF1D1D21),
];
/// Odin's letters, each with item names short enough for a square.
const WORDS: [(char, [&str; 5]); 11] = [
    ('A', ["Apple", "Anvil", "Arrow", "Allium", "Azalea"]),
    ('B', ["Bread", "Bow", "Bone", "Brick", "Book"]),
    ('C', ["Cake", "Clock", "Coal", "Cactus", "Chain"]),
    ('G', ["Glass", "Gravel", "Ghast", "Gunpowder", "Grass"]),
    ('D', ["Diamond", "Door", "Dirt", "Dropper", "Dandelion"]),
    ('M', ["Map", "Melon", "Minecart", "Magma", "Mud"]),
    ('N', ["Nether", "Nametag", "Note", "Nautilus", "Nugget"]),
    ('R', ["Rail", "Redstone", "Rose", "Rod", "Repeater"]),
    ('S', ["Stick", "Sand", "Shield", "Sponge", "Saddle"]),
    ('T', ["Torch", "Tnt", "Trident", "Target", "Trapdoor"]),
    ('W', ["Wheat", "Water", "Web", "Wool", "Wart"]),
];

/// Xorshift, seeded from the clock.
pub struct Rng(u64);

impl Rng {
    pub fn clock() -> Self {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        Self(nanos | 1)
    }

    /// A number below `n`.
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn pick<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        &list[self.below(list.len())]
    }
}

/// Melody: the lane to hit, the moving pane's lane and way, the row in play.
#[derive(Default)]
struct Melody {
    target: usize,
    at: usize,
    left: bool,
    row: usize,
    ticks: u32,
}

struct Game {
    melody: Melody,
    index: usize,
    kind: Kind,
    /// The whole terminal window, row by row.
    slots: Vec<Stack>,
    /// What each square shows.
    looks: Vec<(u32, String)>,
    /// The custom panel's Rubix colour.
    goal: Option<usize>,
    /// Taps the ping still holds back: the slot and the ticks left.
    queued: Vec<(usize, u16)>,
    started: Instant,
    /// The screen was not up at the last tick.
    hidden: bool,
    /// Seconds taken, once solved.
    done: Option<f32>,
}

/// The rows and columns in play: first row, first column, rows, columns.
fn area(index: usize) -> [usize; 4] {
    [[1, 2, 3, 5], [1, 3, 3, 3], [1, 1, 2, 7], [1, 1, 3, 7], [1, 1, 4, 7], [0, 1, 5, 7]][index]
}

fn cells(index: usize) -> impl Iterator<Item = usize> {
    let [row, col, rows, cols] = area(index);
    (row..row + rows).flat_map(move |r| (col..col + cols).map(move |c| r * 9 + c))
}

fn stack(id: &str, name: &str, count: u32) -> Stack {
    Stack { id: id.into(), name: name.into(), count, glint: false }
}

impl Game {
    fn new(index: usize, rng: &mut Rng, now: Instant) -> Self {
        let kind = match index {
            0 => Kind::Panes,
            1 => Kind::Rubix,
            2 => Kind::Numbers,
            3 => Kind::Starts(rng.pick(&WORDS).0),
            5 => Kind::Melody,
            _ => Kind::Select(rng.pick(&DYES).0.to_ascii_lowercase()),
        };
        let size = kind.size();
        let mut game = Self {
            melody: Melody { target: 1, at: 1, row: 1, ..Default::default() },
            index,
            kind,
            slots: vec![stack(BLACK, "", 1); size],
            looks: vec![(0, String::new()); size],
            goal: None,
            queued: Vec::new(),
            started: now,
            hidden: false,
            done: None,
        };
        game.fill(rng);
        if game.kind == Kind::Rubix {
            solve_left(&game.slots, &mut game.goal);
        }
        game
    }

    /// The squares as the custom terminal screen shows them.
    fn panel(&self, [screen_w, screen_h]: [f32; 2], most: f32, out: &mut Vec<Button>) -> Option<String> {
        // Room above for the title and below for the buttons.
        let layout = clicks::layout(&self.kind, [screen_w, screen_h - 52.0], most)?;
        let mut goal = self.goal;
        let marks = match self.kind {
            Kind::Rubix => solve_left(&self.slots, &mut goal),
            _ => solve(&self.kind, &self.slots, &mut goal),
        };
        let faces = clicks::faces(&self.kind, &layout.squares, &self.slots, &marks);
        for (&(slot, [x, y, w, h]), (color, label)) in layout.squares.iter().zip(faces) {
            out.push(Button {
                rect: [x, y + 30.0, w, h],
                label,
                on: None,
                action: Some(Action::SimSlot(slot)),
                fill: Some(color),
                look: Default::default(),
            });
        }
        Some(clicks::heading(&self.kind, &self.slots, &marks))
    }

    fn set(&mut self, i: usize, item: Stack, color: u32, label: &str) {
        self.slots[i] = item;
        self.looks[i] = (color, label.into());
    }

    fn pane(&mut self, i: usize, lime: bool) {
        let (id, color) = if lime { (LIME, 0xFF3CBE28) } else { (RED, 0xFFC83232) };
        self.set(i, stack(id, "", 1), color, "");
    }

    fn rubix(&mut self, i: usize, at: usize) {
        let (name, color) = RUBIX[at];
        self.set(i, stack(&format!("{name}_stained_glass_pane"), "", 1), color, "");
    }

    fn fill(&mut self, rng: &mut Rng) {
        let play: Vec<usize> = cells(self.index).collect();
        if matches!(self.kind, Kind::Melody) {
            self.melody.target = 1 + rng.below(5);
            self.play_melody();
            return;
        }
        // One square that is surely part of the answer.
        let sure = *rng.pick(&play);
        match self.kind.clone() {
            Kind::Panes => {
                for &i in &play {
                    let lime = i != sure && rng.below(4) == 0;
                    self.pane(i, lime);
                }
            }
            Kind::Rubix => {
                for &i in &play {
                    let at = rng.below(RUBIX.len());
                    self.rubix(i, at);
                }
                if play.iter().all(|&i| self.slots[i].id == self.slots[play[0]].id) {
                    let at = RUBIX.iter().position(|c| self.slots[sure].id.starts_with(c.0)).unwrap_or(0);
                    self.rubix(sure, (at + 1) % RUBIX.len());
                }
            }
            Kind::Numbers => {
                let mut left: Vec<u32> = (1..=play.len() as u32).collect();
                for &i in &play {
                    let n = left.swap_remove(rng.below(left.len()));
                    self.set(i, stack(RED, "", n), 0xFFC83232, &n.to_string());
                }
            }
            Kind::Starts(letter) => {
                for &i in &play {
                    let matching = i == sure || rng.below(10) < 3;
                    let others: Vec<_> = WORDS.iter().filter(|w| w.0 != letter).collect();
                    let words = if matching {
                        WORDS.iter().find(|w| w.0 == letter).map(|w| w.1)
                    } else {
                        Some(rng.pick(&others).1)
                    };
                    let name = *rng.pick(&words.unwrap_or(WORDS[0].1));
                    let id = name.to_ascii_lowercase();
                    self.set(i, stack(&id, name, 1), 0xFF50505A, name);
                }
            }
            Kind::Select(wanted) => {
                for &i in &play {
                    let right = i == sure || rng.below(4) == 0;
                    let others: Vec<_> = DYES.iter().filter(|d| !d.0.eq_ignore_ascii_case(&wanted)).collect();
                    let dye = if right {
                        *DYES.iter().find(|d| d.0.eq_ignore_ascii_case(&wanted)).unwrap_or(&DYES[0])
                    } else {
                        **rng.pick(&others)
                    };
                    let (color, value) = dye;
                    let (name, short) = match (rng.below(3), color) {
                        (0, _) => (format!("{color} Wool"), "Wool"),
                        (1, _) => (format!("{color} Stained Glass"), "Glass"),
                        (_, "White") => ("Bone Meal".into(), "Bone"),
                        (_, "Blue") => ("Lapis Lazuli".into(), "Lapis"),
                        (_, "Black") => ("Ink Sac".into(), "Ink"),
                        (_, "Brown") => ("Cocoa Beans".into(), "Cocoa"),
                        _ => (format!("{color} Dye"), "Dye"),
                    };
                    let id = name.to_ascii_lowercase().replace(' ', "_");
                    self.set(i, stack(&id, &name, 1), value, short);
                }
            }
            Kind::Melody => {}
        }
    }

    /// Melody's whole board, as Odin lays it out.
    fn play_melody(&mut self) {
        let m = &self.melody;
        let (target, at, row) = (m.target, m.at, m.row);
        for i in cells(self.index) {
            let (r, c) = (i / 9, i % 9);
            let (id, color) = match c {
                _ if c == target && (r == 0 || r == 4) => ("magenta_stained_glass_pane", 0xFFC74EBD),
                _ if c == at && r == row => (LIME, 0xFF3CBE28),
                1..=5 if r == row => (RED, 0xFFC83232),
                7 if r == row => ("lime_terracotta", 0xFF677535),
                7 if (1..=3).contains(&r) => ("red_terracotta", 0xFF8E3C2E),
                1..=5 if (1..=3).contains(&r) => ("white_stained_glass_pane", 0xFFDDDDDD),
                _ => (BLACK, 0xFF202024),
            };
            self.set(i, stack(id, "", 1), color, "");
        }
    }

    /// Every client tick: the pane moves each half second.
    fn tick(&mut self) {
        if !matches!(self.kind, Kind::Melody) || self.done.is_some() {
            return;
        }
        self.melody.ticks += 1;
        if self.melody.ticks % 10 != 0 {
            return;
        }
        let m = &mut self.melody;
        m.at = if m.left { m.at - 1 } else { m.at + 1 };
        if m.at == 1 || m.at == 5 {
            m.left = !m.left;
        }
        self.play_melody();
    }

    /// One tap on a slot. A wrong one is ignored, as Odin does.
    fn click(&mut self, i: usize, rng: &mut Rng) {
        if self.done.is_some() || self.slots.get(i).is_none_or(|s| s.id == BLACK) {
            return;
        }
        match &self.kind {
            Kind::Panes => {
                let lime = self.slots[i].id == RED;
                self.pane(i, lime);
            }
            // Forward only: a tap is a left click.
            Kind::Rubix => {
                if let Some(at) = RUBIX.iter().position(|c| self.slots[i].id.starts_with(c.0)) {
                    self.rubix(i, (at + 1) % RUBIX.len());
                }
            }
            Kind::Numbers => {
                let next = self.slots.iter().filter(|s| s.id == RED).map(|s| s.count).min();
                if self.slots[i].id == RED && Some(self.slots[i].count) == next {
                    self.slots[i].id = LIME.into();
                    self.looks[i].0 = 0xFF3CBE28;
                }
            }
            Kind::Starts(letter) => {
                let s = &mut self.slots[i];
                if !s.glint && s.name.starts_with(*letter) {
                    s.glint = true;
                }
            }
            Kind::Select(color) => {
                let s = &mut self.slots[i];
                let dye = DYES.iter().find(|d| d.0.eq_ignore_ascii_case(color));
                if !s.glint && dye.is_some_and(|d| self.looks[i].0 == d.1) {
                    s.glint = true;
                }
            }
            // Only the current row's button, while the panes line up.
            Kind::Melody => {
                let m = &mut self.melody;
                if i == m.row * 9 + 7 && m.at == m.target {
                    m.row += 1;
                    m.target = 1 + rng.below(4);
                    self.play_melody();
                }
            }
        }
    }

    fn solved(&self) -> bool {
        let play = || cells(self.index).map(|i| &self.slots[i]);
        match &self.kind {
            Kind::Panes | Kind::Numbers => play().all(|s| s.id != RED),
            Kind::Rubix => play().all(|s| Some(&s.id) == play().next().map(|first| &first.id)),
            Kind::Starts(letter) => play().all(|s| s.glint || !s.name.starts_with(*letter)),
            Kind::Select(color) => cells(self.index).all(|i| {
                self.slots[i].glint || !DYES.iter().any(|d| d.0.eq_ignore_ascii_case(color) && d.1 == self.looks[i].0)
            }),
            Kind::Melody => self.melody.row > 3,
        }
    }

    fn title(&self) -> String {
        match &self.kind {
            Kind::Panes => "Tap every red pane".into(),
            Kind::Rubix => "Same color all. Tap steps forward only".into(),
            Kind::Numbers => "Click in order!".into(),
            Kind::Starts(letter) => format!("What starts with: '{letter}'?"),
            Kind::Select(color) => format!("Select all the {} items!", color.to_ascii_uppercase()),
            Kind::Melody => "Click the button on time!".into(),
        }
    }
}

#[derive(Default)]
pub struct Sim {
    /// The simulator is what the mod's screen shows.
    pub active: bool,
    /// Set when a new best time needs saving.
    pub dirty: bool,
    game: Option<Game>,
    /// How long a tap takes to show, in milliseconds.
    ping: u16,
    best: [Option<f32>; 6],
    rng: Option<Rng>,
}

impl Sim {
    /// Shows the chooser, or starts the named terminal. False for an unknown name.
    pub fn open(&mut self, name: Option<&str>) -> bool {
        let index = name.map(|n| NAMES.iter().position(|t| t.0 == n));
        if index == Some(None) {
            return false;
        }
        self.active = true;
        self.game = None;
        if let Some(Some(i)) = index {
            self.start(i);
        }
        true
    }

    pub fn close(&mut self) {
        self.active = false;
        self.game = None;
    }

    /// An index past the list picks one at random.
    pub fn start(&mut self, index: usize) {
        let rng = self.rng.get_or_insert_with(Rng::clock);
        let index = if index < NAMES.len() { index } else { rng.below(NAMES.len()) };
        self.game = Some(Game::new(index, rng, Instant::now()));
    }

    /// From a terminal to the chooser. False when already there.
    pub fn back(&mut self) -> bool {
        self.game.take().is_some()
    }

    /// Every client tick. `shown` is false while the screen is still to
    /// open: the clock starts and Melody moves only once it is up. True when
    /// a best time needs saving.
    pub fn tick(&mut self, shown: bool) -> bool {
        let Some(game) = &mut self.game else { return false };
        if !shown || game.hidden {
            game.started = Instant::now();
            game.hidden = !shown;
        }
        if shown {
            for tap in &mut game.queued {
                tap.1 = tap.1.saturating_sub(1);
            }
            // One ping for the whole game, so the oldest is always due first.
            while let Some(game) = self.game.as_mut().filter(|g| g.queued.first().is_some_and(|t| t.1 == 0)) {
                let (slot, _) = game.queued.remove(0);
                self.apply(slot, Instant::now());
            }
            if let Some(game) = &mut self.game {
                game.tick();
            }
        }
        std::mem::take(&mut self.dirty)
    }

    /// A tap: on a square, or with no terminal up on a ping button.
    pub fn click(&mut self, slot: usize, now: Instant) {
        let Some(game) = &mut self.game else {
            let ping = match slot {
                PING_DOWN => self.ping.saturating_sub(PING.1),
                PING_UP => (self.ping + PING.1).min(PING.0),
                _ => return,
            };
            self.dirty |= ping != self.ping;
            self.ping = ping;
            return;
        };
        if self.ping == 0 {
            self.apply(slot, now);
        } else if game.done.is_none() {
            // One tick more, as the next one may be about to run.
            game.queued.push((slot, self.ping / PING.1 + 1));
        }
    }

    fn apply(&mut self, slot: usize, now: Instant) {
        let Some(game) = self.game.as_mut().filter(|g| g.done.is_none()) else { return };
        game.click(slot, self.rng.get_or_insert_with(Rng::clock));
        if game.solved() {
            let time = now.saturating_duration_since(game.started).as_secs_f32();
            game.done = Some(time);
            if self.best[game.index].is_none_or(|best| time < best) {
                self.best[game.index] = Some(time);
                self.dirty = true;
            }
        }
    }

    /// The panel and buttons for a screen of this size. `custom` is the
    /// largest square when the custom terminal look is on.
    pub fn layout(&self, [screen_w, screen_h]: [f32; 2], custom: Option<f32>) -> ([f32; 4], Vec<Button>) {
        let [x, y, w, h] = [2.0, 2.0, screen_w - 4.0, screen_h - 4.0];
        let text = |rect, label: String| Button { rect, label, on: None, action: None, fill: None, look: Default::default() };
        let button = |rect, label: &str, action| Button {
            rect,
            label: label.into(),
            on: None,
            action: Some(action),
            fill: None,
            look: Default::default(),
        };
        let mut out = Vec::new();
        let bottom = y + h - 20.0;
        out.push(button([x + 4.0, bottom, 56.0, 18.0], "Back", Action::SimBack));
        out.push(button([x + w - 60.0, bottom, 56.0, 18.0], "Close", Action::Close));
        let middle = (screen_w / 2.0).floor();
        if self.game.as_ref().is_some_and(|g| matches!(g.kind, Kind::Melody) && g.done.is_none()) {
            let line = crate::help::text("melody").unwrap_or_default();
            out.push(text([x + 64.0, bottom, w - 128.0, 18.0], line.into()));
        }
        match &self.game {
            None => {
                out.push(text([x, y + 18.0, w, 12.0], "Terminal practice (best time)".into()));
                let cell = ((w - 12.0) / 2.0).floor().min(160.0);
                let tall = ((h - 56.0) / 4.0).floor().min(36.0);
                for i in 0..=NAMES.len() {
                    let at = [
                        middle - cell - 2.0 + (i % 2) as f32 * (cell + 4.0),
                        y + 32.0 + (i / 2) as f32 * tall,
                        cell,
                        tall - 3.0,
                    ];
                    let label = match NAMES.get(i) {
                        Some((_, name)) => match self.best[i] {
                            Some(best) => format!("{name} {best:.2}s"),
                            None => (*name).into(),
                        },
                        None => "Random".into(),
                    };
                    out.push(button(at, &label, Action::SimStart(i)));
                }
                // The ping stepper takes the free place beside "Random".
                let [px, py, side, height] = [middle + 2.0, y + 32.0 + (NAMES.len() / 2) as f32 * tall, (cell / 4.0).floor(), tall - 3.0];
                let step = |at, label, slot, end: bool| {
                    let look = if end { Look::Dim } else { Look::Plain };
                    Button { look, ..button([at, py, side, height], label, Action::SimSlot(slot)) }
                };
                out.push(step(px, "-", PING_DOWN, self.ping == 0));
                out.push(text([px + side, py, cell - 2.0 * side, height], format!("Ping {}ms", self.ping)));
                out.push(step(px + cell - side, "+", PING_UP, self.ping == PING.0));
            }
            Some(game) => {
                let playing = game.done.is_none();
                let custom = custom.filter(|_| playing).and_then(|most| game.panel([screen_w, screen_h], most, &mut out));
                let shown = custom.is_some();
                out.push(text([x, y + 17.0, w, 12.0], custom.unwrap_or_else(|| game.title())));
                if let Some(time) = game.done {
                    let best = self.best[game.index].unwrap_or(time);
                    let top = (screen_h / 2.0 - 30.0).floor();
                    out.push(text([x, top, w, 12.0], format!("Solved in {time:.2}s")));
                    out.push(text([x, top + 14.0, w, 12.0], format!("Best {best:.2}s")));
                    // In the bottom row, where no square was: one tap too many
                    // must not start over and hide the time.
                    out.push(button([middle - 50.0, bottom, 100.0, 18.0], "Again", Action::SimStart(game.index)));
                } else if !shown {
                    let [row, col, rows, cols] = area(game.index);
                    let cell = ((w - 8.0) / cols as f32).min((h - 52.0) / rows as f32).min(48.0).floor();
                    let left = (middle - cell * cols as f32 / 2.0).floor();
                    let top = y + 30.0;
                    for i in cells(game.index) {
                        let (color, label) = &game.looks[i];
                        let glint = game.slots[i].glint;
                        let label = if glint { "✔".into() } else { label.clone() };
                        out.push(Button {
                            rect: [
                                left + (i % 9 - col) as f32 * cell + 1.0,
                                top + (i / 9 - row) as f32 * cell + 1.0,
                                cell - 2.0,
                                cell - 2.0,
                            ],
                            label,
                            on: None,
                            action: Some(Action::SimSlot(i)),
                            fill: Some(if glint { 0xFF2A2A30 } else { *color }),
                            look: Default::default(),
                        });
                    }
                }
            }
        }
        ([x, y, w, h], out)
    }

    pub fn serialize(&self) -> String {
        SAVED
            .iter()
            .zip(self.best)
            .filter_map(|(key, best)| Some(format!("sim\t{key}\t{}\n", best?)))
            // An older version skips the line: no terminal is called that.
            .chain((self.ping != 0).then(|| format!("sim\tping\t{}\n", self.ping)))
            .collect()
    }

    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            let Some((key, time)) = line.strip_prefix("sim\t").and_then(|l| l.split_once('\t')) else { continue };
            if key == "ping" {
                self.ping = time.parse::<u16>().map_or(0, |p| p.min(PING.0) / PING.1 * PING.1);
                continue;
            }
            if let (Some(i), Ok(time)) = (SAVED.iter().position(|n| *n == key), time.parse::<f32>()) {
                self.best[i] = Some(time).filter(|t| t.is_finite() && *t >= 0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn every_type_is_solved_by_following_the_solver() {
        for index in 0..NAMES.len() - 1 {
            for seed in 1..200u64 {
                let now = Instant::now();
                let mut sim = Sim { rng: Some(Rng(seed * 7919)), ..Default::default() };
                sim.start(index);
                let mut goal = None;
                let mut taps = 0;
                while sim.game.as_ref().is_some_and(|g| g.done.is_none()) {
                    let g = sim.game.as_ref().unwrap();
                    let (slot, ..) = solve(&g.kind, &g.slots, &mut goal)
                        .into_iter()
                        .next()
                        .unwrap_or_else(|| panic!("nothing marked: type {index} seed {seed}"));
                    sim.click(slot, now + Duration::from_secs(3));
                    taps += 1;
                    assert!(taps <= 60, "type {index} seed {seed}");
                }
                assert!(taps > 0 && sim.best[index].is_some());
            }
        }
    }

    #[test]
    fn melody_is_playable_to_the_end() {
        for seed in 1..100u64 {
            let mut sim = Sim { rng: Some(Rng(seed * 7919)), ..Default::default() };
            sim.start(5);
            let now = Instant::now();
            let mut hits = 0;
            for _ in 0..1000 {
                let g = sim.game.as_ref().unwrap();
                if g.done.is_some() {
                    break;
                }
                // The solver marks the button while the panes line up.
                let button = solve(&g.kind, &g.slots, &mut None).into_iter().find(|m| m.0 % 9 == 7);
                let row = g.melody.row;
                match button {
                    Some((slot, ..)) => {
                        // Another row's button does nothing.
                        sim.click(if slot == 34 { 16 } else { slot + 9 }, now);
                        assert_eq!(sim.game.as_ref().unwrap().melody.row, row);
                        sim.click(slot, now);
                        hits += 1;
                    }
                    None => {
                        sim.click(row * 9 + 7, now);
                        assert_eq!(sim.game.as_ref().unwrap().melody.row, row);
                        sim.tick(true);
                    }
                }
            }
            assert!(sim.game.as_ref().unwrap().done.is_some(), "seed {seed}");
            assert_eq!(hits, 3);
        }
    }

    #[test]
    fn the_clock_waits_for_the_screen() {
        let mut sim = Sim::default();
        assert!(sim.open(Some("melody")));
        let early = Instant::now() - Duration::from_secs(5);
        sim.game.as_mut().unwrap().started = early;
        for _ in 0..20 {
            sim.tick(false);
        }
        assert_eq!(sim.game.as_ref().unwrap().melody.at, 1);
        sim.game.as_mut().unwrap().started = early;
        // The tick that opens the screen starts the clock, the next leaves it.
        sim.tick(true);
        let started = sim.game.as_ref().unwrap().started;
        assert!(started.elapsed() < Duration::from_secs(1));
        sim.tick(true);
        assert_eq!(sim.game.as_ref().unwrap().started, started);
    }

    #[test]
    fn wrong_taps_are_ignored() {
        let mut sim = Sim::default();
        assert!(sim.open(Some("numbers")));
        let g = sim.game.as_ref().unwrap();
        let second = cells(2).find(|&i| g.slots[i].count == 2).unwrap();
        sim.click(second, Instant::now());
        sim.click(0, Instant::now());
        sim.click(999, Instant::now());
        assert_eq!(sim.game.as_ref().unwrap().slots[second].id, RED);
        assert!(!sim.open(Some("nope")));
        assert!(sim.back() && !sim.back());
    }

    #[test]
    fn squares_fit_the_screen_and_best_times_save() {
        let mut sim = Sim { best: [Some(2.5), None, None, None, Some(4.0), Some(9.0)], ..Default::default() };
        for screen in [[320.0, 180.0], [480.0, 220.0], [240.0, 160.0]] {
            for name in [None, Some("panes"), Some("rubix"), Some("numbers"), Some("starts"), Some("select"), Some("melody")] {
                sim.open(name);
                for b in sim.layout(screen, None).1 {
                    let [x, y, w, h] = b.rect;
                    assert!(x >= 0.0 && y >= 0.0 && x + w <= screen[0] && y + h <= screen[1], "{screen:?} {b:?}");
                    if b.fill.is_some() {
                        assert!(w >= if name == Some("melody") { 18.0 } else { 22.0 }, "{screen:?} {b:?}");
                    }
                }
            }
        }
        let mut other = Sim::default();
        other.load(&format!("paul\ttrue\nsim\tnope\t1\n{}", sim.serialize()));
        assert_eq!(other.best, sim.best);
        let mut old = Sim::default();
        old.load("sim\tnumbers\t1.5\n");
        assert_eq!(old.best, [None; 6]);
    }

    #[test]
    fn again_is_never_where_a_square_was() {
        let meet = |a: [f32; 4], b: [f32; 4]| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
        for screen in [[537.0, 240.0], [427.0, 240.0]] {
            for index in 0..NAMES.len() {
                for custom in [None, Some(24.0), Some(32.0), Some(44.0)] {
                    let mut sim = Sim::default();
                    sim.start(index);
                    let squares = sim.layout(screen, custom).1;
                    sim.game.as_mut().unwrap().done = Some(1.0);
                    let done = sim.layout(screen, custom).1;
                    let again = done.iter().find(|b| b.action == Some(Action::SimStart(index))).unwrap().rect;
                    assert!(squares.iter().filter(|b| b.fill.is_some()).all(|b| !meet(b.rect, again)), "{index} {screen:?}");
                    // Nothing covers the button or the times, Melody's help line included.
                    for (i, a) in done.iter().enumerate() {
                        assert!(done[i + 1..].iter().all(|b| !meet(a.rect, b.rect)), "{index} {screen:?} {a:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn with_ping_a_tap_shows_only_after_it() {
        let mut sim = Sim::default();
        assert!(sim.open(Some("panes")));
        sim.ping = 100;
        let slot = solve(&Kind::Panes, &sim.game.as_ref().unwrap().slots, &mut None)[0].0;
        let id = |sim: &Sim| sim.game.as_ref().unwrap().slots[slot].id.clone();
        sim.click(slot, Instant::now());
        for _ in 0..2 {
            assert!(!sim.tick(true));
            assert_eq!(id(&sim), RED);
        }
        sim.tick(true);
        assert_eq!(id(&sim), LIME);
        // The last tap: solved when it shows, and the new best is to be saved.
        while let Some(slot) = solve(&Kind::Panes, &sim.game.as_ref().unwrap().slots, &mut None).first().map(|m| m.0) {
            sim.click(slot, Instant::now());
            assert!(sim.game.as_ref().unwrap().done.is_none());
            assert!(!sim.tick(true) && !sim.tick(true));
            let last = solve(&Kind::Panes, &sim.game.as_ref().unwrap().slots, &mut None).len() == 1;
            assert_eq!(sim.tick(true), last);
        }
        assert!(sim.game.as_ref().unwrap().done.is_some() && sim.best[0].is_some());
    }

    #[test]
    fn the_ping_stepper_fits_and_is_saved() {
        let meet = |a: [f32; 4], b: [f32; 4]| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
        for screen in [[537.0, 240.0], [427.0, 240.0]] {
            let mut sim = Sim::default();
            sim.open(None);
            let buttons = sim.layout(screen, None).1;
            for (i, a) in buttons.iter().enumerate() {
                let [x, y, w, h] = a.rect;
                assert!(x >= 0.0 && y >= 0.0 && x + w <= screen[0] && y + h <= screen[1], "{a:?}");
                assert!(buttons[i + 1..].iter().all(|b| !meet(a.rect, b.rect)), "{screen:?} {a:?}");
            }
            for slot in [PING_DOWN, PING_UP] {
                let step = buttons.iter().find(|b| b.action == Some(Action::SimSlot(slot))).unwrap();
                assert!(step.rect[2] >= 22.0 && step.rect[3] >= 16.0);
            }
        }
        let mut sim = Sim::default();
        sim.open(None);
        sim.click(PING_DOWN, Instant::now());
        assert!(sim.ping == 0 && !sim.dirty && sim.serialize().is_empty());
        for _ in 0..12 {
            sim.click(PING_UP, Instant::now());
        }
        assert!(sim.ping == 500 && sim.dirty);
        sim.click(PING_DOWN, Instant::now());
        let mut back = Sim::default();
        back.load(&sim.serialize());
        assert_eq!(back.ping, 450);
        let mut old = Sim::default();
        old.load("sim\trubix\t2.5\n");
        assert_eq!(old.ping, 0);
        old.load("sim\tping\t9999\n");
        assert_eq!(old.ping, 500);
    }

    #[test]
    fn the_custom_panel_can_be_played_to_the_end() {
        for screen in [[427.0, 240.0], [240.0, 135.0]] {
            for index in 0..NAMES.len() {
                let now = Instant::now();
                let mut sim = Sim { rng: Some(Rng(index as u64 * 7919 + 3)), ..Default::default() };
                sim.start(index);
                for _ in 0..400 {
                    let g = sim.game.as_mut().unwrap();
                    if g.done.is_some() {
                        break;
                    }
                    if g.kind == Kind::Melody {
                        (g.melody.at, g.melody.ticks) = (g.melody.target, 0);
                        g.play_melody();
                    }
                    let slot = match g.kind {
                        Kind::Rubix => solve_left(&g.slots, &mut { g.goal })[0].0,
                        Kind::Melody => g.melody.row * 9 + 7,
                        _ => solve(&g.kind, &g.slots, &mut None)[0].0,
                    };
                    let buttons = sim.layout(screen, Some(32.0)).1;
                    let square = buttons.iter().find(|b| b.action == Some(Action::SimSlot(slot))).unwrap();
                    assert!(square.rect[1] >= 30.0 && square.rect[1] + square.rect[3] <= screen[1] - 20.0, "{index} {screen:?}");
                    sim.click(slot, now);
                }
                assert!(sim.game.as_ref().unwrap().done.is_some(), "{index}");
            }
        }
    }

}
