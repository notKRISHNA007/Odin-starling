//! Port of Odin's `Croesus` profit for the chest preview screen. Prices are
//! built in, or come from a newer file the player saves; the mod does no
//! networking. Display only.
use crate::fresh::Fresh;
use crate::json::{self, Json};
use crate::prices_data::{DATA, TAKEN};
use crate::text::{number, raw, strip_codes};
use crate::ui::prefixed;
use mod_api::{ClientHost, DrawContext, ItemStack, MenuRef, Text};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const FILE: &str = "odin_prices.json";
const SOURCE: &str = "https://lb.odtheking.com/averages/7day";
/// Odin reads the chests from the first 17 slots.
const SLOTS: usize = 17;
/// Unpriced items listed per chest.
const SHOWN: usize = 3;
/// Prices older than this are pointed out in the list.
const STALE_DAYS: u64 = 7;
/// The widest line of the list, so that it fits beside the container.
const TEXT_WIDTH: f32 = 110.0;
const MARGIN: f32 = 2.0;
/// Smaller text than this is unreadable beside the container.
const MIN_SCALE: f32 = 0.5;
/// The scale when there is no room beside the container: cover less of it.
const OVER_SCALE: f32 = 0.75;
/// The container's edge past its outermost slots.
const BORDER: f32 = 8.0;

const ULTIMATES: [&str; 10] = [
    "Soul Eater", "Combo", "Legion", "One For All", "Rend", "Bank", "Swarm", "Last Stand", "Wisdom",
    "No Pain No Gain",
];

/// Drops named unlike their price id: by the lore line, or by the id made of it.
const RENAMED: [(&str, &str); 25] = [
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
    ("BONZOS_STAFF", "BONZO_STAFF"),
    ("BONZOS_MASK", "BONZO_MASK"),
    ("SCARFS_STUDIES", "SCARF_STUDIES"),
    ("SADANS_BROOCH", "SADAN_BROOCH"),
    ("Adaptive Blade", "STONE_BLADE"),
    ("Spirit Boots", "THORNS_BOOTS"),
    ("Spirit Shortbow", "ITEM_SPIRIT_BOW"),
    ("Spirit Bow", "ITEM_SPIRIT_BOW"),
    ("Wither Cloak Sword", "WITHER_CLOAK"),
];

pub type Prices = HashMap<String, f64>;

/// A flat `{"ITEM_ID": number}` object; other values, and prices of zero or
/// less, are skipped.
pub fn parse_prices(text: &str) -> Option<Prices> {
    let Json::Object(fields) = json::parse(text)? else { return None };
    Some(fields.into_iter().filter_map(|(k, v)| match v {
        Json::Number(n) if n > 0.0 => Some((k, n)),
        _ => None,
    }).collect())
}

pub(crate) fn roman(text: &str) -> Option<u32> {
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

pub(crate) fn id(name: &str) -> String {
    name.to_uppercase().replace(' ', "_")
}

fn renamed(name: &str) -> Option<&'static str> {
    RENAMED.iter().find(|r| r.0 == name).map(|r| r.1)
}

/// The price id of a "<name> Shard". Two are spelled unlike their name.
pub(crate) fn shard(name: &str) -> String {
    match name {
        "Wither Spectre" => "SHARD_WITHER_SPECTER".into(),
        "Cinderbat" => "SHARD_CINDER_BAT".into(),
        _ => format!("SHARD_{}", id(name)),
    }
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
        return price(&shard(name));
    }
    if let Some(key) = renamed(line) {
        return price(key);
    }
    let key = id(&line.replace('\'', "").replace(" -", ""));
    price(renamed(&key).unwrap_or(&key))
}

#[derive(Debug, PartialEq)]
pub struct Chest {
    pub name: String,
    /// Priced items less the cost: a floor when items are unpriced.
    pub profit: f64,
    pub unknown: Vec<String>,
    /// The cost line could not be read, so `profit` may be too high.
    pub cost_unknown: bool,
}

