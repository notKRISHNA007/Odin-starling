//! The glue of `clicks` to the game. On the normal window wrong taps are only
//! dropped, by the mouse hooks and by widgets over the wrong slots. On the
//! custom screen one widget takes every tap and sends at most one click.
use crate::clicks::{self, Config, Guard, Layout};
use crate::location::Island;
use crate::{State, lock, stack_info, terminals};
use mod_api::{ClientHost, ContainerClickRequest, DrawContext, InteractionKey, MenuRef, ScreenWidget, ScreenWidgetId};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A widget over the whole screen: larger than any.
const WHOLE: [f32; 4] = [0.0, 0.0, 4000.0, 4000.0];
/// How long a panel stands in for a window that is still loading.
const STAND_IN: Duration = Duration::from_secs(1);

/// What the custom screen shows.
struct Panel {
    title: String,
    layout: Layout,
    faces: Vec<(u32, String)>,
    /// Screen size and largest square it was laid out for.
    made_for: ([f32; 2], f32),
}

/// The bit of the wrong slots that says the custom screen is drawn.
const DRAWN: u64 = 1 << 63;

/// The terminal slots of a window and where they are.
#[derive(Clone, PartialEq)]
pub struct Want {
    menu: MenuRef,
    /// None is the custom screen's widget, over everything.
    rects: Vec<(Option<usize>, [f32; 4])>,
}

impl Want {
    fn custom(menu: MenuRef) -> Self {
        Self { menu, rects: vec![(None, WHOLE)] }
    }

    fn is_custom(&self) -> bool {
        self.rects.iter().any(|r| r.0.is_none())
    }
}

#[derive(Default)]
pub struct TermUi {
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
    /// The custom screen as this frame shows it, and whether it is the
    /// window's own contents and may be tapped.
    panel: Option<(Arc<Panel>, bool)>,
    /// The last panel read from a window, and its title and when.
    last: Option<(String, Arc<Panel>, Instant)>,
    /// The window `mount_early` last did.
    early: Option<MenuRef>,
    /// The window or the waiting clicks changed since the panel was built.
    dirty: bool,
    /// Left click goal of the Rubix panel.
    left_goal: Option<usize>,
}

impl TermUi {
    /// The screen closed, taking its widgets with it.
    pub fn closed(&mut self) {
        (self.kind, self.want, self.mounted) = (None, None, None);
        self.show(None);
        self.wrong.store(0, Ordering::Relaxed);
        self.judged = false;
    }

    /// The custom screen stands in place of the window.
    pub fn drawn(&self) -> bool {
        self.panel.is_some()
    }

    fn show(&mut self, panel: Option<(Arc<Panel>, bool)>) {
        if panel.is_some() {
            // Over the panel no slot has a widget of its own.
            self.wrong.store(DRAWN, Ordering::Relaxed);
            self.judged = false;
        } else {
            self.wrong.fetch_and(!DRAWN, Ordering::Relaxed);
        }
        self.panel = panel;
    }

    fn stand_in(&self, title: &str) -> Option<Arc<Panel>> {
        let last = self.last.as_ref().filter(|l| l.0 == title && l.2.elapsed() < STAND_IN)?;
        Some(last.1.clone())
    }

    pub fn draw(&self, draw: &mut dyn DrawContext) {
        if let Some((panel, _)) = &self.panel {
            clicks::draw_panel(draw, &panel.title, &panel.layout, &panel.faces);
        }
    }

    /// Another screen is showing: nothing of a terminal's is wanted.
    pub fn not_a_terminal(&mut self) {
        (self.kind, self.want) = (None, None);
        self.show(None);
    }

    /// Forgets all but the settings.
    pub fn leave(&mut self) {
        self.closed();
        *self = Self { config: self.config, wrong: self.wrong.clone(), ..Default::default() };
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
    /// Every frame of a terminal: what the window holds, and where its slots are.
    pub fn term_watch(&mut self, host: &dyn ClientHost, title: &str, kind: &terminals::Kind) {
        // The custom screen's widget is on its way: leave it.
        if !self.termui.config.block_terms || self.termui.want.as_ref().is_some_and(Want::is_custom) {
            return;
        }
        (self.termui.kind, self.termui.want) = (None, None);
        if self.location.island != Island::Dungeon {
            return;
        }
        let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return };
        let Some(boxes) = menu.slot_boxes(host) else { return };
        self.term_read(host, menu, title, kind);
        let slots = boxes.iter().take(kind.size()).enumerate();
        // The game's own slot reaches one pixel further on each side.
        let rects = slots.filter_map(|(i, b)| b.map(|[x, y, w, h]| (Some(i), [x - 1.0, y - 1.0, w + 2.0, h + 2.0])));
        self.termui.want = Some(Want { menu, rects: rects.collect() });
        self.termui.kind = Some(kind.clone());
        if !self.termui.judged {
            self.term_judge();
        }
    }

