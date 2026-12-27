//! Phase 4 puzzle and boss solvers, ported from Odin. Display only.
use crate::draw::{self, outline};
use crate::quiz::ANSWERS;
use crate::scan::Frame;
use crate::text::{raw, strip_codes};
use mod_api::{BlockState, ClientHost, EntityRef, LevelRef};
use mod_api::WorldDrawContext;
use std::ops::ControlFlow;

type Pos = [i32; 3];

const LETTERS: [char; 3] = ['ⓐ', 'ⓑ', 'ⓒ'];

#[derive(Clone, Copy)]
pub struct Config {
    pub terminals: bool,
    pub simon: bool,
    pub sharp: bool,
    pub livid: bool,
    pub weirdos: bool,
    pub quiz: bool,
    pub blaze: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self { terminals: true, simon: true, sharp: true, livid: true, weirdos: true, quiz: true, blaze: true }
    }
}

impl Config {
    pub fn on(mut self, name: &str) -> bool {
        self.flag(name).is_some_and(|f| *f)
    }

    pub fn flag(&mut self, name: &str) -> Option<&mut bool> {
        Some(match name {
            "terminals" => &mut self.terminals,
            "simon" => &mut self.simon,
            "sharp" => &mut self.sharp,
            "livid" => &mut self.livid,
            "weirdos" => &mut self.weirdos,
            "quiz" => &mut self.quiz,
            "blaze" => &mut self.blaze,
            _ => return None,
        })
    }
}

#[derive(Default)]
pub struct Solvers {
    pub config: Config,
    pub dirty: bool,
    pub simon: Simon,
    marked: Vec<Pos>,
    target: Option<Pos>,
    livid: Option<&'static str>,
    livid_body: Option<EntityRef>,
    /// Three Weirdos chests and whether each holds the reward.
    chests: Vec<(Pos, bool)>,
    answers: Vec<String>,
    quiz_marks: Vec<[f64; 3]>,
    /// The right button: 0, 1 or 2 for ⓐ, ⓑ, ⓒ.
    correct: Option<usize>,
    /// The room the player is in.
    pub room: Option<(&'static str, Frame)>,
    /// Blazes by maximum health, lowest first.
    blazes: Vec<(u64, EntityRef)>,
    pub rubix: Option<usize>,
}

#[derive(Default)]
pub struct Simon {
    order: Vec<Pos>,
    next: usize,
    /// The first round shows two lanterns out of order.
    later: bool,
    idle: u32,
}

const START: Pos = [110, 121, 91];

fn grid() -> impl Iterator<Item = Pos> {
    (120..=123).flat_map(|y| (92..=95).map(move |z| [110, y, z]))
}

impl Simon {
    fn clear(&mut self) {
        self.order.clear();
        self.next = 0;
        self.idle = 0;
    }

