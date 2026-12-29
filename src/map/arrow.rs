//! The player's marker on the map: real shapes, so turning is smooth.
use super::SHADE;

/// Four corners in GUI pixels and a colour; a triangle repeats its last one.
pub type Quad = ([[f32; 2]; 4], u32);
type Point = [f32; 2];

/// "Map arrow", as the menu names them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Arrow {
    Mint,
    #[default]
    White,
    Chevron,
    Beam,
}

impl Arrow {
    pub const ALL: [(Arrow, &str); 4] =
        [(Arrow::Mint, "Mint"), (Arrow::White, "White"), (Arrow::Chevron, "Chevron"), (Arrow::Beam, "Beam")];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|a| a.0 == self).map_or("", |a| a.1)
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|a| a.0 == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()].0
    }
}

/// Grows an outline by `by` all round, with sharp corners kept short.
fn grow<const N: usize>(points: [Point; N], by: f32) -> [Point; N] {
    let area: f32 = (0..N).map(|i| points[i][0] * points[(i + 1) % N][1] - points[(i + 1) % N][0] * points[i][1]).sum();
    // The unit normal pointing out of the edge from `a` to `b`.
    let out = |a: Point, b: Point| {
        let [x, y] = [b[0] - a[0], b[1] - a[1]];
        let long = x.hypot(y) * area.signum();
        [y / long, -x / long]
    };
    std::array::from_fn(|i| {
        let (before, here, after) = (points[(i + N - 1) % N], points[i], points[(i + 1) % N]);
        let (a, b) = (out(before, here), out(here, after));
        let share = (1.0 + a[0] * b[0] + a[1] * b[1]).max(0.1);
        let miter = [(a[0] + b[0]) / share, (a[1] + b[1]) / share];
        let cap = (2.0 / miter[0].hypot(miter[1])).min(1.0);
        [0, 1].map(|k| here[k] + miter[k] * by * cap)
    })
}

/// An eight-sided dot.
fn dot(radius: f32) -> [Point; 8] {
    std::array::from_fn(|i| {
        let a = (i as f32 + 0.5) * std::f32::consts::FRAC_PI_4;
        [radius * a.cos(), radius * a.sin()]
    })
}

/// The shapes of `style` at `at`, looking `yaw` degrees: 0 is down the map.
pub fn shapes(style: Arrow, [x, y]: Point, yaw: f32, out: &mut Vec<Quad>) {
    let (sin, cos) = yaw.to_radians().sin_cos();
    // The designs are written as (sideways, ahead).
    let mut add = |points: [Point; 4], color| {
        out.push((points.map(|[u, v]| [x + u * cos - v * sin, y + u * sin + v * cos]), color));
    };
    match style {
        Arrow::Mint | Arrow::White => {
            let (light, dark) = match style {
                Arrow::Mint => (0xFFB4F2D0, 0xFF45A876),
                _ => (0xFFFF_FFFF, 0xFF8E_C5E8),
            };
            // Tip, a back corner, the notch, the other corner.
            let arrow = [[0.0, 2.6], [-1.9, -1.9], [0.0, -0.8], [1.9, -1.9]];
            let [tip, left, notch, right] = grow(arrow, 0.55);
            add([tip, left, notch, notch], SHADE);
            add([tip, notch, right, right], SHADE);
            let [tip, left, notch, right] = arrow;
            add([tip, left, notch, notch], light);
            add([tip, notch, right, right], dark);
        }
        Arrow::Chevron => {
            let open = [[0.0, 3.6], [-2.6, 1.3], [-1.9, 0.5], [0.0, 2.2], [1.9, 0.5], [2.6, 1.3]];
            for (shape, mark, color) in [(grow(open, 0.4), dot(1.15), SHADE), (open, dot(0.75), 0xFFE8_B45A)] {
                let [tip, a, b, inner, c, d] = shape;
                add([tip, a, b, inner], color);
                add([tip, inner, c, d], color);
                for [i, j, k, l] in [[0, 1, 2, 3], [0, 3, 4, 7], [4, 5, 6, 7]] {
                    add([mark[i], mark[j], mark[k], mark[l]], color);
                }
            }
        }
        Arrow::Beam => {
            // See-through cones, one inside the other, fade out the edges.
            for (wide, long) in [(2.7, 4.6), (2.0, 4.0), (1.3, 3.3)] {
                add([[-0.6, 0.0], [-wide, long], [wide, long], [0.6, 0.0]], 0x38C4_E4F8);
            }
            for (mark, color) in [(dot(1.9), SHADE), (dot(1.3), 0xFF9E_D2F4)] {
                for [i, j, k, l] in [[0, 1, 2, 3], [0, 3, 4, 7], [4, 5, 6, 7]] {
                    add([mark[i], mark[j], mark[k], mark[l]], color);
                }
            }
        }
    }
}

/// Rooms and their counts, then the teammates, then the arrow over all.
pub fn paint(view: &super::View, draw: &mut dyn mod_api::DrawContext, [left, top]: Point, s: f32) {
    let fill = |draw: &mut dyn mod_api::DrawContext, [x, y, w, h]: [f32; 4], color| {
        draw.fill([left + x * s, top + y * s, w * s, h * s], color);
    };
    // Text with its middle at `at`; a letter of the font is 8 high.
    let write = |draw: &mut dyn mod_api::DrawContext, at: Point, text: &str, size: f32, color| {
        let size = size * s;
        let from = [left + at[0] * s - draw.text_width(text) * size / 2.0, top + at[1] * s - 4.0 * size];
        draw.text_scaled(text, from, size, color, true);
    };
    for &(rect, color) in &view.base.0 {
        fill(draw, rect, color);
    }
    for (at, count, color) in &view.base.1 {
        // As large as fits its square.
        let size = (14.0 / draw.text_width(count).max(1.0)).min(0.7);
        write(draw, *at, count, size, *color);
    }
    for dot in &view.dots {
        let [x, y] = dot.at;
        let (rim, mid, shade, color) = match dot.ghost {
            false => (2.5, 1.5, SHADE, dot.color),
            // About 60% of the way to solid.
            true => (1.5, 1.0, faded(SHADE), faded(dot.color)),
        };
        fill(draw, [x - rim, y - rim, 2.0 * rim, 2.0 * rim], shade);
        fill(draw, [x - mid, y - mid, 2.0 * mid, 2.0 * mid], color);
    }
    for dot in &view.dots {
        let Some(letter) = &dot.letter else { continue };
        let [x, y] = dot.at;
        // Below the dot in the top row, so that it stays on the map.
        let y = if y < 8.0 { y + 5.5 } else { y - 5.0 };
        write(draw, [x, y], letter, 0.6, dot.color);
    }
    let Some((style, at, yaw)) = view.arrow else { return };
    let mut quads = Vec::new();
    shapes(style, at, yaw, &mut quads);
    for (points, color) in quads {
        draw.quad(points.map(|[x, y]| [left + x * s, top + y * s]), color);
    }
}

fn faded(color: u32) -> u32 {
    ((color >> 24) * 3 / 5) << 24 | (color & 0xFF_FFFF)
}