    /// Before a terminal is drawn, with the custom look on. True when the
    /// panel stands in for the window. The terminal is solved once, and only
    /// when something changed.
    pub fn term_custom(&mut self, host: &dyn ClientHost, title: &str, kind: &terminals::Kind, size: [f32; 2]) -> bool {
        self.termui.show(None);
        if self.location.island != Island::Dungeon || !self.termui.config.term_gui {
            return false;
        }
        (self.termui.kind, self.termui.want) = (Some(kind.clone()), None);
        let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return false };
        // What a click needs must be readable, and the cursor empty.
        if clicks::window_of(&format!("{menu:?}")).is_none() || menu.state_id(host).is_none() || !matches!(menu.carried(host), Some(None)) {
            return false;
        }
        if self.termui.guard.title != title {
            self.termui.left_goal = None;
        }
        self.term_read(host, menu, title, kind);
        let (now, cell) = (Instant::now(), self.termui.config.cell());
        let built = self.termui.last.as_ref().filter(|l| l.0 == title && l.1.made_for == (size, cell));
        let fresh = match built.filter(|_| !self.termui.dirty) {
            Some(last) => Some(last.1.clone()),
            None => match self.termui.guard.view(kind, &mut self.termui.left_goal, true) {
                None => None,
                Some((view, marks)) => {
                    // Something to press with no square for it, or a screen too
                    // small: the window is shown as it is.
                    let layout = clicks::layout(kind, size, cell).filter(|_| clicks::shows_all(kind, &marks));
                    let Some(layout) = layout else { return false };
                    let faces = clicks::faces(kind, &layout.squares, &view, &marks);
                    let title = clicks::heading(kind, &view, &marks);
                    self.termui.dirty = false;
                    Some(Arc::new(Panel { title, layout, faces, made_for: (size, cell) }))
                }
            },
        };
        let current = fresh.is_some();
        if let Some(panel) = &fresh {
            self.termui.last = Some((title.into(), panel.clone(), now));
        }
        self.termui.want = Some(Want::custom(menu));
        // The server reopens the window after a click: the last panel, which
        // takes no tap, stays until the new one is there.
        let Some(panel) = fresh.or_else(|| self.termui.stand_in(title)) else { return false };
        // Drawn only once its widget is in place.
        if !self.termui.mounted.as_ref().is_some_and(|m| m.0.is_custom()) {
            return false;
        }
        self.termui.show(Some((panel, current)));
        true
    }

    /// A tap on the custom screen: the click to send, if the square under it
    /// is one to press.
    fn term_tap(&mut self, host: &dyn ClientHost, at: [f32; 2]) -> Option<ContainerClickRequest> {
        let Some((panel, true)) = &self.termui.panel else { return None };
        let slot = panel.layout.slot_at(at)?;
        let menu = self.termui.want.as_ref()?.menu;
        if host.local_player()?.container_menu(host) != Some(menu) {
            return None;
        }
        let (title, kind) = (self.termui.guard.title.clone(), self.termui.kind.clone()?);
        self.term_read(host, menu, &title, &kind);
        let window = clicks::window_of(&format!("{menu:?}"));
        let (state, empty) = (menu.state_id(host), matches!(menu.carried(host), Some(None)));
        let request = self.termui.guard.press(&kind, &mut self.termui.left_goal, slot, window, state, empty, Instant::now());
        self.termui.dirty |= request.is_some();
        request
    }

    fn term_read(&mut self, host: &dyn ClientHost, menu: MenuRef, title: &str, kind: &terminals::Kind) {
        let now = (0..kind.size()).map(|i| menu.slot(host, i).flatten());
        let slots = self.term_cache.update(title, now, |s| stack_info(host, s));
        let holding = matches!(menu.carried(host), Some(Some(_)));
        let changed = self.termui.guard.see(title, &slots, holding, Instant::now());
        self.termui.dirty |= changed;
        self.termui.judged &= !changed;
    }

    fn term_judge(&mut self) {
        let Some(kind) = &self.termui.kind else { return };
        let bits = self.termui.guard.wrong(kind, &mut self.solvers.rubix, Instant::now());
        self.termui.wrong.store(bits, Ordering::Relaxed);
        self.termui.judged = true;
    }

    /// A real mouse press. True to drop it.
    pub fn term_press(&mut self, host: &dyn ClientHost, mouse: [f32; 2], button: i32) -> bool {
        self.termui.eat = None;
        // The custom screen's widget judges its own taps.
        if self.termui.drawn() {
            return false;
        }
        let (Some(want), Some(kind)) = (&self.termui.want, self.termui.kind.clone()) else { return false };
        // Only the terminal's own slots, and the two buttons that click.
        let hit = want.rects.iter().find(|r| crate::ui::contains(r.1, mouse));
        let (Some(&(Some(slot), _)), menu, 0 | 1) = (hit, want.menu, button) else { return false };
        if host.local_player().and_then(|p| p.container_menu(host)) != Some(menu) {
            return false;
        }
        let title = self.termui.guard.title.clone();
        self.term_read(host, menu, &title, &kind);
        let (now, right) = (Instant::now(), button == 1);
        if self.termui.guard.allows(&kind, &mut self.solvers.rubix, slot, right, now) {
            self.termui.guard.clicked(slot, right, now);
            self.term_judge();
            return false;
        }
        self.termui.eat = Some(button);
        true
    }
}

