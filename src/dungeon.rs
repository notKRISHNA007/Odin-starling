//! Port of Odin's `DungeonListener`, `DungeonUtils` score, `MapInfo`,
//! `PuzzleHud` and `BlessingDisplay`. Display only: nothing is sent.
use crate::text::number;

const BLESSINGS: [&str; 5] = ["Power", "Time", "Stone", "Life", "Wisdom"];
const PUZZLES: [&str; 10] = [
    "Higher Or Lower", "Creeper Beams", "Three Weirdos", "Tic Tac Toe", "Water Board",
    "Teleport Maze", "Boulder", "Ice Fill", "Ice Path", "Quiz",
];
const WATCHER_DONE: &str = "[BOSS] The Watcher: You have proven yourself. You may pass.";

#[derive(Clone, Debug, PartialEq)]
pub struct Puzzle {
    pub name: String,
    pub mark: char,
    /// Who solved or failed it, or empty.
    pub by: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Teammate {
    pub name: String,
    /// "Mage", "Archer", ...
    pub class: String,
    pub level: String,
    pub dead: bool,
}

#[derive(Debug, Default)]
pub struct Dungeon {
    pub floor: String,
    pub in_boss: bool,
    pub secrets: u64,
    pub secrets_percent: f64,
    pub crypts: u64,
    pub deaths: u64,
    pub completed_rooms: u64,
    pub cleared_percent: u64,
    pub puzzle_count: u64,
    pub puzzles: Vec<Puzzle>,
    pub team: Vec<Teammate>,
    pub blessings: [u32; 5],
    pub mimic: bool,
    pub prince: bool,
    /// Who has killed a bat, each counted once.
    pub bats: Vec<String>,
    /// Mayor Paul's +10, which cannot be read from the client.
    pub paul: bool,
    watcher_done: bool,
    blood_done: bool,
    /// The party said Blaze is done, which the tab list may not show yet.
    blaze_said: bool,
    /// Which of the 270 and 300 alerts have shown.
    announced: u64,
}

impl Dungeon {
    pub fn reset(&mut self) {
        *self = Self { paul: self.paul, ..Default::default() };
    }

    /// Reads one tab list row, codes stripped.
    pub fn tab_line(&mut self, line: &str) {
        let trimmed = line.trim();
        let field = |prefix| trimmed.strip_prefix(prefix).map(str::trim);
        if let Some(v) = field("Secrets Found:") {
            match v.strip_suffix('%') {
                Some(p) => self.secrets_percent = p.parse().unwrap_or(self.secrets_percent),
                None => self.secrets = number(v).unwrap_or(self.secrets),
            }
        } else if let Some(v) = field("Crypts:") {
            self.crypts = number(v).unwrap_or(self.crypts);
        } else if let Some(v) = field("Completed Rooms:") {
            self.completed_rooms = number(v).unwrap_or(self.completed_rooms);
        } else if let Some(v) = field("Team Deaths:") {
            self.deaths = number(v).unwrap_or(self.deaths);
        } else if let Some(v) = field("Puzzles:") {
            let count = v.trim_matches(['(', ')']);
            self.puzzle_count = number(count).unwrap_or(self.puzzle_count);
        } else if let Some(mut puzzle) = puzzle(trimmed) {
            // An unsolved row is older news than the party's "blaze done".
            if self.blaze_said && blaze(&puzzle.name) {
                match puzzle.mark {
                    '✦' => puzzle.mark = '✔',
                    _ => self.blaze_said = false,
                }
            }
            // Undiscovered puzzles all read "???" and are counted by the header.
            if puzzle.name != "???" {
                match self.puzzles.iter_mut().find(|p| p.name == puzzle.name) {
                    Some(known) => *known = puzzle,
                    None => self.puzzles.push(puzzle),
                }
            }
        } else if let Some(mate) = teammate(trimmed) {
            match self.team.iter_mut().find(|t| t.name == mate.name) {
                // A dead player's row shows DEAD instead of the class.
                Some(known) if mate.dead => known.dead = true,
                Some(known) => *known = mate,
                None => self.team.push(mate),
            }
        }
    }

