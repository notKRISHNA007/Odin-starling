//! Odin Port: client-side Hypixel SkyBlock HUD for Starling 0.9.3.
mod actionbar;
mod actions;
mod alerts;
mod announce;
mod beam;
mod boss;
mod clicks;
mod cover;
mod croesus;
mod data;
mod draw;
mod dungeon;
mod etherwarp;
mod extras;
mod fresh;
mod gyro;
mod helditem;
mod help;
mod hits;
mod hud;
mod icepath;
mod items;
mod json;
mod kuudra;
mod leap;
mod location;
mod map;
mod marks;
mod menu;
mod name;
mod party;
mod pearls;
mod players;
mod prices_data;
mod profit;
mod puzzles;
mod quiz;
mod solvers;
mod tictactoe;
mod terminals;
mod termui;
mod termsim;
mod rooms;
mod runinfo;
mod scan;
mod save;
mod secrets;
mod sharp;
mod splits;
mod stats;
mod text;
mod timers;
mod ui;
mod unpack;
mod vesuvius;
mod water;
mod world;

use location::{Island, Location, Snapshot};
use menu::{Action, MOD_ID, Menu, Row, Tab};
use alerts::Alerts;
use mod_api::{
    Button, RegistrationContext, Registrar, ItemStack,
    ClientChatReceivedEvent, ClientHost, ClientTickPostEvent, Command, CommandArgumentValue, Flow,
    Hand, Hooks, HudMode, LogicalSide, PlaySoundEvent, RegisterClientCommandsEvent, RenderFramePostEvent, RenderPlayerPreEvent, RenderLivingPreEvent,
    CameraTypeCycleEvent, ExtractBlockScreenEffectEvent, BlockScreenEffect,
    RenderNameTagCanRenderEvent, RenderHandEvent,
    RenderGuiPostEvent, ClientLevelUnloadEvent, ClientPlayerLoggingOutEvent, ClientStoppingEvent, ClientPacketSendEvent, ClientBlockChangedEvent,
    SubmitCustomGeometryEvent, ScreenRenderPostEvent, Text, ClientPacketEvent,
    ClientParticleAddEvent, ClientTickPreEvent, GuiLayerPreEvent, PlayerTickPreEvent, CameraType, HostSide, ParticleKey, RightClickBlockEvent, SoundPlay, ScreenClosingEvent,
    InteractionKeyMappingTriggeredEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent, RenderFramePreEvent,
    ClientTakeItemEntityEvent,
};
use std::path::PathBuf;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock};
use std::time::{Duration, Instant};
use ui::{Ui, prefixed};

const SAVE_FILE: &str = "odin_port.txt";
/// The Solve tab: switch name and label. The first seven are the solvers' own.
const SOLVE: [(&str, &str); 40] = [
    ("terminals", "Terminals"),
    ("simon", "Simon Says"),
    ("sharp", "Sharp Shooter"),
    ("livid", "Livid"),
    ("weirdos", "Three Weirdos"),
    ("quiz", "Quiz"),
    ("blaze", "Blaze"),
    ("boulder", "Boulder"),
    ("icefill", "Ice Fill"),
    ("beams", "Creeper Beams"),
    ("water", "Water Board"),
    ("tpmaze", "Teleport Maze"),
    ("align", "Arrow Align"),
    ("bear", "Spirit Bear"),
    ("dragons", "Wither Dragons"),
    ("relics", "King Relics"),
    ("camp", "Blood Camp"),
    ("terms", "Terminal status"),
    ("waypoints", "Secret waypoints"),
    ("croesus", "Croesus chests"),
    ("gyro", "Gyro Wand area"),
    ("beam", "Mage beam"),
    ("route", "Route points"),
    ("trapped", "Trapped chests"),
    ("chime", "Secret chime"),
    ("leap", "Leap helper"),
    ("lag-lost", "Server lag lost"),
    ("plain-names", "Hide mob names"),
    ("tictactoe", "Tic Tac Toe"),
    ("icepath", "Ice Path"),
    ("water-opt", "Faster Water Board"),
    ("ice-opt", "Faster Ice Fill"),
    ("quiz-timer", "Quiz countdown"),
    ("aim", "Shooter aim spots"),
    ("inactive", "Unfinished terminals"),
    ("term-gui", "Terminal look: Custom"),
    ("block-terms", "Block wrong terms"),
    ("block-align", "Block wrong Align"),
    ("block-simon", "Block wrong Simon"),
    ("block-start", "Block extra starts"),
];
/// What low-risk mode switches off: the features most likely to break
/// Hypixel's rules.
const RISKY: [Action; 50] = [
    Action::Solver("term-gui"),
    Action::Solver("block-terms"),
    Action::Solver("block-align"),
    Action::Solver("block-simon"),
    Action::Solver("block-start"),
    Action::Widget("map"),
    Action::World("mobs"),
    Action::World("doors"),
    Action::World("all-doors"),
    Action::World("secrets"),
    Action::Extra("hide-players"),
    Action::Solver("terminals"),
    Action::Solver("simon"),
    Action::Solver("sharp"),
    Action::Solver("livid"),
    Action::Solver("weirdos"),
    Action::Solver("quiz"),
    Action::Solver("blaze"),
    Action::Solver("boulder"),
    Action::Solver("icefill"),
    Action::Solver("beams"),
    Action::Solver("water"),
    Action::Solver("tpmaze"),
    Action::Solver("align"),
    Action::Solver("bear"),
    Action::Solver("dragons"),
    Action::Solver("relics"),
    Action::Solver("camp"),
    Action::Solver("terms"),
    Action::Solver("waypoints"),
    Action::Solver("route"),
    Action::Solver("trapped"),
    Action::Solver("plain-names"),
    Action::Solver("tictactoe"),
    Action::Solver("icepath"),
    Action::Solver("aim"),
    Action::Solver("inactive"),
    // It follows the rooms as the map box does.
    Action::Map("room-clear"),
    Action::Kuudra("k-box"),
    Action::Kuudra("k-hp"),
    Action::Kuudra("k-pickup"),
    Action::Kuudra("k-drop"),
    Action::Kuudra("k-names"),
    Action::Kuudra("k-piles"),
    Action::Kuudra("k-pearls"),
    Action::Kuudra("k-pearl-near"),
    Action::Kuudra("k-pearl-aim"),
    Action::Kuudra("k-advanced"),
    Action::Announce("a-send"),
    Action::Party("p-act"),
];
/// The Solve tab's groups, by switch name.
const GROUPS: [(&str, &[&str]); 5] = [
    ("Puzzles", &["weirdos", "quiz", "blaze", "boulder", "icefill", "beams", "water", "tpmaze", "tictactoe", "icepath", "water-opt", "ice-opt", "quiz-timer"]),
    ("Floor 7", &["terminals", "simon", "sharp", "align", "dragons", "relics", "terms", "lag-lost", "aim", "inactive", "term-gui", "block-terms", "block-align", "block-simon", "block-start"]),
    ("Other bosses", &["livid", "bear", "camp"]),
    ("Secrets", &["waypoints", "route", "trapped", "chime"]),
    ("Other", &["croesus", "gyro", "beam", "leap", "plain-names"]),
];
/// The Kuudra tab's groups: box names and switch names.
const KUUDRA_GROUPS: [(&str, &[&str]); 6] = [
    ("Kuudra", &["kuudra", "k-scaled", "k-box", "k-hp"]),
    ("Supplies", &["k-pickup", "k-drop", "k-names", "k-times", "k-nopre", "k-crate", "k-advanced"]),
    ("Build", &["build", "fresh", "k-piles", "k-stun"]),
    ("Pearls", &["k-pearls", "k-pearl-near", "k-pearl-aim"]),
    ("Chests and perks", &["k-chests", "k-vesuvius", "k-perks", "k-stunperks"]),
    // The reset button follows.
    ("Tracker", &["ktracker"]),
];
/// The Party tab's groups, by switch name. Each master comes first.
const PARTY_GROUPS: [(&str, &[&str]); 10] = [
    ("Messages", &["a-send"]),
    ("Dungeon", &["a-mimic", "a-prince", "a-bat", "a-blaze", "a-leap", "a-saves", "a-rag", "a-kicked"]),
    ("Floor 7", &["a-ss", "a-melody", "a-melody-at"]),
    ("Kuudra", &["a-fresh", "a-nopre", "a-mana"]),
    ("Replies", &["a-replies", "a-share", "a-dt", "a-guild", "a-private", "a-coop"]),
    ("Actions", &["p-act"]),
    ("Requeue", &["p-requeue", "p-requeue-k", "p-leave", "p-extra"]),
    ("Auto kick", &["p-autokick", "p-dupes", "p-remember", "p-why"]),
    (
        "Party commands",
        &["p-warp", "p-allinvite", "p-kick", "p-join", "p-transfer", "p-promote", "p-demote", "p-kickoffline", "p-boop"],
    ),
    ("Invites", &["p-reinvite", "p-invite", "p-autoinvite"]),
];
const POLL_TICKS: u32 = 10;
/// The tick in each of those that polls: one that no other slow work lands on.
const POLL_AT: u32 = 7;

/// A switch that starts on.
struct On(bool);

impl Default for On {
    fn default() -> Self {
        Self(true)
    }
}

#[derive(Default)]
struct State {
    ui: Ui,
    /// Party messages.
    announce: announce::Announce,
    actions: actions::Actions,
    party: party::Party,
    /// "Leap helper".
    leap: On,
    location: Location,
    /// Kept for `/odin where`.
    snapshot: Snapshot,
    stats: stats::Stats,
    performance: stats::Performance,
    gear: items::Gear,
    spring: items::Spring,
    splits: splits::Splits,
    dungeon: dungeon::Dungeon,
    world: world::World,
    solvers: solvers::Solvers,
    scan: scan::Scanner,
    puzzles: puzzles::Puzzles,
    boss: boss::Boss,
    secrets: secrets::Secrets,
    warp: runinfo::Warp,
    extra: runinfo::Extra,
    croesus: croesus::Croesus,
    gyro: gyro::Gyro,
    beams: beam::Beams,
    extras: extras::Extras,
    /// The "Odin" button last put on a pause menu.
    pause_button: Option<mod_api::ScreenWidgetId>,
    profit: profit::Profit,
    term_cache: terminals::Cache<ItemStack>,
    termui: termui::TermUi,
    leap_cache: leap::Cache<ItemStack>,
    kuudra: kuudra::Kuudra,
    tracker: vesuvius::Tracker,
    /// The reward chest the tracker last read.
    reward: Option<ItemStack>,
    /// Slot 31 of a reward chest as last read, `None` when it was empty.
    reward_slot: Option<ItemStack>,
    reward_fresh: fresh::Fresh<mod_api::MenuRef>,
    /// Marks of the Vesuvius list and the perk menu.
    vesuvius: croesus::Croesus,
    perks: croesus::Croesus,
    /// "Reset tracker" was tapped once.
    reset_armed: bool,
    /// The settings file could not be read: never write over it.
    read_only: bool,
    /// Writes the settings file away from the game thread.
    writer: Option<save::Writer>,
    /// The risky features are off, and these were on before.
    low_risk: bool,
    low_risk_prior: Vec<&'static str>,
    /// Said in chat once the player is there.
    warning: Option<String>,
    /// The player's own name and network id, read on ticks.
    own: Option<(String, u32)>,
    sim: termsim::Sim,
    map: Option<map::View>,
    map_marks: map::Map,
    /// The player's block, for commands.
    here: Option<[i32; 3]>,
    /// Play the alert sound on the next tick.
    chime: bool,
    /// Chat lines for the next tick.
    notes: Vec<String>,
    /// When "Starting in 1 second." came, for the 300 score time.
    started: Option<Instant>,
    /// Show the time the server has lost.
    lag_line: bool,
    /// Play the secret click sound on the next tick.
    secret_chime: bool,
    /// The dungeon or Kuudra run has ended: the next level starts afresh.
    run_over: bool,
    /// The hit areas mounted on the menu screen.
    mounted: Vec<[f32; 4]>,
    saves: timers::Invincibility,
    ticks_boss: timers::BossTimers,
    terminals: timers::Terminals,
    /// Room secrets from the action bar, and when they were last shown.
    room: Option<(u64, u64, Instant)>,
    alerts: Alerts,
    /// Set when a new best time needs saving.
    dirty: bool,
    ticks: u32,
    menu: Menu,
    /// The lobby last seen, kept across the blank moment of a server change.
    server: Option<String>,
    /// World markers kept from frame to frame.
    scene: draw::Scene,
    /// Each widget's lines, rebuilt on ticks rather than every frame.
    lines: Vec<Vec<ui::Line>>,
    /// Ticks until the menu opens: chat must close first.
    open_in: u8,
    save_path: Option<PathBuf>,
}

impl State {
    /// A passing notice; an important one pushes it out before the other way round.
    fn alert(&mut self, message: &str) {
        self.alerts.push(message, false, 2, Instant::now());
    }

    fn important(&mut self, message: &str, secs: u64) {
        self.alerts.push(message, true, secs, Instant::now());
    }

    /// Starts a frame of the world with the markers that stay put, which are
    /// drawn again only when what they show has changed.
    fn markers(&self, scene: &mut draw::Scene, eye: [f64; 3]) {
        let room = (self.location.island == Island::Dungeon).then(|| self.room()).flatten();
        let strong = room.and_then(|(name, frame)| self.secrets.strongest(name, frame, eye, self.world.aimed()));
        let mut key = DefaultHasher::new();
        self.world.marker_key(&mut key);
        if let Some((name, frame)) = room {
            self.secrets.marker_key(name, frame, strong, &mut key);
        }
        if scene.begin(self.world.config.style, self.world.config.colors, eye, key.finish()) {
            self.world.markers(&mut scene.lines);
            if let Some((name, frame)) = room {
                self.secrets.markers(name, frame, strong, &mut scene.lines);
            }
            scene.keep();
        }
    }

    fn refresh_hud(&mut self) {
        let room = self
            .room
            .filter(|(.., seen)| seen.elapsed() < Duration::from_secs(2))
            .map(|(found, max, _)| (found, max));
        if self.location.in_skyblock {
            self.stats.expire(Instant::now());
        } else {
            self.stats = Default::default();
        }
        let data = hud::Data {
            location: &self.location,
            stats: &self.stats,
            performance: &self.performance,
            gear: &self.gear,
            spring: &self.spring,
            splits: &self.splits,
            dungeon: &self.dungeon,
            saves: &self.saves,
            ticks: &self.ticks_boss,
            warp: self.warp.left(Instant::now()),
            gyro: self.gyro.left(Instant::now()),
            chests: self.croesus.chests,
            room,
            alerts: &self.alerts,
            // The map's title has the count too.
            room_box: self.ui.enabled("room") || self.map.is_some(),
            kuudra: &self.kuudra,
            tracker: &self.tracker.shown,
        };
        self.lines = ui::names()
            .map(|n| if self.ui.enabled(n) { hud::lines(n, &data) } else { Vec::new() })
            .collect();
        if self.location.island == Island::Dungeon && self.ui.enabled("ticks") {
            if let Some(i) = ui::names().position(|n| n == "ticks") {
                let server = self.performance.tps.server(Instant::now());
                self.lines[i].extend(self.boss.lines(server));
                self.lines[i].extend(self.solvers.lines(server));
                let lost = self.performance.tps.lost();
                if self.lag_line && lost >= 0.1 {
                    self.lines[i].extend(ui::pair("Server lag", format!("{lost:.1}s")));
                }
            }
        }
    }

    fn draw(&mut self, draw: &mut dyn mod_api::DrawContext) {
        // Alerts come and go between the ticks that rebuild the other boxes.
        let now = Instant::now();
        let changed = self.alerts.update(now);
        if let Some(lines) = self.lines.get_mut(ui::ALERT).filter(|_| changed) {
            *lines = if self.ui.enabled("alert") { hud::alert_lines(&self.alerts) } else { Vec::new() };
        }
        self.ui.fade = self.alerts.fade(now);
        let share = |v: Option<(u64, u64)>| v.map(|(now, most)| now as f32 / most.max(1) as f32);
        self.ui.bars = [share(self.stats.health), share(self.stats.mana)];
        self.ui.render(draw, &self.lines, self.map.as_ref());
    }

