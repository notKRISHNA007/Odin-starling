//! Odin's party and queue actions: `DungeonQueue`, the auto kick of
//! `BetterPartyFinder` and the party commands of `ChatCommands`. Every command
//! is one of `Act`; the only outside text one can carry is a `party::Name`.
use crate::announce::{self, Chat, Outbox};
use crate::location::Island;
use crate::party::{Change, Join, Name, Party};
use std::time::{Duration, Instant};

/// Switch name, menu label and default.
pub const SWITCHES: [(&str, &str, bool); 21] = [
    ("p-act", "Party actions", false),
    ("p-requeue", "Requeue dungeons", false),
    ("p-requeue-k", "Requeue Kuudra", false),
    ("p-leave", "Stop if one leaves", true),
    ("p-autokick", "Auto kick", false),
    ("p-dupes", "Kick same class", false),
    ("p-remember", "Remember kicked", true),
    ("p-why", "Say why kicked", false),
    ("p-warp", "!warp", true),
    ("p-allinvite", "!allinvite", true),
    ("p-kick", "!kick", true),
    ("p-join", "!f1 !m1 !t1", true),
    ("p-transfer", "!pt", false),
    ("p-promote", "!promote", false),
    ("p-demote", "!demote", false),
    ("p-reinvite", "!reinv", false),
    ("p-kickoffline", "!kickoffline", false),
    ("p-boop", "!boop", true),
    ("p-invite", "!invite in msgs", true),
    ("p-autoinvite", "Invite, no asking", false),
    ("p-extra", "Extra stats", false),
];

const FLOORS: [(&str, &str); 19] = [
    ("f1", "catacombs_floor_one"),
    ("f2", "catacombs_floor_two"),
    ("f3", "catacombs_floor_three"),
    ("f4", "catacombs_floor_four"),
    ("f5", "catacombs_floor_five"),
    ("f6", "catacombs_floor_six"),
    ("f7", "catacombs_floor_seven"),
    ("m1", "master_catacombs_floor_one"),
    ("m2", "master_catacombs_floor_two"),
    ("m3", "master_catacombs_floor_three"),
    ("m4", "master_catacombs_floor_four"),
    ("m5", "master_catacombs_floor_five"),
    ("m6", "master_catacombs_floor_six"),
    ("m7", "master_catacombs_floor_seven"),
    ("t1", "kuudra_normal"),
    ("t2", "kuudra_hot"),
    ("t3", "kuudra_burning"),
    ("t4", "kuudra_fiery"),
    ("t5", "kuudra_infernal"),
];

/// The most the delay and level steppers go to.
pub const MAX_DELAY: u32 = 30;
pub const MAX_LEVEL: u32 = 50;

const ELLE_DONE: &str = "[NPC] Elle: Good job everyone. A hard fought battle come to an end. \
    Let's get out of here before we run into any more trouble!";
/// Before a command another player asked for, as Odin waits.
const SOON: Duration = Duration::from_millis(300);
const HINT: &str = "Type /p list so Odin knows who leads";

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Requeue { kuudra: bool },
    ExtraStats,
    Warp,
    AllInvite,
    Kick(Name),
    AutoKick(Name),
    /// The party message before an auto kick. The reasons are ours.
    Why(Name, String),
    Transfer(Name),
    Promote(Name),
    Demote(Name),
    Reinvite(Name),
    KickOffline,
    /// From `FLOORS`.
    Join(&'static str),
    Boop(Name),
    Invite(Name),
}

impl Act {
    pub fn line(&self) -> String {
        match self {
            Act::Requeue { .. } => "/instancerequeue".into(),
            Act::ExtraStats => "/showextrastats".into(),
            Act::Warp => "/party warp".into(),
            Act::AllInvite => "/party settings allinvite".into(),
            Act::Kick(n) => format!("/p kick {}", n.as_str()),
            Act::AutoKick(n) => format!("/party kick {}", n.as_str()),
            Act::Why(n, reasons) => {
                let text = format!("Kicked {} for: {reasons}", n.as_str());
                format!("/pc {}", announce::clean(&text).unwrap_or_default())
            }
            Act::Transfer(n) => format!("/party transfer {}", n.as_str()),
            Act::Promote(n) => format!("/party promote {}", n.as_str()),
            Act::Demote(n) => format!("/party demote {}", n.as_str()),
            Act::Reinvite(n) | Act::Invite(n) => format!("/p invite {}", n.as_str()),
            Act::KickOffline => "/p kickoffline".into(),
            Act::Join(instance) => format!("/joininstance {instance}"),
            Act::Boop(n) => format!("/boop {}", n.as_str()),
        }
    }

