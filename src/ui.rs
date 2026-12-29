//! Widget settings, HUD layout and drawing, and moving boxes.
//!
//! Boxes docked under each other form a column: each is drawn right under the
//! last visible one, and boxes of one size look like a single panel.
use crate::map;
use mod_api::text::TextStyle;
use mod_api::{DrawContext, Text};

/// Line colour that is drawn in the chosen accent.
pub const ACCENT: u32 = 0xFF3296DC;
pub const WHITE: u32 = 0xFFFFFFFF;
pub const GRAY: u32 = 0xFFAAAAAA;

pub const ACCENTS: [(&str, u32); 6] = [
    ("Blue", ACCENT),
    ("Green", 0xFF3CC86E),
    ("Purple", 0xFFA878F0),
    ("Orange", 0xFFF0962D),
    ("Red", 0xFFE8555F),
    ("Pink", 0xFFF078BE),
];
pub const BACKDROPS: [(&str, u32); 3] = [("None", 0), ("Soft", 0xA8101018), ("Solid", 0xF0101018)];
pub const SIZES: [(&str, f32); 3] = [("S", 0.85), ("M", 1.0), ("L", 1.2)];
/// The default layout is made for this screen; smaller ones shrink every box.
const DESIGN: [f32; 2] = [427.0, 240.0];
/// Wrapped alerts take at most this part of the screen's width.
const ALERT_WIDTH: f32 = 0.4;
/// How close an edge snaps, and how close a box docks.
const SNAP: f32 = 4.0;
const DOCK: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Anchor {
    #[default]
    Left,
    Center,
    Right,
}

impl Anchor {
    /// The part of the box's width that lies left of its position.
    fn shift(self) -> f32 {
        match self {
            Self::Left => 0.0,
            Self::Center => 0.5,
            Self::Right => 1.0,
        }
    }

    /// Left, middle or right third of the screen.
    fn of(centre: f32, screen: f32) -> Self {
        if centre * 3.0 < screen {
            Self::Left
        } else if centre * 3.0 > screen * 2.0 {
            Self::Right
        } else {
            Self::Center
        }
    }
}

use Anchor::{Center as C, Left as L, Right as R};

/// Name, on by default, default position as screen fractions, anchor, the box
/// it is docked under, edit-mode sample. A docked box repeats its column's
/// position. The default columns do not overlap at any phone size.
#[rustfmt::skip]
const WIDGETS: [(&str, bool, f32, f32, Anchor, &str, &str); 33] = [
    ("area", true, 0.01, 0.19, L, "perf", "Area: Hub"),
    ("zone", true, 0.01, 0.19, L, "area", "Zone: Village"),
    ("floor", true, 0.01, 0.19, L, "zone", "Floor: F7"),
    ("slayer", true, 0.01, 0.19, L, "floor", "Revenant Horror IV"),
    ("lobby", false, 0.01, 0.19, L, "quiver", "Lobby: m12AB"),
    ("health", true, 0.01, 0.48, L, "", "Health 1,000/1,000"),
    ("mana", true, 0.01, 0.48, L, "health", "Mana 500/500"),
    ("defense", true, 0.01, 0.48, L, "mana", "Defense 300"),
    ("perf", true, 0.01, 0.19, L, "", "FPS 60 80ms"),
    ("quiver", true, 0.01, 0.19, L, "slayer", "Flint Arrow x640"),
    ("spring", true, 0.58, 0.28, C, "ticks", "Spring 13.5"),
    ("splits", true, 0.01, 0.48, L, "speed", "Splits"),
    ("alert", true, 0.5, 0.008, C, "", "Alert text"),
    ("warp", true, 0.58, 0.28, C, "gyrocd", "Warp: 30s"),
    ("gyrocd", true, 0.58, 0.28, C, "spring", "Gyro: 30s"),
    ("score", true, 0.99, 0.008, R, "map", "Score 300"),
    ("room", true, 0.99, 0.008, R, "score", "Room secrets 2/4"),
    ("puzzles", true, 0.99, 0.008, R, "room", "Puzzles (2)"),
    ("blessings", true, 0.99, 0.008, R, "puzzles", "Power 19"),
    ("team", false, 0.465, 0.28, R, "", "Playername123456 Mage 50"),
    ("saves", true, 0.58, 0.28, C, "", "Bonzo 180s"),
    ("ticks", true, 0.58, 0.28, C, "saves", "Goldor 2.5s"),
    ("map", true, 0.99, 0.008, R, "", "Map"),
    ("breaker", false, 0.58, 0.28, C, "warp", "17/20⸕"),
    ("chests", false, 0.99, 0.008, R, "blessings", "Chests: 12"),
    ("overflow", false, 0.01, 0.48, L, "defense", "Overflow 200"),
    ("vitality", false, 0.01, 0.48, L, "overflow", "Vitality 100/100"),
    ("ehp", false, 0.01, 0.48, L, "vitality", "EHP 4,000"),
    ("speed", false, 0.01, 0.48, L, "ehp", "Speed 100"),
    ("kuudra", true, 0.58, 0.28, C, "breaker", "Kuudra 99.97K/100k"),
    ("build", true, 0.58, 0.28, C, "kuudra", "Build: 50%"),
    ("fresh", true, 0.58, 0.28, C, "build", "Player 9.0s"),
    ("ktracker", false, 0.99, 0.008, R, "chests", "Kuudra tracker"),
];
/// Defaults of 0.9.4. A saved box still exactly there takes the new one.
#[rustfmt::skip]
const DEFAULTS_094: [(&str, f32, f32); 29] = [
    ("area", 0.01, 0.08), ("zone", 0.01, 0.145), ("floor", 0.01, 0.21), ("slayer", 0.01, 0.275),
    ("lobby", 0.25, 0.21), ("health", 0.01, 0.34), ("mana", 0.01, 0.405), ("defense", 0.01, 0.47),
    ("perf", 0.01, 0.01), ("quiver", 0.62, 0.01), ("spring", 0.53, 0.71), ("splits", 0.01, 0.54),
    ("alert", 0.43, 0.07), ("warp", 0.53, 0.78), ("gyrocd", 0.73, 0.53), ("score", 0.73, 0.59),
    ("room", 0.83, 0.925), ("puzzles", 0.43, 0.15), ("blessings", 0.36, 0.71), ("team", 0.40, 0.76),
    ("saves", 0.83, 0.78), ("ticks", 0.42, 0.43), ("map", 0.80, 0.14), ("breaker", 0.45, 0.70),
    ("chests", 0.60, 0.44),
    // The Kuudra boxes as first made, before docking.
    ("kuudra", 0.40, 0.09), ("build", 0.72, 0.09), ("fresh", 0.72, 0.26), ("ktracker", 0.62, 0.46),
];
/// And those from before.
#[rustfmt::skip]
const OLD_DEFAULTS: [(&str, f32, f32); 21] = [
    ("area", 0.01, 0.16), ("zone", 0.01, 0.23), ("floor", 0.01, 0.30), ("slayer", 0.01, 0.37),
    ("lobby", 0.01, 0.44), ("health", 0.20, 0.16), ("mana", 0.20, 0.23), ("defense", 0.20, 0.30),
    ("perf", 0.20, 0.01), ("quiver", 0.20, 0.37), ("spring", 0.45, 0.62), ("splits", 0.01, 0.52),
    ("alert", 0.40, 0.28), ("warp", 0.01, 0.60), ("gyrocd", 0.45, 0.56), ("score", 0.40, 0.09),
    ("room", 0.40, 0.56), ("puzzles", 0.60, 0.09), ("blessings", 0.20, 0.44), ("saves", 0.20, 0.62),
    ("ticks", 0.40, 0.40),
];
/// Defaults that moved since 0.9.5, where saves hold dock and anchor. A saved
/// box still exactly at the old place, on its own, takes the new one.
const MOVED: [(&str, f32, f32, Anchor); 1] = [("team", 0.5, 0.72, C)];
pub const COUNT: usize = WIDGETS.len();
const HEALTH: usize = 5;
const MANA: usize = 6;
pub const ALERT: usize = 12;
const MAP: usize = 22;

pub fn names() -> impl Iterator<Item = &'static str> {
    WIDGETS.iter().map(|w| w.0)
}

/// Coloured pieces of one line.
pub type Line = Vec<(String, u32)>;

