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
    Kuudra,
    Party,
}

const TABS: [(Tab, &str); 9] = [
    (Tab::Hud, "HUD"),
    (Tab::Dungeon, "Dungeon"),
    (Tab::World, "World"),
    (Tab::Solve, "Solve"),
    (Tab::Waypoints, "Points"),
    (Tab::Times, "Times"),
    (Tab::More, "More"),
    (Tab::Kuudra, "Kuudra"),
    (Tab::Party, "Party"),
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

pub const KUUDRA: [(&str, &str); 4] =
    [("kuudra", "Health box"), ("build", "Build box"), ("fresh", "Fresh box"), ("ktracker", "Tracker box")];

/// World flag name and menu label.
pub const WORLD: [(&str, &str); 9] = [
    ("mobs", "Starred mobs"),
    ("doors", "Doors and keys"),
    ("all-doors", "All doors"),
    ("secrets", "Secret clicks"),
    ("ether", "Etherwarp"),
    ("party", "Party points"),
    ("terracotta", "Terracotta"),
    ("mimic", "Mimic alert"),
    ("spring-box", "Spring boots box"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Tab(Tab),
    Widget(&'static str),
    World(&'static str),
    Solver(&'static str),
    Extra(&'static str),
    Kuudra(&'static str),
    Announce(&'static str),
    Party(&'static str),
    Delay(i32),
    Level(i32),
    ClearKicked,
    KuudraReset,
    NextRange,
    NextBox,
    Paul,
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
}

fn button(rect: [f32; 4], label: impl Into<String>, action: Action) -> Button {
    Button { rect, label: label.into(), on: None, action: Some(action), fill: None }
}

impl Menu {
    pub fn switch(&mut self, tab: Tab) {
        self.tab = tab;
        self.page = 0;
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
        // Title, tabs and footer take 62 pixels.
        let fit = (((screen_h - 8.0 - 62.0) / 20.0).floor() as usize).max(1);
        let per_page = fit * columns;
        self.pages = rows.len().div_ceil(per_page).max(1);
        self.page = self.page.min(self.pages - 1);
        let shown = rows.len().saturating_sub(self.page * per_page).min(per_page);
        let used = if self.pages > 1 { fit } else { shown.div_ceil(columns).max(1) };
        let h = 62.0 + used as f32 * 20.0;
        let [x, y] = [((screen_w - w) / 2.0).floor(), ((screen_h - h) / 2.0).max(0.0).floor()];
        self.panel = [x, y, w, h];
        let mut out = Vec::new();
        let tab_w = (w - 8.0) / TABS.len() as f32;
        for (i, (tab, label)) in TABS.into_iter().enumerate() {
            let rect = [x + 4.0 + i as f32 * tab_w, y + 18.0, tab_w - 2.0, 18.0];
            let mut b = button(rect, label, Action::Tab(tab));
            b.on = (tab == self.tab).then_some(true);
            out.push(b);
        }
        let cell = (w - 8.0) / columns as f32;
        for (i, row) in rows.into_iter().skip(self.page * per_page).take(per_page).enumerate() {
            let rect = [
                x + 4.0 + (i % columns) as f32 * cell,
                y + 40.0 + (i / columns) as f32 * 20.0,
                cell - 2.0,
                18.0,
            ];
            out.push(Button { rect, label: row.label, on: row.on, action: row.action, fill: None });
        }
        let bottom = y + h - 20.0;
        out.push(button([x + 4.0, bottom, 56.0, 16.0], "Edit HUD", Action::EditHud));
        out.push(button([x + w - 44.0, bottom, 40.0, 16.0], "Close", Action::Close));
        if self.tab == Tab::Waypoints {
            out.push(button([x + 64.0, bottom, 60.0, 16.0], "Save spot", Action::SaveSpot));
        }
        if self.pages > 1 {
            let right = x + w - 48.0;
            out.push(button([right - 58.0, bottom, 16.0, 16.0], "<", Action::Page(-1)));
            let label = format!("{}/{}", self.page + 1, self.pages);
            out.push(Button { rect: [right - 40.0, bottom, 22.0, 16.0], label, on: None, action: None, fill: None });
            out.push(button([right - 16.0, bottom, 16.0, 16.0], ">", Action::Page(1)));
        }
        self.buttons = out;
    }

    /// The control bar of the HUD editor. `low_box` puts it at the top.
    pub fn editor(&mut self, [screen_w, screen_h]: [f32; 2], selected: Option<&str>, low_box: bool) {
        let w = 232.0f32.min(screen_w);
        let h = 34.0;
        let x = ((screen_w - w) / 2.0).floor();
        let y = if low_box { 2.0 } else { screen_h - h - 2.0 };
        self.panel = [x, y, w, h];
        let title = selected.map_or_else(|| "Tap a box to move it".into(), |n| format!("Moving: {n}"));
        let mut out = vec![Button { rect: [x, y + 1.0, w, 12.0], label: title, on: None, action: None, fill: None }];
        let reset = if self.confirm_reset { "Sure?" } else { "Reset" };
        let keys = [
            ("←", Action::Nudge(-4.0, 0.0), 18.0),
            ("↑", Action::Nudge(0.0, -4.0), 18.0),
            ("↓", Action::Nudge(0.0, 4.0), 18.0),
            ("→", Action::Nudge(4.0, 0.0), 18.0),
            ("-", Action::Scale(-0.1), 14.0),
            ("+", Action::Scale(0.1), 14.0),
            ("Hide", Action::Hide, 26.0),
            (reset, Action::Reset, 30.0),
            ("Next", Action::NextBox, 26.0),
            ("Done", Action::Done, 28.0),
        ];
        let mut left = x + 4.0;
        for (label, action, width) in keys {
            out.push(button([left, y + 15.0, width, 16.0], label, action));
            left += width + 2.0;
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

    /// The action under `point`. A second tap on "Reset" is the one that counts.
    pub fn press(&mut self, point: [f32; 2]) -> Option<Action> {
        let action = self.buttons.iter().find(|b| contains(b.rect, point)).and_then(|b| b.action);
        let confirmed = self.confirm_reset;
        self.confirm_reset = action == Some(Action::Reset) && !confirmed;
        if self.confirm_reset { None } else { action }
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
            centered(draw, "Odin", [x, y, w, 15.0], WHITE);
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
                // Shrunk on narrow screens, where eight tabs are tight.
                let scale = ((bw - 2.0) / draw.text_width(&b.label).max(1.0)).min(1.0);
                if scale < 1.0 {
                    draw.text_scaled(&b.label, [bx + 1.0, by + (bh - 8.0 * scale) / 2.0], scale, WHITE, true);
                } else {
                    centered(draw, &b.label, b.rect, WHITE);
                }
            } else if let Some(on) = b.on {
                draw.fill(b.rect, if hover { 0xFF34343C } else { 0xFF26262C });
                draw.text(&b.label, [bx + 4.0, by + 5.0], if on { WHITE } else { GRAY }, true);
                let pill = [bx + bw - 22.0, by + 4.0, 18.0, bh - 8.0];
                draw.fill(pill, if on { ACCENT } else { 0xFF55555C });
                let knob = if on { pill[0] + 9.0 } else { pill[0] + 1.0 };
                draw.fill([knob, pill[1] + 1.0, 8.0, pill[3] - 2.0], WHITE);
            } else if b.action.is_some() {
                draw.fill(b.rect, if hover { ACCENT } else { 0xFF34343C });
                centered(draw, &b.label, b.rect, WHITE);
            } else {
                centered(draw, &b.label, b.rect, GRAY);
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

fn centered(draw: &mut dyn DrawContext, text: &str, [x, y, w, h]: [f32; 4], color: u32) {
    let left = (x + (w - draw.text_width(text)) / 2.0).floor();
    draw.text(text, [left, (y + (h - 8.0) / 2.0).floor()], color, true);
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
}
