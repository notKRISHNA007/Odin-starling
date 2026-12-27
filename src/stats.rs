//! Port of Odin's `ActionBarListener`/`PlayerDisplay` and the FPS/ping HUD.
use crate::text::{number, strip_codes};
use std::time::Duration;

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

#[cfg(test)]
mod tests {
    use super::*;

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
