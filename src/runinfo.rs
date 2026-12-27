//! Run details from chat: the warp cooldown, the party finder join alert and
//! the end-of-run stats. Parsing is pure and tested. Nothing here sends chat;
//! the caller only prints the lines returned.
use std::time::{Duration, Instant};

/// Warp cooldown after a party member enters a dungeon (Odin's DungeonQueue).
const WARP: Duration = Duration::from_secs(30);
/// Quiet time after the last results line before the summary prints.
const QUIET: Duration = Duration::from_secs(3);

/// `\w` in Java regex: ASCII letters, digits and underscore.
fn word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// `[\d,.]+`
fn grouped(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.')
}

/// The text before a trailing "(NEW RECORD!)", and whether it was there.
fn split_record(s: &str) -> (&str, bool) {
    let s = s.trim_end();
    match s.strip_suffix("(NEW RECORD!)") {
        Some(rest) => (rest.trim_end(), true),
        None => (s, false),
    }
}

fn tagged(text: &str, record: bool) -> String {
    if record { format!("{text} (NEW RECORD!)") } else { text.to_string() }
}

fn dashes(s: &str) -> bool {
    s.chars().all(|c| c == '-')
}

/// "[rank] name entered [MM ]type Catacombs, Floor X!"
fn enter_line(line: &str) -> bool {
    let Some(body) = line.strip_prefix('[') else { return false };
    let Some((rank, rest)) = body.split_once(']') else { return false };
    if rank.is_empty() {
        return false;
    }
    let Some(rest) = rest.strip_prefix(' ') else { return false };
    let Some((name, rest)) = rest.split_once(" entered ") else { return false };
    let Some((kind, floor)) = rest.split_once(" Catacombs, Floor ") else { return false };
    let kind = kind.strip_prefix("MM ").unwrap_or(kind);
    let Some(floor) = floor.strip_suffix('!') else { return false };
    word(name) && word(kind) && word(floor)
}

/// Odin's `enterRegex`: dashes, the entry line, then dashes (the dash lines may
/// be empty). The entry line on its own counts too, in case the game delivers it
/// so. Player chat cannot match: its ":" is no name character.
pub fn is_warp(message: &str) -> bool {
    let lines: Vec<&str> = message.split('\n').collect();
    let (top, line, bottom) = match lines.as_slice() {
        [a] => ("", *a, ""),
        [a, b, c] => (*a, *b, *c),
        _ => return false,
    };
    dashes(top) && dashes(bottom) && enter_line(line)
}

/// The warp cooldown. It is not tied to a server, so it survives a server change.
#[derive(Debug, Default)]
pub struct Warp {
    started: Option<Instant>,
}

impl Warp {
    pub fn chat(&mut self, message: &str, now: Instant) {
        if is_warp(message) {
            self.started = Some(now);
        }
    }

    /// Whole seconds left, or None once it has run out.
    pub fn left(&self, now: Instant) -> Option<u32> {
        let left = WARP.checked_sub(now.saturating_duration_since(self.started?))?;
        let secs = left.as_secs_f32().round() as u32;
        (secs > 0).then_some(secs)
    }
}

/// Drops an optional "[rank]" of 1 to 7 characters and one space after it or
/// before the name, as Odin's party finder regex does.
fn strip_rank(s: &str) -> &str {
    let rest = match s.strip_prefix('[').and_then(|b| b.split_once(']')) {
        Some((rank, rest)) if (1..=7).contains(&rank.chars().count()) => rest,
        _ => s,
    };
    rest.strip_prefix(' ').unwrap_or(rest)
}

/// "Party Finder > [rank] name joined the dungeon group! (Class Level n)" as
/// the name and "Class n". The caller ignores the player's own name.
pub fn party_join(message: &str) -> Option<(&str, String)> {
    let rest = strip_rank(message.strip_prefix("Party Finder > ")?);
    let (name, tail) = rest.split_once(" joined the dungeon group! (")?;
    let info = tail.strip_suffix(')')?;
    if !(1..=16).contains(&name.chars().count()) {
        return None;
    }
    let info = match info.rsplit_once(" Level ") {
        Some((class, level)) => format!("{class} {level}"),
        None => info.to_string(),
    };
    Some((name, info))
}

/// One line of the end-of-run report. Text keeps its "(NEW RECORD!)" flag.
#[derive(Debug, PartialEq)]
pub enum Stat {
    /// "300 (S+)"
    Score(String),
    /// "+1,234 Cata EXP"
    Exp(String),
    /// "+123 Bits"
    Bits(String),
    Damage(String),
    Heal(String),
    Kills(String),
    /// Only with /showextrastats: the player's own count.
    Deaths(String),
    Secrets(String),
}

