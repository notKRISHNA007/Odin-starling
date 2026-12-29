//! Shared world-space shapes and the one look they all have: soft colours with
//! a fixed meaning, short corner brackets, a faint fill, fading with distance.
use mod_api::{NameTagOptions, Text, WorldDepth, WorldDrawContext, WorldLine, WorldQuad};
use std::cell::RefCell;

/// Go, right.
pub const GREEN: u32 = 0xFF7FD6A4;
/// Stop, wrong.
pub const RED: u32 = 0xFFE57373;
/// Next, attention.
pub const GOLD: u32 = 0xFFE8B45A;
/// Information: waypoints and secrets.
pub const AQUA: u32 = 0xFF8EC5E8;
pub const WHITE: u32 = 0xFFE6E6E6;
pub const PURPLE: u32 = 0xFFB08CD9;
pub const BLUE: u32 = 0xFF7F9CE0;
pub const PINK: u32 = 0xFFE09AC8;
pub const ORANGE: u32 = 0xFFE89A6C;
pub const YELLOW: u32 = 0xFFE6D77A;
/// The last three Creeper Beams pairs.
pub const TEAL: u32 = 0xFF4FD8D0;
pub const BROWN: u32 = 0xFFA87C5F;
pub const LEAF: u32 = 0xFF4E9A52;
/// Stands for the black of a wither key, still visible at night.
pub const DARK: u32 = 0xFF585866;

/// The neon colour "Classic" shows in place of each soft one.
const CLASSIC: [(u32, u32); 14] = [
    (GREEN, 0x55FF55),
    (RED, 0xFF5555),
    (GOLD, 0xFFAA00),
    (AQUA, 0x55FFFF),
    (WHITE, 0xFFFFFF),
    (PURPLE, 0xAA00AA),
    (BLUE, 0x5555FF),
    (PINK, 0xFF55FF),
    (ORANGE, 0xFF8800),
    (YELLOW, 0xFFFF55),
    (DARK, 0x000000),
    (TEAL, 0x00AAAA),
    (BROWN, 0x884411),
    (LEAF, 0x00AA00),
];

