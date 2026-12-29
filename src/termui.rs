//! The glue of `clicks` and `cover` to the game. On the normal window wrong
//! taps are only dropped: by the mouse hooks, by widgets over the wrong slots,
//! and for touch and the MOUSE button (which the game hands to neither) by
//! stopping the click's packet. The custom look is our own screen over the
//! open menu, where one press sends at most one click.
use crate::clicks::{self, Config, Guard, Layout};
use crate::cover::{Cover, Ghost, Pass, Step};
use crate::location::Island;
use crate::menu::MOD_ID;
use crate::fresh::Fresh;
use crate::{State, lock, stack_info, terminals, text};
use mod_api::{ClientHost, ContainerClickRequest, DrawContext, InteractionKey, MenuRef, ScreenWidget, ScreenWidgetId};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A widget over the whole screen: larger than any.
const WHOLE: [f32; 4] = [0.0, 0.0, 4000.0, 4000.0];
/// How long a panel stands in for a window that is still loading.
const STAND_IN: Duration = Duration::from_secs(1);

/// What the custom screen shows.
struct Scene {
    title: String,
    kind: terminals::Kind,
    view: Vec<terminals::Stack>,
    marks: Vec<terminals::Mark>,
}

/// A scene laid out for the screen it was last drawn on.
struct Drawn {
    scene: Arc<Scene>,
    layout: Layout,
    faces: Vec<(u32, String)>,
    /// Screen size and largest square.
    made_for: ([f32; 2], f32),
}

/// Whether the pointer is known to be empty, or to hold something. The game
/// answers None for a menu it cannot read and Some(None) for an empty pointer.
fn empty<T>(carried: Option<Option<T>>) -> bool {
    matches!(carried, Some(None))
}

fn holding<T>(carried: Option<Option<T>>) -> bool {
    matches!(carried, Some(Some(_)))
}

/// The terminal slots of the window shown, and where they are.
#[derive(Clone, PartialEq)]
pub struct Want {
    menu: MenuRef,
    rects: Vec<(usize, [f32; 4])>,
}

fn slot_at(rects: &[(usize, [f32; 4])], at: [f32; 2]) -> Option<usize> {
    rects.iter().find(|r| crate::ui::contains(r.1, at)).map(|r| r.0)
}

/// The terminal window as read last.
#[derive(Default)]
struct Read {
    menu: Option<MenuRef>,
    /// The slots, after the ghost fix.
    slots: Vec<terminals::Stack>,
    /// Something is held that is not our own doing.
    held: bool,
    /// The pointer was not known to be empty.
    full: bool,
    boxes: Option<Vec<Option<[f32; 4]>>>,
    /// What the solver marked in `slots`, for which kind, and the Rubix goal.
    marks: Option<(terminals::Kind, Option<usize>, Vec<terminals::Mark>)>,
}

/// What a clicked slot held before the game moved it on its own: what is on the
/// pointer, if that was empty before, or else what was settled there.
fn before(was_empty: bool, carried: Option<terminals::Stack>, left: terminals::Stack, settled: terminals::Stack) -> terminals::Stack {
    match carried {
        Some(mut taken) if was_empty => {
            if taken.id == left.id {
                taken.count += left.count;
            }
            taken
        }
        _ if settled.id.is_empty() => left,
        _ => settled,
    }
}

#[derive(Default)]
pub struct TermUi {
    fresh: Fresh<(MenuRef, String, [f32; 2])>,
    read: Read,
    /// The screen size last drawn on.
    pub size: [f32; 2],
    pub config: Config,
    guard: Guard,
    kind: Option<terminals::Kind>,
    want: Option<Want>,
    mounted: Option<(Want, Vec<ScreenWidgetId>)>,
    /// The button whose press was dropped: its release is dropped too.
    eat: Option<i32>,
    /// The wrong slots, one bit each, as the widgets read them: the engine
    /// asks often, so they are worked out only when something changed.
    wrong: Arc<AtomicU64>,
    /// Those bits are up to date.
    judged: bool,
    cover: Cover<MenuRef>,
    /// The covered window's title, which cannot be asked while covered.
    title: String,
    /// What the screen shows, and whether it is the window's own contents and
    /// may be tapped.
    panel: Option<(Arc<Scene>, bool)>,
    drawn: Option<Drawn>,
    /// The last scene read from a window, and its title and when.
    last: Option<(String, Arc<Scene>, Instant)>,
    /// The "Terminal size" that did not fit the screen.
    too_small: Option<u8>,
    /// The window or the waiting clicks changed since the scene was built.
    dirty: bool,
    /// Left click goal of the Rubix panel.
    left_goal: Option<usize>,
    pass: Pass,
    ghost: Ghost<MenuRef>,
    /// For `/odin where`: clicks sent and dropped since last asked, and why
    /// our screen is not up.
    sent: u32,
    blocked: u32,
    why: &'static str,
}

