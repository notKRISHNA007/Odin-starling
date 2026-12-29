//! Secret waypoints saved per room, in Odin's room coordinates, so Odin
//! waypoint packs can be imported.
use crate::data;
use crate::draw::{self, AQUA, RED};
use crate::dungeon::Teammate;
use crate::json::{self, Json};
use crate::scan::{Frame, Pos};
use crate::unpack::unpack;
use mod_api::WorldLine;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::time::Instant;

/// Odin's waypoint types. All but secrets are steps of a route, which only
/// `Ether` ones tick off. Odin keeps no order between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Secret,
    Ether,
    Mark,
}

impl Kind {
    /// The settings file's word. "true" and "false" are from older saves.
    fn word(self) -> &'static str {
        match self {
            Kind::Secret => "true",
            Kind::Mark => "false",
            Kind::Ether => "ether",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub at: Pos,
    pub label: String,
    pub kind: Kind,
}

/// What one pack file held.
#[derive(Debug, Default, PartialEq)]
pub struct Imported {
    pub added: usize,
    pub saved: usize,
    /// Of the new ones, how many are route points.
    pub route: usize,
    /// Points in rooms the scanner does not know, so they never show.
    pub unknown: usize,
    pub bad: usize,
}

impl Imported {
    fn summary(&self) -> String {
        let mut out = format!("{} new", self.added);
        if self.route > 0 {
            out += &format!(" ({} route)", self.route);
        }
        for (count, what) in [
            (self.saved, "already saved"),
            (self.unknown, "in unknown rooms"),
            (self.bad, "unreadable"),
        ] {
            if count > 0 {
                out += &format!(", {count} {what}");
            }
        }
        out
    }
}

pub struct Secrets {
    pub on: bool,
    /// Show route points.
    pub route: bool,
    /// Red boxes on trapped chests that may hold the Mimic.
    pub trapped_on: bool,
    /// Those chests in the current room, in world coordinates.
    trapped: Vec<Pos>,
    /// Ticks left to see a teleport after the server's packet.
    teleport: u8,
    last: Option<[f64; 3]>,
    /// Where a teleport ended, and for how many ticks it is still matched.
    landed: Option<([f64; 3], u8)>,
    rooms: BTreeMap<String, Vec<Point>>,
    /// Points done this run, as room, room position and whether a secret.
    done: Vec<(String, Pos, bool)>,
    /// Secrets added by hand this run: standing on one must not take it.
    added: Vec<(String, Pos)>,
    /// The clicked block, when, and the room it was in.
    last_click: Option<(Pos, Instant, Option<(String, [i32; 2])>)>,
    /// The secret the last click finished, and the block clicked.
    opened: Option<(Pos, (String, Pos, bool))>,
    pub dirty: bool,
}

impl Default for Secrets {
    fn default() -> Self {
        Self {
            on: true,
            route: true,
            trapped_on: true,
            trapped: Vec::new(),
            teleport: 0,
            last: None,
            landed: None,
            rooms: BTreeMap::new(),
            done: Vec::new(),
            added: Vec::new(),
            last_click: None,
            opened: None,
            dirty: false,
        }
    }
}

/// A dead player's ghost flies over items and bats without taking them.
pub fn ghost(team: &[Teammate], own: Option<&str>) -> bool {
    team.iter().any(|mate| mate.dead && own == Some(mate.name.as_str()))
}

fn clean(label: &str) -> String {
    label.replace(['\t', '\n', '\r'], " ")
}

impl Secrets {
    pub fn leave(&mut self) {
        self.done.clear();
        self.added.clear();
        self.last_click = None;
        self.opened = None;
        self.trapped.clear();
        self.teleport = 0;
        self.last = None;
        self.landed = None;
    }

    /// The block right-clicked in the last ten seconds, for "add".
    /// Only one clicked in the room `add` is for.
    pub fn recent_click(&mut self, room: &str, frame: Frame) -> Option<Pos> {
        let here = |r: &(String, [i32; 2])| r.0 == room && r.1 == frame.clay;
        self.last_click
            .take()
            .filter(|c| c.1.elapsed().as_secs() < 10 && c.2.as_ref().is_some_and(here))
            .map(|c| c.0)
    }

