//! Phase 4 puzzle and boss solvers, ported from Odin. Display only.
use crate::draw::{self, outline};
use crate::quiz::ANSWERS;
use crate::scan::Frame;
use crate::ui::{Line, pair};
use crate::text::{raw, strip_codes};
use mod_api::{BlockState, ClientHost, EntityRef, LevelRef};
use mod_api::WorldDrawContext;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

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
    /// Sharp Shooter aim spots.
    pub aim: bool,
    pub quiz_timer: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self { terminals: true, simon: true, sharp: true, livid: true, weirdos: true, quiz: true, blaze: true, aim: false, quiz_timer: true }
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
            "aim" => &mut self.aim,
            "quiz-timer" => &mut self.quiz_timer,
            _ => return None,
        })
    }
}

#[derive(Default)]
pub struct Solvers {
    pub config: Config,
    pub dirty: bool,
    pub simon: Simon,
    sharp: crate::sharp::Sharp,
    livid: Option<&'static str>,
    livid_body: Option<EntityRef>,
    /// Three Weirdos chests and whether each holds the reward.
    chests: Vec<(Pos, bool)>,
    /// NPCs heard whose chest is not found yet.
    unplaced: Vec<(String, bool)>,
    answers: Vec<String>,
    /// The current question as seen in chat, known or not.
    question: Option<String>,
    /// The last line that was no question, in case the next one wraps from it.
    lead: String,
    /// The ⓐ ⓑ ⓒ texts seen for this question, and when the last one came.
    options: [Option<String>; 3],
    options_at: Option<Instant>,
    /// Oruo has spoken, so lines ending in "?" may be questions.
    asking: bool,
    reported: bool,
    /// The last question nothing matched, for `/odin room`.
    unmatched: Option<String>,
    quiz_marks: Vec<[f64; 3]>,
    /// The right button: 0, 1 or 2 for ⓐ, ⓑ, ⓒ.
    correct: Option<usize>,
    /// The room the player is in.
    pub room: Option<(&'static str, Frame)>,
    /// Blazes by maximum health, lowest first.
    blazes: Vec<(u64, EntityRef)>,
    /// Name tags of shot blazes: they may still stand.
    dead: Vec<u32>,
    /// The last blaze listed was just shot.
    pub blaze_solved: bool,
    /// Count them even with the Blaze solver off.
    pub count_blazes: bool,
    pub rubix: Option<usize>,
    /// The wait before Oruo's next question: when it ends and which of three.
    quiz_wait: Option<(Instant, u8)>,
    /// Until when the F5 Livids cannot be hurt.
    livid_safe: Option<Instant>,
}

#[derive(Default)]
pub struct Simon {
    order: Vec<Pos>,
    next: usize,
    /// The first round shows two lanterns out of order.
    later: bool,
    idle: u32,
    /// Start button presses in the first round.
    starts: u8,
    /// Ticks until the device opens: presses before are not counted.
    wait: u32,
}

const START: Pos = [110, 121, 91];

fn grid() -> impl Iterator<Item = Pos> {
    (120..=123).flat_map(|y| (92..=95).map(move |z| [110, y, z]))
}

impl Simon {
    /// The length of the sequence, if `button` is its last one. The buttons
    /// are one block in front of the lanterns.
    pub fn finished(&self, [x, y, z]: Pos) -> Option<usize> {
        (self.order.last() == Some(&[x + 1, y, z])).then_some(self.order.len())
    }

    /// Whether a press on `pos` is one Odin lets through: with `wrong`, only
    /// the next button; with `start`, at most that many on the start button
    /// in the first round. Unsure: it is.
    pub fn allows(&mut self, pos @ [x, y, z]: Pos, wrong: bool, start: Option<u8>) -> bool {
        if pos == START {
            let Some(most) = start.filter(|_| !self.later && self.wait == 0) else { return true };
            self.starts = self.starts.saturating_add(1);
            return self.starts <= most;
        }
        let button = x == 110 && (120..=123).contains(&y) && (92..=95).contains(&z);
        !(wrong && button) || self.order.get(self.next).is_none_or(|&want| want == [111, y, z])
    }