impl TermUi {
    /// The screen changed: its widgets and what was drawn are gone. Which menu
    /// is covered is kept, to tell Escape from a new window.
    pub fn closed(&mut self) {
        (self.kind, self.want, self.mounted) = (None, None, None);
        self.show(None);
        self.wrong.store(0, Ordering::Relaxed);
        self.judged = false;
        self.fresh.forget();
        self.read = Read::default();
    }

    /// Our screen is over a terminal.
    pub fn covering(&self) -> bool {
        self.cover.menu().is_some()
    }

    /// The menu or HUD editor takes our screen. True if it was over a terminal.
    pub fn give_up_screen(&mut self) -> bool {
        let was = self.covering();
        self.cover.forget();
        self.show(None);
        was
    }

    fn show(&mut self, panel: Option<(Arc<Scene>, bool)>) {
        self.panel = panel;
    }

    fn stand_in(&self, title: &str) -> Option<Arc<Scene>> {
        let last = self.last.as_ref().filter(|l| l.0 == title && l.2.elapsed() < STAND_IN)?;
        Some(last.1.clone())
    }

    pub fn draw(&mut self, draw: &mut dyn DrawContext) {
        let Some((scene, _)) = &self.panel else { return };
        let made_for = (draw.size(), self.config.cell());
        if !self.drawn.as_ref().is_some_and(|d| Arc::ptr_eq(&d.scene, scene) && d.made_for == made_for) {
            let Some(layout) = clicks::layout(&scene.kind, made_for.0, made_for.1) else {
                // The next frame takes our screen off.
                (self.drawn, self.too_small) = (None, Some(self.config.size));
                return;
            };
            let faces = clicks::faces(&scene.kind, &layout.squares, &scene.view, &scene.marks);
            self.drawn = Some(Drawn { scene: scene.clone(), layout, faces, made_for });
        }
        if let Some(d) = &self.drawn {
            clicks::draw_panel(draw, &d.scene.title, &d.layout, &d.faces);
        }
    }

    /// The `/odin where` line, and the counts start over.
    pub fn report(&mut self) -> String {
        let look = if self.config.term_gui { "Custom" } else { "Overlay" };
        let screen = match self.covering() {
            true => "shown".into(),
            false if self.why.is_empty() => "not shown (no terminal yet)".into(),
            false => format!("not shown ({})", self.why),
        };
        let (sent, blocked) = (std::mem::take(&mut self.sent), std::mem::take(&mut self.blocked));
        format!("Terminals: look {look} | screen {screen} | clicks sent {sent} | blocked {blocked}")
    }

    /// Forgets all but the settings and the covered menu, which the next frame
    /// lets go of.
    pub fn leave(&mut self) {
        self.closed();
        let cover = std::mem::take(&mut self.cover);
        *self = Self { config: self.config, wrong: self.wrong.clone(), cover, ..Default::default() };
    }

    /// True once for the release that follows a dropped press.
    pub fn release(&mut self, button: i32) -> bool {
        let eaten = self.eat == Some(button);
        if eaten {
            self.eat = None;
        }
        eaten
    }
}

