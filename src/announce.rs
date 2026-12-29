//! Odin's party messages and the party chat commands that are only answered.
//! Everything goes to `/pc` through one rate limited outbox, and nothing here
//! can act on the party, an instance or the player.
use crate::actions::Act;
use crate::kuudra::Spot;
use crate::location::Island;
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Switch name, menu label and default (Odin's, except the master).
pub const SWITCHES: [(&str, &str, bool); 21] = [
    ("a-send", "Send party messages", false),
    ("a-mimic", "Mimic killed", true),
    ("a-prince", "Prince killed", true),
    ("a-bat", "Bat killed", true),
    ("a-blaze", "Blaze solved", false),
    ("a-leap", "Leaped to", false),
    ("a-saves", "Mask and pet procs", true),
    ("a-ss", "Simon Says", true),
    ("a-rag", "Rag strength", false),
    ("a-melody", "Melody progress", false),
    ("a-melody-at", "Melody position", false),
    ("a-fresh", "FRESH", true),
    ("a-nopre", "Missing crate", true),
    ("a-mana", "Mana drain", true),
    ("a-dt", "Downtime", true),
    ("a-replies", "Reply to commands", true),
    ("a-share", "Share spot and item", true),
    ("a-kicked", "I was kicked!", false),
    ("a-guild", "Reply in guild", false),
    ("a-private", "Reply in msgs", false),
    ("a-coop", "Reply in co-op", false),
];

/// Between two messages.
const GAP: Duration = Duration::from_millis(700);
/// At most `BURST` messages in this long.
const WINDOW: Duration = Duration::from_secs(10);
const BURST: usize = 6;
const WAITING: usize = 5;
const REPEAT: Duration = Duration::from_secs(3);
const STALE: Duration = Duration::from_secs(8);
const REPLY_GAP: Duration = Duration::from_secs(2);
/// Before a reply, as Odin waits: the question may be the player's own message.
const REPLY_WAIT: Duration = Duration::from_millis(300);
/// A command not sent this long after it was due is dropped.
const LATE: Duration = Duration::from_secs(10);
/// Between two commands that start an instance.
const QUEUE_GAP: Duration = Duration::from_secs(10);
const PARTY: &str = "/pc ";
const LENGTH: usize = 200;

const OWN_FRESH: &str = "Your Fresh Tools Perk bonus doubles your building speed for the next 10 seconds!";
const ELLE_DONE: &str = "[NPC] Elle: Good job everyone. A hard fought battle come to an end. \
    Let's get out of here before we run into any more trouble!";
const BALL: [&str; 20] = [
    "It is certain", "It is decidedly so", "Without a doubt", "Yes definitely", "You may rely on it",
    "As I see it, yes", "Most likely", "Outlook good", "Yes", "Signs point to yes", "Reply hazy try again",
    "Ask again later", "Better not tell you now", "Cannot predict now", "Concentrate and ask again",
    "Don't count on it", "My reply is no", "My sources say no", "Outlook not so good", "Very doubtful",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From {
    Event,
    /// Another player asked for it.
    Reply,
    /// The player typed it, so the master switch does not matter.
    Typed,
}

/// One line of plain text, or nothing.
pub fn clean(text: &str) -> Option<String> {
    let text: String = crate::text::strip_codes(text)
        .chars()
        .filter(|&c| c != '§')
        .map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c })
        .collect();
    let text: String = text.trim().chars().take(LENGTH).collect();
    (!text.is_empty()).then(|| text.trim_end().to_string())
}

struct Waiting {
    /// The whole command, such as "/pc hi".
    line: String,
    from: From,
    at: Instant,
}

struct Command {
    act: Act,
    /// Who or what asked, for the local line.
    by: String,
    due: Instant,
}

/// A command to send, and what to show locally.
#[derive(Debug)]
pub struct Sent {
    pub line: String,
    pub note: Option<String>,
}

#[derive(Default)]
pub struct Outbox {
    queue: VecDeque<Waiting>,
    /// Party and queue commands. These leave before any message.
    commands: VecDeque<Command>,
    /// When the last instance was started or requeued.
    queued: Option<Instant>,
    /// When the latest messages left.
    sent: VecDeque<Instant>,
    /// Texts taken in or sent, for dropping repeats.
    recent: Vec<(String, Instant)>,
    replied: Option<Instant>,
    reply_sent: Option<Instant>,
    /// The server said there is no party.
    pub blocked: bool,
}

impl Outbox {
    /// A party chat message. False when it was dropped.
    pub fn push(&mut self, text: &str, from: From, now: Instant) -> bool {
        self.push_to(PARTY, text, from, now)
    }