/// "FREE" or "1,000 Coins".
fn cost(line: &str) -> Option<u64> {
    let line = line.trim();
    if line.eq_ignore_ascii_case("free") {
        return Some(0);
    }
    line.strip_suffix(" Coins").and_then(number)
}

/// A chest from its preview item's name and lore, codes stripped.
pub fn chest(prices: &Prices, name: &str, lore: &[String]) -> Option<Chest> {
    let start = lore.iter().position(|l| l == "Contents")? + 1;
    let end = start + lore[start..].iter().position(String::is_empty)?;
    let cost = lore.get(end + 2).and_then(|l| cost(l));
    let (mut profit, mut unknown) = (-(cost.unwrap_or(0) as f64), Vec::new());
    // First, so that the list never cuts it off.
    if cost.is_none() {
        unknown.push("cost".to_string());
    }
    for line in &lore[start..end] {
        match item_value(prices, line) {
            Some(value) => profit += value,
            None => unknown.push(line.trim().to_string()),
        }
    }
    Some(Chest { name: name.into(), profit, unknown, cost_unknown: cost.is_none() })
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
    format!("Newer ones: /odin prices update, or save {SOURCE} as {FILE} in the config folder, then /odin prices.")
}

fn seconds_old(since: SystemTime, now: SystemTime) -> u64 {
    now.duration_since(since).map_or(0, |d| d.as_secs())
}

fn age(since: SystemTime, now: SystemTime) -> String {
    let hours = seconds_old(since, now) / 3600;
    match hours {
        0..48 => format!("{hours} hours old"),
        _ => format!("{} days old", hours / 24),
    }
}

fn taken() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(TAKEN)
}

/// The prices inside the mod.
pub fn built_in() -> Prices {
    DATA.lines()
        .filter_map(|line| {
            let (id, price) = line.split_once(' ')?;
            Some((id.to_string(), price.parse().ok()?))
        })
        .collect()
}

/// What was found at the price file's place.
pub enum Found {
    Missing,
    Unreadable,
    /// The content and, if the system tells, when it was last written.
    File(String, Option<SystemTime>),
}

fn find(path: &Path) -> Found {
    match std::fs::read_to_string(path) {
        Ok(text) => Found::File(text, std::fs::metadata(path).and_then(|m| m.modified()).ok()),
        Err(e) if e.kind() == ErrorKind::NotFound => Found::Missing,
        Err(_) => Found::Unreadable,
    }
}

/// Why the built-in prices are used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    Missing,
    Broken,
    Older,
    NoDate,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    BuiltIn(Why),
    /// `filled`: how many ids the file lacks and the built-in list gave.
    File { modified: SystemTime, filled: usize },
}

/// The player's file if it is a price list written after `taken`, filled up
/// from the built-in list; else the built-in list.
pub fn choose(found: Found, built_in: Prices, taken: SystemTime) -> (Prices, Source) {
    let why = match found {
        Found::Missing => Why::Missing,
        Found::Unreadable => Why::Broken,
        Found::File(text, modified) => match (parse_prices(&text).filter(|p| !p.is_empty()), modified) {
            (None, _) => Why::Broken,
            (_, None) => Why::NoDate,
            (_, Some(m)) if m <= taken => Why::Older,
            (Some(file), Some(modified)) => {
                let filled = built_in.keys().filter(|k| !file.contains_key(*k)).count();
                let mut prices = built_in;
                prices.extend(file);
                return (prices, Source::File { modified, filled });
            }
        },
    };
    (built_in, Source::BuiltIn(why))
}

/// What `/odin prices` says.
fn describe(count: usize, source: Source, taken: SystemTime, now: SystemTime) -> String {
    let text = match source {
        Source::BuiltIn(why) => {
            let why = match why {
                Why::Missing => String::new(),
                Why::Broken => format!(" {FILE} is not a readable price list, so it is not used."),
                Why::Older => format!(" {FILE} is older than them, so it is not used."),
                Why::NoDate => format!(" {FILE} has no readable date, so it is not used."),
            };
            format!("Using the built-in prices: {count} items, {}.{why}", age(taken, now))
        }
        Source::File { modified, filled } => {
            let old = if modified > now + Duration::from_secs(3600) {
                "dated in the future (check the clock)".to_string()
            } else {
                age(modified, now)
            };
            format!("Using {FILE}: {count} prices, {old}; {filled} of them from the built-in list.")
        }
    };
    format!("{text} {}", how_to_get())
}

