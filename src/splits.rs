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
        // A missed earlier message leaves that segment unrecorded.
        let Some(previous) = i.checked_sub(1).and_then(|p| self.times[p].map(|t| (p, t))) else {
            return news;
        };
        let segment = now.duration_since(previous.1).as_secs_f32();
        self.best(self.splits[previous.0].0, segment, &mut news);
        if i + 1 == self.splits.len() {
            if let Some(start) = self.times[0] {
                self.best("Total", now.duration_since(start).as_secs_f32(), &mut news);
            }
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
    let minutes = (seconds / 60.0) as u32;
    let rest = seconds - minutes as f32 * 60.0;
    if minutes > 0 {
        format!("{minutes}m {rest:.1}s")
    } else {
        format!("{rest:.2}s")
    }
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
}
