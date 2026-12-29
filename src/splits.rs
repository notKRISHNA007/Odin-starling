//! Port of Odin's `SplitsManager`: dungeon and Kuudra split timers and bests.
use std::collections::BTreeMap;
use std::time::Instant;

type Test = fn(&str) -> bool;
type Split = (&'static str, Test);

fn mort(m: &str) -> bool {
    m == "[NPC] Mort: Here, I found this map when I first entered the dungeon."
        || m == "[NPC] Mort: Right-click the Orb for spells, and Left-click (or Drop) to use your Ultimate!"
}

fn blood_open(m: &str) -> bool {
    const LINES: [&str; 8] = [
        "Congratulations, you made it through the Entrance.",
        "Ah, you've finally arrived.",
        "Ah, we meet again...",
        "So you made it this far... interesting.",
        "You've managed to scratch and claw your way here, eh?",
        "I'm starting to get tired of seeing you around here...",
        "Oh.. hello?",
        "Things feel a little more roomy now, eh?",
    ];
    m == "The BLOOD DOOR has been opened!"
        || m.strip_prefix("[BOSS] The Watcher: ").is_some_and(|l| LINES.contains(&l))
}

fn portal(m: &str) -> bool {
    m == "[BOSS] The Watcher: You have proven yourself. You may pass."
}

fn defeated(m: &str) -> bool {
    m.trim().strip_prefix("☠ Defeated ").is_some_and(|r| r.contains(" in "))
}

macro_rules! line {
    ($text:literal) => {
        |m: &str| m == $text
    };
}

fn boss(floor: u32) -> Vec<Split> {
    match floor {
        1 => vec![
            ("Bonzo's Sike", line!("[BOSS] Bonzo: Gratz for making it this far, but I'm basically unbeatable.")),
            ("Cleared", line!("[BOSS] Bonzo: Oh I'm dead!")),
        ],
        2 => vec![
            ("Scarf's minions", line!("[BOSS] Scarf: This is where the journey ends for you, Adventurers.")),
            ("Cleared", line!("[BOSS] Scarf: Did you forget? I was taught by the best! Let's dance.")),
        ],
        3 => vec![
            ("The Guardians", line!("[BOSS] The Professor: I was burdened with terrible news recently...")),
            ("The Professor", line!("[BOSS] The Professor: Oh? You found my Guardians' one weakness?")),
            ("Cleared", line!("[BOSS] The Professor: What?! My Guardian power is unbeatable!")),
        ],
        4 => vec![("Cleared", line!("[BOSS] Thorn: Welcome Adventurers! I am Thorn, the Spirit! And host of the Vegan Trials!"))],
        5 => vec![("Cleared", line!("[BOSS] Livid: Welcome, you've arrived right on time. I am Livid, the Master of Shadows."))],
        6 => vec![
            ("Terracottas", line!("[BOSS] Sadan: So you made it all the way here... Now you wish to defy me? Sadan?!")),
            ("Giants", line!("[BOSS] Sadan: ENOUGH!")),
            ("Cleared", line!("[BOSS] Sadan: You did it. I understand now, you have earned my respect.")),
        ],
        7 => vec![
            ("Maxor", line!("[BOSS] Maxor: WELL! WELL! WELL! LOOK WHO'S HERE!")),
            ("Storm", line!("[BOSS] Storm: Pathetic Maxor, just like expected.")),
            ("Terminals", line!("[BOSS] Goldor: Who dares trespass into my domain?")),
            ("Goldor", line!("The Core entrance is opening!")),
            ("Necron", line!("[BOSS] Necron: You went further than any human before, congratulations.")),
            ("Cleared", line!("[BOSS] Wither King: You... again?")),
        ],
        _ => Vec::new(),
    }
}

fn kuudra(tier: &str) -> Vec<Split> {
    let mut splits: Vec<Split> = vec![
        ("Supplies", line!("[NPC] Elle: Okay adventurers, I will go and fish up Kuudra!")),
        ("Build", line!("[NPC] Elle: OMG! Great work collecting my supplies!")),
    ];
    let ballista: Test = line!("[NPC] Elle: Phew! The Ballista is finally ready! It should be strong enough to tank Kuudra's blows now!");
    if tier == "T5" {
        splits.push(("Eaten", ballista));
        splits.push(("Stun", |m| {
            !m.starts_with("Elle ") && m.ends_with(" has been eaten by Kuudra!")
        }));
        splits.push(("DPS", |m| m.ends_with(" destroyed one of Kuudra's pods!")));
    } else {
        splits.push(("Stun", ballista));
    }
    splits.push(("Cleared", line!("[NPC] Elle: POW! SURELY THAT'S IT! I don't think he has any more in him!")));
    splits.push(("Total", line!("[NPC] Elle: Good job everyone. A hard fought battle come to an end. Let's get out of here before we run into any more trouble!")));
    splits
}

/// `floor` is the sidebar's tier: "E", "F7", "M3" or "T5".
fn table(floor: &str) -> Vec<Split> {
    if floor.starts_with('T') {
        return kuudra(floor);
    }
    let number = floor.get(1..).and_then(|n| n.parse().ok()).unwrap_or(0);
    let mut splits: Vec<Split> = vec![("Blood Open", mort), ("Blood Clear", blood_open), ("Portal Entry", portal)];
    splits.extend(boss(number));
    splits.push(("Total", defeated));
    splits
}

pub struct Row {
    pub name: &'static str,
    pub seconds: f32,
    pub current: bool,
}

#[derive(Default)]
pub struct Splits {
    floor: String,
    splits: Vec<Split>,
    times: Vec<Option<Instant>>,
    /// "floor name" to best seconds.
    pub bests: BTreeMap<String, f32>,
}

impl Splits {
    pub fn start(&mut self, floor: &str) {
        self.floor = floor.to_string();
        self.splits = table(floor);
        self.times = vec![None; self.splits.len()];
    }

    pub fn clear(&mut self) {
        self.splits.clear();
        self.times.clear();
    }

    /// Returns new personal bests to announce.
    pub fn message(&mut self, message: &str, now: Instant) -> Vec<String> {
        let mut news = Vec::new();
        let Some(i) = self.splits.iter().position(|(_, test)| test(message)) else { return news };
        if self.times[i].is_some() {
            return news;
        }
        self.times[i] = Some(now);
        let last = i + 1 == self.splits.len();
        let mut from = i.checked_sub(1);
        // The Wither King line only comes in master mode, so on F7 Necron ends at the defeat.
        if last && self.floor == "F7" && from.is_some_and(|p| self.times[p].is_none()) {
            from = i.checked_sub(2);
        }
        // A missed earlier message leaves that segment unrecorded.
        if let Some((p, then)) = from.and_then(|p| self.times[p].map(|t| (p, t))) {
            self.best(self.splits[p].0, now.duration_since(then).as_secs_f32(), &mut news);
        }
        // The total needs only the start.
        if let Some(start) = self.times[0].filter(|_| last) {
            self.best("Total", now.duration_since(start).as_secs_f32(), &mut news);
        }
        news
    }

    fn best(&mut self, name: &str, seconds: f32, news: &mut Vec<String>) {
        self.record(format!("{} {name}", self.floor), seconds, news);
    }

    /// Keeps a best time, saved and listed with the splits.
    pub fn record(&mut self, key: String, seconds: f32, news: &mut Vec<String>) {
        if self.bests.get(&key).is_none_or(|old| seconds < *old) {
            news.push(format!("New best {key}: {}", time(seconds)));
            self.bests.insert(key, seconds);
        }
    }

    /// Started segments, plus the total. Empty before the run begins.
    pub fn rows(&self, now: Instant) -> Vec<Row> {
        let Some(start) = self.times.first().copied().flatten() else { return Vec::new() };
        let last = self.times.len() - 1;
        let end = self.times[last].unwrap_or(now);
        let mut rows = Vec::new();
        for i in 0..last {
            let Some(from) = self.times[i] else { continue };
            // The next recorded split ends this segment.
            let to = self.times[i + 1..].iter().find_map(|t| *t);
            rows.push(Row {
                name: self.splits[i].0,
                seconds: to.unwrap_or(end).duration_since(from).as_secs_f32(),
                current: to.is_none(),
            });
        }
        rows.push(Row { name: "Total", seconds: end.duration_since(start).as_secs_f32(), current: false });
        rows
    }

    pub fn serialize(&self) -> String {
        self.bests.iter().map(|(k, v)| format!("pb\t{k}\t{v}\n")).collect()
    }

    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            let mut parts = line.split('\t');
            if let (Some("pb"), Some(key), Some(Ok(v))) =
                (parts.next(), parts.next(), parts.next().map(str::parse::<f32>))
            {
                self.bests.insert(key.to_string(), v);
            }
        }
    }
}