pub fn pair(label: &str, value: impl ToString) -> Vec<Line> {
    vec![vec![(format!("{label} "), ACCENT), (value.to_string(), WHITE)]]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widget {
    pub enabled: bool,
    /// Position of the anchor point as a fraction of the screen, so it
    /// survives GUI scale changes. A docked box follows its column instead.
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub anchor: Anchor,
    /// The box this one is drawn under.
    pub dock: Option<usize>,
}

fn default_widget(i: usize) -> Widget {
    let (name, enabled, x, y, anchor, dock, _) = WIDGETS[i];
    // Alerts are a little larger than the rest.
    let scale = if name == "alert" { 1.2 } else { 1.0 };
    Widget { enabled, x, y, scale, anchor, dock: names().position(|n| n == dock) }
}

/// Settings shared by all boxes: indexes into the tables above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub accent: usize,
    pub backdrop: usize,
    pub size: usize,
    /// Thin bars under health and mana.
    pub bars: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self { accent: 0, backdrop: 1, size: 1, bars: false }
    }
}

impl Style {
    pub fn color(&self) -> u32 {
        ACCENTS[self.accent].1
    }
}

/// One measured line, and which line of the content it was wrapped from.
#[derive(Debug)]
struct Row {
    pieces: Vec<(String, u32, f32)>,
    width: f32,
    source: usize,
}

/// A box's measured content, kept until its lines change.
#[derive(Debug, Default)]
struct Measured {
    lines: Vec<Line>,
    sample: bool,
    wrap: f32,
    rows: Vec<Row>,
    width: f32,
}

/// How a box is drawn inside its rectangle.
#[derive(Clone, Copy, Debug, Default)]
struct Place {
    scale: f32,
    top: f32,
    centred: bool,
}

#[derive(Debug)]
struct Drag {
    i: usize,
    /// Where the finger has taken the box, before snapping.
    pos: [f32; 2],
    moved: [f32; 2],
    started: bool,
    /// The box it docks under when let go.
    target: Option<usize>,
    guides: [Option<f32>; 2],
    /// Where its left edge was and the side it grew from, when picked up.
    from: f32,
    anchor: Anchor,
    /// The layout when it was picked up.
    before: [Widget; COUNT],
}

/// What the layout was last made from, apart from the lines.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Key {
    widgets: [Widget; COUNT],
    style: Style,
    screen: [f32; 2],
    editing: bool,
    map: bool,
}

#[derive(Debug)]
pub struct Ui {
    pub widgets: [Widget; COUNT],
    pub style: Style,
    pub editing: bool,
    /// Set when the settings need saving.
    pub dirty: bool,
    /// How opaque each alert line is.
    pub fade: [f32; 3],
    /// How full the health and mana bars are.
    pub bars: [Option<f32>; 2],
    /// Last drawn rectangles, `[x, y, width, height]`, for touch hit tests.
    rects: [Option<[f32; 4]>; COUNT],
    places: [Place; COUNT],
    measured: [Measured; COUNT],
    title: (String, f32),
    key: Option<Key>,
    screen: [f32; 2],
    drag: Option<Drag>,
    /// Box picked for moving with chat buttons.
    selected: Option<usize>,
    /// Box just hidden: "Next" goes on from it.
    hidden: Option<usize>,
    /// The layout before the last change in the editor.
    undo: Option<[Widget; COUNT]>,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            widgets: std::array::from_fn(default_widget),
            style: Style::default(),
            editing: false,
            dirty: false,
            fade: [1.0; 3],
            bars: [None; 2],
            rects: [None; COUNT],
            places: [Place::default(); COUNT],
            measured: std::array::from_fn(|_| Measured::default()),
            title: Default::default(),
            key: None,
            screen: [1.0, 1.0],
            drag: None,
            selected: None,
            hidden: None,
            undo: None,
        }
    }
}

fn index(name: &str) -> Result<usize, String> {
    names().position(|n| n == name).ok_or_else(|| {
        format!("Unknown widget '{name}'. Try: {}", names().collect::<Vec<_>>().join(", "))
    })
}

fn colored(text: &str, color: &str) -> Text {
    let mut style = TextStyle::default();
    style.color = Some(color.into());
    Text::literal(text).with_style(style)
}

pub fn prefixed(message: &str, color: &str) -> Text {
    colored("Odin » ", "#3296DC").append(colored(message, color))
}

pub fn contains([x, y, w, h]: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= x && p[0] < x + w && p[1] >= y && p[1] < y + h
}

/// Splits lines into measured rows no wider than `wrap`, at spaces when
/// there are any. Only one-piece lines are wrapped.
fn measure(draw: &dyn DrawContext, lines: &[Line], wrap: f32) -> Vec<Row> {
    let mut rows = Vec::new();
    for (source, line) in lines.iter().enumerate() {
        let pieces: Vec<(String, u32, f32)> =
            line.iter().map(|(t, c)| (t.clone(), *c, draw.text_width(t))).collect();
        let width: f32 = pieces.iter().map(|p| p.2).sum();
        if width <= wrap || pieces.len() != 1 {
            rows.push(Row { pieces, width, source });
            continue;
        }
        let color = pieces[0].1;
        let mut rest = pieces[0].0.as_str();
        while !rest.is_empty() {
            let mut end = rest.len();
            while end > 0 && draw.text_width(&rest[..end]) > wrap {
                let shorter = &rest[..end];
                let cut = shorter.rfind(' ').filter(|&at| at > 0);
                end = cut.unwrap_or_else(|| shorter.char_indices().next_back().map_or(0, |c| c.0));
            }
            // Not even one letter fits.
            if end == 0 {
                end = rest.len();
            }
            let part = &rest[..end];
            let width = draw.text_width(part);
            rows.push(Row { pieces: vec![(part.into(), color, width)], width, source });
            rest = rest[end..].trim_start();
        }
    }
    rows
}

/// The nearest of `marks` within snapping distance: the position and the line
/// to show for it.
fn snap(value: f32, limit: f32, marks: impl Iterator<Item = (f32, f32)>) -> (f32, Option<f32>) {
    let mut best = (value, None);
    let mut near = SNAP;
    for (at, line) in marks {
        if (at - value).abs() < near && (0.0..=limit).contains(&at) {
            near = (at - value).abs();
            best = (at, Some(line));
        }
    }
    best
}

impl Ui {
    pub fn toggle(&mut self, name: &str) -> Result<bool, String> {
        let w = &mut self.widgets[index(name)?];
        w.enabled = !w.enabled;
        self.dirty = true;
        Ok(w.enabled)
    }

    pub fn enabled(&self, name: &str) -> bool {
        index(name).is_ok_and(|i| self.widgets[i].enabled)
    }

    /// Keeps the layout from `before` for "Undo", if anything really changed.
    fn changed(&mut self, before: [Widget; COUNT]) {
        // A position worked out again may differ in the last digit.
        let near = |(a, b): (&Widget, &Widget)| {
            (a.x - b.x).abs() < 1e-5 && (a.y - b.y).abs() < 1e-5 && Widget { x: b.x, y: b.y, ..*a } == *b
        };
        if self.widgets.iter().zip(&before).all(near) {
            self.widgets = before;
            return;
        }
        self.undo = Some(before);
        self.dirty = true;
    }

    pub fn reset(&mut self) {
        let before = self.widgets;
        self.widgets = std::array::from_fn(default_widget);
        self.selected = None;
        self.hidden = None;
        self.drag = None;
        self.changed(before);
    }

    /// Takes back the last move, resize, hide or reset.
    pub fn undo(&mut self) {
        if let Some(widgets) = self.undo.take() {
            self.widgets = widgets;
            self.drag = None;
            self.dirty = true;
        }
    }

    pub fn can_undo(&self) -> bool {
        self.undo.is_some()
    }

    pub fn start_editing(&mut self) {
        self.editing = true;
        self.selected = None;
        self.hidden = None;
        self.drag = None;
        self.undo = None;
    }

    pub fn stop_editing(&mut self) {
        self.release();
        self.editing = false;
        self.selected = None;
    }

    /// The picked box's name and last drawn rectangle.
    pub fn selected(&self) -> Option<(&'static str, Option<[f32; 4]>)> {
        self.selected.map(|i| (WIDGETS[i].0, self.rects[i]))
    }

