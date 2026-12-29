//! A dungeon map that reads like the game's own: rooms joined into their
//! shape, door stubs, checks and crosses. The real map picture cannot be read
//! by a mod, so it shows only what the mod knows. A room is explored once you
//! or a teammate was in it.
//!
//! White check: cleared. Green check: cleared with all secrets, or with none
//! to find. A wrong check is worse than a missing one: a rise of "Cleared"
//! marks a room you saw finish, or one that nothing else can explain.
mod arrow;
pub use arrow::{Arrow, paint};

use crate::dungeon::{Puzzle, Teammate};
use crate::scan::{DoorKind, Room, Scanner};
use mod_api::{ClientHost, EntityRef};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

const CELL: f32 = 12.0;
const GAP: f32 = 3.0;
const PITCH: f32 = CELL + GAP;
/// How wide a door is drawn.
const DOOR: f32 = 4.0;
/// Wither and blood doors are wider, to be seen at a glance.
const LOCK: f32 = 6.0;
const PAD: f32 = 3.0;
const INNER: f32 = 6.0 * PITCH - GAP;
/// Width and height in GUI pixels at scale 1, with a line for the room name.
pub const SIZE: [f32; 2] = [INNER + 2.0 * PAD, INNER + 2.0 * PAD + 10.0];

// The colours of the game's map.
const ENTRANCE: u32 = 0xFF00_7C00;
const NORMAL: u32 = 0xFF72_431B;
const UNKNOWN: u32 = 0xFF41_4141;
const FAIRY: u32 = 0xFFF2_7FA5;
const PUZZLE: u32 = 0xFFB2_4CD8;
const TRAP: u32 = 0xFFD8_7F33;
const BLOOD: u32 = 0xFFFF_0000;
const MINIBOSS: u32 = 0xFFE5_E533;
const LOCKED: u32 = 0xFF0D_0D0D;

const BACK: u32 = 0x9838_3840;
const BORDER: u32 = 0xFF8C_8C96;
const SHADE: u32 = 0xF008_0808;
const QUESTION: u32 = 0xFF0C_0C0C;
const DONE: u32 = 0xFFFF_FFFF;
const FULL: u32 = 0xFF33_FF33;
const CROSS: u32 = 0xFFFF_0000;
/// The title once every secret is found: the text green.
const ALL_FOUND: u32 = 0xFF55_FF55;
const WHITE: u32 = 0xFFFF_FFFF;
/// Ticks a teammate who went out of view is still shown where they were.
const REMEMBER: u32 = 300;

/// Ticks between a rise of "Cleared" and giving it to a room.
const SETTLE: u32 = 40;
/// A puzzle or the blood room finishing this close to a rise explains it.
const EXPLAINS: u32 = 60;
/// Ticks in a room before its mobs are surely loaded and a rise can be its own.
const INSIDE: u32 = 20;
/// This long in a room with no star means it was done before you came.
const BEFORE: u32 = 60;
/// A cell with its middle this near, each way, lies wholly inside the 40
/// blocks `World` looks for mobs in, with some to spare for moving fast.
const SIGHT: f64 = 20.0;
/// Ticks in a room before the action bar's count is surely its own.
const ARRIVED: u32 = 40;
/// A room seen to empty this near a rise is what rose.
const FRESH: u32 = 80;
/// How long back a rise looks for where teammates were.
const TRAIL: u32 = 40;
/// A star not listed this near, each way, is dead: it would be seen. As far as
/// the far edge of a cell that counts as seen.
const GONE: f64 = SIGHT + 16.0;
/// Listed this lately, it died in front of you.
const DIED: u32 = 8;
/// A star far off and not seen for this long is forgotten.
const FORGET: u32 = 1200;

#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub enum Mark {
    /// Cleared.
    White,
    /// Cleared with all its secrets.
    Green,
    Failed,
}

/// Rectangles to fill, relative to the map's corner.
pub type Fill = ([f32; 4], u32);
/// Small text: its middle, what it says and its colour.
pub type Label = ([f32; 2], String, u32);

#[derive(Default)]
pub struct View {
    /// Rooms and doors, shared until something on them changes.
    pub base: Arc<(Vec<Fill>, Vec<Label>)>,
    /// The teammates, over them.
    pub dots: Vec<Dot>,
    /// The player's marker: its style, place and yaw.
    pub arrow: Option<(Arrow, [f32; 2], f32)>,
    pub title: String,
    pub title_color: u32,
    /// Where cell 0's corner is.
    pub origin: [f32; 2],
}

