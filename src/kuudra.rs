//! Port of Odin's Kuudra features (`KuudraUtils`, `KuudraInfo`, `SupplyHelper`,
//! `BuildHelper`, `FreshTools`, `NoPre`, `RemovePerks`). Display only: where
//! Odin sends party chat this shows a local alert or line instead.
use crate::draw::{self, GREEN, RED};
use crate::location::Island;
use crate::pearls;
use crate::splits;
use crate::ui::{ACCENT, Line, WHITE, prefixed};
use mod_api::{ClientHost, EntityRef, NameTagOptions, Tag, Text, WorldDepth, WorldDrawContext, WorldLine, WorldQuad};
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

/// Switch name, menu label, on by default.
pub const SWITCHES: [(&str, &str, bool); 19] = [
    ("k-box", "Kuudra box", true),
    ("k-hp", "Kuudra HP tag", true),
    ("k-scaled", "Scaled T5 health", true),
    ("k-pickup", "Supply pickups", true),
    ("k-drop", "Drop-off spots", true),
    ("k-names", "Spot names", true),
    ("k-times", "Supply times", true),
    ("k-piles", "Unfinished piles", true),
    ("k-stun", "Stun alert", true),
    ("k-nopre", "No Pre alert", true),
    ("k-crate", "Crate priority", false),
    ("k-advanced", "Advanced crates", false),
    ("k-pearls", "Pearl spots", true),
    ("k-pearl-near", "Nearest pearl only", true),
    ("k-pearl-aim", "Pearl aim points", false),
    ("k-chests", "Chest profit", true),
    ("k-vesuvius", "Vesuvius marks", true),
    ("k-perks", "Dim unused perks", true),
    ("k-stunperks", "Keep stun perks", false),
];

/// The build percentage at which to go and stun, on tier 3 and up.
const STUN_AT: u32 = 93;
const FRESH: Duration = Duration::from_secs(10);
/// The arena, with room to spare.
const ARENA: ([f64; 3], [f64; 3]) = ([-260.0, 0.0, -260.0], [60.0, 256.0, 60.0]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Triangle,
    X,
    Equals,
    Slash,
    Shop,
    XCannon,
    Square,
}

impl Spot {
    pub const ALL: [Spot; 7] =
        [Spot::Triangle, Spot::X, Spot::Equals, Spot::Slash, Spot::Shop, Spot::XCannon, Spot::Square];

    pub fn name(self) -> &'static str {
        match self {
            Spot::Triangle => "Triangle",
            Spot::X => "X",
            Spot::Equals => "Equals",
            Spot::Slash => "Slash",
            Spot::Shop => "Shop",
            Spot::XCannon => "xCannon",
            Spot::Square => "Square",
        }
    }

    pub fn pickup(self) -> [i32; 3] {
        match self {
            Spot::Triangle => [-67, 77, -122],
            Spot::X => [-142, 77, -151],
            Spot::Equals => [-65, 76, -87],
            Spot::Slash => [-113, 77, -68],
            Spot::Shop => [-81, 76, -143],
            Spot::XCannon => [-143, 76, -125],
            Spot::Square => [-143, 76, -80],
        }
    }

    /// Where its supply goes. Square has none.
    pub fn drop_off(self) -> Option<[i32; 3]> {
        Some(match self {
            Spot::Triangle => [-94, 78, -106],
            Spot::X => [-106, 78, -112],
            Spot::Equals => [-98, 78, -99],
            Spot::Slash => [-106, 78, -99],
            Spot::Shop => [-98, 78, -112],
            Spot::XCannon => [-110, 78, -106],
            Spot::Square => return None,
        })
    }
}

/// A chat line that means something here.
#[derive(Debug, PartialEq)]
pub enum Said<'a> {
    Phase(u8),
    OwnFresh,
    Fresh(&'a str),
    Supply { name: &'a str, count: &'a str },
    /// Time to be at the pre spot.
    Pre,
    /// The crates have surfaced.
    Crates,
    Missing(Spot),
    Done,
}