    pub fn sidebar_line(&mut self, line: &str) {
        if let Some(rest) = line.trim().strip_prefix("Cleared:") {
            let Some(percent) = rest.split('%').next().and_then(|p| number(p.trim())) else { return };
            if percent != self.cleared_percent && self.watcher_done {
                self.blood_done = true;
            }
            self.cleared_percent = percent;
        }
    }

    /// The tab footer lists the active blessings.
    pub fn footer(&mut self, footer: &str) {
        for (level, name) in self.blessings.iter_mut().zip(BLESSINGS) {
            if let Some((_, rest)) = footer.split_once(&format!("Blessing of {name} ")) {
                let numeral = rest.split(|c| !matches!(c, 'I' | 'V' | 'X')).next().unwrap_or("");
                *level = roman(numeral);
            }
        }
    }

    pub fn blessing_lines(&self) -> impl Iterator<Item = (&'static str, u32)> + '_ {
        BLESSINGS.into_iter().zip(self.blessings).filter(|(_, level)| *level > 0)
    }

    pub fn chat(&mut self, message: &str, own: &str) {
        match message {
            WATCHER_DONE => self.watcher_done = true,
            "A Prince falls. +1 Bonus Score" => self.prince = true,
            "A Bat has been slain. +1 Bonus Score" => self.bat(own),
            _ => {}
        }
        // Teammates' mods announcing what they killed.
        let said = message.strip_prefix("Party > ").and_then(|m| m.split_once(": "));
        let Some((sender, said)) = said.and_then(|(who, said)| Some((crate::party::sender(who)?, said))) else { return };
        let said = said.to_ascii_lowercase();
        match said.trim_end_matches('!') {
            "mimic killed" | "mimic slain" | "mimic dead" if matches!(self.floor_number(), 6 | 7) => self.mimic = true,
            "prince killed" | "prince slain" | "prince dead" => self.prince = true,
            "bat killed" | "bat slain" | "bat dead" => self.bat(sender),
            "blaze done" | "blaze puzzle solved" => {
                if let Some(p) = self.puzzles.iter_mut().find(|p| blaze(&p.name) && p.mark != '✖') {
                    p.mark = '✔';
                    self.blaze_said = true;
                }
            }
            _ => {}
        }
    }

    fn bat(&mut self, killer: &str) {
        if !self.bats.iter().any(|name| name == killer) {
            self.bats.push(killer.to_string());
        }
    }

    /// The Watcher has let the party pass.
    pub fn watcher_done(&self) -> bool {
        self.watcher_done
    }

    /// Boss rooms sit beyond fixed coordinates.
    pub fn update_boss(&mut self, x: f64, z: f64) {
        self.in_boss = match self.floor_number() {
            1 => x > -71.0 && z > -39.0,
            2..=4 => x > -39.0 && z > -39.0,
            5 | 6 => x > -39.0 && z > -7.0,
            7 => x > -7.0 && z > -7.0,
            _ => false,
        };
    }

    pub fn floor_number(&self) -> u32 {
        self.floor.get(1..).and_then(|n| n.parse().ok()).unwrap_or(0)
    }

    fn required_secrets(&self) -> f64 {
        match self.floor.as_str() {
            "E" | "F1" => 0.3,
            "F2" => 0.4,
            "F3" => 0.5,
            "F4" => 0.6,
            "F5" => 0.7,
            "F6" => 0.85,
            _ => 1.0,
        }
    }

    pub fn total_secrets(&self) -> u64 {
        if self.secrets == 0 || self.secrets_percent <= 0.0 {
            return 0;
        }
        (100.0 / self.secrets_percent * self.secrets as f64).round() as u64
    }

    fn bonus(&self) -> u64 {
        self.crypts.min(5)
            + u64::from(self.mimic) * 2
            + u64::from(self.prince)
            + self.bats.len() as u64
            + u64::from(self.paul) * 10
    }

    fn death_penalty(&self) -> u64 {
        (self.deaths * 2).saturating_sub(1)
    }

    /// Secrets still needed for a 300 run.
    pub fn needed_secrets(&self) -> u64 {
        let points = (40 + self.death_penalty()).saturating_sub(self.bonus());
        // Whole numbers: in floats 100 * (22 / 40) rounds up to 56.
        let percent = (self.required_secrets() * 100.0).round() as u64;
        self.total_secrets().saturating_mul(percent).saturating_mul(points).div_ceil(4000)
    }

    /// Odin's score estimate, floor by floor of each part.
    pub fn score(&self) -> u64 {
        let completed = self.completed_rooms + u64::from(!self.blood_done) + u64::from(!self.in_boss);
        let total = if self.completed_rooms == 0 || self.cleared_percent == 0 {
            36
        } else {
            (self.completed_rooms as f64 / (self.cleared_percent as f64 * 0.01) + 0.4) as u64
        };
        let rooms = |worth: f64| (completed as f64 / total.max(1) as f64 * worth).clamp(0.0, worth) as u64;
        let secrets = match self.total_secrets() {
            0 => 0,
            n => ((self.secrets as f64 / (n as f64 * self.required_secrets()) * 40.0) as u64).min(40),
        };
        let solved = self.puzzles.iter().filter(|p| p.mark == '✔').count() as u64;
        let penalty = self.puzzle_count.saturating_sub(solved) * 10 + self.death_penalty();
        let skill = (20 + rooms(80.0)).saturating_sub(penalty).clamp(20, 100);
        secrets + rooms(60.0) + skill + self.bonus() + 100
    }

    /// The score alert to show now, if a new mark was reached.
    pub fn score_alert(&mut self) -> Option<u64> {
        let score = self.score();
        let mark = [300, 270].into_iter().find(|m| score >= *m)?;
        (mark > self.announced).then(|| {
            self.announced = mark;
            mark
        })
    }
}

fn blaze(name: &str) -> bool {
    matches!(name, "Higher Or Lower" | "Blaze")
}

/// `Quiz: [✦]` or `Water Board: [✔] (name)`.
fn puzzle(line: &str) -> Option<Puzzle> {
    let (name, rest) = line.split_once(": [")?;
    if name != "???" && !PUZZLES.contains(&name) {
        return None;
    }
    let mark = rest.chars().next().filter(|c| matches!(c, '✖' | '✔' | '✦'))?;
    let by = rest.split_once('(').and_then(|(_, r)| r.strip_suffix(')')).unwrap_or_default();
    Some(Puzzle { name: name.into(), mark, by: by.into() })
}

/// `[345] [VIP] Name ⚛ (Mage XXIV)`, `(DEAD)` or `(EMPTY)`.
fn teammate(line: &str) -> Option<Teammate> {
    let (level, rest) = line.strip_prefix('[')?.split_once("] ")?;
    level.parse::<u32>().ok()?;
    let (names, class) = rest.strip_suffix(')')?.rsplit_once('(')?;
    let name = names.split_whitespace().find(|w| !w.starts_with('['))?;
    let (class, level) = class.split_once(' ').unwrap_or((class, ""));
    let known = ["Archer", "Berserk", "Healer", "Mage", "Tank", "DEAD"];
    known.contains(&class).then(|| Teammate {
        name: name.into(),
        class: class.into(),
        level: level.into(),
        dead: class == "DEAD",
    })
}

pub fn roman(numeral: &str) -> u32 {
    let mut total = 0i32;
    let mut after = 0;
    for c in numeral.chars().rev() {
        let value = match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            _ => 0,
        };
        total += if value < after { -value } else { value };
        after = value;
    }
    total.max(0) as u32
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_finished_puzzle_says_who() {
        let p = super::puzzle("Water Board: [✔] (Alex_1)").unwrap();
        assert_eq!((p.mark, p.by.as_str()), ('✔', "Alex_1"));
        assert_eq!(super::puzzle("Quiz: [✦]").unwrap().by, "");
    }