    /// What the open menu tab lists.
    fn rows(&self) -> Vec<Row> {
        let switch = |label: &str, on, action| Row {
            label: label.into(),
            on: Some(on),
            action: Some(action),
            locked: self.low_risk
                && menu::switch_name(action).is_some_and(|n| self.low_risk_prior.contains(&n)),
            ..Row::default()
        };
        let plain = |label: String| Row { label, ..Row::default() };
        let button = |label: String, action| Row { label, action: Some(action), ..Row::default() };
        let stepper = |label: &str, value: String, down: Option<Action>, up: Option<Action>| Row {
            label: label.into(),
            stepper: Some((value, down, up)),
            ..Row::default()
        };
        let widgets = |list: &[(&'static str, &str)]| -> Vec<Row> {
            list.iter()
                .map(|&(name, label)| switch(label, self.ui.enabled(name), Action::Widget(name)))
                .collect()
        };
        match self.menu.tab {
            Tab::Hud => {
                let style = self.ui.style;
                let size = style.size;
                let mut rows = widgets(&menu::HUD);
                rows.push(Row { label: "Style".into(), heading: true, ..Row::default() });
                rows.push(switch("Stat bars", style.bars, Action::Bars));
                rows.push(button(format!("Colour: {}", ui::ACCENTS[style.accent].0), Action::Accent));
                rows.push(button(format!("Backdrop: {}", ui::BACKDROPS[style.backdrop].0), Action::Backdrop));
                rows.push(stepper(
                    "Text size",
                    ui::SIZES[size].0.into(),
                    (size > 0).then_some(Action::TextSize(false)),
                    (size + 1 < ui::SIZES.len()).then_some(Action::TextSize(true)),
                ));
                rows
            }
            Tab::Dungeon => {
                let mut rows = widgets(&menu::DUNGEON);
                rows.push(switch("Secrets on map", self.map_marks.secrets, Action::Map("map-secrets")));
                rows.push(switch("Teammate letters", self.map_marks.names, Action::Map("map-names")));
                rows.push(switch("Room clear alert", self.map_marks.clear_alert, Action::Map("room-clear")));
                rows.push(button(format!("Map arrow: {}", self.map_marks.arrow.name()), Action::MapArrow));
                rows.push(switch("Paul +10", self.dungeon.paul, Action::Paul));
                rows.push(button("Terminal sim".into(), Action::Sim));
                rows
            }
            Tab::World => {
                let c = self.world.config;
                let on = [
                    c.mobs, c.doors, c.all_doors, c.secrets, c.ether, c.party, c.terracotta, c.mimic,
                    c.spring_box,
                ];
                std::iter::once(switch("Low-risk mode", self.low_risk, Action::LowRisk))
                    .chain([
                        button(format!("Marker style: {}", c.style_name()), Action::MarkerStyle),
                        button(format!("Marker colours: {}", c.colors_name()), Action::MarkerColors),
                    ])
                    .chain(menu::WORLD.iter().zip(on).map(|(&(name, label), on)| switch(label, on, Action::World(name))))
                    .collect()
            }
            Tab::Solve => {
                let mut rows = Vec::new();
                for (title, names) in GROUPS {
                    rows.push(Row { label: title.into(), heading: true, ..Row::default() });
                    for (name, label) in names.iter().filter_map(|n| SOLVE.iter().find(|s| s.0 == *n)) {
                        let c = self.termui.config;
                        let label = if *name == "term-gui" && !c.term_gui { "Terminal look: Overlay" } else { label };
                        rows.push(switch(label, self.solver_on(name), Action::Solver(name)));
                        if *name == "term-gui" {
                            let size = usize::from(c.size);
                            let down = (size > 0).then_some(Action::TermSize(false));
                            let up = (size + 1 < clicks::SIZES.len()).then_some(Action::TermSize(true));
                            rows.push(stepper("Terminal size", clicks::SIZES[size].0.into(), down, up));
                        }
                        if *name == "block-start" && c.block_start {
                            let down = (c.starts > 1).then_some(Action::StartClicks(false));
                            let up = (c.starts < 10).then_some(Action::StartClicks(true));
                            rows.push(stepper("Max start clicks", c.starts.to_string(), down, up));
                        }
                    }
                }
                rows
            }
            Tab::Waypoints => {
                let list = self.world.list();
                if list.is_empty() {
                    return vec![plain("No points here".into())];
                }
                list.into_iter()
                    .map(|(n, text)| button(format!("{text}  [X]"), Action::Remove(n)))
                    .collect()
            }
            Tab::Times if self.splits.bests.is_empty() => vec![plain("No best times yet".into())],
            Tab::Times => self
                .splits
                .bests
                .iter()
                .map(|(k, v)| plain(format!("{k}: {}", splits::time(*v))))
                .collect(),
            Tab::More => {
                let mut rows: Vec<Row> = extras::SWITCHES
                    .iter()
                    .map(|&(name, label)| {
                        let unnamed = name == "own-name" && self.extras.name.is_empty();
                        let label = if unnamed { "Name: /odin name" } else { label };
                        switch(label, self.extras.on(name), Action::Extra(name))
                    })
                    .collect();
                rows.push(stepper(
                    "Hide range",
                    self.extras.range_label(),
                    self.extras.next_range(false).map(|_| Action::Range(false)),
                    self.extras.next_range(true).map(|_| Action::Range(true)),
                ));
                let size = self.extras.item_size;
                rows.push(stepper(
                    "Held item size",
                    format!("{size}%"),
                    (size > helditem::MIN).then_some(Action::ItemSize(false)),
                    (size < helditem::MAX).then_some(Action::ItemSize(true)),
                ));
                rows
            }
            Tab::Party => {
                let mut rows = Vec::new();
                for (title, names) in PARTY_GROUPS {
                    rows.push(Row { label: title.into(), heading: true, ..Row::default() });
                    for name in names {
                        if let Some(&(name, label, _)) = announce::SWITCHES.iter().find(|s| s.0 == *name) {
                            let mut row = switch(label, self.announce.on(name), Action::Announce(name));
                            if name != "a-send" && !self.announce.on("a-send") {
                                row.needs = Some("Needs Send messages:");
                            }
                            rows.push(row);
                        } else if let Some(&(name, label, _)) = actions::SWITCHES.iter().find(|s| s.0 == *name) {
                            let mut row = switch(label, self.actions.on(name), Action::Party(name));
                            if name != "p-act" && !self.actions.on("p-act") {
                                row.needs = Some("Needs Party actions:");
                            }
                            rows.push(row);
                        }
                    }
                    let (delay, level) = (self.actions.delay, self.actions.level);
                    match title {
                        "Requeue" => rows.push(stepper(
                            "Requeue delay",
                            format!("{delay}s"),
                            (delay > 0).then_some(Action::Delay(-1)),
                            (delay < actions::MAX_DELAY).then_some(Action::Delay(1)),
                        )),
                        "Auto kick" => {
                            rows.push(stepper(
                                "Min level",
                                level.to_string(),
                                (level > 0).then_some(Action::Level(-1)),
                                (level < actions::MAX_LEVEL).then_some(Action::Level(1)),
                            ));
                            rows.push(button(format!("Clear kicked ({})", self.actions.kicked.len()), Action::ClearKicked));
                        }
                        _ => {}
                    }
                }
                rows
            }
            Tab::Kuudra => {
                let mut rows = Vec::new();
                for (title, names) in KUUDRA_GROUPS {
                    rows.push(Row { label: title.into(), heading: true, ..Row::default() });
                    for name in names {
                        if let Some(&(name, label)) = menu::KUUDRA.iter().find(|w| w.0 == *name) {
                            rows.push(switch(label, self.ui.enabled(name), Action::Widget(name)));
                        } else if let Some(&(name, label, _)) = kuudra::SWITCHES.iter().find(|s| s.0 == *name) {
                            rows.push(switch(label, self.kuudra.on(name), Action::Kuudra(name)));
                        }
                    }
                }
                let label = if self.reset_armed { "Tap again to reset" } else { "Reset tracker" };
                rows.push(button(label.into(), Action::KuudraReset));
                rows
            }
        }
    }

    fn draw_screen(&mut self, draw: &mut dyn mod_api::DrawContext, mouse: [f32; 2]) {
        let size = draw.size();
        if self.ui.editing {
            self.draw(draw);
            let selected = self.ui.selected();
            // The bar stays put under a held box: moving it would remount the
            // widgets and end the drag.
            let low = if self.ui.dragging() {
                self.menu.low
            } else {
                selected.and_then(|(_, rect)| rect).is_some_and(|r| menu::bar_goes_up(size, r))
            };
            let label = selected.map(|(name, _)| menu::label(name));
            self.menu.editor(size, label, low, self.ui.can_undo());
        } else if self.sim.active {
            let c = self.termui.config;
            let (panel, buttons) = self.sim.layout(size, c.term_gui.then(|| c.cell()));
            self.menu.show(panel, buttons);
        } else {
            let rows = self.rows();
            self.menu.layout(size, rows);
        }
        self.menu.draw(draw, self.ui.editing, mouse, self.ui.style.color());
    }

    /// A tap on the mod's screen. True when the screen should close.
    fn tap(&mut self, point: [f32; 2]) -> bool {
        // A release that never came must not leave a box held.
        self.ui.release();
        let Some(action) = self.menu.press(point) else {
            if self.ui.editing {
                self.ui.press(point);
            }
            return false;
        };
        let armed = std::mem::take(&mut self.reset_armed);
        match action {
            Action::Party(name) => {
                let on = !self.actions.on(name);
                self.actions.set(name, on, &mut self.announce.outbox);
                self.dirty = true;
            }
            Action::Delay(by) => {
                self.actions.step_delay(by);
                self.dirty = true;
            }
            Action::Level(by) => {
                self.actions.step_level(by);
                self.dirty = true;
            }
            Action::ClearKicked => self.actions.kicked.clear(),
            Action::Announce(name) => {
                self.announce.toggle(name);
                self.dirty = true;
            }
            Action::Kuudra(name) => {
                self.kuudra.toggle(name);
                self.perks.forget();
                self.dirty = true;
            }
            Action::KuudraReset if armed => self.tracker.reset(),
            Action::KuudraReset => self.reset_armed = true,
            Action::Tab(tab) => self.menu.switch(tab),
            Action::Page(by) => self.menu.turn(by),
            Action::Widget(name) => {
                let _ = self.ui.toggle(name);
            }
            Action::World(name) => {
                self.world.toggle(name);
            }
            Action::Solver(name) => {
                if let Some(flag) = self.flag(name) {
                    *flag = !*flag;
                    self.solvers.dirty = true;
                }
            }
            Action::NextBox => self.ui.select_next(),
            Action::Extra(name) => {
                self.extras.toggle(name);
                self.dirty = true;
            }
            Action::Range(up) => {
                self.extras.step_range(up);
                self.dirty = true;
            }
            Action::ItemSize(up) => {
                self.extras.step_item_size(up);
                self.dirty = true;
            }
            Action::TextSize(up) => {
                let size = self.ui.style.size;
                self.ui.style.size = if up { (size + 1).min(ui::SIZES.len() - 1) } else { size.saturating_sub(1) };
                self.ui.dirty = true;
            }
            Action::Accent => {
                self.ui.style.accent = (self.ui.style.accent + 1) % ui::ACCENTS.len();
                self.ui.dirty = true;
            }
            Action::Backdrop => {
                self.ui.style.backdrop = (self.ui.style.backdrop + 1) % ui::BACKDROPS.len();
                self.ui.dirty = true;
            }
            Action::MarkerStyle => {
                self.world.config.next_style();
                self.world.dirty = true;
            }
            Action::MarkerColors => {
                self.world.config.next_colors();
                self.world.dirty = true;
            }
            Action::MapArrow => {
                self.map_marks.arrow = self.map_marks.arrow.next();
                self.dirty = true;
            }
            Action::Map(name) => {
                if let Some(flag) = self.map_marks.flag(name) {
                    *flag = !*flag;
                    self.dirty = true;
                }
            }
            Action::Bars => {
                self.ui.style.bars = !self.ui.style.bars;
                self.ui.dirty = true;
            }
            Action::Undo => self.ui.undo(),
            Action::Idle => {}
            Action::TermSize(up) => {
                self.termui.config.step_size(up);
                self.dirty = true;
            }
            Action::StartClicks(up) => {
                self.termui.config.step(up);
                self.dirty = true;
            }
            Action::Paul => {
                self.dungeon.paul = !self.dungeon.paul;
                self.dirty = true;
            }
            Action::SaveSpot => {
                self.world.save_here();
            }
            Action::Remove(n) => {
                self.world.remove(n);
            }
            Action::EditHud => self.ui.start_editing(),
            Action::Done => self.ui.stop_editing(),
            Action::Nudge(dx, dy) => self.ui.nudge(dx, dy, 0.0),
            Action::Scale(by) => self.ui.nudge(0.0, 0.0, by),
            Action::Hide => self.ui.hide_selected(),
            Action::Reset => self.reset_hud(),
            Action::LowRisk => self.set_low_risk(!self.low_risk),
            Action::Sim => {
                self.sim.open(None);
            }
            Action::SimStart(index) => self.sim.start(index),
            Action::SimSlot(slot) => {
                self.sim.click(slot, Instant::now());
                self.dirty |= std::mem::take(&mut self.sim.dirty);
            }
            Action::SimBack => {
                if !self.sim.back() {
                    self.sim.close();
                }
            }
            Action::Close => {
                self.sim.close();
                return true;
            }
        }
        self.keep_low_risk();
        self.refresh_hud();
        false
    }

    fn flag(&mut self, name: &str) -> Option<&mut bool> {
        let (p, b) = (&mut self.puzzles.config, &mut self.boss.config);
        let c = &mut self.termui.config;
        Some(match name {
            "term-gui" => &mut c.term_gui,
            "block-terms" => &mut c.block_terms,
            "block-align" => &mut c.block_align,
            "block-simon" => &mut c.block_simon,
            "block-start" => &mut c.block_start,
            "boulder" => &mut p.boulder,
            "icefill" => &mut p.icefill,
            "beams" => &mut p.beams,
            "water" => &mut p.water,
            "tpmaze" => &mut p.tpmaze,
            "tictactoe" => &mut p.tictactoe,
            "icepath" => &mut p.icepath,
            "water-opt" => &mut p.water_opt,
            "ice-opt" => &mut p.ice_opt,
            "inactive" => &mut b.inactive,
            "align" => &mut b.align,
            "bear" => &mut b.bear,
            "dragons" => &mut b.dragons,
            "relics" => &mut b.relics,
            "camp" => &mut b.camp,
            "terms" => &mut b.terms,
            "waypoints" => &mut self.secrets.on,
            "croesus" => &mut self.croesus.on,
            "gyro" => &mut self.gyro.on,
            "beam" => &mut self.beams.on,
            "route" => &mut self.secrets.route,
            "trapped" => &mut self.secrets.trapped_on,
            "chime" => &mut self.world.config.chime,
            "leap" => &mut self.leap.0,
            "lag-lost" => &mut self.lag_line,
            "plain-names" => &mut self.world.config.plain_names,
            _ => return self.solvers.config.flag(name),
        })
    }

    fn solver_on(&self, name: &str) -> bool {
        let (p, b) = (self.puzzles.config, self.boss.config);
        let c = self.termui.config;
        match name {
            "term-gui" => c.term_gui,
            "block-terms" => c.block_terms,
            "block-align" => c.block_align,
            "block-simon" => c.block_simon,
            "block-start" => c.block_start,
            "boulder" => p.boulder,
            "icefill" => p.icefill,
            "beams" => p.beams,
            "water" => p.water,
            "tpmaze" => p.tpmaze,
            "tictactoe" => p.tictactoe,
            "icepath" => p.icepath,
            "water-opt" => p.water_opt,
            "ice-opt" => p.ice_opt,
            "inactive" => b.inactive,
            "align" => b.align,
            "bear" => b.bear,
            "dragons" => b.dragons,
            "relics" => b.relics,
            "camp" => b.camp,
            "terms" => b.terms,
            "waypoints" => self.secrets.on,
            "croesus" => self.croesus.on,
            "gyro" => self.gyro.on,
            "beam" => self.beams.on,
            "route" => self.secrets.route,
            "trapped" => self.secrets.trapped_on,
            "chime" => self.world.config.chime,
            "leap" => self.leap.0,
            "lag-lost" => self.lag_line,
            "plain-names" => self.world.config.plain_names,
            _ => self.solvers.config.on(name),
        }
    }

    fn is_on(&mut self, switch: Action) -> bool {
        match switch {
            Action::Widget(name) => self.ui.enabled(name),
            Action::World(name) => self.world.flag(name).is_some_and(|f| *f),
            Action::Solver(name) => self.solver_on(name),
            Action::Extra(name) => self.extras.on(name),
            Action::Kuudra(name) => self.kuudra.on(name),
            Action::Announce(name) => self.announce.on(name),
            Action::Party(name) => self.actions.on(name),
            Action::Map(name) => self.map_marks.flag(name).is_some_and(|f| *f),
            _ => false,
        }
    }

    fn set(&mut self, switch: Action, on: bool) {
        if self.is_on(switch) == on {
            return;
        }
        match switch {
            Action::Widget(name) => {
                let _ = self.ui.toggle(name);
            }
            Action::World(name) => {
                self.world.toggle(name);
            }
            Action::Solver(name) => {
                if let Some(flag) = self.flag(name) {
                    *flag = on;
                }
            }
            Action::Extra(name) => {
                self.extras.toggle(name);
            }
            Action::Kuudra(name) => self.kuudra.toggle(name),
            // Switching off also drops whatever was waiting to be sent.
            Action::Announce(name) => self.announce.set(name, on),
            Action::Party(name) => self.actions.set(name, on, &mut self.announce.outbox),
            Action::Map(name) => {
                if let Some(flag) = self.map_marks.flag(name) {
                    *flag = on;
                }
            }
            _ => {}
        }
        self.dirty = true;
    }

    fn set_low_risk(&mut self, on: bool) {
        if on {
            let were: Vec<Action> = RISKY.into_iter().filter(|&a| self.is_on(a)).collect();
            self.low_risk_prior = were.iter().filter_map(|&a| menu::switch_name(a)).collect();
            for switch in were {
                self.set(switch, false);
            }
        } else {
            for name in std::mem::take(&mut self.low_risk_prior) {
                if let Some(switch) = RISKY.into_iter().find(|&a| menu::switch_name(a) == Some(name)) {
                    self.set(switch, true);
                }
            }
        }
        self.low_risk = on;
        self.dirty = true;
    }

    /// Switching a risky feature back on by hand ends the mode, restoring nothing.
    fn keep_low_risk(&mut self) {
        if self.low_risk && RISKY.into_iter().any(|a| self.is_on(a)) {
            self.low_risk = false;
            self.low_risk_prior.clear();
            self.dirty = true;
        }
    }

    /// A layout reset is not a wish for the map back in low-risk mode.
    fn reset_hud(&mut self) {
        self.ui.reset();
        if self.low_risk {
            self.set(Action::Widget("map"), false);
        }
    }

    /// The clock the puzzles are timed by.
    fn puzzle_time(&self) -> Instant {
        self.performance.tps.server(Instant::now())
    }

    /// The recognised room the player is in, once its facing is known.
    fn room(&self) -> Option<(&'static str, scan::Frame)> {
        self.scan.room().filter(|_| !self.dungeon.in_boss).and_then(|r| r.frame.map(|f| (r.def.name, f)))
    }

    /// Room scanning, the map and everything that depends on the room.
    fn tick_rooms(&mut self, host: &dyn ClientHost, players: &players::Players) {
        let Some(player) = host.local_player() else { return };
        let entity = player.entity();
        let (Some(at), Some(level)) = (entity.position_at(host, 1.0), entity.level(host)) else { return };
        self.here = Some(at.map(|v| v.floor() as i32));
        let clearing = !self.dungeon.in_boss;
        if clearing && self.ticks % 5 == 4 {
            self.scan.tick(host, level, at);
        }
        if clearing {
            self.world.fairy = self.scan.fairy();
        }
        let room = self.room();
        self.solvers.room = room;
        let finished = |name: &str| self.dungeon.puzzles.iter().any(|p| p.name == name && p.mark == '✔');
        self.puzzles.water_done = finished("Water Board");
        if finished("Creeper Beams") {
            self.puzzles.beams_solved();
        }
        let now = self.puzzle_time();
        self.puzzles.tick(host, level, room, self.ticks.wrapping_add(7), now);
        if let Some((name, why)) = self.puzzles.trouble(now) {
            // Not for a puzzle that is over anyway.
            if !self.dungeon.puzzles.iter().any(|p| p.name == name && matches!(p.mark, '✔' | '✖')) {
                self.alert(&format!("{name}: {why}"));
            }
        }
        if let Some(turn) = entity.rotation(host) {
            self.puzzles.follow(at, turn);
        }
        self.secrets.follow(at);
        let own = self.own.as_ref().map(|o| o.0.as_str());
        if let Some((name, frame)) = room.filter(|_| !secrets::ghost(&self.dungeon.team, own)) {
            self.secrets.near(name, frame, at, |pos| {
                let block = level.block_state(host, pos).and_then(|s| s.block().id(host));
                block.is_some_and(|id| !world::secret_block(id))
            });
        }
        if self.ticks % 10 == 1 {
            let mimic = !self.dungeon.mimic && matches!(self.dungeon.floor.as_str(), "F6" | "F7" | "M6" | "M7");
            self.secrets.find_trapped(room.filter(|_| mimic), |pos| {
                level.block_state(host, pos).and_then(|s| s.block().id(host)) == Some("minecraft:trapped_chest")
            });
        }
        let now = boss::Now {
            server: self.performance.tps.server(Instant::now()),
            at,
            floor: &self.dungeon.floor,
            in_boss: self.dungeon.in_boss,
            blood: self.scan.room().is_some_and(|r| r.def.kind == "BLOOD"),
            ninth: &self.gear.ninth.id,
            ticks: self.ticks,
        };
        if let Some(message) = self.boss.tick(host, level, &now) {
            self.important(&message, 2);
            self.chime = true;
        }
        if self.ticks % 10 == 0 && clearing && self.map_on() {
            let own = self.own.as_ref().map_or("", |o| o.0.as_str());
            self.map_marks.find(host, players.entities(), &self.dungeon.team, own);
        }
        if self.ticks % 4 == 0 {
            let yaw = entity.rotation(host).map_or(0.0, |r| r[0]);
            let found = self
                .room
                .filter(|(.., seen)| seen.elapsed() < Duration::from_secs(2))
                .map(|(found, max, _)| (found, max));
            self.map = None;
            if !self.map_on() {
                self.map_marks.pause();
            } else if clearing && !self.scan.rooms.is_empty() {
                let own = self.own.as_ref().map_or("", |o| o.0.as_str());
                let mates = self.map_marks.mates(host, &self.dungeon.team, own, self.ticks);
                let cell_room = |p: [f64; 3]| rooms::cell(p[0], p[2]).and_then(|c| self.scan.at(c));
                let seen: Vec<Option<usize>> = mates.iter().map(|m| m.at.and_then(cell_room)).collect();
                let stars = self.world.starred(host).into_iter();
                let starred: Vec<map::Star> =
                    stars.filter_map(|(id, at)| Some(map::Star { id, room: cell_room(at)?, at })).collect();
                let facts = map::Facts {
                    ticks: self.ticks,
                    puzzles: &self.dungeon.puzzles,
                    blood_done: self.dungeon.watcher_done(),
                    percent: self.dungeon.cleared_percent,
                    here: cell_room(at),
                    at,
                    secrets: found,
                    mates: &seen,
                    starred: &starred,
                    completed: self.dungeon.completed_rooms,
                };
                self.map_marks.update(&mut self.scan, &facts);
                if self.ui.enabled("map") {
                    let floor = &self.dungeon.floor;
                    self.map = Some(self.map_marks.view(&self.scan, floor, at, yaw, found, &mates));
                }
                if let Some(message) = self.map_marks.message.take().filter(|_| self.map_marks.clear_alert) {
                    self.alert(message);
                }
            }
        }
    }

    /// The map is followed for its box and for the room clear alert.
    fn map_on(&self) -> bool {
        self.ui.enabled("map") || self.map_marks.clear_alert
    }

    /// `/odin room`: what the mod knows about this room, for bug reports.
    fn describe_room(&self) -> Vec<Text> {
        // The scanner stops in the boss fight: its last room is not this one.
        if self.dungeon.in_boss {
            return vec![prefixed("In the boss fight: no room here", "gray")];
        }
        // In an unrecognised cell the last room is still held: report the cell.
        let Some((_, room)) = self.scan.here_room().filter(|_| self.scan.unknown.is_none()) else {
            let core = self.scan.unknown.map_or("-".into(), |c| c.to_string());
            return vec![prefixed(&format!("Room not recognised (signature {core})"), "red")];
        };
        let mut lines = vec![prefixed(&format!("{} ({}, {})", room.def.name, room.def.kind, room.def.shape), "white")];
        lines.push(match (room.frame, self.here) {
            (Some(f), Some(here)) => {
                let [x, y, z] = f.relative(here);
                prefixed(&format!("Facing {:?}, you are at {x} {y} {z} in the room", f.rotation), "gray")
            }
            _ => prefixed("Facing not known yet", "gray"),
        });
        lines.extend(self.puzzles.status().or_else(|| self.solvers.status()).map(|s| prefixed(&s, "gray")));
        lines
    }

    /// `/odin secret ...`
    fn secret(&mut self, args: &str) -> Vec<Text> {
        let (word, label) = args.split_once(' ').unwrap_or((args, ""));
        if word == "import" {
            let Some(folder) = self.save_path.as_ref().and_then(|p| p.parent()) else { return Vec::new() };
            let lines = self.secrets.import_files(folder, label.trim());
            return lines.iter().map(|(ok, line)| prefixed(line, if *ok { "green" } else { "red" })).collect();
        }
        if args == "clear all" {
            self.secrets.clear_all();
            return vec![prefixed("Cleared every room", "green")];
        }
        const USAGE: &str = "/odin secret add [label] | remove | clear [all] | import [file name]";
        if !matches!(word, "add" | "remove") && !(word == "clear" && label.is_empty()) {
            return vec![prefixed(USAGE, "red")];
        }
        // The last room is still held in one not known yet: do not edit that.
        let here = self.here.filter(|&h| !self.scan.elsewhere(h));
        let (Some((room, frame)), Some(here)) = (self.room(), here) else {
            return vec![prefixed("This room is not recognised yet.", "red")];
        };
        let text = match word {
            "add" => {
                let (at, what) = match self.secrets.recent_click(room, frame) {
                    Some(at) => (at, "the block you clicked"),
                    None => (here, "where you stand"),
                };
                let count = self.secrets.add(room, frame, at, label);
                format!("Saved {what} in {room} ({count} there)")
            }
            "remove" => match self.secrets.remove(room, frame, here) {
                Some(what) => format!("Removed from {room}: {what}"),
                None => format!("No points in {room}"),
            },
            _ => {
                self.secrets.clear(room);
                format!("Cleared {room}")
            }
        };
        vec![prefixed(&text, "green")]
    }

    fn save(&mut self) {
        if !(self.ui.dirty || self.dirty || self.world.dirty || self.solvers.dirty || self.secrets.dirty || self.tracker.dirty) {
            return;
        }
        if let Some(path) = self.save_path.as_ref().filter(|_| !self.read_only) {
            // A failed write keeps the old file and is reported on a tick.
            let paul = format!("paul\t{}\n", self.dungeon.paul);
            let data = self.ui.serialize() + &self.splits.serialize() + &self.world.serialize() + &self.solvers.serialize() + &paul
                + &self.flags() + &self.termui.config.serialize() + &self.secrets.serialize()
                + &self.sim.serialize()
                + &self.map_marks.serialize()
                + &self.extras.serialize()
                + &self.kuudra.serialize() + &self.tracker.serialize()
                + &self.announce.serialize() + &self.actions.serialize()
                + &format!("lowrisk\t{}\t{}\n", self.low_risk, self.low_risk_prior.join(","));
            self.writer.get_or_insert_with(|| save::Writer::new(path.clone())).send(data);
        }
        self.ui.dirty = false;
        self.dirty = false;
        self.world.dirty = false;
        self.solvers.dirty = false;
        self.secrets.dirty = false;
        self.tracker.dirty = false;
    }

    /// Loads the settings file and remembers where to write them.
    fn open(&mut self, path: PathBuf) {
        match save::read(&path) {
            save::Loaded::Data(data) => self.load(&data),
            save::Loaded::New => {}
            save::Loaded::Broken(error) => {
                self.read_only = true;
                self.warning = Some(format!(
                    "Could not read {SAVE_FILE} ({error}). Settings are not saved until this is fixed; \
                     {SAVE_FILE}.bak holds the last good copy."
                ));
            }
        }
        // Read now rather than on first use, which is often a chest opening.
        if let Some(folder) = path.parent() {
            let _ = self.profit.load(folder);
        }
        self.save_path = Some(path);
    }

    /// Writes what is left and waits for it: the game is closing.
    fn close(&mut self) {
        self.save();
        self.writer = None;
    }

    /// The switches this file saves, one per line.
    fn flags(&self) -> String {
        SOLVE[solvers::LIST.len()..].iter().map(|(n, _)| format!("flag\t{n}\t{}\n", self.solver_on(n))).collect()
    }

    /// Forgets everything tied to the server just left.
    fn leave_server(&mut self) {
        self.splits.clear();
        self.spring = Default::default();
        self.performance.tps = Default::default();
        self.dungeon.reset();
        self.world.leave();
        self.solvers.leave();
        self.scan = Default::default();
        self.puzzles.leave();
        self.boss.leave();
        self.secrets.leave();
        self.extra = Default::default();
        self.gyro.reset();
        self.beams.clear();
        self.map = None;
        self.map_marks.reset();
        self.saves = Default::default();
        self.ticks_boss = Default::default();
        self.terminals = Default::default();
        self.termui.leave();
        self.room = None;
        self.stats = Default::default();
        self.kuudra.leave();
        self.tracker.open = None;
        self.reward = None;
        self.reward_slot = None;
        self.reward_fresh.forget();
        self.vesuvius.forget();
        self.perks.forget();
        self.started = None;
        self.notes.clear();
        self.announce.new_run();
        self.actions.leave();
        self.alerts = Alerts::default();
        self.chime = false;
        self.secret_chime = false;
        self.run_over = false;
    }

    /// A level change after the end of a run forgets it. One in the middle of a
    /// run is a rejoin, which keeps what is known.
    fn end_run(&mut self) {
        if std::mem::take(&mut self.run_over) {
            self.leave_server();
        }
    }

    /// A secret taken without a click: a bat killed or an item picked up.
    fn picked(&mut self, at: [f64; 3], reach: i32) {
        if self.location.island != Island::Dungeon {
            return;
        }
        // No room in the boss fight.
        let Some((room, frame)) = self.room() else { return };
        let at = at.map(|v| v.floor() as i32);
        if self.secrets.picked(room, frame, at, reach) && self.world.config.chime {
            self.secret_chime = true;
        }
    }

    fn load(&mut self, data: &str) {
        self.ui.load(data);
        self.splits.load(data);
        self.world.load(data);
        self.solvers.load(data);
        self.secrets.load(data);
        self.sim.load(data);
        self.map_marks.load(data);
        self.extras.load(data);
        self.kuudra.load(data);
        self.termui.config.load(data);
        self.tracker.load(data);
        self.announce.load(data);
        self.actions.load(data);
        for line in data.lines() {
            if let Some((name, on)) = line.strip_prefix("flag\t").and_then(|l| l.split_once('\t')) {
                if let Some(flag) = self.flag(name) {
                    *flag = on == "true";
                }
            }
        }
        self.dungeon.paul = data.lines().any(|l| l == "paul\ttrue");
        if let Some((on, prior)) = data.lines().find_map(|l| l.strip_prefix("lowrisk\t")?.split_once('\t')) {
            self.low_risk = on == "true";
            self.low_risk_prior = prior
                .split(',')
                .filter_map(|name| RISKY.into_iter().filter_map(menu::switch_name).find(|&n| n == name))
                .collect();
            // 0.9.4's one party message was on before low-risk mode.
            if prior.split(',').any(|n| n == "mimic-party") && !data.contains("announce\t") {
                for (name, ..) in announce::SWITCHES {
                    self.announce.set(name, name == "a-mimic");
                }
                self.low_risk_prior.push("a-send");
            }
        }
        // A file from before a switch existed has it on by default.
        if self.low_risk {
            for switch in RISKY {
                if self.is_on(switch) {
                    self.low_risk_prior.extend(menu::switch_name(switch));
                    self.set(switch, false);
                }
            }
        }
    }

    /// Resets the run when the lobby changes. The scoreboard is blank while
    /// changing servers, so compare with the last lobby that was seen.
    fn see_lobby(&mut self) {
        let Some(lobby) = self.location.lobby.clone() else { return };
        if self.server.as_ref().is_some_and(|old| *old != lobby) {
            self.leave_server();
        }
        self.server = Some(lobby);
    }

    /// The unclaimed chest count, from the tab list in a dungeon or its hub.
    fn read_chests(&mut self) {
        if !matches!(self.location.island, Island::Dungeon | Island::DungeonHub) {
            return;
        }
        if self.croesus.tab(&self.snapshot.tab) && self.ui.enabled("chests") {
            self.alert("Chest limit reached!");
            self.chime = true;
        }
    }

    /// Feeds the polled tab list and sidebar into the dungeon state.
    fn read_dungeon(&mut self) {
        if self.location.island != Island::Dungeon {
            return;
        }
        if let Some(floor) = &self.location.floor {
            self.dungeon.floor.clone_from(floor);
        }
        for line in &self.snapshot.tab {
            self.dungeon.tab_line(&text::strip_codes(line));
        }
        for line in &self.snapshot.sidebar {
            self.dungeon.sidebar_line(&text::strip_codes(line));
        }
        self.dungeon.footer(&text::strip_codes(&self.snapshot.footer));
        if let Some(mark) = self.dungeon.score_alert() {
            self.alert(&format!("{mark} Score!"));
            self.chime = true;
            if let Some(started) = self.started.filter(|_| self.ui.enabled("score")) {
                let secs = started.elapsed().as_secs();
                self.notes.push(format!("{mark} score reached in {}:{:02}", secs / 60, secs % 60));
            }
        }
    }

    /// Who is in the party, and the actions that follow from a line.
    fn party_actions(&mut self, message: &str) -> Vec<Text> {
        let own = self.own.as_ref().map_or("", |o| o.0.as_str());
        let change = self.party.chat(message, own);
        if !self.location.in_skyblock {
            return Vec::new();
        }
        let (island, outbox) = (self.location.island, &mut self.announce.outbox);
        let notes = self.actions.chat(message, &change, &mut self.party, own, island, outbox, Instant::now());
        notes.into_iter().map(note_line).collect()
    }

    /// Party messages and commands. Run before `chat`, which marks the prince dead.
    fn party_chat(&mut self, message: &str) -> Vec<Text> {
        let now = Instant::now();
        let own = self.own.as_ref().map_or("", |o| o.0.as_str());
        let commands = self.actions.help(&self.party, own);
        let about = announce::About {
            commands: &commands,
            island: self.location.island,
            clearing: self.location.island == Island::Dungeon && !self.dungeon.in_boss,
            prince_dead: self.dungeon.prince,
            own: self.own.as_ref().map_or("", |o| o.0.as_str()),
            ping: self.performance.ping,
            tps: self.performance.tps.read(now),
            fps: self.performance.fps,
            holding: &self.gear.held.name,
        };
        let heard = self.announce.chat(message, &about, now);
        if let Some(alert) = heard.alert {
            self.alert(alert);
            self.chime = true;
        }
        heard.lines.iter().map(|line| prefixed(line, "gold")).collect()
    }

    /// A server chat line. Returns what to add to chat.
    fn chat(&mut self, message: &str) -> Vec<Text> {
        let now = Instant::now();
        self.warp.chat(message, now);
        self.secrets.chat(message);
        if message == "Starting in 1 second." {
            // A second start: the new run is on a server with the same name.
            if self.started.is_some() {
                self.leave_server();
            }
            self.started = Some(now);
            let run = matches!(self.location.island, Island::Dungeon | Island::Kuudra);
            if let Some(floor) = self.location.floor.clone().filter(|_| run) {
                self.splits.start(&floor);
            }
            return Vec::new();
        }
        let line = message.trim();
        // The indent tells the server's header from a player's chat.
        if ((message.starts_with(' ') && line == "> EXTRA STATS <") || line.starts_with("☠ Defeated "))
            && matches!(self.location.island, Island::Dungeon | Island::Kuudra)
        {
            self.run_over = true;
        }
        if items::rag_cancelled(message) {
            self.alert("Ragnarock cancelled!");
            self.chime = true;
        }
        let server = self.performance.tps.server(now);
        if let Some(name) = self.saves.chat(message, &self.gear.head.lore, server) {
            self.alert(&format!("{name} saved you!"));
            self.chime = true;
            if self.location.island == Island::Dungeon {
                let used = self.saves.rows(server).count();
                self.announce.saved(name, used, now);
            }
        }
        let news = self.splits.message(message, now);
        self.dirty |= !news.is_empty();
        let mut lines: Vec<Text> = news.iter().map(|n| prefixed(n, "gold")).collect();
        if self.location.island == Island::Dungeon {
            self.dungeon.chat(message, self.own.as_ref().map_or("", |o| o.0.as_str()));
            self.world.marks.chat(message);
            self.ticks_boss.chat(message, server);
            lines.extend(self.extra.chat(message, now).iter().map(|line| prefixed(line, "gold")));
            if let Some(times) = self.terminals.chat(message, now) {
                lines.push(prefixed(&times, "aqua"));
            }
            if message.trim().starts_with("☠ Defeated ") {
                let d = &self.dungeon;
                lines.push(prefixed(
                    &format!(
                        "{}: score about {}, secrets {}/{}, crypts {}, deaths {}",
                        d.floor, d.score(), d.secrets, d.total_secrets(), d.crypts, d.deaths
                    ),
                    "gold",
                ));
            }
        }
        lines
    }

    /// A server chat line for the Kuudra features. `at` is the player's block.
    fn kuudra_chat(&mut self, message: &str, at: Option<[i32; 3]>) -> Vec<Text> {
        let now = Instant::now();
        let tracking = self.ui.enabled("ktracker");
        if tracking {
            self.tracker.chat(message, now);
        }
        if self.location.island != Island::Kuudra {
            return Vec::new();
        }
        if tracking && kuudra::parse(message) == Some(kuudra::Said::Done) {
            self.tracker.run(self.kuudra.elapsed(now));
        }
        let own = self.own.as_ref().map_or("You", |o| o.0.as_str());
        let news = self.kuudra.chat(message, own, at, now);
        // A missing crate and where to go instead.
        if let Some(spot) = news.missing {
            self.announce.no_pre(spot, now);
        }
        if let Some(alert) = news.alert {
            self.important(&alert, 4);
            self.chime = true;
        }
        news.lines
    }

    /// The tracker box's lines, when they changed and can be seen.
    fn refresh_tracker(&mut self) {
        let here = matches!(self.location.island, Island::Kuudra | Island::CrimsonIsle);
        // Nothing shown yet: a first session has nothing that marks it stale.
        let due = self.tracker.stale || self.tracker.shown.is_empty();
        if !due || !here || !self.ui.enabled("ktracker") {
            return;
        }
        if let Some(folder) = self.save_path.as_ref().and_then(|p| p.parent()) {
            self.tracker.rebuild(self.profit.prices(folder));
        }
    }

    /// Remembers the reward chest on screen, for the click that claims it.
    fn see_reward(&mut self, host: &dyn ClientHost, paid: bool) {
        let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return };
        // Empty while the chest is on the cursor: keep what was read.
        if self.reward_fresh.due(menu) {
            self.reward_slot = menu.slot(host, 31).flatten();
        }
        // Borrowed: a stack is large and this runs every frame.
        let Some(stack) = self.reward_slot.as_ref() else { return };
        let now = Instant::now();
        let fresh = self.tracker.open.as_ref().is_some_and(|o| now.duration_since(o.seen).as_secs() < 1);
        if !fresh || self.reward.as_ref() != Some(stack) {
            let lore = profit::lore(host, stack);
            self.reward = Some(stack.clone());
            self.tracker.open = Some(vesuvius::Open { paid, lore, seen: now, claimed: false });
        } else if let Some(open) = &mut self.tracker.open {
            open.seen = now;
        }
    }