/// `Name` or `[RANK] Name`.
fn player(who: &str) -> Option<&str> {
    let name = match who.split_once("] ") {
        Some((rank, name)) if rank.starts_with('[') => name,
        _ => who,
    };
    ((1..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(name)
}

pub fn parse(message: &str) -> Option<Said<'_>> {
    if let Some(line) = message.strip_prefix("[NPC] Elle: ") {
        return Some(match line {
            "Okay adventurers, I will go and fish up Kuudra!" => Said::Phase(1),
            "OMG! Great work collecting my supplies!" => Said::Phase(2),
            "Phew! The Ballista is finally ready! It should be strong enough to tank Kuudra's blows now!" => Said::Phase(3),
            "POW! SURELY THAT'S IT! I don't think he has any more in him!" => Said::Phase(4),
            "Head over to the main platform, I will join you when I get a bite!" => Said::Pre,
            "Not again!" => Said::Crates,
            "Good job everyone. A hard fought battle come to an end. Let's get out of here before we run into any more trouble!" => Said::Done,
            _ => return None,
        });
    }
    if message == "Your Fresh Tools Perk bonus doubles your building speed for the next 10 seconds!" {
        return Some(Said::OwnFresh);
    }
    if let Some(rest) = message.strip_prefix("Party > ") {
        let (who, text) = rest.split_once(": ")?;
        // A faction or status sign may follow the name.
        let who = who.strip_suffix(" ቾ").or_else(|| who.strip_suffix(" ⚒")).unwrap_or(who);
        let name = player(who)?;
        if text == "FRESH" {
            return Some(Said::Fresh(name));
        }
        let spot = text.strip_prefix("No")?.strip_suffix('!')?.trim_start();
        return Spot::ALL.into_iter().find(|s| s.name() == spot).map(Said::Missing);
    }
    let (who, count) = message.split_once(" recovered one of Elle's supplies! (")?;
    let count = count.strip_suffix(')')?;
    let (done, total) = count.split_once('/')?;
    done.parse::<u8>().ok()?;
    total.parse::<u8>().ok()?;
    Some(Said::Supply { name: player(who)?, count })
}

/// "PROGRESS: 45%" over an unfinished pile.
pub fn pile_percent(name: &str) -> Option<u32> {
    name.strip_prefix("PROGRESS: ")?.strip_suffix('%')?.parse().ok()
}

/// "Building Progress 45% (2 Players Helping)" to (45, 2).
pub fn build_progress(name: &str) -> Option<(u32, u32)> {
    let (_, rest) = name.split_once("Building Progress ")?;
    let (percent, rest) = rest.split_once("% (")?;
    let (players, _) = rest.split_once(" Players Helping)")?;
    Some((percent.parse().ok()?, players.parse().ok()?))
}

/// Kuudra's health as Odin words it, and its colour. Tier 5 goes on to 240M
/// below a quarter.
pub fn health_text(hp: f32, tier: u8, scaled: bool) -> (String, u32) {
    let color = match hp {
        h if h > 99_000.0 => 0xFF55FF55,
        h if h > 75_000.0 => 0xFF00AA00,
        h if h > 50_000.0 => 0xFFFFFF55,
        h if h > 25_000.0 => 0xFFFFAA00,
        h if h > 10_000.0 => 0xFFFF5555,
        _ => 0xFFAA0000,
    };
    let text = if scaled && tier == 5 && hp <= 25_000.0 {
        format!("{:.2}M/240M❤", hp / 1000.0 * 9.6)
    } else {
        format!("{:.2}K/100k❤", hp / 1000.0)
    };
    (text, color)
}

fn square_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

/// The pre spot of a player standing in this block.
pub fn pre_spot(at: [i32; 3]) -> Option<Spot> {
    [(Spot::Triangle, 15.0), (Spot::X, 30.0), (Spot::Equals, 15.0), (Spot::Slash, 15.0)]
        .into_iter()
        .find(|(spot, reach)| {
            square_distance(spot.pickup().map(f64::from), at.map(f64::from)) < reach * reach
        })
        .map(|(spot, _)| spot)
}

/// The crate that is not there, of this pre spot's two. `giants` are x and z.
pub fn missing_crate(pre: Spot, giants: &[[f64; 2]]) -> Option<Spot> {
    let second = match pre {
        Spot::Triangle => Some((Spot::Shop, 18.0)),
        Spot::X => Some((Spot::XCannon, 16.0)),
        Spot::Slash => Some((Spot::Square, 20.0)),
        _ => None,
    };
    let near = |spot: Spot, reach: f64, [x, z]: [f64; 2]| {
        let middle = spot.pickup().map(|v| f64::from(v) + 0.5);
        square_distance(middle, [x, 76.0, z]) < reach * reach
    };
    if !giants.iter().any(|&g| near(pre, 18.0, g)) {
        return Some(pre);
    }
    let (spot, reach) = second?;
    (!giants.iter().any(|&g| near(spot, reach, g))).then_some(spot)
}

/// Odin's crate priority, or nothing.
pub fn priority(missing: Spot, pre: Spot, advanced: bool) -> Option<&'static str> {
    use Spot::{Equals, Shop, Slash, Square, Triangle, X, XCannon};
    // The missing spot's own player pulls for the others.
    let pull = if advanced { "Pull Square and X Cannon. Next: collect Shop" } else { "Pull Square. Next: collect Shop" };
    let shop_or_cannon = if advanced { "Go Shop" } else { "Go X Cannon" };
    Some(match (missing, pre) {
        (Shop, Triangle | X) => "Go X Cannon",
        (Shop, Equals | Slash) => "Go Square, place on Shop",
        (Triangle, Triangle) | (Equals, Equals) | (Slash, Slash) | (X, X) => pull,
        (Triangle, X) | (Equals, X) | (Slash, X) | (X, Triangle) => "Go X Cannon",
        (Triangle, Equals) | (Equals, Triangle) | (Slash, Equals) | (X, Equals) => shop_or_cannon,
        (Triangle, Slash) => "Go Square, place on Triangle",
        (Equals, Slash) => "Go Square, place on Equals",
        (Slash, Triangle) => "Go Square, place on Slash",
        (X, Slash) => "Go Square, place on X",
        (Square, Triangle | Equals) => "Go Shop",
        (Square, X | Slash) => "Go X Cannon",
        (XCannon, Triangle | Equals) => "Go Shop",
        (XCannon, Slash | X) => "Go Square, place on X Cannon",
        _ => return None,
    })
}

