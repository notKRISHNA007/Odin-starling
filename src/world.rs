//! World markers: party and saved waypoints, starred mob glow, clicked secret boxes.
use crate::dungeon::Dungeon;
use crate::etherwarp::{self, Target};
use crate::items::Gear;
use crate::location::{Island, Location};
use crate::rooms;
use crate::marks::{self, Marks};
use crate::text::strip_codes;
use mod_api::{
    ClientHost, CrosshairTarget, EntityRef, NameTagOptions, Text, WorldDepth, WorldDrawContext, WorldLine, WorldQuad,
};
use std::collections::HashMap;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

const MOBS: [&str; 14] = [
    "Lurker", "Dreadlord", "Souleater", "Zombie", "Skeleton", "Skeletor", "Sniper",
    "Super Archer", "Spider", "Fels", "Withermancer", "Lost Adventurer", "Angry Archaeologist",
    "Frozen Adventurer",
];

#[derive(Clone, Copy)]
pub struct Config {
    pub party: bool,
    pub mobs: bool,
    pub secrets: bool,
    /// A sound on the player's own secret clicks.
    pub chime: bool,
    /// Hide the name tags of dungeon mobs that are not starred.
    pub plain_names: bool,
    pub doors: bool,
    /// Every loaded door instead of only the current room's.
    pub all_doors: bool,
    pub ether: bool,
    pub terracotta: bool,
    pub mimic: bool,
    /// Box where Spring Boots will land you.
    pub spring_box: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self { party: true, mobs: true, secrets: true, chime: true, plain_names: false, doors: true, all_doors: false, ether: true, terracotta: true, mimic: true, spring_box: true }
    }
}

struct Saved {
    island: String,
    at: [i32; 3],
}

struct Temp {
    name: String,
    at: [i32; 3],
    until: Instant,
}

struct Clicked {
    at: [i32; 3],
    locked: bool,
    until: Instant,
}

#[derive(Default)]
pub struct World {
    /// Name stands of plain mobs, hidden while "Hide mob names" is on.
    pub plain_tags: std::collections::HashSet<u32>,
    pub config: Config,
    /// The mimic is to be told to the party, so watch for it.
    pub tell_mimic: bool,
    pub dirty: bool,
    saved: Vec<Saved>,
    temp: Vec<Temp>,
    clicked: Vec<Clicked>,
    /// Name stand id to the starred mob under it and its box's size, kept
    /// until the mob is gone.
    starred: HashMap<u32, (EntityRef, [f64; 3])>,
    /// The cells of the room being stood in.
    room: Vec<rooms::Cell>,
    scanned: Option<(rooms::Cell, u32)>,
    /// Set from the room scanner.
    pub fairy: Option<rooms::Cell>,
    /// The secret block under the crosshair at the last tick.
    aimed: Option<[i32; 3]>,
    island: Island,
    player: Option<[f64; 3]>,
    pub marks: Marks,
    ether: Option<Target>,
    pub boss: bool,
}

/// `Party > [MVP+] Name: x: 1, y: 2, z: 3` gives the name and position.
pub fn party_coords(message: &str) -> Option<(String, [i32; 3])> {
    let (sender, body) = message.strip_prefix("Party > ")?.split_once(": ")?;
    let name = sender
        .split_whitespace()
        .find(|w| !w.starts_with('[') && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))?;
    let mut rest = body.strip_prefix("x: ")?;
    let mut at = [0; 3];
    for (i, next) in [", y: ", ", z: ", ""].into_iter().enumerate() {
        let end = rest
            .char_indices()
            .find(|&(n, c)| !(c.is_ascii_digit() || (n == 0 && c == '-')))
            .map_or(rest.len(), |(n, _)| n);
        at[i] = rest[..end].parse().ok()?;
        rest = &rest[end..];
        if !next.is_empty() {
            rest = rest.strip_prefix(next)?;
        }
    }
    at.iter().all(|v: &i32| v.unsigned_abs() <= 5000).then(|| (name.to_string(), at))
}

/// Odin's `dungeonMobSpawns`.
const PLAIN_MOBS: [&str; 14] = [
    "Lurker", "Dreadlord", "Souleater", "Zombie", "Skeleton", "Skeletor", "Sniper", "Super Archer", "Spider",
    "Fels", "Withermancer", "Lost Adventurer", "Angry Archaeologist", "Frozen Adventurer",
];