    pub fn add(&mut self, room: &str, frame: Frame, world: Pos, label: &str) -> usize {
        let list = self.rooms.entry(room.into()).or_default();
        let at = frame.relative(world);
        // A route point can share the block.
        list.retain(|p| p.at != at || p.kind != Kind::Secret);
        list.push(Point { at, label: clean(label), kind: Kind::Secret });
        let count = list.len();
        // Show it, even where one was already taken.
        self.done.retain(|d| !(d.0 == room && d.1 == at && d.2));
        self.added.push((room.into(), at));
        self.dirty = true;
        count
    }

    /// Removes the room's point nearest to `world`, and says which it was.
    pub fn remove(&mut self, room: &str, frame: Frame, world: Pos) -> Option<String> {
        let at = frame.relative(world);
        let far = |p: &Point| (0..3).map(|i| (p.at[i] - at[i]).pow(2)).sum::<i32>();
        let list = self.rooms.get_mut(room)?;
        let i = (0..list.len()).min_by_key(|&i| far(&list[i]))?;
        let point = list.remove(i);
        self.dirty = true;
        let what = match point.kind {
            _ if !point.label.is_empty() => point.label.as_str(),
            Kind::Secret => "secret",
            Kind::Ether => "etherwarp point",
            Kind::Mark => "route point",
        };
        let blocks = f64::from(far(&point)).sqrt().round();
        Some(format!("{what}, {blocks} block{} away", if blocks == 1.0 { "" } else { "s" }))
    }

    pub fn clear(&mut self, room: &str) {
        self.dirty |= self.rooms.remove(room).is_some();
        // Points saved there again are new ones.
        self.done.retain(|d| d.0 != room);
        self.added.retain(|a| a.0 != room);
    }

    pub fn clear_all(&mut self) {
        self.dirty |= !self.rooms.is_empty();
        self.rooms.clear();
        self.done.clear();
        self.added.clear();
    }

    fn finish(&mut self, room: &str, kind: Kind, near: impl Fn(Pos) -> bool) {
        for p in self.rooms.get(room).into_iter().flatten().filter(|p| p.kind == kind) {
            let done = (room.to_string(), p.at, kind == Kind::Secret);
            // `near` may read a block, so ask only for points still open.
            if !self.done.contains(&done) && near(p.at) {
                self.done.push(done);
            }
        }
    }

    /// A secret taken from a distance, as a bat killed or an item picked up
    /// is: the nearest open one at most `reach` (squared blocks) from `at`.
    /// True when there was one. Route points are never taken.
    pub fn picked(&mut self, room: &str, frame: Frame, at: Pos, reach: i32) -> bool {
        let far = |p: Pos| {
            let real = frame.real(p);
            // Capped, so that a wild position cannot overflow.
            (0..3).map(|i| (i64::from(real[i]) - i64::from(at[i])).clamp(-999, 999).pow(2)).sum::<i64>()
        };
        let taken = |p: Pos| self.done.iter().any(|d| d.0 == room && d.1 == p && d.2);
        let points = self.rooms.get(room).into_iter().flatten().filter(|p| p.kind == Kind::Secret);
        let near = points.map(|p| p.at).filter(|&p| !taken(p) && far(p) <= i64::from(reach));
        let Some(p) = near.min_by_key(|&p| far(p)) else { return false };
        self.done.push((room.into(), p, true));
        true
    }

    /// A right-clicked block takes the secret on it, if the click `used` the
    /// block. It is kept for "add" either way.
    pub fn clicked(&mut self, room: Option<(&str, Frame)>, world: Pos, used: bool) {
        let at = room.map(|(name, frame)| (name.to_string(), frame.clay));
        self.last_click = Some((world, Instant::now(), at));
        // A second tap on the same chest may come before "locked" does.
        self.opened = self.opened.take().filter(|o| o.0 == world);
        if let Some((room, frame)) = room.filter(|_| used) {
            let before = self.done.len();
            self.finish(room, Kind::Secret, |p| frame.real(p) == world);
            if let Some(done) = self.done.get(before) {
                self.opened = Some((world, done.clone()));
            }
        }
    }