impl State {
    /// Every frame of a terminal's own window: what it holds, and where its
    /// slots are.
    pub fn term_watch(&mut self, host: &dyn ClientHost, title: &str, kind: &terminals::Kind) {
        if !self.termui.config.block_terms {
            return;
        }
        (self.termui.kind, self.termui.want) = (None, None);
        if self.location.island != Island::Dungeon {
            return;
        }
        let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return };
        self.term_read(host, menu, title, kind);
        let Some(boxes) = &self.termui.read.boxes else { return };
        let slots = boxes.iter().take(kind.size()).enumerate();
        // The game's own slot reaches one pixel further on each side.
        let rects = slots.filter_map(|(i, b)| b.map(|[x, y, w, h]| (i, [x - 1.0, y - 1.0, w + 2.0, h + 2.0])));
        self.termui.want = Some(Want { menu, rects: rects.collect() });
        self.termui.kind = Some(kind.clone());
        if !self.termui.judged {
            self.term_judge(Instant::now());
        }
    }

    /// What our screen would show for this window: the scene and whether it may
    /// be tapped. None leaves the window as it is. The terminal is solved only
    /// when something changed.
    fn term_scene(
        &mut self,
        host: &dyn ClientHost,
        menu: MenuRef,
        title: &str,
        kind: &terminals::Kind,
    ) -> Result<(Arc<Scene>, bool), &'static str> {
        if !self.termui.config.term_gui {
            return Err("look is Overlay");
        }
        if self.location.island != Island::Dungeon {
            return Err("not in a dungeon");
        }
        if self.termui.too_small == Some(self.termui.config.size) {
            return Err("screen too small for this Terminal size");
        }
        // What a click needs must be readable, and the pointer empty.
        if clicks::window_of(&format!("{menu:?}")).is_none() || menu.state_id(host).is_none() {
            return Err("window number not readable");
        }
        if self.termui.guard.title != title {
            self.termui.left_goal = None;
        }
        self.term_read(host, menu, title, kind);
        if self.termui.read.full {
            return Err("an item is on the pointer");
        }
        let now = Instant::now();
        let built = self.termui.last.as_ref().filter(|l| l.0 == title && !self.termui.dirty);
        let fresh = match built {
            Some(last) => Some(last.1.clone()),
            None => match self.termui.guard.view(kind, &mut self.termui.left_goal, true) {
                None => None,
                // Something to press with no square for it.
                Some((_, marks)) if !clicks::shows_all(kind, &marks) => return Err("an answer has no square"),
                Some((view, marks)) => {
                    self.termui.dirty = false;
                    let title = clicks::heading(kind, &view, &marks);
                    Some(Arc::new(Scene { title, kind: kind.clone(), view, marks }))
                }
            },
        };
        if let Some(scene) = &fresh {
            self.termui.last = Some((title.into(), scene.clone(), now));
            return Ok((scene.clone(), true));
        }
        // The server reopens the window after a click: the last scene, which
        // takes no tap, stays until the new one is there.
        let scene = self.termui.stand_in(title).ok_or("contents not in yet")?;
        Ok((scene, false))
    }

    /// A tap on the custom screen: the click to send, if the square under it
    /// is one to press.
    fn term_tap(&mut self, host: &dyn ClientHost, at: [f32; 2]) -> Option<ContainerClickRequest> {
        let Some((scene, true)) = &self.termui.panel else { return None };
        let drawn = self.termui.drawn.as_ref().filter(|d| Arc::ptr_eq(&d.scene, scene))?;
        let (slot, kind) = (drawn.layout.slot_at(at)?, scene.kind.clone());
        let menu = self.termui.cover.menu()?;
        if host.local_player()?.container_menu(host) != Some(menu) {
            return None;
        }
        let title = self.termui.title.clone();
        self.termui.fresh.forget();
        self.term_read(host, menu, &title, &kind);
        let window = clicks::window_of(&format!("{menu:?}"));
        let (state, empty) = (menu.state_id(host), !self.termui.read.full);
        let request = self.termui.guard.press(&kind, &mut self.termui.left_goal, slot, window, state, empty, Instant::now());
        self.termui.dirty |= request.is_some();
        request
    }

    /// The window's slots, read only when they may have changed. The guard
    /// looks every time, for its timers.
    fn term_read(&mut self, host: &dyn ClientHost, menu: MenuRef, title: &str, kind: &terminals::Kind) {
        self.term_load(host, menu, title, kind);
        self.term_look(title);
    }

    fn term_load(&mut self, host: &dyn ClientHost, menu: MenuRef, title: &str, kind: &terminals::Kind) {
        if !self.termui.fresh.due((menu, title.into(), self.termui.size)) {
            return;
        }
        let now = (0..kind.size()).map(|i| menu.slot(host, i).flatten());
        let mut slots = self.term_cache.update(title, now, |s| stack_info(host, s));
        let carried = menu.carried(host);
        let (full, carried) = (!empty(carried.clone()), holding(carried));
        let held = self.termui.ghost.apply(menu, &mut slots, carried);
        let marks = self.termui.read.marks.take().filter(|_| self.termui.read.slots == slots);
        self.termui.read = Read { menu: Some(menu), slots, held, full, boxes: menu.slot_boxes(host), marks };
    }

    fn term_look(&mut self, title: &str) {
        let (slots, held) = (std::mem::take(&mut self.termui.read.slots), self.termui.read.held);
        self.term_see(title, &slots, held);
        self.termui.read.slots = slots;
    }

    /// The solver's marks over the normal window.
    pub fn mark_terminal(&mut self, host: &dyn ClientHost, title: &str, kind: &terminals::Kind, draw: &mut dyn DrawContext) {
        let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return };
        self.term_read(host, menu, title, kind);
        let (read, goal) = (&mut self.termui.read, &mut self.solvers.rubix);
        let Some(boxes) = &read.boxes else { return };
        if !read.marks.as_ref().is_some_and(|m| m.0 == *kind && m.1 == *goal) {
            let marks = terminals::solve(kind, &read.slots, goal);
            read.marks = Some((kind.clone(), *goal, marks));
        }
        let guard = &self.termui.guard;
        for (slot, color, label) in read.marks.iter().flat_map(|m| &m.2).filter(|m| !guard.chosen(m.0)) {
            let Some(Some([x, y, w, h])) = boxes.get(*slot).copied() else { continue };
            draw.fill([x, y, w, h], *color);
            if let Some(label) = label {
                draw.text(label, [x + 4.0, y + 4.0], 0xFFFFFFFF, true);
            }
        }
    }

    fn term_see(&mut self, title: &str, slots: &[terminals::Stack], holding: bool) {
        let changed = self.termui.guard.see(title, slots, holding, Instant::now());
        self.termui.dirty |= changed;
        self.termui.judged &= !changed;
    }

    fn term_judge(&mut self, now: Instant) {
        let Some(kind) = &self.termui.kind else { return };
        let bits = self.termui.guard.wrong(kind, &mut self.solvers.rubix, now);
        self.termui.wrong.store(bits, Ordering::Relaxed);
        self.termui.judged = true;
    }

    /// A real mouse press. True to drop it.
    pub fn term_press(&mut self, host: &dyn ClientHost, mouse: [f32; 2], button: i32) -> bool {
        self.termui.eat = None;
        let (Some(want), Some(kind)) = (&self.termui.want, self.termui.kind.clone()) else { return false };
        // Only the terminal's own slots, and the two buttons that click.
        let (Some(slot), menu, 0 | 1) = (slot_at(&want.rects, mouse), want.menu, button) else { return false };
        if host.local_player().and_then(|p| p.container_menu(host)) != Some(menu) {
            return false;
        }
        let title = self.termui.guard.title.clone();
        self.termui.fresh.forget();
        self.term_read(host, menu, &title, &kind);
        let (now, right) = (Instant::now(), button == 1);
        if self.termui.guard.allows(&kind, &mut self.solvers.rubix, slot, right, now) {
            self.term_allowed(slot, right, now);
            return false;
        }
        self.termui.blocked += 1;
        self.termui.eat = Some(button);
        true
    }

    /// A press that goes on to the slot. The widgets over the slots are
    /// asked about this same press after us, so they are judged as before it:
    /// counting the click first would let the slot's own widget take it.
    fn term_allowed(&mut self, slot: usize, right: bool, now: Instant) {
        self.term_judge(now);
        self.termui.guard.clicked(slot, right, now);
        self.termui.pass.set(Some(slot), now);
        // The next frame judges with the click counted.
        self.termui.judged = false;
    }

    /// A click's packet with the pointer on terminal slot `under`, the button
    /// unknown. True to drop it: only a slot wrong for both buttons is.
    fn term_verdict(&mut self, under: Option<usize>, now: Instant) -> bool {
        if self.termui.pass.take(under, now) {
            return false;
        }
        let (Some(kind), Some(slot)) = (self.termui.kind.clone(), under) else { return false };
        if self.termui.guard.wrong(&kind, &mut self.solvers.rubix, now) >> slot & 1 == 1 {
            self.termui.blocked += 1;
            return true;
        }
        // Which way a Rubix pane turns depends on the button: the server says.
        if kind != terminals::Kind::Rubix {
            self.termui.guard.clicked(slot, false, now);
            self.term_judge(now);
        }
        false
    }

    /// The window afresh while a click is being sent: the game has moved the
    /// clicked item already, so that slot is put back.
    fn term_reread(&mut self, host: &dyn ClientHost, menu: MenuRef, slot: usize, kind: &terminals::Kind) {
        let was_empty = self.termui.read.menu != Some(menu) || !self.termui.read.full;
        let title = self.termui.guard.title.clone();
        self.termui.fresh.forget();
        self.term_load(host, menu, &title, kind);
        let carried = menu.carried(host).flatten().map(|s| stack_info(host, &s));
        let settled = self.termui.guard.settled(slot);
        if let Some(left) = self.termui.read.slots.get_mut(slot) {
            *left = before(was_empty, carried, std::mem::take(left), settled);
        }
        // What this very click put on the pointer does not hide the window.
        self.termui.read.held &= !was_empty;
        self.term_look(&title);
        // What was put back is not what the window shows.
        self.termui.fresh.forget();
    }

    /// `minecraft:container_click` about to be sent. True to stop it.
    pub fn term_gate(&mut self, host: &dyn ClientHost) -> bool {
        let shown = self.termui.want.as_ref().filter(|w| {
            host.local_player().and_then(|p| p.container_menu(host)) == Some(w.menu)
        });
        let under = shown.and_then(|w| Some((w.menu, slot_at(&w.rects, host.cursor())?)));
        if let (Some((menu, slot)), Some(kind)) = (under, self.termui.kind.clone()) {
            self.term_reread(host, menu, slot, &kind);
        }
        if !self.term_verdict(under.map(|u| u.1), Instant::now()) {
            return false;
        }
        // The game already moved the item here: remember what is really there.
        if let Some((menu, slot)) = under {
            let now = menu.slot(host, slot).flatten().map(|s| stack_info(host, &s)).unwrap_or_default();
            let held = self.termui.guard.settled(slot);
            self.termui.ghost.dropped(menu, slot, held, now);
        }
        true
    }
}