/// A dungeon mob's name tag without the star.
fn plain_name(name: &str) -> bool {
    !name.contains('✯') && name.trim_end().ends_with(['❤', '\u{E010}']) && PLAIN_MOBS.iter().any(|m| name.contains(m))
}

fn starred_name(name: &str) -> bool {
    // Health ends in the heart, or in Hypixel's newer glyph for it.
    name.contains('✯')
        && name.trim_end().ends_with(['❤', '\u{E010}'])
        && MOBS.iter().any(|m| name.contains(m))
}

/// Odin's `isValidEntity`: something a name tag can belong to.
fn is_body(host: &dyn ClientHost, entity: EntityRef, dungeon: &Dungeon) -> bool {
    let kind = entity.kind(host).and_then(|k| k.id(host));
    match kind.as_ref().map(|k| k.to_string()).as_deref() {
        Some("minecraft:armor_stand" | "minecraft:wither" | "minecraft:item") => false,
        // Some mobs are player shaped; teammates are not mobs.
        Some("minecraft:player") => entity
            .name(host)
            .is_none_or(|name| dungeon.team.iter().all(|t| t.name != name)),
        _ => entity.is_invisible(host) != Some(true),
    }
}

/// Whether a body's box meets the name tag's box moved one block down.
fn meets([min, max]: [[f64; 3]; 2], body: [[f64; 3]; 2]) -> bool {
    let low = [min[0] - 0.3, min[1] - 1.0, min[2] - 0.3];
    let high = [max[0] + 0.3, max[1] - 1.0, max[2] + 0.3];
    (0..3).all(|i| body[0][i] < high[i] && body[1][i] > low[i])
}

/// The body that meets the name tag, nearest first.
fn under<T>(tag: [[f64; 3]; 2], bodies: impl Iterator<Item = (T, [[f64; 3]; 2])>) -> Option<T> {
    let [min, max] = tag;
    let off = |b: &[[f64; 3]; 2]| {
        [0, 2].map(|i| ((b[0][i] + b[1][i]) - (min[i] + max[i])).powi(2)).iter().sum::<f64>()
    };
    bodies
        .filter(|(_, b)| meets(tag, *b))
        .min_by(|a, b| off(&a.1).total_cmp(&off(&b.1)))
        .map(|(mob, _)| mob)
}

/// The twelve edges of a box.
fn edges(min: [f64; 3], max: [f64; 3], color: u32, out: &mut Vec<WorldLine>) {
    let corner = |bits: usize| {
        std::array::from_fn(|axis| if bits >> axis & 1 == 0 { min[axis] } else { max[axis] })
    };
    for a in 0..8 {
        for axis in 0..3 {
            if a >> axis & 1 == 0 {
                let b = a | 1 << axis;
                out.push(WorldLine::new(corner(a), corner(b), color, 2.0, WorldDepth::ThroughWalls));
            }
        }
    }
}

/// The six sides of a box, seen through walls.
fn faces(min: [f64; 3], max: [f64; 3], color: u32, out: &mut Vec<WorldQuad>) {
    for axis in 0..3 {
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        for side in [min[axis], max[axis]] {
            let corners = [(min[a], min[b]), (max[a], min[b]), (max[a], max[b]), (min[a], max[b])]
                .map(|(u, v)| {
                    let mut p = [0.0; 3];
                    p[axis] = side;
                    p[a] = u;
                    p[b] = v;
                    p
                });
            out.push(WorldQuad::new(corners, color, WorldDepth::ThroughWalls));
        }
    }
}

fn block(at: [i32; 3]) -> [f64; 3] {
    at.map(f64::from)
}