    /// `to` is the command before the text, such as "/gc ".
    fn push_to(&mut self, to: &str, text: &str, from: From, now: Instant) -> bool {
        let Some(text) = clean(text) else { return false };
        self.expire(now);
        // A reply starting with "!" could set off another mod's replies.
        let loops = from == From::Reply && text.starts_with('!');
        let early = from == From::Reply && self.replied.is_some_and(|at| now.duration_since(at) < REPLY_GAP);
        let alone = to == PARTY && self.blocked;
        let line = format!("{to}{text}");
        if alone || loops || early || self.queue.len() >= WAITING || self.recent.iter().any(|r| r.0 == line) {
            return false;
        }
        if from == From::Reply {
            self.replied = Some(now);
        }
        self.recent.push((line.clone(), now));
        self.queue.push_back(Waiting { line, from, at: now });
        true
    }

    /// Takes a command to send at `due`. False when it was dropped.
    pub fn act(&mut self, act: Act, by: &str, now: Instant, due: Instant) -> bool {
        self.expire(now);
        let line = act.line();
        let waiting = self.commands.iter().any(|c| c.act.line() == line || (act.queues() && c.act.queues()));
        if waiting || self.commands.len() >= WAITING || self.recent.iter().any(|r| r.0 == line) {
            return false;
        }
        self.commands.push_back(Command { act, by: by.into(), due });
        true
    }

    /// Drops the waiting commands that match. True if any did.
    pub fn cancel(&mut self, matches: impl Fn(&Act) -> bool) -> bool {
        let before = self.commands.len();
        self.commands.retain(|c| !matches(&c.act));
        self.commands.len() < before
    }

    fn expire(&mut self, now: Instant) {
        self.queue.retain(|w| now.duration_since(w.at) <= STALE);
        self.commands.retain(|c| now.saturating_duration_since(c.due) <= LATE);
        self.recent.retain(|(_, at)| now.duration_since(*at) < REPEAT);
    }

    /// What to send now, if anything is due. `allow` is asked again about a
    /// command just before it leaves.
    pub fn pop(&mut self, now: Instant, allow: &dyn Fn(&Act) -> bool) -> Option<Sent> {
        self.expire(now);
        while self.sent.front().is_some_and(|at| now.duration_since(*at) >= WINDOW) {
            self.sent.pop_front();
        }
        if self.sent.len() >= BURST || self.sent.back().is_some_and(|at| now.duration_since(*at) < GAP) {
            return None;
        }
        while let Some(i) = self.commands.iter().position(|c| c.due <= now) {
            let Some(c) = self.commands.remove(i) else { break };
            let soon = c.act.queues() && self.queued.is_some_and(|at| now.duration_since(at) < QUEUE_GAP);
            if soon || !allow(&c.act) {
                continue;
            }
            if c.act.queues() {
                self.queued = Some(now);
            }
            let line = c.act.line();
            let note = Some(format!("Sent {line} (asked by {})", c.by));
            return Some(self.left(line, note, now));
        }
        let front = self.queue.front()?;
        let reply = front.from == From::Reply;
        let early = now.duration_since(front.at) < REPLY_WAIT;
        if reply && (early || self.reply_sent.is_some_and(|at| now.duration_since(at) < REPLY_GAP)) {
            return None;
        }
        let line = self.queue.pop_front()?.line;
        if reply {
            self.reply_sent = Some(now);
        }
        Some(self.left(line, None, now))
    }

    fn left(&mut self, line: String, note: Option<String>, now: Instant) -> Sent {
        self.sent.push_back(now);
        self.recent.retain(|r| r.0 != line);
        self.recent.push((line.clone(), now));
        Sent { line, note }
    }

    /// The server said there is no party: party messages are pointless now.
    fn block(&mut self) {
        self.queue.retain(|w| !w.line.starts_with(PARTY));
        self.blocked = true;
    }