/// Once a frame while a terminal may be open, before it is drawn: puts our
/// screen over the window, keeps it or takes it off. The server reopens the
/// window after every click, which takes our screen with it. False once there
/// is nothing to watch.
pub fn frame(host: &mut dyn ClientHost, state: &Arc<Mutex<State>>) -> bool {
    let Some(open) = host.local_player().and_then(|p| p.container_menu(host)) else {
        lock(state).termui.give_up_screen();
        return false;
    };
    let shown = host.mod_screen() == Some(MOD_ID);
    let covered = {
        let s = lock(state);
        s.termui.cover.menu().filter(|m| *m == open).map(|_| s.termui.title.clone())
    };
    let title = match covered {
        Some(title) if shown => Some(title),
        _ if shown => None,
        _ => host.screen_title().map(|t| text::strip_codes(&t)),
    };
    let terminal = title.and_then(|t| Some((terminals::kind(&t)?, t)));
    let (step, panel) = {
        let mut s = lock(state);
        let scene = terminal.as_ref().map(|(kind, title)| s.term_scene(host, open, title, kind));
        let step = s.termui.cover.step(open, shown, matches!(scene, Some(Ok(_))));
        let panel = match scene {
            Some(Ok(panel)) => Some(panel),
            Some(Err(why)) => {
                s.termui.why = why;
                None
            }
            None => None,
        };
        match step {
            Step::Keep => {
                s.termui.show(panel.clone());
                s.term_melody(host, terminal.as_ref().map(|t| (&t.0, t.1.as_str())));
            }
            Step::Open => {}
            _ => s.termui.show(None),
        }
        if step == Step::Close {
            s.termui.why = "closed with Escape";
        }
        (step, panel)
    };
    // Not under the lock: these fire hooks of ours.
    match step {
        Step::Open => {
            let up = host.mod_screen_open_over_menu(MOD_ID);
            if up {
                add_tap_area(host, state);
            }
            let mut s = lock(state);
            if up {
                if s.ui.editing {
                    s.ui.stop_editing();
                }
                s.sim.close();
                s.mounted.clear();
                (s.termui.want, s.termui.mounted) = (None, None);
                s.termui.cover.opened(open);
                s.termui.title = terminal.as_ref().map(|t| t.1.clone()).unwrap_or_default();
                s.termui.show(panel);
            } else {
                s.termui.why = "the game would not open it";
            }
        }
        // A resize drops the widget.
        Step::Keep => {
            if host.screen_widgets().is_some_and(|w| w.children().is_empty()) {
                add_tap_area(host, state);
            }
        }
        Step::Uncover => host.mod_screen_close(MOD_ID),
        Step::Close => {
            open.close(host);
        }
        Step::Nothing => {}
    }
    terminal.is_some() || lock(state).termui.covering()
}