impl World {
    pub fn tick(
        &mut self,
        host: &dyn ClientHost,
        location: &Location,
        dungeon: &mut Dungeon,
        gear: &Gear,
        ticks: u32,
    ) {
        let boss = dungeon.in_boss;
        self.boss = boss;
        self.ether = None;
        if self.config.ether && location.in_skyblock {
            self.ether = etherwarp::target(host, gear);
        }
        let now = Instant::now();
        self.island = location.island;
        self.temp.retain(|w| w.until > now);
        self.clicked.retain(|c| c.until > now);
        let Some(player) = host.local_player() else { return };
        self.player = player.entity().position_at(host, 1.0);
        let clearing = location.island == Island::Dungeon && !boss;

        self.aimed = None;
        if !clearing || !self.config.plain_names {
            self.plain_tags.clear();
        }
        if (self.config.secrets || self.config.chime) && clearing {
            if let Some(CrosshairTarget::Block { pos, state, .. }) = host.crosshair_target() {
                let secret = state.block().id(host).is_some_and(|id| {
                    ["chest", "lever", "_head", "_skull"].iter().any(|s| id.ends_with(s))
                });
                if secret {
                    self.aimed = Some([pos.x, pos.y, pos.z]);
                }
            }
        }

        if !clearing {
            self.starred.clear();
            self.marks.key = None;
            self.room.clear();
            self.scanned = None;
            self.fairy = None;
            return;
        }
        // Four times a second is plenty, and a dying mimic lasts a whole second.
        if ticks % 5 != 0 {
            return;
        }
        let (Some([x, y, z]), Some(level)) = (self.player, player.entity().level(host)) else {
            return;
        };
        if self.config.doors {
            if ticks % 20 == 0 {
                self.marks.scan_doors(host, level);
            }
            // Rescan on entering a cell, and now and then as chunks arrive.
            if let Some(cell) = rooms::cell(x, z) {
                if self.scanned.is_none_or(|(at, when)| at != cell || ticks.wrapping_sub(when) >= 40) {
                    self.room = rooms::scan(host, level, cell);
                    self.scanned = Some((cell, ticks));
                }
            }
        } else {
            self.marks.doors.clear();
        }
        self.marks.key = None;
        let hunting = (self.config.mimic || self.tell_mimic)
            && !dungeon.mimic
            && matches!(dungeon.floor.as_str(), "F6" | "F7" | "M6" | "M7");
        if !(self.config.mobs || self.config.doors || self.config.plain_names || hunting) {
            self.starred.clear();
            return;
        }
        let mut nearby = Vec::new();
        let _ = level.visit_entities_in(
            host,
            [x - 40.0, y - 24.0, z - 40.0],
            [x + 40.0, y + 24.0, z + 40.0],
            &mut |entity| {
                nearby.push(entity);
                ControlFlow::Continue(())
            },
        );
        if hunting && nearby.iter().any(|&e| marks::mimic_died(host, dungeon, e)) {
            dungeon.mimic = true;
        }
        // A pair lives as long as its mob does, however the name tag moves.
        self.starred
            .retain(|_, (mob, _)| mob.is_alive(host) != Some(false) && mob.position(host).is_some());
        if !self.config.mobs {
            self.starred.clear();
        }
        let mut stands = Vec::new();
        let plain = std::mem::take(&mut self.plain_tags);
        for &entity in &nearby {
            // Names already dealt with are not read again.
            let id = entity.id();
            if self.starred.contains_key(&id) {
                continue;
            }
            if self.config.plain_names && plain.contains(&id) {
                self.plain_tags.insert(id);
                continue;
            }
            let Some(name) = entity.custom_name(host).ok().flatten() else { continue };
            let name = strip_codes(&crate::text::raw(&name));
            if self.config.doors && (name == "Wither Key" || name == "Blood Key") {
                let blood = name == "Blood Key";
                let Some(at) = entity.position(host) else { continue };
                self.marks.key = Some((at, blood));
                if self.marks.announced != Some(entity.id()) {
                    self.marks.announced = Some(entity.id());
                    self.marks.alert =
                        Some(if blood { "Blood Key spawned!" } else { "Wither Key spawned!" });
                }
            } else if self.config.plain_names && plain_name(&name) && entity.is_invisible(host) == Some(true) {
                self.plain_tags.insert(entity.id());
            } else if self.config.mobs && starred_name(&name) {
                stands.push(entity);
            }
        }
        if stands.is_empty() {
            return;
        }
        let tags: Vec<(u32, [[f64; 3]; 2])> =
            stands.into_iter().filter_map(|s| Some((s.id(), s.bounding_box(host)?))).collect();
        let own = player.entity().id();
        // The box is asked first: it rules out nearly everything.
        let bodies: Vec<(EntityRef, [[f64; 3]; 2])> = nearby
            .iter()
            .filter(|e| e.id() != own)
            .filter_map(|&e| Some((e, e.bounding_box(host)?)))
            // Arrows, orbs and the like are too short to be a listed mob.
            .filter(|(_, b)| b[1][1] - b[0][1] >= 0.8 && tags.iter().any(|(_, tag)| meets(*tag, *b)))
            .filter(|(e, _)| is_body(host, *e, dungeon))
            .collect();
        for (stand, tag) in tags {
            let taken = |id: u32| self.starred.values().any(|(m, _)| m.id() == id);
            let free = bodies.iter().filter(|(e, _)| !taken(e.id()));
            if let Some((mob, [min, max])) = under(tag, free.map(|&(e, b)| ((e, b), b))) {
                self.starred.insert(stand, (mob, std::array::from_fn(|i| max[i] - min[i])));
            }
        }
    }