    /// The switch it needs, besides the master.
    fn switch(&self) -> &'static str {
        match self {
            Act::Requeue { kuudra: false } => "p-requeue",
            Act::Requeue { kuudra: true } => "p-requeue-k",
            Act::ExtraStats => "p-extra",
            Act::Warp => "p-warp",
            Act::AllInvite => "p-allinvite",
            Act::Kick(_) => "p-kick",
            Act::AutoKick(_) => "p-autokick",
            Act::Why(..) => "p-why",
            Act::Transfer(_) => "p-transfer",
            Act::Promote(_) => "p-promote",
            Act::Demote(_) => "p-demote",
            Act::Reinvite(_) => "p-reinvite",
            Act::KickOffline => "p-kickoffline",
            Act::Join(_) => "p-join",
            Act::Boop(_) => "p-boop",
            Act::Invite(_) => "p-autoinvite",
        }
    }

    fn needs_lead(&self) -> bool {
        !matches!(self, Act::Requeue { .. } | Act::ExtraStats | Act::Boop(_) | Act::Invite(_))
    }

    /// Starts an instance, so these are kept far apart.
    pub fn queues(&self) -> bool {
        matches!(self, Act::Requeue { .. } | Act::Join(_))
    }
}

/// What to show on the player's own screen.
#[derive(Debug, PartialEq)]
pub enum Note {
    Line(String),
    /// A line that invites this player when tapped.
    Invite(Name),
}

fn line(text: impl Into<String>) -> Note {
    Note::Line(text.into())
}

pub struct Actions {
    on: [bool; SWITCHES.len()],
    /// Seconds before a requeue.
    pub delay: u32,
    /// Auto kick below this level; 0 is off.
    pub level: u32,
    /// Kicked this session.
    pub kicked: Vec<Name>,
    /// Someone left this run.
    left: bool,
    /// Who wants downtime.
    downtime: Vec<String>,
    hinted: bool,
    /// The run is over: set once per run, cleared when the world is left.
    ended: bool,
    /// `/odin stop` before the end of this run.
    halted: bool,
}

impl Default for Actions {
    fn default() -> Self {
        Self {
            on: SWITCHES.map(|s| s.2),
            delay: 2,
            level: 0,
            kicked: Vec::new(),
            left: false,
            downtime: Vec::new(),
            hinted: false,
            ended: false,
            halted: false,
        }
    }
}

fn index(name: &str) -> Option<usize> {
    SWITCHES.iter().position(|s| s.0 == name)
}

impl Actions {
    pub fn on(&self, name: &str) -> bool {
        index(name).is_some_and(|i| self.on[i])
    }

    /// The switch and the master are both on.
    pub fn live(&self, name: &str) -> bool {
        self.on("p-act") && self.on(name)
    }

    pub fn set(&mut self, name: &str, on: bool, outbox: &mut Outbox) {
        let Some(i) = index(name) else { return };
        self.on[i] = on;
        // What was waiting under this switch must not come back with it.
        if !on {
            outbox.cancel(|act| name == "p-act" || act.switch() == name);
        }
    }

    pub fn step_delay(&mut self, by: i32) {
        self.delay = self.delay.saturating_add_signed(by).min(MAX_DELAY);
    }

    pub fn step_level(&mut self, by: i32) {
        self.level = self.level.saturating_add_signed(by * 5).min(MAX_LEVEL);
    }

    /// Whether a waiting command may still go out.
    pub fn allows(&self, act: &Act, party: &Party, own: &str, in_skyblock: bool) -> bool {
        in_skyblock
            && self.live(act.switch())
            && (!act.needs_lead() || party.leads(own))
            && (!matches!(act, Act::Requeue { .. }) || !self.stopped())
    }

    fn stopped(&self) -> bool {
        self.halted || self.left || !self.downtime.is_empty()
    }

    /// `/odin stop`. True if a requeue was waiting.
    pub fn stop(outbox: &mut Outbox) -> bool {
        outbox.cancel(|act| matches!(act, Act::Requeue { .. }))
    }

