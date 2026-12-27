//! Port of Odin's `PlayerSize` for the own player only. It scales the drawn
//! model's root part; the hitbox, eyes and camera do not change.
use mod_api::PartPose;

/// Texels from the model's origin down to the feet (1.501 blocks).
const FEET: f32 = 24.016;

/// The root pose scaled about the feet. A negative height turns the model
/// upside down and lifts it, as Odin does.
pub fn scaled(mut pose: PartPose, [x, y, z]: [f32; 3]) -> PartPose {
    let lift = if y < 0.0 { 32.0 * y } else { 0.0 };
    pose.x *= x;
    pose.y = pose.y * y + FEET * (1.0 - y) + lift;
    pose.z *= z;
    pose.x_scale *= x;
    pose.y_scale *= y;
    pose.z_scale *= z;
    pose
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_feet_stay_on_the_ground() {
        assert_eq!(scaled(PartPose::ZERO, [1.0; 3]), PartPose::ZERO);
        for height in [0.5, 2.0] {
            let p = scaled(PartPose::ZERO, [1.0, height, 1.0]);
            assert!((p.y + p.y_scale * FEET - FEET).abs() < 1e-4);
        }
        // Upside down: the feet end up two blocks of model height in the air.
        let p = scaled(PartPose::ZERO, [1.0, -1.0, 1.0]);
        assert!((p.y + p.y_scale * FEET - (FEET - 32.0)).abs() < 1e-4);
    }
}
