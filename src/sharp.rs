//! Port of Odin's `ArrowsDevice` (Sharp Shooter): which targets were hit and
//! which is lit. As in Odin, every emerald that turns to terracotta is a hit,
//! and marks never time out: the next emerald can be late.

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

#[derive(Default)]
pub struct Sharp {
    pub marked: Vec<Pos>,
    pub target: Option<Pos>,
    /// The player stood on the plate at the last look.
    on_plate: bool,
}

impl Sharp {
    /// Every tick. Stepping onto the plate starts a new try, so old marks go.
    /// The lit block stays: it may be there before this look.
    pub fn stand(&mut self, at: [f64; 3]) {
        let on = (62.5..=64.5).contains(&at[0]) && (126.5..=128.5).contains(&at[1]) && (34.5..=36.5).contains(&at[2]);
        if on && !self.on_plate {
            self.marked.clear();
        }
        self.on_plate = on;
    }

    /// Emerald to blue terracotta.
    pub fn went_out(&mut self, pos: Pos) {
        if !self.marked.contains(&pos) {
            self.marked.push(pos);
        }
        if self.target == Some(pos) {
            self.target = None;
        }
    }

    /// Blue terracotta to emerald.
    pub fn lit(&mut self, pos: Pos) {
        self.marked.retain(|&p| p != pos);
        self.target = Some(pos);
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

    fn one_hit() -> Sharp {
        let mut s = Sharp::default();
        s.lit(A);
        s.went_out(A);
        s.lit(B);
        s
    }

    #[test]
    fn stepping_onto_the_plate_clears_the_marks() {
        let mut s = one_hit();
        s.stand(PLATE);
        assert!(s.marked.is_empty() && s.target == Some(B));
        // Staying on keeps what is hit now.
        s.went_out(B);
        s.stand(PLATE);
        assert_eq!(s.marked, [B]);
        // Stepping off keeps them too, also with the block that goes out then.
        s.stand([60.0, 127.0, 35.5]);
        s.went_out(A);
        assert_eq!(s.marked, [B, A]);
        s.lit([64, 126, 50]);
        s.stand(PLATE);
        assert!(s.marked.is_empty() && s.target == Some([64, 126, 50]));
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
        let mut s = one_hit();
        s.chat("Alex completed a device! (3/7)", "Kris", PLATE);
        s.chat(DONE, "Kris", [100.0, 120.0, 100.0]);
        s.chat("Party > Alex: Kris completed a device! (3/7)", "Kris", PLATE);
        assert_eq!((s.marked.as_slice(), s.target), (&[A][..], Some(B)));
        s.chat(DONE, "Kris", PLATE);
        assert!(s.marked.is_empty() && s.target.is_none());
    }

    #[test]
    fn marks_outlast_a_pause_and_a_relit_block_loses_its_own() {
        let mut s = one_hit();
        // The last block goes out and the next one is long in coming.
        s.went_out(B);
        assert_eq!((s.marked.as_slice(), s.target), (&[A, B][..], None));
        // The device starts over: a block lit again is open again.
        s.lit(A);
        assert_eq!((s.marked.as_slice(), s.target), (&[B][..], Some(A)));
    }
}
