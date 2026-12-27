//! Port of Odin's `ArrowsDevice` (Sharp Shooter): which targets were hit and
//! which is lit. Odin counts every emerald that turns to terracotta as a hit;
//! here a hit also needs the next emerald soon after, so that a device that
//! resets leaves no marks.
use std::time::{Duration, Instant};

type Pos = [i32; 3];

/// Longest wait for the next emerald after a hit.
const NEXT: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Sharp {
    pub marked: Vec<Pos>,
    pub target: Option<Pos>,
    /// When the lit block went out with no other lit yet.
    out: Option<Instant>,
}

impl Sharp {
    /// Emerald to blue terracotta.
    pub fn went_out(&mut self, pos: Pos, now: Instant) {
        self.expire(now);
        if !self.marked.contains(&pos) {
            self.marked.push(pos);
        }
        if self.target == Some(pos) {
            self.target = None;
        }
        self.out = Some(now);
    }

    /// Blue terracotta to emerald.
    pub fn lit(&mut self, pos: Pos, now: Instant) {
        self.expire(now);
        self.out = None;
        self.marked.retain(|&p| p != pos);
        self.target = Some(pos);
    }

    /// Nothing was lit after the last block went out: the device reset.
    pub fn expire(&mut self, now: Instant) {
        if self.out.is_some_and(|at| now.saturating_duration_since(at) > NEXT) {
            *self = Self::default();
        }
    }

    /// Clears the marks when `message` says this player, standing at `at`
    /// in the device's room, finished a device.
    pub fn chat(&mut self, message: &str, own: &str, at: [f64; 3]) {
        let done = message
            .split_once(" completed a device! (")
            .is_some_and(|(name, rest)| name == own && rest.ends_with(')'));
        // Odin's box around the device, so another device does not count.
        let inside = (20.0..=89.0).contains(&at[0])
            && (100.0..=151.0).contains(&at[1])
            && (30.0..=51.0).contains(&at[2]);
        if done && inside {
            *self = Self::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Pos = [68, 130, 50];
    const B: Pos = [66, 128, 50];
    const PLATE: [f64; 3] = [63.5, 127.0, 35.5];
    const DONE: &str = "Kris completed a device! (3/7)";

    fn one_hit(now: Instant) -> Sharp {
        let mut s = Sharp::default();
        s.lit(A, now);
        s.went_out(A, now);
        s.lit(B, now);
        s
    }

    #[test]
    fn own_completion_clears_and_others_do_not() {
        let now = Instant::now();
        let mut s = one_hit(now);
        s.chat("Alex completed a device! (3/7)", "Kris", PLATE);
        s.chat(DONE, "Kris", [100.0, 120.0, 100.0]);
        s.chat("Party > Alex: Kris completed a device! (3/7)", "Kris", PLATE);
        assert_eq!((s.marked.as_slice(), s.target), (&[A][..], Some(B)));
        s.chat(DONE, "Kris", PLATE);
        assert!(s.marked.is_empty() && s.target.is_none());
    }

    #[test]
    fn a_reset_leaves_no_marks() {
        let now = Instant::now();
        let mut s = one_hit(now);
        // The lit block goes out and nothing follows.
        s.went_out(B, now);
        s.expire(now + Duration::from_secs(1));
        assert_eq!(s.marked, [A, B]);
        s.expire(now + Duration::from_secs(3));
        assert!(s.marked.is_empty() && s.target.is_none());
        // A hit with the next one in time stays.
        let mut s = one_hit(now);
        s.expire(now + Duration::from_secs(60));
        assert_eq!(s.marked, [A]);
    }
}
