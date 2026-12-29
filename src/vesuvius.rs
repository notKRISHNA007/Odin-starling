//! Port of Odin's `Vesuvius` (Kuudra reward chests) and `KuudraTracker`.
//! Prices are `profit.rs`'s. Display only: nothing is clicked or blocked.
use crate::croesus::{self, Status};
use crate::profit::{Chest, Prices, coins, id, roman, shard};
use crate::splits;
use crate::ui::{ACCENT, GRAY, Line, WHITE};
use std::collections::BTreeMap;
use std::time::Instant;

/// Name, coins, material count; in tier order.
const KEYS: [(&str, u32, u32); 5] = [
    ("Kuudra Key", 155_200, 2),
    ("Hot Kuudra Key", 310_400, 4),
    ("Burning Kuudra Key", 582_000, 16),
    ("Fiery Kuudra Key", 1_164_000, 40),
    ("Infernal Kuudra Key", 2_328_000, 80),
];
const BOOKS: [(&str, &str); 4] = [
    ("Vivacious Vitality", "FEROCIOUS_MANA"),
    ("Hardened Vitality", "HARDENED_MANA"),
    ("Strong Vitality", "STRONG_MANA"),
    ("Vampiric Vitality", "MANA_VAMPIRE"),
];
/// Most items listed in the tracker box: it is on a phone screen.
const LISTED: usize = 6;

/// The "Vesuvius" list of past runs.
pub fn is_list(title: &str) -> bool {
    croesus::is_paged(title, "Vesuvius")
}

/// The reward chest slots of a screen: one chest, or the preview's two.
pub fn chest_slots(title: &str) -> Option<&'static [usize]> {
    match title {
        "Free Chest" | "Paid Chest" => Some(&[31]),
        t if t.starts_with("Kuudra - ") => Some(&[13, 14]),
        _ => None,
    }
}

/// The mark of a run in the list.
pub fn status(name: &str, lore: &[String]) -> Option<Status> {
    (name == "Kuudra's Hollow").then(|| croesus::lore_status(lore))
}

/// The tier (0 to 4) of a key's lore line.
fn tier(line: &str) -> Option<usize> {
    KEYS.iter().position(|k| k.0 == line)
}

/// Odin's key cost: coins, the cheaper material and two nether stars.
pub fn key_cost(prices: &Prices, tier: usize) -> Option<f64> {
    let (_, coins, count) = KEYS[tier];
    let price = |key: &str| prices.get(key).copied();
    let material = match (price("ENCHANTED_RED_SAND"), price("ENCHANTED_MYCELIUM")) {
        (Some(a), Some(b)) => a.min(b),
        (a, b) => a.or(b)?,
    };
    Some(f64::from(coins) + material * f64::from(count) + price("CORRUPTED_NETHER_STAR")? * 2.0)
}

/// "Kuudra Teeth x4" to ("Kuudra Teeth", 4).
pub fn loot(line: &str) -> (&str, u64) {
    line.rsplit_once(" x")
        .and_then(|(name, count)| Some((name, count.parse().ok()?)))
        .unwrap_or((line, 1))
}

/// What `count` of a reward are worth, or `None` when it has no price.
pub fn value(prices: &Prices, name: &str, count: u64) -> Option<f64> {
    let price = |key: &str| prices.get(key).copied();
    let name = name.replace('✪', "");
    let name = name.trim();
    let one = if let Some(rest) = name.strip_prefix("Enchanted Book ") {
        let (name, level) = rest.trim_start_matches('(').trim_end_matches(')').rsplit_once(' ')?;
        let book = match BOOKS.iter().find(|b| b.0 == name) {
            Some(b) => b.1.to_string(),
            None if matches!(name, "Fatal Tempo" | "Inferno") => format!("ULTIMATE_{}", id(name)),
            None => id(name),
        };
        price(&format!("ENCHANTED_BOOK-{book}-{}", roman(level)?))
    } else if let Some(kind) = name.strip_suffix(" Essence") {
        price(&format!("ESSENCE_{}", id(kind)))
    } else if let Some(kind) = name.strip_suffix(" Shard") {
        price(&shard(kind))
    } else {
        match name {
            "Hellstorm Wand" => price("HELLSTORM_STAFF"),
            "Aurora Staff" => price("RUNIC_STAFF"),
            _ => price(&id(name)),
        }
    };
    Some(one? * count as f64)
}

