//! Port of Odin's `Croesus` profit for the chest preview screen. Prices come
//! from a file the player saves; the mod does no networking. Display only.
use crate::json::{self, Json};
use crate::text::{number, raw, strip_codes};
use mod_api::{ClientHost, DrawContext, ItemStack};
use std::collections::HashMap;
use std::path::Path;
use std::time::SystemTime;

pub const FILE: &str = "odin_prices.json";
const SOURCE: &str = "https://lb.odtheking.com/averages/7day";
/// Odin reads the chests from the first 17 slots.
const SLOTS: usize = 17;
/// Unpriced items listed per chest.
const SHOWN: usize = 3;

const ULTIMATES: [&str; 10] = [
    "Soul Eater", "Combo", "Legion", "One For All", "Rend", "Bank", "Swarm", "Last Stand", "Wisdom",
    "No Pain No Gain",
];

const RENAMED: [(&str, &str); 16] = [
    ("Shiny Wither Chestplate", "WITHER_CHESTPLATE"),
    ("Shiny Wither Leggings", "WITHER_LEGGINGS"),
    ("Shiny Necron's Handle", "NECRON_HANDLE"),
    ("Necron's Handle", "NECRON_HANDLE"),
    ("Shiny Wither Helmet", "WITHER_HELMET"),
    ("Shiny Wither Boots", "WITHER_BOOTS"),
    ("Wither Shield", "WITHER_SHIELD_SCROLL"),
    ("Implosion", "IMPLOSION_SCROLL"),
    ("Shadow Warp", "SHADOW_WARP_SCROLL"),
    ("Necron Dye", "DYE_NECRON"),
    ("Livid Dye", "DYE_LIVID"),
    ("Giant's Sword", "GIANTS_SWORD"),
    ("NECROMANCERS_BROOCH", "NECROMANCER_BROOCH"),
    ("SHADOW_WARP", "SHADOW_WARP_SCROLL"),
    ("SPIRIT_STONE", "SPIRIT_DECOY"),
    ("WARPED_STONE", "AOTE_STONE"),
];

pub type Prices = HashMap<String, f64>;

/// A flat `{"ITEM_ID": number}` object; other values are skipped.
pub fn parse_prices(text: &str) -> Option<Prices> {
    let Json::Object(fields) = json::parse(text)? else { return None };
    Some(fields.into_iter().filter_map(|(k, v)| if let Json::Number(n) = v { Some((k, n)) } else { None }).collect())
}

fn roman(text: &str) -> Option<u32> {
    let (mut total, mut last) = (0i32, 0);
    for c in text.chars().rev() {
        let value = match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            _ => return text.parse().ok(),
        };
        total += if value < last { -value } else { value };
        last = value;
    }
    u32::try_from(total).ok().filter(|n| *n > 0)
}

fn id(name: &str) -> String {
    name.to_uppercase().replace(' ', "_")
}

/// What one preview lore line is worth, or `None` when it has no price.
pub fn item_value(prices: &Prices, line: &str) -> Option<f64> {
    let price = |key: &str| prices.get(key).copied();
    let line = line.trim();
    if let Some(rest) = line.strip_prefix("Enchanted Book ") {
        let rest = rest.trim_start_matches('(').trim_end_matches(')');
        let (name, level) = rest.rsplit_once(' ')?;
        let ult = if ULTIMATES.contains(&name) { "ULTIMATE_" } else { "" };
        return price(&format!("ENCHANTED_BOOK-{ult}{}-{}", id(name), roman(level)?));
    }
    if let Some((name, count)) = line.split_once(" Essence x") {
        return Some(price(&format!("ESSENCE_{}", id(name)))? * number(count)? as f64);
    }
    if let Some(name) = line.strip_suffix(" Shard").or_else(|| line.strip_suffix(" Shard x1")) {
        return price(&format!("SHARD_{}", id(name)));
    }
    if let Some((_, key)) = RENAMED.iter().find(|r| r.0 == line) {
        return price(key);
    }
    price(&id(&line.replace('\'', "").replace(" -", "")))
}

#[derive(Debug, PartialEq)]
pub struct Chest {
    pub name: String,
    /// Priced items less the cost: a floor when `unknown` is not empty.
    pub profit: f64,
    pub unknown: Vec<String>,
}

