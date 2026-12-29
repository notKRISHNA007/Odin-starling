//! Boss fight helpers, ported from Odin: Arrow Align, Spirit Bear, Wither
//! Dragons, King Relics, Blood Camp and terminal progress. Display only.
use crate::data::BLOOD_MOBS;
use crate::draw::{self, AQUA, GOLD, GREEN, RED};
use crate::text::{raw, strip_codes};
use crate::ui::{ACCENT, Line, WHITE};
use mod_api::{ClientHost, EntityRef, LevelRef, Tag, WorldDrawContext, WorldLine};
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub struct Config {
    pub align: bool,
    pub bear: bool,
    pub dragons: bool,
    pub relics: bool,
    pub camp: bool,
    pub terms: bool,
    /// Boxes on F7 terminals, devices and levers not yet done.
    pub inactive: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self { align: true, bear: true, dragons: true, relics: true, camp: true, terms: true, inactive: false }
    }
}

/// Arrow rotations by column; -1 is an empty spot.
const ALIGN: [[i8; 25]; 9] = [
    [7, 7, -1, -1, -1, 1, -1, -1, -1, -1, 1, 3, 3, 3, 3, -1, -1, -1, -1, 1, -1, -1, -1, 7, 1],
    [-1, -1, 7, 7, 5, -1, 7, 1, -1, 5, -1, -1, -1, -1, -1, -1, 7, 5, -1, 1, -1, -1, 7, 7, 1],
    [7, 7, -1, -1, -1, 1, -1, -1, -1, -1, 1, 3, -1, 7, 5, -1, -1, -1, -1, 5, -1, -1, -1, 3, 3],
    [5, 3, 3, 3, -1, 5, -1, -1, -1, -1, 7, 7, -1, -1, -1, 1, -1, -1, -1, -1, 1, 3, 3, 3, -1],
    [5, 3, 3, 3, 3, 5, -1, -1, -1, 1, 7, 7, -1, -1, 1, -1, -1, -1, -1, 1, -1, 7, 7, 7, 1],
    [7, 7, 7, 7, -1, 1, -1, -1, -1, -1, 1, 3, 3, 3, 3, -1, -1, -1, -1, 1, -1, 7, 7, 7, 1],
    [-1, -1, -1, -1, -1, 1, -1, 1, -1, 1, 1, -1, 1, -1, 1, 1, -1, 1, -1, 1, -1, -1, -1, -1, -1],
    [-1, -1, -1, -1, -1, 1, 3, 3, 3, 3, -1, -1, -1, -1, 1, 7, 7, 7, 7, 1, -1, -1, -1, -1, -1],
    [-1, -1, -1, -1, -1, -1, 1, -1, 1, -1, 7, 1, 7, 1, 3, 1, -1, 1, -1, 1, -1, -1, -1, -1, -1],
];

/// Clicks each frame still needs, if the frames match a known board.
fn align_clicks(frames: &[i8; 25]) -> Option<[u8; 25]> {
    let board = ALIGN.iter().find(|a| a.iter().zip(frames).all(|(&a, &f)| (a < 0) == (f < 0)))?;
    Some(std::array::from_fn(|i| if board[i] < 0 { 0 } else { (8 + board[i] - frames[i]) as u8 % 8 }))
}

const BEAR_F4: [[i32; 2]; 25] = [
    [-3, 33], [-9, 31], [-16, 26], [-20, 20], [-23, 13], [-24, 6], [-24, 0], [-22, -7], [-18, -13],
    [-12, -19], [-5, -22], [1, -24], [8, -24], [14, -23], [21, -19], [27, -14], [31, -8], [33, -1],
    [34, 5], [33, 12], [31, 19], [27, 25], [20, 30], [14, 33], [7, 34],
];
const BEAR_M4: [[i32; 2]; 30] = [
    [-2, 33], [-7, 32], [-13, 28], [-17, 24], [-21, 18], [-23, 13], [-24, 7], [-24, 2], [-23, -4],
    [-21, -9], [-17, -14], [-12, -19], [-6, -22], [-1, -23], [5, -24], [10, -24], [16, -22], [21, -19],
    [27, -15], [30, -10], [32, -5], [34, 1], [34, 7], [33, 12], [31, 18], [28, 23], [23, 28],
    [18, 31], [12, 33], [7, 34],
];

struct Dragon {
    name: &'static str,
    color: u32,
    spawn: [i32; 3],
    /// Where its flames start, x and z.
    flames: [f64; 2],
    min: [f64; 3],
    max: [f64; 3],
}

const DRAGONS: [Dragon; 5] = [
    Dragon { name: "Red", color: RED, spawn: [27, 14, 59], flames: [27.0, 59.0], min: [14.5, 13.0, 45.5], max: [39.5, 28.0, 70.5] },
    Dragon { name: "Orange", color: draw::ORANGE, spawn: [85, 14, 56], flames: [85.0, 56.0], min: [72.0, 8.0, 47.0], max: [102.0, 28.0, 77.0] },
    Dragon { name: "Green", color: GREEN, spawn: [27, 14, 94], flames: [26.0, 94.0], min: [7.0, 8.0, 80.0], max: [37.0, 28.0, 110.0] },
    Dragon { name: "Blue", color: AQUA, spawn: [84, 14, 94], flames: [85.0, 94.0], min: [71.5, 13.0, 82.5], max: [96.5, 26.0, 107.5] },
    Dragon { name: "Purple", color: draw::PURPLE, spawn: [56, 14, 125], flames: [56.0, 125.0], min: [45.5, 13.0, 113.5], max: [68.5, 23.0, 136.5] },
];

/// Item id, name, cauldron and colour of each King Relic.
const RELICS: [(&str, &str, [i32; 3], u32); 5] = [
    ("GREEN_KING_RELIC", "Green", [49, 7, 44], GREEN),
    ("PURPLE_KING_RELIC", "Purple", [54, 7, 41], draw::PURPLE),
    ("BLUE_KING_RELIC", "Blue", [59, 7, 44], draw::BLUE),
    ("ORANGE_KING_RELIC", "Orange", [57, 7, 42], draw::ORANGE),
    ("RED_KING_RELIC", "Red", [51, 7, 42], RED),
];

