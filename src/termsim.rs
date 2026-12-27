//! Port of Odin's terminal simulator, drawn on the mod's own screen. Answers are
//! judged on a copy of the terminal's window, the same shape `terminals::solve`
//! reads. Nothing here touches a real terminal. Melody is not included.
use crate::menu::{Action, Button};
use crate::terminals::{Kind, Stack};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const NAMES: [(&str, &str); 5] = [
    ("panes", "Panes"),
    ("rubix", "Rubix"),
    ("numbers", "Numbers"),
    ("starts", "Starts with"),
    ("select", "Select all"),
];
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

struct Game {
    index: usize,
    kind: Kind,
    /// The whole terminal window, row by row.
    slots: Vec<Stack>,
    /// What each square shows.
    looks: Vec<(u32, String)>,
    started: Instant,
    /// Seconds taken, once solved.
    done: Option<f32>,
}

/// The rows and columns in play: first row, first column, rows, columns.
fn area(index: usize) -> [usize; 4] {
    [[1, 2, 3, 5], [1, 3, 3, 3], [1, 2, 2, 5], [1, 1, 3, 7], [1, 1, 4, 7]][index]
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
            _ => Kind::Select(rng.pick(&DYES).0.to_ascii_lowercase()),
        };
        let size = kind.size();
        let mut game = Self {
            index,
            kind,
            slots: vec![stack(BLACK, "", 1); size],
            looks: vec![(0, String::new()); size],
            started: now,
            done: None,
        };
        game.fill(rng);
        game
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

    /// One tap on a slot. A wrong one is ignored, as Odin does.
    fn click(&mut self, i: usize) {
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
            Kind::Melody => {}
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
            Kind::Melody => false,
        }
    }

    fn title(&self) -> String {
        match &self.kind {
            Kind::Panes => "Tap every red pane".into(),
            Kind::Rubix => "Same color all. Tap steps forward only".into(),
            Kind::Numbers => "Click in order!".into(),
            Kind::Starts(letter) => format!("What starts with: '{letter}'?"),
            Kind::Select(color) => format!("Select all the {} items!", color.to_ascii_uppercase()),
            Kind::Melody => String::new(),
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
    best: [Option<f32>; 5],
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

    pub fn click(&mut self, slot: usize, now: Instant) {
        let Some(game) = self.game.as_mut().filter(|g| g.done.is_none()) else { return };
        game.click(slot);
        if game.solved() {
            let time = now.saturating_duration_since(game.started).as_secs_f32();
            game.done = Some(time);
            if self.best[game.index].is_none_or(|best| time < best) {
                self.best[game.index] = Some(time);
                self.dirty = true;
            }
        }
    }

    /// The panel and buttons for a screen of this size.
    pub fn layout(&self, [screen_w, screen_h]: [f32; 2]) -> ([f32; 4], Vec<Button>) {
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
        match &self.game {
            None => {
                out.push(text([x, y + 18.0, w, 12.0], "Terminal practice (best time)".into()));
                let cell = ((w - 12.0) / 2.0).floor().min(160.0);
                let tall = ((h - 56.0) / 3.0).floor().min(36.0);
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
            }
            Some(game) => {
                out.push(text([x, y + 17.0, w, 12.0], game.title()));
                if let Some(time) = game.done {
                    let best = self.best[game.index].unwrap_or(time);
                    let top = (screen_h / 2.0 - 30.0).floor();
                    out.push(text([x, top, w, 12.0], format!("Solved in {time:.2}s")));
                    out.push(text([x, top + 14.0, w, 12.0], format!("Best {best:.2}s")));
                    out.push(button([middle - 50.0, top + 32.0, 100.0, 28.0], "Again", Action::SimStart(game.index)));
                } else {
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
        NAMES
            .iter()
            .zip(self.best)
            .filter_map(|((key, _), best)| Some(format!("sim\t{key}\t{}\n", best?)))
            .collect()
    }

    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            let Some((key, time)) = line.strip_prefix("sim\t").and_then(|l| l.split_once('\t')) else { continue };
            if let (Some(i), Ok(time)) = (NAMES.iter().position(|n| n.0 == key), time.parse::<f32>()) {
                self.best[i] = Some(time).filter(|t| t.is_finite() && *t >= 0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminals::solve;
    use std::time::Duration;

    #[test]
    fn every_type_is_solved_by_following_the_solver() {
        for index in 0..NAMES.len() {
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
    fn wrong_taps_are_ignored() {
        let mut sim = Sim::default();
        assert!(sim.open(Some("numbers")));
        let g = sim.game.as_ref().unwrap();
        let second = cells(2).find(|&i| g.slots[i].count == 2).unwrap();
        sim.click(second, Instant::now());
        sim.click(0, Instant::now());
        sim.click(999, Instant::now());
        assert_eq!(sim.game.as_ref().unwrap().slots[second].id, RED);
        assert!(!sim.open(Some("melody")));
        assert!(sim.back() && !sim.back());
    }

    #[test]
    fn squares_fit_the_screen_and_best_times_save() {
        let mut sim = Sim { best: [Some(2.5), None, None, None, Some(4.0)], ..Default::default() };
        for screen in [[320.0, 180.0], [480.0, 220.0], [240.0, 160.0]] {
            for name in [None, Some("panes"), Some("rubix"), Some("numbers"), Some("starts"), Some("select")] {
                sim.open(name);
                for b in sim.layout(screen).1 {
                    let [x, y, w, h] = b.rect;
                    assert!(x >= 0.0 && y >= 0.0 && x + w <= screen[0] && y + h <= screen[1], "{screen:?} {b:?}");
                    if b.fill.is_some() {
                        assert!(w >= 22.0, "{screen:?} {b:?}");
                    }
                }
            }
        }
        let mut other = Sim::default();
        other.load(&format!("paul\ttrue\nsim\tnope\t1\n{}", sim.serialize()));
        assert_eq!(other.best, sim.best);
    }
}