    /// Kuudra's own container screens: perks, the run list and reward chests.
    fn draw_kuudra_screen(&mut self, host: &dyn ClientHost, title: &str, draw: &mut dyn mod_api::DrawContext) {
        if title == "Perk Menu" && self.kuudra.on("k-perks") {
            let keep = self.kuudra.on("k-stunperks");
            self.perks.mark_with(host, draw, &|name, _| {
                kuudra::unused_perk(name, keep).then_some(croesus::Status::Done)
            });
        }
        if vesuvius::is_list(title) && self.kuudra.on("k-vesuvius") {
            self.vesuvius.mark_with(host, draw, &vesuvius::status);
        }
        let Some(slots) = vesuvius::chest_slots(title) else { return };
        if self.ui.enabled("ktracker") && slots.len() == 1 {
            self.see_reward(host, title == "Paid Chest");
        }
        if self.kuudra.on("k-chests") {
            let count = slots.last().map_or(0, |s| s + 1);
            self.profit.draw_chests(host, draw, count, &|prices, i, stack| {
                if !slots.contains(&i) {
                    return None;
                }
                let name = stack.custom_name(host).ok().flatten().map(|t| text::strip_codes(&text::raw(&t)));
                vesuvius::read(title, i, name, &profit::lore(host, stack), prices)
            });
        }
    }

