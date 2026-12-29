//! Port of Odin's `ActionBarListener`/`PlayerDisplay` and the FPS/ping HUD.
use crate::text::{number, strip_codes};
use std::time::{Duration, Instant};

/// Each stat's icon: Hypixel's custom glyph, then the older symbol.
const HEALTH: [char; 2] = ['\u{E010}', '❤'];
const MANA: [char; 2] = ['\u{E003}', '✎'];
const OVERFLOW: [char; 2] = ['\u{E017}', 'ʬ'];
const DEFENSE: [char; 2] = ['\u{E008}', '❈'];
const VITALITY: [char; 2] = ['\u{E028}', '♨'];
/// A stat the action bar has not named for this long is gone. Ability
/// messages hide parts of the bar for a couple of seconds at most.
const STALE: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub health: Option<(u64, u64)>,
    pub mana: Option<(u64, u64)>,
    pub overflow: Option<u64>,
    pub defense: Option<u64>,
    pub vitality: Option<(u64, u64)>,
    /// From the player's movement speed attribute, not the action bar.
    pub speed: Option<u32>,
    /// When each of the first five was last read.
    seen: [Option<Instant>; 5],
}

impl Stats {
    /// Reads one action bar line. A stat that is missing keeps its last value,
    /// because Hypixel replaces parts of the bar with ability messages.
    pub fn read(&mut self, action_bar: &str, now: Instant) {
        self.expire(now);
        let line = strip_codes(action_bar);
        let single = |icons| before(&line, icons).and_then(number);
        let pair = |icons| {
            let (a, b) = before(&line, icons)?.split_once('/')?;
            // Vitality has decimals.
            let part = |s: &str| {
                let v: f64 = s.replace(',', "").parse().ok()?;
                (v >= 0.0).then_some(v as u64)
            };
            Some((part(a)?, part(b)?))
        };
        fn take<T>(into: &mut Option<T>, seen: &mut Option<Instant>, value: Option<T>, now: Instant) {
            if value.is_some() {
                *into = value;
                *seen = Some(now);
            }
        }
        let [health, mana, overflow, defense, vitality] = &mut self.seen;
        take(&mut self.health, health, pair(HEALTH), now);
        take(&mut self.mana, mana, pair(MANA), now);
        take(&mut self.overflow, overflow, single(OVERFLOW), now);
        take(&mut self.defense, defense, single(DEFENSE), now);
        take(&mut self.vitality, vitality, pair(VITALITY), now);
        // Secrets, skill XP and ability text take the place of defense, so the last
        // value holds. A bar with only the numbers means there is none.
        if self.defense.is_some()
            && single(DEFENSE).is_none()
            && pair(HEALTH).is_some()
            && !crate::actionbar::strip(&line).is_empty()
        {
            self.seen[3] = Some(now);
        }
        // The bar leaves overflow out once it is used up.
        if self.mana.is_some() && pair(MANA).is_some() && single(OVERFLOW).is_none() {
            self.overflow = None;
        }
    }

    /// Blanks what is no longer being sent.
    pub fn expire(&mut self, now: Instant) {
        let gone = self.seen.map(|t| t.is_none_or(|t| now.saturating_duration_since(t) > STALE));
        let [health, mana, overflow, defense, vitality] = gone;
        if health {
            self.health = None;
        }
        if mana {
            self.mana = None;
        }
        if overflow {
            self.overflow = None;
        }
        if defense {
            self.defense = None;
        }
        if vitality {
            self.vitality = None;
        }
    }

    /// Effective health: what a hit has to get through, counting defense.
    pub fn effective_health(&self) -> Option<u64> {
        let (health, _) = self.health?;
        Some(health.saturating_add(health.saturating_mul(self.defense.unwrap_or(0)) / 100))
    }
}