    /// A locked chest was not opened, so its secret is still there.
    pub fn chat(&mut self, message: &str) {
        if message == "That chest is locked!" {
            if let Some((_, opened)) = self.opened.take() {
                self.done.retain(|d| *d != opened);
            }
        }
    }

    /// The server moved the player, as an etherwarp does.
    pub fn teleport_packet(&mut self) {
        self.teleport = 3;
    }

    /// Runs where the puzzles follow the player, to see where a teleport ends.
    pub fn follow(&mut self, at: [f64; 3]) {
        let previous = self.last.replace(at);
        if self.teleport == 0 {
            return;
        }
        self.teleport -= 1;
        if previous.is_some_and(|p| (0..3).map(|i| (p[i] - at[i]).powi(2)).sum::<f64>() > 2.25) {
            self.teleport = 0;
            // The room can be a few ticks behind, so keep this for a while.
            self.landed = Some((at, 10));
        }
    }

    /// Items and bats: standing next to the point takes it, unless `takeable`
    /// says its block has to be clicked. A teleport that ended on top of an
    /// etherwarp point finishes that one.
    pub fn near(&mut self, room: &str, frame: Frame, player: [f64; 3], takeable: impl Fn(Pos) -> bool) {
        let added = std::mem::take(&mut self.added);
        self.finish(room, Kind::Secret, |p| {
            let at = frame.real(p);
            let m = draw::middle(at);
            (0..3).map(|i| (m[i] - player[i]).powi(2)).sum::<f64>() < 2.25
                && !added.iter().any(|a| a.0 == room && a.1 == p)
                && takeable(at)
        });
        self.added = added;
        if let Some((feet, ticks)) = self.landed.take() {
            self.landed = (ticks > 1).then(|| (feet, ticks - 1));
            self.finish(room, Kind::Ether, |p| {
                let [x, y, z] = frame.real(p).map(f64::from);
                (feet[0] - x - 0.5).abs() < 0.9 && (feet[2] - z - 0.5).abs() < 0.9 && (-0.1..2.1).contains(&(feet[1] - y))
            });
        }
    }

    /// Keeps the current room's secret chests that are trapped ones. Packs hold
    /// the chest positions, so no blocks need searching. Pass `None` when the
    /// Mimic is dead or the floor has none.
    pub fn find_trapped(&mut self, room: Option<(&str, Frame)>, trapped: impl Fn(Pos) -> bool) {
        self.trapped.clear();
        let Some((room, frame)) = room.filter(|_| self.trapped_on) else { return };
        let points = self.rooms.get(room).into_iter().flatten().filter(|p| p.kind == Kind::Secret);
        self.trapped.extend(points.map(|p| frame.real(p.at)).filter(|&at| trapped(at)));
    }

    /// The room's points to show now.
    fn shown<'a>(&'a self, room: &'a str) -> impl Iterator<Item = &'a Point> {
        self.rooms.get(room).into_iter().flatten().filter(move |p| {
            let secret = p.kind == Kind::Secret;
            let on = if secret { self.on } else { self.route };
            on && !self.done.iter().any(|d| d.0 == room && d.1 == p.at && d.2 == secret)
        })
    }

    /// The point drawn bolder: the one looked at, else the nearest.
    pub fn strongest(&self, room: &str, frame: Frame, eye: [f64; 3], aimed: Option<Pos>) -> Option<Pos> {
        let far = |p: Pos| (0..3).map(|i| (draw::middle(p)[i] - eye[i]).powi(2)).sum::<f64>();
        let points = || self.shown(room).map(|p| frame.real(p.at));
        points().find(|&at| Some(at) == aimed).or_else(|| points().min_by(|&a, &b| far(a).total_cmp(&far(b))))
    }