    /// Empties it, as on leaving the server. The rate limits stay.
    pub fn clear(&mut self) {
        self.queue.clear();
        self.commands.clear();
        self.blocked = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Chat {
    Party,
    Guild,
    Coop,
    Private,
}

/// `Party > [rank] name: !text` and its guild, co-op and private forms give
/// where it was said, the name and the text after `!`. Only a line that starts
/// this way counts, so no other chat can pose as one.
pub fn command(message: &str) -> Option<(Chat, &str, &str)> {
    let (chat, rest) = [
        (Chat::Party, "Party > "),
        (Chat::Guild, "Guild > "),
        (Chat::Coop, "Co-op > "),
        (Chat::Private, "From "),
    ]
    .iter()
    .find_map(|(chat, start)| Some((*chat, message.strip_prefix(start)?)))?;
    let (mut sender, text) = rest.split_once(": ")?;
    // A guild rank follows the name.
    if chat == Chat::Guild && sender.ends_with(']') {
        sender = sender.rsplit_once(" [")?.0;
    }
    Some((chat, crate::party::sender(sender)?, text.strip_prefix('!')?))
}

/// Whether this line shows that there is a party again, or that there is none.
fn party(message: &str) -> Option<bool> {
    if message.starts_with("You are not ") && message.contains("in a party") {
        return Some(false);
    }
    let joined = message.starts_with("Party > ")
        || message.starts_with("You have joined ")
        || (message.starts_with("Party Finder > ") && message.contains(" joined the "))
        || (message.ends_with(" joined the party.") && !message.contains(':'));
    joined.then_some(true)
}

fn coords([x, y, z]: [i32; 3]) -> String {
    format!("x: {x}, y: {y}, z: {z}")
}

/// Seconds since 1970 as "yyyy-MM-dd HH:mm:ss UTC". The mod has no time zone.
fn utc(secs: u64) -> String {
    let (days, day) = (secs / 86_400, secs % 86_400);
    // Howard Hinnant's `civil_from_days`.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let date = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{year}-{month:02}-{date:02} {:02}:{:02}:{:02} UTC", day / 3600, day / 60 % 60, day % 60)
}

/// What the chat reader needs to know about the player.
#[derive(Default)]
pub struct About<'a> {
    pub island: Island,
    /// In a dungeon, before the boss.
    pub clearing: bool,
    pub prince_dead: bool,
    pub own: &'a str,
    pub ping: Option<u32>,
    pub tps: Option<f32>,
    pub fps: u32,
    pub holding: &'a str,
    /// The party commands `!help` lists besides the replies.
    pub commands: &'a str,
}

/// What to show on the player's own screen.
#[derive(Debug, Default)]
pub struct Heard {
    pub lines: Vec<String>,
    pub alert: Option<&'static str>,
}

pub struct Announce {
    on: [bool; SWITCHES.len()],
    pub outbox: Outbox,
    /// The player's block, from the last tick.
    pub at: Option<[i32; 3]>,
    /// Who asked for downtime, and why.
    downtime: Vec<(String, String)>,
    /// When the Melody terminal was last drawn, and the row last seen.
    melody: Option<(Instant, Option<usize>)>,
    /// The Blaze room and whether it is over.
    blaze: Option<(&'static str, bool)>,
    seed: u64,
}

impl Default for Announce {
    fn default() -> Self {
        Self {
            on: SWITCHES.map(|s| s.2),
            outbox: Outbox::default(),
            at: None,
            downtime: Vec::new(),
            melody: None,
            blaze: None,
            seed: 0,
        }
    }
}

fn index(name: &str) -> Option<usize> {
    SWITCHES.iter().position(|s| s.0 == name)
}

impl Announce {
    pub fn on(&self, name: &str) -> bool {
        index(name).is_some_and(|i| self.on[i])
    }

    /// The switch and the master are both on.
    pub fn live(&self, name: &str) -> bool {
        self.on("a-send") && self.on(name)
    }

    pub fn set(&mut self, name: &str, on: bool) {
        let Some(i) = index(name) else { return };
        self.on[i] = on;
        // No message queued under a switch turned off may still go out.
        if !on {
            self.outbox.queue.retain(|w| w.from == From::Typed);
        }
    }

    pub fn toggle(&mut self, name: &str) {
        self.set(name, !self.on(name));
    }

    pub fn serialize(&self) -> String {
        SWITCHES.iter().zip(self.on).map(|(s, on)| format!("announce\t{}\t{on}\n", s.0)).collect()
    }

    pub fn load(&mut self, data: &str) {
        let mut saved = false;
        for line in data.lines() {
            if let Some((name, on)) = line.strip_prefix("announce\t").and_then(|l| l.split_once('\t')) {
                saved = true;
                self.set(name, on == "true");
            }
        }
        // 0.9.4 had one party message, saved with the world switches.
        if !saved && data.lines().any(|l| l == "world3\ttrue") {
            for (name, ..) in SWITCHES {
                self.set(name, matches!(name, "a-send" | "a-mimic"));
            }
        }
    }

    /// Forgets what belongs to the server just left.
    pub fn leave(&mut self) {
        self.outbox.clear();
        self.melody = None;
        self.blaze = None;
    }

    /// Another run: downtime asked for in one that never reached its end is over.
    pub fn new_run(&mut self) {
        self.leave();
        self.downtime.clear();
    }

    fn say(&mut self, switch: &str, text: &str, now: Instant) {
        if self.live(switch) {
            self.outbox.push(text, From::Event, now);
        }
    }

    pub fn mimic(&mut self, now: Instant) {
        self.say("a-mimic", "Mimic Killed!", now);
    }

    /// `name` is "Spirit", "Bonzo" or "Phoenix"; `used` how many are cooling down.
    pub fn saved(&mut self, name: &str, used: usize, now: Instant) {
        self.say("a-saves", &format!("{name} Procced! ({used}/3)"), now);
    }

    /// The last button of a sequence of `count` was pressed.
    pub fn simon(&mut self, count: usize, now: Instant) {
        // Never past the end, however long the sequence was.
        self.say("a-ss", &format!("SS {}/4", count.min(4)), now);
    }

    pub fn rag(&mut self, strength: u64, now: Instant) {
        self.say("a-rag", &format!("Gained strength from Ragnarock: {strength}"), now);
    }

    pub fn no_pre(&mut self, spot: Spot, now: Instant) {
        self.say("a-nopre", &format!("No {}!", spot.name()), now);
    }

