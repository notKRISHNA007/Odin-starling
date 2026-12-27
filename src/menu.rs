//! The touch menu, drawn on the mod's own screen. Layout and hit tests are
//! plain data, so they are tested without the game.
use crate::ui::{ACCENT, GRAY, WHITE, contains};
use mod_api::DrawContext;

pub const MOD_ID: &str = "odin_port";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Hud,
    Dungeon,
    World,
    Solve,
    Waypoints,
    Times,
    More,
}

const TABS: [(Tab, &str); 7] = [
    (Tab::Hud, "HUD"),
    (Tab::Dungeon, "Dungeon"),
    (Tab::World, "World"),
    (Tab::Solve, "Solve"),
    (Tab::Waypoints, "Points"),
    (Tab::Times, "Times"),
    (Tab::More, "More"),
];

/// Widget name and menu label.
pub const HUD: [(&str, &str); 15] = [
    ("area", "Area"),
    ("zone", "Zone"),
    ("floor", "Floor"),
    ("slayer", "Slayer"),
    ("lobby", "Lobby"),
    ("health", "Health"),
    ("mana", "Mana"),
    ("defense", "Defense"),
    ("perf", "FPS/TPS/ping"),
    ("quiver", "Quiver"),
    ("spring", "Spring boots"),
    ("splits", "Splits"),
    ("alert", "Alerts"),
    ("warp", "Warp cooldown"),
    ("gyrocd", "Gyro cooldown"),
];

pub const DUNGEON: [(&str, &str); 10] = [
    ("score", "Score"),
    ("room", "Room secrets"),
    ("puzzles", "Puzzles"),
    ("blessings", "Blessings"),
    ("team", "Team"),
    ("saves", "Mask timers"),
    ("ticks", "Boss timers"),
    ("map", "Dungeon map"),
    ("breaker", "Breaker charges"),
    ("chests", "Chests"),
];

