//! Port of Odin's `GyroWand`: the pull area and cooldown of the Gyrokinetic
//! Wand. Display only.
use crate::draw::{self, line};
use crate::dungeon::{Teammate, roman};
use mod_api::{ClientHost, WorldDrawContext};
use std::time::{Duration, Instant};

pub const WAND: &str = "GYROKINETIC_WAND";
const RADIUS: f64 = 10.0;
const RANGE: f64 = 25.0;
const COOLDOWN: Duration = Duration::from_secs(30);
/// Witch particles at one height within this long mean the wand was cast.
const BURST: Duration = Duration::from_millis(120);

/// The cooldown after Odin's mage reduction, from the tab list team rows.
pub fn cooldown(team: &[Teammate], own: &str) -> Duration {
    let Some(me) = team.iter().find(|t| t.name == own && t.class == "Mage") else { return COOLDOWN };
    let alone = team.iter().filter(|t| t.class == "Mage").count() == 1;
    let levels = f64::from(roman(&me.level) / 2) / 100.0;
    COOLDOWN.mul_f64((1.0 - 0.25 - levels * if alone { 2.0 } else { 1.0 }).max(0.0))
}

pub struct Gyro {
    pub on: bool,
    /// The block the held wand points at.
    pub target: Option<[i32; 3]>,
    /// Reduced for mages; set while the wand is held.
    pub length: Duration,
    used: Option<Instant>,
    /// Start, height and count of the particles seen so far.
    burst: Option<(Instant, f64, u32)>,
}

impl Default for Gyro {
    fn default() -> Self {
        Self { on: true, target: None, length: COOLDOWN, used: None, burst: None }
    }
}

impl Gyro {
    fn remaining(&self, now: Instant) -> Option<Duration> {
        let left = self.length.checked_sub(now.saturating_duration_since(self.used?))?;
        (!left.is_zero()).then_some(left)
    }

    /// Whole seconds of cooldown left, rounded up.
    pub fn left(&self, now: Instant) -> Option<u32> {
        self.remaining(now).map(|l| l.as_secs_f32().ceil() as u32)
    }

    /// A still witch particle. The caller checks its speed and that the wand
    /// is held.
    pub fn particle(&mut self, y: f64, now: Instant) {
        if self.remaining(now).is_some() {
            return;
        }
        let count = match self.burst {
            Some((start, at, count)) if now.saturating_duration_since(start) <= BURST && (y - at).abs() <= 0.02 => {
                self.burst = Some((start, at, count + 1));
                count + 1
            }
            _ => {
                self.burst = Some((now, y, 1));
                1
            }
        };
        if count >= 5 {
            self.used = Some(now);
            self.burst = None;
        }
    }

    pub fn tick(&mut self, host: &dyn ClientHost, held: &str, sneaking: bool) {
        self.target = (self.on && held == WAND)
            .then(|| crate::etherwarp::looked_at(host, RANGE, sneaking))
            .flatten();
    }

    pub fn draw(&self, out: &mut dyn WorldDrawContext) {
        let Some([x, y, z]) = self.target else { return };
        let color = if self.remaining(Instant::now()).is_some() { draw::RED } else { draw::PURPLE };
        let [cx, cz] = [f64::from(x) + 0.5, f64::from(z) + 0.5];
        let mut lines = Vec::new();
        const SIDES: u32 = 24;
        let point = |i: u32| {
            let a = f64::from(i) / f64::from(SIDES) * std::f64::consts::TAU;
            [cx + RADIUS * a.cos(), f64::from(y) + 1.1, cz + RADIUS * a.sin()]
        };
        for i in 0..SIDES {
            line(point(i), point(i + 1), color, &mut lines);
        }
        let _ = out.lines(&lines);
    }

    /// Leaving the world forgets the cooldown, as Odin does.
    pub fn reset(&mut self) {
        *self = Self { on: self.on, ..Default::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absurd_level_cannot_make_the_cooldown_negative() {
        let team = [Teammate { name: "me".into(), class: "Mage".into(), level: "LLLLLLLLLL".into(), dead: false }];
        assert_eq!(cooldown(&team, "me"), Duration::ZERO);
        let mate = [Teammate { name: "me".into(), class: "Mage".into(), level: "X".into(), dead: false }];
        assert!(cooldown(&mate, "me") < COOLDOWN);
    }

    #[test]
    fn a_burst_of_five_starts_the_cooldown() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut g = Gyro::default();
        for i in 0..4 {
            g.particle(70.0, ms(i * 10));
        }
        assert_eq!(g.left(ms(40)), None);
        // Another height starts over, and so does a slow fifth particle.
        g.particle(71.0, ms(45));
        for i in 0..4 {
            g.particle(70.0, ms(50 + i));
        }
        g.particle(70.0, ms(300));
        assert_eq!(g.left(ms(300)), None);
        for i in 1..5 {
            g.particle(70.0, ms(300 + i * 20));
        }
        assert_eq!(g.left(ms(380)), Some(30));
        for i in 0..5 {
            g.particle(70.0, ms(10_000 + i));
        }
        assert_eq!(g.left(ms(10_400)), Some(20));
        assert_eq!(g.left(ms(30_381)), None);
    }

    #[test]
    fn mages_wait_less() {
        let mate = |name: &str, class: &str, level: &str| Teammate {
            name: name.into(),
            class: class.into(),
            level: level.into(),
            dead: false,
        };
        let mut team = vec![mate("Me", "Mage", "L"), mate("You", "Tank", "X")];
        assert_eq!(cooldown(&team, "Me").as_millis(), 7_500);
        team[1].class = "Mage".into();
        assert_eq!(cooldown(&team, "Me").as_millis(), 15_000);
        assert_eq!(cooldown(&team, "Other"), COOLDOWN);
        assert_eq!(cooldown(&[], "Me"), COOLDOWN);
    }
}