impl State {
    /// The window is not drawn while covered, so the Melody call is made here.
    pub fn term_melody(&mut self, host: &dyn ClientHost, terminal: Option<(&terminals::Kind, &str)>) {
        let goldor = self.location.island == Island::Dungeon && self.dungeon.in_boss && self.dungeon.floor_number() == 7;
        let live = self.announce.live("a-melody") || self.announce.live("a-melody-at");
        let Some((kind @ terminals::Kind::Melody, title)) = terminal else { return };
        if goldor && live {
            let menu = host.local_player().and_then(|p| p.container_menu(host));
            let row = menu.and_then(|menu| {
                self.term_read(host, menu, title, kind);
                self.termui.read.slots.iter().rposition(|s| s.id == "lime_stained_glass_pane").map(|i| i / 9)
            });
            self.announce.melody(row, Instant::now());
        }
    }
}

/// Sends one of our own clicks. Sending fires our packet hook, so the lock is
/// let go first; the hook passes this one.
fn send_tap(state: &Mutex<State>, send: impl FnOnce() -> bool) -> bool {
    lock(state).termui.pass.set(None, Instant::now());
    let sent = send();
    let mut s = lock(state);
    s.termui.pass.clear();
    if sent {
        s.termui.sent += 1;
    } else {
        s.termui.guard.unsent();
    }
    sent
}