    /// Boxes round the starred mobs, placed where they are drawn this frame.
    fn mob_boxes(&self, host: &dyn ClientHost, partial: f32, lines: &mut Vec<WorldLine>) {
        if !self.config.mobs {
            return;
        }
        for &(mob, [wide, tall, deep]) in self.starred.values() {
            let Some([x, y, z]) = mob.position_at(host, partial) else { continue };
            let (half_x, half_z) = (wide / 2.0, deep / 2.0);
            let top = y + tall;
            edges([x - half_x, y, z - half_z], [x + half_x, top, z + half_z], 0xFFFFFF55, lines);
        }
    }

    /// The player sent a "use item on block" packet.
    /// True for a secret not clicked in the last seconds: time for the chime.
    pub fn clicked(&mut self) -> bool {
        let Some(at) = self.aimed else { return false };
        let new = self.clicked.iter().all(|c| c.at != at);
        if new {
            let until = Instant::now() + Duration::from_secs(7);
            self.clicked.push(Clicked { at, locked: false, until });
        }
        new && self.config.chime
    }

    /// Returns a reply when a waypoint was added.
    pub fn chat(&mut self, message: &str, own_name: Option<&str>) -> Option<String> {
        if message == "That chest is locked!" {
            if let Some(last) = self.clicked.last_mut() {
                last.locked = true;
            }
            return None;
        }
        let (name, at) = party_coords(message).filter(|_| self.config.party)?;
        if Some(name.as_str()) == own_name || self.temp.iter().any(|w| w.at == at) {
            return None;
        }
        let reply = format!("Waypoint from {name}: {} {} {}", at[0], at[1], at[2]);
        let until = Instant::now() + Duration::from_secs(60);
        self.temp.push(Temp { name, at, until });
        Some(reply)
    }

    /// Forgets what belonged to the level just left. Saved waypoints stay.
    pub fn leave(&mut self) {
        self.temp.clear();
        self.clicked.clear();
        self.starred.clear();
        self.plain_tags.clear();
        self.room.clear();
        self.scanned = None;
        self.fairy = None;
        self.aimed = None;
        self.player = None;
        self.marks = Marks::default();
        self.ether = None;
    }

    pub fn draw(&self, host: &dyn ClientHost, partial: f32, draw: &mut dyn WorldDrawContext) {
        let mut lines = Vec::new();
        self.mob_boxes(host, partial, &mut lines);
        let mut quads = Vec::new();
        let island = self.island.name();
        let saved = self
            .saved
            .iter()
            .enumerate()
            .filter(|(_, w)| w.island == island)
            .map(|(i, w)| (format!("#{}", i + 1), w.at, 0xFF55FFFF));
        let temp = self.temp.iter().map(|w| (w.name.clone(), w.at, 0xFFFFAA00));
        for (name, at, color) in saved.chain(temp) {
            let [x, y, z] = block(at);
            edges([x, y, z], [x + 1.0, y + 1.0, z + 1.0], color, &mut lines);
            let top = [x + 0.5, y + 1.0, z + 0.5];
            lines.push(WorldLine::new(top, [top[0], y + 60.0, top[2]], color, 2.0, WorldDepth::ThroughWalls));
            let far = self.player.map_or(0.0, |p| {
                ((p[0] - x).powi(2) + (p[1] - y).powi(2) + (p[2] - z).powi(2)).sqrt()
            });
            let label = Text::literal(&format!("{name} {far:.0}m"));
            let _ = draw.name_tag(top, &label, NameTagOptions::new(true, true, 0xF0));
        }
        for c in self.clicked.iter().filter(|_| self.config.secrets) {
            let [x, y, z] = block(c.at);
            let color = if c.locked { 0xFFFF5555 } else { 0xFFFFAA00 };
            edges([x, y, z], [x + 1.0, y + 1.0, z + 1.0], color, &mut lines);
        }
        let marks = &self.marks;
        for &([x, z], blood) in &marks.doors {
            if !self.config.doors || self.boss || (blood && marks.blood_opened) {
                continue;
            }
            if !self.config.all_doors
                && !rooms::touches(&self.room, [x, z])
                && !rooms::fairy_door(&self.room, self.fairy, [x, z])
            {
                continue;
            }
            let open = if blood { marks.blood_key } else { marks.wither_keys > 0 };
            let color = if open { 0xFF55FF55 } else { 0xFFFF5555 };
            let [x, z] = [f64::from(x), f64::from(z)];
            let (min, max) = ([x - 1.0, 69.0, z - 1.0], [x + 2.0, 73.0, z + 2.0]);
            edges(min, max, color, &mut lines);
            faces(min, max, color & 0x00FF_FFFF | 0x5000_0000, &mut quads);
        }
        if let Some(([x, y, z], blood)) = marks.key {
            let color = if blood { 0xFFFF5555 } else { 0xFF000000 };
            let (min, max) = ([x - 0.5, y + 1.0, z - 0.5], [x + 0.5, y + 2.0, z + 0.5]);
            edges(min, max, color, &mut lines);
            faces(min, max, color & 0x00FF_FFFF | 0x8000_0000, &mut quads);
        }
        let now = Instant::now();
        for &(at, back) in marks.pots.iter().filter(|p| p.1 > now && self.config.terracotta) {
            let [x, y, z] = block(at);
            let label = Text::literal(&format!("{:.1}s", (back - now).as_secs_f32()));
            let _ = draw.name_tag([x + 0.5, y, z + 0.5], &label, NameTagOptions::new(true, true, 0xF0));
        }
        if let Some(t) = &self.ether {
            let color = if t.ok { 0xFF55FF55 } else { 0xFFFF5555 };
            let [x, y, z] = block(t.at);
            edges([x, y, z], [x + 1.0, y + 1.0, z + 1.0], color, &mut lines);
        }
        if !quads.is_empty() {
            let _ = draw.quads(&quads);
        }
        if !lines.is_empty() {
            let _ = draw.lines(&lines);
        }
    }

