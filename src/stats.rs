//! Port of Odin's `ActionBarListener`/`PlayerDisplay` and the FPS/ping HUD.
use crate::text::{number, strip_codes};
use std::time::{Duration, Instant};

/// Each stat's icon: Hypixel's custom glyph, then the older symbol.
const HEALTH: [char; 2] = ['\u{E010}', '❤'];
const MANA: [char; 2] = ['\u{E003}', '✎'];
const DEFENSE: [char; 2] = ['\u{E008}', '❈'];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub health: Option<(u64, u64)>,
    pub mana: Option<(u64, u64)>,
    pub defense: Option<u64>,
}

impl Stats {
    /// Reads one action bar line. A stat that is missing keeps its last value,
    /// because Hypixel replaces parts of the bar with ability messages.
    pub fn read(&mut self, action_bar: &str) {
        let line = strip_codes(action_bar);
        let pair = |icons| {
            let (a, b) = before(&line, icons)?.split_once('/')?;
            Some((number(a)?, number(b)?))
        };
        self.health = pair(HEALTH).or(self.health);
        self.mana = pair(MANA).or(self.mana);
        self.defense = before(&line, DEFENSE).and_then(number).or(self.defense);
    }
}

/// The run of digits, commas and slashes right before the first of `icons`.
fn before(line: &str, icons: [char; 2]) -> Option<&str> {
    let end = line.find(|c| icons.contains(&c))?;
    let head = &line[..end];
    let start = head.trim_end_matches(|c: char| c.is_ascii_digit() || c == ',' || c == '/').len();
    (start < end).then(|| &head[start..])
}

/// "3/7 Secrets" on the action bar is the current room's.
pub fn room_secrets(action_bar: &str) -> Option<(u64, u64)> {
    let line = strip_codes(action_bar);
    let (head, _) = line.split_once(" Secrets")?;
    let (found, max) = head.split_whitespace().last()?.split_once('/')?;
    Some((number(found)?, number(max)?))
}

#[derive(Debug, Default)]
pub struct Performance {
    frames: u32,
    time: Duration,
    pub fps: u32,
    pub ping: Option<u32>,
    pub tps: Tps,
}

impl Performance {
    pub fn frame(&mut self, elapsed: Duration) {
        self.frames += 1;
        self.time += elapsed;
        if self.time >= Duration::from_millis(500) {
            self.fps = (self.frames as f64 / self.time.as_secs_f64()).round() as u32;
            self.frames = 0;
            self.time = Duration::ZERO;
        }
    }
}

/// Server tick rate, from the time packet it sends every 20 ticks.
#[derive(Debug, Default)]
pub struct Tps {
    first: Option<Instant>,
    /// Packets after the first.
    packets: u32,
    last: Option<Instant>,
    /// The latest gaps between packets, oldest overwritten first.
    gaps: [Duration; 5],
    count: usize,
    next: usize,
}

impl Tps {
    /// Seconds the server has fallen behind since the first time packet, which
    /// it sends every 20 of its ticks.
    pub fn lost(&self) -> f32 {
        match (self.first, self.last) {
            (Some(first), Some(last)) => (last.saturating_duration_since(first).as_secs_f32() - self.packets as f32).max(0.0),
            _ => 0.0,
        }
    }

    pub fn packet(&mut self, now: Instant) {
        if self.first.is_none() {
            self.first = Some(now);
        } else {
            self.packets += 1;
        }
        if let Some(last) = self.last.replace(now) {
            self.gaps[self.next] = now.saturating_duration_since(last);
            self.next = (self.next + 1) % self.gaps.len();
            self.count = (self.count + 1).min(self.gaps.len());
        }
    }

    /// None before the second packet, and once they stop coming. The gaps are
    /// averaged rather than the rates, so bunched packets even out.
    pub fn read(&self, now: Instant) -> Option<f32> {
        let last = self.last?;
        if self.count == 0 || now.saturating_duration_since(last) > Duration::from_secs(5) {
            return None;
        }
        let total: Duration = self.gaps[..self.count].iter().sum();
        Some((20.0 * self.count as f32 / total.as_secs_f32()).clamp(0.0, 20.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tps() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut t = Tps::default();
        t.packet(at(0));
        assert_eq!(t.read(at(0)), None);
        t.packet(at(2000));
        assert_eq!(t.read(at(2000)), Some(10.0));
        // A late packet with the next one right behind it is a normal rate.
        t.packet(at(2000));
        assert_eq!(t.read(at(2000)), Some(20.0));
        assert_eq!(t.read(at(8000)), None);
        for i in 1..=5 {
            t.packet(at(2000 + i * 1250));
        }
        assert_eq!(t.read(at(8250)), Some(16.0));
        let mut t = Tps::default();
        for ms in [0, 1000, 3500, 4500] {
            t.packet(at(ms));
        }
        assert_eq!(t.lost(), 1.5);
        // Faster than the game's own rate still reads 20.
        let mut t = Tps::default();
        t.packet(at(0));
        t.packet(at(0));
        assert_eq!(t.read(at(0)), Some(20.0));
    }

    #[test]
    fn action_bar() {
        let mut s = Stats::default();
        s.read("§c1,726/1,351\u{E010}     §a327§a\u{E008} Defense     §b481/481\u{E003} Mana");
        assert_eq!(s.health, Some((1726, 1351)));
        assert_eq!(s.defense, Some(327));
        assert_eq!(s.mana, Some((481, 481)));
        assert_eq!(room_secrets("§c100/100❤     §73/7 Secrets"), Some((3, 7)));
        s.read("§c1,000/1,351❤     §b-50 Mana (§6Instant Transmission§b)");
        assert_eq!(s.health, Some((1000, 1351)));
        assert_eq!(s.mana, Some((481, 481)));
    }
}