/// A living teammate: where they stand, if seen, and how to draw them.
#[derive(Clone, Debug, Default)]
pub struct Mate {
    pub at: Option<[f64; 3]>,
    /// Where they were last seen, for a short while after they went out of
    /// view. Never counts as being seen.
    pub ghost: Option<[f64; 3]>,
    pub color: u32,
    pub initial: String,
    pub body: Option<EntityRef>,
}

/// A teammate on the map.
pub struct Dot {
    pub at: [f32; 2],
    pub color: u32,
    pub letter: Option<String>,
    /// Gone from view: drawn small and faded.
    pub ghost: bool,
    /// Who the dot follows between ticks.
    pub follow: Option<EntityRef>,
}

/// What this tick knows about the run.
pub struct Facts<'a> {
    pub ticks: u32,
    pub puzzles: &'a [Puzzle],
    /// The Watcher has let the party pass.
    pub blood_done: bool,
    /// "Cleared: NN%" on the sidebar.
    pub percent: u64,
    /// The room the player stands in.
    pub here: Option<usize>,
    /// Where the player stands.
    pub at: [f64; 3],
    /// The action bar's "found/max", when seen just now.
    pub secrets: Option<(u64, u64)>,
    /// Each living teammate's room; `None` when they cannot be seen.
    pub mates: &'a [Option<usize>],
    /// The starred mobs seen just now.
    pub starred: &'a [Star],
    /// "Completed Rooms" in the tab list.
    pub completed: u64,
}

/// A starred mob: its name tag's id, the room it is in and its place.
#[derive(Clone, Copy, Debug)]
pub struct Star {
    pub id: u32,
    pub room: usize,
    pub at: [f64; 3],
}

/// A starred mob that lives as far as is known.
struct Alive {
    /// Where it was first seen: it may follow players out.
    room: usize,
    at: [f64; 3],
    seen: u32,
    /// Since when it is not listed though you are near: back from afar, its
    /// name tag may take a moment to load.
    missing: Option<u32>,
}

#[derive(Clone, Copy, Default)]
struct Known {
    cleared: bool,
    failed: bool,
    /// Secrets found and in all, when last in it.
    found: Option<(u64, u64)>,
    had_starred: bool,
    /// When its last known star died in front of you.
    emptied: Option<u32>,
}

/// A rise of "Cleared" waiting to settle.
struct Rise {
    at: u32,
    /// How much the number rose.
    by: u64,
    /// The last room you stayed in.
    mine: Option<usize>,
    /// Every room a teammate was in lately.
    theirs: Vec<usize>,
    /// No teammate was out of sight lately.
    all_in_view: bool,
}

pub struct Map {
    /// "Secrets on map".
    pub secrets: bool,
    /// "Teammate letters".
    pub names: bool,
    /// "Map arrow".
    pub arrow: Arrow,
    /// "Room clear alert".
    pub clear_alert: bool,
    /// What to say about your own room; lib.rs takes it.
    pub message: Option<&'static str>,
    /// The action bar showed secrets left during this visit.
    short: bool,
    /// By the scanner's room index.
    known: Vec<Known>,
    /// Teammates' entities, by name.
    bodies: Vec<(String, EntityRef)>,
    /// Where each teammate was last seen, and when.
    last: Vec<(String, [f64; 3], u32)>,
    percent: Option<u64>,
    rises: Vec<Rise>,
    /// When puzzles and the blood room were done, each explaining a rise.
    explained: Vec<u32>,
    /// Starred mobs by their name tag's id.
    stars: HashMap<u32, Alive>,
    /// Each teammate's room over the last moments, with the tick.
    trail: Vec<(u32, Option<usize>)>,
    /// The player's room and when they walked in.
    here: (Option<usize>, u32),
    /// The last room the player stayed in long enough for a rise to be its.
    stayed: Option<usize>,
    /// A rise was this room's before all of it was seen.
    owed: bool,
    /// A star of this room was seen on this visit.
    met: bool,
    /// Cells, a bit each, seen up close from inside their room.
    seen: u64,
    drawn: (u64, Arc<(Vec<Fill>, Vec<Label>)>),
}

impl Default for Map {
    fn default() -> Self {
        Self {
            secrets: true,
            names: false,
            arrow: Arrow::default(),
            clear_alert: false,
            message: None,
            short: false,
            known: Vec::new(),
            bodies: Vec::new(),
            last: Vec::new(),
            percent: None,
            rises: Vec::new(),
            explained: Vec::new(),
            stars: HashMap::new(),
            trail: Vec::new(),
            here: (None, 0),
            stayed: None,
            owed: false,
            met: false,
            seen: 0,
            drawn: Default::default(),
        }
    }
}

/// Rooms never cleared by the "Cleared" number: they say so themselves.
fn own_rule(kind: &str) -> bool {
    matches!(kind, "ENTRANCE" | "FAIRY" | "BLOOD" | "PUZZLE")
}