/// A chest from its preview item's name and lore, codes stripped.
pub fn chest(prices: &Prices, name: &str, lore: &[String]) -> Option<Chest> {
    let start = lore.iter().position(|l| l == "Contents")? + 1;
    let end = start + lore[start..].iter().position(String::is_empty)?;
    let cost = lore.get(end + 2).and_then(|l| l.strip_suffix(" Coins")).and_then(number).unwrap_or(0);
    let (mut profit, mut unknown) = (-(cost as f64), Vec::new());
    for line in &lore[start..end] {
        match item_value(prices, line) {
            Some(value) => profit += value,
            None => unknown.push(line.trim().to_string()),
        }
    }
    Some(Chest { name: name.into(), profit, unknown })
}

/// "Catacombs - Floor VII", with or without "Master ".
pub fn is_preview(title: &str) -> bool {
    title.strip_prefix("Master ").unwrap_or(title).strip_prefix("Catacombs - ").is_some()
}

/// The indexes of the two most profitable chests.
pub fn best(profits: &[Option<f64>]) -> Vec<usize> {
    let mut order: Vec<(usize, f64)> =
        profits.iter().enumerate().filter_map(|(i, p)| p.filter(|p| *p > 0.0).map(|p| (i, p))).collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    order.into_iter().take(2).map(|o| o.0).collect()
}

/// 1234567 to "1.23M".
pub fn coins(value: f64) -> String {
    let size = value.abs();
    let text = if size >= 1e9 {
        format!("{:.2}B", size / 1e9)
    } else if size >= 1e6 {
        format!("{:.2}M", size / 1e6)
    } else if size >= 1e3 {
        format!("{:.0}k", size / 1e3)
    } else {
        format!("{size:.0}")
    };
    if value < 0.0 { format!("-{text}") } else { text }
}

fn how_to_get() -> String {
    format!("Save {SOURCE} as {FILE} in the config folder, then /odin prices.")
}

fn age(modified: SystemTime, now: SystemTime) -> String {
    let hours = now.duration_since(modified).map_or(0, |d| d.as_secs() / 3600);
    match hours {
        0..48 => format!("{hours} hours old"),
        _ => format!("{} days old", hours / 24),
    }
}

#[derive(Default)]
pub struct Profit {
    prices: Prices,
    modified: Option<SystemTime>,
    /// Each preview slot's stack and its chest, so lore is read once.
    seen: Vec<(Option<ItemStack>, Option<Chest>)>,
}

impl Profit {
    /// Reads the price file and says what happened.
    pub fn load(&mut self, folder: &Path) -> String {
        let path = folder.join(FILE);
        self.seen.clear();
        let Ok(text) = std::fs::read_to_string(&path) else {
            self.prices.clear();
            return format!("No {FILE}. {}", how_to_get());
        };
        let Some(prices) = parse_prices(&text).filter(|p| !p.is_empty()) else {
            self.prices.clear();
            return format!("{FILE} is not a price list. {}", how_to_get());
        };
        self.prices = prices;
        self.modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let old = self.modified.map_or_else(|| "of unknown age".into(), |m| age(m, SystemTime::now()));
        format!("{} prices, {old}. To update: {}", self.prices.len(), how_to_get())
    }

