//! Shared world-space shapes.
use mod_api::{NameTagOptions, Text, WorldDepth, WorldDrawContext, WorldLine};

pub const GREEN: u32 = 0xFF55FF55;
pub const RED: u32 = 0xFFFF5555;
pub const GOLD: u32 = 0xFFFFAA00;
pub const AQUA: u32 = 0xFF55FFFF;
pub const WHITE: u32 = 0xFFFFFFFF;
pub const PURPLE: u32 = 0xFFAA00AA;

pub fn line(a: [f64; 3], b: [f64; 3], color: u32, out: &mut Vec<WorldLine>) {
    out.push(WorldLine::new(a, b, color, 2.0, WorldDepth::ThroughWalls));
}

pub fn outline(min: [f64; 3], max: [f64; 3], color: u32, out: &mut Vec<WorldLine>) {
    for a in 0..8usize {
        for axis in 0..3 {
            if a >> axis & 1 == 0 {
                let corner = |bits: usize| std::array::from_fn(|i| if bits >> i & 1 == 0 { min[i] } else { max[i] });
                line(corner(a), corner(a | 1 << axis), color, out);
            }
        }
    }
}

pub fn cube(p: [i32; 3], color: u32, out: &mut Vec<WorldLine>) {
    let min = p.map(f64::from);
    outline(min, min.map(|v| v + 1.0), color, out);
}

pub fn middle(p: [i32; 3]) -> [f64; 3] {
    p.map(|v| f64::from(v) + 0.5)
}

pub fn tag(draw: &mut dyn WorldDrawContext, at: [f64; 3], text: &str) {
    let _ = draw.name_tag(at, &Text::literal(text), NameTagOptions::new(true, true, 0xF0));
}
