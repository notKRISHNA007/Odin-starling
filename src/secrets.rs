//! Secret waypoints saved per room, in Odin's room coordinates, so Odin
//! waypoint packs can be imported.
use crate::data;
use crate::draw::{self, AQUA, GOLD};
use crate::json::{self, Json};
use crate::scan::{Frame, Pos};
use crate::unpack::unpack;
use mod_api::{WorldDrawContext, WorldLine};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub at: Pos,
    pub label: String,
    pub secret: bool,
}

/// What one pack file held.
#[derive(Debug, Default, PartialEq)]
pub struct Imported {
    pub added: usize,
    pub saved: usize,
    /// Etherwarp steps of a route, which are not supported yet.
    pub route: usize,
    /// Points in rooms the scanner does not know, so they never show.
    pub unknown: usize,
    pub bad: usize,
}

impl Imported {
    fn summary(&self) -> String {
        let mut out = format!("{} new", self.added);
        for (count, what) in [
            (self.saved, "already saved"),
            (self.route, "route points skipped"),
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
    rooms: BTreeMap<String, Vec<Point>>,
    /// Secrets taken this run, as room and room position.
    done: Vec<(String, Pos)>,
    /// The clicked block, when, and the room it was in.
    last_click: Option<(Pos, Instant, Option<(String, [i32; 2])>)>,
    pub dirty: bool,
}

impl Default for Secrets {
    fn default() -> Self {
        Self { on: true, rooms: BTreeMap::new(), done: Vec::new(), last_click: None, dirty: false }
    }
}

fn clean(label: &str) -> String {
    label.replace(['\t', '\n', '\r'], " ")
}

impl Secrets {
    pub fn leave(&mut self) {
        self.done.clear();
        self.last_click = None;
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
        list.retain(|p| p.at != at);
        list.push(Point { at, label: clean(label), secret: true });
        self.dirty = true;
        list.len()
    }

    /// Removes the room's point nearest to `world`.
    pub fn remove(&mut self, room: &str, frame: Frame, world: Pos) -> bool {
        let at = frame.relative(world);
        let far = |p: &Point| (0..3).map(|i| (p.at[i] - at[i]).pow(2)).sum::<i32>();
        let Some(list) = self.rooms.get_mut(room) else { return false };
        let Some(i) = (0..list.len()).min_by_key(|&i| far(&list[i])) else { return false };
        list.remove(i);
        self.dirty = true;
        true
    }

    pub fn clear(&mut self, room: &str) {
        self.dirty |= self.rooms.remove(room).is_some();
    }

    pub fn clear_all(&mut self) {
        self.dirty |= !self.rooms.is_empty();
        self.rooms.clear();
        self.done.clear();
    }

    fn take(&mut self, room: &str, near: impl Fn(Pos) -> bool) {
        for p in self.rooms.get(room).into_iter().flatten().filter(|p| p.secret && near(p.at)) {
            if !self.done.iter().any(|d| d.0 == room && d.1 == p.at) {
                self.done.push((room.into(), p.at));
            }
        }
    }

    /// A right-clicked block takes the secret on it.
    pub fn clicked(&mut self, room: Option<(&str, Frame)>, world: Pos) {
        let at = room.map(|(name, frame)| (name.to_string(), frame.clay));
        self.last_click = Some((world, Instant::now(), at));
        if let Some((room, frame)) = room {
            self.take(room, |p| frame.real(p) == world);
        }
    }

    /// Items and bats: standing next to the point takes it.
    pub fn near(&mut self, room: &str, frame: Frame, player: [f64; 3]) {
        self.take(room, |p| {
            let m = draw::middle(frame.real(p));
            (0..3).map(|i| (m[i] - player[i]).powi(2)).sum::<f64>() < 2.25
        });
    }

    pub fn draw(&self, draw: &mut dyn WorldDrawContext, room: &str, frame: Frame) {
        if !self.on {
            return;
        }
        let mut lines: Vec<WorldLine> = Vec::new();
        for p in self.rooms.get(room).into_iter().flatten() {
            if self.done.iter().any(|d| d.0 == room && d.1 == p.at) {
                continue;
            }
            let at = frame.real(p.at);
            draw::cube(at, if p.secret { AQUA } else { GOLD }, &mut lines);
            if !p.label.is_empty() {
                let mid = draw::middle(at);
                draw::tag(draw, [mid[0], mid[1] + 1.0, mid[2]], &p.label);
            }
        }
        if !lines.is_empty() {
            let _ = draw.lines(&lines);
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
                if kind == Some("ETHERWARP") {
                    count.route += 1;
                    continue;
                }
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
                if list.iter().any(|p| p.at == [x, y, z]) {
                    count.saved += 1;
                    continue;
                }
                list.push(Point {
                    at: [x, y, z],
                    label: clean(point.get("title").and_then(Json::text).unwrap_or_default()),
                    secret: kind == Some("SECRET") || point.get("secret") == Some(&Json::Bool(true)),
                });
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
                out += &format!("secret\t{room}\t{x}\t{y}\t{z}\t{}\t{}\n", p.secret, p.label);
            }
        }
        out
    }

    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            let ["secret", room, x, y, z, secret, label] = parts[..] else { continue };
            if let (Ok(x), Ok(y), Ok(z), Ok(secret)) = (x.parse(), y.parse(), z.parse(), secret.parse()) {
                self.rooms.entry(room.into()).or_default().push(Point { at: [x, y, z], label: label.into(), secret });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Rotation;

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
        s.clicked(Some(("Altar", a)), a.real([1, 2, 3]));
        assert_eq!(s.done.len(), 1);
        assert!(s.import("[1]").is_err());
        assert_eq!(s.recent_click("Altar", a), Some(a.real([1, 2, 3])));
        assert_eq!(s.recent_click("Altar", a), None);
        // A click from another room, or from none known, is not saved here.
        let b = Frame { rotation: Rotation::South, clay: [-168, -200] };
        s.clicked(Some(("Altar", a)), [1, 2, 3]);
        assert_eq!(s.recent_click("Spikes", b), None);
        s.clicked(None, [1, 2, 3]);
        assert_eq!(s.recent_click("Altar", a), None);
    }

    #[test]
    fn route_steps_are_skipped_and_counted() {
        let mut s = Secrets::default();
        let pack = r##"{"Altar":[
            {"x":1.0,"y":2.0,"z":3.0,"type":"ETHERWARP","title":"Start"},
            {"x":1.0,"y":2.0,"z":3.0,"type":"SECRET"},
            {"x":2,"y":2,"z":3,"type":"NORMAL","title":"here"},
            {"blockPos":{"field_11175":3,"field_11174":4,"field_11173":5}},
            {"y":1}],
            "No Such Room":[{"x":1,"y":2,"z":3,"secret":true}]}"##;
        let want = Imported { added: 4, saved: 0, route: 1, unknown: 1, bad: 1 };
        assert_eq!(s.import(pack), Ok(want));
        assert_eq!(s.rooms["Altar"].iter().map(|p| p.secret).collect::<Vec<_>>(), [true, false, false]);
        assert_eq!(s.rooms["Altar"][2].at, [3, 4, 5]);
        assert!(s.import(r#"{"waypoints":{}}"#).is_err());
        s.clear_all();
        assert!(s.rooms.is_empty() && s.serialize().is_empty());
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
        assert_eq!(lines[1].1, "odin_waypoints.json: 1 new");
        assert_eq!(s.import_files(&folder, "my pack.txt")[0].1, "my pack.txt: 1 new");
        for bad in ["../x.json", "a/b.json", "a\\b.json", ".."] {
            assert!(!s.import_files(&folder, bad)[0].0, "{bad}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