    /// Storm is down: as Odin has it, the device opens 64 ticks later.
    fn storm_down(&mut self) {
        (self.starts, self.wait) = (0, 64);
    }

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

/// Single spaces and plain apostrophes.
fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").replace(['’', '‘'], "'")
}

/// The letter and text of an answer line.
fn option(line: &str) -> Option<(usize, &str)> {
    let (at, i) = LETTERS.iter().enumerate().find_map(|(i, &c)| line.find(c).map(|at| (at, i)))?;
    Some((i, line[at + LETTERS[i].len_utf8()..].trim()))
}

/// The answers to a question in this line.
fn known(line: &str) -> Option<Vec<String>> {
    let line = tidy(line).to_ascii_lowercase();
    if line.contains("what skyblock year is it?") {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        return Some(vec![format!("Year {}", now.saturating_sub(1_560_276_000) / 446_400 + 1)]);
    }
    let (_, answers) = ANSWERS.iter().find(|a| line.contains(&tidy(a.0).to_ascii_lowercase()))?;
    Some(answers.iter().map(|a| a.to_string()).collect())
}

fn id_of(host: &dyn ClientHost, state: BlockState) -> String {
    state.block().id(host).map(|id| id.trim_start_matches("minecraft:").to_string()).unwrap_or_default()
}

/// The real Livid by the wool that shows it, at [5, 108, 43].
fn livid_of(id: &str) -> Option<&'static str> {
    Some(match id {
        "white_wool" => "Vendetta",
        "magenta_wool" => "Crossed",
        "yellow_wool" => "Arcade",
        "lime_wool" => "Smile",
        "gray_wool" => "Doctor",
        "purple_wool" => "Purple",
        "blue_wool" => "Scream",
        "green_wool" => "Frog",
        "red_wool" => "Hockey",
        _ => return None,
    })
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

/// How far to read name tags for the quiz answers and the blazes, if at all.
/// An unknown room may be either.
fn tag_reach(room: Option<&str>, quiz: bool, blaze: bool) -> Option<f64> {
    match room {
        None => (quiz || blaze).then_some(24.0),
        Some("Quiz") => quiz.then_some(24.0),
        // The blaze room is tall.
        Some(r) if r.ends_with(" Blaze") => blaze.then_some(64.0),
        Some(_) => None,
    }
}

/// Named entities nearby; with `stands`, only armour stands are asked.
fn around(host: &dyn ClientHost, level: LevelRef, at: [f64; 3], reach: f64, stands: bool) -> Vec<(EntityRef, String)> {
    let mut out = Vec::new();
    let _ = level.visit_entities_in(
        host,
        at.map(|v| v - reach),
        at.map(|v| v + reach),
        &mut |e| {
            if stands && !e.kind(host).and_then(|k| k.id(host)).is_some_and(|id| &*id == "minecraft:armor_stand") {
                return ControlFlow::Continue(());
            }
            let name = e.custom_name(host).ok().flatten().map(|n| raw(&n)).or_else(|| e.name(host));
            if let Some(name) = name {
                out.push((e, strip_codes(&name)));
            }
            ControlFlow::Continue(())
        },
    );
    out
}

/// Whether the blaze under a name tag is dead; its id is one below the tag's.
fn shot(host: &dyn ClientHost, tag: EntityRef) -> bool {
    let blaze = tag.id().checked_sub(1).and_then(|id| host.entity(id));
    blaze.is_some_and(|b| {
        b.is_alive(host) == Some(false) && b.kind(host).and_then(|k| k.id(host)).is_some_and(|id| &*id == "minecraft:blaze")
    })
}

fn here(host: &dyn ClientHost) -> Option<([f64; 3], LevelRef)> {
    let player = host.local_player()?;
    Some((player.entity().position_at(host, 1.0)?, player.entity().level(host)?))
}

impl Solvers {
    pub fn block_changed(&mut self, host: &dyn ClientHost, pos: Pos, old: BlockState, new: BlockState) {
        let [x, y, z] = pos;
        let sharp = z == 50 && [64, 66, 68].contains(&x) && [126, 128, 130].contains(&y);
        let simon = (110..=111).contains(&x) && (120..=123).contains(&y) && (91..=95).contains(&z);
        // Most block changes are none of these: ask the game nothing.
        if !(sharp || simon) {
            return;
        }
        let Some((_, level)) = here(host) else { return };
        let (old, new) = (id_of(host, old), id_of(host, new));
        if sharp {
            if old == "emerald_block" && new == "blue_terracotta" {
                self.sharp.went_out(pos);
            } else if old == "blue_terracotta" && new == "emerald_block" {
                self.sharp.lit(pos);
            }
        }
        if simon {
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
        self.simon.wait = self.simon.wait.saturating_sub(1);
        self.sharp.stand(at);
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
                self.simon.starts = 0;
            }
        }
        if !self.blazes.is_empty() {
            let dead = &mut self.dead;
            let before = dead.len();
            self.blazes.retain(|&(_, tag)| {
                if shot(host, tag) {
                    dead.push(tag.id());
                    return false;
                }
                tag.position(host).is_some()
            });
            // As Odin: only a death can solve it, not a tag going out of sight.
            self.blaze_solved |= self.dead.len() > before && self.blazes.is_empty();
        }
        if ticks % 10 != 0 {
            return;
        }
        self.quiz_marks.clear();
        self.livid_body = None;
        self.find_chests(host);
        let room = self.room.map(|r| r.0);
        let blaze = self.config.blaze || self.count_blazes;
        self.keep_blazes(clearing && blaze && room.is_none_or(|r| r.ends_with(" Blaze")));
        if clearing {
            if let Some(reach) = tag_reach(room, !self.answers.is_empty(), blaze) {
                for (entity, name) in around(host, level, at, reach, true) {
                    if option(&name).is_some_and(|(_, text)| self.right(text)) {
                        self.quiz_marks.extend(entity.position(host));
                    }
                    if let Some(hp) = blaze_health(&name).filter(|_| !self.dead.contains(&entity.id()) && !shot(host, entity)) {
                        self.add_blaze(hp, entity);
                    }
                }
                self.blazes.sort_by_key(|b| b.0);
            }
        } else if matches!(floor, "F5" | "M5") {
            // Read, not waited for: the wool may be set before we see it change.
            let wool = level.block_state(host, [5, 108, 43]).map(|s| id_of(host, s));
            self.livid = wool.as_deref().and_then(livid_of).or(self.livid);
            if let Some(livid) = self.livid {
                let wanted = format!("{livid} Livid");
                // Livid is a player, not an armour stand.
                self.livid_body = around(host, level, at, 40.0, false).into_iter().find(|e| e.1 == wanted).map(|e| e.0);
            }
        }
    }

