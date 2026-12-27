//! Widget settings, HUD drawing and moving boxes.
use crate::map;
use mod_api::text::TextStyle;
use mod_api::{DrawContext, Text};

pub const ACCENT: u32 = 0xFF3296DC;
pub const WHITE: u32 = 0xFFFFFFFF;
pub const GRAY: u32 = 0xFFAAAAAA;

/// Name, on by default, default position as screen fractions, edit-mode sample.
/// Positions keep clear of the chat's first lines and common touch buttons.
const WIDGETS: [(&str, bool, f32, f32, &str); 29] = [
    ("area", true, 0.01, 0.16, "Area: Hub"),
    ("zone", true, 0.01, 0.23, "Zone: Village"),
    ("floor", true, 0.01, 0.30, "Floor: F7"),
    ("slayer", true, 0.01, 0.37, "Revenant Horror IV"),
    ("lobby", false, 0.01, 0.44, "Lobby: m12AB"),
    ("health", true, 0.20, 0.16, "Health 1,000/1,000"),
    ("mana", true, 0.20, 0.23, "Mana 500/500"),
    ("defense", true, 0.20, 0.30, "Defense 300"),
    ("perf", true, 0.20, 0.01, "FPS 60  Ping 80ms"),
    ("quiver", true, 0.20, 0.37, "Flint Arrow x640"),
    ("spring", true, 0.45, 0.62, "Spring 13.5"),
    ("splits", true, 0.01, 0.52, "Splits"),
    ("alert", true, 0.40, 0.28, "Alert text"),
    ("warp", true, 0.01, 0.60, "Warp: 30s"),
    ("gyrocd", true, 0.45, 0.56, "Gyro: 30s"),
    ("score", true, 0.40, 0.09, "Score 300"),
    ("room", true, 0.40, 0.56, "Room 2/4"),
    ("puzzles", true, 0.60, 0.09, "Puzzles (2)"),
    ("blessings", true, 0.20, 0.44, "Power 19"),
    ("team", false, 0.40, 0.76, "Team"),
    ("saves", true, 0.20, 0.62, "Bonzo 180s"),
    ("ticks", true, 0.40, 0.40, "Goldor 2.5s"),
    ("map", true, 0.80, 0.14, "Map"),
    ("breaker", false, 0.45, 0.70, "17/20⸕"),
    ("chests", false, 0.60, 0.44, "Chests: 12"),
    ("kuudra", true, 0.40, 0.09, "Kuudra 99.97K/100k"),
    ("build", true, 0.72, 0.09, "Build: 50%"),
    ("fresh", true, 0.72, 0.26, "Player 9.0s"),
    ("ktracker", false, 0.62, 0.46, "Kuudra tracker"),
];
pub const COUNT: usize = WIDGETS.len();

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
    /// Position as a fraction of the screen, so it survives GUI scale changes.
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

#[derive(Debug)]
pub struct Ui {
    pub widgets: [Widget; COUNT],
    pub editing: bool,
    /// Set when the settings need saving.
    pub dirty: bool,
    /// Last drawn rectangles, `[x, y, width, height]`, for touch hit tests.
    rects: [Option<[f32; 4]>; COUNT],
    screen: [f32; 2],
    drag: Option<usize>,
    /// Box picked for moving with chat buttons.
    selected: Option<usize>,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            widgets: WIDGETS.map(|(_, enabled, x, y, _)| Widget { enabled, x, y, scale: 1.0 }),
            editing: false,
            dirty: false,
            rects: [None; COUNT],
            screen: [1.0, 1.0],
            drag: None,
            selected: None,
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

    pub fn reset(&mut self) {
        self.widgets = Ui::default().widgets;
        self.selected = None;
        self.drag = None;
        self.dirty = true;
    }