    /// A block near the device changed. `pressed` is a button that is now powered.
    pub fn change(&mut self, pos: Pos, old: &str, new: &str, pressed: bool, air: usize) {
        if pos == START && new == "stone_button" && pressed {
            self.clear();
            self.later = false;
            return;
        }
        let [x, y, z] = pos;
        if !(120..=123).contains(&y) || !(92..=95).contains(&z) {
            return;
        }
        if x == 111 && old == "sea_lantern" && new == "obsidian" && !self.order.contains(&pos) {
            self.order.push(pos);
            self.idle = 0;
            if !self.later {
                match self.order.len() {
                    2 => self.order.reverse(),
                    3 => {
                        self.order.remove(1);
                    }
                    _ => {}
                }
            }
        } else if x == 110 && new == "air" {
            if air > 8 {
                self.clear();
            }
        } else if x == 110 && old == "stone_button" && new == "stone_button" && pressed {
            self.next = self.order.iter().position(|&p| p == [111, y, z]).map_or(0, |i| i + 1);
            if self.next >= self.order.len() {
                self.clear();
                self.later = true;
            }
        }
    }
}

fn id_of(host: &dyn ClientHost, state: BlockState) -> String {
    state.block().id(host).map(|id| id.trim_start_matches("minecraft:").to_string()).unwrap_or_default()
}

/// `*` stands for one or more characters; the whole line must match.
fn glob(pattern: &str, text: &str) -> bool {
    let trim = |s: &str| s.trim_end_matches(['.', '!']).to_string();
    let (pattern, text) = (trim(pattern), trim(text));
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = text.strip_prefix(first) else { return false };
    let mut parts: Vec<&str> = parts.collect();
    let Some(last) = parts.pop() else { return rest.is_empty() };
    for part in parts {
        let Some(at) = rest.find(part) else { return false };
        rest = &rest[at + part.len()..];
    }
    rest.len() > last.len() && rest.ends_with(last)
}

const RIGHT: [&str; 6] = [
    "The reward is not in my chest!",
    "At least one of them is lying, and the reward is not in *'s chest.",
    "My chest doesn't have the reward. We are all telling the truth.",
    "My chest has the reward and I'm telling the truth!",
    "The reward isn't in any of our chests.",
    "Both of them are telling the truth. Also, * has the reward in their chest.",
];

const WRONG: [&str; 12] = [
    "One of us is telling the truth!",
    "They are both telling the truth. The reward isn't in *'s chest.",
    "We are all telling the truth!",
    "* is telling the truth and the reward is in his chest.",
    "My chest doesn't have the reward. At least one of the others is telling the truth!",
    "One of the others is lying.",
    "They are both telling the truth, the reward is in *'s chest.",
    "They are both lying, the reward is in my chest!",
    "The reward is in my chest.",
    "The reward is not in my chest. They are both lying.",
    "* is telling the truth.",
    "My chest has the reward.",
];

/// The NPC and whether their chest has the reward.
pub fn weirdo(message: &str) -> Option<(&str, bool)> {
    let (npc, said) = message.strip_prefix("[NPC] ")?.split_once(": ")?;
    if RIGHT.iter().any(|p| glob(p, said)) {
        Some((npc, true))
    } else {
        WRONG.iter().any(|p| glob(p, said)).then_some((npc, false))
    }
}

/// Maximum health from a blaze's name tag, "[Lv15] Blaze 900/1,000❤".
pub fn blaze_health(name: &str) -> Option<u64> {
    let (_, hp) = name.trim_end().strip_suffix(['❤', '\u{E010}'])?.split_once("Blaze ")?;
    hp.split_once('/')?.1.replace(',', "").parse().ok()
}

fn around(host: &dyn ClientHost, level: LevelRef, at: [f64; 3], reach: f64) -> Vec<(EntityRef, String)> {
    let mut out = Vec::new();
    let _ = level.visit_entities_in(
        host,
        at.map(|v| v - reach),
        at.map(|v| v + reach),
        &mut |e| {
            let name = e.custom_name(host).ok().flatten().map(|n| raw(&n)).or_else(|| e.name(host));
            if let Some(name) = name {
                out.push((e, strip_codes(&name)));
            }
            ControlFlow::Continue(())
        },
    );
    out
}

fn here(host: &dyn ClientHost) -> Option<([f64; 3], LevelRef)> {
    let player = host.local_player()?;
    Some((player.entity().position_at(host, 1.0)?, player.entity().level(host)?))
}

impl Solvers {
    pub fn block_changed(&mut self, host: &dyn ClientHost, pos: Pos, old: BlockState, new: BlockState) {
        let Some((_, level)) = here(host) else { return };
        let (old, new) = (id_of(host, old), id_of(host, new));
        if pos == [5, 108, 43] {
            self.livid = match new.as_str() {
                "white_wool" => Some("Vendetta"),
                "magenta_wool" => Some("Crossed"),
                "yellow_wool" => Some("Arcade"),
                "lime_wool" => Some("Smile"),
                "gray_wool" => Some("Doctor"),
                "purple_wool" => Some("Purple"),
                "blue_wool" => Some("Scream"),
                "green_wool" => Some("Frog"),
                "red_wool" => Some("Hockey"),
                _ => self.livid,
            };
        }
        let [x, y, z] = pos;
        if z == 50 && [64, 66, 68].contains(&x) && [126, 128, 130].contains(&y) {
            if old == "emerald_block" && new == "blue_terracotta" {
                self.marked.push(pos);
                if self.target == Some(pos) {
                    self.target = None;
                }
            } else if old == "blue_terracotta" && new == "emerald_block" {
                self.marked.retain(|&p| p != pos);
                self.target = Some(pos);
            }
        }
        if (110..=111).contains(&x) && (120..=123).contains(&y) && (91..=95).contains(&z) {
            let pressed = level.block_property(host, pos, "powered") == Some("true");
            let air = grid()
                .filter(|&p| level.block_state(host, p).is_some_and(|s| id_of(host, s) == "air"))
                .count();
            self.simon.change(pos, &old, &new, pressed, air);
        }
    }