/// The list's line about old prices.
fn stale(since: SystemTime, now: SystemTime) -> Option<String> {
    let old = seconds_old(since, now);
    (old > STALE_DAYS * 86400).then(|| format!("prices {} days old", old / 86400))
}

/// Opens the price page for `/odin prices update`. The host must not be called
/// with the state locked.
pub fn open_page(host: &mut dyn ClientHost) -> Text {
    let then = format!("save it as {FILE} in the config folder, then run /odin prices.");
    // Untrusted: the game's prompt with the address and its warning.
    let text = match host.confirm_link(SOURCE, false) {
        Ok(()) => format!("Open the page, {then}"),
        Err(_) => format!("Open {SOURCE} in a browser, {then}"),
    };
    prefixed(&text, "white")
}

/// Where the list goes and how large. `container` is the left and right edge of
/// the chest screen, `size` the list's at scale 1.
pub fn layout([screen_w, screen_h]: [f32; 2], container: Option<[f32; 2]>, [w, h]: [f32; 2]) -> ([f32; 2], f32) {
    let tall = ((screen_h - 2.0 * MARGIN) / h).min(1.0);
    if let Some([left, right]) = container {
        let rooms = [left - 2.0 * MARGIN, screen_w - right - 2.0 * MARGIN];
        let at = |side: usize, scale: f32| {
            let x = if side == 0 { left - MARGIN - w * scale } else { right + MARGIN };
            ([x, MARGIN], scale)
        };
        if let Some(side) = rooms.iter().position(|room| *room >= w * tall) {
            return at(side, tall);
        }
        let side = usize::from(rooms[1] > rooms[0]);
        let scale = rooms[side] / w;
        if scale >= MIN_SCALE {
            return at(side, scale);
        }
    }
    ([MARGIN, MARGIN], tall.min(OVER_SCALE).min((screen_w - 2.0 * MARGIN) / w))
}

/// The left and right edge of the container, from its slots.
fn extent(boxes: &[Option<[f32; 4]>]) -> Option<[f32; 2]> {
    let mut all = boxes.iter().flatten();
    let &[x, _, w, _] = all.next()?;
    let [left, right] = all.fold([x, x + w], |[l, r], &[x, _, w, _]| [l.min(x), r.max(x + w)]);
    Some([left - BORDER, right + BORDER])
}

type Line = (String, u32);

/// The list: chests by profit, with their unpriced items when `detail`.
fn list(chests: &[&Chest], stale: Option<&str>, detail: bool) -> Vec<Line> {
    const GRAY: u32 = 0xFFAAAAAA;
    let mut out = Vec::new();
    for c in chests {
        let more = match (c.cost_unknown, c.unknown.is_empty()) {
            (true, _) => " ?",
            (false, false) => " + ?",
            (false, true) => "",
        };
        let color = if c.profit >= 0.0 { crate::draw::GREEN } else { crate::draw::RED };
        out.push((format!("{} {}{more}", c.name, coins(c.profit)), color));
        if detail {
            out.extend(c.unknown.iter().take(SHOWN).map(|item| (format!(" ? {item}"), GRAY)));
            if c.unknown.len() > SHOWN {
                out.push((format!(" ? and {} more", c.unknown.len() - SHOWN), GRAY));
            }
        }
    }
    if let Some(text) = stale {
        out.push((text.to_string(), GRAY));
    }
    out
}

fn height(lines: usize) -> f32 {
    lines as f32 * 10.0 + 4.0
}