fn color(kind: &str) -> u32 {
    match kind {
        "ENTRANCE" => ENTRANCE,
        "BLOOD" => BLOOD,
        "FAIRY" => FAIRY,
        "PUZZLE" => PUZZLE,
        "TRAP" => TRAP,
        "CHAMPION" => MINIBOSS,
        _ => NORMAL,
    }
}

/// The tab list calls both Blaze rooms by one name.
fn is_puzzle(room: &str, puzzle: &str) -> bool {
    room == puzzle || (puzzle == "Higher Or Lower" && matches!(room, "Higher Blaze" | "Lower Blaze"))
}

/// Columns and rows of a floor's dungeon.
fn extent(floor: &str) -> [i32; 2] {
    match floor.get(floor.len().saturating_sub(1)..).unwrap_or("") {
        "E" => [4, 4],
        "1" => [4, 5],
        "2" | "3" => [5, 5],
        "4" => [6, 5],
        _ => [6, 6],
    }
}

/// Where cell 0's corner is, so that smaller floors sit in the middle.
fn origin(scan: &Scanner, floor: &str) -> [f32; 2] {
    let size = extent(floor);
    [0, 1].map(|i| {
        let used = scan.rooms.iter().flat_map(|r| &r.cells).map(|c| c[i] + 1).max().unwrap_or(0);
        PAD + (6 - used.max(size[i])) as f32 * PITCH / 2.0
    })
}

impl Map {
    pub fn flag(&mut self, name: &str) -> Option<&mut bool> {
        match name {
            "map-secrets" => Some(&mut self.secrets),
            "map-names" => Some(&mut self.names),
            "room-clear" => Some(&mut self.clear_alert),
            _ => None,
        }
    }