    /// Everything `markers` shows, to know when to draw them again.
    pub fn marker_key(&self, room: &str, frame: Frame, strong: Option<Pos>, key: &mut impl Hasher) {
        (room, frame.clay, frame.rotation as u8, strong, self.trapped_on).hash(key);
        self.trapped.hash(key);
        for p in self.shown(room) {
            (p.at, &p.label).hash(key);
        }
    }

    /// The room's points and trapped chests; `strong` is drawn bolder.
    pub fn markers(&self, room: &str, frame: Frame, strong: Option<Pos>, lines: &mut Vec<WorldLine>) {
        for &at in self.trapped.iter().filter(|_| self.trapped_on) {
            // Slightly inside the block, so the secret's box stays visible.
            let min = at.map(f64::from);
            draw::outline(min.map(|v| v + 0.1), min.map(|v| v + 0.9), RED, lines);
        }
        for p in self.shown(room) {
            let at = frame.real(p.at);
            if Some(at) == strong {
                draw::cube_strong(at, AQUA, lines);
            } else {
                draw::cube(at, AQUA, lines);
            }
            if !p.label.is_empty() {
                let mid = draw::middle(at);
                // Held for the frame: nothing is drawn here.
                draw::queue_tag([mid[0], mid[1] + 1.0, mid[2]], &p.label);
            }
        }
    }

    /// Adds the points of an Odin pack: its JSON, or its export string.
    pub fn import(&mut self, text: &str) -> Result<Imported, String> {
        let text = text.trim_start_matches('\u{feff}').trim();
        let unpacked = (!text.starts_with('{')).then(|| unpack(text)).flatten();
        let Some(Json::Object(rooms)) = json::parse(unpacked.as_deref().unwrap_or(text)) else {
            return Err("not a waypoint pack".into());
        };
        if !rooms.is_empty() && !rooms.iter().any(|r| matches!(r.1, Json::List(_))) {
            return Err("not a waypoint pack".into());
        }
        let mut count = Imported::default();
        for (room, points) in &rooms {
            let Json::List(points) = points else {
                count.bad += 1;
                continue;
            };
            let room = clean(room);
            let known = data::ROOMS.iter().any(|r| r.name == room);
            for point in points {
                let kind = point.get("type").and_then(Json::text);
                // Older packs keep x, y and z on the point itself.
                let pos = point.get("blockPos").unwrap_or(point);
                // field_* are the names a BlockPos has when saved unmapped.
                let get = |k: &str, old: &str| pos.get(k).or_else(|| pos.get(old)).and_then(Json::whole);
                let (Some(x), Some(y), Some(z)) =
                    (get("x", "field_11175"), get("y", "field_11174"), get("z", "field_11173"))
                else {
                    count.bad += 1;
                    continue;
                };
                count.unknown += usize::from(!known);
                let list = self.rooms.entry(room.clone()).or_default();
                let secret = point.get("secret") == Some(&Json::Bool(true));
                let kind = match kind {
                    Some("ETHERWARP") => Kind::Ether,
                    Some("SECRET") => Kind::Secret,
                    _ if secret => Kind::Secret,
                    _ => Kind::Mark,
                };
                // One secret and one route point can share a block.
                if list.iter().any(|p| p.at == [x, y, z] && (p.kind == Kind::Secret) == (kind == Kind::Secret)) {
                    count.saved += 1;
                    continue;
                }
                list.push(Point {
                    at: [x, y, z],
                    label: clean(point.get("title").and_then(Json::text).unwrap_or_default()),
                    kind,
                });
                count.route += usize::from(kind != Kind::Secret);
                count.added += 1;
            }
        }
        self.dirty |= count.added > 0;
        Ok(count)
    }