/// Takes every press on the custom screen.
struct TapArea(Arc<Mutex<State>>);

impl ScreenWidget for TapArea {
    fn bounds(&self) -> [f32; 4] {
        WHOLE
    }

    fn should_take_focus_after_interaction(&self) -> bool {
        false
    }

    /// One press sends one packet or none: no retry, nothing kept.
    fn mouse_clicked(&mut self, host: &mut dyn ClientHost, mouse: [f32; 2], button: i32, _: u32, _: bool) -> bool {
        if !matches!(button, 0 | 1) {
            return false;
        }
        let request = lock(&self.0).term_tap(host, mouse);
        if let Some(request) = request {
            send_tap(&self.0, || host.container_click(&request).is_ok_and(|packet| host.send_packet(packet).is_ok()));
        }
        true
    }
}

fn add_tap_area(host: &mut dyn ClientHost, state: &Arc<Mutex<State>>) {
    if let Some(widgets) = host.screen_widgets() {
        widgets.add_widget(Box::new(TapArea(state.clone())));
    }
}

/// Over one slot of the normal window. There while its bit is set, which is
/// read without the lock.
struct TermHit {
    bits: Arc<AtomicU64>,
    bit: usize,
    rect: [f32; 4],
}

impl ScreenWidget for TermHit {
    fn bounds(&self) -> [f32; 4] {
        self.rect
    }

    fn active(&self) -> bool {
        self.bits.load(Ordering::Relaxed) >> self.bit & 1 == 1
    }

    fn should_take_focus_after_interaction(&self) -> bool {
        false
    }

    /// The game hands the tap to no slot, whatever is answered here.
    fn mouse_clicked(&mut self, _: &mut dyn ClientHost, _: [f32; 2], _: i32, _: u32, _: bool) -> bool {
        false
    }
}