pub fn time(seconds: f32) -> String {
    // Round before splitting off the minutes, or 119.97 reads "1m 60.0s".
    if (seconds * 100.0).round() < 6000.0 {
        return format!("{seconds:.2}s");
    }
    let seconds = (seconds * 10.0).round() / 10.0;
    let minutes = (seconds / 60.0) as u32;
    let rest = seconds - minutes as f32 * 60.0;
    format!("{minutes}m {rest:.1}s")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn floor_one_run() {
        let mut s = Splits::default();
        s.start("F1");
        let t = Instant::now();
        let at = |n| t + Duration::from_secs(n);
        assert!(s.rows(t).is_empty());
        s.message("[NPC] Mort: Here, I found this map when I first entered the dungeon.", at(0));
        let news = s.message("The BLOOD DOOR has been opened!", at(30));
        assert_eq!(news, ["New best F1 Blood Open: 30.00s"]);
        let rows = s.rows(at(40));
        assert_eq!(rows.len(), 3);
        assert!(rows[1].current);
        assert_eq!(rows[2].seconds, 40.0);
        let mut other = Splits::default();
        other.load(&s.serialize());
        assert_eq!(other.bests, s.bests);
    }

    const MORT: &str = "[NPC] Mort: Here, I found this map when I first entered the dungeon.";
    const DEFEATED: &str = "  ☠ Defeated Necron in 05m 00s";

    /// An F7 run has no Wither King line.
    const F7: [&str; 9] = [
        MORT,
        "The BLOOD DOOR has been opened!",
        "[BOSS] The Watcher: You have proven yourself. You may pass.",
        "[BOSS] Maxor: WELL! WELL! WELL! LOOK WHO'S HERE!",
        "[BOSS] Storm: Pathetic Maxor, just like expected.",
        "[BOSS] Goldor: Who dares trespass into my domain?",
        "The Core entrance is opening!",
        "[BOSS] Necron: You went further than any human before, congratulations.",
        DEFEATED,
    ];

    fn run(floor: &str, lines: &[&str]) -> (Splits, Vec<String>, Instant) {
        let mut s = Splits::default();
        s.start(floor);
        let t = Instant::now();
        let mut news = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            news = s.message(line, t + Duration::from_secs(10 * i as u64));
        }
        (s, news, t + Duration::from_secs(10 * lines.len() as u64))
    }

    #[test]
    fn floor_seven_saves_necron_and_the_total() {
        let (s, news, end) = run("F7", &F7);
        assert_eq!(news, ["New best F7 Necron: 10.00s", "New best F7 Total: 1m 20.0s"]);
        assert!(!s.bests.contains_key("F7 Cleared"));
        let names: Vec<&str> = s.rows(end).iter().map(|r| r.name).collect();
        assert_eq!(names[names.len() - 2..], ["Necron", "Total"]);
        assert!(!names.contains(&"Cleared"));
    }

    #[test]
    fn a_missed_line_still_saves_the_total() {
        let (s, ..) = run("F7", &[MORT, DEFEATED]);
        assert_eq!(s.bests.keys().collect::<Vec<_>>(), ["F7 Total"]);
        // Without Necron's line its segment is unknown, not part of Goldor's.
        let lines: Vec<&str> = F7.iter().copied().filter(|l| !l.starts_with("[BOSS] Necron")).collect();
        let (s, ..) = run("F7", &lines);
        assert!(s.bests.contains_key("F7 Total"));
        assert!(!s.bests.contains_key("F7 Goldor") && !s.bests.contains_key("F7 Necron"));
        // Other floors keep the strict rule, master mode too.
        let (s, ..) = run("M7", &F7);
        assert!(s.bests.contains_key("M7 Total") && !s.bests.contains_key("M7 Necron"));
        let (s, ..) = run("F1", &[MORT, "[BOSS] Bonzo: Gratz for making it this far, but I'm basically unbeatable.", DEFEATED]);
        assert_eq!(s.bests.keys().collect::<Vec<_>>(), ["F1 Total"]);
    }

    #[test]
    fn times_round_before_the_minutes() {
        assert_eq!(time(119.97), "2m 0.0s");
        assert_eq!(time(59.999), "1m 0.0s");
        assert_eq!(time(59.99), "59.99s");
        assert_eq!(time(61.25), "1m 1.3s");
    }
}