    /// Imports the file called `name` from the folder, or with no name every
    /// .json file with "waypoint" in its name. Each line says whether it worked.
    pub fn import_files(&mut self, folder: &Path, name: &str) -> Vec<(bool, String)> {
        let names = if name.is_empty() {
            let mut found: Vec<String> = std::fs::read_dir(folder)
                .into_iter()
                .flatten()
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|n| {
                    let n = n.to_lowercase();
                    n.ends_with(".json") && n.contains("waypoint")
                })
                .collect();
            found.sort();
            found
        } else if name.contains(['/', '\\']) || name.contains("..") {
            return vec![(false, "Give a file name only, from the config folder".into())];
        } else {
            vec![name.into()]
        };
        if names.is_empty() {
            return vec![(false, format!("No waypoint .json files in {}", folder.display()))];
        }
        names
            .iter()
            .map(|name| {
                let result = std::fs::read_to_string(folder.join(name))
                    .map_err(|e| e.to_string())
                    .and_then(|text| self.import(&text));
                match result {
                    Ok(count) => (true, format!("{name}: {}", count.summary())),
                    Err(e) => (false, format!("{name}: {e}")),
                }
            })
            .collect()
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        for (room, list) in &self.rooms {
            for p in list {
                let [x, y, z] = p.at;
                out += &format!("secret\t{room}\t{x}\t{y}\t{z}\t{}\t{}\n", p.kind.word(), p.label);
            }
        }
        out
    }

    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            let ["secret", room, x, y, z, word, label] = parts[..] else { continue };
            let kind = [Kind::Secret, Kind::Ether, Kind::Mark].into_iter().find(|k| k.word() == word);
            if let (Ok(x), Ok(y), Ok(z), Some(kind)) = (x.parse(), y.parse(), z.parse(), kind) {
                self.rooms.entry(room.into()).or_default().push(Point { at: [x, y, z], label: label.into(), kind });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Rotation;

    #[test]
    fn kept_markers_are_told_of_every_change() {
        let mut s = Secrets { on: true, ..Secrets::default() };
        let frame = Frame { rotation: Rotation::North, clay: [0, 0] };
        s.add("Room", frame, [1, 70, 1], "");
        let key = |s: &Secrets, strong| {
            let mut h = std::hash::DefaultHasher::new();
            s.marker_key("Room", frame, strong, &mut h);
            h.finish()
        };
        let first = key(&s, None);
        assert_eq!(key(&s, None), first);
        assert_ne!(key(&s, Some([1, 70, 1])), first);
        s.trapped.push([2, 70, 2]);
        let trapped = key(&s, None);
        assert_ne!(trapped, first);
        // The secret is taken.
        s.done.push(("Room".into(), s.rooms["Room"][0].at, true));
        assert_ne!(key(&s, None), trapped);
    }

    #[test]
    fn points_follow_the_room_and_import() {
        let a = Frame { rotation: Rotation::South, clay: [-200, -200] };
        let mut s = Secrets::default();
        s.add("Altar", a, [-190, 70, -180], "chest");
        let mut other = Secrets::default();
        other.load(&s.serialize());
        assert_eq!(other.rooms, s.rooms);
        let pack = r#"{"Altar":[{"blockPos":{"x":1,"y":2,"z":3},"type":"SECRET","title":"bat"},{"x":4,"y":5,"z":6,"secret":true}]}"#;
        assert_eq!(s.import(pack).map(|c| c.added), Ok(2));
        assert_eq!(s.import(pack).map(|c| (c.added, c.saved)), Ok((0, 2)));
        s.clicked(Some(("Altar", a)), a.real([1, 2, 3]), true);
        assert_eq!(s.done.len(), 1);
        assert!(s.import("[1]").is_err());
        assert_eq!(s.recent_click("Altar", a), Some(a.real([1, 2, 3])));
        assert_eq!(s.recent_click("Altar", a), None);
        // A click from another room, or from none known, is not saved here.
        let b = Frame { rotation: Rotation::South, clay: [-168, -200] };
        s.clicked(Some(("Altar", a)), [1, 2, 3], true);
        assert_eq!(s.recent_click("Spikes", b), None);
        s.clicked(None, [1, 2, 3], true);
        assert_eq!(s.recent_click("Altar", a), None);
    }

    #[test]
    fn a_secret_to_click_stays_until_it_opens() {
        let a = Frame { rotation: Rotation::South, clay: [-200, -200] };
        let room = Some(("Altar", a));
        let mut s = Secrets::default();
        let (chest, item) = (a.real([5, 70, 5]), a.real([20, 70, 5]));
        s.add("Altar", a, chest, "");
        s.add("Altar", a, item, "");
        let takeable = |at: Pos| !crate::world::secret_block(if at == chest { "minecraft:chest" } else { "minecraft:air" });
        // A later run, where neither is new. Walking past the chest leaves it;
        // the item is picked up.
        s.leave();
        for at in [chest, item] {
            s.near("Altar", a, draw::middle(at), takeable);
        }
        assert_eq!(s.shown("Altar").count(), 1);
        // A sneaking tap with an item does not open it.
        s.clicked(room, chest, false);
        assert_eq!(s.shown("Altar").count(), 1);
        assert_eq!(s.recent_click("Altar", a), Some(chest));
        // Locked, even when tapped twice before the line arrives.
        s.clicked(room, chest, true);
        s.clicked(room, chest, true);
        assert_eq!(s.shown("Altar").count(), 0);
        s.chat("That chest is locked!");
        assert_eq!(s.shown("Altar").count(), 1);
        // The line after another block's click brings nothing back.
        s.clicked(room, chest, true);
        s.clicked(room, [0, 0, 0], true);
        s.chat("That chest is locked!");
        assert_eq!(s.shown("Altar").count(), 0);
    }

    #[test]
    fn route_points_import_beside_secrets() {
        let mut s = Secrets::default();
        let pack = r##"{"Altar":[
            {"x":1.0,"y":2.0,"z":3.0,"type":"ETHERWARP","title":"Start"},
            {"x":1.0,"y":2.0,"z":3.0,"type":"SECRET"},
            {"x":2,"y":2,"z":3,"type":"NORMAL","title":"here"},
            {"blockPos":{"field_11175":3,"field_11174":4,"field_11173":5}},
            {"y":1}],
            "No Such Room":[{"x":1,"y":2,"z":3,"secret":true}]}"##;
        let want = Imported { added: 5, saved: 0, route: 3, unknown: 1, bad: 1 };
        assert_eq!(s.import(pack), Ok(want));
        let kinds: Vec<Kind> = s.rooms["Altar"].iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [Kind::Ether, Kind::Secret, Kind::Mark, Kind::Mark]);
        assert_eq!(s.rooms["Altar"][3].at, [3, 4, 5]);
        assert_eq!(s.import(pack).map(|c| (c.added, c.saved)), Ok((0, 5)));
        let mut again = Secrets::default();
        again.load(&s.serialize());
        assert_eq!(again.rooms, s.rooms);
        // An old save's words keep their meaning.
        let mut old = Secrets::default();
        old.load("secret\tAltar\t1\t2\t3\ttrue\t\nsecret\tAltar\t2\t2\t3\tfalse\thi");
        assert_eq!(old.rooms["Altar"].iter().map(|p| p.kind).collect::<Vec<_>>(), [Kind::Secret, Kind::Mark]);
        assert!(s.import(r#"{"waypoints":{}}"#).is_err());
        s.clear_all();
        assert!(s.rooms.is_empty() && s.serialize().is_empty());
    }

    #[test]
    fn an_etherwarp_finishes_its_point_until_the_next_run() {
        let a = Frame { rotation: Rotation::South, clay: [-200, -200] };
        let mut s = Secrets::default();
        s.import(r#"{"Altar":[{"x":5,"y":70,"z":5,"type":"ETHERWARP"},{"x":20,"y":70,"z":5,"type":"ETHERWARP"}]}"#).unwrap();
        let [x, y, z] = a.real([5, 70, 5]).map(f64::from);
        let on_top = [x + 0.5, y + 1.0, z + 0.5];
        // Walking onto it does nothing.
        s.follow([x + 0.5, y + 1.0, z - 9.0]);
        s.follow(on_top);
        s.near("Altar", a, on_top, |_| true);
        assert_eq!(s.shown("Altar").count(), 2);
        // The same move after the server's teleport does.
        s.follow([x + 0.5, y + 1.0, z - 9.0]);
        s.teleport_packet();
        s.follow(on_top);
        s.near("Altar", a, on_top, |_| true);
        assert_eq!(s.shown("Altar").count(), 1);
        s.route = false;
        assert_eq!(s.shown("Altar").count(), 0);
        s.route = true;
        s.leave();
        assert_eq!(s.shown("Altar").count(), 2);
    }

    /// Two secrets and a route point in one room.
    fn packed(a: Frame, pack: &str) -> Secrets {
        let mut s = Secrets::default();
        s.import(pack).unwrap();
        assert_eq!(s.shown("Altar").count(), s.rooms["Altar"].len(), "{a:?}");
        s
    }

    #[test]
    fn a_bat_or_item_takes_the_nearest_secret_in_reach() {
        let a = Frame { rotation: Rotation::East, clay: [-200, -200] };
        let pack = r#"{"Altar":[{"x":5,"y":70,"z":5,"secret":true},{"x":7,"y":70,"z":5,"secret":true},
            {"x":30,"y":70,"z":5,"type":"ETHERWARP"}]}"#;
        let mut s = packed(a, pack);
        // Three blocks from both is too far.
        assert!(!s.picked("Altar", a, a.real([2, 70, 5]), 5));
        assert_eq!(s.shown("Altar").count(), 3);
        // Two from the first, and only it goes; then the other, one by one.
        assert!(s.picked("Altar", a, a.real([3, 70, 5]), 5));
        assert_eq!(s.shown("Altar").map(|p| p.at).collect::<Vec<_>>(), [[7, 70, 5], [30, 70, 5]]);
        // Both within reach: the nearer one.
        let mut s = packed(a, pack);
        assert!(s.picked("Altar", a, a.real([6, 70, 6]), 5) && s.picked("Altar", a, a.real([6, 70, 6]), 5));
        assert!(!s.picked("Altar", a, a.real([6, 70, 6]), 5));
        let mut s = packed(a, pack);
        assert!(s.picked("Altar", a, a.real([7, 71, 5]), 5));
        assert_eq!(s.shown("Altar").next().map(|p| p.at), Some([5, 70, 5]));
        // A route point stays.
        assert!(!s.picked("Altar", a, a.real([30, 70, 5]), 5));
        // A position far outside the world is only too far.
        assert!(!s.picked("Altar", a, [i32::MAX, i32::MIN, 0], 5));
    }

    #[test]
    fn a_ghost_is_the_dead_row_with_the_own_name() {
        let mate = |name: &str, dead| Teammate { name: name.into(), class: String::new(), level: String::new(), dead };
        let team = [mate("Alex", true), mate("Me", false)];
        assert!(!ghost(&team, Some("Me")) && !ghost(&team, None));
        assert!(ghost(&team, Some("Alex")));
    }

    #[test]
    fn a_point_just_added_shows_and_stays() {
        let a = Frame { rotation: Rotation::South, clay: [-200, -200] };
        let room = Some(("Altar", a));
        let mut s = Secrets::default();
        let at = a.real([5, 70, 5]);
        // Added where one was already taken, while standing on it.
        s.add("Altar", a, at, "");
        s.clicked(room, at, true);
        s.add("Altar", a, at, "bat");
        s.near("Altar", a, draw::middle(at), |_| true);
        assert_eq!(s.shown("Altar").count(), 1);
        // The next run takes it as any other.
        s.leave();
        s.near("Altar", a, draw::middle(at), |_| true);
        assert_eq!(s.shown("Altar").count(), 0);
        // A route point on the block is kept.
        s.clear_all();
        s.import(r#"{"Altar":[{"x":5,"y":70,"z":5,"type":"ETHERWARP"}]}"#).unwrap();
        s.add("Altar", a, at, "");
        s.add("Altar", a, at, "");
        let kinds: Vec<Kind> = s.rooms["Altar"].iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [Kind::Ether, Kind::Secret]);
    }

    #[test]
    fn a_cleared_room_forgets_what_was_taken() {
        let a = Frame { rotation: Rotation::South, clay: [-200, -200] };
        let mut s = Secrets::default();
        let pack = r#"{"Altar":[{"x":5,"y":70,"z":5,"secret":true}]}"#;
        s.import(pack).unwrap();
        s.clicked(Some(("Altar", a)), a.real([5, 70, 5]), true);
        s.clear("Altar");
        s.import(pack).unwrap();
        assert_eq!(s.shown("Altar").count(), 1);
    }

    #[test]
    fn remove_says_what_went() {
        let a = Frame { rotation: Rotation::South, clay: [-200, -200] };
        let mut s = Secrets::default();
        s.import(r#"{"Altar":[{"x":5,"y":70,"z":5,"type":"ETHERWARP"},{"x":9,"y":70,"z":5,"secret":true,"title":"bat"},
            {"x":20,"y":70,"z":5,"secret":true},{"x":40,"y":70,"z":5,"type":"NORMAL"}]}"#)
            .unwrap();
        let mut remove = |x| s.remove("Altar", a, a.real([x, 70, 5]));
        assert_eq!(remove(8).as_deref(), Some("bat, 1 block away"));
        assert_eq!(remove(5).as_deref(), Some("etherwarp point, 0 blocks away"));
        assert_eq!(remove(23).as_deref(), Some("secret, 3 blocks away"));
        assert_eq!(remove(30).as_deref(), Some("route point, 10 blocks away"));
        assert_eq!(remove(30), None);
    }

    #[test]
    fn trapped_chests_come_from_the_saved_secrets() {
        let a = Frame { rotation: Rotation::South, clay: [-200, -200] };
        let mut s = Secrets::default();
        s.add("Altar", a, [-190, 70, -180], "");
        s.add("Altar", a, [-191, 70, -180], "");
        s.find_trapped(Some(("Altar", a)), |at| at == [-190, 70, -180]);
        assert_eq!(s.trapped, [[-190, 70, -180]]);
        s.find_trapped(None, |_| true);
        assert!(s.trapped.is_empty());
    }

    #[test]
    fn export_strings_import() {
        // {"Altar":[{"blockPos":{"x":1,"y":2,"z":3},"type":"SECRET"}]}, gzipped.
        let fixed = "H4sIAAAAAAAC/6tWcswpSSxSsoquVkrKyU/ODsgvVrKqVqpQsjLUUapUsjLSUapSsjKu1VEqqSxIVbJSCnZ1DnINUaqNrQUAPhIG2TwAAAA=";
        assert_eq!(Secrets::default().import(fixed).map(|c| c.added), Ok(1));
        // The same as a stored block, wrapped over two lines.
        let stored = "H4sIAAAAAAAE/wE8AMP/eyJBbHRhciI6W3siYmxvY2tQb3MiOnsieCI6MSwieSI6MiwieiI6M30s\nInR5cGUiOiJTRUNSRVQifV19PhIG2TwAAAA=\n";
        assert_eq!(Secrets::default().import(stored).map(|c| c.added), Ok(1));
        assert!(Secrets::default().import(&fixed[..40]).is_err());
        assert!(Secrets::default().import("H4sI!!").is_err());
    }

    #[test]
    fn imports_from_the_folder() {
        let folder = std::env::temp_dir().join(format!("odin_port_import_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut s = Secrets::default();
        assert!(!s.import_files(&folder, "")[0].0);
        std::fs::write(folder.join("a-Waypoint bad.json"), "nope").unwrap();
        std::fs::write(folder.join("odin_waypoints.json"), r#"{"Altar":[{"x":1,"y":2,"z":3}]}"#).unwrap();
        std::fs::write(folder.join("my pack.txt"), r#"{"Altar":[{"x":2,"y":2,"z":3}]}"#).unwrap();
        let lines = s.import_files(&folder, "");
        assert_eq!(lines.iter().map(|l| l.0).collect::<Vec<_>>(), [false, true]);
        assert_eq!(lines[1].1, "odin_waypoints.json: 1 new (1 route)");
        assert_eq!(s.import_files(&folder, "my pack.txt")[0].1, "my pack.txt: 1 new (1 route)");
        for bad in ["../x.json", "a/b.json", "a\\b.json", ".."] {
            assert!(!s.import_files(&folder, bad)[0].0, "{bad}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