    /// The chat reply to the text after `/odin`.
    fn run(&mut self, args: &str) -> Vec<Text> {
        let lines = self.command(args);
        self.keep_low_risk();
        lines
    }

    fn command(&mut self, args: &str) -> Vec<Text> {
        match args.trim() {
            "" | "menu" => {
                self.sim.close();
                self.ui.stop_editing();
                self.open_in = 2;
                Vec::new()
            }
            "hud" => {
                self.sim.close();
                self.ui.start_editing();
                self.open_in = 2;
                Vec::new()
            }
            "way" => {
                self.sim.close();
                self.ui.stop_editing();
                self.menu.switch(Tab::Waypoints);
                self.open_in = 2;
                Vec::new()
            }
            "hud reset" => {
                self.reset_hud();
                vec![prefixed("Layout reset", "green")]
            }
            command if command.split_whitespace().next() == Some("sim") => {
                let name = command.split_whitespace().nth(1);
                if !self.sim.open(name) {
                    return vec![prefixed("/odin sim [panes | rubix | numbers | starts | select | melody]", "red")];
                }
                self.ui.stop_editing();
                self.open_in = 2;
                Vec::new()
            }
            command if command.split_whitespace().next() == Some("way") => self.world.command(command),
            command if command.split_whitespace().next() == Some("secret") => {
                self.secret(command.trim_start_matches("secret").trim())
            }
            "stop" => {
                let text = self.actions.typed_stop(&mut self.announce.outbox);
                vec![prefixed(text, "green")]
            }
            command if command == "coords" || command.starts_with("coords ") => {
                if !self.location.in_skyblock {
                    return vec![prefixed("Only in SkyBlock.", "red")];
                }
                match self.announce.type_coords(&command[6..], Instant::now()) {
                    Ok(()) => Vec::new(),
                    Err(why) => vec![prefixed(why, "red")],
                }
            }
            "room" => self.describe_room(),
            "doors" => {
                let mut lines = vec![prefixed(
                    &format!(
                        "{} doors found, fairy room {}",
                        self.world.marks.doors.len(),
                        if self.world.fairy.is_some() { "found" } else { "not found" }
                    ),
                    "white",
                )];
                lines.extend(self.world.marks.doors.iter().map(|&([x, z], blood)| {
                    prefixed(&format!("{} {x} {z}", if blood { "blood" } else { "wither" }), "gray")
                }));
                lines
            }
            "where" => {
                let l = &self.location;
                let show = |v: &Option<String>| v.clone().unwrap_or_else(|| "-".into());
                let mut lines = vec![prefixed(
                    &format!(
                        "SkyBlock {} | {} | zone {} | floor {} | lobby {}",
                        if l.in_skyblock { "yes" } else { "no" },
                        l.island.name(),
                        show(&l.zone),
                        show(&l.floor),
                        show(&l.lobby),
                    ),
                    "white",
                )];
                lines.push(prefixed(&self.termui.report(), "white"));
                lines.extend(self.snapshot.sidebar.iter().filter_map(|line| {
                    let line = text::strip_codes(line);
                    (!line.trim().is_empty())
                        .then(|| prefixed(&format!("| {}", text::visible(&line)), "gray"))
                }));
                lines
            }
            "prices" => {
                let Some(folder) = self.save_path.as_ref().and_then(|p| p.parent()) else { return Vec::new() };
                self.tracker.stale = true;
                vec![prefixed(&self.profit.load(folder), "white")]
            }
            "prices update" => {
                // The prompt opens on a tick, when chat has closed.
                self.profit.ask = true;
                Vec::new()
            }
            command if command == "name" || command.starts_with("name ") => {
                let text = command[4..].trim().replace('&', "§");
                self.dirty = true;
                if text.is_empty() || text == "off" {
                    if self.extras.on("own-name") {
                        self.extras.toggle("own-name");
                    }
                    return vec![prefixed("Own name shown as it is. /odin name <text> to change it.", "gray")];
                }
                self.extras.name = text;
                if !self.extras.on("own-name") {
                    self.extras.toggle("own-name");
                }
                vec![prefixed(&format!("On your screen your name is now {}", self.extras.name), "green")]
            }
            command if command == "item" || command.starts_with("item ") => {
                let arg = command[4..].trim();
                if arg == "reset" {
                    self.extras.item_size = 100;
                    self.dirty = true;
                    return vec![prefixed("Held item size reset to 100%", "green")];
                }
                let Some(size) = arg.parse::<u16>().ok().filter(|v| (helditem::MIN..=helditem::MAX).contains(v))
                else {
                    return vec![prefixed("/odin item <30-150> or /odin item reset", "red")];
                };
                self.extras.item_size = size;
                self.dirty = true;
                vec![prefixed(&format!("Held item size set to {size}%"), "green")]
            }
            "paul" => {
                self.dungeon.paul = !self.dungeon.paul;
                self.dirty = true;
                let state = if self.dungeon.paul { "on" } else { "off" };
                vec![prefixed(&format!("Paul +10 score {state}"), "green")]
            }
            "pb" if self.splits.bests.is_empty() => vec![prefixed("No best times yet.", "gray")],
            "pb" => self
                .splits
                .bests
                .iter()
                .map(|(k, v)| prefixed(&format!("{k}: {}", splits::time(*v)), "white"))
                .collect(),
            command => {
                let reply = match command.strip_prefix("toggle ") {
                    Some(name) => self.ui.toggle(name).map(|on| {
                        format!("{name} {}", if on { "on" } else { "off" })
                    }),
                    None => Err("/odin | hud | hud reset | toggle <name> | way | coords | stop | pb | paul | where | doors | room | secret | sim | prices | name | item | players".into()),
                };
                match reply {
                    Ok(reply) => vec![prefixed(&reply, "green")],
                    Err(reply) => vec![prefixed(&reply, "red")],
                }
            }
        }
    }
}

/// A panic elsewhere must not disable the whole mod.
fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
struct OdinPort {
    /// `Arc` because command executors outlive the `&self` that registers them.
    state: Arc<Mutex<State>>,
    /// The flame particle, which marks a spawning M7 dragon.
    flame: OnceLock<ParticleKey>,
    /// Witch particles show a Gyro Wand cast, fireworks a mage beam.
    witch: OnceLock<ParticleKey>,
    firework: OnceLock<ParticleKey>,
    /// Vanilla HUD layers to stop, as `extras::hides` reads them. Kept outside
    /// the lock: the layer hook runs for every layer of every frame.
    hidden_layers: AtomicU8,
    /// Real players and who to hide, behind a lock of their own.
    players: Arc<players::Players>,
    /// Plain mob name stands to hide, a copy of `World::plain_tags`.
    plain_tags: RwLock<HashSet<u32>>,
    /// Switches the draw and particle hooks ask, copied here each tick so
    /// that they never take the lock. `death_anim` and the like include
    /// being where they apply.
    death_anim: AtomicBool,
    own_name: AtomicBool,
    quiet_booms: AtomicBool,
    flames: AtomicBool,
    casting: AtomicBool,
    beaming: AtomicBool,
    /// Real players are to be noted, for the mana message or the dungeon map.
    counting: AtomicBool,
    /// A terminal screen or a right click in the world may need judging.
    term_screen: AtomicBool,
    /// A window was opened that may be a terminal: watched each frame.
    term_watched: AtomicBool,
    judging: AtomicBool,
    /// The held item size in percent. Kept outside the lock: the hand hook
    /// runs every frame.
    /// 0 is only the default before the first tick, where it means 100.
    held_size: AtomicU32,
    explosion: OnceLock<[ParticleKey; 2]>,
}

impl OdinPort {
    /// An "Odin" button on the pause menu, added from the tick: listening to
    /// the screen init hooks makes the game draw every screen one extra time
    /// as it opens (a hitch on a phone).
    fn pause_button(&self, host: &mut dyn ClientHost) {
        if !host.observed_screen_id().is_some_and(|s| matches!(s.id.as_str(), "pause" | "paused")) {
            return;
        }
        let last = lock(&self.state).pause_button;
        let Some(widgets) = host.screen_widgets() else { return };
        if last.is_some_and(|id| widgets.children().iter().any(|c| c.id == id)) {
            return;
        }
        let id = widgets.add_button(Button::new([4.0, 4.0, 60.0, 20.0], Text::literal("Odin"), |_, host| {
            host.mod_screen_open_child(MOD_ID);
        }));
        lock(&self.state).pause_button = Some(id);
    }
}

/// The reply to the text after `/odin`.
fn command(state: &Mutex<State>, players: &players::Players, args: &str) -> Vec<Text> {
    let mut s = lock(state);
    // Kept apart from the state, so answered here.
    if args.trim() == "players" {
        let lines = players.report(s.extras.on("hide-players"), s.location.in_skyblock);
        return lines.iter().map(|line| prefixed(line, "white")).collect();
    }
    s.run(args.trim())
}

fn reply(host: &mut dyn ClientHost, lines: Vec<Text>) {
    for line in lines {
        let _ = host.chat_line(line);
    }
}