    /// `clearing` is the dungeon before the boss; `floor` is "F7", "M5" and so on.
    pub fn tick(&mut self, host: &dyn ClientHost, clearing: bool, floor: &str, ticks: u32) {
        let Some((at, level)) = here(host) else { return };
        // A first round that has gone quiet with the buttons out is over.
        if !self.simon.later && !self.simon.order.is_empty() {
            self.simon.idle += 1;
            if self.simon.idle > 11
                && grid()
                    .filter(|&p| level.block_state(host, p).is_some_and(|s| id_of(host, s) == "stone_button"))
                    .count()
                    > 8
            {
                self.simon.later = true;
            }
        }
        if ticks % 10 != 0 {
            return;
        }
        self.quiz_marks.clear();
        self.blazes.clear();
        self.livid_body = None;
        if clearing {
            if !self.answers.is_empty() || self.config.blaze {
                // The blaze room is tall.
                let reach = if self.room.is_some_and(|r| r.0.ends_with(" Blaze")) { 64.0 } else { 24.0 };
                for (entity, name) in around(host, level, at, reach) {
                    if self.right_option(&name).is_some() {
                        self.quiz_marks.extend(entity.position(host));
                    }
                    if let Some(hp) = blaze_health(&name) {
                        self.blazes.push((hp, entity));
                    }
                }
                self.blazes.sort_by_key(|b| b.0);
            }
        } else if matches!(floor, "F5" | "M5") {
            if let Some(livid) = self.livid {
                let wanted = format!("{livid} Livid");
                self.livid_body = around(host, level, at, 40.0).into_iter().find(|e| e.1 == wanted).map(|e| e.0);
            }
        }
    }

    /// Returns an alert naming the quiz answer.
    pub fn chat(&mut self, host: &dyn ClientHost, message: &str) -> Option<String> {
        if let Some((npc, right)) = weirdo(message) {
            let Some((at, level)) = here(host) else { return None };
            let Some(stand) = around(host, level, at, 16.0).into_iter().find(|e| e.1 == npc) else { return None };
            let Some(p) = stand.0.position(host) else { return None };
            let [x, z] = [p[0].floor() as i32, p[2].floor() as i32];
            for [dx, dz] in [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]] {
                let pos = [x + dx, 69, z + dz];
                if level.block_state(host, pos).is_some_and(|s| id_of(host, s).ends_with("chest")) {
                    self.chests.retain(|c| c.0 != pos);
                    self.chests.push((pos, right));
                    break;
                }
            }
        }
        self.quiz(message)
    }

    /// Reads Oruo's questions and the ⓐ ⓑ ⓒ answer lines from chat, as Odin does.
    fn quiz(&mut self, message: &str) -> Option<String> {
        let mut alert = None;
        for line in message.lines().map(str::trim) {
            if line.starts_with("[STATUE] Oruo the Omniscient: ") && line.ends_with("correctly!") {
                self.answers.clear();
                self.correct = None;
                self.quiz_marks.clear();
                continue;
            }
            if line == "What SkyBlock year is it?" {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                self.answers = vec![format!("Year {}", now.saturating_sub(1_560_276_000) / 446_400 + 1)];
                self.correct = None;
            } else if let Some((_, answers)) = ANSWERS.iter().find(|a| line.contains(a.0)) {
                self.answers = answers.iter().map(|a| a.to_string()).collect();
                self.correct = None;
            }
            if let Some((i, option)) = self.right_option(line) {
                self.correct = Some(i);
                if self.config.quiz {
                    alert = Some(format!("Quiz: {} {option}", LETTERS[i]));
                }
            }
        }
        alert
    }