/// Where a crate is picked up, from the giant carrying it.
pub fn crate_block([x, _, z]: [f64; 3], yaw: f32) -> [i32; 3] {
    let turn = (f64::from(yaw) + 130.0).to_radians();
    [(x + 3.7 * turn.cos()) as i32, 73, (z + 3.7 * turn.sin()) as i32]
}

/// The drop-off a "SUPPLIES RECEIVED" stand marks.
pub fn received(x: f64, z: f64) -> Option<Spot> {
    let at = (x as i32, z as i32);
    Spot::ALL.into_iter().find(|s| s.drop_off().is_some_and(|[x, _, z]| (x, z) == at))
}

/// The perks Odin takes out of the "Perk Menu".
pub fn unused_perk(name: &str, keep_stun: bool) -> bool {
    ["Steady Hands", "Bomberman", "Mining Frenzy"].iter().any(|p| name.contains(p))
        || matches!(name, "Elle's Lava Rod" | "Elle's Pickaxe" | "Auto Revive")
        || (!keep_stun && name.contains("Human Cannonball"))
}

/// A text component saved as data, as plain text.
fn flatten(tag: &Tag, out: &mut String) {
    match tag {
        Tag::String(s) => out.push_str(&s.to_string_lossy()),
        Tag::List(list) => list.iter().for_each(|t| flatten(t, out)),
        Tag::Compound(c) => {
            if let Some(t) = c.get(&"text".into()).or_else(|| c.get(&"".into())) {
                flatten(t, out);
            }
            if let Some(extra) = c.get(&"extra".into()) {
                flatten(extra, out);
            }
        }
        _ => {}
    }
}

/// Whether the held item's shown name ends with "Head", as Odin filters giants.
fn holds_head(host: &dyn ClientHost, giant: EntityRef) -> bool {
    // Another entity's items are only in the client's copy of its data.
    let Some(nbt) = giant.client_nbt(host) else { return false };
    let Some(Tag::Compound(equipment)) = nbt.get(&"equipment".into()) else { return false };
    let Some(Tag::Compound(item)) = equipment.get(&"mainhand".into()) else { return false };
    if let Some(Tag::Compound(components)) = item.get(&"components".into()) {
        let name = components
            .get(&"minecraft:custom_name".into())
            .or_else(|| components.get(&"minecraft:item_name".into()));
        if let Some(name) = name {
            let mut text = String::new();
            flatten(name, &mut text);
            return crate::text::strip_codes(&text).ends_with("Head");
        }
    }
    matches!(item.get(&"id".into()), Some(Tag::String(id)) if id.to_string_lossy().ends_with("_head"))
}

fn health(host: &dyn ClientHost, e: EntityRef) -> Option<f32> {
    match e.client_nbt(host)?.get(&"Health".into()) {
        Some(Tag::Float(bits)) => Some(f32::from_bits(*bits)),
        _ => None,
    }
}

/// Which of two cubes of the right size is Kuudra, each with its base max
/// health: one with 100k, else the later one.
fn kuudra_cube<T>(kept: Option<(T, Option<f64>)>, next: (T, Option<f64>)) -> Option<(T, Option<f64>)> {
    let sure = |max: Option<f64>| max == Some(100_000.0);
    match kept {
        Some(kept) if sure(kept.1) && !sure(next.1) => Some(kept),
        _ => Some(next),
    }
}

/// A box, a line up into the sky and a name.
fn beacon(out: &mut dyn WorldDrawContext, at: [i32; 3], color: u32, label: &str, lines: &mut Vec<WorldLine>) {
    draw::cube_far(at, color, lines);
    let [x, y, z] = draw::middle(at);
    draw::line([x, y + 0.5, z], [x, y + 40.0, z], color, lines);
    draw::tag_far(out, [x, y + 1.0, z], label);
}

/// A see-through filled box.
fn solid(min: [f64; 3], max: [f64; 3], color: u32, out: &mut Vec<WorldQuad>) {
    let color = color & 0x00FF_FFFF | 0x5000_0000;
    let corner = |bits: usize| std::array::from_fn(|i| if bits >> i & 1 == 0 { min[i] } else { max[i] });
    for face in [[0, 2, 6, 4], [1, 5, 7, 3], [0, 4, 5, 1], [2, 3, 7, 6], [0, 1, 3, 2], [4, 6, 7, 5]] {
        out.push(WorldQuad::new(face.map(corner), color, WorldDepth::ThroughWalls));
    }
}

