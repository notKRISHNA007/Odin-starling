//! Held item size: how big the item in your own hand looks on your screen,
//! from 30% to 150%. The game scales the hand around the eye, which changes
//! nothing visible, so the item is scaled around the point where the hand
//! holds it instead.

pub const MIN: u16 = 30;
pub const MAX: u16 = 150;
pub const STEP: u16 = 10;

/// Where the vanilla right hand holds the item, in blocks from the eye.
const PIVOT: [f32; 3] = [0.56, -0.52, -0.72];

/// The offset and uniform scale that scale a hand about its holding point.
/// `left` mirrors x for the left arm; `equip` is the inverse equip height,
/// which lowers the pivot as it grows.
pub fn pose(percent: u16, left: bool, equip: f32) -> ([f32; 3], f32) {
    let s = f32::from(percent) / 100.0;
    let side = if left { -1.0 } else { 1.0 };
    let pivot = [side * PIVOT[0], PIVOT[1] - equip * 0.6, PIVOT[2]];
    let k = 1.0 - s;
    ([pivot[0] * k, pivot[1] * k, pivot[2] * k], s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a point goes under the pose: translation + scale * point.
    fn apply(percent: u16, left: bool, equip: f32, p: [f32; 3]) -> [f32; 3] {
        let (t, s) = pose(percent, left, equip);
        [t[0] + s * p[0], t[1] + s * p[1], t[2] + s * p[2]]
    }

    fn pivot(left: bool, equip: f32) -> [f32; 3] {
        [if left { -0.56 } else { 0.56 }, -0.52 - equip * 0.6, -0.72]
    }

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn full_size_changes_nothing() {
        for left in [false, true] {
            for equip in [0.0, 1.0] {
                let (t, s) = pose(100, left, equip);
                assert_eq!(t, [0.0; 3]);
                assert_eq!(s, 1.0);
            }
        }
    }

    #[test]
    fn the_holding_point_stays_put() {
        for percent in [30, 80, 150] {
            for left in [false, true] {
                for equip in [0.0, 1.0] {
                    let p = pivot(left, equip);
                    assert!(close(apply(percent, left, equip, p), p), "{percent} {left} {equip}");
                }
            }
        }
    }

    #[test]
    fn the_left_hand_is_mirrored() {
        let right = pose(50, false, 0.5);
        let left = pose(50, true, 0.5);
        assert_eq!(right.1, left.1);
        assert!((right.0[0] + left.0[0]).abs() < 1e-6);
        assert_eq!(right.0[1..], left.0[1..]);
    }

    #[test]
    fn other_points_move() {
        let eye = [0.0; 3];
        assert!(!close(apply(50, false, 0.0, eye), eye));
        let far = [0.0, 0.0, -1.0];
        assert!(!close(apply(150, true, 1.0, far), far));
    }

    #[test]
    fn the_scale_follows_the_percent() {
        assert_eq!(pose(30, false, 0.0).1, 0.3);
        assert_eq!(pose(150, false, 0.0).1, 1.5);
    }
}