    pub fn flag(&mut self, name: &str) -> Option<&mut bool> {
        let c = &mut self.config;
        Some(match name {
            "party" => &mut c.party,
            "mobs" => &mut c.mobs,
            "secrets" => &mut c.secrets,
            "doors" => &mut c.doors,
            "all-doors" => &mut c.all_doors,
            "ether" => &mut c.ether,
            "terracotta" => &mut c.terracotta,
            "mimic" => &mut c.mimic,
            "spring-box" => &mut c.spring_box,
            _ => return None,
        })
    }

    pub fn toggle(&mut self, name: &str) -> Option<bool> {
        let flag = self.flag(name)?;
        *flag = !*flag;
        let on = *flag;
        self.dirty = true;
        Some(on)
    }

    /// Saved waypoints on this island: list number and text.
    pub fn list(&self) -> Vec<(usize, String)> {
        let island = self.island.name();
        self.saved
            .iter()
            .enumerate()
            .filter(|(_, w)| w.island == island)
            .map(|(i, w)| (i + 1, format!("#{} {} {} {}", i + 1, w.at[0], w.at[1], w.at[2])))
            .collect()
    }

    /// Removes waypoint number `n`, counted from 1.
    pub fn remove(&mut self, n: usize) -> bool {
        let found = n >= 1 && n <= self.saved.len();
        if found {
            self.saved.remove(n - 1);
            self.dirty = true;
        }
        found
    }

    /// Saves the block being stood on.
    pub fn save_here(&mut self) -> Vec<Text> {
        match self.player {
            Some(p) => {
                let at = [p[0].floor() as i32, p[1].floor() as i32 - 1, p[2].floor() as i32];
                self.add(at)
            }
            None => vec![crate::ui::prefixed("Position not known yet", "red")],
        }
    }

    /// `/odin way here | list | remove <n> | toggle <name> | <x> <y> <z>`
    pub fn command(&mut self, args: &str) -> Vec<Text> {
        let words: Vec<&str> = args.split_whitespace().skip(1).collect();
        let say = |m: &str, color: &str| vec![crate::ui::prefixed(m, color)];
        match words[..] {
            ["toggle", name] => match self.toggle(name) {
                Some(on) => say(&format!("{name} {}", if on { "on" } else { "off" }), "green"),
                None => say("Unknown world marker", "red"),
            },
            ["here"] => self.save_here(),
            ["list"] => {
                let list = self.list();
                if list.is_empty() {
                    return say("No saved waypoints on this island", "gray");
                }
                list.iter().flat_map(|(_, text)| say(text, "white")).collect()
            }
            ["remove", n] => {
                if n.parse().is_ok_and(|n| self.remove(n)) {
                    say("Waypoint removed", "green")
                } else {
                    say("No waypoint with that number", "red")
                }
            }
            [x, y, z] => match (x.parse(), y.parse(), z.parse()) {
                (Ok(x), Ok(y), Ok(z)) => self.add([x, y, z]),
                _ => say("Use whole numbers: /odin way <x> <y> <z>", "red"),
            },
            _ => say("/odin way here | list | remove <n> | <x> <y> <z>", "red"),
        }
    }