fn stack_info(host: &dyn ClientHost, stack: &ItemStack) -> terminals::Stack {
    let id = stack.item().id(host).unwrap_or_default().trim_start_matches("minecraft:").to_string();
    let name = stack
        .custom_name(host)
        .ok()
        .flatten()
        .map_or_else(|| terminals::item_name(&id), |t| text::strip_codes(&text::raw(&t)));
    let glint = stack.components().is_some_and(|c| {
        let nbt = c.as_nbt();
        ["minecraft:enchantments", "minecraft:enchantment_glint_override"]
            .iter()
            .any(|key| nbt.get(&(*key).into()).is_some())
    });
    terminals::Stack { id, name, count: stack.count(), glint }
}

/// An action's local line. An invite is sent by tapping it.
fn note_line(note: actions::Note) -> Text {
    match note {
        actions::Note::Line(text) => prefixed(&text, "gold"),
        actions::Note::Invite(name) => {
            let name = name.as_str();
            let mut line = prefixed(&format!("Tap to invite {name}: /party invite {name}"), "green");
            line.style.click = Some(mod_api::text::TextClick::RunCommand(format!("/party invite {name}")));
            line
        }
    }
}

/// Real players within 7 blocks, the player counted as Odin does. None when
/// no player tick has told who is real.
fn players_near(host: &dyn ClientHost, real: &players::Players) -> Option<usize> {
    let own = host.local_player()?.entity();
    let (at, level) = (own.position_at(host, 1.0)?, own.level(host)?);
    if real.is_empty() {
        return None;
    }
    let mut count = 0;
    let _ = level.visit_entities_in(host, at.map(|v| v - 7.0), at.map(|v| v + 7.0), &mut |e| {
        if (e.id() == own.id() || real.is_real(e.id()))
            && e.kind(host).and_then(|k| k.id(host)).is_some_and(|id| id == "minecraft:player")
            && e.position_at(host, 1.0).is_some_and(|p| players::in_range(at, p, 7))
        {
            count += 1;
        }
        std::ops::ControlFlow::Continue(())
    });
    Some(count)
}

/// Marks the teammates' heads in the leap menu.
fn mark_leap(
    host: &dyn ClientHost,
    team: &[dungeon::Teammate],
    cache: &mut leap::Cache<ItemStack>,
    draw: &mut dyn mod_api::DrawContext,
) {
    let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return };
    if cache.fresh.due((menu, draw.size())) {
        let Some(boxes) = menu.slot_boxes(host) else { return cache.fresh.forget() };
        // A leap menu is a small chest; its slots come before the inventory's.
        for (i, _) in boxes.iter().take(27).enumerate().filter(|(_, slot)| slot.is_some()) {
            cache.name(i, menu.slot(host, i).flatten(), |stack| {
                let name = stack.custom_name(host).ok().flatten();
                name.map_or_else(String::new, |t| text::strip_codes(&text::raw(&t)))
            });
        }
        cache.boxes = boxes;
    }
    let mut found = 0;
    for (i, slot) in cache.boxes.iter().take(27).enumerate() {
        let Some(slot) = slot else { continue };
        if let Some(mate) = leap::teammate(team, cache.kept(i)) {
            leap::mark(draw, found, *slot, mate);
            found += 1;
        }
    }
}

/// Where the view is from, which sneaking and spectating move. Without a camera
/// entity it is taken to be a standing player's eye.
fn camera_eye(view: Option<[f64; 3]>, feet: Option<[f64; 3]>) -> Option<[f64; 3]> {
    view.or_else(|| feet.map(|[x, y, z]| [x, y + 1.62, z]))
}