    /// Highlights the two best chests and lists every chest's profit.
    pub fn draw(&mut self, host: &dyn ClientHost, draw: &mut dyn DrawContext) {
        if self.prices.is_empty() {
            draw.text("Odin: no prices, see /odin prices", [4.0, 4.0], 0xFFFF5555, true);
            return;
        }
        let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return };
        let Some(boxes) = menu.slot_boxes(host) else { return };
        self.seen.resize_with(SLOTS, || (None, None));
        let prices = &self.prices;
        for (i, seen) in self.seen.iter_mut().enumerate().take(boxes.len()) {
            let stack = menu.slot(host, i).flatten();
            if seen.0 != stack {
                let found = stack.as_ref().and_then(|s| {
                    if s.item().id(host)? != "minecraft:player_head" {
                        return None;
                    }
                    let name = s.custom_name(host).ok().flatten().map(|t| strip_codes(&raw(&t)))?;
                    let lore: Vec<String> =
                        s.lore(host).unwrap_or_default().iter().map(|t| strip_codes(&raw(t))).collect();
                    chest(prices, &name, &lore)
                });
                *seen = (stack, found);
            }
        }
        let profits: Vec<Option<f64>> = self.seen.iter().map(|s| s.1.as_ref().map(|c| c.profit)).collect();
        let top = best(&profits);
        for (&slot, color) in top.iter().zip([0x8000AA00, 0x80FFFF55]) {
            if let Some(Some(rect)) = boxes.get(slot) {
                draw.fill(*rect, color);
            }
        }
        let mut chests: Vec<&Chest> = self.seen.iter().filter_map(|s| s.1.as_ref()).collect();
        chests.sort_by(|a, b| b.profit.total_cmp(&a.profit));
        let mut y = 4.0;
        let mut line = |text: &str, color| {
            draw.text(text, [4.0, y], color, true);
            y += 10.0;
        };
        for c in chests {
            let more = if c.unknown.is_empty() { "" } else { " + ?" };
            let color = if c.profit >= 0.0 { 0xFF55FF55 } else { 0xFFFF5555 };
            line(&format!("{} {}{more}", c.name, coins(c.profit)), color);
            for item in c.unknown.iter().take(SHOWN) {
                line(&format!(" ? {item}"), 0xFFAAAAAA);
            }
            if c.unknown.len() > SHOWN {
                line(&format!(" ? and {} more", c.unknown.len() - SHOWN), 0xFFAAAAAA);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prices() -> Prices {
        parse_prices(
            r#"{"ENCHANTED_BOOK-ULTIMATE_LEGION-5":50,"ENCHANTED_BOOK-GROWTH-6":7,"ESSENCE_WITHER":2.5,
                "SHARD_APEX_DRAGON":9,"NECRON_HANDLE":1000,"WARDENS_HEART":3,"WITHER_CATALYST":4,"x":"no"}"#,
        )
        .unwrap()
    }

    #[test]
    fn values_every_kind_of_line() {
        let p = prices();
        for (line, value) in [
            ("Enchanted Book (Legion V)", Some(50.0)),
            ("Enchanted Book (Growth VI)", Some(7.0)),
            ("Wither Essence x10", Some(25.0)),
            ("Apex Dragon Shard", Some(9.0)),
            ("Apex Dragon Shard x1", Some(9.0)),
            ("Shiny Necron's Handle", Some(1000.0)),
            ("Warden's Heart", Some(3.0)),
            ("Wither Catalyst", Some(4.0)),
            ("Something New", None),
            ("Undead Essence x3", None),
        ] {
            assert_eq!(item_value(&p, line), value, "{line}");
        }
        assert_eq!((roman("IV"), roman("X"), roman("3"), roman("?")), (Some(4), Some(10), Some(3), None));
        assert!(parse_prices("[1]").is_none() && parse_prices("nope").is_none());
    }

    #[test]
    fn profit_takes_off_the_cost_and_names_unpriced_items() {
        let lore: Vec<String> =
            ["", "Contents", "Necron's Handle", "Odd Thing", "Wither Essence x4", "", "Cost", "1,000 Coins"]
                .map(String::from)
                .into();
        let c = chest(&prices(), "Bedrock", &lore).unwrap();
        assert_eq!((c.profit, c.unknown.as_slice()), (10.0, &["Odd Thing".to_string()][..]));
        assert!(chest(&prices(), "x", &lore[2..]).is_none());
        assert!(chest(&prices(), "x", &lore[..5]).is_none());
        assert_eq!(best(&[None, Some(5.0), Some(-1.0), Some(9.0), Some(7.0)]), [3, 4]);
        assert!(is_preview("Master Catacombs - Floor VII") && is_preview("Catacombs - Floor I"));
        assert!(!is_preview("Croesus"));
        assert_eq!((coins(-1500.0), coins(2_500_000.0), coins(12.0)), ("-2k".into(), "2.50M".into(), "12".into()));
    }

    #[test]
    fn loads_the_file_and_says_how_old_it_is() {
        let folder = std::env::temp_dir().join(format!("odin-prices-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut p = Profit::default();
        assert!(p.load(&folder).starts_with("No odin_prices.json"));
        std::fs::write(folder.join(FILE), r#"{"A":1}"#).unwrap();
        assert!(p.load(&folder).starts_with("1 prices, 0 hours old"));
        std::fs::write(folder.join(FILE), "{}").unwrap();
        assert!(p.load(&folder).contains("not a price list"));
        let _ = std::fs::remove_dir_all(folder);
        assert_eq!(age(SystemTime::UNIX_EPOCH, SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(72 * 3600)), "3 days old");
    }
}