/// The Watcher's first lines; mobs move 410 ticks later.
const WATCHER: [&str; 9] = [
    "Congratulations, you made it through the Entrance.",
    "Ah, you've finally arrived.",
    "Ah, we meet again...",
    "So you made it this far... interesting.",
    "You've managed to scratch and claw your way here, eh?",
    "I'm starting to get tired of seeing you around here...",
    "Oh.. hello?",
    "Things feel a little more roomy now, eh?",
    "Ah, we meet again. As I foresaw...",
];
const MOVE_SECONDS: f32 = 20.5;

/// An armor stand in the blood room.
struct Mob {
    entity: EntityRef,
    seen: [f64; 3],
    /// Whether it wears a blood mob's head, once that is known.
    blood: Option<bool>,
    /// Ticks it has moved without showing a head.
    tries: u32,
    /// Where and when it started moving.
    start: Option<([f64; 3], Instant, bool)>,
}

/// Where a mob will stop: the first ones travel further.
fn endpoint(start: [f64; 3], now: [f64; 3], first: bool) -> [f64; 3] {
    let d: [f64; 3] = std::array::from_fn(|i| now[i] - start[i]);
    let length = d.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length == 0.0 {
        return start;
    }
    let reach = if first { 16.1 } else { 11.9 };
    std::array::from_fn(|i| start[i] + d[i] / length * reach)
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Whether a known texture is anywhere in a head item's data.
fn has_blood_head(tag: &Tag) -> bool {
    match tag {
        Tag::String(s) => BLOOD_MOBS.contains(&fnv(&s.to_string_lossy())),
        Tag::List(list) => list.iter().any(has_blood_head),
        Tag::Compound(c) => c.values().any(has_blood_head),
        _ => false,
    }
}

/// A spawned dragon: which one, and since when.
struct Alive {
    entity: EntityRef,
    dragon: usize,
    since: Instant,
}

/// The dragon whose spawn box holds `at`.
fn dragon_at(at: [f64; 3]) -> Option<usize> {
    DRAGONS.iter().position(|d| (0..3).all(|i| (d.min[i]..=d.max[i]).contains(&at[i])))
}

/// The relic cauldron at `pos`.
fn cauldron(pos: [i32; 3]) -> Option<usize> {
    RELICS.iter().position(|r| r.2 == pos)
}

#[derive(Default)]
pub struct Boss {
    pub config: Config,
    align: Vec<([i32; 3], u8)>,
    /// Frames clicked lately: slot, how it should be turned now, when.
    turned: Vec<(usize, u8, Instant)>,
    bear_kills: usize,
    bear_at: Option<Instant>,
    spawning: [Option<Instant>; 5],
    flames: [u32; 5],
    health: Vec<(EntityRef, [f64; 3], f32)>,
    relic: Option<usize>,
    /// A tap on the relic's cauldron: which, the seconds taken, and when.
    tapped: Option<(usize, f32, Instant)>,
    /// Relics the server took, taken by the caller.
    pub placed_in: Vec<(&'static str, f32)>,
    /// When the relic was first in the ninth slot; `None` again once placed.
    picked: Option<Instant>,
    placed: bool,
    alive: Vec<Alive>,
    /// Chat lines for the player only, taken by the caller.
    pub notes: Vec<String>,
    /// How long each dragon that died was alive, taken by the caller.
    pub lived: Vec<(&'static str, f32)>,
    watcher: Option<Instant>,
    later_spawns: bool,
    mobs: Vec<Mob>,
    camp: Vec<([f64; 3], f32)>,
    terms: Option<(u32, u32)>,
    inactive: Vec<(&'static str, [f64; 3])>,
    gate: bool,
    floor: String,
    in_boss: bool,
}

/// What the boss helpers need to know each tick.
pub struct Now<'a> {
    /// Server time, which every countdown and time here runs on.
    pub server: Instant,
    pub at: [f64; 3],
    pub floor: &'a str,
    pub in_boss: bool,
    /// The player is in the blood room.
    pub blood: bool,
    /// Item id in the ninth hotbar slot, where Hypixel puts the relic.
    pub ninth: &'a str,
    pub ticks: u32,
}

fn entities(host: &dyn ClientHost, level: LevelRef, min: [f64; 3], max: [f64; 3], wanted: &str) -> Vec<EntityRef> {
    let mut out = Vec::new();
    let _ = level.visit_entities_in(host, min, max, &mut |e| {
        if e.kind(host).and_then(|k| k.id(host)).is_some_and(|id| id == wanted) {
            out.push(e);
        }
        ControlFlow::Continue(())
    });
    out
}

/// A frame holding an arrow: its block and rotation.
fn frame(host: &dyn ClientHost, e: EntityRef) -> Option<([i32; 3], i8)> {
    let nbt = e.client_nbt(host)?;
    let Some(Tag::Compound(item)) = nbt.get(&"Item".into()) else { return None };
    let Some(Tag::String(id)) = item.get(&"id".into()) else { return None };
    if id.to_string_lossy() != "minecraft:arrow" {
        return None;
    }
    let turned = match nbt.get(&"ItemRotation".into()) {
        Some(Tag::Byte(v)) => *v,
        _ => 0,
    };
    let at = match nbt.get(&"block_pos".into()) {
        Some(Tag::IntArray(p)) if p.len() == 3 => [p[0], p[1], p[2]],
        _ => e.position(host)?.map(|v| v.floor() as i32),
    };
    Some((at, turned))
}

/// A frame's place in the device's grid of 5 by 5.
fn frame_slot([x, y, z]: [i32; 3]) -> Option<usize> {
    let (dy, dz) = (y - 120, z - 75);
    (x == -2 && (0..5).contains(&dy) && (0..5).contains(&dz)).then(|| (dy + dz * 5) as usize)
}

/// How each arrow of the device is turned, -1 where there is none.
fn read_frames(host: &dyn ClientHost, level: LevelRef) -> [i8; 25] {
    let mut frames = [-1i8; 25];
    for e in entities(host, level, [-3.0, 119.0, 74.0], [0.0, 126.0, 81.0], "minecraft:item_frame") {
        let Some((at, turned)) = frame(host, e) else { continue };
        if let Some(i) = frame_slot(at) {
            frames[i] = turned.rem_euclid(8);
        }
    }
    frames
}

/// What a stand's name marks as still to do, and the box for it: its lowest
/// corner. Odin's names and offsets.
fn still_to_do(name: &str, [x, y, z]: [f64; 3]) -> Option<(&'static str, [f64; 3])> {
    Some(match name {
        "Inactive Terminal" => ("Terminal", [x - 0.5, y, z - 0.5]),
        "Inactive" => ("Device", [x.floor(), y + 1.5, z.floor()]),
        "Not Activated" => ("Lever", [x - 0.5, y + 2.0, z - 0.5]),
        _ => return None,
    })
}

/// Another entity's health is only in the client's copy of its data.
fn health_of(host: &dyn ClientHost, e: EntityRef) -> Option<f32> {
    match e.client_nbt(host)?.get(&"Health".into()) {
        Some(Tag::Float(bits)) => Some(f32::from_bits(*bits)),
        _ => None,
    }
}

/// `None` until the stand has a head item.
fn blood_mob(host: &dyn ClientHost, e: EntityRef) -> Option<bool> {
    let nbt = e.client_nbt(host)?;
    let Some(Tag::Compound(equipment)) = nbt.get(&"equipment".into()) else { return None };
    equipment.get(&"head".into()).map(has_blood_head)
}

impl Boss {
    pub fn leave(&mut self) {
        *self = Self { config: self.config, ..Default::default() };
    }

    /// Whether `flame` has any use for particles now.
    pub fn wants_flames(&self) -> bool {
        self.config.dragons && self.m7()
    }

    fn m7(&self) -> bool {
        self.in_boss && self.floor == "M7"
    }

    /// Every tick in a dungeon. Returns an alert to show.
    pub fn tick(&mut self, host: &dyn ClientHost, level: LevelRef, now: &Now) -> Option<String> {
        now.floor.clone_into(&mut self.floor);
        self.in_boss = now.in_boss;
        let at = now.at;
        if now.ticks % 4 == 0 {
            self.align.clear();
            let near = at[0].powi(2) + (at[1] - 120.0).powi(2) + (at[2] - 77.0).powi(2) <= 200.0;
            if self.config.align && near && now.in_boss && matches!(now.floor, "F7" | "M7") {
                self.read_align(host, level);
            }
        }
        // The dragon arena is the bottom of the boss room.
        let arena = self.m7() && at[1] < 45.0;
        if now.ticks % 10 == 0 {
            self.health.clear();
            let mut seen: Vec<(EntityRef, [f64; 3], f32)> = Vec::new();
            if self.config.dragons && arena {
                for e in entities(host, level, [0.0, 0.0, 30.0], [120.0, 60.0, 150.0], "minecraft:ender_dragon") {
                    if let (Some(p), Some(health)) = (e.position(host), health_of(host, e)) {
                        seen.push((e, p, health));
                    }
                }
            }
            for (e, p, health) in seen {
                if health > 0.0 {
                    self.health.push((e, p, health));
                }
                self.dragon(e, p, health, now.server);
            }
        } else if now.ticks % 2 == 0 {
            self.poll(|e| e.position(host), |e| health_of(host, e), now.server);
        }
        if now.ticks % 10 == 5 {
            self.inactive.clear();
            // The Goldor phase is the only one this high up.
            let goldor = now.in_boss && matches!(now.floor, "F7" | "M7") && (100.0..160.0).contains(&at[1]);
            if self.config.inactive && goldor {
                for e in entities(host, level, [-10.0, 100.0, 20.0], [130.0, 160.0, 150.0], "minecraft:armor_stand") {
                    let Some(name) = e.custom_name(host).ok().flatten() else { continue };
                    let name = strip_codes(&raw(&name));
                    if let Some(p) = e.position(host) {
                        self.inactive.extend(still_to_do(&name, p));
                    }
                }
            }
        }
        self.relic = RELICS.iter().position(|r| r.0 == now.ninth).filter(|_| arena);
        if self.relic.is_some() && !self.placed {
            self.picked.get_or_insert(now.server);
        }
        self.confirm(now.ninth, now.server);
        if self.config.camp && !now.in_boss {
            self.track(host, level, at, now.blood, now.server);
        } else {
            self.mobs.clear();
            self.camp.clear();
        }
        self.due(now.server)
    }

    /// Notes a dragon that appeared after its flames, and how long it lived.
    fn dragon(&mut self, entity: EntityRef, at: [f64; 3], health: f32, now: Instant) {
        if let Some(i) = self.alive.iter().position(|a| a.entity == entity) {
            if health <= 0.0 {
                let a = self.alive.remove(i);
                let lived = now.saturating_duration_since(a.since).as_secs_f32();
                self.notes.push(format!("{} dragon was alive for {lived:.1}s", DRAGONS[a.dragon].name));
                self.lived.push((DRAGONS[a.dragon].name, lived));
                // A dead body stays a while, so it must not count as new.
                self.spawning[a.dragon] = None;
            }
            return;
        }
        let Some(dragon) = dragon_at(at).filter(|_| health > 0.0) else { return };
        // Flames come about five seconds before the dragon.
        let due = self.spawning[dragon].is_some_and(|t| (4.0..15.0).contains(&now.saturating_duration_since(t).as_secs_f32()));
        if due && self.alive.iter().all(|a| a.dragon != dragon) {
            self.alive.push(Alive { entity, dragon, since: now });
            self.notes.push(format!("{} dragon spawned", DRAGONS[dragon].name));
        }
    }

    /// Between the searches only the dragons known to be alive are read, so
    /// that their times are exact and their health tags keep up.
    fn poll(&mut self, position: impl Fn(EntityRef) -> Option<[f64; 3]>, health: impl Fn(EntityRef) -> Option<f32>, now: Instant) {
        // Backwards: a dragon that goes is taken out of the list.
        for i in (0..self.alive.len()).rev() {
            let entity = self.alive[i].entity;
            let Some(at) = position(entity) else {
                self.alive.remove(i);
                self.health.retain(|h| h.0 != entity);
                continue;
            };
            let Some(health) = health(entity) else { continue };
            self.health.retain(|h| h.0 != entity);
            if health > 0.0 {
                self.health.push((entity, at, health));
            }
            self.dragon(entity, at, health, now);
        }
    }

    /// The block right-clicked. A tap on the carried relic's cauldron counts
    /// once the server takes the relic.
    pub fn place(&mut self, pos: [i32; 3], now: Instant) {
        let Some(i) = cauldron(pos).filter(|i| self.config.relics && self.relic == Some(*i)) else { return };
        let Some(from) = self.picked else { return };
        self.tapped = Some((i, now.saturating_duration_since(from).as_secs_f32(), now));
    }

    /// Writes the tapped relic's time when it has left the ninth slot in time.
    fn confirm(&mut self, ninth: &str, now: Instant) {
        let Some((i, secs, at)) = self.tapped else { return };
        if now.saturating_duration_since(at) > Duration::from_secs(2) {
            self.tapped = None;
        } else if ninth != RELICS[i].0 {
            self.tapped = None;
            self.picked = None;
            self.placed = true;
            self.notes.push(format!("{} relic placed in {secs:.2}s", RELICS[i].1));
            self.placed_in.push((RELICS[i].1, secs));
        }
    }

    /// Alerts from the last tick's flames and the Watcher's timer.
    fn due(&mut self, now: Instant) -> Option<String> {
        let mut spawning = Vec::new();
        for (i, count) in std::mem::take(&mut self.flames).into_iter().enumerate() {
            // Hypixel sends 20 at once. Stray flames come in ones and twos.
            if count >= 15 && self.spawning[i].is_none_or(|t| now.saturating_duration_since(t).as_secs() >= 10) {
                self.spawning[i] = Some(now);
                // One that died unseen must not stop the new one's messages.
                self.alive.retain(|a| a.dragon != i);
                spawning.push(DRAGONS[i].name);
            }
        }
        let mut alert = match spawning[..] {
            [] => None,
            [one] => Some(format!("{one} dragon is spawning!")),
            _ => Some(format!("{} dragons!", spawning.join(" + "))),
        };
        if self.watcher.is_some_and(|t| now.saturating_duration_since(t).as_secs_f32() >= MOVE_SECONDS) {
            self.watcher = None;
            if self.config.camp {
                alert.get_or_insert_with(|| "Kill Mobs".into());
            }
        }
        alert
    }

    fn read_align(&mut self, host: &dyn ClientHost, level: LevelRef) {
        self.show_clicks(&read_frames(host, level), Instant::now());
    }

    /// The device's frame a right click on `entity` turns, if it is one.
    pub fn frame_at(&self, host: &dyn ClientHost, entity: EntityRef) -> Option<[i32; 3]> {
        if !(self.in_boss && matches!(self.floor.as_str(), "F7" | "M7")) {
            return None;
        }
        frame(host, entity).map(|f| f.0).filter(|&at| frame_slot(at).is_some())
    }

    /// Whether a click on the frame at `at` may go through (Odin: one that needs
    /// no more turns takes none), then counts it if it does. `judge` is off with
    /// blocking off, and `sneaking` lets everything through.
    pub fn frame_click(&mut self, host: &dyn ClientHost, level: LevelRef, at: [i32; 3], judge: bool, sneaking: bool) -> bool {
        self.click(at, &read_frames(host, level), judge, sneaking, Instant::now())
    }

    fn click(&mut self, at: [i32; 3], frames: &[i8; 25], judge: bool, sneaking: bool, now: Instant) -> bool {
        let allowed = !judge || sneaking || self.may_turn(at, frames, now);
        if allowed {
            self.count_click(at, frames, now);
        }
        allowed
    }

    /// The server's answer comes late: a click sent in the last second counts.
    fn counted(&self, i: usize, now: Instant) -> Option<u8> {
        let sent = self.turned.iter().find(|t| t.0 == i && now.saturating_duration_since(t.2) < Duration::from_secs(1));
        sent.map(|t| t.1)
    }

    /// Changes nothing. Unsure: it may.
    fn may_turn(&self, at: [i32; 3], frames: &[i8; 25], now: Instant) -> bool {
        let Some(i) = frame_slot(at).filter(|&i| frames[i] >= 0) else { return true };
        let Some(clicks) = align_clicks(frames) else { return true };
        let target = (frames[i] as u8 + clicks[i]) % 8;
        self.counted(i, now).unwrap_or(frames[i] as u8) != target
    }

    /// Counts a click that is sent, and brings the numbers up to date with it.
    fn count_click(&mut self, at: [i32; 3], frames: &[i8; 25], now: Instant) {
        let Some(i) = frame_slot(at).filter(|&i| frames[i] >= 0) else { return };
        let turned = (self.counted(i, now).unwrap_or(frames[i] as u8) + 1) % 8;
        self.turned.retain(|t| t.0 != i);
        self.turned.push((i, turned, now));
        if self.config.align {
            self.show_clicks(frames, now);
        }
    }

    /// The numbers over the frames that still need turning.
    fn show_clicks(&mut self, frames: &[i8; 25], now: Instant) {
        let mut shown = *frames;
        for (i, f) in shown.iter_mut().enumerate().filter(|f| *f.1 >= 0) {
            *f = self.counted(i, now).map_or(*f, |t| t as i8);
        }
        let Some(clicks) = align_clicks(&shown) else { return };
        self.align = (0..25)
            .filter(|&i| clicks[i] > 0)
            .map(|i| ([-2, 120 + i as i32 % 5, 75 + i as i32 / 5], clicks[i]))
            .collect();
    }

    fn track(&mut self, host: &dyn ClientHost, level: LevelRef, at: [f64; 3], blood: bool, now: Instant) {
        // New stands are only looked for in the blood room.
        let stands = if blood {
            entities(host, level, at.map(|v| v - 24.0), at.map(|v| v + 24.0), "minecraft:armor_stand")
        } else {
            Vec::new()
        };
        self.follow(&stands, |e| e.position(host), |e| blood_mob(host, e), now);
    }

    /// Keeps every mob whose entity still exists, near or not, as Odin does.
    fn follow(
        &mut self,
        stands: &[EntityRef],
        position: impl Fn(EntityRef) -> Option<[f64; 3]>,
        head: impl Fn(EntityRef) -> Option<bool>,
        now: Instant,
    ) {
        for &entity in stands {
            if self.mobs.iter().all(|m| m.entity != entity) {
                if let Some(p) = position(entity) {
                    self.mobs.push(Mob { entity, seen: p, blood: None, tries: 0, start: None });
                }
            }
        }
        let (camp, later) = (&mut self.camp, self.later_spawns);
        camp.clear();
        self.mobs.retain_mut(|mob| {
            let Some(p) = position(mob.entity) else { return false };
            let moved = (0..3).any(|i| (p[i] - mob.seen[i]).abs() > 0.01);
            if moved && mob.blood.is_none() {
                // A stand with no head after 10 tries is asked less often.
                if mob.tries < 10 || mob.tries % 10 == 0 {
                    mob.blood = head(mob.entity);
                }
                mob.tries = mob.tries.saturating_add(1);
            }
            if moved && mob.start.is_none() && mob.blood == Some(true) {
                mob.start = Some((mob.seen, now, !later));
            }
            mob.seen = p;
            if let Some((start, since, first)) = mob.start {
                // Odin's defaults: spawn after 38 ticks plus 40 ms, 2 s more at first.
                let age = now.saturating_duration_since(since).as_secs_f32();
                let left = 1.94 + if first { 2.0 } else { 0.0 } - age;
                if left > -0.3 {
                    camp.push((endpoint(start, p, first), left));
                }
            }
            true
        });
    }

    /// Returns an alert, which also gets a sound.
    pub fn chat(&mut self, message: &str, own: Option<&str>, now: Instant) -> Option<String> {
        if let Some(said) = message.strip_prefix("[BOSS] The Watcher: ") {
            if WATCHER.contains(&said) {
                self.watcher = Some(now);
            } else if said == "Let's see how you can handle this." {
                self.later_spawns = true;
            }
        }
        if !self.config.terms {
            return None;
        }
        if message == "The gate has been destroyed!" {
            // A second gate line is the next section's: the old count is over.
            if self.gate {
                self.terms = None;
            }
            self.gate = true;
            return Some("Gate destroyed!".into());
        }
        if message == "The Core entrance is opening!" {
            self.terms = None;
            self.gate = false;
            return Some("Core is opening!".into());
        }
        let (name, rest) = message.split_once(' ')?;
        let rest = ["activated a ", "completed a "].iter().find_map(|p| rest.strip_prefix(p))?;
        let (what, count) = rest.split_once("! (")?;
        if !matches!(what, "terminal" | "lever" | "device") {
            return None;
        }
        let (done, total) = count.strip_suffix(')')?.split_once('/')?;
        let (done, total) = (done.parse().ok()?, total.parse().ok()?);
        // A new section starts from a low count again. The first count seen says
        // nothing: the gate may be this section's.
        if self.terms.is_some_and(|(d, _)| done < d) {
            self.gate = false;
        }
        self.terms = Some((done, total));
        (own == Some(name)).then(|| format!("{what} {done}/{total}"))
    }

    pub fn block_changed(&mut self, [x, y, z]: [i32; 3], old: &str, new: &str, now: Instant) {
        let lit = match (old, new) {
            ("coal_block", "sea_lantern") => true,
            ("sea_lantern", "coal_block") => false,
            _ => return,
        };
        let ring: &[[i32; 2]] = match self.floor.as_str() {
            "F4" => &BEAR_F4,
            "M4" => &BEAR_M4,
            _ => return,
        };
        if !self.in_boss || y != 77 || !ring.contains(&[x, z]) {
            return;
        }
        self.bear_kills =
            if lit { (self.bear_kills + 1).min(ring.len()) } else { self.bear_kills.saturating_sub(1) };
        // The last lantern starts the spawn, 68 ticks before the bear.
        if [x, z] == [7, 34] {
            self.bear_at = lit.then_some(now);
        }
    }

    /// A flame particle appeared. Dragons spawn from a burst around y 19.
    pub fn flame(&mut self, [x, y, z]: [f64; 3]) {
        if !self.config.dragons || !self.m7() || !(9.0..29.0).contains(&y) {
            return;
        }
        for (d, count) in DRAGONS.iter().zip(&mut self.flames) {
            if (x - d.flames[0]).abs() <= 9.0 && (z - d.flames[1]).abs() <= 9.0 {
                *count += 1;
            }
        }
    }

    /// Lines for the boss timer box.
    pub fn lines(&self, now: Instant) -> Vec<Line> {
        let age = |t: Instant| now.saturating_duration_since(t).as_secs_f32();
        let line = |label: &str, value: String| vec![(format!("{label} "), ACCENT), (value, WHITE)];
        let mut out = Vec::new();
        if self.config.bear && self.in_boss && matches!(self.floor.as_str(), "F4" | "M4") {
            let max = if self.floor == "M4" { 30 } else { 25 };
            let value = match self.bear_at.map(|t| 3.4 - age(t)) {
                Some(left) if left > 0.0 => format!("{left:.1}s"),
                Some(_) => "Alive!".into(),
                None => format!("{}/{max}", self.bear_kills),
            };
            out.push(line("Bear", value));
        }
        for (d, since) in DRAGONS.iter().zip(self.spawning) {
            let left = since.map_or(0.0, |t| 5.0 - age(t));
            if left > 0.0 {
                out.push(line(d.name, format!("{left:.1}s")));
            }
        }
        if let Some(since) = self.watcher.filter(|_| self.config.camp && !self.in_boss) {
            out.push(line("Watcher", format!("{:.1}s", (MOVE_SECONDS - age(since)).max(0.0))));
        }
        if let Some((done, total)) = self.terms.filter(|_| self.config.terms && self.in_boss) {
            let gate = if self.gate { ", gate open" } else { "" };
            out.push(line("Terms", format!("{done}/{total}{gate}")));
        }
        out
    }

    /// The dragon to hit next: the one whose flames came first.
    fn first_due(&self, now: Instant) -> Option<usize> {
        let due = self.spawning.iter().enumerate().filter_map(|(i, t)| Some((i, (*t)?)));
        due.filter(|d| now.saturating_duration_since(d.1).as_secs_f32() < 5.0).min_by_key(|d| d.1).map(|d| d.0)
    }

    /// Whether dragon `i` gets its box and its name. The box is where it must
    /// be killed, so it stays while the dragon lives.
    fn marks(&self, i: usize, now: Instant) -> (bool, bool) {
        let spawning = self.spawning[i].is_some_and(|t| now.saturating_duration_since(t).as_secs_f32() < 5.0);
        (spawning || self.alive.iter().any(|a| a.dragon == i), spawning)
    }

    pub fn draw(&self, draw: &mut dyn WorldDrawContext, eye: Option<[f64; 3]>, now: Instant) {
        let mut lines: Vec<WorldLine> = Vec::new();
        for &(label, min) in &self.inactive {
            let height = if label == "Terminal" { 2.0 } else { 1.0 };
            draw::outline_far(min, [min[0] + 1.0, min[1] + height, min[2] + 1.0], GOLD, &mut lines);
            draw::tag_far(draw, [min[0] + 0.5, min[1] + height + 0.3, min[2] + 0.5], label);
        }
        for &(at, clicks) in &self.align {
            let color = if clicks < 3 { "§a" } else if clicks < 5 { "§6" } else { "§c" };
            // A label sits half a block over its point: this puts it on the frame.
            let [x, y, z] = draw::middle(at);
            draw::tag_far(draw, [x, y - 0.4, z], &format!("{color}{clicks}"));
        }
        if self.config.dragons && self.m7() {
            for (i, d) in DRAGONS.iter().enumerate() {
                let (boxed, named) = self.marks(i, now);
                if boxed {
                    draw::mob_far(d.min, d.max, d.color, &mut lines);
                }
                if named {
                    draw::tag_far(draw, draw::middle(d.spawn), d.name);
                }
            }
            if let (Some(i), Some([x, y, z])) = (self.first_due(now), eye) {
                let d = &DRAGONS[i];
                draw::line([x, y - 0.3, z], draw::middle(d.spawn), d.color, &mut lines);
            }
            for &(_, [x, y, z], health) in &self.health {
                draw::tag_far(draw, [x, y + 1.0, z], &format!("{:.0}M", health / 1e6));
            }
        }
        if let Some((_, name, at, color)) = self.relic.filter(|_| self.config.relics).map(|i| RELICS[i]) {
            draw::cube_far(at, color, &mut lines);
            let mid = draw::middle(at);
            draw::line(mid, [mid[0], mid[1] + 30.0, mid[2]], color, &mut lines);
            draw::tag_far(draw, [mid[0], mid[1] + 1.5, mid[2]], name);
        }
        for &([x, y, z], left) in &self.camp {
            let color = if left > 1.5 { GREEN } else if left > 0.5 { GOLD } else if left > 0.0 { RED } else { AQUA };
            draw::outline_far([x - 0.5, y + 1.5, z - 0.5], [x + 0.5, y + 2.5, z + 0.5], color, &mut lines);
            draw::tag_far(draw, [x, y + 3.0, z], &format!("{:.1}s", left.max(0.0)));
        }
        if !lines.is_empty() {
            let _ = draw.lines(&lines);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relic_is_timed_once_the_server_takes_it() {
        let mut b = Boss { relic: Some(0), ..Default::default() };
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        b.picked = Some(t0);
        b.place(RELICS[1].2, t0);
        assert!(b.tapped.is_none());
        // Refused: the relic stays in the slot.
        b.place(RELICS[0].2, at(1000));
        b.confirm(RELICS[0].0, at(1200));
        b.confirm(RELICS[0].0, at(3200));
        b.confirm("", at(3400));
        assert!(b.notes.is_empty() && b.placed_in.is_empty());
        b.place(RELICS[0].2, at(4000));
        b.confirm(RELICS[0].0, at(4100));
        assert!(b.placed_in.is_empty());
        b.confirm("", at(4500));
        b.confirm("", at(4600));
        assert_eq!(b.placed_in, [("Green", 4.0)]);
        assert_eq!(b.notes, ["Green relic placed in 4.00s"]);
    }

    #[test]
    fn a_blood_mob_is_kept_while_it_exists() {
        let e = EntityRef::new(mod_api::WorldEpoch::new(1), 7);
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut b = Boss::default();
        b.follow(&[e], |_| Some([0.0; 3]), |_| Some(true), t0);
        b.follow(&[e], |_| Some([1.0, 0.0, 0.0]), |_| Some(true), at(100));
        // The player left: it is no longer among the stands searched.
        b.follow(&[], |_| Some([2.0, 0.0, 0.0]), |_| Some(true), at(1100));
        assert_eq!(b.camp.len(), 1);
        assert_eq!(b.camp[0].0, [16.1, 0.0, 0.0]);
        assert!((b.camp[0].1 - 2.94).abs() < 0.01);
        b.follow(&[], |_| None, |_| None, at(1200));
        assert!(b.mobs.is_empty() && b.camp.is_empty());
    }

    #[test]
    fn a_dragon_that_died_unseen_is_forgotten_at_its_next_spawn() {
        let mut b = Boss::default();
        let (e, at, t0) = (EntityRef::new(mod_api::WorldEpoch::new(1), 7), [27.0, 20.0, 59.0], Instant::now());
        let later = |s| t0 + Duration::from_secs(s);
        b.spawning[0] = Some(t0);
        b.dragon(e, at, 1.0, later(5));
        b.flames[0] = 20;
        b.due(later(60));
        b.dragon(EntityRef::new(mod_api::WorldEpoch::new(1), 8), at, 1.0, later(65));
        assert_eq!(b.notes, ["Red dragon spawned", "Red dragon spawned"]);
    }

    #[test]
    fn dragons_are_timed_from_spawn_to_death() {
        let mut b = Boss::default();
        let (e, at, t0) = (EntityRef::new(mod_api::WorldEpoch::new(1), 7), [27.0, 20.0, 59.0], Instant::now());
        let later = |s| t0 + std::time::Duration::from_secs(s);
        // Without flames first, it is not a spawn.
        b.dragon(e, at, 1.0, t0);
        assert!(b.notes.is_empty());
        b.spawning[0] = Some(t0);
        b.dragon(e, at, 1.0, later(5));
        b.dragon(e, at, 1.0, later(6));
        b.dragon(e, at, 0.0, later(9));
        b.dragon(e, at, 0.0, later(10));
        assert_eq!(b.notes, ["Red dragon spawned", "Red dragon was alive for 4.0s"]);
        assert_eq!(b.lived, [("Red", 4.0)]);
    }

    #[test]
    fn arrows_count_clicks_to_the_board() {
        // Each board is found by its shape, and solving it needs no clicks.
        for board in ALIGN {
            assert_eq!(align_clicks(&board), Some([0; 25]));
        }
        let mut frames = ALIGN[0];
        frames[0] = 5;
        frames[5] = 3;
        let clicks = align_clicks(&frames).unwrap();
        assert_eq!((clicks[0], clicks[5], clicks[1]), (2, 6, 0));
        assert!(align_clicks(&[-1; 25]).is_none());
    }

    #[test]
    fn an_arrow_that_is_right_takes_no_more_clicks() {
        let mut frames = ALIGN[0];
        let i = frames.iter().position(|&f| f >= 0).unwrap();
        let j = (i + 1..25).find(|&j| frames[j] >= 0).unwrap();
        frames[i] = (frames[i] + 6) % 8; // two clicks short
        let start = Instant::now();
        let mut boss = Boss::default();
        assert!(!boss.click(spot(j), &frames, true, false, start));
        assert!(boss.click(spot(i), &frames, true, false, start));
        assert!(boss.click(spot(i), &frames, true, false, start));
        assert!(!boss.click(spot(i), &frames, true, false, start));
        // Nothing heard from the server for a second: what it shows counts again.
        assert!(boss.click(spot(i), &frames, true, false, start + Duration::from_millis(1100)));
        // Not part of the device, or a board that is not known: unsure.
        assert!(boss.click([0, 0, 0], &frames, true, false, start));
        assert!(boss.click(spot(i), &[-1; 25], true, false, start));
    }

    /// The block of the frame in slot `i`.
    fn spot(i: usize) -> [i32; 3] {
        [-2, 120 + i as i32 % 5, 75 + i as i32 / 5]
    }

    /// The number shown over the frame in slot `i`.
    fn number(b: &Boss, i: usize) -> Option<u8> {
        b.align.iter().find(|a| a.0 == spot(i)).map(|a| a.1)
    }

    #[test]
    fn quick_taps_count_down_at_once() {
        let mut frames = ALIGN[0];
        let i = frames.iter().position(|&f| f >= 0).unwrap();
        frames[i] = (frames[i] + 5) % 8; // three clicks short
        let start = Instant::now();
        for judge in [false, true] {
            let mut b = Boss::default();
            b.show_clicks(&frames, start);
            assert_eq!(number(&b, i), Some(3));
            for left in [Some(2), Some(1), None] {
                assert!(b.click(spot(i), &frames, judge, false, start));
                assert_eq!(number(&b, i), left, "judge {judge}");
                // A read from a server that has not answered yet changes nothing.
                b.show_clicks(&frames, start + Duration::from_millis(200));
                assert_eq!(number(&b, i), left, "judge {judge}");
            }
            // A fourth one.
            assert_eq!(b.click(spot(i), &frames, judge, false, start), !judge);
            assert_eq!(number(&b, i), (!judge).then_some(7));
            // After a second the server's value counts.
            b.show_clicks(&frames, start + Duration::from_millis(1100));
            assert_eq!(number(&b, i), Some(3));
        }
        // Sneaking goes through blocking, and is counted.
        let mut b = Boss::default();
        for _ in 0..3 {
            b.click(spot(i), &frames, true, false, start);
        }
        assert!(b.click(spot(i), &frames, true, true, start));
        assert_eq!(number(&b, i), Some(7));
    }

    #[test]
    fn a_gate_blown_early_stays_open() {
        let now = Instant::now();
        let mut b = Boss { floor: "F7".into(), in_boss: true, ..Default::default() };
        let say = |b: &mut Boss, line: &str| {
            b.chat(line, None, now);
        };
        const GATE: &str = "The gate has been destroyed!";
        // The first section's gate, then the second's before its first terminal.
        say(&mut b, "Steve activated a terminal! (7/7)");
        say(&mut b, GATE);
        say(&mut b, GATE);
        say(&mut b, "Alex activated a terminal! (1/8)");
        assert!(b.gate);
        say(&mut b, "Alex activated a terminal! (3/8)");
        assert!(b.gate);
        // The next section starts low: its gate still stands.
        say(&mut b, "Alex activated a terminal! (1/7)");
        assert!(!b.gate);
        // The gate before any count.
        let mut b = Boss { floor: "F7".into(), in_boss: true, ..Default::default() };
        say(&mut b, GATE);
        say(&mut b, "Alex activated a terminal! (1/7)");
        assert!(b.gate);
        say(&mut b, "The Core entrance is opening!");
        assert!(!b.gate && b.terms.is_none());
    }

    #[test]
    fn a_dragons_box_stays_while_it_lives() {
        let mut b = Boss::default();
        let (e, at, t0) = (EntityRef::new(mod_api::WorldEpoch::new(1), 7), [27.0, 20.0, 59.0], Instant::now());
        let later = |ms| t0 + Duration::from_millis(ms);
        b.spawning[0] = Some(t0);
        assert_eq!(b.marks(0, later(1000)), (true, true));
        b.dragon(e, at, 1.0, later(5000));
        assert_eq!(b.marks(0, later(20_000)), (true, false));
        b.dragon(e, at, 0.0, later(20_000));
        assert_eq!(b.marks(0, later(20_000)), (false, false));
        // Its entity is gone without a death seen.
        b.spawning[0] = Some(t0);
        b.dragon(e, at, 1.0, later(5000));
        b.poll(|_| None, |_| None, later(6000));
        assert!(b.alive.is_empty() && b.health.is_empty());
        assert_eq!(b.marks(0, later(20_000)), (false, false));
    }

    #[test]
    fn a_live_dragon_is_followed_between_searches() {
        let mut b = Boss::default();
        let (e, at, t0) = (EntityRef::new(mod_api::WorldEpoch::new(1), 7), [27.0, 20.0, 59.0], Instant::now());
        let later = |ms| t0 + Duration::from_millis(ms);
        b.spawning[0] = Some(t0);
        b.dragon(e, at, 1.0, later(5000));
        b.poll(|_| Some([30.0, 20.0, 59.0]), |_| Some(2e8), later(5100));
        assert_eq!(b.health, [(e, [30.0, 20.0, 59.0], 2e8)]);
        b.poll(|_| Some(at), |_| Some(0.0), later(7300));
        assert_eq!(b.lived, [("Red", 2.3)]);
        assert!(b.alive.is_empty() && b.health.is_empty());
    }

    #[test]
    fn two_dragons_at_once_are_both_named() {
        let now = Instant::now();
        let mut b = Boss { floor: "M7".into(), in_boss: true, ..Default::default() };
        (b.flames[0], b.flames[2]) = (20, 20);
        assert_eq!(b.due(now), Some("Red + Green dragons!".into()));
        // The Watcher's words do not take a dragon's place.
        b.watcher = now.checked_sub(Duration::from_secs(30));
        b.flames[1] = 20;
        assert_eq!(b.due(now), Some("Orange dragon is spawning!".into()));
        b.watcher = now.checked_sub(Duration::from_secs(30));
        assert_eq!(b.due(now), Some("Kill Mobs".into()));
    }

    #[test]
    fn a_stand_with_no_head_is_soon_asked_less() {
        let e = EntityRef::new(mod_api::WorldEpoch::new(1), 7);
        let asked = std::cell::Cell::new(0);
        let head = |_| {
            asked.set(asked.get() + 1);
            None
        };
        let mut b = Boss::default();
        b.follow(&[e], |_| Some([0.0; 3]), head, Instant::now());
        for tick in 1..=100 {
            b.follow(&[], |_| Some([f64::from(tick), 0.0, 0.0]), head, Instant::now());
        }
        assert_eq!(asked.get(), 19);
    }

    #[test]
    fn inactive_stands_and_the_first_dragon() {
        assert_eq!(still_to_do("Inactive Terminal", [2.5, 100.0, 3.5]), Some(("Terminal", [2.0, 100.0, 3.0])));
        assert_eq!(still_to_do("Inactive", [2.5, 100.0, 3.5]), Some(("Device", [2.0, 101.5, 3.0])));
        assert_eq!(still_to_do("Not Activated", [2.5, 100.0, 3.5]).map(|w| w.0), Some("Lever"));
        assert_eq!(still_to_do("Active", [0.0; 3]), None);
        let mut b = Boss::default();
        let now = Instant::now();
        assert_eq!(b.first_due(now), None);
        b.spawning[3] = Some(now);
        b.spawning[1] = now.checked_sub(std::time::Duration::from_secs(1));
        assert_eq!(b.first_due(now), Some(1));
    }

    #[test]
    fn terminals_and_bear() {
        let mut b = Boss { floor: "F7".into(), in_boss: true, ..Default::default() };
        assert_eq!(b.chat("Steve activated a terminal! (3/7)", Some("Alex"), Instant::now()), None);
        assert_eq!(b.terms, Some((3, 7)));
        assert_eq!(b.chat("Alex completed a device! (4/7)", Some("Alex"), Instant::now()), Some("device 4/7".into()));
        for (floor, ring) in [("F4", &BEAR_F4[..]), ("M4", &BEAR_M4[..])] {
            let mut b = Boss { floor: floor.into(), in_boss: true, ..Default::default() };
            for (i, &[x, z]) in ring.iter().enumerate() {
                assert_eq!(b.bear_kills, i);
                assert!(b.bear_at.is_none());
                b.block_changed([x, 77, z], "coal_block", "sea_lantern", Instant::now());
            }
            assert!(b.bear_at.is_some());
            assert_eq!(b.lines(Instant::now()).len(), 1);
        }
    }

    #[test]
    fn dragons_spawn_from_flames() {
        for (i, d) in DRAGONS.iter().enumerate() {
            let mut b = Boss { floor: "M7".into(), in_boss: true, ..Default::default() };
            for n in 0..20 {
                b.flame([d.flames[0] + f64::from(n % 5) - 2.0, 19.0, d.flames[1]]);
            }
            assert_eq!(b.due(Instant::now()), Some(format!("{} dragon is spawning!", d.name)));
            assert_eq!(b.spawning.iter().filter(|s| s.is_some()).count(), 1, "{i}");
            assert_eq!(b.due(Instant::now()), None);
        }
    }

    #[test]
    fn watcher_and_blood_mobs() {
        assert_eq!(endpoint([0.0; 3], [2.0, 0.0, 0.0], false), [11.9, 0.0, 0.0]);
        assert_eq!(fnv("a"), 0xaf63_dc4c_8601_ec8c);
        assert!(!has_blood_head(&Tag::List(vec![Tag::String("pet".into())])));
        let mut b = Boss::default();
        b.chat("[BOSS] The Watcher: Ah, we meet again...", None, Instant::now());
        assert!(b.watcher.is_some());
        b.chat("[BOSS] The Watcher: Let's see how you can handle this.", None, Instant::now());
        assert!(b.later_spawns);
    }
}