    pub fn serialize(&self) -> String {
        format!("mapopt\t{}\t{}\t{}\nmaparrow\t{}\n", self.secrets, self.names, self.clear_alert, self.arrow.name())
    }

    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            if let Some(&(arrow, _)) = line.strip_prefix("maparrow\t").and_then(|n| Arrow::ALL.iter().find(|a| a.1 == n)) {
                self.arrow = arrow;
            }
            if let ["mapopt", a, b, ref rest @ ..] = line.split('\t').collect::<Vec<_>>()[..] {
                self.clear_alert = rest.first() == Some(&"true");
                if let (Ok(secrets), Ok(names)) = (a.parse(), b.parse()) {
                    (self.secrets, self.names) = (secrets, names);
                }
            }
        }
    }

    /// A new run: only the settings stay.
    pub fn reset(&mut self) {
        *self = Self { secrets: self.secrets, names: self.names, arrow: self.arrow, clear_alert: self.clear_alert, ..Default::default() };
    }

    /// The map is switched off: what changes until it is back is unknown.
    pub fn pause(&mut self) {
        (self.percent, self.here, self.stayed) = (None, (None, 0), None);
        (self.owed, self.met) = (false, false);
        self.rises.clear();
        self.explained.clear();
        self.trail.clear();
        self.message = None;
    }

    /// Whether every cell of a room has been seen up close.
    fn all_seen(&self, room: &Room) -> bool {
        room.cells.len() == crate::scan::size(room.def.shape)
            && room.cells.iter().all(|&c| self.seen >> bit(c) & 1 == 1)
    }

    /// Picks the teammates out of the real players, hidden ones too.
    pub fn find(&mut self, host: &dyn ClientHost, players: Vec<EntityRef>, team: &[Teammate], own: &str) {
        self.bodies.clear();
        for e in players {
            if let Some(name) = e.name(host).filter(|n| n != own && team.iter().any(|t| t.name == *n)) {
                self.bodies.push((name, e));
            }
        }
    }

    /// The living teammates, where the last search can still see them.
    pub fn mates(&mut self, host: &dyn ClientHost, team: &[Teammate], own: &str, ticks: u32) -> Vec<Mate> {
        let bodies = std::mem::take(&mut self.bodies);
        let mates = self.lineup(team, own, ticks, |name| {
            let body = bodies.iter().find(|b| b.0 == name)?.1;
            Some((body, body.position(host)?))
        });
        self.bodies = bodies;
        mates
    }

    /// `see` gives a teammate's entity and place, when in view.
    fn lineup(
        &mut self,
        team: &[Teammate],
        own: &str,
        ticks: u32,
        see: impl Fn(&str) -> Option<(EntityRef, [f64; 3])>,
    ) -> Vec<Mate> {
        let living = || team.iter().filter(|t| !t.dead && t.name != own);
        // The dead are forgotten at once.
        self.last.retain(|l| ticks.wrapping_sub(l.2) <= REMEMBER && living().any(|t| t.name == l.0));
        let letters = |name: &str, n| name.chars().take(n).collect::<String>();
        living()
            .map(|t| {
                let seen = see(&t.name);
                let last = self.last.iter().position(|l| l.0 == t.name);
                if let Some((_, at)) = seen {
                    match last {
                        Some(i) => (self.last[i].1, self.last[i].2) = (at, ticks),
                        None => self.last.push((t.name.clone(), at, ticks)),
                    }
                }
                // Two letters where one would not tell them apart.
                let first = letters(&t.name, 1);
                let shared = living().filter(|o| letters(&o.name, 1).eq_ignore_ascii_case(&first)).count() > 1;
                Mate {
                    at: seen.map(|s| s.1),
                    ghost: last.filter(|_| seen.is_none()).map(|i| self.last[i].1),
                    color: crate::leap::color(&t.class),
                    initial: letters(&t.name, if shared { 2 } else { 1 }),
                    body: seen.map(|s| s.0),
                }
            })
            .collect()
    }

    /// Marks rooms from what is known now, and counts teammates' rooms as seen.
    pub fn update(&mut self, scan: &mut Scanner, facts: &Facts) {
        self.known.resize(scan.rooms.len(), Known::default());
        let ticks = facts.ticks;
        let entered = self.here.0 != facts.here;
        if entered {
            self.here = (facts.here, ticks);
            (self.short, self.owed, self.met) = (false, false, false);
        }
        self.follow(facts);
        let own_mark = |map: &Self, scan: &Scanner| facts.here.and_then(|i| map.mark_of(i, &scan.rooms[i]));
        let before = own_mark(self, scan);
        let inside = ticks.wrapping_sub(self.here.1);
        if inside >= INSIDE {
            self.stayed = facts.here;
        }
        if let Some(i) = facts.here {
            for &cell in &scan.rooms[i].cells {
                let [x, z] = cell.map(|c| f64::from(crate::rooms::center(c)));
                if (x - facts.at[0]).abs().max((z - facts.at[2]).abs()) <= SIGHT {
                    self.seen |= 1 << bit(cell);
                }
            }
        }
        for &i in facts.mates.iter().flatten() {
            scan.rooms[i].visited = true;
        }
        self.trail.retain(|t| ticks.wrapping_sub(t.0) <= TRAIL);
        self.trail.extend(facts.mates.iter().map(|&room| (ticks, room)));
        // The tab list and the Watcher say it, wherever the room is. What is
        // done at the first look explains no later rise.
        let first = self.percent.is_none();
        for (i, room) in scan.rooms.iter_mut().enumerate() {
            let puzzle = facts.puzzles.iter().find(|p| is_puzzle(room.def.name, &p.name)).map(|p| p.mark);
            let done = puzzle == Some('✔') || (facts.blood_done && room.def.kind == "BLOOD");
            self.known[i].failed = puzzle == Some('✖');
            if done && !self.known[i].cleared {
                self.known[i].cleared = true;
                if !first {
                    self.explained.push(ticks);
                }
            }
            room.visited |= done || self.known[i].failed;
        }
        if let (Some(i), Some((found, max))) = (facts.here, facts.secrets) {
            // Early on the bar may still show the last room's. Later any count
            // is this room's: the room list may be out of date.
            let own = inside >= BEFORE || (inside >= ARRIVED && max == u64::from(scan.rooms[i].def.secrets));
            if own && max > 0 {
                self.known[i].found = Some((found.min(max), max));
                self.short |= found < max;
            }
        }
        // A rejoined run jumps from nothing to a lot; that is no single room.
        if let Some(old) = self.percent.filter(|&old| facts.percent > old && (old > 0 || facts.percent <= 15)) {
            let mut theirs: Vec<usize> = self.trail.iter().filter_map(|t| t.1).collect();
            theirs.sort_unstable();
            theirs.dedup();
            let all_in_view = self.trail.iter().all(|t| t.1.is_some());
            self.rises.push(Rise { at: ticks, by: facts.percent - old, mine: self.stayed, theirs, all_in_view });
        }
        self.percent = Some(facts.percent);
        while self.rises.first().is_some_and(|r| ticks.wrapping_sub(r.at) >= SETTLE) {
            let rise = self.rises.remove(0);
            self.settle(scan, facts, &rise);
        }
        self.explained.retain(|&e| ticks.wrapping_sub(e) <= EXPLAINS + SETTLE);
        if let Some(i) = facts.here {
            if self.owed && self.done(scan, i) && self.all_seen(&scan.rooms[i]) {
                self.clear(i);
            }
        }
        // Your own room's new mark. A room walked into with its mark, or
        // green from secrets never seen missing, is no news.
        let after = own_mark(self, scan);
        let special = facts.here.is_some_and(|i| matches!(scan.rooms[i].def.kind, "ENTRANCE" | "FAIRY"));
        if !entered && !special && before != after {
            match after {
                Some(Mark::White) => self.message = Some("Room Cleared!"),
                Some(Mark::Green) if before != Some(Mark::White) || self.short => self.message = Some("Room Complete!"),
                _ => {}
            }
        }
        // Done before you came, out of anyone's sight. A rise being weighed
        // goes first: it may be this very room's.
        if let Some(i) = facts.here.filter(|_| self.rises.is_empty() && inside >= BEFORE && !self.met) {
            let room = &scan.rooms[i];
            let kind = room.def.kind;
            let usual = matches!(kind, "NORMAL" | "RARE") || (kind == "CHAMPION" && self.known[i].had_starred);
            if usual && self.done(scan, i) && self.all_seen(room) {
                self.clear(i);
            }
        }
    }

    /// Keeps count of the starred mobs, which have no death to watch for.
    fn follow(&mut self, facts: &Facts) {
        let ticks = facts.ticks;
        for star in facts.starred {
            let alive = self.stars.entry(star.id).or_insert(Alive { room: star.room, at: star.at, seen: ticks, missing: None });
            (alive.at, alive.seen, alive.missing) = (star.at, ticks, None);
            let room = alive.room;
            if let Some(known) = self.known.get_mut(room) {
                known.had_starred = true;
            }
            if facts.here == Some(room) {
                (self.owed, self.met) = (false, true);
            }
        }
        let mut died = Vec::new();
        let looked = &mut self.seen;
        self.stars.retain(|id, alive| {
            if facts.starred.iter().any(|s| s.id == *id) {
                return true;
            }
            let age = ticks.wrapping_sub(alive.seen);
            if (alive.at[0] - facts.at[0]).abs() > GONE || (alive.at[2] - facts.at[2]).abs() > GONE {
                alive.missing = None;
                if age > FORGET {
                    // Where it stood has to be looked at again.
                    if let Some(cell) = crate::rooms::cell(alive.at[0], alive.at[2]) {
                        *looked &= !(1 << bit(cell));
                    }
                }
                return age <= FORGET;
            }
            if age <= DIED {
                died.push((alive.room, ticks));
                return false;
            }
            let gone = ticks.wrapping_sub(*alive.missing.get_or_insert(ticks)) >= INSIDE;
            if gone {
                // Died after it was last seen, but not before your eyes.
                died.push((alive.room, alive.seen));
            }
            !gone
        });
        for (room, at) in died {
            if !self.left(room) {
                if let Some(known) = self.known.get_mut(room) {
                    known.emptied = Some(known.emptied.map_or(at, |e| e.max(at)));
                }
            }
        }
    }

    /// A known starred mob is left in the room.
    fn left(&self, room: usize) -> bool {
        self.stars.values().any(|s| s.room == room)
    }

    /// Nothing is known to keep it from being cleared, and it is not yet.
    fn done(&self, scan: &Scanner, i: usize) -> bool {
        !self.known[i].cleared && !own_rule(scan.rooms[i].def.kind) && !self.left(i)
    }

    /// Every secret found; a room with none has them all.
    fn full(&self, i: usize, room: &Room) -> bool {
        match self.known.get(i).and_then(|k| k.found) {
            Some((found, max)) => found >= max,
            None => room.def.secrets == 0,
        }
    }

    fn clear(&mut self, room: usize) {
        self.known[room].cleared = true;
    }

    /// Gives a rise of "Cleared" to the rooms it stands for.
    fn settle(&mut self, scan: &Scanner, facts: &Facts, rise: &Rise) {
        // How many rooms the floor has, as for the score.
        let total = match (facts.completed, facts.percent) {
            (0, _) | (_, 0) => 0,
            (done, percent) => (done as f64 / (percent as f64 / 100.0) + 0.4) as u64,
        };
        let mut rooms = ((rise.by * total) as f64 / 100.0 + 0.4).max(1.0) as usize;
        // Each puzzle or blood room takes one, from the rise nearest to it.
        let waiting = &self.rises;
        self.explained.retain(|&e| {
            let far = e.abs_diff(rise.at);
            let takes = rooms > 0 && far <= EXPLAINS && !waiting.iter().any(|r| e.abs_diff(r.at) < far);
            rooms -= usize::from(takes);
            !takes
        });
        if rooms == 0 {
            return;
        }
        // Rooms you saw finish, the oldest first.
        let mut saw: Vec<(u32, usize)> = (0..self.known.len())
            .filter(|&i| self.done(scan, i) && self.all_seen(&scan.rooms[i]))
            .filter_map(|i| Some((self.known[i].emptied.filter(|e| e.abs_diff(rise.at) <= FRESH)?, i)))
            .collect();
        saw.sort_unstable();
        let trap = |i: usize| scan.rooms[i].def.kind == "TRAP";
        // A trap has no mobs to watch: all its secrets stand for that.
        if let Some(i) = rise.mine.filter(|&i| trap(i) && self.done(scan, i) && self.full(i, &scan.rooms[i])) {
            if saw.iter().all(|s| s.1 != i) {
                saw.push((u32::MAX, i));
            }
        }
        for (_, i) in saw {
            if rooms > 0 {
                self.clear(i);
                rooms -= 1;
            }
        }
        // What is left over goes only where nothing else can explain it.
        if rooms > 0 {
            let mut could: Vec<usize> = rise.theirs.iter().copied().filter(|&i| self.done(scan, i)).collect();
            let mine = rise.mine.filter(|&i| self.done(scan, i));
            if let Some(i) = mine.filter(|&i| (self.known[i].had_starred || trap(i)) && !could.contains(&i)) {
                could.push(i);
            }
            if could.is_empty() {
                could.extend(mine);
            }
            // A room with mobs last seen alive, now too far off to tell, may be
            // the one that rose. Then nobody gets it.
            let unsure = |i: usize| {
                let open = !self.known[i].cleared && !own_rule(scan.rooms[i].def.kind);
                open && self.left(i) && !self.stars.values().any(|s| s.room == i && s.seen == facts.ticks)
            };
            let known = !rise.theirs.iter().copied().chain(rise.mine).any(unsure);
            if known && rise.all_in_view && could.len() <= rooms {
                for i in could {
                    let alone = mine == Some(i) && !rise.theirs.contains(&i);
                    if !alone || self.all_seen(&scan.rooms[i]) {
                        self.clear(i);
                    } else if facts.here == Some(i) {
                        // Mobs may wait where you have not been.
                        self.owed = true;
                    }
                }
            }
        }
        // Yours by what you saw, but a corner is still unseen.
        if let Some(i) = facts.here {
            let lately = self.known[i].emptied.is_some_and(|e| e.abs_diff(rise.at) <= FRESH);
            if lately && self.done(scan, i) && !self.all_seen(&scan.rooms[i]) {
                self.owed = true;
            }
            // Or its last mobs went just out of sight: a look nearby shows
            // whether they died.
            let stars = || self.stars.values().filter(|s| s.room == i);
            let out = stars().all(|s| s.seen != facts.ticks && s.seen.abs_diff(rise.at) <= FRESH);
            if out && stars().next().is_some() && !self.known[i].cleared && !own_rule(scan.rooms[i].def.kind) {
                self.owed = true;
            }
        }
    }

    fn mark_of(&self, i: usize, room: &Room) -> Option<Mark> {
        // The game's map shows none on the entrance.
        if room.def.kind == "ENTRANCE" {
            return None;
        }
        let known = self.known.get(i).copied().unwrap_or_default();
        if known.failed {
            return Some(Mark::Failed);
        }
        known.cleared.then_some(if self.full(i, room) { Mark::Green } else { Mark::White })
    }

    /// The "2/4" under a room, when there is something left to say.
    fn count(&self, i: usize, room: &Room) -> Option<String> {
        // Not under the arrow: the line below the map says it for your own room.
        let (found, max) = self.known.get(i)?.found.filter(|_| self.secrets && self.here.0 != Some(i))?;
        (self.mark_of(i, room) != Some(Mark::Green)).then(|| format!("{found}/{max}"))
    }

    /// Everything that stays still: background, rooms, doors and their marks.
    fn draw_base(&self, scan: &Scanner, [left, top]: [f32; 2]) -> (Vec<Fill>, Vec<Label>) {
        let side = SIZE[0];
        let mut fills = vec![([0.0, 0.0, side, side], BACK)];
        for edge in [[0.0, 0.0, side, 1.0], [0.0, side - 1.0, side, 1.0], [0.0, 1.0, 1.0, side - 2.0], [side - 1.0, 1.0, 1.0, side - 2.0]] {
            fills.push((edge, BORDER));
        }
        let mut labels = Vec::new();
        let at = |c: [i32; 2]| [left + c[0] as f32 * PITCH, top + c[1] as f32 * PITCH];
        let visited = |cell| scan.at(cell).is_some_and(|i| scan.rooms[i].visited);
        // From one cell to another, at most a neighbour or a square of four.
        let span = |a: [i32; 2], b: [i32; 2]| {
            let ([x, y], [x2, y2]) = (at(a), at(b));
            [x, y, x2 - x + CELL, y2 - y + CELL]
        };
        let mut marks = Vec::new();
        for (i, room) in scan.rooms.iter().enumerate().filter(|r| r.1.visited) {
            let paint = color(room.def.kind);
            let cells = &room.cells;
            let min = [0, 1].map(|a| cells.iter().map(|c| c[a]).min().unwrap_or(0));
            let max = [0, 1].map(|a| cells.iter().map(|c| c[a]).max().unwrap_or(0));
            // The corner of an L has a neighbour both ways.
            let beside = |c: [i32; 2], a: usize| cells.iter().copied().find(|o| o[a] != c[a] && o[1 - a] == c[1 - a] && (o[a] - c[a]).abs() == 1);
            let elbow = cells.iter().copied().find(|&c| cells.len() == 3 && beside(c, 0).is_some() && beside(c, 1).is_some());
            if (max[0] - min[0] + 1) * (max[1] - min[1] + 1) == cells.len() as i32 {
                fills.push((span(min, max), paint));
            } else if let Some(c) = elbow {
                for other in [beside(c, 0), beside(c, 1)].into_iter().flatten() {
                    fills.push((span(c.min(other), c.max(other)), paint));
                }
            } else {
                fills.extend(cells.iter().map(|&c| (span(c, c), paint)));
            }
            // One mark, in the room's leftmost square, the top one of those.
            let first = cells.iter().copied().min_by_key(|c| [c[0], c[1]]).unwrap_or(min);
            marks.push((at(first).map(|v| v + CELL / 2.0), self.mark_of(i, room), self.count(i, room)));
        }
        let doors = || scan.doors.iter().filter(|d| d.cells.into_iter().any(visited));
        let mut unknown: Vec<[i32; 2]> = doors().flat_map(|d| d.cells).filter(|&c| !visited(c)).collect();
        unknown.sort_unstable();
        unknown.dedup();
        for &cell in &unknown {
            let [x, y] = at(cell);
            fills.push(([x, y, CELL, CELL], UNKNOWN));
            question([x + CELL / 2.0, y + CELL / 2.0], &mut fills);
        }
        for door in doors() {
            let [a, b] = door.cells;
            let kinds = door.cells.map(|c| scan.at(c).filter(|_| visited(c)).map(|i| scan.rooms[i].def.kind));
            let special = |not: &str| {
                kinds.into_iter().flatten().map(|k| (k, color(k))).find(|k| k.1 != NORMAL && k.0 != not).map(|k| k.1)
            };
            // The scanner turns an opened wither or blood door into a normal one.
            let paint = match door.kind {
                DoorKind::Wither => LOCKED,
                DoorKind::Blood => BLOOD,
                _ if kinds.contains(&Some("BLOOD")) => BLOOD,
                _ if kinds.contains(&None) => UNKNOWN,
                _ => special("FAIRY").or_else(|| special("")).unwrap_or(NORMAL),
            };
            let [x, y] = at(a);
            let wide = if door.kind == DoorKind::Normal { DOOR } else { LOCK };
            let inset = (CELL - wide) / 2.0;
            let across = b[0] != a[0];
            let rect = if across { [x + CELL, y + inset, GAP, wide] } else { [x + inset, y + CELL, wide, GAP] };
            fills.push((rect, paint));
        }
        for ([x, y], mark, count) in marks {
            let lift = if mark.is_some() && count.is_some() { 2.5 } else { 0.0 };
            match mark {
                Some(Mark::White) => check([x, y - lift], DONE, &mut fills),
                Some(Mark::Green) => check([x, y], FULL, &mut fills),
                Some(Mark::Failed) => cross([x, y - lift], &mut fills),
                None => {}
            }
            if let Some(count) = count {
                labels.push(([x, y + if mark.is_some() { 3.0 } else { 0.0 }], count, DONE));
            }
        }
        (fills, labels)
    }

    /// `yaw` is the player's, in degrees; `found` the room's secrets so far.
    pub fn view(&mut self, scan: &Scanner, floor: &str, player: [f64; 3], yaw: f32, found: Option<(u64, u64)>, mates: &[Mate]) -> View {
        let origin = origin(scan, floor);
        let mut key = DefaultHasher::new();
        origin.map(f32::to_bits).hash(&mut key);
        for (i, room) in scan.rooms.iter().enumerate() {
            (room.def.name, &room.cells, room.visited).hash(&mut key);
            (self.mark_of(i, room), self.count(i, room)).hash(&mut key);
        }
        for d in &scan.doors {
            (d.cells, d.kind as u8).hash(&mut key);
        }
        let key = key.finish();
        if self.drawn.0 != key || self.drawn.1.0.is_empty() {
            self.drawn = (key, Arc::new(self.draw_base(scan, origin)));
        }
        let dots = mates.iter().filter_map(|mate| {
            let ghost = mate.at.is_none();
            Some(Dot {
                at: point(origin, mate.at.or(mate.ghost)?),
                color: mate.color,
                letter: (self.names && !ghost).then(|| mate.initial.clone()),
                ghost,
                follow: mate.body,
            })
        });
        let dots = dots.collect();
        let (title, title_color) = self.title(scan, found);
        let arrow = Some((self.arrow, point(origin, player), yaw));
        View { base: self.drawn.1.clone(), dots, arrow, title, title_color, origin }
    }

    /// The room you are in and its secrets, with the colour to write it in.
    /// `live` is the action bar's count, when seen just now.
    fn title(&self, scan: &Scanner, live: Option<(u64, u64)>) -> (String, u32) {
        let Some((i, room)) = scan.here_room() else { return (String::new(), WHITE) };
        let (name, max) = (room.def.name, u64::from(room.def.secrets));
        if max == 0 {
            return (name.to_string(), WHITE);
        }
        let known = self.known.get(i).and_then(|k| k.found);
        match live.filter(|l| l.1 == max).or(known) {
            Some((found, max)) => (format!("{name} {found}/{max}"), if found >= max { ALL_FOUND } else { WHITE }),
            None => (format!("{name} ?/{max}"), WHITE),
        }
    }
}