    /// The box docked directly under `i`.
    fn child(&self, i: usize) -> Option<usize> {
        self.widgets.iter().position(|w| w.dock == Some(i))
    }

    /// The last box of the column `i` is in.
    fn tail(&self, mut i: usize) -> usize {
        while let Some(next) = self.child(i) {
            i = next;
        }
        i
    }

    /// `i` is `of` or docked somewhere under it.
    fn under(&self, mut i: usize, of: usize) -> bool {
        for _ in 0..=COUNT {
            if i == of {
                return true;
            }
            let Some(up) = self.widgets[i].dock else { break };
            i = up;
        }
        false
    }

    /// The first box of the column `i` is in.
    fn root(&self, mut i: usize) -> usize {
        for _ in 0..COUNT {
            let Some(up) = self.widgets[i].dock else { break };
            i = up;
        }
        i
    }

    /// Height of `i` and everything docked under it, as last drawn.
    fn column_height(&self, i: usize) -> f32 {
        (0..COUNT).filter(|&k| self.under(k, i)).filter_map(|k| self.rects[k]).map(|r| r[3]).sum()
    }

    /// Breaks dock cycles and keeps every column a single chain.
    fn sanitize(&mut self) {
        for i in 0..COUNT {
            let mut at = self.widgets[i].dock;
            for _ in 0..COUNT {
                if at == Some(i) {
                    self.widgets[i].dock = None;
                    break;
                }
                at = at.and_then(|a| self.widgets[a].dock);
            }
        }
        for parent in 0..COUNT {
            let mut first = None;
            for i in 0..COUNT {
                if self.widgets[i].dock != Some(parent) {
                    continue;
                }
                match first {
                    None => first = Some(i),
                    Some(other) => self.widgets[i].dock = Some(self.tail(other)),
                }
            }
        }
    }

    /// Moves the picked box by GUI pixels and changes its size. A moved box
    /// leaves the column it was in.
    pub fn nudge(&mut self, dx: f32, dy: f32, grow: f32) {
        let Some(i) = self.selected else { return };
        let before = self.widgets;
        let [screen_w, screen_h] = self.screen;
        if dx != 0.0 || dy != 0.0 {
            // Start from where the box is drawn, in case it was pushed on screen.
            let grows_from = self.widgets[self.root(i)].anchor;
            let column = self.column_height(i);
            let w = &mut self.widgets[i];
            let [x, y, width, height] =
                self.rects[i].unwrap_or([w.x * screen_w, w.y * screen_h, 0.0, 0.0]);
            let left = (x + dx).clamp(0.0, (screen_w - width).max(0.0));
            let top = (y + dy).clamp(0.0, (screen_h - column.max(height)).max(0.0));
            // An arrow into an edge moves nothing.
            if (left, top) != (x, y) || w.dock.is_some() {
                // Only a sideways move picks a new side: the editor's short
                // sample says nothing about how wide the box will be.
                w.anchor = if left == x { grows_from } else { Anchor::of(left + width / 2.0, screen_w) };
                w.dock = None;
                w.x = (left + width * w.anchor.shift()) / screen_w;
                w.y = top / screen_h;
            }
        }
        if grow != 0.0 {
            // In whole tenths, so that "-" then "+" gives the same size again.
            let w = &mut self.widgets[i];
            w.scale = (((w.scale + grow) * 10.0).round() / 10.0).clamp(0.5, 3.0);
        }
        self.changed(before);
    }

    /// Picks the next enabled box, for controls that cannot point at one.
    pub fn select_next(&mut self) {
        let from = self.selected.or(self.hidden).map_or(0, |i| i + 1);
        self.selected = (0..COUNT).map(|k| (from + k) % COUNT).find(|&i| self.widgets[i].enabled);
    }

    /// Switches off the picked box.
    pub fn hide_selected(&mut self) {
        if let Some(i) = self.selected.take() {
            let before = self.widgets;
            self.widgets[i].enabled = false;
            self.rects[i] = None;
            self.hidden = Some(i);
            self.changed(before);
        }
    }

    /// The style line and one line per widget:
    /// `name enabled x y scale dock anchor`.
    pub fn serialize(&self) -> String {
        let s = self.style;
        let mut out = format!("style\t{}\t{}\t{}\t{}\n", s.accent, s.backdrop, s.size, s.bars);
        for (n, w) in names().zip(&self.widgets) {
            let dock = w.dock.map_or("-", |d| WIDGETS[d].0);
            let anchor = match w.anchor {
                Anchor::Left => 'l',
                Anchor::Center => 'c',
                Anchor::Right => 'r',
            };
            out += &format!("{n} {} {} {} {} {dock} {anchor}\n", w.enabled, w.x, w.y, w.scale);
        }
        out
    }

    fn load_style(&mut self, values: &str) {
        let mut words = values.split('\t');
        let mut next = |count: usize, old: usize| {
            words.next().and_then(|w| w.parse().ok()).filter(|&v| v < count).unwrap_or(old)
        };
        let s = &mut self.style;
        s.accent = next(ACCENTS.len(), s.accent);
        s.backdrop = next(BACKDROPS.len(), s.backdrop);
        s.size = next(SIZES.len(), s.size);
        // A newer version may add fields after this one.
        s.bars = words.next() == Some("true");
    }

    /// Bad or unknown lines are skipped, keeping their defaults. Lines without
    /// a dock are from before docking: untouched boxes take the new layout,
    /// moved ones stay alone where they were.
    pub fn load(&mut self, data: &str) {
        let mut moved = [false; COUNT];
        let mut old = false;
        for line in data.lines() {
            if let Some(values) = line.strip_prefix("style\t") {
                self.load_style(values);
                continue;
            }
            let words: Vec<&str> = line.split_whitespace().collect();
            let [name, enabled, x, y, scale, ref rest @ ..] = words[..] else { continue };
            let (Ok(i), Ok(enabled), Ok(x), Ok(y), Ok(scale)) = (
                index(name),
                enabled.parse(),
                x.parse::<f32>(),
                y.parse::<f32>(),
                scale.parse::<f32>(),
            ) else {
                continue;
            };
            if !(x.is_finite() && y.is_finite() && scale.is_finite()) || !matches!(rest.len(), 0 | 2) {
                continue;
            }
            let mut widget = Widget {
                enabled,
                x: x.clamp(0.0, 1.0),
                y: y.clamp(0.0, 1.0),
                scale: scale.clamp(0.5, 3.0),
                anchor: Anchor::Left,
                dock: None,
            };
            if let [dock, anchor] = *rest {
                widget.dock = index(dock).ok();
                widget.anchor = match anchor {
                    "c" => Anchor::Center,
                    "r" => Anchor::Right,
                    _ => Anchor::Left,
                };
                if dock == "-" && MOVED.contains(&(name, x, y, widget.anchor)) {
                    widget = Widget { enabled, scale: widget.scale, ..default_widget(i) };
                }
            } else {
                old = true;
                let at = (name, x, y);
                moved[i] = !(DEFAULTS_094.contains(&at) || OLD_DEFAULTS.contains(&at));
                if !moved[i] {
                    let fresh = default_widget(i);
                    let scale = if scale == 1.0 { fresh.scale } else { widget.scale };
                    widget = Widget { enabled, scale, ..fresh };
                }
            }
            self.widgets[i] = widget;
        }
        if old {
            // Nothing is docked under a box the player moved away.
            for i in (0..COUNT).filter(|&i| !moved[i]) {
                let mut up = default_widget(i).dock;
                while let Some(p) = up.filter(|&p| moved[p]) {
                    up = default_widget(p).dock;
                }
                self.widgets[i].dock = up;
            }
        }
        self.sanitize();
    }

    fn visible(&self, i: usize, map: bool) -> bool {
        self.widgets[i].enabled
            && (!self.measured[i].rows.is_empty() || (i == MAP && (map || self.editing)))
    }

    /// The scale every box's own scale is multiplied by.
    fn size(&self) -> f32 {
        let [screen_w, screen_h] = self.screen;
        SIZES[self.style.size].1 * (screen_w / DESIGN[0]).min(screen_h / DESIGN[1]).clamp(0.56, 1.0)
    }