/// The item lines of a reward chest and its key's tier.
fn contents(lore: &[String]) -> (Vec<&str>, Option<usize>, bool) {
    let (mut items, mut key, mut odd) = (Vec::new(), None, false);
    for line in lore.iter().map(|l| l.trim()) {
        if line.contains("Kuudra Key") {
            key = tier(line);
            odd |= key.is_none();
        } else if !matches!(
            line,
            "" | "Contents" | "Cost" | "Click to open!" | "FREE" | "Already opened!" | "Can't open another chest!" | "Paid Chest"
        ) {
            items.push(line);
        }
    }
    (items, key, odd)
}

/// A reward chest's profit after its key.
pub fn chest(prices: &Prices, name: &str, lore: &[String]) -> Option<Chest> {
    let (items, key, odd) = contents(lore);
    if items.is_empty() {
        return None;
    }
    let cost = match key {
        Some(tier) => key_cost(prices, tier),
        None => (!odd).then_some(0.0),
    };
    let (mut profit, mut unknown) = (-cost.unwrap_or(0.0), Vec::new());
    if cost.is_none() {
        unknown.push("key".to_string());
    }
    for line in items {
        let (item, count) = loot(line);
        match value(prices, item, count) {
            Some(v) => profit += v,
            None => unknown.push(line.to_string()),
        }
    }
    Some(Chest { name: name.into(), profit, unknown, cost_unknown: cost.is_none() })
}

/// One claimed chest, kept to undo it if the server refuses.
#[derive(Debug)]
struct Claim {
    items: Vec<(String, u64)>,
    key: Option<usize>,
    paid: bool,
    at: Instant,
}

/// The reward chest on screen.
pub struct Open {
    pub paid: bool,
    pub lore: Vec<String>,
    pub seen: Instant,
    pub claimed: bool,
}

#[derive(Default)]
pub struct Tracker {
    items: BTreeMap<String, u64>,
    keys: [u64; 5],
    free: u64,
    paid: u64,
    runs: u64,
    /// Seconds of all counted runs, and of the last one.
    seconds: f64,
    last_run: f64,
    pub open: Option<Open>,
    last: Option<Claim>,
    /// The HUD box's lines, rebuilt after a change.
    pub shown: Vec<Line>,
    pub stale: bool,
    pub dirty: bool,
}

impl Tracker {
    fn changed(&mut self) {
        self.stale = true;
        self.dirty = true;
    }

    /// The open chest was claimed. Counts it once.
    pub fn claim(&mut self, now: Instant) {
        let Some(open) = self.open.as_mut().filter(|o| !o.claimed) else { return };
        if open.lore.iter().any(|l| matches!(l.trim(), "Already opened!" | "Can't open another chest!")) {
            return;
        }
        let (lines, key, _) = contents(&open.lore);
        if lines.is_empty() {
            return;
        }
        open.claimed = true;
        let claim = Claim {
            items: lines.into_iter().map(loot).map(|(n, c)| (n.to_string(), c)).collect(),
            key,
            paid: open.paid,
            at: now,
        };
        for (name, count) in &claim.items {
            *self.items.entry(name.clone()).or_default() += count;
        }
        if let Some(tier) = claim.key {
            self.keys[tier] += 1;
        }
        *(if claim.paid { &mut self.paid } else { &mut self.free }) += 1;
        self.last = Some(claim);
        self.changed();
    }