fn bit([x, z]: [i32; 2]) -> i32 {
    x + 6 * z
}

/// World position to a point on the map. A cell is 32 blocks.
fn point(origin: [f32; 2], at: [f64; 3]) -> [f32; 2] {
    [(at[0], origin[0]), (at[2], origin[1])]
        .map(|(v, o)| (o + ((v + 201.0) / 32.0).clamp(0.0, 6.0) as f32 * PITCH - GAP / 2.0).clamp(2.5, SIZE[0] - 2.5))
}

impl View {
    /// Moves the teammates' dots to where they are drawn this frame.
    pub fn follow(&mut self, at: impl Fn(EntityRef) -> Option<[f64; 3]>) {
        let origin = self.origin;
        for dot in &mut self.dots {
            if let Some(now) = dot.follow.and_then(&at) {
                dot.at = point(origin, now);
            }
        }
    }

    /// Moves the arrow, each frame: ticks alone would turn it in steps.
    pub fn turn(&mut self, player: [f64; 3], yaw: f32) {
        if let Some((_, at, turned)) = &mut self.arrow {
            (*at, *turned) = (point(self.origin, player), yaw);
        }
    }
}

/// Pixel art with its middle at `at`, over a dark edge.
fn glyph(at: [f32; 2], size: [f32; 2], parts: &[[f32; 4]], color: u32, out: &mut Vec<Fill>) {
    let [left, top] = [0, 1].map(|i| (at[i] - size[i] / 2.0).floor());
    out.extend(parts.iter().map(|&[x, y, w, h]| ([left + x - 1.0, top + y - 1.0, w + 2.0, h + 2.0], SHADE)));
    out.extend(parts.iter().map(|&[x, y, w, h]| ([left + x, top + y, w, h], color)));
}