    /// The letter and text of an answer line, if it is a right one.
    fn right_option<'a>(&self, line: &'a str) -> Option<(usize, &'a str)> {
        let (at, i) = LETTERS.iter().enumerate().find_map(|(i, &c)| line.find(c).map(|at| (at, i)))?;
        let option = line[at + LETTERS[i].len_utf8()..].trim();
        // Whole words only, so "15 Fairy Souls" does not pass for "5 Fairy Souls".
        let right = |a: &String| {
            option.strip_suffix(a.as_str()).is_some_and(|rest| rest.is_empty() || rest.ends_with(' '))
        };
        self.answers.iter().any(right).then_some((i, option))
    }

    /// Forgets the run.
    pub fn leave(&mut self) {
        *self = Solvers { config: self.config, dirty: self.dirty, ..Default::default() };
    }

    /// Lower Blaze goes from the most health down, Higher Blaze from the least up.
    fn descending(&self) -> Option<bool> {
        match self.room?.0 {
            "Lower Blaze" => Some(true),
            "Higher Blaze" => Some(false),
            _ => None,
        }
    }

    /// Blazes to mark: the shooting order, or both ends in an unknown room.
    fn blaze_order(&self) -> Vec<(EntityRef, u32, String)> {
        let Some(descending) = self.descending() else {
            let ends = [(self.blazes.first(), draw::GREEN, "Lowest"), (self.blazes.last(), draw::AQUA, "Highest")];
            return ends.into_iter().filter_map(|(b, color, label)| Some((b?.1, color, label.into()))).collect();
        };
        let mut all: Vec<EntityRef> = self.blazes.iter().map(|b| b.1).collect();
        if descending {
            all.reverse();
        }
        let color = |i| [draw::GREEN, draw::GOLD, draw::RED].get(i).copied().unwrap_or(draw::WHITE);
        all.into_iter().enumerate().map(|(i, e)| (e, color(i), (i + 1).to_string())).collect()
    }

    /// What `/odin room` reports about the quiz.
    pub fn status(&self) -> Option<String> {
        (self.room?.0 == "Quiz").then(|| {
            format!("{} known answers, right one: {}", self.answers.len(), self.correct.map_or('-', |i| LETTERS[i]))
        })
    }

    pub fn draw(&self, host: &dyn ClientHost, draw: &mut dyn WorldDrawContext) {
        let c = self.config;
        let mut lines = Vec::new();
        let mut cube = |p: Pos, color: u32| {
            let min = p.map(f64::from);
            outline(min, min.map(|v| v + 1.0), color, &mut lines);
        };
        if c.sharp {
            self.marked.iter().for_each(|&p| cube(p, 0xFFFF5555));
            self.target.into_iter().for_each(|p| cube(p, 0xFF55FF55));
        }
        if c.weirdos {
            self.chests.iter().for_each(|&(p, right)| cube(p, if right { 0xFF55FF55 } else { 0xFFFF5555 }));
        }
        if c.simon {
            for (i, &p) in self.simon.order.iter().enumerate().skip(self.simon.next) {
                let [x, y, z] = p.map(f64::from);
                let color = match i - self.simon.next {
                    0 => 0xFF55FF55,
                    1 => 0xFFFFAA00,
                    _ => 0xFFFF5555,
                };
                outline([x - 0.15, y + 0.37, z + 0.3], [x + 0.05, y + 0.63, z + 0.7], color, &mut lines);
            }
        }
        if c.quiz {
            // Odin's button positions; the name tags are the fallback.
            if let (Some(("Quiz", frame)), Some(i)) = (self.room, self.correct) {
                let at = frame.real([[20, 69, 6], [15, 69, 9], [10, 69, 6]][i]);
                let [x, y, z] = draw::middle(at);
                draw::cube(at, draw::GREEN, &mut lines);
                draw::line([x, y, z], [x, y + 12.0, z], draw::GREEN, &mut lines);
                draw::tag(draw, [x, y + 2.0, z], &format!("{} Correct", LETTERS[i]));
            } else {
                for &[x, y, z] in &self.quiz_marks {
                    outline([x - 0.5, y - 0.5, z - 0.5], [x + 0.5, y + 0.5, z + 0.5], draw::GREEN, &mut lines);
                    draw::tag(draw, [x, y + 0.6, z], "Correct");
                }
            }
        }
        if c.blaze {
            let mut previous = None;
            for (i, (blaze, color, label)) in self.blaze_order().into_iter().enumerate() {
                let Some([x, y, z]) = blaze.position(host) else { continue };
                outline([x - 0.5, y - 2.0, z - 0.5], [x + 0.5, y, z + 0.5], color, &mut lines);
                draw::tag(draw, [x, y + 0.5, z], &label);
                if i < 3 {
                    if let Some(from) = previous.replace([x, y - 1.0, z]).filter(|_| self.descending().is_some()) {
                        draw::line(from, [x, y - 1.0, z], color, &mut lines);
                    }
                }
            }
        }
        if c.livid {
            if let Some([x, y, z]) = self.livid_body.and_then(|e| e.position(host)) {
                outline([x - 0.4, y, z - 0.4], [x + 0.4, y + 1.9, z + 0.4], 0xFF55FF55, &mut lines);
                draw::tag(draw, [x, y + 2.4, z], "Real Livid");
            }
        }
        if !lines.is_empty() {
            let _ = draw.lines(&lines);
        }
    }

    pub fn serialize(&self) -> String {
        LIST.iter().map(|(name, _)| format!("solver\t{name}\t{}\n", self.config.on(name))).collect()
    }

    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            let mut parts = line.split('\t');
            if let (Some("solver"), Some(name), Some(Ok(on))) =
                (parts.next(), parts.next(), parts.next().map(str::parse))
            {
                if let Some(flag) = self.config.flag(name) {
                    *flag = on;
                }
            }
        }
    }
}