/// What a chat line leads to.
#[derive(Default)]
pub struct News {
    pub lines: Vec<Text>,
    pub alert: Option<String>,
    /// The crate this player's pre spot is missing, to tell the party.
    pub missing: Option<Spot>,
}

pub struct Kuudra {
    on: [bool; SWITCHES.len()],
    pub tier: u8,
    pub phase: u8,
    boss: Option<(EntityRef, f32)>,
    /// Each carrying giant's x and z, and its crate block.
    giants: Vec<([f64; 2], [i32; 3])>,
    piles: Vec<([i32; 3], String)>,
    freshers: Vec<(String, Instant)>,
    build: u32,
    builders: u32,
    /// Drop-offs already filled, by `Spot`.
    filled: [bool; 7],
    started: Option<Instant>,
    pre: Option<Spot>,
    missing: Option<Spot>,
    stunned: bool,
}

impl Default for Kuudra {
    fn default() -> Self {
        Self {
            on: SWITCHES.map(|s| s.2),
            tier: 0,
            phase: 0,
            boss: None,
            giants: Vec::new(),
            piles: Vec::new(),
            freshers: Vec::new(),
            build: 0,
            builders: 0,
            filled: [false; 7],
            started: None,
            pre: None,
            missing: None,
            stunned: false,
        }
    }
}

fn switch(name: &str) -> Option<usize> {
    SWITCHES.iter().position(|s| s.0 == name)
}

impl Kuudra {
    pub fn on(&self, name: &str) -> bool {
        switch(name).is_some_and(|i| self.on[i])
    }

    pub fn toggle(&mut self, name: &str) {
        if let Some(i) = switch(name) {
            self.on[i] = !self.on[i];
        }
    }

    /// Forgets the run, keeping the switches.
    pub fn leave(&mut self) {
        *self = Self { on: self.on, ..Default::default() };
    }