/// From the tick: puts the widgets over the terminal's slots.
pub fn mount(host: &mut dyn ClientHost, state: &Arc<Mutex<State>>) {
    let (want, mounted) = {
        let s = lock(state);
        if s.termui.covering() || s.termui.want.is_none() && s.termui.mounted.is_none() {
            return;
        }
        (s.termui.want.clone(), s.termui.mounted.clone())
    };
    let open = host.local_player().and_then(|p| p.container_menu(host));
    let want = want.filter(|w| open == Some(w.menu));
    let Some(widgets) = host.screen_widgets() else { return };
    // A resize drops them.
    let alive = mounted.as_ref().is_some_and(|m| widgets.children().iter().any(|c| m.1.first() == Some(&c.id)));
    // A new window is a new screen, with none of the old widgets.
    if alive && mounted.as_ref().map(|m| &m.0.rects) == want.as_ref().map(|w| &w.rects) {
        return;
    }
    for id in mounted.into_iter().flat_map(|m| m.1) {
        widgets.remove(id);
    }
    let new = want.map(|want| {
        let bits = lock(state).termui.wrong.clone();
        let ids = want.rects.iter().map(|&(bit, rect)| widgets.add_widget(Box::new(TermHit { bits: bits.clone(), bit, rect })));
        let ids = ids.collect();
        (want, ids)
    });
    lock(state).termui.mounted = new;
}

impl State {
    /// Whether a right click in the world may go through, by Odin's rules for
    /// Arrow Align and Simon Says. Sneaking always may.
    pub fn use_allowed(&mut self, host: &dyn ClientHost) -> bool {
        use mod_api::CrosshairTarget;
        let config = self.termui.config;
        if self.location.island != Island::Dungeon || !(self.dungeon.in_boss && self.dungeon.floor_number() == 7) {
            return true;
        }
        let sneaks = || host.local_player().is_some_and(|p| p.entity().is_shift_key_down(host) == Some(true));
        let allowed = match host.crosshair_target() {
            Some(CrosshairTarget::Block { pos, .. }) => {
                let start = config.block_start.then_some(config.starts);
                self.solvers.simon.allows([pos.x, pos.y, pos.z], config.block_simon, start)
            }
            // The arrows also count your own clicks, with blocking off too.
            Some(CrosshairTarget::Entity { entity, .. }) if config.block_align || self.boss.config.align => {
                let level = host.local_player().and_then(|p| p.entity().level(host));
                let at = self.boss.frame_at(host, entity);
                return level.zip(at).is_none_or(|(level, at)| self.boss.frame_click(host, level, at, config.block_align, sneaks()));
            }
            _ => true,
        };
        allowed || sneaks()
    }
}