/// Draws the list on a dark panel clear of the container.
fn panel(draw: &mut dyn DrawContext, boxes: &[Option<[f32; 4]>], chests: &[&Chest], stale: Option<&str>) {
    let screen = draw.size();
    let mut lines = list(chests, stale, true);
    // Item names go before the text gets small.
    if height(lines.len()) * OVER_SCALE > screen[1] - 2.0 * MARGIN {
        lines = list(chests, stale, false);
    }
    if lines.is_empty() {
        return;
    }
    let mut width: f32 = 0.0;
    for (text, _) in &mut lines {
        if draw.text_width(text) > TEXT_WIDTH {
            while !text.is_empty() && draw.text_width(&format!("{text}..")) > TEXT_WIDTH {
                text.pop();
            }
            text.push_str("..");
        }
        width = width.max(draw.text_width(text));
    }
    let size = [width + 6.0, height(lines.len())];
    let ([x, y], scale) = layout(screen, extent(boxes), size);
    draw.fill([x, y, size[0] * scale, size[1] * scale], 0xD0101018);
    for (row, (text, color)) in lines.iter().enumerate() {
        let top = y + (3.0 + 10.0 * row as f32) * scale;
        draw.text_scaled(text, [x + 3.0 * scale, top], scale, *color, true);
    }
}

/// An item's lore, codes stripped.
pub fn lore(host: &dyn ClientHost, stack: &ItemStack) -> Vec<String> {
    stack.lore(host).unwrap_or_default().iter().map(|t| strip_codes(&raw(t))).collect()
}

#[derive(Default)]
pub struct Profit {
    prices: Prices,
    /// `None` until the prices are first needed: parsing waits until then.
    source: Option<Source>,
    /// `/odin prices update` was typed; the next tick opens the page.
    pub ask: bool,
    /// Each preview slot's stack and its chest, so lore is read once.
    seen: Vec<(Option<ItemStack>, Option<Chest>)>,
    fresh: Fresh<(MenuRef, [f32; 2])>,
    boxes: Vec<Option<[f32; 4]>>,
    /// The best two slots, and every slot with a chest, most profit first.
    best: Vec<usize>,
    order: Vec<usize>,
}

impl Profit {
    /// Reads the prices anew and says which are used.
    pub fn load(&mut self, folder: &Path) -> String {
        self.seen.clear();
        self.fresh.forget();
        let (prices, source) = choose(find(&folder.join(FILE)), built_in(), taken());
        self.prices = prices;
        self.source = Some(source);
        describe(self.prices.len(), source, taken(), SystemTime::now())
    }

    #[cfg(test)]
    pub fn read(&self) -> bool {
        self.source.is_some()
    }

    /// The prices, read on first use.
    pub fn prices(&mut self, folder: &Path) -> &Prices {
        if self.source.is_none() {
            self.load(folder);
        }
        &self.prices
    }

    /// Highlights the two best chests and lists every chest's profit.
    pub fn draw(&mut self, host: &dyn ClientHost, draw: &mut dyn DrawContext) {
        self.draw_chests(host, draw, SLOTS, &|prices, _, s| {
            if s.item().id(host)? != "minecraft:player_head" {
                return None;
            }
            let name = s.custom_name(host).ok().flatten().map(|t| strip_codes(&raw(&t)))?;
            chest(prices, &name, &lore(host, s))
        });
    }

