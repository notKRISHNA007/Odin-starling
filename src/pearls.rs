//! Port of Odin's `PearlWaypoints`: where to stand, what to look at, and the
//! throw angles (the maths is Aidanmao's). Display only.
use crate::kuudra::Spot;

const GRAVITY: f64 = 0.05;
const VELOCITY: f64 = 1.67;
const EYE: f64 = 1.62;

pub struct Lineup {
    pub supply: Spot,
    /// Blocks to stand at.
    pub from: &'static [[i32; 3]],
    /// Blocks to aim at.
    pub to: &'static [[i32; 3]],
    pub color: u32,
}

/// The aim block for a double pearl to this spot, when another is missing.
pub fn square_target(missing: Spot) -> Option<[i32; 3]> {
    Some(match missing {
        Spot::XCannon => [-59, 106, -59],
        Spot::X => [-58, 127, -148],
        Spot::Shop => [-146, 107, -60],
        Spot::Triangle => [-149, 104, -70],
        Spot::Equals => [-168, 124, -118],
        Spot::Slash => [-65, 109, -162],
        Spot::Square => return None,
    })
}

pub const LINEUPS: [Lineup; 7] = [
    Lineup { supply: Spot::Shop, from: &[[-71, 79, -135], [-86, 78, -129]], to: &[[-146, 107, -60], [-147, 111, -69]], color: crate::draw::RED },
    Lineup { supply: Spot::Triangle, from: &[[-68, 77, -123]], to: &[[-149, 104, -70]], color: crate::draw::PINK },
    Lineup { supply: Spot::X, from: &[[-135, 77, -139]], to: &[[-59, 115, -71]], color: crate::draw::YELLOW },
    Lineup { supply: Spot::XCannon, from: &[[-131, 79, -114]], to: &[[-59, 106, -59], [-51, 108, -67], [-39, 93, -76]], color: crate::draw::WHITE },
    Lineup {
        supply: Spot::Square,
        from: &[[-141, 78, -91]],
        to: &[[-59, 106, -59], [-58, 127, -148], [-146, 107, -60], [-149, 104, -70], [-168, 124, -118], [-65, 109, -162]],
        color: crate::draw::AQUA,
    },
    Lineup { supply: Spot::Equals, from: &[[-66, 76, -88]], to: &[[-168, 124, -118]], color: crate::draw::GREEN },
    Lineup { supply: Spot::Slash, from: &[[-115, 77, -69]], to: &[[-65, 109, -162]], color: crate::draw::BLUE },
];

/// The lineups, the one with the nearest standing block first.
pub fn ordered(at: [i32; 3]) -> [&'static Lineup; 7] {
    let distance = |l: &Lineup| {
        l.from.iter().map(|p| (0..3).map(|i| i64::from(p[i] - at[i]).pow(2)).sum::<i64>()).min()
    };
    let mut out: [&Lineup; 7] = std::array::from_fn(|i| &LINEUPS[i]);
    out.sort_by_key(|l| distance(l));
    out
}

/// Whether this aim block is shown, given the supply known to be missing.
pub fn shown(lineup: &Lineup, target: [i32; 3], missing: Option<Spot>) -> bool {
    match missing {
        None | Some(Spot::Square) => true,
        Some(missing) => lineup.supply != Spot::Square || square_target(missing) == Some(target),
    }
}

/// Where to look for a high and a flat throw, and each flight in ticks.
#[derive(Debug, PartialEq)]
pub struct Throw {
    pub high: Option<([f64; 3], i64)>,
    pub flat: Option<([f64; 3], i64)>,
}

/// `from` is the player's feet. `None` when the target is out of reach.
pub fn throw(from: [f64; 3], target: [i32; 3]) -> Option<Throw> {
    let off: [f64; 3] = std::array::from_fn(|i| f64::from(target[i]) - from[i]);
    let (off_x, off_y, off_z) = (off[0], off[1] - EYE, off[2]);
    let flat_distance = off_x.hypot(off_z);
    let v2 = VELOCITY * VELOCITY;
    // Odin's allowance for drag.
    let g = GRAVITY * (1.0 + flat_distance * 0.0012);
    let discriminant = v2 * v2 - g * (g * flat_distance * flat_distance + 2.0 * off_y * v2);
    if discriminant < 0.0 || flat_distance == 0.0 {
        return None;
    }
    let angle = |sign: f64| ((v2 + sign * discriminant.sqrt()) / (g * flat_distance)).atan().to_degrees();
    let (first, second) = (angle(1.0), angle(-1.0));
    let (high, flat) = (first.max(second), first.min(second));
    // Ten blocks out along the throw, `lift` above the feet.
    let aim = |angle: f64, lift: f64| {
        let pitch = angle.to_radians();
        [
            from[0] + pitch.cos() * off_x / flat_distance * 10.0,
            from[1] + lift + pitch.sin() * 10.0,
            from[2] + pitch.cos() * off_z / flat_distance * 10.0,
        ]
    };
    let high = (high > 0.0).then(|| {
        let up = VELOCITY * high.to_radians().sin();
        let factor = 1.0012f64.powf((flat_distance / 15.0).max(1.0)) * 0.8;
        let drop = from[1] + EYE - f64::from(target[1]);
        let fall = (up + (up * up + 2.0 * GRAVITY * drop).sqrt()) / GRAVITY;
        (aim(high, 0.0), ((fall / 0.992f64.powf(fall)) * factor).floor() as i64 - 2)
    });
    let flat = (flat > 0.0).then(|| {
        let across = VELOCITY * flat.to_radians().cos();
        let drag = 0.978f64;
        let ticks = (1.0 - flat_distance * (1.0 - drag) / across).ln() / drag.ln();
        let ticks = if ticks.is_nan() { (flat_distance / across) as i64 } else { ticks.ceil() as i64 };
        (aim(flat, 1.2), ticks)
    });
    Some(Throw { high, flat })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 3], b: [f64; 3]) {
        assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1e-4), "{a:?} {b:?}");
    }

    const HIGH: (f64, f64) = (4.034834, 9.149870);
    const FLAT: (f64, f64) = (9.305652, 3.661263);
    const HIGH_TICKS: i64 = 80;
    const FLAT_TICKS: i64 = 38;

    #[test]
    fn throws_match_values_worked_from_the_kotlin() {
        // Feet at (0, 70, 0), target 40 blocks east and level with the feet:
        // offY -1.62, g = 0.05 * 1.048 = 0.0524.
        let t = throw([0.0, 70.0, 0.0], [40, 70, 0]).unwrap();
        let (high, high_ticks) = t.high.unwrap();
        let (flat, flat_ticks) = t.flat.unwrap();
        near(high, [HIGH.0, 70.0 + HIGH.1, 0.0]);
        near(flat, [FLAT.0, 71.2 + FLAT.1, 0.0]);
        assert_eq!((high_ticks, flat_ticks), (HIGH_TICKS, FLAT_TICKS));
        assert!(throw([0.0, 70.0, 0.0], [200, 70, 0]).is_none());
    }

    #[test]
    fn nearest_lineup_first_and_square_follows_the_missing_spot() {
        assert_eq!(ordered([-140, 78, -90])[0].supply, Spot::Square);
        assert_eq!(ordered([-86, 78, -130])[0].supply, Spot::Shop);
        let square = &LINEUPS[4];
        assert!(shown(square, [-58, 127, -148], None));
        assert!(shown(square, [-58, 127, -148], Some(Spot::X)));
        assert!(!shown(square, [-65, 109, -162], Some(Spot::X)));
        assert!(shown(&LINEUPS[0], [-146, 107, -60], Some(Spot::X)));
    }
}