/// Over one slot, or over everything on the custom screen. There while its
/// bit is set, which is read without the lock.
struct TermHit {
    bits: Arc<AtomicU64>,
    bit: usize,
    /// Only the custom screen's widget acts on a tap.
    state: Option<Arc<Mutex<State>>>,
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

    /// The game hands the tap to no slot, whatever is answered here. One tap
    /// sends one packet or none: no retry, nothing kept.
    fn mouse_clicked(&mut self, host: &mut dyn ClientHost, mouse: [f32; 2], button: i32, _: u32, _: bool) -> bool {
        let (Some(state), 0 | 1) = (&self.state, button) else { return false };
        let Some(request) = lock(state).term_tap(host, mouse) else { return false };
        // Sent without the lock: sending fires our packet hook.
        let sent = host.container_click(&request).is_ok_and(|packet| host.send_packet(packet).is_ok());
        if !sent {
            lock(state).termui.guard.unsent();
        }
        sent
    }
}

fn hit(state: &Arc<Mutex<State>>, slot: Option<usize>, rect: [f32; 4]) -> TermHit {
    let bits = lock(state).termui.wrong.clone();
    let bit = slot.unwrap_or(DRAWN.trailing_zeros() as usize);
    TermHit { bits, bit, state: slot.is_none().then(|| state.clone()), rect }
}

/// Once for each new window of a terminal, before it is drawn: the custom
/// screen's widget goes on before anything can be tapped. The server reopens
/// the window after every click, and until its contents are in the last panel
/// stands there.
pub fn mount_early(host: &mut dyn ClientHost, state: &Arc<Mutex<State>>, title: &str, kind: terminals::Kind) {
    if lock(state).location.island != Island::Dungeon {
        return;
    }
    let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return };
    {
        let s = lock(state);
        let has = s.termui.mounted.as_ref().is_some_and(|m| m.0.is_custom() && m.0.menu == menu);
        // Taken off again by the tick: the window is shown as it is.
        if has || s.termui.early == Some(menu) {
            return;
        }
    }
    // Not under the lock: the widget asks for it.
    let Some(widgets) = host.screen_widgets() else { return };
    let ids = vec![widgets.add_widget(Box::new(hit(state, None, WHOLE)))];
    let mut s = lock(state);
    let stand_in = s.termui.stand_in(title);
    s.termui.show(stand_in.map(|p| (p, false)));
    s.termui.kind = Some(kind);
    s.termui.early = Some(menu);
    s.termui.want = Some(Want::custom(menu));
    s.termui.mounted = Some((Want::custom(menu), ids));
}

/// From the tick: puts the widgets over the terminal's slots.
pub fn mount(host: &mut dyn ClientHost, state: &Arc<Mutex<State>>) {
    let (want, mounted) = {
        let s = lock(state);
        if s.termui.want.is_none() && s.termui.mounted.is_none() {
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
        let ids = want.rects.iter().map(|&(slot, rect)| widgets.add_widget(Box::new(hit(state, slot, rect))));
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
        let allowed = match host.crosshair_target() {
            Some(CrosshairTarget::Block { pos, .. }) => {
                let start = config.block_start.then_some(config.starts);
                self.solvers.simon.allows([pos.x, pos.y, pos.z], config.block_simon, start)
            }
            Some(CrosshairTarget::Entity { entity, .. }) if config.block_align => {
                let level = host.local_player().and_then(|p| p.entity().level(host));
                level.is_none_or(|level| self.boss.frame_click(host, level, entity))
            }
            _ => true,
        };
        allowed || host.local_player().is_some_and(|p| p.entity().is_shift_key_down(host) == Some(true))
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

    #[test]
    fn hiding_the_panel_keeps_the_wrong_slots() {
        let mut ui = TermUi::default();
        ui.wrong.store(0b101, Ordering::Relaxed);
        ui.show(None);
        assert_eq!(ui.wrong.load(Ordering::Relaxed), 0b101);
        ui.closed();
        assert_eq!(ui.wrong.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_widget_reads_its_bit_and_nothing_else() {
        let wrong = Arc::new(AtomicU64::new(1 << 53));
        let hit = |bit| TermHit { bits: wrong.clone(), bit, state: None, rect: [0.0; 4] };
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