    /// The answer to `/odin stop`. Before the end of a run it also stops the
    /// requeue still to come.
    pub fn typed_stop(&mut self, outbox: &mut Outbox) -> &'static str {
        if Self::stop(outbox) {
            "Requeue cancelled"
        } else if !self.ended && (self.live("p-requeue") || self.live("p-requeue-k")) {
            self.halted = true;
            "No requeue for this run"
        } else {
            "No requeue is waiting"
        }
    }

    /// Another world, which can be the same run after a rejoin: the reasons to
    /// stop are kept.
    pub fn new_level(&mut self) {
        self.ended = false;
    }

    /// Another run: nothing is kept for it.
    pub fn leave(&mut self) {
        self.forget_stops();
        self.ended = false;
    }

    /// Every reason to stop covers one run only.
    fn forget_stops(&mut self) {
        self.left = false;
        self.halted = false;
        self.downtime.clear();
    }

    /// False with a hint, said once, when nobody is known to lead.
    fn leads(&mut self, party: &Party, own: &str, notes: &mut Vec<Note>) -> bool {
        if party.leader.is_none() && !std::mem::replace(&mut self.hinted, true) {
            notes.push(line(HINT));
        }
        party.leads(own)
    }

    /// A server chat message, after `party` has read it.
    #[allow(clippy::too_many_arguments)]
    pub fn chat(
        &mut self,
        message: &str,
        change: &Change,
        party: &mut Party,
        own: &str,
        island: Island,
        outbox: &mut Outbox,
        now: Instant,
    ) -> Vec<Note> {
        let mut notes = Vec::new();
        if change.left && self.on("p-leave") {
            self.left = true;
            if Self::stop(outbox) {
                notes.push(line("Requeue cancelled: someone left"));
            }
        }
        if let Some(join) = &change.join {
            self.joined(join, party, own, outbox, &mut notes, now);
        }
        let stats = island == Island::Dungeon && message.starts_with(' ') && message.trim() == "> EXTRA STATS <";
        let elle = island == Island::Kuudra && message == ELLE_DONE;
        // /showextrastats may bring the header again: one end per run.
        if (stats || elle) && !self.ended {
            self.ended = true;
            let switch = if elle { "p-requeue-k" } else { "p-requeue" };
            self.run_over(switch, elle, outbox, &mut notes, now);
            if stats && self.live("p-extra") {
                outbox.act(Act::ExtraStats, "end of the run", now, now);
            }
        }
        match announce::command(message) {
            Some((Chat::Party, name, text)) => {
                self.command(name, text, party, own, outbox, &mut notes, now);
            }
            Some((Chat::Private, name, text)) => {
                let invite = matches!(text.to_ascii_lowercase().split(' ').next(), Some("invite" | "inv"));
                if let Some(name) = Name::new(name).filter(|n| invite && n.as_str() != own) {
                    if self.live("p-autoinvite") {
                        outbox.act(Act::Invite(name.clone()), name.as_str(), now, now + SOON);
                    } else if self.live("p-invite") {
                        notes.push(Note::Invite(name));
                    }
                }
            }
            _ => {}
        }
        notes
    }

    fn run_over(&mut self, switch: &str, kuudra: bool, outbox: &mut Outbox, notes: &mut Vec<Note>, now: Instant) {
        let (stopped, halted) = (self.stopped(), self.halted);
        self.forget_stops();
        if !self.live(switch) {
            return;
        }
        if stopped {
            let why = if halted { "you typed /odin stop" } else { "someone left or asked for downtime" };
            notes.push(line(format!("Not requeueing: {why}")));
            return;
        }
        let due = now + Duration::from_secs(self.delay.into());
        if outbox.act(Act::Requeue { kuudra }, "auto requeue", now, due) {
            notes.push(line(format!("Requeue in {}s, /odin stop cancels", self.delay)));
        }
    }

    fn joined(&mut self, join: &Join, party: &mut Party, own: &str, outbox: &mut Outbox, notes: &mut Vec<Note>, now: Instant) {
        // Never the player, nor someone who was here already.
        if !join.new || join.name.as_str() == own {
            return;
        }
        let mut reasons = Vec::new();
        // Only a low level is held against them next time, not a second class.
        let low = join.level < self.level;
        if self.live("p-autokick") {
            if self.on("p-remember") && self.kicked.contains(&join.name) {
                reasons.push("kicked before".to_string());
            }
            if low {
                reasons.push(format!("level {} is under {}", join.level, self.level));
            }
            if self.on("p-dupes") && join.class.as_deref().is_some_and(|c| party.class_taken(c)) {
                reasons.push(format!("second {}", join.class.as_deref().unwrap_or_default()));
            }
        }
        // A class is only counted for those who stay.
        let kick = !reasons.is_empty() && self.leads(party, own, notes);
        if !kick {
            if let Some(class) = &join.class {
                party.set_class(join.name.as_str(), class);
            }
            return;
        }
        let reasons = reasons.join(", ");
        notes.push(line(format!("Kicking {}: {reasons}", join.name.as_str())));
        if self.on("p-why") {
            outbox.act(Act::Why(join.name.clone(), reasons), "auto kick", now, now);
        }
        outbox.act(Act::AutoKick(join.name.clone()), "auto kick", now, now + SOON);
        if low && self.on("p-remember") && !self.kicked.contains(&join.name) {
            self.kicked.push(join.name.clone());
        }
    }

    /// A party chat command that does something.
    #[allow(clippy::too_many_arguments)]
    fn command(
        &mut self,
        name: &str,
        text: &str,
        party: &Party,
        own: &str,
        outbox: &mut Outbox,
        notes: &mut Vec<Note>,
        now: Instant,
    ) {
        let mut words = text.split_whitespace();
        let Some(word) = words.next().map(str::to_ascii_lowercase) else { return };
        let arg = words.next();
        let more = words.next().is_some();
        // Stopping a requeue is harmless, so it needs no switch.
        match word.as_str() {
            "dt" | "downtime" => {
                if !self.downtime.iter().any(|d| d == name) {
                    self.downtime.push(name.into());
                }
                if Self::stop(outbox) {
                    notes.push(line(format!("Requeue cancelled: {name} needs downtime")));
                }
                return;
            }
            "undt" | "undowntime" => {
                self.downtime.retain(|d| d != name);
                return;
            }
            _ => {}
        }
        let floor = FLOORS.iter().find(|f| f.0 == word);
        let (switch, targeted) = match word.as_str() {
            "warp" | "w" => ("p-warp", false),
            "allinvite" | "allinv" => ("p-allinvite", false),
            "kick" | "k" => ("p-kick", true),
            "pt" | "ptme" | "transfer" => ("p-transfer", true),
            "promote" => ("p-promote", true),
            "demote" => ("p-demote", true),
            "reinv" | "reinvite" => ("p-reinvite", false),
            "kickoffline" | "ko" => ("p-kickoffline", false),
            "boop" => ("p-boop", true),
            _ if floor.is_some() => ("p-join", false),
            _ => return,
        };
        // More words than the command takes is not the command.
        if !self.live(switch) || more || (arg.is_some() && !targeted) {
            return;
        }
        if word == "boop" {
            if let Some(who) = arg.and_then(Name::new) {
                outbox.act(Act::Boop(who), name, now, now + SOON);
            }
            return;
        }
        if !self.leads(party, own, notes) {
            return;
        }
        let act = if let Some((_, instance)) = floor {
            Act::Join(instance)
        } else if targeted {
            // Without a name the sender is meant.
            let wanted = arg.unwrap_or(name);
            let found = match arg {
                Some(_) => party.find(wanted),
                None => party.members.iter().find(|m| *m == wanted).map(String::as_str),
            };
            let Some(target) = found.filter(|t| !t.eq_ignore_ascii_case(own)).and_then(Name::new) else {
                notes.push(line(format!("!{word} from {name}: not one other member, nothing done")));
                return;
            };
            match switch {
                "p-kick" => Act::Kick(target),
                "p-transfer" => Act::Transfer(target),
                "p-promote" => Act::Promote(target),
                _ => Act::Demote(target),
            }
        } else {
            match switch {
                "p-warp" => Act::Warp,
                "p-allinvite" => Act::AllInvite,
                "p-kickoffline" => Act::KickOffline,
                _ => match Name::new(name).filter(|n| n.as_str() != own) {
                    Some(sender) => Act::Reinvite(sender),
                    None => return,
                },
            }
        };
        // Otherwise the waiting requeue would refuse it and start the old floor.
        if matches!(act, Act::Join(_)) && Self::stop(outbox) {
            notes.push(line(format!("Requeue replaced: {name} asked for !{word}")));
        }
        let wait = if matches!(act, Act::Reinvite(_)) { Duration::from_secs(5) } else { SOON };
        outbox.act(act, name, now, now + wait);
    }

    /// The commands `!help` may list: those the player can act on as leader.
    pub fn help(&self, party: &Party, own: &str) -> String {
        let list = [
            ("p-warp", "warp"),
            ("p-allinvite", "allinvite"),
            ("p-kick", "kick"),
            ("p-join", "f1-f7, m1-m7, t1-t5"),
            ("p-transfer", "pt"),
            ("p-promote", "promote"),
            ("p-demote", "demote"),
            ("p-reinvite", "reinv"),
            ("p-kickoffline", "kickoffline"),
            ("p-boop", "boop"),
        ];
        let lead = party.leads(own);
        let words = list.iter().filter(|(s, _)| self.live(s) && (lead || *s == "p-boop")).map(|l| l.1);
        words.collect::<Vec<_>>().join(", ")
    }

    pub fn serialize(&self) -> String {
        let switches: String = SWITCHES.iter().zip(self.on).map(|(s, on)| format!("actions\t{}\t{on}\n", s.0)).collect();
        format!("{switches}actions-delay\t{}\nactions-level\t{}\n", self.delay, self.level)
    }

    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            if let Some((name, on)) = line.strip_prefix("actions\t").and_then(|l| l.split_once('\t')) {
                if let Some(i) = index(name) {
                    self.on[i] = on == "true";
                }
            } else if let Some(Ok(delay)) = line.strip_prefix("actions-delay\t").map(str::parse::<u32>) {
                self.delay = delay.min(MAX_DELAY);
            } else if let Some(Ok(level)) = line.strip_prefix("actions-level\t").map(str::parse::<u32>) {
                self.level = level.min(MAX_LEVEL);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATS: &str = "                             > EXTRA STATS <";

    struct Test {
        a: Actions,
        party: Party,
        out: Outbox,
        t: Instant,
        island: Island,
    }

    impl Test {
        /// Everything on, leading a party of Me, Al, Alex and Bob.
        fn new() -> Self {
            let mut a = Actions::default();
            let mut out = Outbox::default();
            for (name, ..) in SWITCHES {
                a.set(name, true, &mut out);
            }
            let mut test = Self { a, party: Party::default(), out, t: Instant::now(), island: Island::Dungeon };
            test.say("Party Leader: Me ●");
            test.say("Party Members: Al ● Alex ● Bob ●");
            test
        }

        fn say(&mut self, message: &str) -> Vec<Note> {
            let change = self.party.chat(message, "Me");
            self.a.chat(message, &change, &mut self.party, "Me", self.island, &mut self.out, self.t)
        }

        /// Everything that goes out in the next `secs` seconds.
        fn run(&mut self, secs: u64) -> Vec<String> {
            let mut sent = Vec::new();
            for _ in 0..secs * 10 {
                self.t += Duration::from_millis(100);
                let (a, party) = (&self.a, &self.party);
                let allow = |act: &Act| a.allows(act, party, "Me", true);
                sent.extend(self.out.pop(self.t, &allow).map(|s| s.line));
            }
            sent
        }

        /// A run's end a minute later. A new run needs `a.leave()` first.
        fn end(&mut self, header: &str) -> Vec<Note> {
            self.t += Duration::from_secs(61);
            self.say(header)
        }

        /// A party command from Bob, after things have settled.
        fn bob(&mut self, text: &str) -> Vec<String> {
            self.run(20);
            self.say(&format!("Party > [VIP] Bob: {text}"));
            self.run(8)
        }
    }

    #[test]
    fn each_command_sends_exactly_its_own() {
        let mut t = Test::new();
        for (text, want) in [
            ("!warp", "/party warp"),
            ("!W", "/party warp"),
            ("!allinv", "/party settings allinvite"),
            ("!allinvite", "/party settings allinvite"),
            ("!kick Alex", "/p kick Alex"),
            ("!k ale", "/p kick Alex"),
            ("!kick", "/p kick Bob"),
            ("!ptme", "/party transfer Bob"),
            ("!pt al", "/party transfer Al"),
            ("!transfer alex", "/party transfer Alex"),
            ("!promote", "/party promote Bob"),
            ("!demote Al", "/party demote Al"),
            ("!reinv", "/p invite Bob"),
            ("!reinvite", "/p invite Bob"),
            ("!ko", "/p kickoffline"),
            ("!kickoffline", "/p kickoffline"),
            ("!boop Zed_1", "/boop Zed_1"),
            ("!f1", "/joininstance catacombs_floor_one"),
            ("!F7", "/joininstance catacombs_floor_seven"),
            ("!m1", "/joininstance master_catacombs_floor_one"),
            ("!t1", "/joininstance kuudra_normal"),
            ("!t5", "/joininstance kuudra_infernal"),
        ] {
            assert_eq!(t.bob(text), [want], "{text}");
            t.say("Party Members: Al ● Alex ● Bob ●");
        }
    }

    #[test]
    fn reinvite_waits_and_commands_say_who_asked() {
        let mut t = Test::new();
        t.say("Party > Bob: !reinv");
        assert!(t.run(4).is_empty());
        assert_eq!(t.run(2), ["/p invite Bob"]);
        t.say("Party > Alex: !warp");
        t.t += SOON;
        let allow = |_: &Act| true;
        let sent = t.out.pop(t.t + GAP_DONE, &allow).unwrap();
        assert_eq!(sent.note.as_deref(), Some("Sent /party warp (asked by Alex)"));
    }

    const GAP_DONE: Duration = Duration::from_secs(1);

    #[test]
    fn hostile_text_does_nothing() {
        let mut t = Test::new();
        for text in [
            "!kick a b",
            "!kick /p disband",
            "!kick /p",
            "!kick Al\u{435}x",
            "!kick a",
            "!kick nobody",
            "!kick me",
            "!pt Me",
            "!warp now",
            "!f8",
            "!m?",
            "!p disband",
            "!disband",
            "!boop",
            "!boop a b",
            "!boop /p",
            "!boop Ünï",
            "!joininstance catacombs_floor_seven",
        ] {
            assert!(t.bob(text).is_empty(), "{text}");
        }
        for chat in [
            "Guild > Bob: Party > Bob: !warp",
            "[100] Bob: Party > Bob: !warp",
            "Party > Bob: hi Party > Me: !warp",
            "From Bob: !warp",
            "From Bob: !kick Alex",
            "Co-op > Bob: !warp",
            "Guild > Bob: !f7",
        ] {
            t.say(chat);
            assert!(t.run(8).is_empty(), "{chat}");
        }
        // The player's own "!kick" never kicks the player.
        t.say("Party > Me: !kick");
        assert!(t.run(8).is_empty());
    }

    #[test]
    fn nothing_without_the_master_the_switch_or_the_lead() {
        let all = ["!warp", "!allinvite", "!kick Al", "!pt", "!promote", "!demote", "!reinv", "!ko", "!boop Al", "!f7"];
        let end = |t: &mut Test| {
            t.say("Party Finder > New joined the dungeon group! (Mage Level 1)");
            t.say(STATS);
            t.say("From Zed: !invite");
            t.run(40)
        };
        let mut t = Test::new();
        t.a.level = 10;
        t.a.set("p-act", false, &mut t.out);
        for text in all {
            assert!(t.bob(text).is_empty(), "{text}");
        }
        assert!(end(&mut t).is_empty());
        for (name, ..) in SWITCHES {
            t.a.set(name, name == "p-act", &mut t.out);
        }
        for text in all {
            assert!(t.bob(text).is_empty(), "{text}");
        }
        assert!(end(&mut t).is_empty());
        let mut t = Test::new();
        t.say("The party was transferred to Bob by Me");
        t.a.level = 10;
        t.a.set("p-boop", false, &mut t.out);
        t.a.set("p-requeue", false, &mut t.out);
        t.a.set("p-extra", false, &mut t.out);
        t.a.set("p-autoinvite", false, &mut t.out);
        for text in all {
            assert!(t.bob(text).is_empty(), "{text}");
        }
        assert!(end(&mut t).is_empty());
    }

    #[test]
    fn leading_is_checked_again_when_sending_and_the_hint_comes_once() {
        let mut t = Test::new();
        t.say("Party > Bob: !warp");
        t.say("The party was transferred to Bob by Me");
        assert!(t.run(8).is_empty());
        let mut t = Test::new();
        t.party.clear();
        assert_eq!(t.say("Party > Bob: !warp"), [line(HINT)]);
        assert!(t.say("Party > Bob: !warp").is_empty());
        assert!(t.run(8).is_empty());
    }

    #[test]
    fn only_one_queue_command_in_ten_seconds() {
        let mut t = Test::new();
        t.say("Party > Bob: !f1");
        t.say("Party > Bob: !f2");
        assert_eq!(t.run(3), ["/joininstance catacombs_floor_one"]);
        t.say("Party > Bob: !f3");
        assert!(t.run(12).is_empty());
        assert_eq!(t.bob("!f3"), ["/joininstance catacombs_floor_three"]);
    }

    #[test]
    fn requeue_waits_and_is_cancelled() {
        let mut t = Test::new();
        t.a.set("p-extra", false, &mut t.out);
        assert_eq!(t.say(STATS), [line("Requeue in 2s, /odin stop cancels")]);
        assert!(t.run(1).is_empty());
        assert_eq!(t.run(2), ["/instancerequeue"]);
        t.island = Island::Kuudra;
        t.a.leave();
        t.end(ELLE_DONE);
        assert_eq!(t.run(3), ["/instancerequeue"]);
        t.island = Island::Dungeon;
        let cancels: [&dyn Fn(&mut Test); 6] = [
            &|t| assert!(Actions::stop(&mut t.out)),
            &|t| drop(t.say("Alex has left the party.")),
            &|t| drop(t.say("Party > Bob: !dt food")),
            &|t| {
                t.a.set("p-act", false, &mut t.out);
                t.a.set("p-act", true, &mut t.out);
            },
            &|t| {
                t.out.clear();
                t.a.leave();
            },
            &|t| t.a.set("p-requeue", false, &mut t.out),
        ];
        for cancel in cancels {
            let mut t = Test::new();
            t.a.set("p-extra", false, &mut t.out);
            t.say(STATS);
            cancel(&mut t);
            assert!(t.run(8).is_empty());
        }
    }

    #[test]
    fn leaving_or_downtime_skips_one_requeue() {
        let mut t = Test::new();
        t.a.set("p-extra", false, &mut t.out);
        for stop in ["Alex has left the party.", "Party > Bob: !dt"] {
            t.a.leave();
            t.say(stop);
            t.end(STATS);
            // Nor does the header coming twice bring it back.
            t.say(STATS);
            assert!(t.run(20).is_empty(), "{stop}");
            t.a.leave();
            t.end(STATS);
            assert_eq!(t.run(20), ["/instancerequeue"], "{stop}");
        }
        t.a.leave();
        t.say("Party > Bob: !dt");
        t.say("Party > Bob: !undt");
        t.end(STATS);
        assert_eq!(t.run(20), ["/instancerequeue"]);
        t.a.set("p-leave", false, &mut t.out);
        t.a.leave();
        t.say("Alex has left the party.");
        t.end(STATS);
        assert_eq!(t.run(20), ["/instancerequeue"]);
    }

    #[test]
    fn a_second_header_never_requeues() {
        let mut t = Test::new();
        t.a.set("p-extra", false, &mut t.out);
        t.say("Party > Bob: !dt");
        t.say(STATS);
        // As after /showextrastats, minutes later in the same lobby.
        assert!(t.end(STATS).is_empty());
        t.t += Duration::from_secs(60);
        assert!(t.end(STATS).is_empty());
        assert!(t.run(20).is_empty());
        t.a.leave();
        t.say(STATS);
        assert_eq!(t.run(20), ["/instancerequeue"]);
    }

    #[test]
    fn odin_stop_before_the_end_stops_this_run() {
        let mut t = Test::new();
        t.a.set("p-extra", false, &mut t.out);
        assert_eq!(t.a.typed_stop(&mut t.out), "No requeue for this run");
        assert_eq!(t.say(STATS), [line("Not requeueing: you typed /odin stop")]);
        assert!(t.run(20).is_empty());
        // After the end there is nothing left to stop.
        assert_eq!(t.a.typed_stop(&mut t.out), "No requeue is waiting");
        t.a.leave();
        t.say(STATS);
        assert_eq!(t.a.typed_stop(&mut t.out), "Requeue cancelled");
        assert!(t.run(20).is_empty());
        // Leaving the world forgets it.
        t.a.leave();
        t.a.typed_stop(&mut t.out);
        t.a.leave();
        t.say(STATS);
        assert_eq!(t.run(20), ["/instancerequeue"]);
        t.a.leave();
        t.a.set("p-requeue", false, &mut t.out);
        t.a.set("p-requeue-k", false, &mut t.out);
        assert_eq!(t.a.typed_stop(&mut t.out), "No requeue is waiting");
    }

    #[test]
    fn a_rejoin_keeps_every_reason_to_stop() {
        let reasons: [&dyn Fn(&mut Test); 3] = [
            &|t| assert_eq!(t.a.typed_stop(&mut t.out), "No requeue for this run"),
            &|t| drop(t.say("Party > Bob: !dt")),
            &|t| drop(t.say("Alex has left the party.")),
        ];
        for stop in reasons {
            let mut t = Test::new();
            t.a.set("p-extra", false, &mut t.out);
            stop(&mut t);
            t.a.new_level();
            t.say(STATS);
            assert!(t.run(20).is_empty());
            // The run after it is not stopped.
            t.a.leave();
            t.say(STATS);
            assert_eq!(t.run(20), ["/instancerequeue"]);
        }
    }

    #[test]
    fn a_floor_command_replaces_a_waiting_requeue() {
        let mut t = Test::new();
        t.a.set("p-extra", false, &mut t.out);
        t.say(STATS);
        assert_eq!(t.say("Party > Bob: !m7"), [line("Requeue replaced: Bob asked for !m7")]);
        assert_eq!(t.run(20), ["/joininstance master_catacombs_floor_seven"]);
        // Without the switch or the lead the requeue stays.
        for off in [true, false] {
            let mut t = Test::new();
            t.a.set("p-extra", false, &mut t.out);
            if off {
                t.a.set("p-join", false, &mut t.out);
            } else {
                t.say("The party was transferred to Bob by Me");
            }
            t.say(STATS);
            assert!(t.say("Party > Bob: !m7").is_empty());
            assert_eq!(t.run(20), ["/instancerequeue"]);
        }
    }

    #[test]
    fn only_a_level_kick_is_remembered() {
        let mut t = Test::new();
        t.a.set("p-why", false, &mut t.out);
        t.a.level = 20;
        t.say("Party Finder > Ann joined the dungeon group! (Mage Level 30)");
        t.say("Party Finder > Twin joined the dungeon group! (Mage Level 30)");
        assert_eq!(t.run(5), ["/party kick Twin"]);
        assert!(t.a.kicked.is_empty());
        t.say("Twin has been removed from the party.");
        t.run(20);
        t.say("Party Finder > Twin joined the dungeon group! (Tank Level 30)");
        assert!(t.run(5).is_empty());
        t.say("Party Finder > Weak joined the dungeon group! (Healer Level 3)");
        assert_eq!(t.a.kicked, [Name::new("Weak").unwrap()]);
    }

    #[test]
    fn extra_stats_is_asked_once() {
        let mut t = Test::new();
        t.a.set("p-requeue", false, &mut t.out);
        t.say(STATS);
        assert_eq!(t.run(5), ["/showextrastats"]);
        t.say(STATS);
        assert!(t.run(5).is_empty());
    }

    #[test]
    fn auto_kick_rules() {
        let join = |t: &mut Test, name: &str, class: &str, level: u32| {
            t.run(20);
            t.say(&format!("Party Finder > {name} joined the dungeon group! ({class} Level {level})"));
            t.run(5)
        };
        let mut t = Test::new();
        t.a.set("p-why", false, &mut t.out);
        // Level 0 is off.
        assert!(join(&mut t, "Low", "Tank", 1).is_empty());
        t.a.level = 20;
        assert!(join(&mut t, "Good", "Mage", 20).is_empty());
        assert_eq!(join(&mut t, "Weak", "Healer", 19), ["/party kick Weak"]);
        assert_eq!(join(&mut t, "Twin", "Mage", 40), ["/party kick Twin"]);
        // Unknown classes are never guessed, and a kicked one's is not counted.
        assert!(join(&mut t, "Heal", "Healer", 40).is_empty());
        // Already here, and the player.
        assert!(join(&mut t, "Alex", "Mage", 1).is_empty());
        assert!(join(&mut t, "Me", "Mage", 1).is_empty());
        t.say("Weak has been removed from the party.");
        assert_eq!(join(&mut t, "Weak", "Archer", 50), ["/party kick Weak"]);
        t.a.set("p-remember", false, &mut t.out);
        t.say("Weak has been removed from the party.");
        assert!(join(&mut t, "Weak", "Archer", 50).is_empty());
        t.island = Island::Kuudra;
        t.run(20);
        t.say("Party Finder > Kid joined the group! (Combat Level 5)");
        assert_eq!(t.run(5), ["/party kick Kid"]);
        t.a.set("p-why", true, &mut t.out);
        t.run(20);
        t.say("Party Finder > Tiny joined the group! (Combat Level 5)");
        assert_eq!(t.run(5), ["/pc Kicked Tiny for: level 5 is under 20", "/party kick Tiny"]);
    }

    #[test]
    fn private_invite_asks_unless_told_not_to() {
        let mut t = Test::new();
        t.a.set("p-autoinvite", false, &mut t.out);
        assert_eq!(t.say("From [VIP] Zed: !inv"), [Note::Invite(Name::new("Zed").unwrap())]);
        assert!(t.run(5).is_empty());
        assert!(t.say("From Zed: hi !invite").is_empty());
        assert!(t.say("Party > Zed: !invite").is_empty());
        t.a.set("p-autoinvite", true, &mut t.out);
        t.say("From Zed: !invite");
        assert_eq!(t.run(5), ["/p invite Zed"]);
    }

    #[test]
    fn old_saves_load_off_and_settings_round_trip() {
        let mut a = Actions::default();
        a.load("world3\ttrue\npaul\ttrue\n");
        assert!(!a.on("p-act") && !a.on("p-requeue") && !a.on("p-autoinvite"));
        a.set("p-act", true, &mut Outbox::default());
        a.step_delay(99);
        a.step_level(3);
        let mut b = Actions::default();
        b.load(&a.serialize());
        assert_eq!((b.on("p-act"), b.delay, b.level), (true, 30, 15));
        b.step_delay(-99);
        b.step_level(-99);
        assert_eq!((b.delay, b.level), (0, 0));
    }
}
