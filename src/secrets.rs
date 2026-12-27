//! Secret waypoints saved per room, in Odin's room coordinates, so Odin
//! waypoint packs can be imported.
use crate::draw::{self, AQUA, GOLD};
use crate::json::{self, Json};
use crate::scan::{Frame, Pos};
use mod_api::{WorldDrawContext, WorldLine};
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub at: Pos,
    pub label: String,
    pub secret: bool,
}

pub struct Secrets {
    pub on: bool,
    rooms: BTreeMap<String, Vec<Point>>,
    /// Secrets taken this run, as room and room position.
    done: Vec<(String, Pos)>,
    last_click: Option<(Pos, Instant)>,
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
    pub fn recent_click(&mut self) -> Option<Pos> {
        self.last_click.take().filter(|c| c.1.elapsed().as_secs() < 10).map(|c| c.0)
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

    fn take(&mut self, room: &str, near: impl Fn(Pos) -> bool) {
        for p in self.rooms.get(room).into_iter().flatten().filter(|p| p.secret && near(p.at)) {
            if !self.done.iter().any(|d| d.0 == room && d.1 == p.at) {
                self.done.push((room.into(), p.at));
            }
        }
    }

    /// A right-clicked block takes the secret on it.
    pub fn clicked(&mut self, room: Option<(&str, Frame)>, world: Pos) {
        self.last_click = Some((world, Instant::now()));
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

    /// Adds the points of an Odin pack file. Returns how many were new.
    pub fn import(&mut self, json: &str) -> Result<usize, String> {
        let Some(Json::Object(rooms)) = json::parse(json) else { return Err("Not a waypoint pack".into()) };
        let mut added = 0;
        for (room, points) in &rooms {
            let Json::List(points) = points else { continue };
            for point in points {
                // Older packs keep x, y and z on the point itself.
                let pos = point.get("blockPos").unwrap_or(point);
                let get = |k: &str| pos.get(k).and_then(Json::whole);
                let (Some(x), Some(y), Some(z)) = (get("x"), get("y"), get("z")) else { continue };
                let list = self.rooms.entry(clean(room)).or_default();
                if list.iter().any(|p| p.at == [x, y, z]) {
                    continue;
                }
                list.push(Point {
                    at: [x, y, z],
                    label: clean(point.get("title").and_then(Json::text).unwrap_or_default()),
                    secret: point.get("type").and_then(Json::text) == Some("SECRET")
                        || point.get("secret") == Some(&Json::Bool(true)),
                });
                added += 1;
            }
        }
        self.dirty |= added > 0;
        Ok(added)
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
        assert_eq!(s.import(pack), Ok(2));
        assert_eq!(s.import(pack), Ok(0));
        s.clicked(Some(("Altar", a)), a.real([1, 2, 3]));
        assert_eq!(s.done.len(), 1);
        assert!(s.import("[1]").is_err());
        assert_eq!(s.recent_click(), Some(a.real([1, 2, 3])));
        assert_eq!(s.recent_click(), None);
    }
}
