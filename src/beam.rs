//! Port of Odin's `MageBeam`: firework particles that run in one direction in
//! one tick are a beam, drawn as a line. Hiding the particles is a switch of its
//! own. Display only.
use crate::draw::line;
use mod_api::WorldDrawContext;
use std::collections::VecDeque;

const COLOR: u32 = crate::draw::RED;
/// Ticks a beam stays.
const LIFE: u32 = 40;
const MIN_POINTS: usize = 3;
const MAX_BEAMS: usize = 64;
const MAX_POINTS: usize = 64;

struct Beam {
    tick: u32,
    points: Vec<[f64; 3]>,
}

#[derive(Default)]
pub struct Beams {
    pub on: bool,
    beams: VecDeque<Beam>,
}

fn direction(from: [f64; 3], to: [f64; 3]) -> [f64; 3] {
    let d: [f64; 3] = std::array::from_fn(|i| to[i] - from[i]);
    let length = d.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length == 0.0 { d } else { d.map(|v| v / length) }
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

fn continues(points: &[[f64; 3]], next: [f64; 3]) -> bool {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else { return false };
    if points.len() <= 1 {
        return true;
    }
    let (a, b) = (direction(first, last), direction(last, next));
    (0..3).map(|i| a[i] * b[i]).sum::<f64>() > 0.99
}

impl Beams {
    pub fn add(&mut self, at: [f64; 3], tick: u32) {
        if let Some(beam) = self.beams.back_mut() {
            if beam.tick == tick && continues(&beam.points, at) {
                // A full beam keeps growing at its end.
                if beam.points.len() == MAX_POINTS {
                    beam.points.pop();
                }
                beam.points.push(at);
                return;
            }
        }
        if self.beams.len() == MAX_BEAMS {
            self.beams.pop_front();
        }
        self.beams.push_back(Beam { tick, points: vec![at] });
    }

    pub fn expire(&mut self, tick: u32) {
        self.beams.retain(|b| tick.wrapping_sub(b.tick) < LIFE);
    }

    pub fn clear(&mut self) {
        self.beams.clear();
    }

    /// Each long enough beam's nearest and furthest point from the player.
    fn ends(&self, from: [f64; 3]) -> impl Iterator<Item = [[f64; 3]; 2]> + '_ {
        self.beams.iter().filter(|b| b.points.len() >= MIN_POINTS).filter_map(move |b| {
            let by = |a: &&[f64; 3], c: &&[f64; 3]| distance(**a, from).total_cmp(&distance(**c, from));
            let (near, far) = (*b.points.iter().min_by(by)?, *b.points.iter().max_by(by)?);
            (near != far).then_some([near, far])
        })
    }

    pub fn draw(&self, out: &mut dyn WorldDrawContext, from: [f64; 3]) {
        let mut lines = Vec::new();
        for [a, b] in self.ends(from) {
            line(a, b, COLOR, &mut lines);
        }
        if !lines.is_empty() {
            let _ = out.lines(&lines);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_by_tick_and_direction() {
        let mut b = Beams::default();
        for x in 0..4 {
            b.add([f64::from(x), 0.0, 0.0], 1);
        }
        // Turns a corner, then a new tick.
        b.add([3.0, 1.0, 0.0], 1);
        b.add([3.0, 2.0, 0.0], 1);
        b.add([3.0, 3.0, 0.0], 2);
        let sizes: Vec<usize> = b.beams.iter().map(|b| b.points.len()).collect();
        assert_eq!(sizes, [4, 2, 1]);
        let ends: Vec<_> = b.ends([5.0, 0.0, 0.0]).collect();
        assert_eq!(ends, [[[3.0, 0.0, 0.0], [0.0, 0.0, 0.0]]]);
        b.expire(40);
        assert_eq!(b.beams.len(), 3);
        b.expire(41);
        assert_eq!(b.beams.len(), 1);
    }

    #[test]
    fn beams_and_points_are_bounded() {
        let mut b = Beams::default();
        for x in 0..200 {
            b.add([f64::from(x), 0.0, 0.0], 1);
        }
        assert_eq!(b.beams.len(), 1);
        assert_eq!(b.beams[0].points.len(), MAX_POINTS);
        assert_eq!(b.beams[0].points.last(), Some(&[199.0, 0.0, 0.0]));
        for t in 0..200 {
            b.add([0.0; 3], t + 2);
        }
        assert_eq!(b.beams.len(), MAX_BEAMS);
    }
}