fn check(at: [f32; 2], color: u32, out: &mut Vec<Fill>) {
    let parts = [[0.0, 2.0], [1.0, 3.0], [2.0, 4.0], [3.0, 3.0], [4.0, 2.0], [5.0, 1.0], [6.0, 0.0]].map(|[x, y]| [x, y, 1.0, 2.0]);
    glyph(at, [7.0, 6.0], &parts, color, out);
}

fn cross(at: [f32; 2], out: &mut Vec<Fill>) {
    let parts: Vec<[f32; 4]> = (0..6).flat_map(|i| [i as f32, 5.0 - i as f32].map(|x| [x, i as f32, 2.0, 1.0])).collect();
    glyph(at, [7.0, 6.0], &parts, CROSS, out);
}

fn question(at: [f32; 2], out: &mut Vec<Fill>) {
    let parts = [[1.0, 0.0, 3.0, 1.0], [0.0, 1.0, 2.0, 1.0], [3.0, 1.0, 2.0, 2.0], [2.0, 3.0, 2.0, 2.0], [2.0, 6.0, 2.0, 1.0]];
    // Black on grey needs no dark edge.
    let [left, top] = [at[0] - 2.5, at[1] - 3.5].map(f32::floor);
    out.extend(parts.map(|[x, y, w, h]| ([left + x, top + y, w, h], QUESTION)));
}

#[cfg(test)]
mod tests;
