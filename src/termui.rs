//! The glue of `clicks` to the game. Terminal taps are only ever dropped, in
//! two places: the mouse hooks, which see real mouse input first, and widgets
//! over the wrong slots, which also see touch and on-screen pointers.
use crate::clicks::{Config, Guard};
use crate::location::Island;
use crate::{State, lock, stack_info, terminals};
use mod_api::{ClientHost, InteractionKey, MenuRef, ScreenWidget, ScreenWidgetId};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// The terminal slots of a window and where they are.
#[derive(Clone, PartialEq)]
pub struct Want {
    menu: MenuRef,
    rects: Vec<(usize, [f32; 4])>,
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
}

impl TermUi {
    /// The screen closed, taking its widgets with it.
    pub fn closed(&mut self) {
        (self.kind, self.want, self.mounted) = (None, None, None);
        self.wrong.store(0, Ordering::Relaxed);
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
        let before = self.termui.kind.take();
        self.termui.want = None;
        if self.location.island != Island::Dungeon || !self.termui.config.block_terms {
            return;
        }
        let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return };
        let Some(boxes) = menu.slot_boxes(host) else { return };
        let changed = self.term_read(host, menu, title, kind);
        let slots = boxes.iter().take(kind.size()).enumerate();
        // The game's own slot reaches one pixel further on each side.
        let rects = slots.filter_map(|(i, b)| b.map(|[x, y, w, h]| (i, [x - 1.0, y - 1.0, w + 2.0, h + 2.0])));
        self.termui.want = Some(Want { menu, rects: rects.collect() });
        self.termui.kind = Some(kind.clone());
        if changed || before.as_ref() != Some(kind) {
            self.term_judge();
        }
    }

    fn term_read(&mut self, host: &dyn ClientHost, menu: MenuRef, title: &str, kind: &terminals::Kind) -> bool {
        let now = (0..kind.size()).map(|i| menu.slot(host, i).flatten());
        let slots = self.term_cache.update(title, now, |s| stack_info(host, s));
        let holding = menu.carried(host).is_some();
        self.termui.guard.see(title, &slots, holding, Instant::now())
    }

    fn term_judge(&mut self) {
        let Some(kind) = &self.termui.kind else { return };
        let bits = self.termui.guard.wrong(kind, &mut self.solvers.rubix, Instant::now());
        self.termui.wrong.store(bits, Ordering::Relaxed);
    }

    /// A real mouse press. True to drop it.
    pub fn term_press(&mut self, host: &dyn ClientHost, mouse: [f32; 2], button: i32) -> bool {
        self.termui.eat = None;
        let (Some(want), Some(kind)) = (&self.termui.want, self.termui.kind.clone()) else { return false };
        // Only the terminal's own slots, and the two buttons that click.
        let hit = want.rects.iter().find(|r| crate::ui::contains(r.1, mouse));
        let (Some(&(slot, _)), menu, 0 | 1) = (hit, want.menu, button) else { return false };
        if host.local_player().and_then(|p| p.container_menu(host)) != Some(menu) {
            return false;
        }
        let title = self.termui.guard.title.clone();
        let changed = self.term_read(host, menu, &title, &kind);
        let (now, right) = (Instant::now(), button == 1);
        if self.termui.guard.allows(&kind, &mut self.solvers.rubix, slot, right, now) {
            self.termui.guard.clicked(slot, right, now);
            self.term_judge();
            return false;
        }
        // The frame after will not see what this look did.
        if changed {
            self.term_judge();
        }
        self.termui.eat = Some(button);
        true
    }
}

/// Over one terminal slot, there only while the slot is wrong.
struct TermHit {
    wrong: Arc<AtomicU64>,
    slot: usize,
    rect: [f32; 4],
}

impl ScreenWidget for TermHit {
    fn bounds(&self) -> [f32; 4] {
        self.rect
    }

    fn active(&self) -> bool {
        self.wrong.load(Ordering::Relaxed) >> self.slot & 1 == 1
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
    if alive && mounted.as_ref().map(|m| &m.0) == want.as_ref() {
        return;
    }
    for id in mounted.into_iter().flat_map(|m| m.1) {
        widgets.remove(id);
    }
    let wrong = lock(state).termui.wrong.clone();
    let new = want.map(|want| {
        let ids = want.rects.iter().map(|&(slot, rect)| {
            widgets.add_widget(Box::new(TermHit { wrong: wrong.clone(), slot, rect }))
        });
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
    fn a_widget_reads_its_bit_and_nothing_else() {
        let wrong = Arc::new(AtomicU64::new(1 << 53));
        let hit = |slot| TermHit { wrong: wrong.clone(), slot, rect: [0.0; 4] };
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