/// Full strength up to here, gone at `GONE` blocks.
const NEAR: f64 = 12.0;
const GONE: f64 = 48.0;
/// Name tags show this close, at most `MOST`; the nearest `FEW` always.
const TAG_RANGE: f64 = 16.0;
const MOST: usize = 8;
const FEW: usize = 3;
/// How much of each edge a corner bracket covers.
const CORNER: f64 = 0.25;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Style {
    #[default]
    Corners,
    Box,
    Fill,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Colors {
    #[default]
    Soft,
    Classic,
    White,
}

impl Style {
    pub const ALL: [(Style, &str); 3] = [(Style::Corners, "Corners"), (Style::Box, "Box"), (Style::Fill, "Fill")];
}

impl Colors {
    pub const ALL: [(Colors, &str); 3] = [(Colors::Soft, "Soft"), (Colors::Classic, "Classic"), (Colors::White, "White")];
}

/// How a box is treated.
#[derive(Clone, Copy)]
struct Kind {
    /// Faint faces, for blocks but not for mobs or large areas.
    fill: bool,
    /// Fades and vanishes with distance; markers to walk to do not.
    fade: bool,
    strong: bool,
}

const BLOCK: Kind = Kind { fill: true, fade: true, strong: false };

/// What one frame of the world is drawn with.
struct Frame {
    style: Style,
    colors: Colors,
    eye: [f64; 3],
    quads: Vec<WorldQuad>,
    tags: Vec<Tag>,
}

struct Tag {
    far: f64,
    at: [f64; 3],
    text: Text,
    /// Shows however far it is.
    always: bool,
}

thread_local! {
    static FRAME: RefCell<Option<Frame>> = const { RefCell::new(None) };
}

/// The markers that stay put, kept from frame to frame, in buffers that each
/// frame's moving shapes are added to and reuse.
#[derive(Default)]
pub struct Scene {
    pub lines: Vec<WorldLine>,
    quads: Vec<WorldQuad>,
    tags: Vec<Tag>,
    order: Vec<(f64, usize)>,
    /// How much of `lines`, `quads` and `tags` is the kept part.
    kept: [usize; 3],
    /// What the kept part was built from, and where the eye was.
    built: Option<(u64, [f64; 3])>,
}

/// How far the eye may move before fading and tag distances are worked out again.
const STILL: f64 = 0.5;

impl Scene {
    /// Starts a frame. Until `end`, fills and name tags are gathered. True
    /// when the kept markers must be drawn again, followed by `keep`: `key`
    /// covers all they show.
    pub fn begin(&mut self, style: Style, colors: Colors, eye: [f64; 3], key: u64) -> bool {
        let key = key.wrapping_mul(31).wrapping_add((style as u64) * 4 + colors as u64);
        let fresh = self.built.is_some_and(|(was, at)| was == key && distance(eye, at, at) <= STILL);
        if fresh {
            self.lines.truncate(self.kept[0]);
            self.quads.truncate(self.kept[1]);
            self.tags.truncate(self.kept[2]);
        } else {
            self.built = Some((key, eye));
            self.kept = [0; 3];
            self.lines.clear();
            self.quads.clear();
            self.tags.clear();
        }
        let (quads, tags) = (std::mem::take(&mut self.quads), std::mem::take(&mut self.tags));
        FRAME.set(Some(Frame { style, colors, eye, quads, tags }));
        !fresh
    }

    /// Everything drawn so far stays for the next frames.
    pub fn keep(&mut self) {
        self.kept = FRAME.with_borrow(|f| f.as_ref().map_or([0; 3], |f| [self.lines.len(), f.quads.len(), f.tags.len()]));
    }

    /// Submits the lines, the fills and the name tags worth showing.
    pub fn end(&mut self, draw: &mut dyn WorldDrawContext) {
        let Some(frame) = FRAME.take() else { return };
        (self.quads, self.tags) = (frame.quads, frame.tags);
        let (kept, moving) = self.lines.split_at(self.kept[0].min(self.lines.len()));
        for lines in [kept, moving] {
            if !lines.is_empty() {
                let _ = draw.lines(lines);
            }
        }
        if !self.quads.is_empty() {
            let _ = draw.quads(&self.quads);
        }
        let options = NameTagOptions::new(true, true, 0xF0);
        self.order.clear();
        for (i, tag) in self.tags.iter().enumerate() {
            if tag.always {
                // As Odin: a far name grows, so that it can still be read.
                let scale = NameTagOptions::NAME_TAG_SCALE * (tag.far / 10.0).max(1.0) as f32;
                let _ = draw.name_tag(tag.at, &tag.text, options.with_scale(scale));
            } else {
                self.order.push((tag.far, i));
            }
        }
        self.order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (n, &(far, i)) in self.order.iter().enumerate() {
            if n < FEW || (n < MOST && far <= TAG_RANGE) {
                let _ = draw.name_tag(self.tags[i].at, &self.tags[i].text, options);
            }
        }
    }
}

fn settings() -> (Style, Colors, Option<[f64; 3]>) {
    FRAME.with_borrow(|f| f.as_ref().map_or((Style::Corners, Colors::Soft, None), |f| (f.style, f.colors, Some(f.eye))))
}

/// The colour as the player chose to see it, at `strength` of its opacity.
fn paint(color: u32, colors: Colors, strength: f64) -> u32 {
    let alpha = (f64::from(color >> 24) * strength).round() as u32;
    let rgb = color & 0x00FF_FFFF;
    let rgb = match colors {
        Colors::Soft => rgb,
        Colors::Classic => CLASSIC.iter().find(|c| c.0 & 0x00FF_FFFF == rgb).map_or(rgb, |c| c.1),
        // Only the neutral colours: green, red and pairs carry a meaning.
        Colors::White if rgb == AQUA & 0x00FF_FFFF || rgb == GOLD & 0x00FF_FFFF => WHITE & 0x00FF_FFFF,
        Colors::White => rgb,
    };
    alpha << 24 | rgb
}

/// Distance from the eye to the nearest point of a box.
fn distance(eye: [f64; 3], min: [f64; 3], max: [f64; 3]) -> f64 {
    (0..3).map(|i| (eye[i] - eye[i].clamp(min[i], max[i])).powi(2)).sum::<f64>().sqrt()
}

fn fade(far: f64) -> f64 {
    ((GONE - far) / (GONE - NEAR)).clamp(0.0, 1.0)
}

fn segment(a: [f64; 3], b: [f64; 3], color: u32, width: f32, out: &mut Vec<WorldLine>) {
    out.push(WorldLine::new(a, b, color, width, WorldDepth::ThroughWalls));
}

fn shape(min: [f64; 3], max: [f64; 3], color: u32, kind: Kind, out: &mut Vec<WorldLine>) {
    let (style, colors, eye) = settings();
    let strength = eye.filter(|_| kind.fade).map_or(1.0, |eye| fade(distance(eye, min, max)));
    if strength < 0.05 {
        return;
    }
    let corner = |bits: usize| -> [f64; 3] { std::array::from_fn(|i| if bits >> i & 1 == 0 { min[i] } else { max[i] }) };
    let line = paint(color, colors, strength);
    let width = if kind.strong { 2.5 } else { 1.5 };
    if style != Style::Fill {
        for a in 0..8usize {
            for axis in 0..3 {
                let (from, to) = (corner(a), corner(a ^ 1 << axis));
                if style == Style::Corners {
                    let mut end = from;
                    end[axis] += (to[axis] - from[axis]) * CORNER;
                    segment(from, end, line, width, out);
                } else if a >> axis & 1 == 0 {
                    segment(from, to, line, width, out);
                }
            }
        }
    }
    // Faces: the whole look in "Fill", a faint hint under corners on blocks.
    let alpha = match style {
        Style::Fill => 0.28,
        Style::Corners if kind.fill => 0.10,
        _ => return,
    };
    let color = paint(color, colors, strength * alpha * if kind.strong { 2.0 } else { 1.0 });
    FRAME.with_borrow_mut(|frame| {
        let Some(frame) = frame else { return };
        for face in [[0, 2, 6, 4], [1, 5, 7, 3], [0, 4, 5, 1], [2, 3, 7, 6], [0, 1, 3, 2], [4, 6, 7, 5]] {
            frame.quads.push(WorldQuad::new(face.map(corner), color, WorldDepth::ThroughWalls));
        }
    });
}

/// A free line: paths, beams and rings. It does not fade.
pub fn line(a: [f64; 3], b: [f64; 3], color: u32, out: &mut Vec<WorldLine>) {
    segment(a, b, paint(color, settings().1, 1.0), 1.5, out);
}

/// A block-like box.
pub fn outline(min: [f64; 3], max: [f64; 3], color: u32, out: &mut Vec<WorldLine>) {
    shape(min, max, color, BLOCK, out);
}

/// A box that is seen from any distance, such as a place to walk to.
pub fn outline_far(min: [f64; 3], max: [f64; 3], color: u32, out: &mut Vec<WorldLine>) {
    shape(min, max, color, Kind { fade: false, ..BLOCK }, out);
}

/// Round a mob or a large area: never filled under corners, and seen from any
/// distance.
pub fn mob_far(min: [f64; 3], max: [f64; 3], color: u32, out: &mut Vec<WorldLine>) {
    shape(min, max, color, Kind { fill: false, fade: false, strong: false }, out);
}

pub fn cube(p: [i32; 3], color: u32, out: &mut Vec<WorldLine>) {
    let min = p.map(f64::from);
    outline(min, min.map(|v| v + 1.0), color, out);
}

pub fn cube_far(p: [i32; 3], color: u32, out: &mut Vec<WorldLine>) {
    let min = p.map(f64::from);
    outline_far(min, min.map(|v| v + 1.0), color, out);
}

/// The block being looked at, or the next one to get: bolder.
pub fn cube_strong(p: [i32; 3], color: u32, out: &mut Vec<WorldLine>) {
    let min = p.map(f64::from);
    shape(min, min.map(|v| v + 1.0), color, Kind { strong: true, ..BLOCK }, out);
}

pub fn middle(p: [i32; 3]) -> [f64; 3] {
    p.map(|v| f64::from(v) + 0.5)
}

/// Holds a tag for the end of the frame; false outside one.
fn queue(at: [f64; 3], text: &str, always: bool) -> bool {
    FRAME.with_borrow_mut(|frame| {
        let Some(frame) = frame else { return false };
        frame.tags.push(Tag { far: distance(frame.eye, at, at), at, text: Text::literal(text), always });
        true
    })
}

/// `tag` for markers that are kept.
pub fn queue_tag(at: [f64; 3], text: &str) {
    queue(at, text, false);
}

/// A name tag that shows only when it is among the near ones.
pub fn tag(draw: &mut dyn WorldDrawContext, at: [f64; 3], text: &str) {
    if !queue(at, text, false) {
        tag_far(draw, at, text);
    }
}

/// A name tag that always shows, part of the frame so that it can be kept.
pub fn pin(at: [f64; 3], text: &str) {
    queue(at, text, true);
}

/// A name tag that always shows.
pub fn tag_far(draw: &mut dyn WorldDrawContext, at: [f64; 3], text: &str) {
    let _ = draw.name_tag(at, &Text::literal(text), NameTagOptions::new(true, true, 0xF0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        quads: usize,
        tags: Vec<[f64; 3]>,
        scales: Vec<f32>,
    }

    impl WorldDrawContext for Fake {
        fn draw_text_mesh(&mut self, _: mod_api::TextMeshRef, _: [f64; 3], _: [f32; 12], _: u32) -> Result<f32, mod_api::DrawError> {
            Ok(0.0)
        }
        fn lines(&mut self, _: &[WorldLine]) -> Result<(), mod_api::DrawError> {
            Ok(())
        }
        fn quads(&mut self, quads: &[WorldQuad]) -> Result<(), mod_api::DrawError> {
            self.quads += quads.len();
            Ok(())
        }
        fn name_tag(&mut self, at: [f64; 3], _: &Text, options: NameTagOptions) -> Result<(), mod_api::DrawError> {
            self.tags.push(at);
            self.scales.push(options.scale);
            Ok(())
        }
    }

    fn boxed(style: Style, colors: Colors, at: f64, f: fn([f64; 3], [f64; 3], u32, &mut Vec<WorldLine>)) -> (Vec<WorldLine>, usize) {
        let mut scene = Scene::default();
        scene.begin(style, colors, [0.0; 3], 0);
        f([at, 0.0, 0.0], [at + 1.0, 1.0, 1.0], GREEN, &mut scene.lines);
        let mut fake = Fake::default();
        scene.end(&mut fake);
        (scene.lines, fake.quads)
    }

    #[test]
    fn corners_are_short_and_blocks_are_faintly_filled() {
        let (lines, quads) = boxed(Style::Corners, Colors::Soft, 2.0, outline);
        assert_eq!((lines.len(), quads), (24, 6));
        for l in &lines {
            let long: f64 = (0..3).map(|i| (l.to[i] - l.from[i]).abs()).sum();
            assert!((long - 0.25).abs() < 1e-9);
            // Every bracket starts at a corner and stays inside the box.
            assert!(l.from[0] == 2.0 || l.from[0] == 3.0);
            assert!((2.0..=3.0).contains(&l.to[0]) && (0.0..=1.0).contains(&l.to[1]));
            assert_eq!((l.color, l.width), (GREEN, 1.5));
        }
        assert_eq!(boxed(Style::Corners, Colors::Soft, 2.0, mob_far).1, 0);
        let (lines, quads) = boxed(Style::Box, Colors::Soft, 2.0, outline);
        assert_eq!((lines.len(), quads), (12, 0));
        let (lines, quads) = boxed(Style::Fill, Colors::Soft, 2.0, mob_far);
        assert_eq!((lines.len(), quads), (0, 6));
    }

    #[test]
    fn boxes_fade_and_vanish_with_distance() {
        assert_eq!(boxed(Style::Corners, Colors::Soft, 12.0, outline).0[0].color, GREEN);
        assert_eq!(boxed(Style::Corners, Colors::Soft, 30.0, outline).0[0].color >> 24, 0x80);
        let (lines, quads) = boxed(Style::Corners, Colors::Soft, 48.0, outline);
        assert_eq!((lines.len(), quads), (0, 0));
        assert_eq!(boxed(Style::Corners, Colors::Soft, 90.0, outline_far).0[0].color, GREEN);
    }

    #[test]
    fn colours_can_be_classic_or_white() {
        assert_eq!(boxed(Style::Box, Colors::Classic, 0.0, outline).0[0].color, 0xFF55FF55);
        for (color, _) in Colors::ALL {
            let shown = |c| paint(c, color, 1.0);
            assert_ne!(shown(GREEN), shown(RED));
            assert!([GOLD, AQUA].iter().all(|&n| shown(n) != shown(GREEN) && shown(n) != shown(RED)));
        }
        assert_eq!((paint(AQUA, Colors::White, 1.0), paint(GOLD, Colors::White, 1.0)), (WHITE, WHITE));
        assert_eq!(boxed(Style::Box, Colors::White, 0.0, outline).0[0].color, GREEN);
    }

    #[test]
    fn beam_pairs_differ_in_every_mode() {
        for (colors, _) in Colors::ALL {
            let mut shown = crate::puzzles::PAIR_COLORS.map(|c| paint(c, colors, 1.0)).to_vec();
            shown.sort_unstable();
            shown.dedup();
            assert_eq!(shown.len(), crate::puzzles::PAIR_COLORS.len(), "{colors:?}");
        }
    }

    #[test]
    fn kept_markers_are_built_again_only_when_something_changed() {
        let mut scene = Scene::default();
        let mut frame = |colors, eye: [f64; 3], key, moving: bool| {
            let built = scene.begin(Style::Corners, colors, eye, key);
            if built {
                cube([1, 0, 0], GREEN, &mut scene.lines);
                pin([1.0, 0.0, 0.0], "kept");
                scene.keep();
            }
            if moving {
                cube([3, 0, 0], RED, &mut scene.lines);
            }
            let mut fake = Fake::default();
            scene.end(&mut fake);
            (built, scene.lines.len(), fake.quads, fake.tags.len())
        };
        assert_eq!(frame(Colors::Soft, [0.0; 3], 1, true), (true, 48, 12, 1));
        // The moving box goes; the kept one stays, with its fill and tag.
        assert_eq!(frame(Colors::Soft, [0.4, 0.0, 0.0], 1, false), (false, 24, 6, 1));
        assert_eq!(frame(Colors::Soft, [0.6, 0.0, 0.0], 1, false), (true, 24, 6, 1));
        assert_eq!(frame(Colors::Soft, [0.6, 0.0, 0.0], 2, false), (true, 24, 6, 1));
        assert_eq!(frame(Colors::White, [0.6, 0.0, 0.0], 2, false), (true, 24, 6, 1));
    }

    #[test]
    fn a_far_name_that_always_shows_grows() {
        let mut scene = Scene::default();
        scene.begin(Style::Corners, Colors::Soft, [0.0; 3], 0);
        pin([5.0, 0.0, 0.0], "near");
        pin([100.0, 0.0, 0.0], "far");
        let mut fake = Fake::default();
        // A tag that shows only when near keeps its size.
        tag(&mut fake, [100.0, 0.0, 0.0], "a");
        scene.end(&mut fake);
        assert_eq!(fake.scales, [0.025, 0.25, 0.025]);
    }

    #[test]
    fn only_near_tags_show() {
        let shown = |places: &[f64]| {
            let mut scene = Scene::default();
            scene.begin(Style::Corners, Colors::Soft, [0.0; 3], 0);
            let mut fake = Fake::default();
            for &x in places {
                tag(&mut fake, [x, 0.0, 0.0], "a");
            }
            assert!(fake.tags.is_empty());
            scene.end(&mut fake);
            fake.tags.iter().map(|t| t[0]).collect::<Vec<_>>()
        };
        // The nearest few show even when all are far.
        assert_eq!(shown(&[50.0, 20.0, 40.0, 30.0]), [20.0, 30.0, 40.0]);
        assert_eq!(shown(&[1.0, 2.0, 3.0, 4.0, 30.0]), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(shown(&[1.0; 20]).len(), MOST);
    }
}