    pub fn start_editing(&mut self) {
        self.editing = true;
        self.selected = None;
        self.drag = None;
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

    /// Moves the picked box by GUI pixels and changes its size.
    pub fn nudge(&mut self, dx: f32, dy: f32, grow: f32) {
        let Some(i) = self.selected else { return };
        let [screen_w, screen_h] = self.screen;
        // Start from where the box is drawn, in case it was pushed on screen.
        if let Some([x, y, ..]) = self.rects[i] {
            if dx != 0.0 || dy != 0.0 {
                self.widgets[i].x = x / screen_w;
                self.widgets[i].y = y / screen_h;
            }
        }
        let w = &mut self.widgets[i];
        w.x = (w.x + dx / screen_w).clamp(0.0, 1.0);
        w.y = (w.y + dy / screen_h).clamp(0.0, 1.0);
        w.scale = (w.scale + grow).clamp(0.5, 3.0);
        self.dirty = true;
    }

    /// Switches off the picked box.
    /// Picks the next enabled box, for controls that cannot point at one.
    pub fn select_next(&mut self) {
        let from = self.selected.map_or(0, |i| i + 1);
        self.selected = (0..COUNT).map(|k| (from + k) % COUNT).find(|&i| self.widgets[i].enabled);
    }

    pub fn hide_selected(&mut self) {
        if let Some(i) = self.selected.take() {
            self.widgets[i].enabled = false;
            self.rects[i] = None;
            self.dirty = true;
        }
    }

    /// One line per widget: `name enabled x y scale`.
    pub fn serialize(&self) -> String {
        names()
            .zip(&self.widgets)
            .map(|(n, w)| format!("{n} {} {} {} {}\n", w.enabled, w.x, w.y, w.scale))
            .collect()
    }

    /// Bad or unknown lines are skipped, keeping their defaults.
    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let [name, enabled, x, y, scale] = words[..] else { continue };
            let (Ok(i), Ok(enabled), Ok(x), Ok(y), Ok(scale)) = (
                index(name),
                enabled.parse(),
                x.parse::<f32>(),
                y.parse::<f32>(),
                scale.parse::<f32>(),
            ) else {
                continue;
            };
            if x.is_finite() && y.is_finite() && scale.is_finite() {
                self.widgets[i] = Widget {
                    enabled,
                    x: x.clamp(0.0, 1.0),
                    y: y.clamp(0.0, 1.0),
                    scale: scale.clamp(0.5, 3.0),
                };
            }
        }
    }

    /// `content` holds each widget's lines, in `names()` order; none hides it.
    pub fn render(&mut self, draw: &mut dyn DrawContext, content: &[Vec<Line>], map: Option<&map::View>) {
        self.screen = draw.size();
        for (i, (.., sample)) in WIDGETS.iter().enumerate() {
            let w = self.widgets[i];
            if WIDGETS[i].0 == "map" && w.enabled && (map.is_some() || self.editing) {
                self.render_map(draw, i, map);
                continue;
            }
            let live = content.get(i).map_or(&[][..], Vec::as_slice);
            // Placeholder so that every enabled box can be dragged while editing.
            let placeholder;
            let lines = if !w.enabled {
                &[][..]
            } else if live.is_empty() && self.editing {
                placeholder = [vec![(sample.to_string(), GRAY)]];
                &placeholder[..]
            } else {
                live
            };
            if lines.is_empty() {
                self.rects[i] = None;
                continue;
            }
            let s = w.scale;
            let widths: Vec<f32> = lines
                .iter()
                .map(|l| l.iter().map(|(t, _)| draw.text_width(t)).sum())
                .collect();
            let width = (widths.iter().fold(0.0f32, |a, b| a.max(*b)) + 9.0) * s;
            let height = (lines.len() as f32 * 10.0 + 4.0) * s;
            // Keep the whole box on screen, whatever its size.
            let x = (w.x * self.screen[0]).min(self.screen[0] - width).max(0.0);
            let y = (w.y * self.screen[1]).min(self.screen[1] - height).max(0.0);
            self.rects[i] = Some([x, y, width, height]);
            let background = if self.selected == Some(i) {
                0xD0806020
            } else if self.editing {
                0xD0204060
            } else {
                0x90101018
            };
            draw.fill([x, y, width, height], background);
            draw.fill([x, y, 2.0 * s, height], ACCENT);
            for (row, line) in lines.iter().enumerate() {
                let mut left = x + 5.0 * s;
                let top = y + (3.0 + 10.0 * row as f32) * s;
                for (text, color) in line {
                    draw.text_scaled(text, [left, top], s, *color, true);
                    left += draw.text_width(text) * s;
                }
            }
        }
    }

    fn render_map(&mut self, draw: &mut dyn DrawContext, i: usize, map: Option<&map::View>) {
        let w = self.widgets[i];
        let s = w.scale;
        let [width, height] = map::SIZE.map(|v| v * s);
        let x = (w.x * self.screen[0]).min(self.screen[0] - width).max(0.0);
        let y = (w.y * self.screen[1]).min(self.screen[1] - height).max(0.0);
        self.rects[i] = Some([x, y, width, height]);
        let background = match (self.selected == Some(i), self.editing) {
            (true, _) => 0xD0806020,
            (_, true) => 0xD0204060,
            _ => 0x90101018,
        };
        draw.fill([x, y, width, height], background);
        for &([fx, fy, fw, fh], color) in map.iter().flat_map(|m| &m.fills) {
            draw.fill([x + fx * s, y + fy * s, fw * s, fh * s], color);
        }
        let title = map.map_or("Map", |m| m.title.as_str());
        // Long room names shrink to fit.
        let fit = (0.9 * s).min((width - 4.0 * s) / draw.text_width(title).max(1.0));
        draw.text_scaled(title, [x + 2.0 * s, y + height - 9.0 * s], fit, WHITE, true);
    }

    /// True if the press landed on a box and should not reach the screen.
    pub fn press(&mut self, mouse: [f32; 2]) -> bool {
        self.drag = None;
        if !self.editing {
            return false;
        }
        // Last drawn is on top.
        self.drag = self.rects.iter().rposition(|r| {
            r.is_some_and(|[x, y, w, h]| {
                mouse[0] >= x && mouse[0] <= x + w && mouse[1] >= y && mouse[1] <= y + h
            })
        });
        if let Some(i) = self.drag {
            self.selected = Some(i);
            // Start from where the box really is, in case it was pushed on screen.
            let [x, y, ..] = self.rects[i].unwrap_or_default();
            self.widgets[i].x = x / self.screen[0];
            self.widgets[i].y = y / self.screen[1];
        }
        self.drag.is_some()
    }

    pub fn drag(&mut self, delta: [f32; 2]) -> bool {
        let Some(i) = self.drag else { return false };
        let w = &mut self.widgets[i];
        w.x = (w.x + delta[0] / self.screen[0]).clamp(0.0, 1.0);
        w.y = (w.y + delta[1] / self.screen[1]).clamp(0.0, 1.0);
        true
    }

    pub fn release(&mut self) -> bool {
        let held = self.drag.take().is_some();
        self.dirty |= held;
        held
    }
}

#[cfg(test)]
mod tests {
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
}