    /// The same for any screen: `read` gives the chest a slot's stack stands for.
    pub fn draw_chests(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        slots: usize,
        read: &dyn Fn(&Prices, usize, &ItemStack) -> Option<Chest>,
    ) {
        self.prices(host.config_dir());
        let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return };
        if self.fresh.due((menu, draw.size())) {
            let Some(boxes) = menu.slot_boxes(host) else { return self.fresh.forget() };
            self.boxes = boxes;
            self.seen.resize_with(slots, || (None, None));
            let prices = &self.prices;
            for (i, seen) in self.seen.iter_mut().enumerate().take(self.boxes.len()) {
                let stack = menu.slot(host, i).flatten();
                if seen.0 != stack {
                    let found = stack.as_ref().and_then(|s| read(prices, i, s));
                    *seen = (stack, found);
                }
            }
            // A chest of unknown cost is never called the best.
            let profits: Vec<Option<f64>> =
                self.seen.iter().map(|s| s.1.as_ref().filter(|c| !c.cost_unknown).map(|c| c.profit)).collect();
            self.best = best(&profits).to_vec();
            let mut order: Vec<(usize, f64)> =
                self.seen.iter().enumerate().filter_map(|(i, s)| Some((i, s.1.as_ref()?.profit))).collect();
            order.sort_by(|a, b| b.1.total_cmp(&a.1));
            self.order = order.into_iter().map(|o| o.0).collect();
        }
        for (&slot, color) in self.best.iter().zip([0x80468F68, 0x80B8863C]) {
            if let Some(Some(rect)) = self.boxes.get(slot) {
                draw.fill(*rect, color);
            }
        }
        let chests: Vec<&Chest> = self.order.iter().filter_map(|&i| self.seen[i].1.as_ref()).collect();
        let since = match self.source {
            Some(Source::File { modified, .. }) => modified,
            _ => taken(),
        };
        let old = stale(since, SystemTime::now());
        if !chests.is_empty() {
            panel(draw, &self.boxes, &chests, old.as_deref());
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
    fn drops_named_unlike_their_id_are_priced() {
        let p = built_in();
        for name in [
            "Bonzo's Staff", "Bonzo's Mask", "Scarf's Studies", "Sadan's Brooch", "Necromancer's Brooch",
            "Adaptive Blade", "Spirit Boots", "Spirit Shortbow", "Spirit Bow", "Spirit Stone", "Warped Stone",
            "Wither Cloak Sword",
        ] {
            assert!(item_value(&p, name).is_some(), "{name}");
        }
    }

    #[test]
    fn shards_named_unlike_their_id_are_priced() {
        let p = built_in();
        for name in ["Wither Spectre Shard", "Cinderbat Shard x1"] {
            assert!(item_value(&p, name).is_some(), "{name}");
        }
        for name in ["Wither Spectre Shard", "Cinderbat Shard"] {
            assert!(crate::vesuvius::value(&p, name, 1).is_some(), "{name}");
        }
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

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    #[test]
    fn built_in_prices_parse() {
        let p = built_in();
        assert!(p.len() > 1000);
        assert_eq!(p.len(), DATA.lines().count());
        assert!(p.values().all(|v| v.is_finite() && *v > 0.0));
        for id in ["WITHER_CATALYST", "NECRON_HANDLE", "ESSENCE_WITHER", "RECOMBOBULATOR_3000"] {
            assert!(p.get(id).is_some_and(|v| *v > 0.0), "{id}");
        }
    }

    #[test]
    fn only_a_newer_good_file_is_used_and_is_filled_up() {
        let base = || Prices::from([("A".to_string(), 1.0), ("B".to_string(), 2.0)]);
        let file = |text: &str, when| Found::File(text.into(), when);
        for (found, why) in [
            (Found::Missing, Why::Missing),
            (Found::Unreadable, Why::Broken),
            (file("nope", Some(at(200))), Why::Broken),
            (file("{}", Some(at(200))), Why::Broken),
            (file(r#"{"A":0}"#, Some(at(200))), Why::Broken),
            (file(r#"{"A":5}"#, Some(at(99))), Why::Older),
            (file(r#"{"A":5}"#, Some(at(100))), Why::Older),
            (file(r#"{"A":5}"#, None), Why::NoDate),
        ] {
            assert_eq!(choose(found, base(), at(100)), (base(), Source::BuiltIn(why)));
        }
        let (prices, source) = choose(file(r#"{"A":5,"C":3}"#, Some(at(101))), base(), at(100));
        assert_eq!((prices["A"], prices["B"], prices["C"], prices.len()), (5.0, 2.0, 3.0, 3));
        assert_eq!(source, Source::File { modified: at(101), filled: 1 });
    }

    #[test]
    fn says_which_prices_and_how_old() {
        let day = 86400;
        let said = describe(9, Source::BuiltIn(Why::Older), at(0), at(3 * day));
        assert!(said.starts_with("Using the built-in prices: 9 items, 3 days old. odin_prices.json is older"));
        assert!(said.contains("/odin prices update"));
        let file = |m| Source::File { modified: at(m), filled: 2 };
        assert!(describe(9, file(day), at(0), at(day + 7200)).starts_with("Using odin_prices.json: 9 prices, 2 hours old"));
        assert!(describe(9, file(9 * day), at(0), at(day)).contains("dated in the future"));
        assert_eq!(stale(at(0), at(7 * day)), None);
        assert_eq!(stale(at(0), at(8 * day)).as_deref(), Some("prices 8 days old"));
        assert_eq!(stale(at(day), at(0)), None);
    }

    #[test]
    fn loads_the_file_from_the_folder() {
        let folder = std::env::temp_dir().join(format!("odin-prices-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut p = Profit::default();
        assert!(p.load(&folder).starts_with("Using the built-in prices"));
        // Written now, so newer than the built-in prices.
        std::fs::write(folder.join(FILE), r#"{"A":1}"#).unwrap();
        assert!(p.load(&folder).starts_with("Using odin_prices.json"));
        assert_eq!(p.prices["A"], 1.0);
        assert!(p.prices.contains_key("NECRON_HANDLE"));
        std::fs::write(folder.join(FILE), [0xff, 0xfe]).unwrap();
        assert!(p.load(&folder).contains("not a readable price list"));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn an_unreadable_cost_is_marked_not_guessed() {
        let lore = |cost: &str| ["Contents", "Wither Catalyst", "", "Cost", cost].map(String::from);
        for (line, profit, unsure) in [("FREE", 4.0, false), ("3 Coins", 1.0, false), ("3 Gems", 4.0, true), ("", 4.0, true)] {
            let c = chest(&prices(), "Wood", &lore(line)).unwrap();
            assert_eq!((c.profit, c.cost_unknown), (profit, unsure), "{line}");
            assert_eq!(c.unknown.first().is_some_and(|u| u == "cost"), unsure);
        }
        let c = chest(&prices(), "Wood", &lore("FREE")[..3]).unwrap();
        assert!(c.cost_unknown);
        assert_eq!(list(&[&c], None, false)[0].0, "Wood 4 ?");
    }

    #[test]
    fn the_list_keeps_off_the_slots() {
        for screen in [[240.0, 135.0], [320.0, 180.0], [427.0, 240.0], [640.0, 360.0]] {
            let left = ((screen[0] - 176.0) / 2.0_f32).floor();
            let chest = [left, left + 176.0];
            for size in [[116.0, 34.0], [116.0, 204.0]] {
                let ([x, y], scale) = layout(screen, Some(chest), size);
                let (w, h) = (size[0] * scale, size[1] * scale);
                assert!(x >= 0.0 && y >= 0.0 && x + w <= screen[0] && y + h <= screen[1], "{screen:?} {size:?}");
                assert!(scale > 0.0 && scale <= 1.0);
                // Only the smallest screen has no room beside the container.
                if screen[0] > 240.0 {
                    assert!(x + w <= chest[0] || x >= chest[1], "{screen:?} {size:?}");
                } else {
                    assert_eq!([x, y], [MARGIN, MARGIN]);
                }
            }
        }
        // Left when it fits, else right, else top left.
        assert_eq!(layout([640.0, 360.0], Some([232.0, 408.0]), [116.0, 34.0]), ([114.0, 2.0], 1.0));
        assert_eq!(layout([640.0, 360.0], Some([20.0, 196.0]), [116.0, 34.0]), ([198.0, 2.0], 1.0));
        assert_eq!(layout([640.0, 360.0], None, [116.0, 34.0]), ([2.0, 2.0], 0.75));
        assert_eq!(extent(&[None, Some([80.0, 1.0, 16.0, 16.0]), Some([224.0, 1.0, 16.0, 16.0])]), Some([72.0, 248.0]));
        assert_eq!(extent(&[None]), None);
    }
}