    /// Takes the last claim back when the server says it did not happen.
    pub fn chat(&mut self, message: &str, now: Instant) {
        if !matches!(message, "You cannot afford this!" | "Whoa! Slow down there!") {
            return;
        }
        let Some(claim) = self.last.take_if(|c| now.duration_since(c.at).as_secs() < 3) else { return };
        for (name, count) in claim.items {
            let left = self.items.entry(name.clone()).or_default();
            *left = left.saturating_sub(count);
            if *left == 0 {
                self.items.remove(&name);
            }
        }
        if let Some(tier) = claim.key {
            self.keys[tier] = self.keys[tier].saturating_sub(1);
        }
        let chests = if claim.paid { &mut self.paid } else { &mut self.free };
        *chests = chests.saturating_sub(1);
        if let Some(open) = &mut self.open {
            open.claimed = false;
        }
        self.changed();
    }

    /// A finished run and how long it took, when its start was seen.
    pub fn run(&mut self, seconds: Option<f32>) {
        let Some(seconds) = seconds else { return };
        self.runs += 1;
        self.seconds += f64::from(seconds);
        self.last_run = f64::from(seconds);
        self.changed();
    }

    pub fn reset(&mut self) {
        *self = Self { stale: true, dirty: true, ..Default::default() };
    }

    pub fn rebuild(&mut self, prices: &Prices) {
        self.stale = false;
        let row = |label: String, color, value: String| vec![(label, color), (value, WHITE)];
        let mut valued: Vec<(&String, u64, Option<f64>)> =
            self.items.iter().map(|(n, &c)| (n, c, value(prices, n, c))).collect();
        valued.sort_by(|a, b| b.2.unwrap_or(-1.0).total_cmp(&a.2.unwrap_or(-1.0)));
        let total: f64 = valued.iter().filter_map(|v| v.2).sum();
        let unknown = valued.iter().any(|v| v.2.is_none());
        let costs: Vec<Option<f64>> = self
            .keys
            .iter()
            .enumerate()
            .map(|(tier, &n)| if n == 0 { Some(0.0) } else { Some(key_cost(prices, tier)? * n as f64) })
            .collect();
        let cost: f64 = costs.iter().flatten().sum();
        let mark = if unknown || costs.contains(&None) { " ?" } else { "" };
        let mut out = vec![vec![("Kuudra tracker".to_string(), ACCENT)]];
        if self.runs > 0 {
            let average = (self.seconds / self.runs as f64) as f32;
            out.push(row(format!("Runs {}  ", self.runs), GRAY, format!("avg {}", splits::time(average))));
            out.push(row("Last run ".into(), GRAY, splits::time(self.last_run as f32)));
        }
        for &(name, count, worth) in valued.iter().take(LISTED) {
            let worth = worth.map_or("?".into(), coins);
            // "Enchanted Book (...)" would make the box twice as wide.
            let book = name.strip_prefix("Enchanted Book (").and_then(|n| n.strip_suffix(')'));
            out.push(row(format!("{} x{count} ", book.unwrap_or(name)), GRAY, worth));
        }
        out.push(row("Key costs ".into(), crate::draw::RED, coins(cost)));
        out.push(row("Profit ".into(), crate::draw::GREEN, format!("{}{mark}", coins(total - cost))));
        let chests = self.free + self.paid;
        out.push(row(format!("Chests {} free, {} paid ", self.free, self.paid), crate::draw::WHITE, String::new()));
        if chests > 0 {
            out.push(row("Per chest ".into(), crate::draw::GOLD, format!("{}{mark}", coins((total - cost) / chests as f64))));
        }
        self.shown = out;
    }

    pub fn serialize(&self) -> String {
        if self.free + self.paid + self.runs == 0 {
            return String::new();
        }
        let [a, b, c, d, e] = self.keys;
        let mut out = format!(
            "ktrack\t{}\t{}\t{}\t{}\t{}\nkkeys\t{a}\t{b}\t{c}\t{d}\t{e}\n",
            self.free, self.paid, self.runs, self.seconds, self.last_run
        );
        for (name, count) in &self.items {
            out += &format!("kitem\t{count}\t{name}\n");
        }
        out
    }