    /// Outside the blaze room the list is forgotten. Inside, a blaze stays
    /// until its tag unloads or it dies, also beyond the reach of a scan.
    fn keep_blazes(&mut self, keep: bool) {
        if !keep {
            self.blazes.clear();
        }
    }

    fn add_blaze(&mut self, hp: u64, tag: EntityRef) {
        self.blazes.retain(|b| b.1.id() != tag.id());
        self.blazes.push((hp, tag));
    }

    /// Marks the chests of the NPCs heard so far. An NPC or chest that is not
    /// loaded yet is tried again.
    fn find_chests(&mut self, host: &dyn ClientHost) {
        if self.unplaced.is_empty() {
            return;
        }
        let Some((at, level)) = here(host) else { return };
        let stands = around(host, level, at, 16.0, true);
        self.place_chests(
            |npc| stands.iter().find(|e| e.1 == npc)?.0.position(host),
            |pos| level.block_state(host, pos).is_some_and(|s| id_of(host, s).ends_with("chest")),
        );
    }

    fn place_chests(&mut self, npc_at: impl Fn(&str) -> Option<[f64; 3]>, chest: impl Fn(Pos) -> bool) {
        // Odin's side first: one block along the room's x from the NPC.
        let odin = self.room.filter(|r| r.0 == "Three Weirdos").map(|(_, f)| {
            let [a, b] = [f.real([0, 0, 0]), f.real([1, 0, 0])];
            [b[0] - a[0], b[2] - a[2]]
        });
        let chests = &mut self.chests;
        self.unplaced.retain(|(npc, right)| {
            let Some(p) = npc_at(npc) else { return true };
            let [x, z] = [p[0].floor() as i32, p[2].floor() as i32];
            let sides = [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]];
            let found = odin.into_iter().chain(sides).map(|[dx, dz]| [x + dx, 69, z + dz]).find(|&pos| chest(pos));
            let Some(pos) = found else { return true };
            chests.retain(|c| c.0 != pos);
            chests.push((pos, *right));
            false
        });
    }

    /// Notes what a Three Weirdos NPC said.
    fn heard_weirdo(&mut self, message: &str) -> bool {
        let weirdos = self.room.is_none_or(|r| r.0 == "Three Weirdos");
        let Some((npc, right)) = weirdo(message).filter(|_| weirdos) else { return false };
        self.unplaced.retain(|u| u.0 != npc);
        self.unplaced.push((npc.to_string(), right));
        true
    }

    /// Countdowns for the boss timer box.
    pub fn lines(&self, now: Instant) -> Vec<Line> {
        let left = |end: Instant| Some(end.saturating_duration_since(now).as_secs_f32()).filter(|&s| s > 0.0);
        let mut out = Vec::new();
        if let Some((end, stage)) = self.quiz_wait.filter(|_| self.config.quiz_timer) {
            if let Some(secs) = left(end) {
                out.extend(pair(&format!("Quiz {stage}/3"), format!("{secs:.1}s")));
            }
        }
        if let Some(secs) = self.livid_safe.and_then(left).filter(|_| self.config.livid) {
            out.extend(pair("Livid safe", format!("{secs:.1}s")));
        }
        out
    }

    /// Starts and stops the countdowns, on Odin's lines and times.
    fn countdowns(&mut self, line: &str, now: Instant) {
        const ORUO: &str = "[STATUE] Oruo the Omniscient: ";
        if line == "[BOSS] Livid: Welcome, you've arrived right on time. I am Livid, the Master of Shadows." {
            self.livid_safe = Some(now + Duration::from_secs(17));
        }
        let Some(said) = line.strip_prefix(ORUO) else { return };
        let wait = |ms, stage| Some((now + Duration::from_millis(ms), stage));
        if said.starts_with("I am Oruo the Omniscient.") {
            self.quiz_wait = wait(11_000, 1);
        } else if said.starts_with("2 questions left...") {
            self.quiz_wait = wait(5_000, 2);
        } else if said == "One more question!" {
            self.quiz_wait = wait(5_000, 3);
        } else if said.ends_with("answered the final question correctly!") {
            self.quiz_wait = None;
        }
    }

    /// Returns an alert naming the quiz answer.
    /// `server` is server time, which the countdowns run on.
    pub fn chat(&mut self, host: &dyn ClientHost, message: &str, server: Instant) -> Option<String> {
        // The device opens anew after this line.
        if message == "[BOSS] Storm: I should have known that I stood no chance." {
            self.simon.storm_down();
        }
        if message.contains(" completed a device! (") {
            let own = host.local_player().and_then(|p| p.entity().name(host));
            if let (Some(own), Some((at, _))) = (own, here(host)) {
                self.sharp.chat(message, &own, at);
            }
        }
        // A device left half done keeps its marks no longer.
        if message == "The Core entrance is opening!" {
            self.sharp = Default::default();
        }
        if self.heard_weirdo(message) {
            self.find_chests(host);
        }
        self.countdowns(message, server);
        self.quiz(message, Instant::now())
    }

    /// Reads Oruo's questions and the ⓐ ⓑ ⓒ answer lines from chat, as Odin
    /// does, in whichever order they come.
    fn quiz(&mut self, message: &str, now: Instant) -> Option<String> {
        let mut alert = None;
        for line in message.lines().map(str::trim) {
            if line.starts_with("[STATUE] Oruo the Omniscient: ") {
                self.asking = true;
                if line.ends_with("correctly!") {
                    self.clear_question();
                    continue;
                }
            }
            if line.starts_with(LETTERS) {
                if let Some((i, text)) = option(line) {
                    self.add_option(i, tidy(text), now);
                }
            } else {
                self.read_question(line, now);
            }
            if self.correct.is_none() {
                self.correct = self.options.iter().position(|o| o.as_deref().is_some_and(|o| self.right(o)));
                if let Some(i) = self.correct.filter(|_| self.config.quiz) {
                    let text = self.options[i].as_deref().unwrap_or_default();
                    alert = Some(format!("Quiz: {} {text}", LETTERS[i]));
                }
            }
        }
        alert
    }

    fn read_question(&mut self, line: &str, now: Instant) {
        // Chat from players has a colon; Oruo's questions do not.
        if line.is_empty() || (line.contains(": ") && !line.starts_with("[STATUE]")) {
            return;
        }
        let joined = format!("{} {line}", self.lead);
        let found = known(line).or_else(|| known(&joined));
        let unknown = found.is_none();
        let asked = line.ends_with('?')
            && !line.contains(':')
            && (self.asking || self.room.is_some_and(|r| r.0 == "Quiz"));
        if unknown && !asked {
            if !line.contains(['#', ':']) {
                self.lead = line.into();
            }
            return;
        }
        let seen = self.options.iter().any(Option::is_some);
        // An unknown line right after a known question is the rest of it.
        if unknown && !seen && !self.answers.is_empty() {
            return;
        }
        // Options from an earlier question must not meet this one.
        let old = self.options_at.is_some_and(|at| now.duration_since(at) > Duration::from_secs(2));
        let text = tidy(if unknown { &joined } else { line });
        if self.question.is_some() || old {
            self.clear_question();
        }
        self.lead.clear();
        self.question = Some(text);
        self.answers = found.unwrap_or_default();
    }

    fn add_option(&mut self, i: usize, text: String, now: Instant) {
        // A letter coming round again with other text is a new question.
        if self.options[i].as_ref().is_some_and(|old| *old != text) {
            self.clear_question();
        }
        self.options[i] = Some(text);
        self.options_at = Some(now);
    }

    fn clear_question(&mut self) {
        self.answers.clear();
        self.question = None;
        self.lead.clear();
        self.options = Default::default();
        self.options_at = None;
        self.correct = None;
        self.reported = false;
        self.quiz_marks.clear();
    }

    /// Whole words only, so "15 Fairy Souls" does not pass for "5 Fairy Souls".
    fn right(&self, option: &str) -> bool {
        let option = tidy(option).to_ascii_lowercase();
        self.answers.iter().any(|a| {
            let a = tidy(a).to_ascii_lowercase();
            option.strip_suffix(&a).is_some_and(|rest| rest.is_empty() || rest.ends_with(' '))
        })
    }

    /// Says once that a whole question matched nothing, so it can be reported.
    /// Waits a moment, in case the question line is still to come.
    pub fn quiz_report(&mut self, now: Instant) -> Option<String> {
        if !self.config.quiz || self.reported || self.correct.is_some() {
            return None;
        }
        if now.duration_since(self.options_at?) < Duration::from_secs(1) {
            return None;
        }
        let [Some(a), Some(b), Some(c)] = &self.options else { return None };
        let question = self.question.as_deref().unwrap_or("(question not seen)");
        let text = format!("{question} | ⓐ {a} | ⓑ {b} | ⓒ {c}");
        let message = format!("Quiz: no answer matched, please report: {text}");
        self.reported = true;
        self.unmatched = Some(text);
        Some(message)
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
        let quiz = self.room?.0 == "Quiz";
        let now = quiz.then(|| {
            format!("{} known answers, right one: {}", self.answers.len(), self.correct.map_or('-', |i| LETTERS[i]))
        });
        match (&self.unmatched, now) {
            (Some(q), Some(now)) => Some(format!("{now}; unmatched: {q}")),
            (Some(q), None) => Some(format!("Unmatched quiz question: {q}")),
            (None, now) => now,
        }
    }

    pub fn draw(&self, host: &dyn ClientHost, draw: &mut dyn WorldDrawContext) {
        let c = self.config;
        let mut lines = Vec::new();
        let mut cube = |p: Pos, color: u32| draw::cube(p, color, &mut lines);
        if c.sharp {
            self.sharp.marked.iter().for_each(|&p| cube(p, draw::RED));
            self.sharp.target.into_iter().for_each(|p| cube(p, draw::GREEN));
        }
        if c.weirdos {
            self.chests.iter().for_each(|&(p, right)| cube(p, if right { draw::GREEN } else { draw::RED }));
        }
        if let Some(target) = self.sharp.target.filter(|_| c.sharp && c.aim) {
            let spots = crate::sharp::aim_spots(&self.sharp.marked, target);
            for ([x, y], color) in spots.into_iter().zip([draw::GREEN, draw::GOLD, draw::RED]) {
                draw::outline_far([x - 0.2, y - 0.2, 49.8], [x + 0.2, y + 0.2, 50.0], color, &mut lines);
            }
        }
        if c.simon {
            for (i, &p) in self.simon.order.iter().enumerate().skip(self.simon.next) {
                let [x, y, z] = p.map(f64::from);
                let color = match i - self.simon.next {
                    0 => draw::GREEN,
                    1 => draw::GOLD,
                    _ => draw::RED,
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
                draw::tag_far(draw, [x, y + 2.0, z], &format!("{} Correct", LETTERS[i]));
            } else {
                for &[x, y, z] in &self.quiz_marks {
                    outline([x - 0.5, y - 0.5, z - 0.5], [x + 0.5, y + 0.5, z + 0.5], draw::GREEN, &mut lines);
                    draw::tag_far(draw, [x, y + 0.6, z], "Correct");
                }
            }
        }
        if c.blaze {
            let mut previous = None;
            for (i, (blaze, color, label)) in self.blaze_order().into_iter().enumerate() {
                let Some([x, y, z]) = blaze.position(host) else { continue };
                draw::mob_far([x - 0.5, y - 2.0, z - 0.5], [x + 0.5, y, z + 0.5], color, &mut lines);
                // The next ones to shoot are always numbered.
                if i < 3 {
                    draw::tag_far(draw, [x, y + 0.5, z], &label);
                } else {
                    draw::tag(draw, [x, y + 0.5, z], &label);
                }
                if i < 3 {
                    if let Some(from) = previous.replace([x, y - 1.0, z]).filter(|_| self.descending().is_some()) {
                        draw::line(from, [x, y - 1.0, z], color, &mut lines);
                    }
                }
            }
        }
        if c.livid {
            if let Some([x, y, z]) = self.livid_body.and_then(|e| e.position(host)) {
                draw::mob_far([x - 0.4, y, z - 0.4], [x + 0.4, y + 1.9, z + 0.4], draw::GREEN, &mut lines);
                draw::tag_far(draw, [x, y + 2.4, z], "Real Livid");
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
    fn name_tags_are_read_only_where_they_are_needed() {
        assert_eq!(tag_reach(Some("Quiz"), true, true), Some(24.0));
        assert_eq!(tag_reach(Some("Quiz"), false, true), None);
        for room in ["Higher Blaze", "Lower Blaze"] {
            assert_eq!(tag_reach(Some(room), false, true), Some(64.0));
            assert_eq!(tag_reach(Some(room), true, false), None);
        }
        assert_eq!(tag_reach(Some("Altar"), true, true), None);
        // A room not recognised keeps the old reading.
        assert_eq!(tag_reach(None, true, false), Some(24.0));
        assert_eq!(tag_reach(None, false, true), Some(24.0));
        assert_eq!(tag_reach(None, false, false), None);
    }

    #[test]
    fn simon_presses_that_are_let_through() {
        let mut simon = Simon::default();
        let button = |y, z| [110, y, z];
        // Nothing seen yet: unsure.
        assert!(simon.allows(button(120, 92), true, None));
        for (y, z) in [(120, 92), (121, 93)] {
            simon.change([111, y, z], "sea_lantern", "obsidian", false, 0);
        }
        // The first round turns the first two round.
        assert!(simon.allows(button(121, 93), true, None));
        assert!(!simon.allows(button(120, 92), true, None));
        assert!(simon.allows(button(120, 92), false, None));
        // Blocks that are not the device's buttons are untouched.
        assert!(simon.allows([109, 120, 92], true, None) && simon.allows(START, true, None));
        for _ in 0..4 {
            assert!(simon.allows(START, false, Some(4)));
        }
        assert!(!simon.allows(START, false, Some(4)));
        // Before the device opens a press is neither counted nor blocked.
        simon.storm_down();
        for _ in 0..10 {
            assert!(simon.allows(START, false, Some(4)));
        }
        simon.wait = 0;
        for _ in 0..4 {
            assert!(simon.allows(START, false, Some(4)));
        }
        assert!(!simon.allows(START, false, Some(4)));
        simon.later = true;
        assert!(simon.allows(START, false, Some(4)));
    }

    #[test]
    fn whole_quiz_as_it_comes_in_chat() {
        const O: &str = "[STATUE] Oruo the Omniscient: ";
        let year = known("What SkyBlock year is it?").unwrap().remove(0);
        let ask = |number: u8, question: &str, right: &str| {
            [
                format!("                                Question #{number}"),
                format!("          {question}"),
                "     ⓐ Wrong one".into(),
                format!("     ⓑ {right}"),
                "     ⓒ Wrong two".into(),
            ]
        };
        let intro = [
            "I am Oruo the Omniscient. I have lived many lives. I have learned all there is to know.",
            "Though I sit stationary in this prison that is The Catacombs, my knowledge knows no bounds.",
            "Prove your knowledge by answering 3 questions and I shall reward you in ways that transcend time!",
            "Answer incorrectly, and your moment of ineptitude will live on for generations.",
        ];
        let rounds = [
            ask(1, "What is the status of The Watcher?", "Stalker"),
            ask(2, "How many unique minions are there?", "69 Minions"),
            ask(3, "What SkyBlock year is it?", &year),
        ];
        // The first round before and after the room is known, line by line and in one burst.
        for room in [None, Some(("Quiz", Frame { rotation: crate::scan::Rotation::South, clay: [0, 0] }))] {
            for burst in [false, true] {
                let mut s = Solvers::default();
                for attempt in 0..2 {
                    for line in intro {
                        assert_eq!(s.quiz(&format!("{O}{line}"), Instant::now()), None);
                    }
                    s.room = room;
                    for (n, round) in rounds.iter().enumerate() {
                        let alerts: Vec<String> = if burst {
                            s.quiz(&round.join("\n"), Instant::now()).into_iter().collect()
                        } else {
                            round.iter().filter_map(|l| s.quiz(l, Instant::now())).collect()
                        };
                        assert_eq!(alerts.len(), 1, "attempt {attempt} question {}", n + 1);
                        assert_eq!(s.correct, Some(1));
                        // The first try fails on question 2 and starts over.
                        if attempt == 0 && n == 1 {
                            s.quiz(&format!("{O}Steve chose the wrong answer! I shall never forget this moment of misrememberance."), Instant::now());
                            break;
                        }
                        let said = if n == 2 { "the final question".into() } else { format!("Question #{}", n + 1) };
                        s.quiz(&format!("{O}Steve answered {said} correctly!"), Instant::now());
                        assert_eq!(s.correct, None);
                    }
                }
            }
        }
    }

    #[test]
    fn weirdo_waits_for_its_npc_and_takes_odins_side() {
        let mut s = Solvers::default();
        assert!(s.heard_weirdo("[NPC] Baxter: The reward is not in my chest!"));
        let chests = |p: Pos| p == [-99, 69, -100] || p == [-101, 69, -100];
        s.place_chests(|_| None, chests);
        assert!(s.chests.is_empty());
        s.place_chests(|_| Some([-99.5, 69.0, -99.5]), |_| false);
        assert!(s.chests.is_empty());
        // Turned half round, the room's x points to the world's west.
        s.room = Some(("Three Weirdos", Frame { rotation: crate::scan::Rotation::North, clay: [0, 0] }));
        s.place_chests(|_| Some([-99.5, 69.0, -99.5]), chests);
        assert_eq!(s.chests, [([-101, 69, -100], true)]);
        assert!(s.unplaced.is_empty());
    }

    #[test]
    fn blaze_beyond_a_later_scan_is_not_forgotten() {
        let mut s = Solvers::default();
        let tag = |id| EntityRef::new(mod_api::WorldEpoch::new(1), id);
        s.add_blaze(100, tag(2));
        s.add_blaze(200, tag(4));
        // The next scan reaches only one of them.
        s.keep_blazes(true);
        s.add_blaze(100, tag(2));
        assert_eq!(s.blazes.len(), 2);
        s.keep_blazes(false);
        assert!(s.blazes.is_empty());
    }

    #[test]
    fn the_wool_names_the_livid() {
        assert_eq!(livid_of("red_wool"), Some("Hockey"));
        assert_eq!(livid_of("lime_wool"), Some("Smile"));
        assert_eq!(livid_of("air"), None);
    }

    #[test]
    fn npc_lines_and_blaze_tags() {
        assert_eq!(weirdo("[NPC] Baxter: The reward is not in my chest!"), Some(("Baxter", true)));
        assert_eq!(weirdo("[NPC] Hope: My chest has the reward."), Some(("Hope", false)));
        assert_eq!(weirdo("[NPC] Hope: Hello there"), None);
        assert_eq!(blaze_health("[Lv15] Blaze 900/1,200❤"), Some(1200));
        // Odin's pattern has a symbol's gap before the name.
        assert_eq!(blaze_health("[Lv15]  Blaze 10,000/10,000❤"), Some(10_000));
    }

    fn now() -> Instant {
        Instant::now()
    }

    const STATUE: &str = "[STATUE] Oruo the Omniscient: Steve answered Question #1 correctly!";

    #[test]
    fn quiz_in_any_order_with_odd_text() {
        let mut s = Solvers::default();
        assert_eq!(s.quiz("ⓐ Stalker", now()), None);
        assert_eq!(s.quiz("ⓑ  apprentice   necromancer", now()), None);
        let alert = s.quiz("   what is the status of Scarf?  ", now());
        assert_eq!(alert.as_deref(), Some("Quiz: ⓑ apprentice necromancer"));
        // Said once, not again for the third option.
        assert_eq!(s.quiz("ⓒ Professor", now()), None);
        s.quiz(STATUE, now());
        s.quiz("How many Fairy Souls are there in  Jerry’s Workshop?", now());
        assert!(s.quiz("ⓒ 5 Fairy Souls", now()).is_some());
        s.quiz(STATUE, now());
        s.quiz("Question: What SkyBlock year is it?", now());
        assert!(s.answers.is_empty());
        s.quiz("Year check. What SkyBlock year is it?", now());
        assert_eq!(s.answers.len(), 1);
    }

    #[test]
    fn wrapped_questions() {
        let mut s = Solvers::default();
        s.quiz(STATUE, now());
        s.quiz("What is the status of Maxor, Storm,", now());
        s.quiz("Goldor, and Necron?", now());
        assert!(s.quiz("ⓐ The Wither Lords", now()).is_some());
        s.quiz(STATUE, now());
        // The rest of a known question does not replace it.
        s.quiz("What is the name of the vendor in the Hub who sells stained", now());
        s.quiz("glass?", now());
        assert!(s.quiz("ⓐ Wool Weaver", now()).is_some());
    }

    #[test]
    fn unmatched_questions_are_reported_once() {
        let start = now();
        let later = start + Duration::from_secs(2);
        let mut s = Solvers::default();
        s.quiz("[STATUE] Oruo the Omniscient: One more question!", start);
        s.quiz("Who is new here?", start);
        for line in ["ⓐ Alice", "ⓑ Bob"] {
            s.quiz(line, start);
        }
        assert_eq!(s.quiz_report(later), None);
        s.quiz("ⓒ Carol", start);
        // Player chat changes nothing.
        s.quiz("Party > Steve: What is the status of Livid?", start);
        assert_eq!(s.quiz_report(start), None);
        let report = s.quiz_report(later).unwrap();
        assert!(report.ends_with("Who is new here? | ⓐ Alice | ⓑ Bob | ⓒ Carol"), "{report}");
        assert_eq!(s.quiz_report(later), None);
        s.room = Some(("Quiz", Frame { rotation: crate::scan::Rotation::South, clay: [0, 0] }));
        assert!(s.status().unwrap().contains("Who is new here?"));
        s.config.quiz = false;
        s.reported = false;
        assert_eq!(s.quiz_report(later), None);
    }

    #[test]
    fn old_options_never_meet_a_new_question() {
        let start = now();
        let later = start + Duration::from_secs(20);
        let mut s = Solvers::default();
        // No "correctly!" line between the questions.
        s.quiz("What is the status of Livid?", start);
        s.quiz("ⓐ Stalker", start);
        assert_eq!(s.quiz("What is the status of The Watcher?", later), None);
        assert_eq!(s.correct, None);
        assert!(s.quiz("ⓑ Stalker", later).is_some());
        // Options left from a question that was never seen.
        let mut s = Solvers::default();
        s.quiz("ⓐ Stalker", start);
        assert_eq!(s.quiz("What is the status of The Watcher?", later), None);
        // A letter coming round again drops the previous question.
        let mut s = Solvers::default();
        s.quiz("What is the status of Livid?", start);
        s.quiz("ⓐ Stalker", start);
        s.quiz("ⓑ Professor", start);
        assert_eq!(s.quiz("ⓐ Elle", later), None);
        assert_eq!(s.quiz("ⓑ Master Necromancer", later), None);
        assert!(s.options[2].is_none() && s.answers.is_empty());
    }

    #[test]
    fn every_quiz_question_finds_its_button() {
        for (question, answers) in ANSWERS {
            for answer in *answers {
                for (i, letter) in LETTERS.into_iter().enumerate() {
                    let mut s = Solvers::default();
                    assert_eq!(s.quiz(&format!("          {question}"), now()), None);
                    for (k, other) in LETTERS.into_iter().enumerate().filter(|o| o.0 != i) {
                        assert_eq!(s.quiz(&format!("     {other} Wrong answer {k}"), now()), None);
                    }
                    assert!(s.quiz(&format!("     {letter} {answer}"), now()).is_some(), "{question}");
                    assert_eq!(s.correct, Some(i));
                }
            }
        }
    }

    #[test]
    fn quiz_details() {
        let mut s = Solvers::default();
        s.quiz("What is the status of Livid?", now());
        s.quiz("ⓒ Master Necromancer", now());
        assert_eq!(s.correct, Some(2));
        s.quiz("[STATUE] Oruo the Omniscient: Steve answered Question #1 correctly!", now());
        assert_eq!(s.correct, None);
        s.quiz("How many Fairy Souls are there in Jerry's Workshop?", now());
        assert_eq!(s.quiz("ⓑ 15 Fairy Souls", now()), None);
        assert!(s.quiz("ⓐ 5 Fairy Souls", now()).is_some());
        // The whole question in one message works too.
        assert!(s.quiz("What is the status of Scarf?\n ⓐ Stalker\n ⓑ Apprentice Necromancer", now()).is_some());
        assert_eq!(s.correct, Some(1));
        s.quiz("What SkyBlock year is it?", now());
        let year = s.answers[0].clone();
        assert!(s.quiz(&format!("ⓒ {year}"), now()).is_some());
    }

    #[test]
    fn countdowns_follow_the_boss_lines() {
        let start = now();
        let mut s = Solvers::default();
        assert!(s.lines(start).is_empty());
        s.countdowns("[STATUE] Oruo the Omniscient: I am Oruo the Omniscient. I have lived many lives.", start);
        assert_eq!(s.lines(start)[0][1].0, "11.0s");
        assert!(s.lines(start + Duration::from_secs(12)).is_empty());
        s.countdowns("[STATUE] Oruo the Omniscient: One more question!", start);
        assert_eq!(s.lines(start)[0][0].0, "Quiz 3/3 ");
        s.countdowns("[STATUE] Oruo the Omniscient: Steve answered the final question correctly!", start);
        assert!(s.lines(start).is_empty());
        s.countdowns("[BOSS] Livid: Welcome, you've arrived right on time. I am Livid, the Master of Shadows.", start);
        assert_eq!(s.lines(start)[0][1].0, "17.0s");
        s.config.livid = false;
        assert!(s.lines(start).is_empty());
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