fn team_score(line: &str) -> Option<Stat> {
    let (body, record) = split_record(line.strip_prefix("Team Score: ")?);
    let (points, letter) = body.split_once(' ')?;
    let letter = letter.strip_prefix('(')?.strip_suffix(')')?;
    if !digits(points) || !(1..=2).contains(&letter.chars().count()) {
        return None;
    }
    Some(Stat::Score(tagged(&format!("{points} ({letter})"), record)))
}

fn exp(line: &str) -> Option<Stat> {
    let (head, tail) = line.split_once(" Experience")?;
    let tail = tail.trim();
    if !(tail.is_empty() || (tail.starts_with('(') && tail.ends_with(')'))) {
        return None;
    }
    let body = head.strip_prefix('+')?;
    let end = body.find(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.'))?;
    let (num, after) = body.split_at(end);
    let kind = after.strip_prefix(' ').unwrap_or(after);
    if !grouped(num) || !word(kind) {
        return None;
    }
    let kind = if kind == "Catacombs" { "Cata" } else { kind };
    Some(Stat::Exp(tagged(&format!("+{num} {kind} EXP"), tail.contains("NEW RECORD!"))))
}

fn bits(line: &str) -> Option<Stat> {
    let num = line.strip_prefix('+')?.strip_suffix(" Bits")?;
    digits(num).then(|| Stat::Bits(format!("+{num} Bits")))
}

/// "Total Damage as Class: 1,234 (NEW RECORD!)"
fn damage(line: &str) -> Option<Stat> {
    let (body, record) = split_record(line.strip_prefix("Total Damage as ")?);
    let (_, value) = body.rsplit_once(": ")?;
    grouped(value).then(|| Stat::Damage(tagged(value, record)))
}

fn heal(line: &str) -> Option<Stat> {
    let (value, record) = split_record(line.strip_prefix("Ally Healing: ")?);
    grouped(value).then(|| Stat::Heal(tagged(value, record)))
}

fn kills(line: &str) -> Option<Stat> {
    let (value, record) = split_record(line.strip_prefix("Enemies Killed: ")?);
    digits(value).then(|| Stat::Kills(tagged(value, record)))
}

fn deaths(line: &str) -> Option<Stat> {
    let value = line.strip_prefix("Deaths: ")?;
    digits(value).then(|| Stat::Deaths(value.to_string()))
}

fn secrets(line: &str) -> Option<Stat> {
    let value = line.strip_prefix("Secrets Found: ")?;
    digits(value).then(|| Stat::Secrets(value.to_string()))
}

/// The end-of-run stat on one chat line, if it is one.
pub fn stat(line: &str) -> Option<Stat> {
    let line = line.trim();
    team_score(line)
        .or_else(|| exp(line))
        .or_else(|| bits(line))
        .or_else(|| damage(line))
        .or_else(|| heal(line))
        .or_else(|| kills(line))
        .or_else(|| deaths(line))
        .or_else(|| secrets(line))
}

/// The report collected for the run, printed once as a short summary.
#[derive(Debug, Default)]
pub struct Extra {
    stats: Vec<Stat>,
    /// When the last results line came.
    last: Option<Instant>,
}

impl Extra {
    /// A chat line. Returns the summary when it is ready now: the
    /// "Secrets Found" line ends the extra stats block.
    pub fn chat(&mut self, message: &str, now: Instant) -> Vec<String> {
        let Some(stat) = stat(message) else { return Vec::new() };
        let ends = matches!(stat, Stat::Secrets(_));
        self.stats.push(stat);
        self.last = Some(now);
        if ends { self.take() } else { Vec::new() }
    }

    /// Without the extra stats there is no closing line, so print after a quiet spell.
    pub fn tick(&mut self, now: Instant) -> Vec<String> {
        match self.last {
            Some(last) if now.saturating_duration_since(last) >= QUIET => {
                // Results always have a score; a lone Bits or EXP line mid-run does not.
                let results = self.stats.iter().any(|s| matches!(s, Stat::Score(_)));
                let lines = self.take();
                if results { lines } else { Vec::new() }
            }
            _ => Vec::new(),
        }
    }

    fn take(&mut self) -> Vec<String> {
        let lines = summary(&self.stats);
        *self = Self::default();
        lines
    }
}

/// Up to three lines: score and bits, class exp, then combat and the player's
/// own deaths and secrets. The "Defeated" line is printed elsewhere.
fn summary(stats: &[Stat]) -> Vec<String> {
    let mut score = None;
    let mut bits = None;
    let mut exp = Vec::new();
    let mut combat = Vec::new();
    for stat in stats {
        match stat {
            Stat::Score(s) => score = Some(format!("Score {s}")),
            Stat::Bits(s) => bits = Some(s.clone()),
            Stat::Exp(s) => exp.push(s.clone()),
            Stat::Damage(s) => combat.push(format!("Damage {s}")),
            Stat::Heal(s) => combat.push(format!("Heal {s}")),
            Stat::Kills(s) => combat.push(format!("Kills {s}")),
            Stat::Deaths(s) => combat.push(format!("Your deaths {s}")),
            Stat::Secrets(s) => combat.push(format!("Your secrets {s}")),
        }
    }
    let top: Vec<String> = score.into_iter().chain(bits).collect();
    [top, exp, combat].into_iter().filter(|l| !l.is_empty()).map(|l| l.join("  ")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WARP_MSG: &str = "-----------------------------------------------------\n\
[MVP+] Steve entered MM Catacombs, Floor VII!\n\
-----------------------------------------------------";

    #[test]
    fn warp_message_needs_all_three_lines() {
        assert!(is_warp(WARP_MSG));
        assert!(is_warp("\n[VIP] Alex entered The Catacombs, Floor I!\n"));
        assert!(is_warp("-\n[Y] Alex entered The Catacombs, Floor X!\n-"));
        assert!(is_warp("[VIP] Alex entered The Catacombs, Floor I!"));
        assert!(!is_warp("Alex: [VIP] Bob entered The Catacombs, Floor I!"));
        assert!(!is_warp("[VIP] Alex: entered The Catacombs, Floor I!"));
        assert!(!is_warp("[VIP] Alex: Bob entered The Catacombs, Floor I!"));
        assert!(!is_warp("Party > [VIP] Alex: [MVP] Bob entered The Catacombs, Floor I!"));
        assert!(!is_warp("-\n[VIP] Alex entered The Catacombs, Floor I!\n-\nmore"));
        assert!(!is_warp("-\n[VIP] Alex entered The Catacombs, Floor I\n-"));
        assert!(!is_warp("-\n[VIP] Alex entered Catacombs, Floor I!\n-"));
        assert!(!is_warp("-\nAlex entered The Catacombs, Floor I!\n-"));
        assert!(!is_warp("-\n[] Alex entered The Catacombs, Floor I!\n-"));
        assert!(!is_warp("x\n[VIP] Alex entered The Catacombs, Floor I!\n-"));
        assert!(!is_warp("-\n[VIP] Alex entered The Catacombs, Floor I! \n-"));
    }

    #[test]
    fn warp_counts_down_and_hides_at_zero() {
        let t0 = Instant::now();
        let mut warp = Warp::default();
        assert_eq!(warp.left(t0), None);
        warp.chat(WARP_MSG, t0);
        assert_eq!(warp.left(t0), Some(30));
        assert_eq!(warp.left(t0 + Duration::from_secs(12)), Some(18));
        assert_eq!(warp.left(t0 + Duration::from_millis(29_400)), Some(1));
        assert_eq!(warp.left(t0 + Duration::from_millis(29_600)), None);
        assert_eq!(warp.left(t0 + Duration::from_secs(31)), None);
    }

    #[test]
    fn party_join_gives_name_and_class() {
        assert_eq!(
            party_join("Party Finder > Steve joined the dungeon group! (Mage Level 30)"),
            Some(("Steve", "Mage 30".to_string()))
        );
        assert_eq!(
            party_join("Party Finder > [MVP+] Alex joined the dungeon group! (Berserk Level 12)"),
            Some(("Alex", "Berserk 12".to_string()))
        );
        assert_eq!(party_join("Party Finder > Steve joined the dungeon group! ()"), Some(("Steve", String::new())));
        assert_eq!(party_join("Party Finder > Steve left the dungeon group!"), None);
        assert_eq!(party_join("Steve: Party Finder > Steve joined the dungeon group! (Mage Level 30)"), None);
        assert_eq!(party_join("Party Finder > Abcdefghijklmnopq joined the dungeon group! (Mage Level 30)"), None);
        assert_eq!(party_join("Party Finder >  joined the dungeon group! (Mage Level 30)"), None);
    }

    #[test]
    fn results_lines_keep_their_record_flags() {
        assert_eq!(stat("Team Score: 300 (S+)"), Some(Stat::Score("300 (S+)".into())));
        assert_eq!(
            stat("  Team Score: 270 (S) (NEW RECORD!)  "),
            Some(Stat::Score("270 (S) (NEW RECORD!)".into()))
        );
        assert_eq!(stat("+1,234 Catacombs Experience"), Some(Stat::Exp("+1,234 Cata EXP".into())));
        assert_eq!(
            stat("+567 Mage Experience (NEW RECORD!)"),
            Some(Stat::Exp("+567 Mage EXP (NEW RECORD!)".into()))
        );
        assert_eq!(stat("+500 Mage Experience (Class Milestone)"), Some(Stat::Exp("+500 Mage EXP".into())));
        assert_eq!(stat("+123 Bits"), Some(Stat::Bits("+123 Bits".into())));
        assert_eq!(
            stat("Total Damage as Mage: 1,234,567 (NEW RECORD!)"),
            Some(Stat::Damage("1,234,567 (NEW RECORD!)".into()))
        );
        assert_eq!(stat("Ally Healing: 2,345"), Some(Stat::Heal("2,345".into())));
        assert_eq!(stat("Enemies Killed: 120 (NEW RECORD!)"), Some(Stat::Kills("120 (NEW RECORD!)".into())));
        assert_eq!(stat("Deaths: 2"), Some(Stat::Deaths("2".into())));
        assert_eq!(stat("Secrets Found: 45"), Some(Stat::Secrets("45".into())));
    }

    #[test]
    fn other_lines_are_not_stats() {
        assert_eq!(stat("Deaths: 2 (NEW RECORD!)"), None);
        assert_eq!(stat("+12 Bits (x)"), None);
        assert_eq!(stat("+1,234 Catacombs Experience extra words"), None);
        assert_eq!(stat("Team Score: 300 (SSS+)"), None);
        assert_eq!(stat("Total Damage as Mage: lots"), None);
        assert_eq!(stat("Secrets Found: 45%"), None);
        assert_eq!(stat("☠ Defeated Bonzo in 3m 1s"), None);
        assert_eq!(stat("Steve: Deaths: 2"), None);
    }

    #[test]
    fn run_without_extra_stats_prints_once_after_quiet() {
        let t0 = Instant::now();
        let mut extra = Extra::default();
        assert!(extra.chat("Team Score: 300 (S+) (NEW RECORD!)", t0).is_empty());
        assert!(extra.chat("+1,234 Catacombs Experience", t0).is_empty());
        assert!(extra.chat("+123 Bits", t0).is_empty());
        assert!(extra.tick(t0 + Duration::from_secs(2)).is_empty());
        assert_eq!(
            extra.tick(t0 + Duration::from_secs(3)),
            vec!["Score 300 (S+) (NEW RECORD!)  +123 Bits".to_string(), "+1,234 Cata EXP".to_string()]
        );
        assert!(extra.tick(t0 + Duration::from_secs(10)).is_empty());
    }

    #[test]
    fn extra_stats_print_when_secrets_arrive() {
        let t0 = Instant::now();
        let mut extra = Extra::default();
        extra.chat("Team Score: 260 (A)", t0);
        extra.chat("+900 Mage Experience", t0);
        extra.chat("+200 Bits", t0);
        extra.chat("Total Damage as Mage: 9,000,000", t0);
        extra.chat("Ally Healing: 1,500 (NEW RECORD!)", t0);
        extra.chat("Enemies Killed: 80", t0);
        extra.chat("Deaths: 1", t0);
        let lines = extra.chat("Secrets Found: 40", t0);
        assert_eq!(
            lines,
            vec![
                "Score 260 (A)  +200 Bits".to_string(),
                "+900 Mage EXP".to_string(),
                "Damage 9,000,000  Heal 1,500 (NEW RECORD!)  Kills 80  Your deaths 1  Your secrets 40".to_string(),
            ]
        );
        // Printed once: nothing is left for the quiet timer.
        assert!(extra.tick(t0 + Duration::from_secs(10)).is_empty());
    }

    #[test]
    fn stray_reward_lines_mid_run_are_dropped() {
        let t0 = Instant::now();
        let mut extra = Extra::default();
        extra.chat("+123 Bits", t0);
        assert!(extra.tick(t0 + Duration::from_secs(3)).is_empty());
        assert_eq!(extra.chat("Secrets Found: 3", t0), vec!["Your secrets 3".to_string()]);
    }

    #[test]
    fn secrets_alone_still_print() {
        let t0 = Instant::now();
        let mut extra = Extra::default();
        assert_eq!(extra.chat("Secrets Found: 3", t0), vec!["Your secrets 3".to_string()]);
    }
}