/// Flag name and menu label.
pub const LIST: [(&str, &str); 7] = [
    ("terminals", "Terminals"),
    ("simon", "Simon Says"),
    ("sharp", "Sharp Shooter"),
    ("livid", "Livid"),
    ("weirdos", "Three Weirdos"),
    ("quiz", "Quiz"),
    ("blaze", "Blaze"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npc_lines_and_blaze_tags() {
        assert_eq!(weirdo("[NPC] Baxter: The reward is not in my chest!"), Some(("Baxter", true)));
        assert_eq!(weirdo("[NPC] Hope: My chest has the reward."), Some(("Hope", false)));
        assert_eq!(weirdo("[NPC] Hope: Hello there"), None);
        assert_eq!(blaze_health("[Lv15] Blaze 900/1,200❤"), Some(1200));
        // Odin's pattern has a symbol's gap before the name.
        assert_eq!(blaze_health("[Lv15]  Blaze 10,000/10,000❤"), Some(10_000));
    }

    #[test]
    fn every_quiz_question_finds_its_button() {
        for (question, answers) in ANSWERS {
            for answer in *answers {
                for (i, letter) in LETTERS.into_iter().enumerate() {
                    let mut s = Solvers::default();
                    assert_eq!(s.quiz(&format!("          {question}")), None);
                    for (k, other) in LETTERS.into_iter().enumerate().filter(|o| o.0 != i) {
                        assert_eq!(s.quiz(&format!("     {other} Wrong answer {k}")), None);
                    }
                    assert!(s.quiz(&format!("     {letter} {answer}")).is_some(), "{question}");
                    assert_eq!(s.correct, Some(i));
                }
            }
        }
    }

    #[test]
    fn quiz_details() {
        let mut s = Solvers::default();
        s.quiz("What is the status of Livid?");
        s.quiz("ⓒ Master Necromancer");
        assert_eq!(s.correct, Some(2));
        s.quiz("[STATUE] Oruo the Omniscient: Steve answered Question #1 correctly!");
        assert_eq!(s.correct, None);
        s.quiz("How many Fairy Souls are there in Jerry's Workshop?");
        assert_eq!(s.quiz("ⓑ 15 Fairy Souls"), None);
        assert!(s.quiz("ⓐ 5 Fairy Souls").is_some());
        // The whole question in one message works too.
        assert!(s.quiz("What is the status of Scarf?\n ⓐ Stalker\n ⓑ Apprentice Necromancer").is_some());
        assert_eq!(s.correct, Some(1));
        s.quiz("What SkyBlock year is it?");
        let year = s.answers[0].clone();
        assert!(s.quiz(&format!("ⓒ {year}")).is_some());
    }

    #[test]
    fn simon_first_round_and_press() {
        let mut s = Simon::default();
        for z in [92, 93] {
            s.change([111, 120, z], "sea_lantern", "obsidian", false, 0);
        }
        assert_eq!(s.order, [[111, 120, 93], [111, 120, 92]]);
        s.change([110, 120, 93], "stone_button", "stone_button", true, 0);
        assert_eq!(s.next, 1);
    }
}