    /// Only the switches that differ from their default.
    pub fn serialize(&self) -> String {
        SWITCHES.iter().zip(self.on).filter(|(s, on)| s.2 != *on).map(|(s, on)| format!("kuudra\t{}\t{on}\n", s.0)).collect()
    }

    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            if let Some((name, on)) = line.strip_prefix("kuudra\t").and_then(|l| l.split_once('\t')) {
                if let Some(i) = switch(name) {
                    self.on[i] = on == "true";
                }
            }
        }
    }

    /// Seconds since the supply phase began.
    pub fn elapsed(&self, now: Instant) -> Option<f32> {
        self.started.map(|t| now.duration_since(t).as_secs_f32())
    }

    /// A server chat line in Kuudra. `at` is the player's block.
    pub fn chat(&mut self, message: &str, own: &str, at: Option<[i32; 3]>, now: Instant) -> News {
        let mut news = News::default();
        let Some(said) = parse(message) else { return news };
        match said {
            Said::Phase(phase) => {
                self.phase = phase;
                if phase == 1 {
                    self.started = Some(now);
                }
            }
            Said::OwnFresh => self.fresh(own, now),
            Said::Fresh(name) => self.fresh(name, now),
            Said::Supply { name, count } => {
                if let Some(secs) = self.elapsed(now).filter(|_| self.phase == 1 && self.on("k-times")) {
                    let time = splits::time(secs);
                    news.lines.push(prefixed(&format!("{name} recovered a supply in {time} ({count})"), "green"));
                }
            }
            Said::Pre => {
                self.pre = at.and_then(pre_spot);
                if self.on("k-nopre") {
                    news.lines.push(match self.pre {
                        Some(spot) => prefixed(&format!("Pre spot: {}", spot.name()), "white"),
                        None => prefixed("No pre spot: you were not there in time.", "red"),
                    });
                }
            }
            Said::Crates => {
                let giants: Vec<[f64; 2]> = self.giants.iter().map(|g| g.0).collect();
                if let Some(spot) = self.pre.and_then(|pre| missing_crate(pre, &giants)) {
                    // Odin tells the party and reads its own line back.
                    news.missing = Some(spot);
                    self.note_missing(spot, &mut news);
                    if self.on("k-nopre") {
                        let text = format!("No {}!", spot.name());
                        news.lines.push(prefixed(&text, "red"));
                        news.alert = Some(match news.alert.take() {
                            Some(priority) => format!("{text} {priority}"),
                            None => text,
                        });
                    }
                }
            }
            Said::Missing(spot) => self.note_missing(spot, &mut news),
            Said::Done => {}
        }
        news
    }

    fn note_missing(&mut self, spot: Spot, news: &mut News) {
        // A teammate repeating it says nothing new.
        let new = self.missing.replace(spot) != Some(spot);
        if !new || !self.on("k-crate") {
            return;
        }
        if let Some(text) = self.pre.and_then(|pre| priority(spot, pre, self.on("k-advanced"))) {
            news.lines.push(prefixed(&format!("Crate priority: {text}"), "gold"));
            news.alert = Some(text.into());
        }
    }

    fn fresh(&mut self, name: &str, now: Instant) {
        self.freshers.retain(|(who, at)| who != name && now.duration_since(*at) < FRESH);
        self.freshers.push((name.into(), now));
    }

    /// Each player's seconds of fresh tools left.
    fn fresh_left(&self, now: Instant) -> impl Iterator<Item = (&str, f32)> {
        self.freshers.iter().filter_map(move |(who, at)| {
            let left = FRESH.checked_sub(now.duration_since(*at)).filter(|l| !l.is_zero())?;
            Some((who.as_str(), left.as_secs_f32()))
        })
    }

    /// Call every tick in Kuudra. `floor` is the sidebar's "T5". An alert to show.
    pub fn tick(&mut self, host: &dyn ClientHost, ticks: u32, floor: Option<&str>) -> Option<&'static str> {
        if let Some(tier) = floor.and_then(|f| f.strip_prefix('T')).and_then(|t| t.parse().ok()) {
            self.tier = tier;
        }
        if ticks % 5 != 0 {
            return None;
        }
        if let Some((boss, hp)) = &mut self.boss {
            if let Some(now) = health(host, *boss) {
                *hp = now;
            }
        }
        if ticks % 10 != 0 {
            return None;
        }
        self.scan(host);
        self.stun()
    }

    /// Once a run, when the build is nearly done.
    fn stun(&mut self) -> Option<&'static str> {
        let due = self.phase == 2 && self.tier >= 3 && self.build >= STUN_AT && !self.stunned && self.on("k-stun");
        self.stunned |= due;
        due.then_some("Go to stun")
    }

    fn scan(&mut self, host: &dyn ClientHost) {
        let Some(level) = host.local_player().and_then(|p| p.entity().level(host)) else { return };
        let mut found = Vec::new();
        if level
            .visit_entities_in(host, ARENA.0, ARENA.1, &mut |e| {
                found.push(e);
                ControlFlow::Continue(())
            })
            .is_err()
        {
            return;
        }
        self.giants.clear();
        self.piles.clear();
        let mut boss: Option<(EntityRef, Option<f64>)> = None;
        for e in found {
            let Some(kind) = e.kind(host) else { continue };
            match kind.id(host).as_deref() {
                Some("minecraft:giant") => {
                    if let (Some(at), Some(turn)) = (e.position(host), e.rotation(host)) {
                        if holds_head(host, e) {
                            self.giants.push(([at[0], at[2]], crate_block(at, turn[0])));
                        }
                    }
                }
                // Size 30 is 15.6 blocks wide; Odin also asks for 100k max health.
                Some("minecraft:magma_cube") => {
                    if e.bounding_box(host).is_some_and(|[min, max]| (max[0] - min[0] - 15.6).abs() < 0.4) {
                        let max = host.living(e).and_then(|l| l.attribute_base(host, "minecraft:max_health"));
                        boss = kuudra_cube(boss, (e, max));
                    }
                }
                Some("minecraft:armor_stand") => {
                    let Some(name) = e.custom_name(host).ok().flatten() else { continue };
                    let name = crate::text::strip_codes(&crate::text::raw(&name));
                    if pile_percent(&name).is_some() {
                        if let Some(at) = e.position(host) {
                            self.piles.push((at.map(|v| v.floor() as i32), name));
                        }
                    } else if let Some((build, builders)) = build_progress(&name).filter(|_| self.phase == 2) {
                        (self.build, self.builders) = (build, builders);
                    } else if self.phase == 1 && name == "✓ SUPPLIES RECEIVED ✓" {
                        if let Some(spot) = e.position(host).and_then(|p| received(p[0], p[2])) {
                            self.filled[spot as usize] = true;
                        }
                    }
                }
                _ => {}
            }
        }
        // Keep the last one seen if it is out of sight for a moment.
        if let Some((e, _)) = boss {
            self.boss = Some((e, health(host, e).unwrap_or(0.0)));
        }
    }

    /// The lines of the "kuudra", "build" and "fresh" HUD boxes.
    pub fn lines(&self, name: &str, island: Island, now: Instant) -> Vec<Line> {
        if island != Island::Kuudra {
            return Vec::new();
        }
        let shade = |n: u32, steps: [u32; 3]| match n {
            n if n >= steps[2] => GREEN,
            n if n >= steps[1] => 0xFFFFFF55,
            n if n >= steps[0] => 0xFFFFAA00,
            _ => RED,
        };
        let helpers = |n: u32| match n {
            3.. => GREEN,
            2 => 0xFFFFFF55,
            _ => RED,
        };
        match name {
            "kuudra" => self.boss.filter(|b| b.1 > 0.0).map_or(Vec::new(), |(_, hp)| {
                let (text, color) = health_text(hp, self.tier, self.on("k-scaled"));
                vec![vec![("Kuudra ".into(), ACCENT), (text, color)]]
            }),
            "build" if self.phase == 2 => {
                let freshers = self.fresh_left(now).count() as u32;
                let row = |label: &str, value: String, color| vec![(label.to_string(), ACCENT), (value, color)];
                vec![
                    row("Freshers: ", freshers.to_string(), helpers(freshers)),
                    row("Builders: ", self.builders.to_string(), helpers(self.builders)),
                    row("Build: ", format!("{}%", self.build), shade(self.build, [25, 50, 75])),
                ]
            }
            "fresh" if self.phase == 2 => self
                .fresh_left(now)
                .map(|(who, left)| vec![(format!("{who} "), 0xFFFFAA00), (format!("{left:.1}s"), WHITE)])
                .collect(),
            _ => Vec::new(),
        }
    }

    /// `feet` is the player's position this frame.
    pub fn draw(&self, host: &dyn ClientHost, out: &mut dyn WorldDrawContext, feet: Option<[f64; 3]>) {
        let mut lines = Vec::new();
        let mut quads = Vec::new();
        if let Some((boss, hp)) = self.boss.filter(|b| b.1 > 0.0) {
            if let Some([min, max]) = boss.bounding_box(host).filter(|_| self.on("k-box")) {
                draw::mob_far(min, max, RED, &mut lines);
            }
            if let (Some([x, y, z]), Some([yaw, pitch]), true) =
                (boss.position(host), boss.rotation(host), self.on("k-hp"))
            {
                // Thirteen blocks in front of its face.
                let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
                let look = [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()];
                let at = [x + look[0] * 13.0, y + look[1] * 13.0 + 10.0, z + look[2] * 13.0];
                let (text, color) = health_text(hp, self.tier, self.on("k-scaled"));
                let text = Text::literal(&format!("{}{text}", code(color)));
                let _ = out.name_tag(at, &text, NameTagOptions::new(true, true, 0xF0).with_scale(0.1));
            }
        }
        if self.phase == 1 {
            self.draw_supplies(out, &mut lines);
            if let Some(feet) = feet {
                self.draw_pearls(out, feet, &mut lines, &mut quads);
            }
        }
        if self.phase == 2 && self.on("k-piles") {
            for (at, name) in &self.piles {
                beacon(out, *at, RED, name, &mut lines);
            }
        }
        if !lines.is_empty() {
            let _ = out.lines(&lines);
        }
        if !quads.is_empty() {
            let _ = out.quads(&quads);
        }
    }

    fn draw_supplies(&self, out: &mut dyn WorldDrawContext, lines: &mut Vec<WorldLine>) {
        if self.on("k-drop") {
            for spot in Spot::ALL {
                if let Some(at) = spot.drop_off().filter(|_| !self.filled[spot as usize]) {
                    let color = if self.missing == Some(spot) { GREEN } else { RED };
                    beacon(out, at, color, "Place Here!", lines);
                }
            }
        }
        if self.on("k-pickup") {
            for (_, at) in &self.giants {
                beacon(out, *at, draw::GOLD, "Pick Up!", lines);
            }
        }
        if self.on("k-names") {
            for spot in Spot::ALL {
                draw::tag_far(out, draw::middle(spot.pickup()), spot.name());
            }
        }
    }

    fn draw_pearls(
        &self,
        out: &mut dyn WorldDrawContext,
        feet: [f64; 3],
        lines: &mut Vec<WorldLine>,
        quads: &mut Vec<WorldQuad>,
    ) {
        let (preset, aim) = (self.on("k-pearls"), self.on("k-pearl-aim"));
        if !preset && !aim {
            return;
        }
        let near_only = self.on("k-pearl-near");
        for (i, lineup) in pearls::ordered(feet.map(|v| v.floor() as i32)).into_iter().enumerate() {
            if preset {
                for &from in lineup.from {
                    draw::cube_far(from, lineup.color, lines);
                }
            }
            if near_only && i > 0 {
                continue;
            }
            for &target in lineup.to.iter().filter(|t| pearls::shown(lineup, **t, self.missing)) {
                if preset {
                    let min = target.map(f64::from);
                    solid(min, min.map(|v| v + 1.0), lineup.color, quads);
                }
            }
            // A double pearl goes to whichever spot is missing.
            let goal = if lineup.supply == Spot::Square { self.missing } else { Some(lineup.supply) };
            let Some(drop) = goal.and_then(Spot::drop_off).filter(|_| aim) else { continue };
            draw::cube_far([drop[0], drop[1] + 1, drop[2]], draw::PURPLE, lines);
            let Some(throw) = pearls::throw(feet, drop) else { continue };
            for (at, ticks) in [throw.high, throw.flat].into_iter().flatten() {
                solid(at.map(|v| v - 0.06), at.map(|v| v + 0.06), draw::PURPLE, quads);
                let text = Text::literal(&format!("{ticks}t"));
                let _ = out.name_tag(at, &text, NameTagOptions::new(true, false, 0xF0).with_scale(0.012));
            }
        }
    }
}

