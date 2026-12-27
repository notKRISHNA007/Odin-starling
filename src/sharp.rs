//! Port of Odin's `ArrowsDevice` (Sharp Shooter): which targets were hit and
//! which is lit. Odin counts every emerald that turns to terracotta as a hit;
//! here a hit also needs the next emerald soon after, so that a device that
//! resets leaves no marks.
use std::time::{Duration, Instant};

type Pos = [i32; 3];

/// Where to aim, as Odin works it out: a shot between two targets two blocks
/// apart hits both. Up to three `[x, y]` spots, the first for the lit block.
pub fn aim_spots(marked: &[Pos], target: Pos) -> Vec<[f64; 2]> {
    let block = |x, y| [x, y, 50];
    // (pair, how many of it are still to hit)
    let pairs: Vec<([Pos; 2], usize)> = [130, 128, 126]
        .into_iter()
        .flat_map(|y| [[block(68, y), block(66, y)], [block(66, y), block(64, y)]])
        .filter_map(|pair| {
            let open = pair.iter().filter(|p| !marked.contains(p)).count();
            (open > 0).then_some((pair, open))
        })
        .collect();
    let mut first: Option<([Pos; 2], usize)> = None;
    for &p in pairs.iter().filter(|p| p.0.contains(&target)) {
        if first.is_none_or(|f| p.1 > f.1) {
            first = Some(p);
        }
    }
    let Some(first) = first else { return Vec::new() };
    let mid = |pair: [Pos; 2]| f64::from(pair[0][0] + pair[1][0]) / 2.0 + 0.5;
    let spot = |pair: [Pos; 2]| [mid(pair), f64::from(pair[0][1]) + 0.5];
    let mut chosen = vec![first.0];
    for _ in 0..2 {
        let covered: Vec<Pos> = chosen.iter().flatten().copied().filter(|p| !marked.contains(p)).collect();
        let last = spot(chosen[chosen.len() - 1]);
        let score = |p: &([Pos; 2], usize)| {
            let new = p.0.iter().filter(|b| !marked.contains(b) && !covered.contains(b)).count();
            let [x, y] = spot(p.0);
            (new, p.1, -(x - last[0]).hypot(y - last[1]))
        };
        let mut best: Option<&([Pos; 2], usize)> = None;
        for p in pairs.iter().filter(|p| !p.0.contains(&target) && !chosen.contains(&p.0)) {
            if best.is_none_or(|b| score(p) > score(b)) {
                best = Some(p);
            }
        }
        let Some(best) = best else { break };
        chosen.push(best.0);
    }
    chosen.into_iter().map(spot).collect()
}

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
    fn aim_spots_cover_the_target_then_the_rest() {
        let spots = aim_spots(&[], [66, 130, 50]);
        assert_eq!(spots.len(), 3);
        // Between the lit block and a neighbour.
        assert_eq!(spots[0], [67.5, 130.5]);
        assert!(spots[1..].iter().all(|s| *s != spots[0]));
        // With all else hit, only the lit block is left to aim at.
        let marked: Vec<Pos> = [130, 128, 126]
            .into_iter()
            .flat_map(|y| [[68, y, 50], [66, y, 50], [64, y, 50]])
            .filter(|&p| p != A)
            .collect();
        assert_eq!(aim_spots(&marked, A), [[67.5, 130.5]]);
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