/// The run of digits, commas, points and slashes right before the first of `icons`.
fn before(line: &str, icons: [char; 2]) -> Option<&str> {
    let end = line.find(|c| icons.contains(&c))?;
    let head = &line[..end];
    let start = head.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, ',' | '.' | '/')).len();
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

    /// `now` in server time: less what the server has fallen behind. It runs
    /// with this clock for at most a second past the last packet, then stands
    /// until the next. Without packets, or once they stop, it is just `now`.
    pub fn server(&self, now: Instant) -> Instant {
        let (Some(first), Some(last)) = (self.first, self.last) else { return now };
        let since = now.saturating_duration_since(last);
        if self.packets == 0 || since > Duration::from_secs(10) {
            return now;
        }
        let run = Duration::from_secs(self.packets.into()) + since.min(Duration::from_secs(1));
        let lost = now.saturating_duration_since(first).saturating_sub(run);
        now.checked_sub(lost).unwrap_or(now)
    }

    pub fn packet(&mut self, now: Instant) {
        if self.first.is_none() {
            self.first = Some(now);
        } else {
            self.packets += 1;
        }
        // An extra packet must not leave credit that would hide later lag.
        let ran = Duration::from_secs(self.packets.into());
        if self.first.is_some_and(|first| now.saturating_duration_since(first) + Duration::from_millis(500) < ran) {
            self.first = now.checked_sub(ran).or(self.first);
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

    /// Packets at these milliseconds, and server time as milliseconds.
    fn clock(packets: &[u64]) -> (Tps, Instant) {
        let start = Instant::now() + Duration::from_secs(100);
        let mut t = Tps::default();
        for &ms in packets {
            t.packet(start + Duration::from_millis(ms));
        }
        (t, start)
    }

    fn server_ms(t: &Tps, start: Instant, ms: u64) -> u128 {
        t.server(start + Duration::from_millis(ms)).duration_since(start).as_millis()
    }

    #[test]
    fn server_time() {
        // No packets, or one, is this clock.
        for packets in [&[][..], &[0]] {
            let (t, start) = clock(packets);
            assert_eq!(server_ms(&t, start, 4000), 4000);
        }
        // A steady server is real time.
        let (t, start) = clock(&[0, 1000, 2000]);
        assert_eq!(server_ms(&t, start, 2500), 2500);
        // 15 TPS: a packet every 4/3 s.
        let ms: Vec<u64> = (0..=23).map(|i| i * 4000 / 3).collect();
        let (t, start) = clock(&ms[..23]);
        assert!((22_300..=23_000).contains(&server_ms(&t, start, 30_000)));
        // A freeze stands still after a second, and never goes back.
        let (mut t, start) = clock(&[0, 1000, 2000]);
        assert_eq!(server_ms(&t, start, 3000), 3000);
        assert_eq!(server_ms(&t, start, 6000), 3000);
        t.packet(start + Duration::from_millis(6000));
        assert_eq!(server_ms(&t, start, 6000), 3000);
        assert_eq!(t.lost(), 3.0);
        // A server that stopped sending them.
        assert_eq!(server_ms(&t, start, 17_000), 17_000);
    }

    #[test]
    fn server_time_jitter_and_extra_packet() {
        let ms: Vec<u64> = (0..=40).map(|i| i * 1000 - if i % 2 == 1 { 200 } else { 0 }).collect();
        let (t, start) = clock(&ms);
        assert_eq!(server_ms(&t, start, 40_500), 40_500);
        assert_eq!(t.lost(), 0.0);
        // One packet too many, then 3 s of lag: all of it still counts.
        let (t, start) = clock(&[0, 100, 1100, 2100, 6100]);
        assert_eq!(t.lost(), 3.0);
        assert_eq!(server_ms(&t, start, 6100), 3100);
    }

    #[test]
    fn action_bar() {
        let mut s = Stats::default();
        let now = Instant::now();
        s.read("§c1,726/1,351\u{E010}     §a327§a\u{E008} Defense     §b481/481\u{E003} Mana", now);
        assert_eq!(s.health, Some((1726, 1351)));
        assert_eq!(s.defense, Some(327));
        assert_eq!(s.mana, Some((481, 481)));
        assert_eq!(room_secrets("§c100/100❤     §73/7 Secrets"), Some((3, 7)));
        s.read("§c1,000/1,351❤     §b-50 Mana (§6Instant Transmission§b)", now);
        assert_eq!(s.health, Some((1000, 1351)));
        assert_eq!(s.mana, Some((481, 481)));
    }

    #[test]
    fn defense_holds_while_other_text_takes_its_place() {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        for other in ["3/7 Secrets", "+10 Farming (1,000/2,000)", "-50 Mana (Instant Transmission)"] {
            let mut s = Stats::default();
            s.read("§c2,000/2,000❤  §a150§a❈ Defense  §b300/300✎ Mana", at(0));
            for i in 1..=10 {
                s.read(&format!("§c2,000/2,000❤  §7{other}  §b300/300✎ Mana"), at(i));
            }
            assert_eq!((s.defense, s.effective_health()), (Some(150), Some(5000)), "{other}");
            // Health, mana and vitality alone: the defense is gone.
            for i in 11..=16 {
                s.read("§c2,000/2,000❤  §412.5/100♨  §b300/300✎ Mana", at(i));
            }
            assert_eq!(s.defense, None, "{other}");
        }
    }

    #[test]
    fn extra_stats_and_staleness() {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut s = Stats::default();
        s.read("§c2,000/2,000\u{E010}  §a150\u{E008}  §b100/300\u{E003} Mana §3200\u{E017}  §412.5/100\u{E028}", at(0));
        assert_eq!((s.overflow, s.vitality), (Some(200), Some((12, 100))));
        assert_eq!(s.effective_health(), Some(5000));
        // Overflow goes as soon as the bar shows mana without it.
        s.read("§c2,000/2,000\u{E010}  §b300/300\u{E003} Mana", at(3));
        assert_eq!((s.overflow, s.defense), (None, Some(150)));
        s.expire(at(6));
        assert_eq!((s.health, s.defense, s.vitality), (Some((2000, 2000)), None, None));
        s.expire(at(9));
        assert_eq!((s.health, s.mana, s.effective_health()), (None, None, None));
    }
}