    use super::*;

    #[test]
    fn reads_tab_sidebar_and_footer() {
        let mut d = Dungeon { floor: "F7".into(), ..Default::default() };
        for line in [
            " Secrets Found: 10", " Secrets Found: 25.0%", " Crypts: 5", "Puzzles: (2)",
            " ???: [✦]", " Water Board: [✔] (Alex)", "[345] [MVP] Alex ⚛ (Mage XXIV)",
            "[12] Sam (DEAD)",
        ] {
            d.tab_line(line);
        }
        d.footer("Buffs\nBlessing of Power XIX\nBlessing of Time V");
        assert_eq!((d.secrets, d.total_secrets(), d.crypts, d.puzzle_count), (10, 40, 5, 2));
        assert_eq!(d.puzzles.len(), 1);
        assert_eq!((d.team[0].name.as_str(), d.team[0].class.as_str()), ("Alex", "Mage"));
        assert!(d.team[1].dead);
        assert_eq!(d.blessing_lines().collect::<Vec<_>>(), [("Power", 19), ("Time", 5)]);
    }

    #[test]
    fn each_bat_killer_counts_once() {
        let count = |lines: &[&str]| {
            let mut d = Dungeon::default();
            for line in lines {
                d.chat(line, "Me");
            }
            d.bats.len()
        };
        let own = "A Bat has been slain. +1 Bonus Score";
        assert_eq!(count(&[own, "Party > [MVP+] Me: Bat Dead!"]), 1);
        assert_eq!(count(&["Party > Alex: bat killed", "Party > Sam: bat slain!"]), 2);
        assert_eq!(count(&["Party > Alex: bat killed!", "Party > [VIP] Alex ⚒: bat dead"]), 1);
        assert_eq!(count(&["Guild > Alex: bat dead", "[VIP] Alex: bat dead"]), 0);
        let mut d = Dungeon::default();
        d.chat("Party > [MVP] Alex ቾ: Prince Slain", "Me");
        assert!(d.prince);
    }