    pub fn mana(&mut self, used: &str, nearby: Option<usize>, now: Instant) {
        let near = nearby.map_or(String::new(), |n| format!(" ({n} players nearby)"));
        self.say("a-mana", &format!("Used {used} mana{near}"), now);
    }

    /// The Melody terminal is on screen with its moving pane in `row`.
    pub fn melody(&mut self, row: Option<usize>, now: Instant) {
        let open = self.melody.filter(|m| now.duration_since(m.0) < Duration::from_secs(1));
        if open.is_none() {
            if let Some(at) = self.at {
                self.say("a-melody-at", &coords(at), now);
            }
        }
        let last = open.and_then(|m| m.1);
        self.melody = Some((now, row.or(last)));
        if row != last {
            match row {
                Some(2) => self.say("a-melody", "Melody 33%", now),
                Some(3) => self.say("a-melody", "Melody 67%", now),
                _ => {}
            }
        }
    }

    /// The Blaze room; `solved` when its last blaze was just shot.
    pub fn blaze(&mut self, room: Option<&'static str>, solved: bool, now: Instant) {
        let Some(room) = room.filter(|r| r.ends_with(" Blaze")) else {
            self.blaze = None;
            return;
        };
        let mut done = self.blaze.filter(|b| b.0 == room).is_some_and(|b| b.1);
        if solved && !done {
            done = true;
            self.say("a-blaze", "Blaze puzzle solved!", now);
        }
        self.blaze = Some((room, done));
    }

    /// `/odin coords [text]`.
    pub fn type_coords(&mut self, text: &str, now: Instant) -> Result<(), &'static str> {
        let Some(at) = self.at else { return Err("Your position is not known yet.") };
        if self.outbox.blocked {
            return Err("You are not in a party.");
        }
        let message = format!("{} {}", coords(at), text.trim());
        match self.outbox.push(&message, From::Typed, now) {
            true => Ok(()),
            false => Err("Not sent: too many messages just now."),
        }
    }

    /// A server chat line in SkyBlock.
    pub fn chat(&mut self, message: &str, about: &About, now: Instant) -> Heard {
        let mut heard = Heard::default();
        match party(message) {
            Some(true) => self.outbox.blocked = false,
            Some(false) => self.outbox.block(),
            None => {}
        }
        if about.clearing {
            if message == "A Prince falls. +1 Bonus Score" && !about.prince_dead {
                self.say("a-prince", "Prince Killed!", now);
            } else if message == "A Bat has been slain. +1 Bonus Score" {
                self.say("a-bat", "Bat Killed!", now);
            } else if message.starts_with("PUZZLE FAIL!") && message.contains("Blaze") {
                if let Some(blaze) = &mut self.blaze {
                    blaze.1 = true;
                }
            }
        }
        const KICKED: [&str; 3] = [
            "You were kicked while joining that server!",
            "You are no longer allowed to access this instance!",
            "Exception Connecting:ReadTimeoutException : null",
        ];
        if KICKED.contains(&message) {
            self.say("a-kicked", "I was kicked!", now);
        }
        if about.island == Island::Dungeon {
            let to = message.strip_prefix("You have teleported to ").and_then(|m| m.strip_suffix('!'));
            if let Some(to) = to.filter(|t| t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
                self.say("a-leap", &format!("Leaped to {to}!"), now);
            }
        }
        if about.island == Island::Kuudra && message == OWN_FRESH {
            self.say("a-fresh", "FRESH", now);
        }
        let ended = message == ELLE_DONE || (message.starts_with(' ') && message.trim() == "> EXTRA STATS <");
        if ended && self.on("a-dt") && !self.downtime.is_empty() {
            self.end_of_run(about.own, &mut heard, now);
        }
        if let Some((chat, name, text)) = command(message) {
            self.answer(chat, name, text, about, &mut heard, now);
        }
        heard
    }

    fn end_of_run(&mut self, own: &str, heard: &mut Heard, now: Instant) {
        if let Some((_, reason)) = self.downtime.iter().find(|d| d.0 == own) {
            let text = format!("Downtime needed: {reason}");
            self.say("a-dt", &text, now);
        }
        let mut reasons: Vec<(&str, Vec<&str>)> = Vec::new();
        for (name, reason) in &self.downtime {
            match reasons.iter_mut().find(|r| r.0 == reason) {
                Some(r) => r.1.push(name),
                None => reasons.push((reason, vec![name])),
            }
        }
        let list: Vec<String> = reasons.iter().map(|(reason, names)| format!("{}: {reason}", names.join(", "))).collect();
        heard.lines.push(format!("DT Reasons: {}", list.join(", ")));
        heard.alert = Some("Players need DT");
        self.downtime.clear();
    }