    /// Places every visible box, one column at a time.
    fn layout(&mut self, map: bool) {
        let [screen_w, screen_h] = self.screen;
        let size = self.size();
        self.rects = [None; COUNT];
        for root in 0..COUNT {
            if self.widgets[root].dock.is_some() {
                continue;
            }
            let mut column = [0; COUNT];
            let mut count = 0;
            let mut next = Some(root);
            while let Some(i) = next {
                if self.visible(i, map) {
                    column[count] = i;
                    count += 1;
                }
                next = self.child(i);
            }
            let column = &column[..count];
            let at = self.widgets[root];
            let mut widths = [0.0f32; COUNT];
            let mut heights = [0.0f32; COUNT];
            let mut start = 0;
            while start < count {
                // A run of one size is one panel.
                let scale = self.widgets[column[start]].scale;
                let run = column[start..].iter().take_while(|&&i| self.widgets[i].scale == scale).count();
                let s = scale * size;
                let width = column[start..start + run]
                    .iter()
                    .map(|&i| if i == MAP { map::SIZE[0] * s } else { (self.measured[i].width + 9.0) * s })
                    .fold(0.0, f32::max);
                for k in start..start + run {
                    let i = column[k];
                    let (top, height) = if i == MAP {
                        (0.0, map::SIZE[1] * s)
                    } else {
                        let top = if k == start { 2.0 * s } else { 0.0 };
                        let bottom = if k + 1 == start + run { 2.0 * s } else { 0.0 };
                        let bar = if self.style.bars && matches!(i, HEALTH | MANA) { 3.0 } else { 0.0 };
                        let lines = self.measured[i].rows.len() as f32 * 10.0;
                        (top, (lines + bar) * s + top + bottom)
                    };
                    widths[k] = width;
                    heights[k] = height;
                    self.places[i] = Place { scale: s, top, centred: at.anchor == Anchor::Center };
                }
                start += run;
            }
            let total: f32 = heights[..count].iter().sum();
            let mut y = (at.y * screen_h).min(screen_h - total).max(0.0);
            for (k, &i) in column.iter().enumerate() {
                let x = (at.x * screen_w - widths[k] * at.anchor.shift()).min(screen_w - widths[k]).max(0.0);
                self.rects[i] = Some([x, y, widths[k], heights[k]]);
                y += heights[k];
            }
        }
    }

    /// `content` holds each widget's lines, in `names()` order; none hides it.
    /// Text is measured and boxes are placed only when something changed.
    pub fn render(&mut self, draw: &mut dyn DrawContext, content: &[Vec<Line>], map: Option<&map::View>) {
        self.screen = draw.size();
        let mut changed = false;
        for i in 0..COUNT {
            let widget = self.widgets[i];
            let live = content.get(i).filter(|_| widget.enabled).map_or(&[][..], Vec::as_slice);
            // Placeholder so that every enabled box can be dragged while editing.
            let sample = widget.enabled && self.editing && live.is_empty() && i != MAP;
            let wrap = if i == ALERT {
                self.screen[0] * ALERT_WIDTH / (widget.scale * self.size())
            } else {
                f32::INFINITY
            };
            let m = &self.measured[i];
            if m.sample == sample && m.wrap == wrap && (sample || m.lines == live) {
                continue;
            }
            let lines = if sample { vec![vec![(WIDGETS[i].6.to_string(), GRAY)]] } else { live.to_vec() };
            let rows = measure(draw, &lines, wrap);
            let width = rows.iter().map(|r| r.width).fold(0.0, f32::max);
            self.measured[i] = Measured { lines, sample, wrap, rows, width };
            changed = true;
        }
        let title = map.map_or("Map", |m| m.title.as_str());
        if self.title.0 != title {
            self.title = (title.into(), draw.text_width(title));
        }
        let key = Key {
            widgets: self.widgets,
            style: self.style,
            screen: self.screen,
            editing: self.editing,
            map: map.is_some(),
        };
        if changed || self.key != Some(key) {
            self.key = Some(key);
            self.layout(map.is_some());
        }
        // A held box, with what is docked under it, goes on top of the others.
        let held = |i| self.drag.as_ref().is_some_and(|d| self.under(i, d.i));
        for on_top in [false, true] {
            for i in (0..COUNT).filter(|&i| held(i) == on_top) {
                if let Some(rect) = self.rects[i] {
                    self.paint(draw, i, rect, map);
                }
            }
        }
        if self.editing {
            self.paint_guides(draw);
        }
    }

    fn paint(&self, draw: &mut dyn DrawContext, i: usize, [x, y, width, height]: [f32; 4], map: Option<&map::View>) {
        let Place { scale: s, top, centred } = self.places[i];
        let accent = self.style.color();
        let background = if self.selected == Some(i) {
            0xD0806020
        } else if self.editing {
            0xD0204060
        } else {
            BACKDROPS[self.style.backdrop].1
        };
        let faded = |color: u32, alpha: f32| (((color >> 24) as f32 * alpha) as u32) << 24 | (color & 0xFF_FFFF);
        // The map draws its own background.
        let background = if i == MAP && !self.editing && self.selected != Some(i) { 0 } else { background };
        // A fading alert takes its background with it.
        let whole = if i == ALERT && !self.editing {
            self.fade.iter().copied().fold(0.0, f32::max)
        } else {
            1.0
        };
        if background != 0 && whole > 0.02 {
            draw.fill([x, y, width, height], faded(background, whole));
            draw.fill([x, y, 2.0 * s, height], faded(accent, whole));
        }
        if i == MAP {
            let left = x + (width - map::SIZE[0] * s) / 2.0;
            if let Some(m) = map {
                map::paint(m, draw, [left, y], s);
            }
            // Long room names shrink to fit.
            let fit = s.min((width - 4.0 * s) / self.title.1.max(1.0));
            let at = [x + 2.0 * s + (width - 4.0 * s - self.title.1 * fit) / 2.0, y + height - 9.0 * s];
            let color = map.map_or(WHITE, |m| m.title_color);
            draw.text_scaled(&self.title.0, at, fit, color, true);
            return;
        }
        let measured = &self.measured[i];
        for (row, line) in measured.rows.iter().enumerate() {
            let alpha = match i {
                ALERT if !measured.sample => self.fade.get(line.source).copied().unwrap_or(0.0),
                _ => 1.0,
            };
            // The game draws a nearly clear text colour as opaque.
            if alpha <= 0.02 {
                continue;
            }
            let mut left = if centred { x + (width - line.width * s) / 2.0 + s } else { x + 5.0 * s };
            let at = y + top + (1.0 + 10.0 * row as f32) * s;
            for (text, color, w) in &line.pieces {
                let color = if *color == ACCENT { accent } else { *color };
                draw.text_scaled(text, [left, at], s, faded(color, alpha), true);
                left += w * s;
            }
        }
        if self.style.bars && matches!(i, HEALTH | MANA) {
            let at = y + top + 10.0 * measured.rows.len() as f32 * s;
            let full = width - 9.0 * s;
            let fill = self.bars[i - HEALTH].unwrap_or(if self.editing { 1.0 } else { 0.0 });
            let color = if i == HEALTH { 0xFFFF5555 } else { 0xFF55FFFF };
            draw.fill([x + 5.0 * s, at, full, 2.0 * s], 0x80505058);
            draw.fill([x + 5.0 * s, at, full * fill.clamp(0.0, 1.0), 2.0 * s], color);
        }
    }

    /// The lines a held box has snapped to, and where it would dock.
    fn paint_guides(&self, draw: &mut dyn DrawContext) {
        let Some(drag) = &self.drag else { return };
        let [screen_w, screen_h] = self.screen;
        if let Some(x) = drag.guides[0] {
            draw.fill([x.min(screen_w - 1.0), 0.0, 1.0, screen_h], 0xB0FFFF55);
        }
        if let Some(y) = drag.guides[1] {
            draw.fill([0.0, y.min(screen_h - 1.0), screen_w, 1.0], 0xB0FFFF55);
        }
        if let Some([x, y, w, h]) = drag.target.and_then(|t| self.rects[t]) {
            draw.fill([x, y + h - 2.0, w, 3.0], 0xFF55FF55);
        }
    }

