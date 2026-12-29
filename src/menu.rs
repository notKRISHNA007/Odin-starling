//! The touch menu, drawn on the mod's own screen. Layout and hit tests are
//! plain data, so they are tested without the game.
use crate::ui::{GRAY, WHITE, contains};
use mod_api::DrawContext;

pub const MOD_ID: &str = "odin_port";
/// Tabs the tab bar is sized for: one more is coming.
const SLOTS: usize = 9;
/// The most rows a page holds, so that large screens keep a compact panel.
const ROWS: f32 = 8.0;
const GOLD: u32 = 0xFFFFAA00;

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
pub const HUD: [(&str, &str); 19] = [
    ("area", "Area"),
    ("zone", "Zone"),
    ("floor", "Floor"),
    ("slayer", "Slayer"),
    ("lobby", "Lobby"),
    ("health", "Health"),
    ("mana", "Mana"),
    ("defense", "Defense"),
    ("overflow", "Overflow mana"),
    ("vitality", "Vitality"),
    ("ehp", "Effective HP"),
    ("speed", "Speed"),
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
    /// The stepper rows: down or up.
    Range(bool),
    /// The held item size stepper: down or up.
    ItemSize(bool),
    /// "Terminal size": down or up.
    TermSize(bool),
    /// Simon Says start presses: down or up.
    StartClicks(bool),
    TextSize(bool),
    /// A stepper button at its end.
    Idle,
    Accent,
    Backdrop,
    Bars,
    MarkerStyle,
    MarkerColors,
    /// A switch of the dungeon map.
    Map(&'static str),
    /// The next map arrow design.
    MapArrow,
    Kuudra(&'static str),
    Announce(&'static str),
    Party(&'static str),
    Delay(i32),
    Level(i32),
    ClearKicked,
    KuudraReset,
    NextBox,
    Undo,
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
    pub look: Look,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Look {
    #[default]
    Plain,
    /// The name in a stepper row.
    Label,
    /// The title of a group of switches.
    Heading,
    /// A stepper button that can go no further, or an empty undo.
    Dim,
    /// A switch that low-risk mode has turned off.
    Locked,
    /// The line under the panel.
    Help,
}

/// One entry of the open tab.
#[derive(Default)]
pub struct Row {
    pub label: String,
    pub on: Option<bool>,
    pub action: Option<Action>,
    /// `label [-] value [+]`, with the two actions; none at that end.
    pub stepper: Option<(String, Option<Action>, Option<Action>)>,
    pub heading: bool,
    pub locked: bool,
    /// The master switch this one waits for, said before its help.
    pub needs: Option<&'static str>,
}

#[derive(Default)]
pub struct Menu {
    pub tab: Tab,
    page: usize,
    /// The page each tab was left on.
    left_on: [usize; SLOTS],
    titled: bool,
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
const KEYS: [(&str, Action, f32); 11] = [
    ("←", Action::Nudge(-4.0, 0.0), 22.0),
    ("↑", Action::Nudge(0.0, -4.0), 22.0),
    ("↓", Action::Nudge(0.0, 4.0), 22.0),
    ("→", Action::Nudge(4.0, 0.0), 22.0),
    ("-", Action::Scale(-0.1), 22.0),
    ("+", Action::Scale(0.1), 22.0),
    ("Hide", Action::Hide, 28.0),
    ("Reset", Action::Reset, 34.0),
    ("Next", Action::NextBox, 28.0),
    ("Undo", Action::Undo, 28.0),
    ("Done", Action::Done, 30.0),
];
/// All of `KEYS` side by side, with gaps and margins.
pub const ONE_ROW: f32 = 308.0;

/// The editor bar's height: its buttons take two rows on a narrow screen.
pub fn bar_height(screen_w: f32) -> f32 {
    if screen_w >= ONE_ROW { 36.0 } else { 58.0 }
}

/// Whether the editor bar belongs at the top, so it leaves the picked box
/// `[x, y, w, h]` uncovered or covers less of it.
pub fn bar_goes_up([screen_w, screen_h]: [f32; 2], [x, y, w, h]: [f32; 4]) -> bool {
    let bar_w = if screen_w >= ONE_ROW { ONE_ROW } else { 180.0f32.min(screen_w) };
    let left = ((screen_w - bar_w) / 2.0).floor();
    if x + w <= left || x >= left + bar_w {
        return false;
    }
    let height = bar_height(screen_w);
    let covered = |top: f32| ((y + h).min(top + height) - y.max(top)).max(0.0);
    covered(screen_h - height - 2.0) > covered(2.0)
}

/// The menu label of a widget.
pub fn label(widget: &'static str) -> &'static str {
    HUD.iter().chain(&DUNGEON).chain(&KUUDRA).find(|w| w.0 == widget).map_or(widget, |w| w.1)
}

/// The name of the switch an action flips, as `help` knows it.
pub fn switch_name(action: Action) -> Option<&'static str> {
    match action {
        Action::Widget(name)
        | Action::World(name)
        | Action::Solver(name)
        | Action::Extra(name)
        | Action::Kuudra(name)
        | Action::Announce(name)
        | Action::Party(name)
        | Action::Map(name) => Some(name),
        Action::MapArrow => Some("map-arrow"),
        Action::MarkerStyle => Some("marker-style"),
        Action::MarkerColors => Some("marker-colors"),
        Action::Paul => Some("paul"),
        Action::LowRisk => Some("low-risk"),
        Action::Bars => Some("bars"),
        _ => None,
    }
}

fn text(rect: [f32; 4], label: String) -> Button {
    Button { rect, label, on: None, action: None, fill: None, look: Look::Plain }
}

fn button(rect: [f32; 4], label: impl Into<String>, action: Action) -> Button {
    Button { rect, label: label.into(), on: None, action: Some(action), fill: None, look: Look::Plain }
}

impl Menu {
    pub fn switch(&mut self, tab: Tab) {
        self.left_on[self.tab as usize] = self.page;
        self.tab = tab;
        self.page = self.left_on[tab as usize];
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
        let rows_have_switches = rows.iter().any(|r| r.on.is_some());
        // What the tapped switch waits for.
        let needs = rows
            .iter()
            .find(|r| r.action.and_then(switch_name).is_some_and(|n| Some(n) == self.help))
            .and_then(|r| r.needs);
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
        let (mut pitch, tab_h, foot_h) = if roomy { (24.0, 20.0, 20.0) } else { (19.0, 18.0, 16.0) };
        // All tabs side by side until their names would get too small, else
        // two rows.
        let fits = (w - 8.0) / SLOTS as f32 - 4.0 >= 42.0 * READABLE;
        let per_tab_row = if fits { SLOTS } else { SLOTS.div_ceil(2) };
        let tab_rows = SLOTS.div_ceil(per_tab_row);
        // A short screen has no room for the title.
        self.titled = screen_h >= 180.0;
        if !self.titled {
            // One more row of slightly lower switches.
            pitch = 18.0;
        }
        let tabs_at = if self.titled { 18.0 } else { 2.0 };
        let head = tabs_at + 2.0 + tab_rows as f32 * (tab_h + 2.0);
        let help_h = 11.0;
        let chrome = head + foot_h + 6.0 + help_h;
        // The same height on every tab, so the tabs never move.
        let avail = (screen_h - 4.0 - chrome).min(ROWS * pitch).max(pitch);
        let h = chrome + avail;
        let [x, y] = [((screen_w - w) / 2.0).floor(), ((screen_h - h) / 2.0).max(0.0).floor()];
        self.panel = [x, y, w, h];

        // Where each row goes: its page and rectangle.
        let cell = (w - 8.0) / columns as f32;
        let (mut page, mut top, mut column) = (0, 0.0, 0);
        let places: Vec<(usize, [f32; 4])> = rows
            .iter()
            .map(|row| {
                if row.heading || row.stepper.is_some() {
                    if column > 0 {
                        (top, column) = (top + pitch, 0);
                    }
                    let height = if row.heading { 11.0 } else { pitch };
                    // A title never ends a page.
                    let need = if row.heading { height + pitch } else { height };
                    if top + need > avail && top > 0.0 {
                        (page, top) = (page + 1, 0.0);
                    }
                    let at = y + head + top;
                    top += height;
                    let height = if row.heading { height } else { height - 2.0 };
                    (page, [x + 4.0, at, w - 10.0 + 2.0, height])
                } else {
                    if column == 0 && top + pitch > avail && top > 0.0 {
                        (page, top) = (page + 1, 0.0);
                    }
                    let rect = [x + 4.0 + column as f32 * cell, y + head + top, cell - 2.0, pitch - 2.0];
                    column += 1;
                    if column == columns {
                        (top, column) = (top + pitch, 0);
                    }
                    (page, rect)
                }
            })
            .collect();
        self.pages = page + 1;
        self.page = self.page.min(self.pages - 1);

        let mut out = Vec::new();
        let tab_w = (w - 8.0) / per_tab_row as f32;
        for (i, (tab, label)) in TABS.into_iter().enumerate() {
            let rect = [
                x + 4.0 + (i % per_tab_row) as f32 * tab_w,
                y + tabs_at + (i / per_tab_row) as f32 * (tab_h + 2.0),
                tab_w - 2.0,
                tab_h,
            ];
            let mut b = button(rect, label, Action::Tab(tab));
            b.on = (tab == self.tab).then_some(true);
            out.push(b);
        }
        for (row, (_, rect)) in rows.into_iter().zip(places).filter(|(_, p)| p.0 == self.page) {
            if let Some((value, down, up)) = row.stepper {
                let [rx, ry, rw, rh] = rect;
                let plus = rx + rw - 24.0;
                let minus = plus - 24.0 - 36.0;
                let mut label = text([rx, ry, minus - rx - 2.0, rh], row.label);
                label.look = Look::Label;
                out.push(label);
                for (at, sign, action) in [(minus, "-", down), (plus, "+", up)] {
                    let mut b = button([at, ry, 24.0, rh], sign, action.unwrap_or(Action::Idle));
                    b.look = if action.is_some() { Look::Plain } else { Look::Dim };
                    out.push(b);
                }
                out.push(text([minus + 24.0, ry, 36.0, rh], value));
                continue;
            }
            let asked = matches!(row.action, Some(Action::Remove(n)) if self.confirm_remove == Some(n));
            let label = if asked { "Tap again to delete".into() } else { row.label };
            let look = match (row.heading, row.locked, row.needs) {
                (true, ..) => Look::Heading,
                (_, true, _) => Look::Locked,
                (.., Some(_)) => Look::Dim,
                _ => Look::Plain,
            };
            out.push(Button { rect, label, on: row.on, action: row.action, fill: None, look });
        }
        let bottom = y + h - help_h - foot_h - 4.0;
        out.push(button([x + 4.0, bottom, 50.0, foot_h], "Edit HUD", Action::EditHud));
        out.push(button([x + w - 44.0, bottom, 40.0, foot_h], "Close", Action::Close));
        if self.tab == Tab::Waypoints {
            out.push(button([x + 56.0, bottom, 52.0, foot_h], "Save spot", Action::SaveSpot));
        }
        if self.pages > 1 {
            let right = x + w - 48.0;
            // At the first or last page its arrow is dim and does nothing.
            let arrow = |at: f32, sign: &str, by: i32, open: bool| {
                let action = if open { Action::Page(by) } else { Action::Idle };
                let mut b = button([at, bottom, 22.0, foot_h], sign, action);
                b.look = if open { Look::Plain } else { Look::Dim };
                b
            };
            out.push(arrow(right - 70.0, "<", -1, self.page > 0));
            let label = format!("{}/{}", self.page + 1, self.pages);
            out.push(text([right - 46.0, bottom, 22.0, foot_h], label));
            out.push(arrow(right - 22.0, ">", 1, self.page + 1 < self.pages));
        }
        if rows_have_switches {
            let line = self.help.and_then(crate::help::text).unwrap_or("Tap a switch to see what it does.");
            let line = needs.map_or_else(|| line.to_string(), |n| format!("{n} {line}"));
            let mut help = text([x + 2.0, y + h - help_h - 1.0, w - 4.0, help_h], line);
            help.look = Look::Help;
            out.push(help);
        }
        self.buttons = out;
    }

    /// The control bar of the HUD editor. `low` puts it at the top.
    pub fn editor(&mut self, [screen_w, screen_h]: [f32; 2], selected: Option<&str>, low: bool, can_undo: bool) {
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
                let mut b = button([left, y + 14.0 + row as f32 * 22.0, width, 20.0], label, action);
                if action == Action::Undo && !can_undo {
                    b.look = Look::Dim;
                }
                out.push(b);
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

    /// Where the button for an action is, on the current page.
    #[cfg(test)]
    pub fn rect_of(&self, action: Action) -> Option<[f32; 4]> {
        self.buttons.iter().find(|b| b.action == Some(action)).map(|b| b.rect)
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

    pub fn draw(&self, draw: &mut dyn DrawContext, editing: bool, mouse: [f32; 2], accent: u32) {
        let [x, y, w, h] = self.panel;
        if !editing {
            let [screen_w, screen_h] = draw.size();
            draw.fill([0.0, 0.0, screen_w, screen_h], 0xA0000000);
        }
        draw.fill([x, y, w, h], 0xF0161618);
        if !editing && self.titled {
            draw.fill([x, y, w, 15.0], accent);
            fitted(draw, "Odin", [x, y, w, 15.0], WHITE);
        }
        for b in &self.buttons {
            let [bx, by, bw, bh] = b.rect;
            let hover = b.action.is_some() && b.look != Look::Dim && contains(b.rect, mouse);
            let is_tab = matches!(b.action, Some(Action::Tab(_)));
            if let Some(fill) = b.fill {
                square(draw, b, fill, hover);
            } else if is_tab {
                let back = if b.on.is_some() { accent } else { 0xFF2A2A30 };
                draw.fill(b.rect, back);
                fitted(draw, &b.label, b.rect, WHITE);
            } else if let Some(on) = b.on {
                let (locked, dim) = (b.look == Look::Locked, b.look == Look::Dim);
                draw.fill(b.rect, if hover { 0xFF34343C } else { 0xFF26262C });
                let (label, scale) = shrink(draw, &b.label, bw - 29.0);
                let top = (by + (bh - 8.0 * scale) / 2.0).floor();
                let color = if locked && !on || dim { 0xFF77777C } else if on { WHITE } else { GRAY };
                draw.text_scaled(&label, [bx + 4.0, top], scale, color, true);
                let pill = [bx + bw - 22.0, by + (bh - 10.0) / 2.0, 18.0, 10.0];
                let back = match (on, dim) {
                    (true, false) => accent,
                    (true, true) => 0xFF66666C,
                    _ if locked || dim => 0xFF3A3A40,
                    _ => 0xFF55555C,
                };
                draw.fill(pill, back);
                let knob = if on { pill[0] + 9.0 } else { pill[0] + 1.0 };
                draw.fill([knob, pill[1] + 1.0, 8.0, pill[3] - 2.0], if locked { GOLD } else { WHITE });
                if locked {
                    // A small mark: low-risk mode did this.
                    draw.fill([bx, by, 2.0, bh], GOLD);
                }
            } else if b.action.is_some() {
                let dim = b.look == Look::Dim;
                let back = if hover { accent } else if dim { 0xFF222226 } else { 0xFF34343C };
                draw.fill(b.rect, back);
                fitted(draw, &b.label, b.rect, if dim { 0xFF66666C } else { WHITE });
            } else if b.look == Look::Label {
                draw.fill(b.rect, 0xFF26262C);
                let (label, scale) = shrink(draw, &b.label, bw - 6.0);
                draw.text_scaled(&label, [bx + 4.0, (by + (bh - 8.0 * scale) / 2.0).floor()], scale, WHITE, true);
            } else if b.look == Look::Heading {
                draw.fill([bx, by + bh - 1.0, bw, 1.0], 0xFF3A3A40);
                draw.text_scaled(&b.label, [bx + 2.0, by + 1.0], 1.0, accent, true);
            } else if b.look == Look::Help {
                // Shrunk, never cut: half a help line says nothing.
                let scale = ((bw - 2.0) / draw.text_width(&b.label).max(1.0)).min(1.0);
                let left = (bx + (bw - draw.text_width(&b.label) * scale) / 2.0).floor();
                draw.text_scaled(&b.label, [left, (by + (bh - 8.0 * scale) / 2.0).floor()], scale, GRAY, true);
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
            .map(|_| Row { label: "x".into(), on: Some(false), action: Some(Action::Paul), ..Row::default() })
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
            menu.editor(screen, None, false, false);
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
        menu.editor([320.0, 180.0], None, false, false);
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
                menu.editor(screen, Some("Breaker charges"), low, true);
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
            (1..=2).map(|n| Row { label: format!("#{n}"), action: Some(Action::Remove(n)), ..Row::default() }).collect()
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

    const SIZES: [[f32; 2]; 5] = [[240.0, 135.0], [320.0, 180.0], [427.0, 240.0], [480.0, 270.0], [640.0, 360.0]];
    const ALL: [Tab; 9] = [
        Tab::Hud,
        Tab::Dungeon,
        Tab::World,
        Tab::Solve,
        Tab::Waypoints,
        Tab::Times,
        Tab::More,
        Tab::Kuudra,
        Tab::Party,
    ];

    #[test]
    fn the_panel_and_tabs_stay_put_on_every_tab() {
        for screen in SIZES.into_iter().chain([[854.0, 480.0]]) {
            let mut menu = Menu::default();
            let mut first = None;
            for (tab, count) in ALL.into_iter().zip([30, 12, 11, 25, 0, 1, 15, 30, 50]) {
                menu.switch(tab);
                menu.layout(screen, rows(count));
                apart(&menu, screen);
                let tabs: Vec<[f32; 4]> = menu.hit_areas().into_iter().take(TABS.len()).collect();
                // Big enough to tap, with room for one more.
                assert!(tabs.iter().all(|t| t[2] >= 22.0 && t[3] >= 18.0), "{screen:?} {tabs:?}");
                let now = (menu.panel, tabs);
                assert_eq!(first.get_or_insert_with(|| now.clone()), &now, "{screen:?} {tab:?}");
            }
        }
    }

    #[test]
    fn each_tab_keeps_its_page() {
        let mut menu = Menu::default();
        menu.layout([320.0, 180.0], rows(30));
        menu.turn(1);
        menu.switch(Tab::More);
        assert_eq!(menu.page, 0);
        menu.layout([320.0, 180.0], rows(3));
        menu.switch(Tab::Hud);
        assert_eq!(menu.page, 1);
        for b in menu.buttons.iter().filter(|b| matches!(b.action, Some(Action::Page(_)))) {
            assert!(b.rect[2] >= 22.0);
        }
    }

    #[test]
    fn stepper_buttons_have_wide_tap_areas_and_stop_at_the_ends() {
        let step = |down: bool, up: bool| {
            let mut list = rows(1);
            list.push(Row {
                label: "Hide range".into(),
                stepper: Some(("3".into(), down.then_some(Action::Range(false)), up.then_some(Action::Range(true)))),
                ..Row::default()
            });
            list
        };
        for screen in SIZES {
            let mut menu = Menu::default();
            menu.layout(screen, step(true, true));
            apart(&menu, screen);
            let find = |menu: &Menu, action| menu.buttons.iter().find(|b| b.action == Some(action)).map(|b| b.rect);
            let (down, up) = (find(&menu, Action::Range(false)).unwrap(), find(&menu, Action::Range(true)).unwrap());
            for (rect, action) in [(down, Action::Range(false)), (up, Action::Range(true))] {
                assert!(rect[2] >= 22.0 && rect[3] >= 16.0);
                for at in [[rect[0], rect[1]], [rect[0] + rect[2] - 0.5, rect[1] + rect[3] - 0.5]] {
                    assert_eq!(menu.press(at), Some(action), "{screen:?}");
                }
            }
            // At an end the button stays where it is and does nothing.
            let areas = menu.hit_areas();
            menu.layout(screen, step(false, true));
            assert_eq!(menu.hit_areas(), areas);
            assert_eq!(menu.press([down[0] + 1.0, down[1] + 1.0]), Some(Action::Idle));
            assert!(menu.buttons.iter().any(|b| b.action == Some(Action::Idle) && b.look == Look::Dim));
        }
    }

    #[test]
    fn a_heading_never_ends_a_page() {
        for screen in SIZES {
            let mut list = Vec::new();
            for group in 0..5 {
                list.push(Row { label: format!("group {group}"), heading: true, ..Row::default() });
                list.extend(rows(group + 1));
            }
            let total = list.len();
            let mut menu = Menu::default();
            let mut seen = 0;
            for page in 0..total {
                menu.page = page;
                let copy = list
                    .iter()
                    .map(|r| Row { label: r.label.clone(), on: r.on, action: r.action, heading: r.heading, ..Row::default() })
                    .collect();
                menu.layout(screen, copy);
                if menu.page != page {
                    break;
                }
                apart(&menu, screen);
                let body: Vec<&Button> = menu.buttons.iter().filter(|b| b.look == Look::Heading || b.action == Some(Action::Paul)).collect();
                assert!(body.last().is_some_and(|b| b.look != Look::Heading), "{screen:?} page {page}");
                seen += body.len();
            }
            assert_eq!(seen, total);
        }
    }

    #[test]
    fn page_arrows_are_dim_at_the_ends() {
        let mut menu = Menu::default();
        let arrows = |menu: &mut Menu| {
            menu.layout([320.0, 180.0], rows(30));
            ["<", ">"].map(|sign| {
                let b = menu.buttons.iter().find(|b| b.label == sign).unwrap();
                (b.look == Look::Dim, b.action == Some(Action::Idle))
            })
        };
        let (dim, open) = ((true, true), (false, false));
        assert_eq!(arrows(&mut menu), [dim, open]);
        menu.turn(99);
        assert_eq!(arrows(&mut menu), [open, dim]);
    }

    #[test]
    fn every_switch_label_fits_its_button() {
        let widgets = HUD.iter().chain(&DUNGEON).chain(&KUUDRA).chain(&WORLD).map(|w| w.1);
        let others = crate::SOLVE.iter().chain(&crate::extras::SWITCHES).map(|s| s.1);
        let party = crate::announce::SWITCHES.iter().map(|s| s.1).chain(crate::actions::SWITCHES.iter().map(|s| s.1));
        let kuudra = crate::kuudra::SWITCHES.iter().map(|s| s.1);
        let mut labels: Vec<String> = widgets.chain(others).chain(party).chain(kuudra).map(String::from).collect();
        // And those written where the rows are made.
        let mut state = crate::State::default();
        for (tab, _) in TABS {
            state.menu.switch(tab);
            labels.extend(state.rows().into_iter().filter(|r| r.on.is_some()).map(|r| r.label));
        }
        let draw = crate::ui::tests::Fake([427.0, 240.0]);
        // Three columns on a phone: the button less its padding and switch.
        let room = (360.0 - 8.0) / 3.0 - 2.0 - 29.0;
        let cut: Vec<&String> = labels.iter().filter(|l| draw.text_width(l) * READABLE > room).collect();
        assert!(cut.is_empty(), "{cut:?}");
    }

    #[test]
    fn colour_is_spelled_the_british_way() {
        let labels: Vec<String> = crate::State::default().rows().into_iter().map(|r| r.label).collect();
        assert!(labels.contains(&"Colour: Blue".to_string()), "{labels:?}");
    }
}