    #[test]
    fn full_clear_reaches_300() {
        let mut d = Dungeon {
            floor: "F7".into(),
            in_boss: true,
            secrets: 40,
            secrets_percent: 100.0,
            completed_rooms: 35,
            cleared_percent: 97,
            crypts: 5,
            ..Default::default()
        };
        d.chat(WATCHER_DONE, "Me");
        d.sidebar_line("Cleared: 100% (300)");
        d.completed_rooms = 36;
        assert_eq!(d.score(), 305);
        assert_eq!(d.score_alert(), Some(300));
        assert_eq!(d.score_alert(), None);
    }

    #[test]
    fn needed_secrets_matches_odin() {
        let mut d = Dungeon { floor: "F7".into(), secrets: 10, secrets_percent: 10.0, ..Default::default() };
        assert_eq!((d.total_secrets(), d.needed_secrets()), (100, 100));
        // 18 bonus points leave 22 of 40: exactly 55.
        (d.crypts, d.mimic, d.prince, d.paul) = (5, true, true, true);
        assert_eq!(d.needed_secrets(), 55);
        d.floor = "F6".into();
        assert_eq!(d.needed_secrets(), 47);
        d.bats = (0..30).map(|i| i.to_string()).collect();
        assert_eq!(d.needed_secrets(), 0);
    }

    #[test]
    fn party_blaze_done_solves_the_listed_blaze() {
        let mark = |d: &Dungeon| d.puzzles.iter().map(|p| p.mark).collect::<String>();
        for said in ["blaze done", "Blaze done!", "blaze puzzle solved!"] {
            let line = format!("Party > [VIP] Alex: {said}");
            let mut d = Dungeon::default();
            d.chat(&line, "Me");
            assert!(d.puzzles.is_empty());
            d.tab_line(" Higher Or Lower: [✦]");
            assert_eq!(mark(&d), "✦");
            d.chat(&line, "Me");
            assert_eq!(mark(&d), "✔", "{said}");
            // The tab list is read again and again before it changes.
            d.tab_line(" Higher Or Lower: [✦]");
            assert_eq!(mark(&d), "✔");
            d.tab_line(" Higher Or Lower: [✖] (Sam)");
            assert_eq!(mark(&d), "✖");
            d.chat(&line, "Me");
            assert_eq!(mark(&d), "✖");
        }
        let mut d = Dungeon::default();
        d.puzzles.push(Puzzle { name: "Blaze".into(), mark: '✦', by: String::new() });
        d.chat("Party > Alex: blaze done", "Me");
        assert_eq!(mark(&d), "✔");
    }
}