#[mod_api::sunrise_mod]
impl Hooks for OdinPort {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = self.flame.set(registrar.particle_key("minecraft:flame"));
        let _ = self.witch.set(registrar.particle_key("minecraft:witch"));
        let _ = self.firework.set(registrar.particle_key("minecraft:firework"));
        let _ = self.explosion.set(
            ["minecraft:explosion", "minecraft:explosion_emitter"].map(|id| registrar.particle_key(id)),
        );
        // Options > Mods > Config opens the menu. A refusal only loses that button.
        let _ = registrar.register_config_screen(Arc::new(|_: &dyn ClientHost| true));
    }

    fn register_client_commands(
        &self,
        _host: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        // Literal paths, so that chat can suggest each one.
        let mut paths: Vec<String> =
            [
                "", "menu", "hud", "hud reset", "paul", "pb", "where", "doors", "room", "secret add",
                "secret remove", "secret clear", "secret clear all", "secret import",
                "sim", "prices", "prices update", "name off", "item reset", "coords", "stop", "players",
            ]
            .map(String::from)
            .into();
        paths.extend(ui::names().map(|n| format!("toggle {n}")));
        paths.extend(termsim::NAMES.iter().map(|(n, _)| format!("sim {n}")));
        for path in paths {
            let (state, players) = (self.state.clone(), self.players.clone());
            let usage = format!("odin {path}").trim_end().to_string();
            event.commands.push(Command::new(&usage).executes_client(move |host, _| {
                let lines = command(&state, &players, &path);
                reply(host, lines);
                Some(1)
            }));
        }
        let (state, players) = (self.state.clone(), self.players.clone());
        event.commands.push(Command::new("odin <args:text>").executes_client(move |host, inv| {
            if let Some(CommandArgumentValue::String(args)) = inv.argument("args") {
                let lines = command(&state, &players, args);
                reply(host, lines);
            }
            Some(1)
        }));
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        self.pause_button(host);
        termui::mount(host, &self.state);
        let mut s = lock(&self.state);
        if s.save_path.is_none() {
            s.open(host.config_dir().join(SAVE_FILE));
        }
        s.save();
        if let Some(error) = s.writer.as_ref().and_then(save::Writer::failure) {
            s.warning = Some(format!("Could not save {SAVE_FILE} ({error}). The last saved copy is kept."));
        }
        if host.local_player().is_some() {
            if let Some(warning) = s.warning.take() {
                // Printing takes the chat path, which locks the state.
                drop(s);
                reply(host, vec![prefixed(&warning, "red")]);
                s = lock(&self.state);
            }
        }
        if std::mem::take(&mut s.profit.ask) {
            drop(s);
            let line = profit::open_page(host);
            reply(host, vec![line]);
            s = lock(&self.state);
        }
        s.ticks = s.ticks.wrapping_add(1);
        if s.open_in > 0 {
            s.open_in -= 1;
            if s.open_in == 0 {
                // Over a terminal: go back to its window, which the menu replaces.
                let terminal = s.termui.give_up_screen();
                // The screen's hooks take the lock, so let go of it first.
                drop(s);
                if terminal {
                    host.mod_screen_close(MOD_ID);
                }
                host.mod_screen_open(MOD_ID);
                s = lock(&self.state);
            }
        }
        if host.mod_screen() != Some(MOD_ID) && s.open_in == 0 {
            if s.ui.editing {
                s.ui.stop_editing();
            }
            s.sim.close();
            s.mounted.clear();
        }
        let shown = s.open_in == 0;
        s.dirty |= s.sim.tick(shown);
        let entity = host.local_player().map(|p| p.entity());
        self.players.set_own(entity.map(|e| e.id()));
        if entity.map(|e| e.id()) != s.own.as_ref().map(|o| o.1) {
            s.own = entity.and_then(|e| Some((e.name(host)?, e.id())));
        }
        self.held_size.store(u32::from(s.extras.item_size), Ordering::Relaxed);
        let layers = if s.location.in_skyblock { s.extras.layers() } else { 0 };
        self.hidden_layers.store(layers, Ordering::Relaxed);
        let skyblock = s.location.in_skyblock;
        self.players.set(skyblock && s.extras.on("hide-players"), s.extras.range);
        self.death_anim.store(skyblock && s.extras.on("death-anim"), Ordering::Relaxed);
        self.own_name.store(s.extras.on("own-name"), Ordering::Relaxed);
        self.quiet_booms.store(skyblock && s.extras.on("explosions"), Ordering::Relaxed);
        self.flames.store(s.boss.wants_flames(), Ordering::Relaxed);
        self.casting.store(s.gyro.on && s.gear.held.id == gyro::WAND, Ordering::Relaxed);
        self.beaming.store(s.beams.on && s.location.island == Island::Dungeon, Ordering::Relaxed);
        let count = match s.location.island {
            Island::Kuudra => s.announce.live("a-mana"),
            Island::Dungeon => s.map_on(),
            _ => false,
        };
        self.counting.store(count, Ordering::Relaxed);
        let c = s.termui.config;
        self.term_screen.store(c.block_terms, Ordering::Relaxed);
        // The Arrow Align numbers count your clicks, so floor 7's boss needs them too.
        let counts = s.boss.config.align && s.dungeon.in_boss && s.dungeon.floor_number() == 7;
        self.judging.store(c.block_align || c.block_simon || c.block_start || counts, Ordering::Relaxed);
        s.announce.at = host
            .local_player()
            .and_then(|p| p.entity().position_at(host, 1.0))
            .map(|p| p.map(|v| v.floor() as i32));
        self.players.measure(host, s.ticks);
        // Every fourth tick is enough for gear and kinder to a phone.
        if s.location.in_skyblock && s.ticks % 4 == 0 {
            let breaker = s.location.island == Island::Dungeon && s.ui.enabled("breaker");
            items::read(host, &mut s.gear, breaker);
        }
        s.gear.sneaking = items::sneaking(host);
        let State { spring, gear, .. } = &mut *s;
        spring.tick(gear);
        let State { gyro, location, dungeon, gear, .. } = &mut *s;
        if location.in_skyblock {
            gyro.tick(host, &gear.held.id, gear.sneaking);
        } else {
            gyro.target = None;
        }
        // The class is only known from a dungeon's team list.
        if gear.held.id == gyro::WAND {
            let own = host.local_player().and_then(|p| p.entity().name(host)).unwrap_or_default();
            gyro.length = gyro::cooldown(&dungeon.team, &own);
        }
        let State { beams, ticks, .. } = &mut *s;
        beams.expire(*ticks);
        s.world.map_wants_stars = s.map_on();
        let State { world, location, dungeon, gear, ticks, announce, .. } = &mut *s;
        let had_mimic = dungeon.mimic;
        world.tell_mimic = announce.live("a-mimic");
        world.tick(host, location, dungeon, gear, ticks.wrapping_add(2));
        if *self.plain_tags.read().unwrap_or_else(|e| e.into_inner()) != world.plain_tags {
            self.plain_tags.write().unwrap_or_else(|e| e.into_inner()).clone_from(&world.plain_tags);
        }
        let found = dungeon.mimic && !had_mimic;
        if found && s.world.config.mimic {
            s.alert("Mimic killed!");
        }
        if found {
            s.announce.mimic(Instant::now());
        }
        if let Some(message) = s.world.marks.alert.take() {
            s.alert(message);
            s.chime = true;
        }
        let extra = s.extra.tick(Instant::now());
        if !extra.is_empty() {
            // Printing takes the chat path, which locks the state.
            drop(s);
            reply(host, extra.iter().map(|line| prefixed(line, "gold")).collect());
            s = lock(&self.state);
        }
        if s.ticks % POLL_TICKS == POLL_AT {
            s.snapshot = location::read(host);
            s.location = location::parse(&s.snapshot);
            // Speed is an attribute of the player, not part of the action bar.
            s.stats.speed = (s.location.in_skyblock && s.ui.enabled("speed"))
                .then(|| {
                    let living = host.living(host.local_player()?.entity())?;
                    let base = living.attribute_base(host, "minecraft:movement_speed")?;
                    Some((base as f32 * 1000.0 + 0.01) as u32)
                })
                .flatten();
            s.see_lobby();
            // Hypixel often reports 0 or 1 ms, which is not a real ping.
            s.performance.ping = host.client_session().client_latency().filter(|ms| *ms > 1);
            s.read_dungeon();
            s.read_chests();
        }
        if s.location.island == Island::Dungeon {
            // Every tick, so clearing work stops as the boss fight starts.
            if let Some([x, _, z]) = host.local_player().and_then(|p| p.entity().position_at(host, 1.0)) {
                s.dungeon.update_boss(x, z);
            }
            let State { solvers, dungeon, ticks, .. } = &mut *s;
            solvers.tick(host, !dungeon.in_boss, &dungeon.floor, ticks.wrapping_add(5));
            s.tick_rooms(host, &self.players);
            // The solver counts the blazes every tenth tick.
            s.solvers.count_blazes = s.announce.live("a-blaze");
            let State { announce, solvers, .. } = &mut *s;
            let room = solvers.room.map(|r| r.0);
            announce.blaze(room, std::mem::take(&mut solvers.blaze_solved), Instant::now());
            if let Some(report) = s.solvers.quiz_report(Instant::now()) {
                drop(s);
                reply(host, vec![prefixed(&report, "red")]);
                s = lock(&self.state);
            }
        } else {
            s.map = None;
        }
        if s.location.island == Island::Kuudra {
            let State { kuudra, location, ticks, .. } = &mut *s;
            if let Some(alert) = kuudra.tick(host, *ticks, location.floor.as_deref()) {
                s.important(alert, 3);
                s.chime = true;
            }
        }
        if s.ticks % POLL_TICKS == POLL_AT {
            s.refresh_tracker();
        }
        if std::mem::take(&mut s.chime) {
            // Our own sound hook takes the lock, so let go of it first.
            drop(s);
            let _ = host.play_local_sound(&SoundPlay::ui("minecraft:block.note_block.pling"), 0);
            s = lock(&self.state);
        }
        let State { boss, notes, .. } = &mut *s;
        notes.append(&mut boss.notes);
        for (dragon, secs) in std::mem::take(&mut s.boss.lived) {
            let State { splits, notes, dirty, .. } = &mut *s;
            let before = notes.len();
            splits.record(format!("Dragon {dragon}"), secs, notes);
            *dirty |= notes.len() != before;
        }
        for (relic, secs) in std::mem::take(&mut s.boss.placed_in) {
            let State { splits, notes, dirty, .. } = &mut *s;
            let before = notes.len();
            splits.record(format!("Relic {relic}"), secs, notes);
            *dirty |= notes.len() != before;
        }
        if !s.notes.is_empty() {
            let notes = std::mem::take(&mut s.notes);
            // Printing takes the chat path, which locks the state.
            drop(s);
            reply(host, notes.iter().map(|line| prefixed(line, "gold")).collect());
            s = lock(&self.state);
        }
        if std::mem::take(&mut s.secret_chime) {
            drop(s);
            let _ = host.play_local_sound(&SoundPlay::ui("minecraft:entity.blaze.hurt"), 0);
            s = lock(&self.state);
        }
        let ready = s.location.in_skyblock && host.local_player().is_some();
        let State { announce, actions, party, own, location, .. } = &mut *s;
        let own = own.as_ref().map_or("", |o| o.0.as_str());
        let allow = |act: &actions::Act| actions.allows(act, party, own, location.in_skyblock);
        if let Some(sent) = ready.then(|| announce.outbox.pop(Instant::now(), &allow)).flatten() {
            drop(s);
            // Failing only means the connection is gone; nothing to retry.
            let _ = host.send_chat(&sent.line);
            if let Some(note) = sent.note {
                reply(host, vec![prefixed(&note, "gray")]);
            }
            s = lock(&self.state);
        }
        if s.ticks % 2 == 0 {
            s.refresh_hud();
        }
        // Keep one hit area under each drawn button.
        if host.mod_screen() == Some(MOD_ID) && !s.termui.covering() {
            // A resize drops the widgets, and any drag with them.
            let had = !s.mounted.is_empty();
            drop(s);
            let lost = had && host.screen_widgets().is_some_and(|w| w.children().is_empty());
            s = lock(&self.state);
            if lost {
                s.mounted.clear();
                s.ui.release();
                s.menu.cancel();
            }
            // Never remount under a held box: clearing the widgets ends the drag.
            let areas = s.menu.hit_areas();
            let editing = s.ui.editing;
            if !s.ui.dragging() && areas != s.mounted {
                s.mounted.clone_from(&areas);
                drop(s);
                if let Some(widgets) = host.screen_widgets() {
                    widgets.clear();
                    for rect in areas {
                        widgets.add_widget(Box::new(hits::Hit { state: self.state.clone(), rect, surface: false }));
                    }
                    if editing {
                        let rect = [0.0, 0.0, 4000.0, 4000.0];
                        widgets.add_widget(Box::new(hits::Hit { state: self.state.clone(), rect, surface: true }));
                    }
                }
            }
        }
    }

    fn gui_layer_pre(&self, _: &dyn ClientHost, event: &mut GuiLayerPreEvent<'_>) -> Flow {
        if extras::hides(self.hidden_layers.load(Ordering::Relaxed), event.layer) {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn client_chat_received(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ClientChatReceivedEvent<'_>,
    ) -> Flow {
        if !event.system {
            return Flow::Continue;
        }
        let message = text::strip_codes(&text::raw(event.message));
        let mut s = lock(&self.state);
        // The party is followed even where the scoreboard is not up yet.
        if !event.overlay {
            let notes = s.party_actions(&message);
            if !notes.is_empty() {
                drop(s);
                reply(host, notes);
                s = lock(&self.state);
            }
        }
        if !s.location.in_skyblock {
            return Flow::Continue;
        }
        // Display only: our own reading below uses the line as it arrived.
        if event.overlay && s.extras.on("bar-numbers") {
            name::edit_literals(event.message, &|line| {
                let cut = actionbar::strip(line);
                (cut != line).then_some(cut)
            });
        }
        if let Some((own, _)) = s.own.as_ref().filter(|_| s.extras.on("own-name")) {
            name::edit_literals(event.message, &|line| name::replace(line, own, &s.extras.name));
        }
        if event.overlay {
            s.stats.read(&message, Instant::now());
            if let Some((found, max)) = stats::room_secrets(&message) {
                s.room = Some((found, max, Instant::now()));
            }
        } else {
            let own = host.local_player().and_then(|p| p.entity().name(host));
            if let Some((name, info)) = runinfo::party_join(&message) {
                if own.as_deref() != Some(name) {
                    s.alert(&format!("{name} joined: {info}"));
                }
            }
            let added = s.world.chat(&message, own.as_deref());
            let party = s.party_chat(&message);
            let mut lines = s.chat(&message);
            lines.extend(party);
            let mana = message.strip_prefix("Used Extreme Focus! (").and_then(|m| m.strip_suffix(" Mana)"));
            let mana = mana.filter(|m| !m.is_empty() && m.bytes().all(|b| b.is_ascii_digit()));
            if let Some(mana) = mana.filter(|_| s.location.island == Island::Kuudra && s.announce.live("a-mana")) {
                s.announce.mana(mana, players_near(host, &self.players), Instant::now());
            }
            lines.extend(added.map(|m| prefixed(&m, "green")));
            let at = host.local_player().and_then(|p| p.entity().position_at(host, 1.0));
            lines.extend(s.kuudra_chat(&message, at.map(|p| p.map(|v| v.floor() as i32))));
            if s.location.island == Island::Dungeon {
                let server = s.performance.tps.server(Instant::now());
                if let Some(answer) = s.solvers.chat(host, &message, server) {
                    s.important(&answer, 6);
                    s.chime = true;
                }
                if let Some(news) = s.boss.chat(&message, own.as_deref(), server) {
                    s.important(&news, 2);
                    s.chime = true;
                }
            }
            drop(s);
            reply(host, lines);
        }
        Flow::Continue
    }

    fn play_sound(&self, host: &mut dyn ClientHost, event: &mut PlaySoundEvent<'_>) {
        if !event.starting {
            return;
        }
        let (id, pitch) = (event.original.identifier.as_str(), event.original.pitch);
        // A dungeon bat's own quiet sound: it was killed, maybe from afar.
        let bat = matches!(id, "minecraft:entity.bat.hurt" | "minecraft:entity.bat.death");
        if bat && (event.original.volume - 0.1).abs() < 0.001 {
            lock(&self.state).picked(event.original.position, 5);
            return;
        }
        let wanted = matches!(id, "minecraft:block.note_block.pling" | "minecraft:entity.firework_rocket.launch");
        if !wanted && !id.starts_with("minecraft:entity.wolf") {
            return;
        }
        let mut s = lock(&self.state);
        // Sneak may have been pressed since the last tick.
        if id == "minecraft:block.note_block.pling" {
            s.gear.sneaking = items::sneaking(host);
        }
        let State { spring, gear, .. } = &mut *s;
        spring.sound(id, pitch, gear);
        if let Some(strength) = items::rag_cast(id, pitch, gear) {
            s.alert("Casted Rag");
            if strength > 0 && s.location.in_skyblock {
                s.announce.rag(strength, Instant::now());
            }
            drop(s);
            if strength > 0 {
                reply(host, vec![prefixed(&format!("Gained strength: {strength}"), "red")]);
            }
        }
    }

    fn submit_custom_geometry(&self, host: &dyn ClientHost, event: &mut SubmitCustomGeometryEvent<'_>) {
        let mut s = lock(&self.state);
        if !s.location.in_skyblock {
            return;
        }
        let partial = event.view.partial_tick;
        // Asked once a frame.
        let feet = host.local_player().and_then(|p| p.entity().position_at(host, partial));
        let eye = camera_eye(event.view.camera_entity_eye, feet);
        // Fills and name tags are gathered and picked by distance from the eye.
        let mut scene = std::mem::take(&mut s.scene);
        s.markers(&mut scene, eye.unwrap_or_default());
        let server = s.performance.tps.server(Instant::now());
        s.world.moving(host, partial, &mut scene.lines, &mut *event.draw, server);
        let height = f64::from(s.spring.blocks());
        if let Some([x, y, z]) = feet.filter(|_| s.world.config.spring_box && height > 0.0) {
            let min = [x, y + height, z];
            draw::outline_far(min, min.map(|v| v + 1.0), draw::AQUA, &mut scene.lines);
        }
        s.solvers.draw(host, &mut *event.draw);
        s.gyro.draw(&mut *event.draw);
        if s.location.island == Island::Dungeon {
            if let Some([x, y, z]) = feet {
                s.beams.draw(&mut *event.draw, [x, y, z]);
                let now = s.puzzle_time();
                s.puzzles.draw(&mut *event.draw, eye.unwrap_or_default(), now);
            }
            let server = s.performance.tps.server(Instant::now());
            s.boss.draw(&mut *event.draw, eye, server);
        }
        if s.location.island == Island::Kuudra {
            s.kuudra.draw(host, &mut *event.draw, feet);
        }
        scene.end(&mut *event.draw);
        s.scene = scene;
    }

    fn client_packet_send(&self, host: &dyn ClientHost, event: &mut ClientPacketSendEvent<'_>) -> Flow {
        let id = event.packet.id.as_str();
        fresh::packet(id);
        // A click on a reward chest is followed by the chest showing on the
        // cursor. Only a wrong terminal click is ever stopped.
        if id == "minecraft:container_click" {
            let mut s = lock(&self.state);
            // Touch and the MOUSE button reach no mouse hook or widget.
            if self.term_screen.load(Ordering::Relaxed) && s.term_gate(host) {
                return Flow::Cancel;
            }
            let open = s.tracker.open.as_ref();
            if open.is_some_and(|o| !o.claimed && o.seen.elapsed() < Duration::from_secs(1)) {
                let carried = host
                    .local_player()
                    .and_then(|p| p.container_menu(host))
                    .and_then(|m| m.carried(host))
                    .flatten();
                if carried.is_some_and(|c| c.item().id(host) == Some("minecraft:chest")) {
                    s.tracker.claim(Instant::now());
                }
            }
        }
        Flow::Continue
    }

    fn right_click_block(&self, host: HostSide, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let click = event.click;
        // One click per hand arrives; the main hand is enough.
        if click.side == LogicalSide::Client && click.hand == Hand::Main {
            let mut s = lock(&self.state);
            if s.location.island == Island::Dungeon {
                let room = s.room();
                let now = s.puzzle_time();
                s.puzzles.clicked(click.pos, now);
                if s.dungeon.in_boss && s.dungeon.floor_number() == 7 {
                    if let Some(count) = s.solvers.simon.finished(click.pos) {
                        s.announce.simon(count, Instant::now());
                    }
                }
                let server = s.performance.tps.server(Instant::now());
                s.boss.place(click.pos, server);
                let used = !matches!(&host, HostSide::Client(h) if world::skips_block(&**h));
                s.secrets.clicked(room, click.pos, used);
                // The clicked block, not the crosshair's: a tap goes where the finger is.
                let c = s.world.config;
                if let HostSide::Client(host) = host {
                    if used && !s.dungeon.in_boss && (c.secrets || c.chime) {
                        let level = host.local_player().and_then(|p| p.entity().level(host));
                        let block = level.and_then(|l| l.block_state(host, click.pos));
                        let secret = block.and_then(|b| b.block().id(host)).is_some_and(world::secret_block);
                        if secret && s.world.clicked(click.pos) {
                            s.secret_chime = true;
                        }
                    }
                }
            }
        }
        Flow::Continue
    }

    /// Teleport pads are followed from the moment the server moves the player.
    /// The server's time packets give its tick rate.
    fn client_packet(&self, _host: &mut dyn ClientHost, event: &mut ClientPacketEvent<'_>) {
        fresh::packet(event.packet.id.as_str());
        match event.packet.id.as_str() {
            "minecraft:player_position" => {
                let mut s = lock(&self.state);
                s.puzzles.teleport_packet();
                s.secrets.teleport_packet();
            }
            "minecraft:set_time" => lock(&self.state).performance.tps.packet(Instant::now()),
            "minecraft:open_screen" => self.term_watched.store(true, Ordering::Relaxed),
            _ => {}
        }
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPreEvent) {
        let mut s = lock(&self.state);
        if s.location.island != Island::Dungeon {
            return;
        }
        let Some(player) = host.local_player() else { return };
        if let (Some(at), Some(turn)) = (player.entity().position_at(host, 1.0), player.entity().rotation(host)) {
            s.puzzles.follow(at, turn);
            s.secrets.follow(at);
        }
    }

    fn client_particle_add(&self, event: &mut ClientParticleAddEvent<'_>) -> Flow {
        let key = event.options.key();
        let on = |flag: &AtomicBool| flag.load(Ordering::Relaxed);
        if on(&self.quiet_booms) && self.explosion.get().is_some_and(|keys| keys.contains(&key)) {
            return Flow::Cancel;
        }
        if self.flame.get() == Some(&key) {
            if on(&self.flames) {
                lock(&self.state).boss.flame(*event.pos);
            }
        } else if self.witch.get() == Some(&key) {
            if on(&self.casting) && *event.velocity == [0.0; 3] {
                lock(&self.state).gyro.particle(event.pos[1], Instant::now());
            }
        } else if self.firework.get() == Some(&key) && on(&self.beaming) {
            let mut s = lock(&self.state);
            let tick = s.ticks;
            s.beams.add(*event.pos, tick);
            // As Odin: every firework spark in a dungeon, since a beam
            // is only known after its first particles.
            if s.extras.on("beam-particles") {
                return Flow::Cancel;
            }
        }
        Flow::Continue
    }

    /// The only place a client mod is told another player's UUID.
    fn player_tick_pre(&self, _host: HostSide<'_>, event: &mut PlayerTickPreEvent) {
        if self.players.hiding() || self.counting.load(Ordering::Relaxed) {
            self.players.saw(event.player.entity(), event.player.uuid());
        }
    }

    // The two draw hooks below run for every player or mob on every frame,
    // switched on or not: they must stay this small.
    fn render_player_pre(&self, _host: &dyn ClientHost, event: &mut RenderPlayerPreEvent<'_>) -> Flow {
        if !event.who.local && self.players.hides(event.player.id) {
            self.players.skipped();
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn render_living_pre(&self, _host: &dyn ClientHost, event: &mut RenderLivingPreEvent<'_>) -> Flow {
        if event.entity.death_time > 0 && self.death_anim.load(Ordering::Relaxed) {
            return Flow::Cancel;
        }
        // The engine asks `render_player_pre` only for a player whose name it
        // knows: the others are left out here.
        if self.players.hides_living(event.entity.kind, event.entity.id) {
            self.players.skipped();
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn render_hand(&self, host: &dyn ClientHost, event: &mut RenderHandEvent<'_, '_>) -> Flow {
        // Runs every frame for both hands: no lock, and the bare arm and maps are left alone.
        let percent = self.held_size.load(Ordering::Relaxed);
        if percent == 0 || percent == 100 {
            return Flow::Continue;
        }
        let Some(stack) = event.render.stack else { return Flow::Continue };
        if stack.item().id(host).unwrap_or_default() == "minecraft:filled_map" {
            return Flow::Continue;
        }
        let left = host.gui_options().main_hand_left != matches!(event.render.hand, Hand::Off);
        let (translation, scale) = helditem::pose(percent as u16, left, event.render.equip);
        for (t, d) in event.render.translation.iter_mut().zip(translation) {
            *t += d;
        }
        event.render.scale *= scale;
        Flow::Continue
    }

    fn camera_type_cycle(&self, _host: &mut dyn ClientHost, event: &mut CameraTypeCycleEvent<'_>) {
        if *event.next == CameraType::ThirdPersonFront && lock(&self.state).extras.on("no-front-cam") {
            *event.next = CameraType::FirstPerson;
        }
    }

    fn extract_block_screen_effect(
        &self,
        _host: &dyn ClientHost,
        event: &mut ExtractBlockScreenEffectEvent<'_>,
    ) -> Flow {
        if event.effect == BlockScreenEffect::Fire {
            let s = lock(&self.state);
            if s.location.in_skyblock && s.extras.on("fire-overlay") {
                return Flow::Cancel;
            }
        }
        Flow::Continue
    }

    fn render_name_tag_can_render(&self, _host: &dyn ClientHost, event: &mut RenderNameTagCanRenderEvent<'_>) {
        if event.kind == "minecraft:armor_stand" {
            if self.plain_tags.read().unwrap_or_else(|e| e.into_inner()).contains(&event.entity_id) {
                event.visible = false;
            }
            return;
        }
        // A hidden player's body may not be drawn yet, which would leave its tag.
        if self.players.hides_living(event.kind, event.entity_id) {
            event.visible = false;
            return;
        }
        if event.kind != "minecraft:player" || !self.own_name.load(Ordering::Relaxed) {
            return;
        }
        // Asked for every player's tag on every frame: lock only for the own one.
        if event.entity_id != 0 && !self.players.is_own(event.entity_id) {
            return;
        }
        let s = lock(&self.state);
        let Some((name, id)) = s.own.as_ref().filter(|_| s.extras.on("own-name")) else { return };
        // The own model's tag is told as entity 0.
        if event.entity_id == 0 || event.entity_id == *id {
            let new = name::replace(event.text.as_deref().unwrap_or(name), name, &s.extras.name);
            if new.is_some() {
                *event.text = new;
            }
        }
    }

    /// A real disconnect, not a change of world: the party is no longer known.
    fn client_player_logging_out(&self, _host: &mut dyn ClientHost, _event: &mut ClientPlayerLoggingOutEvent) {
        let mut s = lock(&self.state);
        s.party.clear();
        s.announce.leave();
        s.actions.new_level();
    }

    fn client_stopping(&self, _host: &mut dyn ClientHost, _event: &mut ClientStoppingEvent) {
        lock(&self.state).close();
    }

    fn client_level_unload(&self, _host: &mut dyn ClientHost, _event: &mut ClientLevelUnloadEvent<'_>) {
        let mut s = lock(&self.state);
        s.end_run();
        s.world.leave();
        s.performance.tps = Default::default();
        s.stats = Default::default();
        s.gyro.reset();
        s.beams.clear();
        s.kuudra.leave();
        s.announce.leave();
        s.actions.new_level();
        // Entity ids start again in the next level.
        self.players.clear();
    }

    /// An item picked up by the player, or by a teammate close by. Its name
    /// cannot be read on a client, so any item counts.
    fn client_take_item_entity(&self, host: &dyn ClientHost, event: &mut ClientTakeItemEntityEvent) {
        let item = event.collected;
        if !item.kind(host).and_then(|k| k.id(host)).is_some_and(|id| id == "minecraft:item") {
            return;
        }
        let Some(player) = host.local_player().map(|p| p.entity()) else { return };
        let (Some(at), Some(me)) = (item.position_at(host, 1.0), player.position_at(host, 1.0)) else { return };
        let own = event.collector.is_some_and(|c| c.id() == player.id());
        if own || (0..3).map(|i| (at[i] - me[i]).powi(2)).sum::<f64>() <= 36.0 {
            lock(&self.state).picked(at, 3);
        }
    }

    fn client_block_changed(&self, host: &dyn ClientHost, event: &mut ClientBlockChangedEvent<'_>) {
        let mut s = lock(&self.state);
        if s.location.island != Island::Dungeon {
            return;
        }
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        s.solvers.block_changed(host, pos, event.old, event.new);
        if let (Some(old), Some(new)) = (event.old.block().id(host), event.new.block().id(host)) {
            let now = s.puzzle_time();
            s.puzzles.block_changed(pos, old, new, now);
        }
        if s.dungeon.in_boss {
            let short = |b: mod_api::BlockState| b.block().id(host).unwrap_or_default().trim_start_matches("minecraft:");
            let server = s.performance.tps.server(Instant::now());
            s.boss.block_changed(pos, short(event.old), short(event.new), server);
        }
        if !s.dungeon.in_boss || !matches!(s.dungeon.floor.as_str(), "F6" | "M6") {
            return;
        }
        let pot = event.new.block().id(host).is_some_and(|id| {
            id == "minecraft:flower_pot" || id.starts_with("minecraft:potted_")
        });
        if pot {
            let server = s.performance.tps.server(Instant::now());
            let State { world, dungeon, .. } = &mut *s;
            world.marks.pot(pos, &dungeon.floor, server);
        }
    }

    /// Our screen goes over a terminal here, before the frame is drawn. Not a
    /// screen init hook: having one makes the engine set up every screen's
    /// widgets as it opens.
    fn render_frame_pre(&self, host: &mut dyn ClientHost, _event: &mut RenderFramePreEvent) {
        if self.term_watched.load(Ordering::Relaxed) && !termui::frame(host, &self.state) {
            self.term_watched.store(false, Ordering::Relaxed);
        }
    }

    fn render_frame_post(&self, _host: &mut dyn ClientHost, event: &mut RenderFramePostEvent) {
        lock(&self.state).performance.frame(event.elapsed);
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        if host.hud_mode() != HudMode::AllVisible || host.debug_overlay_visible() {
            return;
        }
        let mut s = lock(&self.state);
        // Over a terminal the HUD stays, as it does over the normal window.
        if host.mod_screen() == Some(MOD_ID) && !s.termui.covering() {
            return;
        }
        // The arrow turns and the dots move with every frame, not only when
        // the map is rebuilt.
        if let Some(map) = &mut s.map {
            map.follow(|e| e.position_at(host, 1.0));
            let me = host.local_player().map(|p| p.entity());
            if let Some((at, turn)) = me.and_then(|e| Some((e.position_at(host, 1.0)?, e.rotation(host)?))) {
                map.turn(at, turn[0]);
            }
        }
        s.draw(&mut *event.draw);
    }

    fn screen_closing(&self, _host: &dyn ClientHost, event: &mut ScreenClosingEvent<'_>) {
        let mut s = lock(&self.state);
        s.solvers.rubix = None;
        s.term_cache.clear();
        s.termui.closed();
        s.reset_armed = false;
        if event.screen.mod_screen == Some(MOD_ID) {
            s.mounted.clear();
            s.ui.release();
            s.menu.cancel();
        }
    }

    fn screen_mouse_button_pressed_pre(&self, host: &mut dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        if self.term_screen.load(Ordering::Relaxed) && lock(&self.state).term_press(host, event.screen.mouse, event.button) {
            return Flow::Cancel;
        }
        Flow::Continue
    }
    fn screen_mouse_button_released_pre(&self, _host: &mut dyn ClientHost, event: &mut ScreenMouseButtonReleasedPreEvent<'_>) -> Flow {
        if self.term_screen.load(Ordering::Relaxed) && lock(&self.state).termui.release(event.button) {
            return Flow::Cancel;
        }
        Flow::Continue
    }
    fn interaction_key_mapping_triggered(&self, host: &mut dyn ClientHost, event: &mut InteractionKeyMappingTriggeredEvent) -> Flow {
        if !(termui::judges(event.key, event.hand) && self.judging.load(Ordering::Relaxed)) {
            return Flow::Continue;
        }
        if lock(&self.state).use_allowed(host) {
            return Flow::Continue;
        }
        // Nothing is sent, and the hand does not swing.
        event.swing_hand = false;
        Flow::Cancel
    }
    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if let Some(title) = event.screen.title {
            let title = text::strip_codes(&text::raw(title));
            if croesus::is_menu(&title) {
                let mut s = lock(&self.state);
                if s.location.in_skyblock && s.croesus.on {
                    s.croesus.mark(host, &mut *event.draw);
                }
            }
            let open = profit::is_open(&title);
            if open || profit::is_preview(&title) {
                let mut s = lock(&self.state);
                if s.location.in_skyblock && s.extras.on("profit") {
                    if !open {
                        s.profit.draw(host, &mut *event.draw);
                    } else if matches!(s.location.island, Island::Dungeon | Island::DungeonHub) {
                        s.profit.draw_open(host, &mut *event.draw, &title);
                    }
                }
            }
            if title == "Perk Menu" || vesuvius::is_list(&title) || vesuvius::chest_slots(&title).is_some() {
                let mut s = lock(&self.state);
                if s.location.in_skyblock {
                    s.draw_kuudra_screen(host, &title, &mut *event.draw);
                }
            }
            if leap::is_menu(&title) {
                let mut s = lock(&self.state);
                if s.location.island == Island::Dungeon && s.leap.0 {
                    let State { dungeon, leap_cache, .. } = &mut *s;
                    mark_leap(host, &dungeon.team, leap_cache, &mut *event.draw);
                }
            }
            if let Some(kind) = terminals::kind(&title) {
                let mut s = lock(&self.state);
                s.termui.size = event.draw.size();
                s.term_watch(host, &title, &kind);
                s.term_melody(host, Some((&kind, &title)));
                if s.location.island == Island::Dungeon && s.solvers.config.terminals {
                    s.mark_terminal(host, &title, &kind, &mut *event.draw);
                }
            }
        }
        if event.screen.mod_screen == Some(MOD_ID) {
            let mut s = lock(&self.state);
            // One screen for both: the menu never shows over a terminal.
            if s.termui.covering() {
                s.termui.draw(&mut *event.draw);
            } else {
                s.draw_screen(&mut *event.draw, event.screen.mouse);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_markers_follow_their_data() {
        #[derive(Default)]
        struct Fake(usize);
        impl mod_api::WorldDrawContext for Fake {
            fn draw_text_mesh(&mut self, _: mod_api::TextMeshRef, _: [f64; 3], _: [f32; 12], _: u32) -> Result<f32, mod_api::DrawError> {
                Ok(0.0)
            }
            fn lines(&mut self, lines: &[mod_api::WorldLine]) -> Result<(), mod_api::DrawError> {
                self.0 += lines.len();
                Ok(())
            }
            fn quads(&mut self, _: &[mod_api::WorldQuad]) -> Result<(), mod_api::DrawError> {
                Ok(())
            }
        }
        fn lines(s: &State, scene: &mut draw::Scene) -> usize {
            s.markers(scene, [-153.0, 70.0, -185.0]);
            let mut fake = Fake::default();
            scene.end(&mut fake);
            fake.0
        }
        let mut s = State::default();
        let mut scene = draw::Scene::default();
        s.world.config.all_doors = true;
        assert_eq!(lines(&s, &mut scene), 0);
        s.world.marks.doors = vec![([-169, -185], false), ([-137, -185], true)];
        let both = lines(&s, &mut scene);
        assert!(both > 0);
        assert_eq!(lines(&s, &mut scene), both);
        // A door opens.
        s.world.marks.doors.pop();
        assert_eq!(lines(&s, &mut scene), both / 2);
        s.world.config.style = draw::Style::Box;
        assert_ne!(lines(&s, &mut scene), both / 2);
        // Leaving the world.
        s.world.leave();
        s.world.marks.doors.clear();
        assert_eq!(lines(&s, &mut scene), 0);
    }

    #[test]
    fn party_events_from_chat_reach_the_outbox() {
        let mut s = State::default();
        let mut wait = 0;
        let mut sent = |s: &mut State| {
            wait += 1;
            let out = s.announce.outbox.pop(Instant::now() + Duration::from_secs(wait), &|_| true);
            let out = out.map(|s| s.line);
            s.announce.leave();
            out
        };
        let proc = "Your Bonzo's Mask saved your life!";
        s.location.island = Island::Dungeon;
        s.chat(proc);
        assert_eq!(sent(&mut s), None);
        s.announce.set("a-send", true);
        s.saves = Default::default();
        s.chat(proc);
        assert_eq!(sent(&mut s).as_deref(), Some("/pc Bonzo Procced! (1/3)"));
        s.location.island = Island::Kuudra;
        s.kuudra_chat("[NPC] Elle: Head over to the main platform, I will join you when I get a bite!", Some([-67, 77, -122]));
        s.kuudra_chat("[NPC] Elle: Not again!", None);
        assert_eq!(sent(&mut s).as_deref(), Some("/pc No Triangle!"));
    }

    #[test]
    fn new_lobby_resets_even_after_a_blank_scoreboard() {
        let mut s = State::default();
        let see = |s: &mut State, lobby: Option<&str>| {
            s.location.lobby = lobby.map(Into::into);
            s.see_lobby();
        };
        see(&mut s, Some("m1"));
        s.dungeon.mimic = true;
        see(&mut s, None);
        see(&mut s, Some("m1"));
        assert!(s.dungeon.mimic);
        see(&mut s, None);
        see(&mut s, Some("m2"));
        assert!(!s.dungeon.mimic);
    }

    #[test]
    fn old_saves_load_and_new_settings_survive() {
        // A 0.9.2 file: no spring box line and no breaker box.
        let old = "spring true 0.3 0.4 1.5\nworld\ttrue\tfalse\ttrue\nworld4\ttrue\n";
        let mut s = State::default();
        s.load(old);
        assert!(s.world.config.spring_box && !s.world.config.mobs);
        assert!(!s.ui.enabled("breaker"));
        assert!(s.ui.enabled("warp"));
        let spring = ui::names().position(|n| n == "spring").unwrap();
        assert_eq!(s.ui.widgets[spring].x, 0.3);
        assert_eq!(s.world.toggle("spring-box"), Some(false));
        assert_eq!(s.ui.toggle("breaker"), Ok(true));
        let mut other = State::default();
        other.load(&(s.ui.serialize() + &s.world.serialize()));
        assert!(!other.world.config.spring_box && other.ui.enabled("breaker"));
        assert_eq!(other.ui.widgets, s.ui.widgets);
    }

    #[test]
    fn a_093_save_keeps_the_new_defaults_and_round_trips() {
        let old = "paul\ttrue\nflag\tboulder\tfalse\nworld5\tfalse\nwarp false 0.1 0.1 1\n";
        let mut s = State::default();
        s.load(old);
        assert!(s.croesus.on && s.gyro.on && !s.beams.on);
        assert!(!s.ui.enabled("chests") && s.ui.enabled("gyrocd") && !s.ui.enabled("warp"));
        s.sim.load("sim\trubix\t2.5\n");
        s.croesus.on = false;
        s.beams.on = true;
        let mut other = State::default();
        other.load(&(s.ui.serialize() + &s.flags() + &s.sim.serialize()));
        assert!(!other.croesus.on && other.beams.on && !other.puzzles.config.boulder);
        assert_eq!(other.sim.serialize(), "sim\trubix\t2.5\n");
        assert_eq!(other.ui.widgets, s.ui.widgets);
    }

    #[test]
    fn the_settings_file_is_never_lost() {
        let folder = save::test_folder("settings");
        let path = folder.join(SAVE_FILE);
        let mut new = State::default();
        new.open(path.clone());
        new.dungeon.paul = true;
        new.dirty = true;
        new.save();
        // Waits for the writer thread.
        drop(new);
        let mut back = State::default();
        back.open(path.clone());
        assert!(back.dungeon.paul && !back.read_only && back.warning.is_none());
        // Not UTF-8: left exactly as it is.
        std::fs::write(&path, [b'p', 0xFF, 0xFE]).unwrap();
        let mut broken = State::default();
        broken.open(path.clone());
        broken.dirty = true;
        broken.save();
        assert!(broken.writer.is_none());
        assert!(broken.read_only && broken.warning.is_some());
        assert_eq!(std::fs::read(&path).unwrap(), [b'p', 0xFF, 0xFE]);
        assert!(std::fs::read_to_string(folder.join("odin_port.txt.bak")).unwrap().contains("paul\ttrue"));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn item_stepper_moves_by_ten_and_stops_at_the_ends() {
        let mut s = State::default();
        s.menu.switch(Tab::More);
        let screen = [320.0, 180.0];
        // The row may sit on a later page: turn until its button shows.
        let find = |s: &mut State, action| {
            for _ in 0..30 {
                s.menu.layout(screen, s.rows());
                if let Some(r) = s.menu.rect_of(action) {
                    return r;
                }
                s.menu.turn(1);
            }
            panic!("no button for {action:?}");
        };
        let tap = |s: &mut State, action| {
            let [x, y, w, h] = find(s, action);
            s.tap([x + w / 2.0, y + h / 2.0]);
        };
        tap(&mut s, Action::ItemSize(true));
        assert_eq!(s.extras.item_size, 110);
        tap(&mut s, Action::ItemSize(false));
        assert_eq!(s.extras.item_size, 100);
        for _ in 0..5 {
            tap(&mut s, Action::ItemSize(true));
        }
        assert_eq!(s.extras.item_size, 150);
        // At the top the plus button is gone, and the minus button still works.
        s.menu.layout(screen, s.rows());
        assert!(s.rows().iter().any(|r| r.label == "Held item size" && r.stepper.as_ref().unwrap().2.is_none()));
        for _ in 0..12 {
            tap(&mut s, Action::ItemSize(false));
        }
        assert_eq!(s.extras.item_size, 30);
        s.menu.layout(screen, s.rows());
        assert!(s.rows().iter().any(|r| r.label == "Held item size" && r.stepper.as_ref().unwrap().1.is_none()));
    }

    #[test]
    fn item_command_sets_and_resets_the_held_size() {
        let mut s = State::default();
        assert_eq!(s.run("item 80")[0], prefixed("Held item size set to 80%", "green"));
        assert_eq!(s.extras.item_size, 80);
        assert!(s.dirty);
        for bad in ["item 29", "item 151", "item", "item big"] {
            s.run(bad);
            assert_eq!(s.extras.item_size, 80, "{bad}");
        }
        assert_eq!(s.run("item reset")[0], prefixed("Held item size reset to 100%", "green"));
        assert_eq!(s.extras.item_size, 100);
    }

    #[test]
    fn more_tab_starts_off_and_is_saved() {
        let mut s = State::default();
        s.load("paul\ttrue\nflag\tbeam\ttrue\n");
        assert_eq!(s.extras, extras::Extras::default());
        s.menu.switch(Tab::More);
        let rows = s.rows();
        assert_eq!(rows.len(), extras::SWITCHES.len() + 2);
        assert!(rows.iter().all(|r| r.on != Some(true)));
        assert_eq!(s.run("name &6Boss")[0], prefixed("On your screen your name is now §6Boss", "green"));
        let mut other = State::default();
        other.load(&s.extras.serialize());
        assert_eq!(other.extras, s.extras);
        assert!(other.extras.on("own-name"));
        s.run("name off");
        assert!(!s.extras.on("own-name"));
    }

    #[test]
    fn saves_with_player_size_keep_every_other_setting() {
        let mut s = State::default();
        for name in ["own-name", "death-anim", "hide-players", "hide-xp"] {
            s.extras.toggle(name);
        }
        s.extras.name = "Boss".into();
        s.extras.item_size = 60;
        s.extras.range = 5;
        // The old lines sit among the others, as that build wrote them.
        let data = s.extras.serialize().replace(
            "extra\tprofit\t",
            "extra\tsize\ttrue\nextra\tsize-xyz\t1.5 -1 0.5\nextra\tprofit\t",
        );
        assert!(data.contains("size-xyz"));
        let mut old = State::default();
        old.load(&format!("paul\ttrue\n{data}"));
        assert_eq!(old.extras, s.extras);
        assert!(old.dungeon.paul);
        assert!(!old.extras.serialize().contains("size-xyz"));
    }

    #[test]
    fn kuudra_settings_and_tracker_survive_old_saves() {
        let mut s = State::default();
        s.load("paul\ttrue\nflag\tbeam\ttrue\nchests false 0.6 0.44 1\n");
        assert!(s.kuudra.on("k-box") && !s.kuudra.on("k-crate") && !s.ui.enabled("ktracker"));
        assert!(s.ui.enabled("kuudra") && s.ui.enabled("build") && s.ui.enabled("fresh"));
        s.location.island = Island::Kuudra;
        s.kuudra_chat("[NPC] Elle: Okay adventurers, I will go and fish up Kuudra!", None);
        assert_eq!(s.ui.toggle("ktracker"), Ok(true));
        s.kuudra_chat(
            "[NPC] Elle: Good job everyone. A hard fought battle come to an end. Let's get out of here before we run into any more trouble!",
            None,
        );
        s.kuudra.toggle("k-crate");
        let data = s.ui.serialize() + &s.kuudra.serialize() + &s.tracker.serialize();
        let mut other = State::default();
        other.load(&data);
        assert!(other.kuudra.on("k-crate") && other.ui.enabled("ktracker"));
        assert_eq!(other.tracker.serialize(), s.tracker.serialize());
        assert!(!other.tracker.serialize().is_empty());
        // Resetting takes two taps.
        other.menu.switch(Tab::Kuudra);
        assert_eq!(other.rows().last().unwrap().label, "Reset tracker");
    }

    #[test]
    fn menu_rows_match_their_switches_and_paul_is_saved() {
        let mut s = State::default();
        for tab in [Tab::Hud, Tab::Dungeon, Tab::World, Tab::Solve, Tab::Waypoints, Tab::Times, Tab::More, Tab::Kuudra] {
            s.menu.switch(tab);
            for row in s.rows() {
                if let (Some(on), Some(Action::World(name))) = (row.on, row.action) {
                    assert_eq!(s.world.flag(name).map(|f| *f), Some(on), "{name}");
                }
                if let Some(Action::Widget(name)) = row.action {
                    assert!(ui::names().any(|n| n == name), "{name}");
                }
            }
        }
        assert_eq!(menu::HUD.len() + menu::DUNGEON.len() + menu::KUUDRA.len(), ui::COUNT);
        s.load("paul\ttrue\n");
        assert!(s.dungeon.paul);
        // Every Solve switch works and survives a restart.
        for (i, (name, _)) in solvers::LIST.into_iter().enumerate() {
            assert_eq!(SOLVE[i].0, name);
        }
        for (name, _) in SOLVE {
            // The mage beam starts off, as its particles stay, and so do
            // the lag line and hidden names.
            let was = s.solver_on(name);
            let off = ["beam", "lag-lost", "plain-names", "water-opt", "ice-opt", "aim", "inactive", "term-gui", "block-terms", "block-align", "block-simon", "block-start"];
            assert_eq!(was, !off.contains(&name), "{name}");
            *s.flag(name).unwrap() = !was;
            assert_eq!(s.solver_on(name), !was, "{name}");
            let mut other = State::default();
            other.load(&(s.solvers.serialize() + &s.flags()));
            assert_eq!(other.solver_on(name), !was, "{name}");
        }
    }

    #[test]
    fn every_group_entry_is_a_switch() {
        for (name, _) in SOLVE {
            assert_eq!(GROUPS.iter().flat_map(|g| g.1).filter(|&&n| n == name).count(), 1, "{name}");
        }
        let kuudra = || KUUDRA_GROUPS.iter().flat_map(|g| g.1);
        for name in menu::KUUDRA.iter().map(|w| w.0).chain(kuudra::SWITCHES.iter().map(|k| k.0)) {
            assert_eq!(kuudra().filter(|&&n| n == name).count(), 1, "{name}");
        }
        assert_eq!(kuudra().count(), menu::KUUDRA.len() + kuudra::SWITCHES.len());
        assert!(RISKY.iter().all(|&a| menu::switch_name(a).and_then(help::text).is_some()));
    }

    #[test]
    fn low_risk_turns_off_the_world_solvers_too() {
        for name in ["tictactoe", "icepath", "aim", "inactive"] {
            assert!(RISKY.contains(&Action::Solver(name)), "{name}");
        }
        assert!(RISKY.contains(&Action::Map("room-clear")));
    }

    #[test]
    fn a_low_risk_save_keeps_newer_risky_switches_off() {
        let mut s = State::default();
        s.load("lowrisk\ttrue\tmap\n");
        assert!(s.low_risk && RISKY.iter().all(|&a| !s.is_on(a)));
        s.keep_low_risk();
        assert!(s.low_risk);
        s.set_low_risk(false);
        assert!(s.ui.enabled("map") && s.kuudra.on("k-box") && s.secrets.route && !s.kuudra.on("k-pearl-aim"));
    }

    #[test]
    fn the_party_tab_has_every_switch_and_each_tap_flips_it() {
        let mut s = State::default();
        let names: Vec<&str> =
            announce::SWITCHES.iter().map(|s| s.0).chain(actions::SWITCHES.iter().map(|s| s.0)).collect();
        let listed: Vec<&str> = PARTY_GROUPS.iter().flat_map(|g| g.1).copied().collect();
        assert!(names.len() == listed.len() && names.iter().all(|n| listed.contains(n)));
        s.menu.switch(Tab::Party);
        let screen = [427.0, 240.0];
        let tap = |s: &mut State, action| {
            for _ in 0..30 {
                s.menu.layout(screen, s.rows());
                if let Some([x, y, w, h]) = s.menu.rect_of(action) {
                    return s.tap([x + w / 2.0, y + h / 2.0]);
                }
                s.menu.turn(1);
            }
            panic!("no button for {action:?}");
        };
        // Back to the first page for each.
        for action in s.rows().into_iter().filter(|r| r.on.is_some()).filter_map(|r| r.action) {
            let was = s.is_on(action);
            s.menu.turn(-30);
            tap(&mut s, action);
            assert_eq!(s.is_on(action), !was, "{action:?}");
            assert!(menu::switch_name(action).and_then(help::text).is_some(), "{action:?}");
        }
        for (action, want) in [(Action::Delay(1), (3, 0)), (Action::Level(1), (3, 5)), (Action::Delay(-1), (2, 5))] {
            s.menu.turn(-30);
            tap(&mut s, action);
            assert_eq!((s.actions.delay, s.actions.level), want);
        }
        s.actions.kicked.extend(party::Name::new("Al"));
        s.menu.turn(-30);
        tap(&mut s, Action::ClearKicked);
        assert!(s.actions.kicked.is_empty());
        // Without its master a switch is marked, and can still be set.
        let needs = |s: &State| s.rows().iter().filter(|r| r.needs.is_some()).count();
        assert_eq!(needs(&s), 0);
        s.set(Action::Announce("a-send"), false);
        s.set(Action::Party("p-act"), false);
        assert_eq!(needs(&s), names.len() - 2);
    }

    #[test]
    fn low_risk_mode_drops_everything_that_waits() {
        let mut s = State::default();
        let t = Instant::now();
        s.set(Action::Announce("a-send"), true);
        s.set(Action::Party("p-act"), true);
        s.set(Action::Party("p-requeue"), true);
        for i in 0..5 {
            assert!(s.announce.outbox.push(&format!("m{i}"), announce::From::Event, t));
        }
        assert!(s.announce.outbox.act(actions::Act::Requeue { kuudra: false }, "auto requeue", t, t));
        s.set_low_risk(true);
        let all = |s: &mut State| {
            (1..20).find_map(|i| s.announce.outbox.pop(t + Duration::from_secs(i), &|_| true)).map(|s| s.line)
        };
        assert_eq!(all(&mut s), None);
        s.set_low_risk(false);
        assert!(s.actions.on("p-act") && s.announce.on("a-send"));
        assert_eq!(all(&mut s), None);
        // Typed by the player, so it goes even while masked.
        s.set_low_risk(true);
        s.location.in_skyblock = true;
        s.announce.at = Some([1, 2, 3]);
        assert!(s.run("coords").is_empty() && s.low_risk);
        assert_eq!(all(&mut s).as_deref(), Some("/pc x: 1, y: 2, z: 3"));
    }

    #[test]
    fn a_094_save_loads_with_both_masters_off() {
        let old = "paul\ttrue\nflag\tbeam\ttrue\nworld3\tfalse\nlowrisk\tfalse\t\n";
        let mut s = State::default();
        s.load(old);
        assert!(!s.announce.on("a-send") && !s.actions.on("p-act") && s.announce.on("a-saves"));
        // Its one party message carries over, and nothing else with it.
        let mut s = State::default();
        s.load("world3\ttrue\n");
        assert!(s.announce.live("a-mimic") && !s.announce.on("a-saves") && !s.actions.on("p-act"));
        // Also when low-risk mode was holding it off.
        let mut s = State::default();
        s.load("world3\tfalse\nlowrisk\ttrue\tmimic-party\n");
        assert!(s.low_risk && !s.announce.on("a-send"));
        s.set_low_risk(false);
        assert!(s.announce.live("a-mimic") && !s.announce.on("a-saves") && !s.actions.on("p-act"));
    }

    #[test]
    fn every_switch_has_help() {
        let mut s = State::default();
        for tab in [Tab::Hud, Tab::Dungeon, Tab::World, Tab::Solve, Tab::Waypoints, Tab::Times, Tab::More, Tab::Kuudra, Tab::Party] {
            s.menu.switch(tab);
            for row in s.rows() {
                if row.on.is_some() {
                    let name = row.action.and_then(menu::switch_name).unwrap();
                    assert!(help::text(name).is_some(), "{name}");
                }
            }
        }
        assert!(help::text("low-risk").unwrap().contains("No guarantee"));
    }

    #[test]
    fn stats_blank_when_the_source_stops() {
        let mut s = State::default();
        let health = ui::names().position(|n| n == "health").unwrap();
        let bar = "§c100/100❤";
        s.location.in_skyblock = true;
        s.stats.read(bar, Instant::now());
        s.refresh_hud();
        assert!(!s.lines[health].is_empty());
        // Left SkyBlock, then back: nothing old is shown.
        s.location.in_skyblock = false;
        s.refresh_hud();
        s.location.in_skyblock = true;
        s.refresh_hud();
        assert!(s.lines[health].is_empty());
        s.stats.read(bar, Instant::now());
        s.leave_server();
        assert_eq!(s.stats, stats::Stats::default());
    }

    #[test]
    fn alerts_show_together_and_quiz_answers_stay() {
        let mut s = State::default();
        s.important("Answer: Paris", 6);
        s.alert("Steve joined: Mage Lv50");
        s.alert("Casted Rag");
        s.alert("Mimic killed!");
        s.refresh_hud();
        let shown: Vec<&str> = s.lines[ui::ALERT].iter().map(|l| l[0].0.as_str()).collect();
        assert_eq!(shown, ["Mimic killed!", "Casted Rag", "Answer: Paris"]);
    }

    #[test]
    fn a_rooms_news_has_the_colour_of_its_check_mark() {
        let mut s = State::default();
        s.important("Answer: Paris", 6);
        s.alert("Room Cleared!");
        s.alert("Room Complete!");
        s.refresh_hud();
        let colors: Vec<u32> = s.lines[ui::ALERT].iter().map(|l| l[0].1).collect();
        assert_eq!(colors, [0xFF55FF55, ui::WHITE, 0xFFFF5555]);
    }

    #[test]
    fn low_risk_mode_restores_what_was_on_even_after_a_restart() {
        let mut s = State::default();
        s.set(Action::Solver("quiz"), false);
        s.set(Action::Announce("a-send"), true);
        s.set(Action::Extra("hide-players"), true);
        s.set(Action::Map("room-clear"), true);
        let before: Vec<bool> = RISKY.iter().map(|&a| s.is_on(a)).collect();
        s.set_low_risk(true);
        assert!(s.low_risk && RISKY.iter().all(|&a| !s.is_on(a)));
        assert!(s.world.config.ether && s.croesus.on);
        s.keep_low_risk();
        s.run("hud reset");
        assert!(s.low_risk);
        let folder = save::test_folder("lowrisk");
        s.save_path = Some(folder.join(SAVE_FILE));
        s.save();
        drop(s);
        let mut back = State::default();
        back.open(folder.join(SAVE_FILE));
        assert!(back.low_risk && RISKY.iter().all(|&a| !back.is_on(a)));
        back.set_low_risk(false);
        assert_eq!(RISKY.iter().map(|&a| back.is_on(a)).collect::<Vec<_>>(), before);
        // One switched on by hand ends the mode and restores nothing else.
        back.set_low_risk(true);
        back.run("toggle map");
        assert!(!back.low_risk && back.ui.enabled("map") && !back.world.config.mobs);
        back.set_low_risk(false);
        assert!(!back.world.config.mobs);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_editor_bar_stays_still_during_a_drag() {
        let mut s = State::default();
        let mut draw = crate::ui::tests::Fake([427.0, 240.0]);
        s.ui.start_editing();
        s.draw_screen(&mut draw, [0.0; 2]);
        let areas = s.menu.hit_areas();
        // Pick up the splits box at the end of its column and take it to the
        // bottom edge.
        s.tap([10.0, 153.0]);
        assert_eq!(s.ui.selected().map(|s| s.0), Some("splits"));
        assert!(s.ui.dragging());
        for delta in [[0.0, 100.0], [0.0, 120.0], [30.0, 60.0], [-10.0, -5.0], [0.0, 30.0]] {
            assert!(s.ui.drag(delta));
            s.draw_screen(&mut draw, [0.0; 2]);
            assert_eq!(s.menu.hit_areas(), areas);
        }
        s.ui.release();
        s.draw_screen(&mut draw, [0.0; 2]);
        assert_ne!(s.menu.hit_areas(), areas, "the bar moves out of the way afterwards");
    }

    #[test]
    fn prices_are_read_at_start_and_the_last_change_is_written_on_quit() {
        let folder = save::test_folder("quit");
        let mut s = State::default();
        s.open(folder.join(SAVE_FILE));
        // Read at startup, not on first use.
        assert!(s.profit.read());
        s.run("paul");
        s.dirty = true;
        s.close();
        let saved = std::fs::read_to_string(folder.join(SAVE_FILE)).unwrap();
        assert!(saved.contains("paul\ttrue"), "{saved}");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn no_hook_makes_the_engine_set_up_every_screen() {
        // Spelled in two halves, so that this line is not found.
        assert!(!include_str!("lib.rs").contains(concat!("fn screen_", "init_")));
    }

    fn in_a_dungeon() -> State {
        let mut s = State::default();
        s.location.in_skyblock = true;
        s.location.island = Island::Dungeon;
        s.location.floor = Some("F7".into());
        s
    }

    #[test]
    fn a_second_start_forgets_the_last_run() {
        let mut s = in_a_dungeon();
        s.chat("Starting in 1 second.");
        s.dungeon.mimic = true;
        s.alert("300 Score!");
        (s.chime, s.secret_chime) = (true, true);
        s.chat("Starting in 1 second.");
        assert!(!s.dungeon.mimic && s.started.is_some());
        assert!(!s.chime && !s.secret_chime && s.alerts.texts().next().is_none());
        // The new run is timed.
        s.chat("[NPC] Mort: Here, I found this map when I first entered the dungeon.");
        assert!(!s.splits.rows(Instant::now()).is_empty());
    }

    #[test]
    fn a_new_level_forgets_a_run_only_after_its_end() {
        for end in ["                             > EXTRA STATS <", "       ☠ Defeated Necron in 05m 12s"] {
            let mut s = in_a_dungeon();
            s.dungeon.mimic = true;
            // A rejoin in the middle of the run.
            s.chat("Party > Alex: > EXTRA STATS <");
            s.chat("> EXTRA STATS <");
            s.end_run();
            assert!(s.dungeon.mimic);
            s.chat(end);
            assert!(s.dungeon.mimic, "the run is still shown until the level goes");
            s.end_run();
            assert!(!s.dungeon.mimic && !s.run_over, "{end}");
        }
    }

    #[test]
    fn these_alerts_make_a_sound() {
        let sound = |run: &dyn Fn(&mut State)| {
            let mut s = in_a_dungeon();
            run(&mut s);
            std::mem::take(&mut s.chime)
        };
        assert!(sound(&|s| drop(s.chat("Ragnarock was cancelled due to taking damage!"))));
        assert!(sound(&|s| drop(s.chat("Your Phoenix Pet saved you from certain death!"))));
        assert!(sound(&|s| {
            assert_eq!(s.ui.toggle("chests"), Ok(true));
            s.snapshot.tab = vec![" Unclaimed chests: 99".into()];
            s.read_chests();
        }));
        assert!(!sound(&|s| s.read_dungeon()));
    }

    #[test]
    fn both_score_marks_say_when_and_sound() {
        let mut s = in_a_dungeon();
        s.chat("Starting in 1 second.");
        s.dungeon.secrets = 40;
        s.dungeon.secrets_percent = 100.0;
        s.dungeon.completed_rooms = 36;
        s.dungeon.cleared_percent = 100;
        s.dungeon.in_boss = true;
        // Three deaths take five points.
        s.dungeon.deaths = 8;
        s.dungeon.crypts = 0;
        for (deaths, mark) in [(16, "270"), (0, "300")] {
            s.dungeon.deaths = deaths;
            s.dungeon.crypts = 5;
            s.read_dungeon();
            assert!(std::mem::take(&mut s.chime), "{mark}");
            let want = format!("{mark} score reached in 0:00");
            assert_eq!(std::mem::take(&mut s.notes), [want], "score {}", s.dungeon.score());
        }
    }

    #[test]
    fn an_unknown_secret_word_shows_the_usage_anywhere() {
        let mut s = State::default();
        let usage = [prefixed("/odin secret add [label] | remove | clear [all] | import [file name]", "red")];
        for args in ["", "ad", "clear room"] {
            assert_eq!(s.secret(args), usage, "{args}");
        }
        assert_eq!(s.secret("add"), [prefixed("This room is not recognised yet.", "red")]);
    }

    #[test]
    fn the_eye_is_the_cameras() {
        let feet = Some([1.0, 64.0, 2.0]);
        assert_eq!(camera_eye(Some([1.0, 65.27, 2.0]), feet), Some([1.0, 65.27, 2.0]));
        assert_eq!(camera_eye(None, feet), Some([1.0, 65.62, 2.0]));
        assert_eq!(camera_eye(None, None), None);
    }

    /// The hooks need a running game, so the order in them is checked as text.
    #[test]
    fn sneak_is_read_right_before_the_spring_uses_it() {
        let source = include_str!("lib.rs");
        for used in [concat!("spring.ti", "ck(gear)"), concat!("spring.so", "und(id, pitch, gear)")] {
            let before = &source[..source.find(used).unwrap()];
            let close: Vec<&str> = before.lines().rev().take(5).collect();
            assert!(close.iter().any(|l| l.contains(concat!("items::snea", "king(host)"))), "{used}");
        }
    }
}