/// World flag name and menu label.
pub const WORLD: [(&str, &str); 10] = [
    ("mobs", "Starred mobs"),
    ("doors", "Doors and keys"),
    ("all-doors", "All doors"),
    ("secrets", "Secret clicks"),
    ("ether", "Etherwarp"),
    ("party", "Party points"),
    ("terracotta", "Terracotta"),
    ("mimic", "Mimic alert"),
    ("mimic-party", "Mimic party msg"),
    ("spring-box", "Spring boots box"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Tab(Tab),
    Widget(&'static str),
    World(&'static str),
    Solver(&'static str),
    Extra(&'static str),
    NextRange,
    NextBox,
    Paul,
    LowRisk,
    SaveSpot,
    Remove(usize),
    Page(i32),
    EditHud,
    Close,
    Nudge(f32, f32),
    Scale(f32),
    Hide,
    Reset,
    Done,
    /// The terminal simulator: open it, start a type, tap a slot, go back.
    Sim,
    SimStart(usize),
    SimSlot(usize),
    SimBack,
}

#[derive(Debug)]
pub struct Button {
    pub rect: [f32; 4],
    pub label: String,
    /// `Some` draws a switch.
    pub on: Option<bool>,
    /// `None` is a plain text row.
    pub action: Option<Action>,
    /// A coloured square instead of the usual button.
    pub fill: Option<u32>,
}

/// One entry of the open tab.
pub struct Row {
    pub label: String,
    pub on: Option<bool>,
    pub action: Option<Action>,
}

#[derive(Default)]
pub struct Menu {
    pub tab: Tab,
    page: usize,
    /// What was last drawn, for hit tests.
    buttons: Vec<Button>,
    panel: [f32; 4],
    pages: usize,
    /// "Reset" must be tapped twice.
    confirm_reset: bool,
    /// So must deleting a waypoint: the row waiting for its second tap.
    confirm_remove: Option<usize>,
    /// The last switch tapped, whose help is shown.
    help: Option<&'static str>,
    /// The editor bar is at the top.
    pub low: bool,
}

/// The smallest text scale before words are cut instead.
const READABLE: f32 = 0.65;
/// The editor buttons: label, action, width.
const KEYS: [(&str, Action, f32); 10] = [
    ("←", Action::Nudge(-4.0, 0.0), 22.0),
    ("↑", Action::Nudge(0.0, -4.0), 22.0),
    ("↓", Action::Nudge(0.0, 4.0), 22.0),
    ("→", Action::Nudge(4.0, 0.0), 22.0),
    ("-", Action::Scale(-0.1), 22.0),
    ("+", Action::Scale(0.1), 22.0),
    ("Hide", Action::Hide, 28.0),
    ("Reset", Action::Reset, 34.0),
    ("Next", Action::NextBox, 28.0),
    ("Done", Action::Done, 30.0),
];
/// All of `KEYS` side by side, with gaps and margins.
pub const ONE_ROW: f32 = 278.0;

/// The editor bar's height: its buttons take two rows on a narrow screen.
pub fn bar_height(screen_w: f32) -> f32 {
    if screen_w >= ONE_ROW { 36.0 } else { 58.0 }
}

/// The menu label of a widget.
pub fn label(widget: &'static str) -> &'static str {
    HUD.iter().chain(&DUNGEON).find(|w| w.0 == widget).map_or(widget, |w| w.1)
}

/// The name of the switch an action flips, as `help` knows it.
pub fn switch_name(action: Action) -> Option<&'static str> {
    match action {
        Action::Widget(name) | Action::World(name) | Action::Solver(name) | Action::Extra(name) => Some(name),
        Action::Paul => Some("paul"),
        Action::LowRisk => Some("low-risk"),
        _ => None,
    }
}

fn text(rect: [f32; 4], label: String) -> Button {
    Button { rect, label, on: None, action: None, fill: None }
}

fn button(rect: [f32; 4], label: impl Into<String>, action: Action) -> Button {
    Button { rect, label: label.into(), on: None, action: Some(action), fill: None }
}

impl Menu {
    pub fn switch(&mut self, tab: Tab) {
        self.tab = tab;
        self.page = 0;
        self.help = None;
        self.cancel();
    }

    /// Forgets a first tap that waits for its second.
    pub fn cancel(&mut self) {
        self.confirm_reset = false;
        self.confirm_remove = None;
    }

    pub fn turn(&mut self, by: i32) {
        let last = self.pages.saturating_sub(1) as i32;
        self.page = (self.page as i32 + by).clamp(0, last) as usize;
    }

    /// Lays out the open tab for a screen of this size.
    pub fn layout(&mut self, [screen_w, screen_h]: [f32; 2], rows: Vec<Row>) {
        let w = (screen_w - 8.0).clamp(120.0, 360.0);
        let columns = if self.tab == Tab::Times {
            1
        } else if w >= 330.0 {
            3
        } else if w >= 220.0 {
            2
        } else {
            1
        };
        // Taller screens get bigger touch targets.
        let roomy = screen_h >= 200.0;
        let (pitch, tab_h, foot_h) = if roomy { (24.0, 20.0, 20.0) } else { (19.0, 18.0, 16.0) };
        // Seven tabs side by side until their names would get too small.
        let per_tab_row = if (w - 8.0) / TABS.len() as f32 - 4.0 >= 42.0 * READABLE { TABS.len() } else { 4 };
        let tab_rows = TABS.len().div_ceil(per_tab_row);
        let head = 20.0 + tab_rows as f32 * (tab_h + 2.0);
        let help_h = if rows.iter().any(|r| r.on.is_some()) { 11.0 } else { 0.0 };
        let chrome = head + foot_h + 6.0 + help_h;
        let fit = (((screen_h - 4.0 - chrome) / pitch).floor() as usize).max(1);
        let per_page = fit * columns;
        self.pages = rows.len().div_ceil(per_page).max(1);
        self.page = self.page.min(self.pages - 1);
        let shown = rows.len().saturating_sub(self.page * per_page).min(per_page);
        let used = if self.pages > 1 { fit } else { shown.div_ceil(columns).max(1) };
        let h = chrome + used as f32 * pitch;
        let [x, y] = [((screen_w - w) / 2.0).floor(), ((screen_h - h) / 2.0).max(0.0).floor()];
        self.panel = [x, y, w, h];
        let mut out = Vec::new();
        let tab_w = (w - 8.0) / per_tab_row as f32;
        for (i, (tab, label)) in TABS.into_iter().enumerate() {
            let rect = [
                x + 4.0 + (i % per_tab_row) as f32 * tab_w,
                y + 18.0 + (i / per_tab_row) as f32 * (tab_h + 2.0),
                tab_w - 2.0,
                tab_h,
            ];
            let mut b = button(rect, label, Action::Tab(tab));
            b.on = (tab == self.tab).then_some(true);
            out.push(b);
        }
        let cell = (w - 8.0) / columns as f32;
        for (i, row) in rows.into_iter().skip(self.page * per_page).take(per_page).enumerate() {
            let rect = [
                x + 4.0 + (i % columns) as f32 * cell,
                y + head + (i / columns) as f32 * pitch,
                cell - 2.0,
                pitch - 2.0,
            ];
            let asked = matches!(row.action, Some(Action::Remove(n)) if self.confirm_remove == Some(n));
            let label = if asked { "Tap again to delete".into() } else { row.label };
            out.push(Button { rect, label, on: row.on, action: row.action, fill: None });
        }
        let bottom = y + h - help_h - foot_h - 4.0;
        out.push(button([x + 4.0, bottom, 56.0, foot_h], "Edit HUD", Action::EditHud));
        out.push(button([x + w - 44.0, bottom, 40.0, foot_h], "Close", Action::Close));
        if self.tab == Tab::Waypoints {
            out.push(button([x + 64.0, bottom, 60.0, foot_h], "Save spot", Action::SaveSpot));
        }
        if self.pages > 1 {
            let right = x + w - 48.0;
            out.push(button([right - 60.0, bottom, 18.0, foot_h], "<", Action::Page(-1)));
            let label = format!("{}/{}", self.page + 1, self.pages);
            out.push(text([right - 40.0, bottom, 20.0, foot_h], label));
            out.push(button([right - 18.0, bottom, 18.0, foot_h], ">", Action::Page(1)));
        }
        if help_h > 0.0 {
            let line = self.help.and_then(crate::help::text).unwrap_or("Tap a switch to see what it does.");
            out.push(text([x + 2.0, y + h - help_h - 1.0, w - 4.0, help_h], line.into()));
        }
        self.buttons = out;
    }

    /// The control bar of the HUD editor. `low` puts it at the top.
    pub fn editor(&mut self, [screen_w, screen_h]: [f32; 2], selected: Option<&str>, low: bool) {
        self.low = low;
        let one_row = screen_w >= ONE_ROW;
        let w = if one_row { ONE_ROW } else { 180.0f32.min(screen_w) };
        let h = bar_height(screen_w);
        let x = ((screen_w - w) / 2.0).floor();
        let y = if low { 2.0 } else { screen_h - h - 2.0 };
        self.panel = [x, y, w, h];
        let title = selected.map_or_else(|| "Tap a box to move it".into(), |n| format!("Moving: {n}"));
        let mut out = vec![text([x, y + 1.0, w, 12.0], title)];
        // Arrows and size on the first row when there are two.
        let rows: &[&[(&str, Action, f32)]] = if one_row { &[&KEYS] } else { &[&KEYS[..6], &KEYS[6..]] };
        for (row, keys) in rows.iter().enumerate() {
            let wide: f32 = keys.iter().map(|k| k.2 + 2.0).sum::<f32>() - 2.0;
            let mut left = x + ((w - wide) / 2.0).floor();
            for &(label, action, width) in *keys {
                let label = if action == Action::Reset && self.confirm_reset { "Sure?" } else { label };
                out.push(button([left, y + 14.0 + row as f32 * 22.0, width, 20.0], label, action));
                left += width + 2.0;
            }
        }
        self.buttons = out;
    }

    /// A layout made elsewhere (the terminal simulator).
    pub fn show(&mut self, panel: [f32; 4], buttons: Vec<Button>) {
        self.panel = panel;
        self.buttons = buttons;
    }

    /// Where the buttons are, for the widgets that receive their clicks.
    pub fn hit_areas(&self) -> Vec<[f32; 4]> {
        self.buttons.iter().filter(|b| b.action.is_some()).map(|b| b.rect).collect()
    }

    /// The action under `point`. "Reset" and deleting a waypoint count on the
    /// second tap; any other tap in between cancels.
    pub fn press(&mut self, point: [f32; 2]) -> Option<Action> {
        let action = self.buttons.iter().find(|b| contains(b.rect, point)).and_then(|b| b.action);
        self.help = action.and_then(switch_name).or(self.help);
        let (reset, remove) = (self.confirm_reset, self.confirm_remove);
        self.cancel();
        match action {
            Some(Action::Reset) if !reset => self.confirm_reset = true,
            Some(Action::Remove(n)) if remove != Some(n) => self.confirm_remove = Some(n),
            _ => return action,
        }
        None
    }

    pub fn draw(&self, draw: &mut dyn DrawContext, editing: bool, mouse: [f32; 2]) {
        let [x, y, w, h] = self.panel;
        if !editing {
            let [screen_w, screen_h] = draw.size();
            draw.fill([0.0, 0.0, screen_w, screen_h], 0xA0000000);
        }
        draw.fill([x, y, w, h], 0xF0161618);
        if !editing {
            draw.fill([x, y, w, 15.0], ACCENT);
            fitted(draw, "Odin", [x, y, w, 15.0], WHITE);
        }
        for b in &self.buttons {
            let [bx, by, bw, bh] = b.rect;
            let hover = b.action.is_some() && contains(b.rect, mouse);
            let is_tab = matches!(b.action, Some(Action::Tab(_)));
            if let Some(fill) = b.fill {
                square(draw, b, fill, hover);
            } else if is_tab {
                let back = if b.on.is_some() { ACCENT } else { 0xFF2A2A30 };
                draw.fill(b.rect, back);
                fitted(draw, &b.label, b.rect, WHITE);
            } else if let Some(on) = b.on {
                draw.fill(b.rect, if hover { 0xFF34343C } else { 0xFF26262C });
                let (label, scale) = shrink(draw, &b.label, bw - 29.0);
                let top = (by + (bh - 8.0 * scale) / 2.0).floor();
                draw.text_scaled(&label, [bx + 4.0, top], scale, if on { WHITE } else { GRAY }, true);
                let pill = [bx + bw - 22.0, by + (bh - 10.0) / 2.0, 18.0, 10.0];
                draw.fill(pill, if on { ACCENT } else { 0xFF55555C });
                let knob = if on { pill[0] + 9.0 } else { pill[0] + 1.0 };
                draw.fill([knob, pill[1] + 1.0, 8.0, pill[3] - 2.0], WHITE);
            } else if b.action.is_some() {
                draw.fill(b.rect, if hover { ACCENT } else { 0xFF34343C });
                fitted(draw, &b.label, b.rect, WHITE);
            } else {
                fitted(draw, &b.label, b.rect, GRAY);
            }
        }
    }
}

/// A coloured square with short text, shrunk to fit.
fn square(draw: &mut dyn DrawContext, b: &Button, fill: u32, hover: bool) {
    let [x, y, w, h] = b.rect;
    if hover {
        draw.fill([x - 1.0, y - 1.0, w + 2.0, h + 2.0], WHITE);
    }
    draw.fill(b.rect, fill);
    let [_, r, g, bl] = fill.to_be_bytes().map(u32::from);
    let light = r * 3 + g * 6 + bl > 1500;
    let scale = ((w - 2.0) / draw.text_width(&b.label).max(1.0)).min(1.0);
    let left = (x + (w - draw.text_width(&b.label) * scale) / 2.0).floor();
    let color = if light { 0xFF101010 } else { WHITE };
    draw.text_scaled(&b.label, [left, (y + (h - 8.0 * scale) / 2.0).floor()], scale, color, !light);
}

/// The scale that fits `text` into `width`. Words that would get unreadably
/// small are cut; only long help lines go smaller than that.
fn shrink(draw: &dyn DrawContext, text: &str, width: f32) -> (String, f32) {
    let scale = (width / draw.text_width(text).max(1.0)).min(1.0);
    // Sentences shrink further: half a help line says nothing.
    if scale >= READABLE || text.ends_with('.') {
        return (text.into(), scale);
    }
    let mut cut: String = text.into();
    while !cut.is_empty() && draw.text_width(&format!("{cut}..")) * READABLE > width {
        cut.pop();
    }
    (cut + "..", READABLE)
}

/// Text in the middle of `rect`, shrunk to fit it.
fn fitted(draw: &mut dyn DrawContext, text: &str, [x, y, w, h]: [f32; 4], color: u32) {
    let (text, scale) = shrink(draw, text, w - 2.0);
    let left = (x + (w - draw.text_width(&text) * scale) / 2.0).floor();
    draw.text_scaled(&text, [left, (y + (h - 8.0 * scale) / 2.0).floor()], scale, color, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(n: usize) -> Vec<Row> {
        (0..n)
            .map(|_| Row { label: "x".into(), on: Some(false), action: Some(Action::Paul) })
            .collect()
    }

    #[test]
    fn every_button_stays_on_small_and_large_screens() {
        for screen in [[320.0, 180.0], [480.0, 220.0], [854.0, 480.0], [240.0, 160.0]] {
            let mut menu = Menu::default();
            menu.layout(screen, rows(30));
            for b in &menu.buttons {
                let [x, y, w, h] = b.rect;
                assert!(x >= 0.0 && y >= 0.0, "{screen:?} {b:?}");
                assert!(x + w <= screen[0] && y + h <= screen[1], "{screen:?} {b:?}");
            }
            menu.editor(screen, None, false);
            assert!(menu.buttons.iter().all(|b| b.rect[0] + b.rect[2] <= screen[0]));
        }
    }

    #[test]
    fn tap_hits_and_pages() {
        let mut menu = Menu::default();
        menu.layout([320.0, 180.0], rows(30));
        let row = menu.buttons.iter().find(|b| b.action == Some(Action::Paul)).unwrap().rect;
        assert_eq!(menu.press([row[0] + 1.0, row[1] + 1.0]), Some(Action::Paul));
        assert!(menu.pages > 1);
        menu.turn(99);
        assert_eq!(menu.page, menu.pages - 1);
    }

    #[test]
    fn reset_needs_two_taps() {
        let mut menu = Menu::default();
        menu.editor([320.0, 180.0], None, false);
        let r = menu.buttons.iter().find(|b| b.action == Some(Action::Reset)).unwrap().rect;
        let at = [r[0] + 1.0, r[1] + 1.0];
        assert_eq!(menu.press(at), None);
        assert_eq!(menu.press(at), Some(Action::Reset));
    }

    #[test]
    fn layouts_fit_and_never_overlap() {
        for screen in [[240.0, 135.0], [320.0, 180.0], [427.0, 240.0], [640.0, 360.0]] {
            for tab in [Tab::Hud, Tab::Waypoints, Tab::Times] {
                let mut menu = Menu::default();
                menu.switch(tab);
                menu.layout(screen, rows(30));
                apart(&menu, screen);
            }
            for low in [false, true] {
                let mut menu = Menu::default();
                menu.editor(screen, Some("Breaker charges"), low);
                apart(&menu, screen);
                for b in menu.buttons.iter().filter(|b| b.action.is_some()) {
                    assert!(b.rect[2] >= 22.0 && b.rect[3] >= 20.0, "{b:?}");
                }
            }
        }
        let mut menu = Menu::default();
        menu.layout([427.0, 240.0], rows(30));
        assert!(menu.buttons.iter().filter(|b| b.action == Some(Action::Paul)).all(|b| b.rect[3] == 22.0));
    }

    fn apart(menu: &Menu, screen: [f32; 2]) {
        for (i, a) in menu.buttons.iter().enumerate() {
            let [x, y, w, h] = a.rect;
            assert!(x >= 0.0 && y >= 0.0 && x + w <= screen[0] && y + h <= screen[1], "{screen:?} {a:?}");
            for b in &menu.buttons[i + 1..] {
                let [x2, y2, w2, h2] = b.rect;
                let clear = x + w <= x2 || x2 + w2 <= x || y + h <= y2 || y2 + h2 <= y;
                assert!(clear, "{screen:?} {a:?} covers {b:?}");
            }
        }
    }

    #[test]
    fn a_waypoint_is_deleted_on_the_second_tap() {
        let mut menu = Menu::default();
        menu.switch(Tab::Waypoints);
        let points = || {
            (1..=2).map(|n| Row { label: format!("#{n}"), on: None, action: Some(Action::Remove(n)) }).collect()
        };
        menu.layout([427.0, 240.0], points());
        let at = |menu: &Menu, action| {
            let [x, y, ..] = menu.buttons.iter().find(|b| b.action == Some(action)).unwrap().rect;
            [x + 1.0, y + 1.0]
        };
        let (one, two) = (at(&menu, Action::Remove(1)), at(&menu, Action::Remove(2)));
        assert_eq!(menu.press(one), None);
        menu.layout([427.0, 240.0], points());
        assert!(menu.buttons.iter().any(|b| b.label == "Tap again to delete"));
        // Another row, or anywhere else, cancels.
        assert_eq!(menu.press(two), None);
        assert_eq!(menu.press([0.0, 0.0]), None);
        assert_eq!(menu.press(two), None);
        assert_eq!(menu.press(two), Some(Action::Remove(2)));
    }
}