/// The nearest formatting code, for a name tag's colour.
fn code(color: u32) -> &'static str {
    match color {
        0xFF55FF55 => "§a",
        0xFF00AA00 => "§2",
        0xFFFFFF55 => "§e",
        0xFFFFAA00 => "§6",
        0xFFFF5555 => "§c",
        _ => "§4",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_after_a_party_name_is_left_off() {
        for sign in ["ቾ", "⚒"] {
            assert_eq!(parse(&format!("Party > [MVP+] Bob {sign}: FRESH")), Some(Said::Fresh("Bob")));
            assert_eq!(parse(&format!("Party > Bob {sign}: No X!")), Some(Said::Missing(Spot::X)));
        }
    }

    #[test]
    fn reads_chat_lines() {
        assert_eq!(parse("[NPC] Elle: OMG! Great work collecting my supplies!"), Some(Said::Phase(2)));
        assert_eq!(parse("[NPC] Elle: Not again!"), Some(Said::Crates));
        assert_eq!(parse("Party > [MVP+] Al_1: FRESH"), Some(Said::Fresh("Al_1")));
        assert_eq!(parse("Party > Bo: No xCannon!"), Some(Said::Missing(Spot::XCannon)));
        assert_eq!(parse("Party > Bo: NoX!"), Some(Said::Missing(Spot::X)));
        assert_eq!(
            parse("[VIP] Cy recovered one of Elle's supplies! (3/6)"),
            Some(Said::Supply { name: "Cy", count: "3/6" })
        );
        for other in [
            "Party > Bo: FRESH now",
            "Party > Bo: No idea!",
            "Guild > Bo: FRESH",
            "Party > Troll: Bo recovered one of Elle's supplies! (1/6)",
            "[NPC] Elle: Hello",
        ] {
            assert_eq!(parse(other), None, "{other}");
        }
    }

    #[test]
    fn pile_and_build_names() {
        assert_eq!(pile_percent("PROGRESS: 45%"), Some(45));
        assert_eq!(pile_percent("PROGRESS: COMPLETE"), None);
        assert_eq!(build_progress("Building Progress 93% (2 Players Helping)"), Some((93, 2)));
        assert_eq!(build_progress("Building Progress"), None);
        assert_eq!(received(-98.5, -112.5), Some(Spot::Shop));
        assert_eq!(received(-94.0, -106.0), Some(Spot::Triangle));
        assert_eq!(received(0.0, 0.0), None);
        assert_eq!(crate_block([-100.0, 70.0, -100.0], -130.0), [-96, 73, -100]);
    }

    #[test]
    fn the_cube_with_kuudras_health_wins() {
        let pick = |cubes: &[(u8, Option<f64>)]| {
            cubes.iter().fold(None, |kept, &cube| kuudra_cube(kept, cube)).map(|c| c.0)
        };
        let (boss, other) = (Some(100_000.0), Some(1024.0));
        assert_eq!(pick(&[(1, boss), (2, other)]), Some(1));
        assert_eq!(pick(&[(1, other), (2, boss), (3, None)]), Some(2));
        // None has it: the last one, as before.
        assert_eq!(pick(&[(1, None), (2, other)]), Some(2));
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn health_words() {
        assert_eq!(health_text(99_975.0, 5, true), ("99.97K/100k❤".into(), 0xFF55FF55));
        assert_eq!(health_text(25_000.0, 5, true), ("240.00M/240M❤".into(), 0xFFFF5555));
        assert_eq!(health_text(12_500.0, 5, true).0, "120.00M/240M❤");
        assert_eq!(health_text(12_500.0, 5, false).0, "12.50K/100k❤");
        assert_eq!(health_text(12_500.0, 4, true).0, "12.50K/100k❤");
    }

    fn at(spot: Spot) -> [f64; 2] {
        let [x, _, z] = spot.pickup();
        [f64::from(x), f64::from(z)]
    }

    #[test]
    fn pre_spots_and_missing_crates() {
        assert_eq!(pre_spot([-67, 77, -122]), Some(Spot::Triangle));
        assert_eq!(pre_spot([-142, 77, -122]), Some(Spot::X));
        assert_eq!(pre_spot([-100, 78, -106]), None);
        use Spot::*;
        for (pre, second) in [(Triangle, Some(Shop)), (X, Some(XCannon)), (Slash, Some(Square)), (Equals, None)] {
            assert_eq!(missing_crate(pre, &[]), Some(pre));
            assert_eq!(missing_crate(pre, &[at(pre)]), second);
            if let Some(second) = second {
                assert_eq!(missing_crate(pre, &[at(pre), at(second)]), None);
                assert_eq!(missing_crate(pre, &[at(second)]), Some(pre));
            }
        }
    }

    #[test]
    fn crate_priority_table() {
        use Spot::*;
        // Rows: missing. Columns: pre at Triangle, X, Equals, Slash.
        let cannon = "Go X Cannon";
        let pull = "Pull Square. Next: collect Shop";
        for (missing, row) in [
            (Shop, [cannon, cannon, "Go Square, place on Shop", "Go Square, place on Shop"]),
            (Triangle, [pull, cannon, cannon, "Go Square, place on Triangle"]),
            (Equals, [cannon, cannon, pull, "Go Square, place on Equals"]),
            (Slash, ["Go Square, place on Slash", cannon, cannon, pull]),
            (Square, ["Go Shop", cannon, "Go Shop", cannon]),
            (XCannon, ["Go Shop", "Go Square, place on X Cannon", "Go Shop", "Go Square, place on X Cannon"]),
            (X, [cannon, pull, cannon, "Go Square, place on X"]),
        ] {
            for (pre, text) in [Triangle, X, Equals, Slash].into_iter().zip(row) {
                assert_eq!(priority(missing, pre, false), Some(text), "{missing:?} {pre:?}");
            }
            assert_eq!(priority(missing, Shop, false), None);
        }
        assert_eq!(priority(Triangle, Equals, true), Some("Go Shop"));
        assert_eq!(priority(Equals, Triangle, true), Some("Go Shop"));
        assert_eq!(priority(Slash, Equals, true), Some("Go Shop"));
        assert_eq!(priority(X, Equals, true), Some("Go Shop"));
        assert_eq!(priority(X, X, true), Some("Pull Square and X Cannon. Next: collect Shop"));
        assert_eq!(priority(Triangle, X, true), Some(cannon));
    }

    #[test]
    fn a_run_from_chat() {
        let mut k = Kuudra::default();
        let t = Instant::now();
        let sec = |s| t + Duration::from_secs(s);
        k.toggle("k-crate");
        let say = |k: &mut Kuudra, m: &str, s| k.chat(m, "Me", Some([-67, 77, -122]), sec(s));
        assert_eq!(say(&mut k, "[NPC] Elle: Head over to the main platform, I will join you when I get a bite!", 0).lines.len(), 1);
        say(&mut k, "[NPC] Elle: Okay adventurers, I will go and fish up Kuudra!", 1);
        let news = say(&mut k, "[NPC] Elle: Not again!", 2);
        assert_eq!(news.alert.as_deref(), Some("No Triangle! Pull Square. Next: collect Shop"));
        assert_eq!(news.lines.len(), 2);
        // The same from a teammate says nothing new.
        assert!(say(&mut k, "Party > Bo: No Triangle!", 3).alert.is_none());
        assert_eq!(say(&mut k, "Party > Bo: No Shop!", 4).alert.as_deref(), Some("Go X Cannon"));
        let supply = say(&mut k, "Bo recovered one of Elle's supplies! (1/6)", 11);
        assert_eq!(supply.lines, [prefixed("Bo recovered a supply in 10.00s (1/6)", "green")]);
        k.leave();
        assert!(k.on("k-crate") && k.phase == 0 && k.tier == 0 && k.pre.is_none() && k.missing.is_none());
    }

    #[test]
    fn fresh_timers_build_box_and_one_stun_alert() {
        let mut k = Kuudra::default();
        let t = Instant::now();
        let sec = |s| t + Duration::from_secs(s);
        k.chat("[NPC] Elle: OMG! Great work collecting my supplies!", "Me", None, t);
        k.chat("Your Fresh Tools Perk bonus doubles your building speed for the next 10 seconds!", "Me", None, t);
        k.chat("Party > Bo: FRESH", "Me", None, sec(5));
        let fresh = k.lines("fresh", Island::Kuudra, sec(7));
        assert_eq!(fresh.len(), 2);
        assert_eq!((fresh[0][0].0.as_str(), fresh[0][1].0.as_str()), ("Me ", "3.0s"));
        assert_eq!(k.lines("fresh", Island::Kuudra, sec(10)).len(), 1);
        assert!(k.lines("fresh", Island::Hub, sec(7)).is_empty());
        assert_eq!(k.lines("build", Island::Kuudra, sec(7))[0][1].0, "2");
        (k.tier, k.build) = (3, 92);
        assert_eq!(k.stun(), None);
        k.build = 93;
        assert_eq!(k.stun(), Some("Go to stun"));
        assert_eq!(k.stun(), None);
        k.leave();
        (k.tier, k.phase, k.build) = (2, 2, 99);
        assert_eq!(k.stun(), None);
    }

    #[test]
    fn switches_and_perks() {
        let mut k = Kuudra::default();
        assert!(k.on("k-box") && !k.on("k-crate") && k.serialize().is_empty());
        k.toggle("k-box");
        k.toggle("k-crate");
        let mut other = Kuudra::default();
        other.load(&k.serialize());
        assert_eq!(other.on, k.on);
        assert!(unused_perk("Human Cannonball III", false) && !unused_perk("Human Cannonball III", true));
        assert!(unused_perk("Elle's Pickaxe", true) && unused_perk("Bomberman II", true));
        assert!(!unused_perk("Ballista Mechanic", false));
    }
}