    fn add(&mut self, at: [i32; 3]) -> Vec<Text> {
        if self.island == Island::Unknown {
            return vec![crate::ui::prefixed("Island not known yet", "red")];
        }
        self.saved.push(Saved { island: self.island.name().into(), at });
        self.dirty = true;
        let m = format!("Saved waypoint at {} {} {}", at[0], at[1], at[2]);
        vec![crate::ui::prefixed(&m, "green")]
    }

    pub fn serialize(&self) -> String {
        let c = self.config;
        let mut out = format!("world\t{}\t{}\t{}\n", c.party, c.mobs, c.secrets);
        out += &format!("world2\t{}\t{}\t{}\t{}\n", c.doors, c.ether, c.terracotta, c.mimic);
        out += &format!("world4\t{}\n", c.all_doors);
        out += &format!("world5\t{}\n", c.spring_box);
        for w in &self.saved {
            let [x, y, z] = w.at;
            out += &format!("wp\t{}\t{x}\t{y}\t{z}\n", w.island);
        }
        out
    }

    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            match line.split('\t').collect::<Vec<_>>()[..] {
                ["world", a, b, c] => {
                    if let (Ok(party), Ok(mobs), Ok(secrets)) = (a.parse(), b.parse(), c.parse()) {
                        self.config = Config { party, mobs, secrets, ..self.config };
                    }
                }
                ["world2", a, b, c, d] => {
                    if let (Ok(doors), Ok(ether), Ok(terracotta), Ok(mimic)) =
                        (a.parse(), b.parse(), c.parse(), d.parse())
                    {
                        self.config = Config { doors, ether, terracotta, mimic, ..self.config };
                    }
                }
                ["world4", a] => {
                    if let Ok(all_doors) = a.parse() {
                        self.config.all_doors = all_doors;
                    }
                }
                ["world5", a] => {
                    if let Ok(spring_box) = a.parse() {
                        self.config.spring_box = spring_box;
                    }
                }
                ["wp", island, x, y, z] => {
                    if let (Ok(x), Ok(y), Ok(z)) = (x.parse(), y.parse(), z.parse()) {
                        self.saved.push(Saved { island: island.into(), at: [x, y, z] });
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_unstarred_dungeon_mobs_have_plain_names() {
        assert!(super::plain_name("[Lv40] Zombie Grunt 1,000❤"));
        assert!(super::plain_name("Lurker 2M❤"));
        assert!(!super::plain_name("✯ Lurker 2M❤"));
        assert!(!super::plain_name("Inactive Terminal"));
        assert!(!super::plain_name("Skeleton Master"));
    }

    use super::*;

    #[test]
    fn party_coordinates() {
        let got = party_coords("Party > [MVP+] Some_One: x: -12, y: 70, z: 5 here");
        assert_eq!(got, Some(("Some_One".into(), [-12, 70, 5])));
        assert_eq!(party_coords("Party > Someone: hi"), None);
        assert_eq!(party_coords("Party > Someone: x: 9999, y: 1, z: 1"), None);
    }

    #[test]
    fn name_tag_finds_the_mob_below() {
        let tag = [[-0.25, 72.0, -0.25], [0.25, 73.9, 0.25]];
        let zombie = |x: f64| [[x - 0.3, 70.0, -0.3], [x + 0.3, 71.95, 0.3]];
        let bodies = [(1, zombie(0.5)), (2, zombie(0.1)), (3, zombie(3.0))];
        assert_eq!(under(tag, bodies.into_iter()), Some(2));
        assert_eq!(under(tag, [(3, zombie(3.0))].into_iter()), None);
    }

    #[test]
    fn save_round_trip() {
        let mut a = World { island: Island::Hub, ..Default::default() };
        a.command("way 1 2 3");
        a.command("way toggle mobs");
        let mut b = World::default();
        b.load(&a.serialize());
        assert_eq!(b.serialize(), a.serialize());
        assert!(!b.config.mobs);
    }
}