/// Only the main hand's use key is judged: cancelling it ends the whole click.
pub fn judges(key: InteractionKey, hand: mod_api::Hand) -> bool {
    key == InteractionKey::Use && hand == mod_api::Hand::Main
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_release_of_a_dropped_press_is_dropped() {
        let mut ui = TermUi::default();
        assert!(!ui.release(0));
        ui.eat = Some(0);
        assert!(!ui.release(1));
        // The screen may be reopened between the two.
        ui.closed();
        assert!(ui.release(0) && !ui.release(0));
    }

    /// Panes with slot 11 still red and slot 12 already green.
    fn panes() -> State {
        let stack = |id: &str| terminals::Stack { id: id.into(), count: 1, ..Default::default() };
        let mut slots = vec![stack("black_stained_glass_pane"); terminals::Kind::Panes.size()];
        (slots[11], slots[12]) = (stack("red_stained_glass_pane"), stack("lime_stained_glass_pane"));
        let mut s = State::default();
        s.termui.kind = Some(terminals::Kind::Panes);
        s.term_see("Correct all the panes!", &slots, false);
        s
    }

    #[test]
    fn the_gate_stops_a_wrong_slot_and_passes_the_rest() {
        let (mut s, now) = (panes(), Instant::now() + Duration::from_secs(1));
        assert!(s.term_verdict(Some(12), now) && s.term_verdict(Some(0), now));
        // No slot, or no terminal known.
        assert!(!s.term_verdict(None, now));
        assert!(!State::default().term_verdict(Some(12), now));
        // A judged click passes once, then the slot is judged.
        s.termui.pass.set(Some(12), now);
        assert!(!s.term_verdict(Some(12), now) && s.term_verdict(Some(12), now));
        assert_eq!(s.termui.blocked, 3);
        assert!(!s.term_verdict(Some(11), now));
    }

    #[test]
    fn an_allowed_press_is_not_taken_by_its_own_widget() {
        let (mut s, now) = (panes(), Instant::now() + Duration::from_secs(1));
        s.term_allowed(11, false, now);
        let bits = s.termui.wrong.load(Ordering::Relaxed);
        assert!(bits >> 11 & 1 == 0 && bits >> 12 & 1 == 1);
        assert!(!s.termui.judged && s.termui.guard.waiting(11));
    }

    #[test]
    fn a_clicked_slot_is_judged_on_what_it_held() {
        let stack = |id: &str, count| terminals::Stack { id: id.into(), count, ..Default::default() };
        let (red, old, gone) = (stack("red", 3), stack("old", 1), terminals::Stack::default());
        // Picked up whole or by half: the pointer tells.
        assert_eq!(before(true, Some(red.clone()), gone.clone(), old.clone()), red);
        assert_eq!(before(true, Some(stack("red", 2)), stack("red", 1), old.clone()), red);
        // Held before, or moved elsewhere.
        assert_eq!(before(false, Some(red.clone()), gone.clone(), old.clone()), old);
        assert_eq!(before(true, None, gone.clone(), old.clone()), old);
        assert_eq!(before(true, None, red.clone(), gone), red);
    }

    #[test]
    fn an_empty_pointer_is_not_a_full_one() {
        // 0.9.6 took every readable menu for a full pointer, so nothing was
        // ever read, blocked or sent.
        assert!(empty::<u8>(Some(None)) && !holding::<u8>(Some(None)));
        assert!(!empty(Some(Some(1))) && holding(Some(Some(1))));
        assert!(!empty::<u8>(None) && !holding::<u8>(None));
    }

    #[test]
    fn something_on_the_pointer_of_our_own_making_leaves_the_guard_on() {
        let mut s = panes();
        let mut ghost = Ghost::default();
        let held = s.termui.guard.settled(12);
        ghost.dropped(1, 12, held, terminals::Stack::default());
        let mut slots: Vec<_> = (0..terminals::Kind::Panes.size()).map(|i| s.termui.guard.settled(i)).collect();
        slots[12] = terminals::Stack::default();
        let holding = ghost.apply(1, &mut slots, true);
        s.term_see("Correct all the panes!", &slots, holding);
        assert!(s.term_verdict(Some(12), Instant::now() + Duration::from_secs(1)));
    }

    #[test]
    fn our_own_click_passes_the_hook_which_can_take_the_lock() {
        let state = Mutex::new(panes());
        assert!(send_tap(&state, || {
            let mut s = state.try_lock().expect("the lock is free while sending");
            !s.term_verdict(Some(12), Instant::now())
        }));
        assert_eq!(lock(&state).termui.sent, 1);
        // Nothing left over for the next click.
        assert!(lock(&state).term_verdict(Some(12), Instant::now()));
    }

    #[test]
    fn where_says_why_there_is_no_screen_and_counts_once() {
        let mut ui = TermUi { sent: 2, blocked: 1, why: "look is Overlay", ..Default::default() };
        assert_eq!(ui.report(), "Terminals: look Overlay | screen not shown (look is Overlay) | clicks sent 2 | blocked 1");
        assert!(ui.report().ends_with("sent 0 | blocked 0"));
    }

    #[test]
    fn a_widget_reads_its_bit_and_nothing_else() {
        let wrong = Arc::new(AtomicU64::new(1 << 53));
        let hit = |bit| TermHit { bits: wrong.clone(), bit, rect: [0.0; 4] };
        assert!(hit(53).active() && !hit(52).active());
        wrong.store(0, Ordering::Relaxed);
        assert!(!hit(53).active());
    }

    #[test]
    fn only_the_main_use_key_is_judged() {
        use mod_api::Hand;
        assert!(judges(InteractionKey::Use, Hand::Main));
        assert!(!judges(InteractionKey::Use, Hand::Off) && !judges(InteractionKey::Attack, Hand::Main));
        // Other menus are not terminals.
        assert!(["Chest", "SkyBlock Menu", "Spirit Leap"].iter().all(|t| terminals::kind(t).is_none()));
    }
}
