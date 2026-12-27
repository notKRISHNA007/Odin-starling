//! Odin Port: client-side Hypixel SkyBlock HUD for Starling 0.9.3.
mod boss;
mod data;
mod draw;
mod dungeon;
mod etherwarp;
mod hits;
mod hud;
mod items;
mod json;
mod lag;
mod location;
mod map;
mod marks;
mod menu;
mod puzzles;
mod quiz;
mod solvers;
mod terminals;
mod rooms;
mod scan;
mod secrets;
mod splits;
mod stats;
mod text;
mod timers;
mod ui;
mod unpack;
mod world;

use location::{Island, Location, Snapshot};
use menu::{Action, MOD_ID, Menu, Row, Tab};
use mod_api::{
    Button, RegistrationContext, Registrar, ScreenInitPostEvent, ItemStack,
    ClientChatReceivedEvent, ClientHost, ClientTickPostEvent, Command, CommandArgumentValue, Flow,
    Hand, Hooks, HudMode, LogicalSide, PlaySoundEvent, RegisterClientCommandsEvent, RenderFramePostEvent,
    RenderGuiPostEvent, ClientLevelUnloadEvent, ClientPacketSendEvent, ClientBlockChangedEvent,
    SubmitCustomGeometryEvent, ScreenRenderPostEvent, Text, ClientPacketEvent,
    ClientParticleAddEvent, ClientTickPreEvent, HostSide, ParticleKey, RightClickBlockEvent, SoundPlay,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use ui::{Ui, prefixed};

const SAVE_FILE: &str = "odin_port.txt";
/// The Solve tab: switch name and label. The first seven are the solvers' own.
const SOLVE: [(&str, &str); 19] = [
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
];
const POLL_TICKS: u32 = 10;

#[derive(Default)]
struct State {
    ui: Ui,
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
    map: Option<map::View>,
    /// The player's block, for commands.
    here: Option<[i32; 3]>,
    /// Play the alert sound on the next tick.
    chime: bool,
    /// The hit areas mounted on the menu screen.
    mounted: Vec<[f32; 4]>,
    saves: timers::Invincibility,
    ticks_boss: timers::BossTimers,
    terminals: timers::Terminals,
    /// Room secrets from the action bar, and when they were last shown.
    room: Option<(u64, u64, Instant)>,
    alert: Option<(String, Instant)>,
    /// Set when a new best time needs saving.
    dirty: bool,
    ticks: u32,
    menu: Menu,
    /// The lobby last seen, kept across the blank moment of a server change.
    server: Option<String>,
    /// Each widget's lines, rebuilt on ticks rather than every frame.
    lines: Vec<Vec<ui::Line>>,
    /// Ticks until the menu opens: chat must close first.
    open_in: u8,
    save_path: Option<PathBuf>,
}

impl State {
    fn alert(&mut self, message: &str) {
        self.alert = Some((message.into(), Instant::now() + Duration::from_secs(2)));
    }

    fn refresh_hud(&mut self) {
        let room = self
            .room
            .filter(|(.., seen)| seen.elapsed() < Duration::from_secs(2))
            .map(|(found, max, _)| (found, max));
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
            room,
            alert: self.alert.as_ref(),
        };
        self.lines = ui::names()
            .map(|n| if self.ui.enabled(n) { hud::lines(n, &data) } else { Vec::new() })
            .collect();
        if self.location.island == Island::Dungeon && self.ui.enabled("ticks") {
            if let Some(i) = ui::names().position(|n| n == "ticks") {
                self.lines[i].extend(self.boss.lines());
            }
        }
    }

    fn draw(&mut self, draw: &mut dyn mod_api::DrawContext) {
        self.ui.render(draw, &self.lines, self.map.as_ref());
    }

    /// What the open menu tab lists.
    fn rows(&self) -> Vec<Row> {
        let switch = |label: &str, on, action| Row { label: label.into(), on: Some(on), action: Some(action) };
        let plain = |label: String| Row { label, on: None, action: None };
        let widgets = |list: &[(&'static str, &str)]| -> Vec<Row> {
            list.iter()
                .map(|&(name, label)| switch(label, self.ui.enabled(name), Action::Widget(name)))
                .collect()
        };
        match self.menu.tab {
            Tab::Hud => widgets(&menu::HUD),
            Tab::Dungeon => {
                let mut rows = widgets(&menu::DUNGEON);
                rows.push(switch("Paul +10", self.dungeon.paul, Action::Paul));
                rows
            }
            Tab::World => {
                let c = self.world.config;
                let on = [
                    c.mobs, c.doors, c.all_doors, c.secrets, c.ether, c.party, c.terracotta, c.mimic,
                    c.mimic_party, c.spring_box,
                ];
                menu::WORLD
                    .iter()
                    .zip(on)
                    .map(|(&(name, label), on)| switch(label, on, Action::World(name)))
                    .collect()
            }
            Tab::Solve => {
                let mut rows = Vec::new();
                for (name, label) in SOLVE {
                    rows.push(switch(label, self.solver_on(name), Action::Solver(name)));
                }
                rows
            }
            Tab::Waypoints => {
                let list = self.world.list();
                if list.is_empty() {
                    return vec![plain("No points here".into())];
                }
                list.into_iter()
                    .map(|(n, text)| Row {
                        label: format!("{text}  [X]"),
                        on: None,
                        action: Some(Action::Remove(n)),
                    })
                    .collect()
            }
            Tab::Times if self.splits.bests.is_empty() => vec![plain("No best times yet".into())],
            Tab::Times => self
                .splits
                .bests
                .iter()
                .map(|(k, v)| plain(format!("{k}: {}", splits::time(*v))))
                .collect(),
        }
    }

    fn draw_screen(&mut self, draw: &mut dyn mod_api::DrawContext, mouse: [f32; 2]) {
        let size = draw.size();
        if self.ui.editing {
            self.draw(draw);
            let selected = self.ui.selected();
            let low = selected
                .and_then(|(_, rect)| rect)
                .is_some_and(|[_, y, _, h]| y + h > size[1] - 40.0);
            self.menu.editor(size, selected.map(|(name, _)| name), low);
        } else {
            let rows = self.rows();
            self.menu.layout(size, rows);
        }
        self.menu.draw(draw, self.ui.editing, mouse);
    }

    /// A tap on the mod's screen. True when the screen should close.
    fn tap(&mut self, point: [f32; 2]) -> bool {
        let Some(action) = self.menu.press(point) else {
            if self.ui.editing {
                self.ui.press(point);
            }
            return false;
        };
        match action {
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
            Action::Reset => self.ui.reset(),
            Action::Close => return true,
        }
        self.refresh_hud();
        false
    }

    fn flag(&mut self, name: &str) -> Option<&mut bool> {
        let (p, b) = (&mut self.puzzles.config, &mut self.boss.config);
        Some(match name {
            "boulder" => &mut p.boulder,
            "icefill" => &mut p.icefill,
            "beams" => &mut p.beams,
            "water" => &mut p.water,
            "tpmaze" => &mut p.tpmaze,
            "align" => &mut b.align,
            "bear" => &mut b.bear,
            "dragons" => &mut b.dragons,
            "relics" => &mut b.relics,
            "camp" => &mut b.camp,
            "terms" => &mut b.terms,
            "waypoints" => &mut self.secrets.on,
            _ => return self.solvers.config.flag(name),
        })
    }

    fn solver_on(&self, name: &str) -> bool {
        let (p, b) = (self.puzzles.config, self.boss.config);
        match name {
            "boulder" => p.boulder,
            "icefill" => p.icefill,
            "beams" => p.beams,
            "water" => p.water,
            "tpmaze" => p.tpmaze,
            "align" => b.align,
            "bear" => b.bear,
            "dragons" => b.dragons,
            "relics" => b.relics,
            "camp" => b.camp,
            "terms" => b.terms,
            "waypoints" => self.secrets.on,
            _ => self.solvers.config.on(name),
        }
    }

    /// The recognised room the player is in, once its facing is known.
    fn room(&self) -> Option<(&'static str, scan::Frame)> {
        self.scan.room().filter(|_| !self.dungeon.in_boss).and_then(|r| r.frame.map(|f| (r.def.name, f)))
    }

    /// Room scanning, the map and everything that depends on the room.
    fn tick_rooms(&mut self, host: &dyn ClientHost) {
        let Some(player) = host.local_player() else { return };
        let entity = player.entity();
        let (Some(at), Some(level)) = (entity.position_at(host, 1.0), entity.level(host)) else { return };
        self.here = Some(at.map(|v| v.floor() as i32));
        let clearing = !self.dungeon.in_boss;
        if clearing && self.ticks % 5 == 0 {
            self.scan.tick(host, level, at);
        }
        if clearing {
            self.world.fairy = self.scan.fairy();
        }
        let room = self.room();
        self.solvers.room = room;
        self.puzzles.tick(host, level, room, self.ticks);
        if let Some(turn) = entity.rotation(host) {
            self.puzzles.follow(at, turn);
        }
        if let Some((name, frame)) = room {
            self.secrets.near(name, frame, at);
        }
        let now = boss::Now {
            at,
            floor: &self.dungeon.floor,
            in_boss: self.dungeon.in_boss,
            blood: self.scan.room().is_some_and(|r| r.def.kind == "BLOOD"),
            ninth: &self.gear.ninth.id,
            ticks: self.ticks,
        };
        if let Some(message) = self.boss.tick(host, level, &now) {
            self.alert(&message);
            self.chime = true;
        }
        if self.ticks % 4 == 0 {
            self.map = (clearing && !self.scan.rooms.is_empty())
                .then(|| map::view(&self.scan, at));
        }
    }

    /// `/odin room`: what the mod knows about this room, for bug reports.
    fn describe_room(&self) -> Vec<Text> {
        let Some(room) = self.scan.room() else {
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
        let (Some((room, frame)), Some(here)) = (self.room(), self.here) else {
            return vec![prefixed("This room is not recognised yet.", "red")];
        };
        let text = match word {
            "add" => {
                let (at, what) = match self.secrets.recent_click() {
                    Some(at) => (at, "the block you clicked"),
                    None => (here, "where you stand"),
                };
                let count = self.secrets.add(room, frame, at, label);
                format!("Saved {what} in {room} ({count} there)")
            }
            "remove" if self.secrets.remove(room, frame, here) => format!("Removed the nearest point in {room}"),
            "remove" => format!("No points in {room}"),
            "clear" if label.is_empty() => {
                self.secrets.clear(room);
                format!("Cleared {room}")
            }
            _ => "/odin secret add [label] | remove | clear [all] | import [file name]".into(),
        };
        vec![prefixed(&text, "green")]
    }

    fn save(&mut self) {
        if !(self.ui.dirty || self.dirty || self.world.dirty || self.solvers.dirty || self.secrets.dirty) {
            return;
        }
        if let Some(path) = &self.save_path {
            // A failed write keeps the settings for this session only.
            let paul = format!("paul\t{}\n", self.dungeon.paul);
            let data = self.ui.serialize() + &self.splits.serialize() + &self.world.serialize() + &self.solvers.serialize() + &paul
                + &self.flags() + &self.secrets.serialize();
            let _ = std::fs::write(path, data);
        }
        self.ui.dirty = false;
        self.dirty = false;
        self.world.dirty = false;
        self.solvers.dirty = false;
        self.secrets.dirty = false;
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
        self.map = None;
        self.saves = Default::default();
        self.ticks_boss = Default::default();
        self.terminals = Default::default();
        self.room = None;
    }

    fn load(&mut self, data: &str) {
        self.ui.load(data);
        self.splits.load(data);
        self.world.load(data);
        self.solvers.load(data);
        self.secrets.load(data);
        for line in data.lines() {
            if let Some((name, on)) = line.strip_prefix("flag\t").and_then(|l| l.split_once('\t')) {
                if let Some(flag) = self.flag(name) {
                    *flag = on == "true";
                }
            }
        }
        self.dungeon.paul = data.lines().any(|l| l == "paul\ttrue");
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
        }
    }

    /// A server chat line. Returns what to add to chat.
    fn chat(&mut self, message: &str) -> Vec<Text> {
        let now = Instant::now();
        if message == "Starting in 1 second." {
            let run = matches!(self.location.island, Island::Dungeon | Island::Kuudra);
            if let Some(floor) = self.location.floor.clone().filter(|_| run) {
                self.splits.start(&floor);
            }
            return Vec::new();
        }
        if items::rag_cancelled(message) {
            self.alert("Ragnarock cancelled!");
        }
        if let Some(name) = self.saves.chat(message, &self.gear.head.lore, now) {
            self.alert(&format!("{name} saved you!"));
        }
        let news = self.splits.message(message, now);
        self.dirty |= !news.is_empty();
        let mut lines: Vec<Text> = news.iter().map(|n| prefixed(n, "gold")).collect();
        if self.location.island == Island::Dungeon {
            self.dungeon.chat(message);
            self.world.marks.chat(message);
            self.ticks_boss.chat(message, now);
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

    /// The chat reply to the text after `/odin`.
    fn run(&mut self, args: &str) -> Vec<Text> {
        match args.trim() {
            "" | "menu" => {
                self.ui.stop_editing();
                self.open_in = 2;
                Vec::new()
            }
            "hud" => {
                self.ui.start_editing();
                self.open_in = 2;
                Vec::new()
            }
            "way" => {
                self.ui.stop_editing();
                self.menu.switch(Tab::Waypoints);
                self.open_in = 2;
                Vec::new()
            }
            "hud reset" => {
                self.ui.reset();
                vec![prefixed("Layout reset", "green")]
            }
            command if command.split_whitespace().next() == Some("way") => self.world.command(command),
            command if command.split_whitespace().next() == Some("secret") => {
                self.secret(command.trim_start_matches("secret").trim())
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
                lines.extend(self.snapshot.sidebar.iter().filter_map(|line| {
                    let line = text::strip_codes(line);
                    (!line.trim().is_empty())
                        .then(|| prefixed(&format!("| {}", text::visible(&line)), "gray"))
                }));
                lines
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
                    None => Err("/odin | hud | hud reset | toggle <name> | way | pb | paul | where | doors | room | secret | lag | lag reset".into()),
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
    /// Hook and frame times, behind a lock of their own.
    lag: Arc<lag::Lag>,
}

/// The reply to the text after `/odin`. Lag needs only its own lock.
fn command(state: &Mutex<State>, lag: &lag::Lag, args: &str) -> Vec<Text> {
    match args.trim() {
        "lag" => lag.report(Instant::now()).iter().map(|l| prefixed(l, "white")).collect(),
        "lag reset" => {
            lag.reset(Instant::now());
            vec![prefixed("Lag times reset", "green")]
        }
        args => lock(state).run(args),
    }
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
        .map_or_else(|| id.replace('_', " "), |t| text::strip_codes(&text::raw(&t)));
    let glint = stack.components().is_some_and(|c| {
        let nbt = c.as_nbt();
        ["minecraft:enchantments", "minecraft:enchantment_glint_override"]
            .iter()
            .any(|key| nbt.get(&(*key).into()).is_some())
    });
    terminals::Stack { id, name, count: stack.count(), glint }
}

fn mark_terminal(
    host: &dyn ClientHost,
    kind: &terminals::Kind,
    goal: &mut Option<usize>,
    draw: &mut dyn mod_api::DrawContext,
) {
    let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return };
    let Some(boxes) = menu.slot_boxes(host) else { return };
    let slots: Vec<terminals::Stack> = (0..kind.size().min(boxes.len()))
        .map(|i| menu.slot(host, i).flatten().map(|s| stack_info(host, &s)).unwrap_or_default())
        .collect();
    for (slot, color, label) in terminals::solve(kind, &slots, goal) {
        let Some(Some([x, y, w, h])) = boxes.get(slot).copied() else { continue };
        draw.fill([x, y, w, h], color);
        if let Some(label) = label {
            draw.text(&label, [x + 4.0, y + 4.0], 0xFFFFFFFF, true);
        }
    }
}

#[mod_api::sunrise_mod]
impl Hooks for OdinPort {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = self.flame.set(registrar.particle_key("minecraft:flame"));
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
                "secret remove", "secret clear", "secret clear all", "secret import", "lag", "lag reset",
            ]
            .map(String::from)
            .into();
        paths.extend(ui::names().map(|n| format!("toggle {n}")));
        for path in paths {
            let (state, lag) = (self.state.clone(), self.lag.clone());
            let usage = format!("odin {path}").trim_end().to_string();
            event.commands.push(Command::new(&usage).executes_client(move |host, _| {
                let lines = command(&state, &lag, &path);
                reply(host, lines);
                Some(1)
            }));
        }
        let (state, lag) = (self.state.clone(), self.lag.clone());
        event.commands.push(Command::new("odin <args:text>").executes_client(move |host, inv| {
            if let Some(CommandArgumentValue::String(args)) = inv.argument("args") {
                let lines = command(&state, &lag, args);
                reply(host, lines);
            }
            Some(1)
        }));
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        let _timer = self.lag.time(lag::Hook::TickPost);
        let mut s = lock(&self.state);
        if s.save_path.is_none() {
            let path = host.config_dir().join(SAVE_FILE);
            if let Ok(data) = std::fs::read_to_string(&path) {
                s.load(&data);
            }
            s.save_path = Some(path);
        }
        s.save();
        s.ticks = s.ticks.wrapping_add(1);
        if s.open_in > 0 {
            s.open_in -= 1;
            if s.open_in == 0 {
                // The screen's hooks take the lock, so let go of it first.
                drop(s);
                host.mod_screen_open(MOD_ID);
                s = lock(&self.state);
            }
        }
        if host.mod_screen() != Some(MOD_ID) && s.open_in == 0 && s.ui.editing {
            s.ui.stop_editing();
        }
        // Every fourth tick is enough for gear and kinder to a phone.
        if s.ticks % 4 == 0 {
            let breaker = s.location.island == Island::Dungeon && s.ui.enabled("breaker");
            items::read(host, &mut s.gear, breaker);
        }
        let State { spring, gear, .. } = &mut *s;
        spring.tick(gear);
        let State { world, location, dungeon, gear, ticks, .. } = &mut *s;
        let had_mimic = dungeon.mimic;
        world.tick(host, location, dungeon, gear, *ticks);
        let found = dungeon.mimic && !had_mimic;
        if found && s.world.config.mimic {
            s.alert("Mimic killed!");
        }
        if found && s.world.config.mimic_party {
            // Failing only means the connection is gone; nothing to retry.
            let _ = host.send_chat("/pc Mimic Killed!");
        }
        if let Some(message) = s.world.marks.alert.take() {
            s.alert(message);
        }
        if s.ticks % POLL_TICKS == 0 {
            s.snapshot = location::read(host);
            s.location = location::parse(&s.snapshot);
            s.see_lobby();
            // Hypixel often reports 0 or 1 ms, which is not a real ping.
            s.performance.ping = host.client_session().client_latency().filter(|ms| *ms > 1);
            s.read_dungeon();
            if let Some([x, _, z]) = host.local_player().and_then(|p| p.entity().position_at(host, 1.0)) {
                s.dungeon.update_boss(x, z);
            }
        }
        if s.location.island == Island::Dungeon {
            let State { solvers, dungeon, ticks, .. } = &mut *s;
            solvers.tick(host, !dungeon.in_boss, &dungeon.floor, *ticks);
            s.tick_rooms(host);
            if let Some(report) = s.solvers.quiz_report(Instant::now()) {
                drop(s);
                reply(host, vec![prefixed(&report, "red")]);
                s = lock(&self.state);
            }
        } else {
            s.map = None;
        }
        if std::mem::take(&mut s.chime) {
            // Our own sound hook takes the lock, so let go of it first.
            drop(s);
            let _ = host.play_local_sound(&SoundPlay::ui("minecraft:block.note_block.pling"), 0);
            s = lock(&self.state);
        }
        if s.ticks % 2 == 0 {
            s.refresh_hud();
        }
        // Keep one hit area under each drawn button.
        if host.mod_screen() == Some(MOD_ID) {
            let areas = s.menu.hit_areas();
            let editing = s.ui.editing;
            if areas != s.mounted {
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

    fn client_chat_received(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ClientChatReceivedEvent<'_>,
    ) -> Flow {
        let _timer = self.lag.time(lag::Hook::Chat);
        if !event.system {
            return Flow::Continue;
        }
        let message = text::strip_codes(&text::raw(event.message));
        let mut s = lock(&self.state);
        if !s.location.in_skyblock {
            return Flow::Continue;
        }
        if event.overlay {
            s.stats.read(&message);
            if let Some((found, max)) = stats::room_secrets(&message) {
                s.room = Some((found, max, Instant::now()));
            }
        } else {
            let own = host.local_player().and_then(|p| p.entity().name(host));
            let added = s.world.chat(&message, own.as_deref());
            let mut lines = s.chat(&message);
            lines.extend(added.map(|m| prefixed(&m, "green")));
            if s.location.island == Island::Dungeon {
                if let Some(answer) = s.solvers.chat(host, &message) {
                    s.alert = Some((answer, Instant::now() + Duration::from_secs(6)));
                    s.chime = true;
                }
                if let Some(news) = s.boss.chat(&message, own.as_deref()) {
                    s.alert(&news);
                    s.chime = true;
                }
            }
            drop(s);
            reply(host, lines);
        }
        Flow::Continue
    }

    fn play_sound(&self, host: &mut dyn ClientHost, event: &mut PlaySoundEvent<'_>) {
        let _timer = self.lag.time(lag::Hook::Sound);
        if !event.starting {
            return;
        }
        let (id, pitch) = (event.original.identifier.as_str(), event.original.pitch);
        let mut s = lock(&self.state);
        let State { spring, gear, .. } = &mut *s;
        spring.sound(id, pitch, gear);
        if let Some(strength) = items::rag_cast(id, pitch, gear) {
            s.alert("Casted Rag");
            drop(s);
            if strength > 0 {
                reply(host, vec![prefixed(&format!("Gained strength: {strength}"), "red")]);
            }
        }
    }

    fn submit_custom_geometry(&self, host: &dyn ClientHost, event: &mut SubmitCustomGeometryEvent<'_>) {
        let _timer = self.lag.time(lag::Hook::Geometry);
        let s = lock(&self.state);
        if s.location.in_skyblock {
            s.world.draw(host, event.view.partial_tick, &mut *event.draw);
            let height = f64::from(s.spring.blocks());
            if s.world.config.spring_box && height > 0.0 {
                let feet = host.local_player().and_then(|p| p.entity().position_at(host, event.view.partial_tick));
                if let Some([x, y, z]) = feet {
                    let mut lines = Vec::new();
                    let min = [x, y + height, z];
                    draw::outline(min, min.map(|v| v + 1.0), draw::RED, &mut lines);
                    let _ = event.draw.lines(&lines);
                }
            }
            s.solvers.draw(host, &mut *event.draw);
            if s.location.island == Island::Dungeon {
                let feet = host.local_player().and_then(|p| p.entity().position_at(host, event.view.partial_tick));
                if let Some([x, y, z]) = feet {
                    s.puzzles.draw(&mut *event.draw, [x, y + 1.62, z]);
                }
                if let Some((name, frame)) = s.room() {
                    s.secrets.draw(&mut *event.draw, name, frame);
                }
                s.boss.draw(&mut *event.draw);
            }
        }
    }

    fn client_packet_send(&self, _host: &dyn ClientHost, event: &mut ClientPacketSendEvent<'_>) -> Flow {
        let _timer = self.lag.time(lag::Hook::PacketSend);
        if event.packet.id.to_string() == "minecraft:use_item_on" {
            lock(&self.state).world.clicked();
        }
        Flow::Continue
    }

    fn right_click_block(&self, _host: HostSide, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let _timer = self.lag.time(lag::Hook::RightClick);
        let click = event.click;
        // One click per hand arrives; the main hand is enough.
        if click.side == LogicalSide::Client && click.hand == Hand::Main {
            let mut s = lock(&self.state);
            if s.location.island == Island::Dungeon {
                let room = s.room();
                s.puzzles.clicked(click.pos);
                s.secrets.clicked(room, click.pos);
            }
        }
        Flow::Continue
    }

    /// Teleport pads are followed from the moment the server moves the player.
    /// The server's time packets give its tick rate.
    fn client_packet(&self, _host: &mut dyn ClientHost, event: &mut ClientPacketEvent<'_>) {
        let _timer = self.lag.time(lag::Hook::Packet);
        match event.packet.id.to_string().as_str() {
            "minecraft:player_position" => lock(&self.state).puzzles.teleport_packet(),
            "minecraft:set_time" => lock(&self.state).performance.tps.packet(Instant::now()),
            _ => {}
        }
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPreEvent) {
        let _timer = self.lag.time(lag::Hook::TickPre);
        let mut s = lock(&self.state);
        if s.location.island != Island::Dungeon {
            return;
        }
        let Some(player) = host.local_player() else { return };
        if let (Some(at), Some(turn)) = (player.entity().position_at(host, 1.0), player.entity().rotation(host)) {
            s.puzzles.follow(at, turn);
        }
    }

    fn client_particle_add(&self, event: &mut ClientParticleAddEvent<'_>) -> Flow {
        if self.flame.get() == Some(&event.options.key()) {
            lock(&self.state).boss.flame(*event.pos);
        }
        Flow::Continue
    }

    fn client_level_unload(&self, _host: &mut dyn ClientHost, _event: &mut ClientLevelUnloadEvent<'_>) {
        let mut s = lock(&self.state);
        s.world.leave();
        s.performance.tps = Default::default();
    }

    fn client_block_changed(&self, host: &dyn ClientHost, event: &mut ClientBlockChangedEvent<'_>) {
        let _timer = self.lag.time(lag::Hook::BlockChanged);
        let mut s = lock(&self.state);
        if s.location.island != Island::Dungeon {
            return;
        }
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        s.solvers.block_changed(host, pos, event.old, event.new);
        if let (Some(old), Some(new)) = (event.old.block().id(host), event.new.block().id(host)) {
            s.puzzles.block_changed(pos, old, new);
        }
        if s.dungeon.in_boss {
            let short = |b: mod_api::BlockState| b.block().id(host).unwrap_or_default().trim_start_matches("minecraft:");
            s.boss.block_changed(pos, short(event.old), short(event.new));
        }
        if !s.dungeon.in_boss || !matches!(s.dungeon.floor.as_str(), "F6" | "M6") {
            return;
        }
        let pot = event.new.block().id(host).is_some_and(|id| {
            id == "minecraft:flower_pot" || id.starts_with("minecraft:potted_")
        });
        if pot {
            let State { world, dungeon, .. } = &mut *s;
            world.marks.pot(pos, &dungeon.floor);
        }
    }

    fn render_frame_post(&self, _host: &mut dyn ClientHost, event: &mut RenderFramePostEvent) {
        self.lag.record(lag::Hook::Frame, event.elapsed, Instant::now());
        lock(&self.state).performance.frame(event.elapsed);
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        let _timer = self.lag.time(lag::Hook::Gui);
        if host.hud_mode() != HudMode::AllVisible
            || host.debug_overlay_visible()
            || host.mod_screen() == Some(MOD_ID)
        {
            return;
        }
        lock(&self.state).draw(&mut *event.draw);
    }

    /// An "Odin" button on the pause menu.
    fn screen_init_post(&self, _host: &dyn ClientHost, event: &mut ScreenInitPostEvent<'_>) {
        let _timer = self.lag.time(lag::Hook::ScreenInit);
        if event.screen.mod_screen == Some(MOD_ID) {
            lock(&self.state).mounted.clear();
        }
        lock(&self.state).solvers.rubix = None;
        if matches!(event.screen.id, "pause" | "paused") {
            event.widgets.add_button(Button::new([4.0, 4.0, 60.0, 20.0], Text::literal("Odin"), |_, host| {
                host.mod_screen_open_child(MOD_ID);
            }));
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        let _timer = self.lag.time(lag::Hook::ScreenRender);
        if let Some(title) = event.screen.title {
            let title = text::strip_codes(&text::raw(title));
            if let Some(kind) = terminals::kind(&title) {
                let mut s = lock(&self.state);
                if s.location.island == Island::Dungeon && s.solvers.config.terminals {
                    mark_terminal(host, &kind, &mut s.solvers.rubix, &mut *event.draw);
                }
            }
        }
        if event.screen.mod_screen == Some(MOD_ID) {
            lock(&self.state).draw_screen(&mut *event.draw, event.screen.mouse);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn menu_rows_match_their_switches_and_paul_is_saved() {
        let mut s = State::default();
        for tab in [Tab::Hud, Tab::Dungeon, Tab::World, Tab::Solve, Tab::Waypoints, Tab::Times] {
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
        assert_eq!(menu::HUD.len() + menu::DUNGEON.len(), ui::COUNT);
        s.load("paul\ttrue\n");
        assert!(s.dungeon.paul);
        // Every Solve switch works and survives a restart.
        for (i, (name, _)) in solvers::LIST.into_iter().enumerate() {
            assert_eq!(SOLVE[i].0, name);
        }
        for (name, _) in SOLVE {
            assert!(s.solver_on(name), "{name}");
            *s.flag(name).unwrap() = false;
            assert!(!s.solver_on(name), "{name}");
            let mut other = State::default();
            other.load(&(s.solvers.serialize() + &s.flags()));
            assert!(!other.solver_on(name), "{name}");
        }
    }
}