    fn random(&mut self, below: u64) -> u64 {
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_nanos() as u64);
        // splitmix64
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15 ^ clock);
        let mut x = self.seed;
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (x ^ (x >> 31)) % below
    }

    /// A chat command that only answers. The text after `!` is the other player's, so it
    /// is only matched against the list, never sent back.
    fn answer(&mut self, chat: Chat, name: &str, text: &str, about: &About, heard: &mut Heard, now: Instant) {
        let mut words = text.split(' ').map(str::to_lowercase);
        let word = words.next().unwrap_or_default();
        if chat == Chat::Party && matches!(word.as_str(), "dt" | "downtime" | "undt" | "undowntime") {
            if !self.on("a-dt") {
                return;
            }
            let listed = self.downtime.iter().any(|d| d.0 == name);
            heard.lines.push(if word.starts_with("un") {
                if listed {
                    self.downtime.retain(|d| d.0 != name);
                    "Reminder removed!".into()
                } else {
                    format!("{name} has no reminder set!")
                }
            } else if listed {
                format!("{name} already has a reminder!")
            } else {
                let reason = words.collect::<Vec<_>>().join(" ");
                let reason = if reason.trim().is_empty() { "No reason given".into() } else { reason };
                self.downtime.push((name.into(), reason));
                "Reminder set for the end of the run!".into()
            });
            return;
        }
        let (switch, to) = match chat {
            Chat::Party => ("a-replies", PARTY.to_string()),
            Chat::Guild => ("a-guild", "/gc ".to_string()),
            Chat::Coop => ("a-coop", "/cc ".to_string()),
            Chat::Private => ("a-private", format!("/msg {name} ")),
        };
        if !self.live(switch) {
            return;
        }
        let share = self.on("a-share");
        let reply = match word.as_str() {
            "help" | "h" => {
                let here = if share { "coords, " } else { "" };
                let held = if share { ", holding" } else { "" };
                let mut list = format!("Commands: {here}cf, 8ball, dice, tps, ping, fps, time, location{held}");
                if chat == Chat::Party && !about.commands.is_empty() {
                    list = format!("{list}, {}", about.commands);
                }
                Some(list)
            }
            "coords" | "co" => self.at.filter(|_| share).map(coords),
            "holding" => share.then(|| {
                let held = if about.holding.is_empty() { "Nothing :(" } else { about.holding };
                format!("Holding: {held}")
            }),
            "cf" => Some(if self.random(2) == 0 { "heads" } else { "tails" }.into()),
            "8ball" => Some(BALL[self.random(BALL.len() as u64) as usize].into()),
            "dice" => Some((self.random(6) + 1).to_string()),
            "ping" => about.ping.map(|ms| format!("Current Ping: {ms}ms")),
            "tps" => about.tps.map(|tps| format!("Current: {tps:.1}")),
            "fps" => Some(format!("Current FPS: {}", about.fps)),
            "time" => {
                let secs = SystemTime::now().duration_since(UNIX_EPOCH).ok();
                secs.map(|t| format!("Current Time: {}", utc(t.as_secs())))
            }
            "location" => Some(format!("Current Location: {}", about.island.name())),
            _ => None,
        };
        if let Some(reply) = reply {
            self.outbox.push_to(&to, &reply, From::Reply, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn later(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    /// The next message, without "/pc ".
    fn pop(o: &mut Outbox, at: Instant) -> Option<String> {
        o.pop(at, &|_| true).map(|s| s.line.strip_prefix(PARTY).map_or(s.line.clone(), String::from))
    }

    /// Everything that goes out in the next 7 seconds.
    fn drain(a: &mut Announce, from: Instant) -> Vec<String> {
        (0..70).filter_map(|i| pop(&mut a.outbox, later(from, i * 100))).collect()
    }

    fn sending() -> Announce {
        let mut a = Announce::default();
        for (name, ..) in SWITCHES {
            a.set(name, true);
        }
        a.at = Some([1, 70, -3]);
        a
    }

    fn about(island: Island) -> About<'static> {
        About {
            island,
            clearing: island == Island::Dungeon,
            own: "Me",
            ping: Some(42),
            tps: Some(19.84),
            fps: 60,
            holding: "Hyperion",
            ..Default::default()
        }
    }

    #[test]
    fn simon_progress_stops_at_four() {
        let t = Instant::now();
        let mut a = sending();
        a.simon(5, t);
        assert_eq!(drain(&mut a, t), ["SS 4/4"]);
    }

    #[test]
    fn outbox_is_first_in_first_out_with_a_gap_and_a_limit() {
        let t = Instant::now();
        let mut o = Outbox::default();
        for i in 0..6 {
            assert_eq!(o.push(&format!("m{i}"), From::Event, t), i < WAITING);
        }
        assert_eq!(pop(&mut o, t).as_deref(), Some("m0"));
        assert_eq!(pop(&mut o, later(t, 699)), None);
        for i in 1..5 {
            assert_eq!(pop(&mut o, later(t, 700 * i)), Some(format!("m{i}")));
        }
        assert!(o.push("a", From::Event, later(t, 3500)) && o.push("b", From::Event, later(t, 3500)));
        assert_eq!(pop(&mut o, later(t, 3500)).as_deref(), Some("a"));
        // Six have left: the next waits for the first to be 10 s old.
        assert_eq!(pop(&mut o, later(t, 9999)), None);
        assert_eq!(pop(&mut o, later(t, 10_000)).as_deref(), Some("b"));
    }

    #[test]
    fn outbox_drops_repeats_stale_messages_and_everything_on_leave() {
        let t = Instant::now();
        let mut o = Outbox::default();
        assert!(o.push("same", From::Event, t));
        assert!(!o.push("same", From::Event, later(t, 100)));
        assert_eq!(pop(&mut o, later(t, 2000)).as_deref(), Some("same"));
        // Counted from when it left.
        assert!(!o.push("same", From::Event, later(t, 4999)));
        assert!(o.push("same", From::Event, later(t, 5000)));
        assert_eq!(pop(&mut o, later(t, 13_001)), None);
        assert!(o.push("new", From::Event, later(t, 14_000)));
        o.clear();
        assert_eq!(pop(&mut o, later(t, 15_000)), None);
    }

    #[test]
    fn replies_are_two_seconds_apart() {
        let t = Instant::now();
        let mut o = Outbox::default();
        assert!(o.push("1", From::Reply, t));
        assert!(!o.push("2", From::Reply, later(t, 1999)));
        assert!(o.push("2", From::Reply, later(t, 2000)));
        // Also when the first left late.
        assert_eq!(pop(&mut o, later(t, 3000)).as_deref(), Some("1"));
        assert_eq!(pop(&mut o, later(t, 4999)), None);
        assert_eq!(pop(&mut o, later(t, 5000)).as_deref(), Some("2"));
        assert!(!o.push("!cf", From::Reply, later(t, 9000)));
    }

    #[test]
    fn a_reply_waits_a_moment() {
        let t = Instant::now();
        let mut o = Outbox::default();
        assert!(o.push("1", From::Reply, t));
        assert_eq!(pop(&mut o, later(t, 299)), None);
        assert_eq!(pop(&mut o, later(t, 300)).as_deref(), Some("1"));
        // Announcements do not wait.
        assert!(o.push("2", From::Event, later(t, 5000)));
        assert_eq!(pop(&mut o, later(t, 5000)).as_deref(), Some("2"));
    }

    #[test]
    fn text_is_one_clean_line() {
        assert_eq!(clean("§ahi\n/party warp\r\u{7}x§"), Some("hi /party warp  x".into()));
        assert_eq!(clean(" \n "), None);
        assert_eq!(clean(&"é".repeat(300)).map(|s| s.chars().count()), Some(LENGTH));
        assert!(!clean("a§§b\u{2028}c").is_some_and(|s| s.contains(['§', '\u{2028}'])));
    }

    #[test]
    fn only_a_real_party_line_is_a_command() {
        assert_eq!(command("Party > Steve: !coords"), Some((Chat::Party, "Steve", "coords")));
        assert_eq!(command("Party > [MVP+] a_1 ቾ: !dt brb"), Some((Chat::Party, "a_1", "dt brb")));
        assert_eq!(command("Party > [MVP++] Steve ⚒: !cf"), Some((Chat::Party, "Steve", "cf")));
        assert_eq!(command("Guild > [VIP] Steve [GM]: !cf"), Some((Chat::Guild, "Steve", "cf")));
        assert_eq!(command("Co-op > Steve: !cf"), Some((Chat::Coop, "Steve", "cf")));
        assert_eq!(command("From [VIP] Steve: !cf"), Some((Chat::Private, "Steve", "cf")));
        for spoof in [
            "Guild > x: Party > y: !coords",
            "To Steve: !coords",
            "[120] Steve: Party > Alex: !coords",
            "Party > Steve: look, Party > Alex: !coords",
            "Party > [MVP+] Steve: hello !coords",
            "Party > [a: !x] Steve: !coords",
            "Party > Two Words: !coords",
            "Party > Abcdefghijklmnopq: !coords",
            " Party > Steve: !coords",
        ] {
            assert_eq!(command(spoof), None, "{spoof}");
        }
    }

    #[test]
    fn master_off_sends_nothing() {
        let t = Instant::now();
        let mut a = sending();
        a.set("a-send", false);
        a.mimic(t);
        a.saved("Bonzo", 1, t);
        a.simon(3, t);
        a.rag(30, t);
        a.no_pre(Spot::Shop, t);
        a.mana("5", Some(1), t);
        a.melody(Some(2), t);
        a.blaze(Some("Lower Blaze"), false, t);
        let d = about(Island::Dungeon);
        for line in [
            "A Prince falls. +1 Bonus Score",
            "A Bat has been slain. +1 Bonus Score",
            "You have teleported to Alex!",
            "Party > Me: !dt tea",
            "Party > Steve: !cf",
            "                             > EXTRA STATS <",
        ] {
            a.chat(line, &d, t);
        }
        a.chat(OWN_FRESH, &about(Island::Kuudra), t);
        assert!(drain(&mut a, t).is_empty());
    }

    #[test]
    fn each_event_sends_one_message_with_odins_text() {
        let t = Instant::now();
        let one = |act: &dyn Fn(&mut Announce, Instant), want: &str| {
            let mut a = sending();
            act(&mut a, t);
            assert_eq!(drain(&mut a, t), [want]);
        };
        one(&|a, t| a.mimic(t), "Mimic Killed!");
        one(&|a, t| a.saved("Bonzo", 1, t), "Bonzo Procced! (1/3)");
        one(&|a, t| a.simon(3, t), "SS 3/4");
        one(&|a, t| a.rag(750, t), "Gained strength from Ragnarock: 750");
        one(&|a, t| a.no_pre(Spot::XCannon, t), "No xCannon!");
        one(&|a, t| a.mana("120", Some(3), t), "Used 120 mana (3 players nearby)");
        one(&|a, t| a.mana("120", None, t), "Used 120 mana");
        for (line, want) in [
            ("A Prince falls. +1 Bonus Score", "Prince Killed!"),
            ("A Bat has been slain. +1 Bonus Score", "Bat Killed!"),
            ("You have teleported to Alex_2!", "Leaped to Alex_2!"),
        ] {
            one(&|a, t| drop(a.chat(line, &about(Island::Dungeon), t)), want);
        }
        one(&|a, t| drop(a.chat(OWN_FRESH, &about(Island::Kuudra), t)), "FRESH");
    }

    #[test]
    fn melody_and_blaze_speak_once() {
        let t = Instant::now();
        let mut a = sending();
        for (ms, row) in [(0, Some(1)), (50, Some(2)), (100, Some(2)), (150, None), (200, Some(2)), (250, Some(3))] {
            a.melody(row, later(t, ms));
        }
        assert_eq!(drain(&mut a, later(t, 300)), ["x: 1, y: 70, z: -3", "Melody 33%", "Melody 67%"]);
        let t = later(t, 20_000);
        for solved in [false, true, true] {
            a.blaze(Some("Higher Blaze"), solved, t);
        }
        assert_eq!(drain(&mut a, t), ["Blaze puzzle solved!"]);
        // Outside a blaze room nothing is solved, nor after a fail.
        a.blaze(None, true, t);
        a.blaze(Some("Lower Blaze"), false, t);
        a.chat("PUZZLE FAIL! Steve killed a Blaze in the wrong order! Yikes!", &about(Island::Dungeon), t);
        a.blaze(Some("Lower Blaze"), true, t);
        assert!(drain(&mut a, later(t, 20_000)).is_empty());
    }

    #[test]
    fn replies_answer_and_never_start_another() {
        let mut t = Instant::now();
        let mut a = sending();
        let mut reply = |a: &mut Announce, text: &str| {
            t += Duration::from_secs(20);
            a.chat(&format!("Party > [VIP] Steve: {text}"), &about(Island::Dungeon), t);
            drain(a, t)
        };
        for (text, want) in [
            ("!coords", "x: 1, y: 70, z: -3"),
            ("!CO", "x: 1, y: 70, z: -3"),
            ("!ping", "Current Ping: 42ms"),
            ("!tps", "Current: 19.8"),
            ("!fps", "Current FPS: 60"),
            ("!location", "Current Location: Catacombs"),
            ("!holding", "Holding: Hyperion"),
            ("!help", "Commands: coords, cf, 8ball, dice, tps, ping, fps, time, location, holding"),
        ] {
            assert_eq!(reply(&mut a, text), [want], "{text}");
        }
        for text in ["!help", "!h", "!cf", "!8ball", "!dice", "!coords", "!time", "!holding"] {
            let got = reply(&mut a, text);
            assert_eq!(got.len(), 1, "{text}");
            // Its own echo, or a teammate's mod saying it, asks nothing.
            assert_eq!(command(&format!("Party > Me: {}", got[0])), None);
            assert!(reply(&mut a, &got[0]).is_empty(), "{}", got[0]);
        }
        for text in ["!warp", "!kick Me", "!pt", "!inv", "!m7", "!odin", "!boop x", "!racism", "!pc hi", "!"] {
            assert!(reply(&mut a, text).is_empty(), "{text}");
        }
        a.set("a-share", false);
        assert!(reply(&mut a, "!coords").is_empty() && reply(&mut a, "!holding").is_empty());
        assert_eq!(reply(&mut a, "!help"), ["Commands: cf, 8ball, dice, tps, ping, fps, time, location"]);
        a.set("a-replies", false);
        assert!(reply(&mut a, "!cf").is_empty());
    }

    #[test]
    fn other_chats_are_answered_only_when_switched_on_and_in_place() {
        let mut t = Instant::now();
        let mut a = sending();
        let mut ask = |a: &mut Announce, line: &str| {
            t += Duration::from_secs(20);
            a.chat(line, &about(Island::Dungeon), t);
            drain(a, t)
        };
        for (line, switch, want) in [
            ("Guild > Steve [VIP]: !fps", "a-guild", "/gc Current FPS: 60"),
            ("From Steve: !fps", "a-private", "/msg Steve Current FPS: 60"),
            ("Co-op > Steve: !fps", "a-coop", "/cc Current FPS: 60"),
        ] {
            assert_eq!(ask(&mut a, line), [want]);
            a.set(switch, false);
            assert!(ask(&mut a, line).is_empty(), "{line}");
        }
        assert!(Announce::default().on("a-replies"));
        assert!(["a-guild", "a-private", "a-coop", "a-kicked"].iter().all(|s| !Announce::default().on(s)));
        assert!(ask(&mut a, "Guild > Steve: !dt").is_empty());
        assert!(a.downtime.is_empty());
    }

    #[test]
    fn being_kicked_is_told_once_switched_on() {
        let t = Instant::now();
        let mut a = sending();
        a.chat("You were kicked while joining that server!", &about(Island::Unknown), t);
        assert_eq!(drain(&mut a, t), ["I was kicked!"]);
    }

    #[test]
    fn downtime_is_listed_and_only_your_own_is_sent() {
        let t = Instant::now();
        let mut a = sending();
        let d = about(Island::Dungeon);
        assert_eq!(a.chat("Party > Steve: !dt Tea", &d, t).lines, ["Reminder set for the end of the run!"]);
        assert_eq!(a.chat("Party > Steve: !dt x", &d, t).lines, ["Steve already has a reminder!"]);
        a.chat("Party > Alex: !dt tea", &d, t);
        a.chat("Party > Me: !dt", &d, t);
        a.chat("Party > Bob: !dt", &d, t);
        a.chat("Party > Bob: !undt", &d, t);
        assert!(drain(&mut a, t).is_empty());
        let end = a.chat("                             > EXTRA STATS <", &d, t);
        assert_eq!(end.lines, ["DT Reasons: Steve, Alex: tea, Me: No reason given"]);
        assert_eq!(end.alert, Some("Players need DT"));
        assert_eq!(drain(&mut a, t), ["Downtime needed: No reason given"]);
        assert!(a.chat(ELLE_DONE, &d, t).lines.is_empty());
    }

    #[test]
    fn downtime_of_a_run_left_early_is_forgotten() {
        let t = Instant::now();
        let mut a = sending();
        let d = about(Island::Dungeon);
        a.chat("Party > Steve: !dt tea", &d, t);
        // A rejoin of the same run keeps it.
        a.leave();
        assert_eq!(a.downtime.len(), 1);
        a.new_run();
        let end = a.chat("                             > EXTRA STATS <", &d, t);
        assert!(end.lines.is_empty() && end.alert.is_none());
    }

    #[test]
    fn no_party_stops_sending_until_there_is_one() {
        let t = Instant::now();
        let mut a = sending();
        let d = about(Island::Dungeon);
        for join in [
            "Party > Steve: hi",
            "[MVP+] Steve joined the party.",
            "You have joined Steve's party!",
            "Party Finder > Steve joined the dungeon group! (Mage Level 3)",
        ] {
            a.mimic(t);
            a.chat("You are not currently in a party.", &d, t);
            a.mimic(t);
            assert_eq!(a.type_coords("", t), Err("You are not in a party."));
            assert!(drain(&mut a, t).is_empty());
            a.chat("Steve: x joined the party.", &d, t);
            assert!(a.outbox.blocked);
            a.chat(join, &d, t);
            assert!(!a.outbox.blocked, "{join}");
        }
        a.chat("You are not in a party right now.", &d, t);
        a.leave();
        assert!(!a.outbox.blocked);
    }

    #[test]
    fn typed_coords_go_out_with_the_master_off() {
        let t = Instant::now();
        let mut a = Announce::default();
        assert!(a.type_coords("hi", t).is_err());
        a.at = Some([1, 2, 3]);
        assert_eq!(a.type_coords(" §cat\nshop ", t), Ok(()));
        assert_eq!(drain(&mut a, t), ["x: 1, y: 2, z: 3 at shop"]);
        assert_eq!(a.type_coords("", later(t, 9000)), Ok(()));
        assert_eq!(drain(&mut a, later(t, 9000)), ["x: 1, y: 2, z: 3"]);
    }

    #[test]
    fn old_saves_migrate_and_switches_round_trip() {
        let load = |data: &str| {
            let mut a = Announce::default();
            a.load(data);
            a
        };
        let plain = load("world3\tfalse\n");
        assert!(SWITCHES.iter().all(|s| plain.on(s.0) == s.2));
        assert!(!plain.on("a-send"));
        let old = load("world3\ttrue\n");
        assert!(SWITCHES.iter().all(|s| old.on(s.0) == matches!(s.0, "a-send" | "a-mimic")));
        let mut a = load("world3\ttrue\n");
        a.toggle("a-leap");
        a.toggle("a-send");
        // A newer save wins over the old line.
        let b = load(&(a.serialize() + "world3\ttrue\n"));
        assert!(SWITCHES.iter().all(|s| b.on(s.0) == a.on(s.0)));
    }

    #[test]
    fn formats_utc() {
        assert_eq!(utc(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(utc(951_827_696), "2000-02-29 12:34:56 UTC");
        assert_eq!(utc(1_798_761_599), "2026-12-31 23:59:59 UTC");
    }
}