    /// True if the press landed on a box and should not reach the screen.
    pub fn press(&mut self, mouse: [f32; 2]) -> bool {
        // A box still held is let go first, so that its move can be undone.
        self.release();
        if !self.editing {
            return false;
        }
        // Last drawn is on top.
        let hit = self.rects.iter().rposition(|r| r.is_some_and(|r| contains(r, mouse)));
        let Some(i) = hit else { return false };
        self.selected = Some(i);
        let [x, y, ..] = self.rects[i].unwrap_or_default();
        self.drag = Some(Drag {
            i,
            pos: [x, y],
            moved: [0.0; 2],
            started: false,
            target: None,
            guides: [None; 2],
            from: x,
            anchor: self.widgets[self.root(i)].anchor,
            before: self.widgets,
        });
        true
    }

    /// A finger is holding a box: the screen's widgets must stay mounted.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn drag(&mut self, mut delta: [f32; 2]) -> bool {
        let Some(mut drag) = self.drag.take() else { return false };
        let i = drag.i;
        if !drag.started {
            drag.moved = [drag.moved[0] + delta[0], drag.moved[1] + delta[1]];
            // A shaky tap must not pull the box out of its column.
            if drag.moved[0].abs().max(drag.moved[1].abs()) < 2.0 {
                self.drag = Some(drag);
                return true;
            }
            delta = drag.moved;
            drag.started = true;
            self.widgets[i].dock = None;
            self.widgets[i].anchor = Anchor::Left;
            // Out of its column it has its own width and padding.
            if let Some(key) = self.key.take() {
                self.layout(key.map);
            }
        }
        let [screen_w, screen_h] = self.screen;
        let [_, _, width, height] = self.rects[i].unwrap_or_default();
        let limit = [(screen_w - width).max(0.0), (screen_h - self.column_height(i).max(height)).max(0.0)];
        // Stop where the box stops being drawn, so it follows the finger back.
        for axis in 0..2 {
            drag.pos[axis] = (drag.pos[axis] + delta[axis]).clamp(0.0, limit[axis]);
        }
        let others: Vec<(usize, [f32; 4])> = (0..COUNT)
            .filter(|&k| !self.under(k, i))
            .filter_map(|k| Some((k, self.rects[k]?)))
            .collect();
        let [px, py] = drag.pos;
        let middle = |screen: f32, size: f32| ((screen - size) / 2.0, screen / 2.0);
        let (x, guide_x) = snap(
            px,
            limit[0],
            [(0.0, 0.0), middle(screen_w, width), (limit[0], screen_w)].into_iter().chain(
                others.iter().flat_map(|&(_, [ox, _, ow, _])| {
                    [
                        (ox, ox),
                        (ox + ow - width, ox + ow),
                        (ox + ow, ox + ow),
                        (ox - width, ox),
                        (ox + (ow - width) / 2.0, ox + ow / 2.0),
                    ]
                }),
            ),
        );
        let (mut y, mut guide_y) = snap(
            py,
            limit[1],
            [(0.0, 0.0), middle(screen_h, height), (limit[1], screen_h)].into_iter().chain(
                others.iter().flat_map(|&(_, [_, oy, _, oh])| {
                    [(oy, oy), (oy + oh, oy + oh), (oy - height, oy), (oy + oh - height, oy + oh)]
                }),
            ),
        );
        // Docks under the closest end of a column.
        drag.target = None;
        let mut near = DOCK;
        for &(k, [ox, oy, ow, oh]) in &others {
            let mut below = self.child(k);
            while below.is_some_and(|c| others.iter().all(|o| o.0 != c)) {
                below = below.and_then(|c| self.child(c));
            }
            let gap = (py - (oy + oh)).abs();
            if below.is_none() && gap <= near && px < ox + ow && px + width > ox {
                near = gap;
                drag.target = Some(k);
                (y, guide_y) = (oy + oh, None);
            }
        }
        drag.guides = [guide_x, guide_y];
        let w = &mut self.widgets[i];
        w.x = x / screen_w;
        w.y = y / screen_h;
        self.drag = Some(drag);
        true
    }

    /// Lets go: the box docks, or picks its anchor from where it is.
    pub fn release(&mut self) -> bool {
        let Some(drag) = self.drag.take() else { return false };
        if drag.started {
            let i = drag.i;
            if let Some(target) = drag.target {
                let under = Some(self.tail(target));
                // Back where it hung: nothing has changed.
                if drag.before[i].dock == under {
                    self.widgets[i] = drag.before[i];
                } else {
                    self.widgets[i].dock = under;
                }
            } else {
                let screen_w = self.screen[0];
                let width = self.rects[i].map_or(0.0, |r| r[2]);
                let w = &mut self.widgets[i];
                let left = (w.x * screen_w).min(screen_w - width).max(0.0);
                // Straight up or down keeps the side the box grows from.
                w.anchor = if (left - drag.from).abs() < 2.0 {
                    drag.anchor
                } else {
                    Anchor::of(left + width / 2.0, screen_w)
                };
                w.x = (left + width * w.anchor.shift()) / screen_w;
            }
            self.changed(drag.before);
        }
        true
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn toggle_and_save_round_trip() {
        let mut ui = Ui::default();
        assert_eq!(ui.toggle("lobby"), Ok(true));
        ui.selected = Some(1);
        ui.nudge(0.0, 0.0, 9.0);
        let mut other = Ui::default();
        other.load(&ui.serialize());
        assert_eq!(other.widgets, ui.widgets);
        assert_eq!(other.widgets[1].scale, 3.0);
        assert!(ui.toggle("nope").is_err());
    }

    #[test]
    fn tap_selects_then_drag_and_arrows_move() {
        let mut ui = Ui::default();
        ui.screen = [400.0, 200.0];
        ui.rects[0] = Some([10.0, 10.0, 50.0, 13.0]);
        assert!(!ui.press([12.0, 12.0]));
        ui.start_editing();
        assert!(ui.press([12.0, 12.0]));
        assert!(ui.drag([40.0, 0.0]));
        assert!(ui.release());
        assert!((ui.widgets[0].x - 0.125).abs() < 1e-5);
        ui.rects[0] = Some([50.0, 10.0, 50.0, 13.0]);
        ui.nudge(4.0, 0.0, 0.0);
        assert!((ui.widgets[0].x - 0.135).abs() < 1e-5);
        ui.hide_selected();
        assert!(!ui.widgets[0].enabled);
    }

    /// Text is 6 pixels a character, close to the game's font.
    pub struct Fake(pub [f32; 2]);
    impl DrawContext for Fake {
        fn size(&self) -> [f32; 2] {
            self.0
        }
        fn fill(&mut self, _: [f32; 4], _: u32) {}
        fn text_scaled(&mut self, _: &str, _: [f32; 2], _: f32, _: u32, _: bool) {}
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
        fn with_scissor(&mut self, _: [f32; 4], _: &mut dyn FnMut(&mut dyn DrawContext)) -> Result<(), mod_api::GuiClipRefusal> {
            Ok(())
        }
    }

    /// The Kuudra place of `full`; 3 is the editor.
    const KUUDRA: usize = 4;

    /// The longest text each box realistically shows, per place: dungeon
    /// clearing, boss fight and everywhere else.
    fn full(place: usize, name: &str) -> Vec<Line> {
        let line = |n: usize| vec![("x".repeat(n), WHITE)];
        // Kuudra has the boxes every island has, and its own.
        let (place, kuudra) = (place.min(2), place == KUUDRA);
        let (rows, chars) = match (name, place) {
            ("area", _) if kuudra => (1, 20),
            ("kuudra", _) if kuudra => (1, 20),
            ("build", _) if kuudra => (3, 14),
            ("fresh", _) if kuudra => (4, 21),
            ("area", 2) => (1, 27),
            ("area", _) => (1, 14),
            ("zone", _) => (1, 23),
            ("floor", 0 | 1) => (1, 8),
            ("slayer", 2) => (1, 25),
            ("health", _) => (1, 22),
            ("mana", _) => (1, 18),
            ("defense", _) => (1, 14),
            ("perf", _) => (1, 22),
            ("quiver", _) => (1, 23),
            ("spring", _) => (1, 11),
            ("splits", 0) => (4, 21),
            ("splits", 1) => (10, 21),
            ("splits", _) => (6, 21),
            ("alert", _) => (1, 33),
            ("warp" | "gyrocd", _) => (1, 9),
            ("score", 0) => (3, 18),
            ("room", 0) => (1, 18),
            ("puzzles", 0) => (6, 18),
            ("blessings", 0 | 1) => (3, 16),
            ("saves", 0 | 1) => (3, 13),
            ("ticks", 0) => (1, 17),
            ("ticks", 1) => (7, 20),
            _ => (0, 0),
        };
        (0..rows).map(|_| line(chars)).collect()
    }

    /// Clear of the middle third of the bottom 72 units.
    fn clear_of_hud([screen_w, screen_h]: [f32; 2], [x, y, w, h]: [f32; 4]) -> bool {
        y + h <= screen_h - 72.0 || x + w <= screen_w / 3.0 || x >= screen_w * 2.0 / 3.0
    }

    #[test]
    fn a_full_team_box_leaves_the_crosshair_and_hotbar_clear() {
        let longest = format!("{} Berserk XXXVIII", "x".repeat(16));
        let mut content = vec![Vec::new(); COUNT];
        content[index("team").unwrap()] = vec![vec![(longest, WHITE)]; 5];
        for screen in [[427.0, 240.0], [480.0, 270.0], [537.0, 240.0], [640.0, 360.0]] {
            let mut ui = Ui::default();
            ui.toggle("team").unwrap();
            ui.render(&mut Fake(screen), &content, None);
            let rect @ [x, _, w, _] = ui.rects[index("team").unwrap()].unwrap();
            assert!(x + w <= screen[0] / 2.0 - 12.0, "{screen:?} {rect:?}");
            assert!(clear_of_hud(screen, rect), "{screen:?} {rect:?}");
        }
    }

    #[test]
    fn a_saved_team_box_moves_only_from_the_old_default() {
        let team = index("team").unwrap();
        let fresh = Ui::default().widgets[team];
        let mut ui = Ui::default();
        ui.load("team true 0.5 0.72 2 - c\n");
        assert_eq!(ui.widgets[team], Widget { enabled: true, scale: 2.0, ..fresh });
        let mut back = Ui::default();
        back.load(&ui.serialize());
        assert_eq!(back.widgets, ui.widgets);
        for moved in ["team true 0.5 0.7 1 - c", "team true 0.5 0.72 1 - l", "team true 0.5 0.72 1 area c"] {
            ui.load(moved);
            assert_eq!(ui.widgets[team].x, 0.5, "{moved}");
        }
    }

    #[test]
    fn default_boxes_do_not_overlap() {
        let map = map::View { title: "Room".into(), ..Default::default() };
        for screen in [[240.0, 135.0], [320.0, 180.0], [427.0, 240.0], [480.0, 270.0], [537.0, 240.0], [640.0, 360.0]] {
            // Place 3 is the editor with nothing live: every box as its sample.
            for place in 0..=KUUDRA {
                let mut ui = Ui::default();
                ui.editing = place == 3;
                let content: Vec<Vec<Line>> =
                    names().map(|n| if place == 3 { Vec::new() } else { full(place, n) }).collect();
                ui.render(&mut Fake(screen), &content, (place == 0).then_some(&map));
                let shown: Vec<(&str, [f32; 4])> = names().zip(ui.rects).filter_map(|(n, r)| Some((n, r?))).collect();
                assert!(shown.len() > 8);
                // Short screens have no room for both the bar and the boxes;
                // there the bar moves out of the way instead.
                if ui.editing && screen[0] >= 427.0 {
                    let width = crate::menu::ONE_ROW;
                    let left = ((screen[0] - width) / 2.0).floor();
                    let top = screen[1] - crate::menu::bar_height(screen[0]) - 2.0;
                    for (n, [x, y, w, h]) in &shown {
                        let clear = x + w <= left || *x >= left + width || y + h <= top;
                        assert!(clear, "{screen:?}: {n} is under the editor bar");
                    }
                }
                // The action bar, hearts and hotbar stay uncovered.
                if screen[0] >= 427.0 {
                    // Long fight and Kuudra columns still reach down into it.
                    for (n, rect) in shown.iter().filter(|(n, _)| !["splits", "spring", "warp", "gyrocd", "ticks", "fresh"].contains(n)) {
                        assert!(clear_of_hud(screen, *rect), "{screen:?} place {place}: {n} is on the hotbar");
                    }
                }
                for (i, (a, [x, y, w, h])) in shown.iter().enumerate() {
                    for (b, [x2, y2, w2, h2]) in &shown[i + 1..] {
                        let apart = x + w <= *x2 || x2 + w2 <= *x || y + h <= *y2 || y2 + h2 <= *y;
                        assert!(apart, "{screen:?} place {place}: {a} covers {b}");
                    }
                }
            }
        }
    }

    #[test]
    fn untouched_old_positions_move_and_moved_boxes_stay() {
        let mut ui = Ui::default();
        ui.load("warp true 0.01 0.6 2\ngyrocd true 0.45 0.57 1\nmap true 0.8 0.14 1\n");
        let at = |name| ui.widgets[index(name).unwrap()];
        let fresh = Ui::default().widgets[index("warp").unwrap()];
        // Its own column mate moved away, so it docks under the next one up.
        assert_eq!(at("warp"), Widget { scale: 2.0, dock: index("spring").ok(), ..fresh });
        assert_eq!((at("gyrocd").x, at("gyrocd").y), (0.45, 0.57));
        assert_eq!(at("map"), Ui::default().widgets[index("map").unwrap()]);
    }

    #[test]
    fn a_held_box_is_drawn_over_the_others() {
        #[derive(Default)]
        struct Texts(Vec<String>);
        impl DrawContext for Texts {
            fn size(&self) -> [f32; 2] {
                SCREEN
            }
            fn fill(&mut self, _: [f32; 4], _: u32) {}
            fn text_scaled(&mut self, text: &str, _: [f32; 2], _: f32, _: u32, _: bool) {
                self.0.push(text.into());
            }
            fn text_width(&self, text: &str) -> f32 {
                text.len() as f32 * 6.0
            }
            fn with_scissor(&mut self, _: [f32; 4], _: &mut dyn FnMut(&mut dyn DrawContext)) -> Result<(), mod_api::GuiClipRefusal> {
                Ok(())
            }
        }
        let mut ui = Ui::default();
        ui.start_editing();
        let mut content = vec![Vec::new(); COUNT];
        for (i, name) in names().enumerate() {
            content[i] = vec![vec![(name.to_string(), WHITE)]];
        }
        let drawn = |ui: &mut Ui| {
            let mut texts = Texts::default();
            ui.render(&mut texts, &content, None);
            texts.0
        };
        let normal = drawn(&mut ui);
        // Hold a box that has one docked under it.
        let head = (0..COUNT).find(|&i| ui.rects[i].is_some() && ui.child(i).is_some()).unwrap();
        let [x, y, ..] = ui.rects[head].unwrap();
        ui.press([x + 1.0, y + 1.0]);
        let held = ui.selected.unwrap();
        let column: Vec<&str> = names().enumerate().filter(|&(i, _)| ui.under(i, held) && ui.rects[i].is_some()).map(|(_, n)| n).collect();
        let now = drawn(&mut ui);
        assert_eq!(now.len(), normal.len());
        assert!(now[now.len() - column.len()..].iter().all(|t| column.contains(&t.as_str())), "{column:?} {now:?}");
        ui.release();
        assert_eq!(drawn(&mut ui), normal);
    }

    #[test]
    fn a_drag_stops_at_the_drawn_edge() {
        let mut ui = Ui::default();
        ui.screen = [400.0, 200.0];
        ui.rects[0] = Some([10.0, 10.0, 100.0, 20.0]);
        ui.start_editing();
        assert!(ui.press([12.0, 12.0]) && ui.dragging());
        ui.drag([900.0, 900.0]);
        assert_eq!((ui.widgets[0].x, ui.widgets[0].y), (0.75, 0.9));
        ui.drag([-8.0, -6.0]);
        assert!((ui.widgets[0].x - 0.73).abs() < 1e-5 && (ui.widgets[0].y - 0.87).abs() < 1e-5);
        ui.release();
        assert!(!ui.dragging());
    }

    const SCREEN: [f32; 2] = [427.0, 240.0];

    fn at(name: &str) -> usize {
        index(name).unwrap()
    }

    fn content(boxes: &[(&str, usize)]) -> Vec<Vec<Line>> {
        let mut out = vec![Vec::new(); COUNT];
        for &(name, rows) in boxes {
            out[at(name)] = vec![vec![("abcdef".to_string(), WHITE)]; rows];
        }
        out
    }

    fn draw(ui: &mut Ui, boxes: &[(&str, usize)]) {
        ui.render(&mut Fake(SCREEN), &content(boxes), None);
    }

    fn rect(ui: &Ui, name: &str) -> [f32; 4] {
        ui.rects[at(name)].unwrap()
    }

    fn bottom(ui: &Ui, name: &str) -> f32 {
        let [_, y, _, h] = rect(ui, name);
        y + h
    }

    /// Presses the middle of a box and takes its top left corner to `to`.
    fn drag_to(ui: &mut Ui, name: &str, to: [f32; 2]) {
        let [x, y, w, h] = rect(ui, name);
        assert!(ui.press([x + w / 2.0, y + h / 2.0]));
        assert!(ui.drag([to[0] - x, to[1] - y]));
    }

    #[test]
    fn a_column_skips_empty_boxes_and_grows_downwards() {
        let mut ui = Ui::default();
        draw(&mut ui, &[("health", 1), ("defense", 1), ("splits", 2)]);
        assert!(ui.rects[at("mana")].is_none());
        // One panel: touching, the same width and left edge.
        assert_eq!(rect(&ui, "defense")[1], bottom(&ui, "health"));
        assert_eq!(rect(&ui, "splits")[1], bottom(&ui, "defense"));
        assert_eq!(rect(&ui, "splits")[2], rect(&ui, "health")[2]);
        let before = rect(&ui, "splits")[1];
        draw(&mut ui, &[("health", 1), ("mana", 1), ("defense", 3), ("splits", 2)]);
        assert_eq!(rect(&ui, "splits")[1], before + 30.0);
        // A column too tall for the screen moves up.
        draw(&mut ui, &[("health", 1), ("splits", 18)]);
        assert!((bottom(&ui, "splits") - SCREEN[1]).abs() < 0.01);
        assert_eq!(rect(&ui, "splits")[1], bottom(&ui, "health"));
        // Another size is another panel with its own width.
        ui.widgets[at("mana")].scale = 2.0;
        draw(&mut ui, &[("health", 1), ("mana", 1), ("defense", 1)]);
        assert_eq!(rect(&ui, "mana")[2], 2.0 * rect(&ui, "health")[2]);
        assert_eq!(rect(&ui, "mana")[1], bottom(&ui, "health"));
        // A hidden first box leaves the column where it was.
        let top = rect(&ui, "health")[1];
        ui.widgets[at("health")].enabled = false;
        draw(&mut ui, &[("mana", 1)]);
        assert_eq!(rect(&ui, "mana")[1], top);
    }

    #[test]
    fn saved_cycles_and_forks_are_untangled() {
        let mut ui = Ui::default();
        ui.load("health true 0.1 0.1 1 mana l\nmana true 0.1 0.1 1 health l\nzone true 0.1 0.1 1 zone l\n");
        assert!(ui.widgets[at("health")].dock.is_none() || ui.widgets[at("mana")].dock.is_none());
        assert_eq!(ui.widgets[at("zone")].dock, None);
        // Two boxes under one go on top of each other.
        ui.load("lobby true 0.1 0.1 1 area l\n");
        let under: Vec<usize> = (0..COUNT).filter(|&i| ui.widgets[i].dock == Some(at("area"))).collect();
        assert_eq!(under.len(), 1);
        draw(&mut ui, &[("area", 1), ("zone", 1), ("lobby", 1), ("floor", 1)]);
    }

    #[test]
    fn old_saves_dock_only_what_was_never_moved() {
        let mut ui = Ui::default();
        // Area moved away, the rest where 0.9.4 put them.
        ui.load("area true 0.7 0.6 1\nzone true 0.01 0.145 1\nfloor true 0.01 0.21 1\nalert true 0.43 0.07 1\n");
        let w = |name| ui.widgets[at(name)];
        assert_eq!((w("area").x, w("area").y, w("area").dock, w("area").anchor), (0.7, 0.6, None, Anchor::Left));
        assert_eq!(w("zone").dock, Some(at("perf")));
        assert_eq!(w("floor").dock, Some(at("zone")));
        assert_eq!((w("alert").anchor, w("alert").scale, w("alert").x), (Anchor::Center, 1.2, 0.5));
        let mut other = Ui::default();
        other.style = Style { accent: 4, backdrop: 0, size: 2, bars: true };
        other.widgets = ui.widgets;
        let mut back = Ui::default();
        back.load(&other.serialize());
        assert_eq!((back.widgets, back.style), (other.widgets, other.style));
        // Nonsense keeps what was there.
        back.load("style\t99\tx\t1\ttrue\n");
        assert_eq!(back.style, Style { accent: 4, backdrop: 0, size: 1, bars: true });
    }

    #[test]
    fn dragging_docks_undocks_and_takes_the_column_along() {
        let mut ui = Ui::default();
        ui.start_editing();
        let boxes = [("health", 1), ("mana", 1), ("defense", 1), ("saves", 1)];
        draw(&mut ui, &boxes);
        // A shaky tap changes nothing.
        let [x, y, ..] = rect(&ui, "mana");
        ui.press([x + 1.0, y + 1.0]);
        ui.drag([1.0, 0.0]);
        ui.release();
        assert_eq!(ui.widgets[at("mana")].dock, Some(at("health")));
        assert!(!ui.can_undo() && !ui.dirty);
        // Far away: it leaves, and what hung under it comes along.
        drag_to(&mut ui, "mana", [150.0, 180.0]);
        ui.release();
        draw(&mut ui, &boxes);
        assert_eq!(ui.widgets[at("mana")].dock, None);
        assert_eq!(rect(&ui, "defense")[1], bottom(&ui, "mana"));
        assert!(ui.dirty);
        // Close under the end of another column: highlighted, then docked.
        let [sx, sy, _, sh] = rect(&ui, "fresh");
        drag_to(&mut ui, "mana", [sx + 3.0, sy + sh + 6.0]);
        assert_eq!(ui.drag.as_ref().unwrap().target, Some(at("fresh")));
        ui.release();
        draw(&mut ui, &boxes);
        assert_eq!(ui.widgets[at("mana")].dock, Some(at("fresh")));
        assert_eq!(rect(&ui, "mana")[1], bottom(&ui, "fresh"));
        // Undo takes back exactly that drag.
        ui.undo();
        assert_eq!(ui.widgets[at("mana")].dock, None);
        assert!(!ui.can_undo());
    }

    #[test]
    fn edges_snap_and_the_anchor_follows_the_third() {
        let mut ui = Ui::default();
        ui.start_editing();
        // Alone, so only the screen's own lines can catch it.
        for (i, w) in ui.widgets.iter_mut().enumerate() {
            w.enabled = i == at("saves");
        }
        draw(&mut ui, &[("saves", 1)]);
        let [_, _, w, h] = rect(&ui, "saves");
        // Near the screen's centre line.
        drag_to(&mut ui, "saves", [213.5 - w / 2.0 + 3.0, 100.0]);
        assert_eq!(ui.drag.as_ref().unwrap().guides[0], Some(213.5));
        ui.release();
        draw(&mut ui, &[("saves", 1)]);
        assert_eq!(ui.widgets[at("saves")].anchor, Anchor::Center);
        assert!((ui.widgets[at("saves")].x - 0.5).abs() < 1e-5);
        // A centred box grows both ways, a right one to the left.
        for (x, anchor) in [(213.5 - w / 2.0, Anchor::Center), (427.0 - w, Anchor::Right), (30.0, Anchor::Left)] {
            drag_to(&mut ui, "saves", [x, 150.0]);
            ui.release();
            draw(&mut ui, &[("saves", 1)]);
            assert_eq!(ui.widgets[at("saves")].anchor, anchor);
            let [x1, _, w1, _] = rect(&ui, "saves");
            let mut wider = content(&[]);
            wider[at("saves")] = vec![vec![("abcdefghijkl".to_string(), WHITE)]];
            ui.render(&mut Fake(SCREEN), &wider, None);
            let [x2, _, w2, _] = rect(&ui, "saves");
            assert!(w2 > w1);
            let kept = anchor.shift();
            assert!((x1 + w1 * kept - (x2 + w2 * kept)).abs() < 0.01, "{anchor:?}");
            draw(&mut ui, &[("saves", 1)]);
        }
        // The bottom edge of the screen.
        drag_to(&mut ui, "saves", [30.0, SCREEN[1] - h - 3.0]);
        ui.release();
        assert!((ui.widgets[at("saves")].y * SCREEN[1] + h - SCREEN[1]).abs() < 0.01);
    }

    #[test]
    fn undo_takes_back_a_nudge_hide_and_reset() {
        let mut ui = Ui::default();
        ui.start_editing();
        draw(&mut ui, &[]);
        ui.selected = Some(at("mana"));
        let start = ui.widgets;
        ui.nudge(4.0, 0.0, 0.0);
        assert_eq!(ui.widgets[at("mana")].dock, None);
        ui.undo();
        assert_eq!(ui.widgets, start);
        ui.hide_selected();
        ui.undo();
        assert_eq!(ui.widgets, start);
        ui.selected = Some(at("mana"));
        ui.nudge(0.0, 0.0, 0.1);
        let grown = ui.widgets;
        ui.reset();
        ui.undo();
        assert_eq!(ui.widgets, grown);
    }

    #[test]
    fn text_is_measured_only_when_it_changes() {
        struct Count(std::cell::Cell<u32>);
        impl DrawContext for Count {
            fn size(&self) -> [f32; 2] {
                SCREEN
            }
            fn fill(&mut self, _: [f32; 4], _: u32) {}
            fn text_scaled(&mut self, _: &str, _: [f32; 2], _: f32, _: u32, _: bool) {}
            fn text_width(&self, text: &str) -> f32 {
                self.0.set(self.0.get() + 1);
                text.len() as f32 * 6.0
            }
            fn with_scissor(&mut self, _: [f32; 4], _: &mut dyn FnMut(&mut dyn DrawContext)) -> Result<(), mod_api::GuiClipRefusal> {
                Ok(())
            }
        }
        let mut ui = Ui::default();
        let mut draw = Count(Default::default());
        let boxes = content(&[("health", 1), ("alert", 1)]);
        ui.render(&mut draw, &boxes, None);
        let first = draw.0.get();
        assert!(first > 0);
        ui.fade = [0.5; 3];
        ui.render(&mut draw, &boxes, None);
        assert_eq!(draw.0.get(), first);
    }

    #[test]
    fn long_alerts_wrap_at_words() {
        let lines = vec![vec![("one two three four".to_string(), WHITE)], vec![("abcdefghijkl".to_string(), WHITE)]];
        let rows = measure(&Fake(SCREEN), &lines, 60.0);
        let text: Vec<(&str, usize)> = rows.iter().map(|r| (r.pieces[0].0.as_str(), r.source)).collect();
        assert_eq!(text, [("one two", 0), ("three four", 0), ("abcdefghij", 1), ("kl", 1)]);
    }

    #[test]
    fn a_dragged_box_uses_its_own_width() {
        let mut ui = Ui::default();
        ui.start_editing();
        // Only these two, so that nothing else can catch the box.
        for (i, w) in ui.widgets.iter_mut().enumerate() {
            w.enabled = i == at("health") || i == at("splits");
        }
        let mut boxes = content(&[("splits", 1)]);
        boxes[at("health")] = vec![vec![("Health 1,000/1,000".to_string(), WHITE)]];
        ui.render(&mut Fake(SCREEN), &boxes, None);
        let column = rect(&ui, "splits")[2];
        drag_to(&mut ui, "splits", [500.0, 150.0]);
        ui.release();
        ui.render(&mut Fake(SCREEN), &boxes, None);
        let [x, _, w, _] = rect(&ui, "splits");
        assert!(w < column);
        assert!((x + w - SCREEN[0]).abs() < 0.01, "{x} {w}");
    }

    #[test]
    fn moving_up_or_down_keeps_the_side_a_box_grows_from() {
        let mut ui = Ui::default();
        ui.toggle("team").unwrap();
        ui.start_editing();
        draw(&mut ui, &[]);
        // As wide as a real line.
        assert!(rect(&ui, "team")[2] > 140.0);
        // Even with a short text, as a small team would show.
        draw(&mut ui, &[("team", 1)]);
        ui.selected = Some(at("team"));
        ui.nudge(0.0, 4.0, 0.0);
        assert_eq!(ui.widgets[at("team")].anchor, Anchor::Right);
        draw(&mut ui, &[("team", 1)]);
        let [x, y, ..] = rect(&ui, "team");
        drag_to(&mut ui, "team", [x + 1.0, y + 30.0]);
        ui.release();
        assert_eq!(ui.widgets[at("team")].anchor, Anchor::Right);
        // Sideways it takes the side of where it now is.
        draw(&mut ui, &[("team", 1)]);
        let [_, y, ..] = rect(&ui, "team");
        drag_to(&mut ui, "team", [10.0, y]);
        ui.release();
        assert_eq!(ui.widgets[at("team")].anchor, Anchor::Left);
        // A docked box moved down keeps its column's side.
        draw(&mut ui, &[("score", 1), ("room", 1)]);
        let [x, _, w, _] = rect(&ui, "room");
        ui.selected = Some(at("room"));
        ui.nudge(0.0, 4.0, 0.0);
        assert_eq!(ui.widgets[at("room")].anchor, Anchor::Right);
        assert!((ui.widgets[at("room")].x * SCREEN[0] - (x + w)).abs() < 0.01);
    }

    #[test]
    fn smaller_and_bigger_again_is_the_same_size() {
        let mut ui = Ui::default();
        ui.selected = Some(at("mana"));
        for grow in [-0.1; 5].into_iter().chain([0.1; 5]) {
            ui.nudge(0.0, 0.0, grow);
        }
        assert_eq!(ui.widgets[at("mana")].scale, 1.0);
    }

    #[test]
    fn a_press_that_changes_nothing_keeps_the_undo_step() {
        let mut ui = Ui::default();
        ui.start_editing();
        let boxes = [("saves", 1)];
        draw(&mut ui, &boxes);
        let start = ui.widgets;
        drag_to(&mut ui, "saves", [500.0, 500.0]);
        ui.release();
        draw(&mut ui, &boxes);
        ui.dirty = false;
        let moved = ui.widgets;
        // Into the corner it is already in, by arrow and by finger.
        ui.nudge(4.0, 0.0, 0.0);
        ui.nudge(0.0, 4.0, 0.0);
        let [x, y, ..] = rect(&ui, "saves");
        drag_to(&mut ui, "saves", [x + 9.0, y + 9.0]);
        ui.release();
        assert_eq!(ui.widgets, moved);
        assert!(!ui.dirty);
        ui.undo();
        assert_eq!(ui.widgets, start);
        // The biggest size cannot grow.
        ui.selected = Some(at("saves"));
        ui.nudge(0.0, 0.0, 9.0);
        let biggest = ui.widgets;
        ui.nudge(0.0, 0.0, 0.1);
        assert_eq!(ui.widgets, biggest);
        ui.undo();
        assert_eq!(ui.widgets, start);
        // Nor does a reset of the default layout.
        ui.reset();
        assert!(!ui.can_undo());
    }

    #[test]
    fn a_box_dragged_back_to_its_column_is_unchanged() {
        let mut ui = Ui::default();
        ui.start_editing();
        let boxes = [("health", 1), ("mana", 1)];
        draw(&mut ui, &boxes);
        let start = ui.widgets;
        let [x, y, ..] = rect(&ui, "mana");
        drag_to(&mut ui, "mana", [x, y + 3.0]);
        ui.release();
        assert_eq!(ui.widgets, start);
        assert!(!ui.can_undo() && !ui.dirty);
    }

    #[test]
    fn next_after_hide_goes_on_from_the_hidden_box() {
        let mut ui = Ui::default();
        ui.start_editing();
        ui.selected = Some(at("mana"));
        ui.hide_selected();
        ui.select_next();
        assert_eq!(ui.selected, Some(at("defense")));
    }

    #[test]
    fn a_longer_style_line_keeps_the_bars() {
        let mut ui = Ui::default();
        ui.load("style\t1\t2\t0\ttrue\tmore\n");
        assert_eq!(ui.style, Style { accent: 1, backdrop: 2, size: 0, bars: true });
    }
}