    pub fn load(&mut self, data: &str) {
        self.stale = true;
        for line in data.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            match parts[..] {
                ["ktrack", free, paid, runs, seconds, last] => {
                    self.free = free.parse().unwrap_or(0);
                    self.paid = paid.parse().unwrap_or(0);
                    self.runs = runs.parse().unwrap_or(0);
                    self.seconds = seconds.parse().unwrap_or(0.0);
                    self.last_run = last.parse().unwrap_or(0.0);
                }
                ["kkeys", ref keys @ ..] => {
                    for (slot, key) in self.keys.iter_mut().zip(keys) {
                        *slot = key.parse().unwrap_or(0);
                    }
                }
                ["kitem", count, name] => {
                    if let Ok(count) = count.parse() {
                        self.items.insert(name.into(), count);
                    }
                }
                _ => {}
            }
        }
    }
}

/// A screen's chest in `slot`, for `profit`'s list. `name` is the item's.
pub fn read(title: &str, slot: usize, name: Option<String>, lore: &[String], prices: &Prices) -> Option<Chest> {
    let slots = chest_slots(title)?;
    if !slots.contains(&slot) {
        return None;
    }
    let name = match slots.len() {
        1 => title.to_string(),
        _ => name?,
    };
    chest(prices, &name, lore)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profit;
    use std::time::Duration;

    fn prices() -> Prices {
        profit::parse_prices(
            r#"{"ENCHANTED_RED_SAND":500,"ENCHANTED_MYCELIUM":400,"CORRUPTED_NETHER_STAR":1000,
                "ESSENCE_CRIMSON":2,"SHARD_KRAKEN":30,"KUUDRA_TEETH":10,"HELLSTORM_STAFF":7,
                "ENCHANTED_BOOK-FEROCIOUS_MANA-5":90,"ENCHANTED_BOOK-ULTIMATE_FATAL_TEMPO-1":80,
                "AURORA_HELMET":100}"#,
        )
        .unwrap()
    }

    fn lore(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn values_rewards_and_keys() {
        let p = prices();
        for (line, worth) in [
            ("Crimson Essence x2000", Some(4000.0)),
            ("Kraken Shard x2", Some(60.0)),
            ("Kraken Shard", Some(30.0)),
            ("Kuudra Teeth x4", Some(40.0)),
            ("Enchanted Book (Vivacious Vitality V)", Some(90.0)),
            ("Enchanted Book (Fatal Tempo I)", Some(80.0)),
            ("Hellstorm Wand", Some(7.0)),
            ("Aurora Helmet ✪✪", Some(100.0)),
            ("Something New", None),
        ] {
            let (name, count) = loot(line);
            assert_eq!(value(&p, name, count), worth, "{line}");
        }
        assert_eq!(key_cost(&p, 0), Some(155_200.0 + 800.0 + 2000.0));
        assert_eq!(key_cost(&p, 4), Some(2_328_000.0 + 32_000.0 + 2000.0));
        assert_eq!(key_cost(&Prices::new(), 0), None);
    }

    #[test]
    fn chest_profit_and_unknowns() {
        let p = prices();
        let paid = lore(&["Contents", "Crimson Essence x100", "Odd", "", "Cost", "Kuudra Key", "", "Click to open!"]);
        let c = chest(&p, "Paid Chest", &paid).unwrap();
        assert_eq!((c.profit, c.cost_unknown), (200.0 - 158_000.0, false));
        assert_eq!(c.unknown, ["Odd"]);
        let free = chest(&p, "Free Chest", &lore(&["Contents", "Kraken Shard", "", "Cost", "FREE"])).unwrap();
        assert_eq!(free.profit, 30.0);
        assert!(chest(&Prices::new(), "x", &paid).unwrap().cost_unknown);
        assert!(chest(&p, "x", &lore(&["Contents", ""])).is_none());
        assert!(read("Free Chest", 31, None, &paid, &p).is_some());
        assert!(read("Free Chest", 13, None, &paid, &p).is_none());
        assert_eq!(read("Kuudra - Infernal", 14, Some("Paid Chest".into()), &paid, &p).unwrap().name, "Paid Chest");
        assert!(is_list("(1/2) Vesuvius") && !is_list("Croesus"));
        assert_eq!(status("Kuudra's Hollow", &lore(&["No more chests to open!"])), Some(Status::Done));
        assert_eq!(status("The Catacombs", &[]), None);
    }

    fn texts(tracker: &Tracker) -> Vec<String> {
        tracker.shown.iter().map(|l| l.iter().map(|p| p.0.as_str()).collect()).collect()
    }

    #[test]
    fn tracker_books_are_short_and_per_chest_is_marked() {
        let t = Instant::now();
        let mut tracker = Tracker::default();
        let lines = ["Contents", "Enchanted Book (Vivacious Vitality V)", "Odd", "", "Cost", "FREE"];
        tracker.open = Some(Open { paid: false, lore: lore(&lines), seen: t, claimed: false });
        tracker.claim(t);
        tracker.rebuild(&prices());
        let text = texts(&tracker);
        assert!(text.contains(&"Vivacious Vitality V x1 90".to_string()), "{text:?}");
        assert!(text.contains(&"Profit 90 ?".to_string()) && text.contains(&"Per chest 90 ?".to_string()), "{text:?}");
        assert!(tracker.serialize().contains("kitem\t1\tEnchanted Book (Vivacious Vitality V)"));
    }

    #[test]
    fn tracker_box_fills_in_a_first_session() {
        let mut s = crate::State::default();
        s.save_path = Some(std::env::temp_dir().join("odin-no-such-folder").join("odin.txt"));
        s.location.island = crate::location::Island::Kuudra;
        assert_eq!(s.ui.toggle("ktracker"), Ok(true));
        assert!(s.tracker.shown.is_empty() && !s.tracker.stale);
        s.refresh_tracker();
        assert!(!s.tracker.shown.is_empty());
        // Once filled it waits for a change again.
        s.tracker.shown = vec![Vec::new()];
        s.refresh_tracker();
        assert_eq!(s.tracker.shown.len(), 1);
    }

    #[test]
    fn tracker_counts_once_undoes_and_survives_a_save() {
        let t = Instant::now();
        let mut tracker = Tracker::default();
        assert!(tracker.serialize().is_empty());
        let open = |paid, lines: &[&str]| Some(Open { paid, lore: lore(lines), seen: t, claimed: false });
        tracker.open = open(true, &["Contents", "Kraken Shard x2", "", "Cost", "Kuudra Key"]);
        tracker.claim(t);
        tracker.claim(t);
        tracker.run(Some(120.0));
        tracker.run(None);
        tracker.run(Some(60.0));
        assert_eq!((tracker.paid, tracker.keys[0], tracker.runs), (1, 1, 2));
        let mut other = Tracker::default();
        other.load(&tracker.serialize());
        assert_eq!(other.serialize(), tracker.serialize());
        other.rebuild(&prices());
        let text: Vec<String> = other.shown.iter().map(|l| l.iter().map(|p| p.0.as_str()).collect()).collect();
        assert_eq!(text[1], "Runs 2  avg 1m 30.0s");
        assert_eq!(text[3], "Kraken Shard x2 60");
        assert_eq!(text[4], "Key costs 158k");
        assert_eq!(text[5], "Profit -158k");
        tracker.chat("You cannot afford this!", t + Duration::from_secs(1));
        assert_eq!((tracker.paid, tracker.keys[0], tracker.items.len()), (0, 0, 0));
        tracker.open = open(false, &["Contents", "Kraken Shard", "Already opened!"]);
        tracker.claim(t);
        assert_eq!(tracker.free, 0);
        tracker.reset();
        assert!(tracker.serialize().is_empty());
    }
}
