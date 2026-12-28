//! The plain parts of covering a terminal's window with our own screen and of
//! judging the clicks only the packet hook hears. No game types, for tests.
use crate::terminals::Stack;
use std::time::{Duration, Instant};

/// What to do about our screen this frame.
#[derive(Debug, PartialEq)]
pub enum Step {
    Nothing,
    /// Open it over the menu.
    Open,
    /// It is over the menu and stays.
    Keep,
    /// Take it off: the window is shown as it is.
    Uncover,
    /// It was closed by the player: close the menu too.
    Close,
}

/// Which menu our screen is over. Menus are `M`: a new window is a new one.
pub struct Cover<M> {
    over: Option<M>,
    /// The menu the player left: never covered again.
    left: Option<M>,
}

impl<M> Default for Cover<M> {
    fn default() -> Self {
        Self { over: None, left: None }
    }
}

impl<M: Copy + PartialEq> Cover<M> {
    pub fn menu(&self) -> Option<M> {
        self.over
    }

    /// `open` is the menu open now, `shown` whether our mod screen shows (as
    /// anything), `want` whether there is a panel for `open`.
    pub fn step(&mut self, open: M, shown: bool, want: bool) -> Step {
        if let Some(over) = self.over {
            if shown && over == open && want {
                return Step::Keep;
            }
            self.over = None;
            if shown {
                return Step::Uncover;
            }
            // Gone with the same menu still there: Escape.
            if over == open {
                self.left = Some(over);
                return Step::Close;
            }
            // The server took the window: the new one is looked at afresh.
        }
        // Shown while over nothing is the menu or the HUD editor.
        if !shown && want && self.left != Some(open) { Step::Open } else { Step::Nothing }
    }

    pub fn opened(&mut self, menu: M) {
        self.over = Some(menu);
    }

    /// Something else of ours takes the screen.
    pub fn forget(&mut self) {
        self.over = None;
    }
}

/// How long a judged click may take to become a packet.
const PASS: Duration = Duration::from_secs(2);

/// A click that was judged already, or is our own: the next packet, once.
#[derive(Default)]
pub struct Pass(Option<(Option<usize>, Instant)>);

impl Pass {
    /// `slot` None passes wherever the pointer is.
    pub fn set(&mut self, slot: Option<usize>, now: Instant) {
        self.0 = Some((slot, now));
    }

    pub fn clear(&mut self) {
        self.0 = None;
    }

    /// Used up by the packet that asks. `under` is the pointer's slot.
    pub fn take(&mut self, under: Option<usize>, now: Instant) -> bool {
        self.0.take().is_some_and(|(slot, at)| now.duration_since(at) < PASS && slot.is_none_or(|s| under == Some(s)))
    }
}

/// What this client's own window shows wrongly after we dropped a click: the
/// game had moved the item to the pointer before the packet was stopped.
pub struct Ghost<M> {
    menu: Option<M>,
    /// Slot, what it really holds, and what the client shows instead.
    slots: Vec<(usize, Stack, Stack)>,
}

impl<M> Default for Ghost<M> {
    fn default() -> Self {
        Self { menu: None, slots: Vec::new() }
    }
}

fn same(a: &Stack, b: &Stack) -> bool {
    a.id == b.id && a.count == b.count && a.glint == b.glint
}

impl<M: Copy + PartialEq> Ghost<M> {
    pub fn dropped(&mut self, menu: M, slot: usize, held: Stack, shown: Stack) {
        if self.menu != Some(menu) {
            (self.menu, self.slots) = (Some(menu), Vec::new());
        }
        match self.slots.iter_mut().find(|s| s.0 == slot) {
            Some(known) => known.2 = shown,
            None => self.slots.push((slot, held, shown)),
        }
    }

    /// Puts right what was read from `menu`. A slot the server has sent since
    /// reads differently and is believed. Returns whether the pointer holds
    /// something that is not our own doing.
    pub fn apply(&mut self, menu: M, slots: &mut [Stack], carried: bool) -> bool {
        if self.menu != Some(menu) {
            (self.menu, self.slots) = (None, Vec::new());
            return carried;
        }
        self.slots.retain(|(i, held, shown)| match slots.get_mut(*i) {
            Some(slot) if same(slot, shown) => {
                slot.clone_from(held);
                true
            }
            _ => false,
        });
        if !carried && self.slots.is_empty() {
            self.menu = None;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(id: &str) -> Stack {
        Stack { id: id.into(), count: u32::from(!id.is_empty()), ..Default::default() }
    }

    #[test]
    fn a_new_window_is_covered_again() {
        let mut c = Cover::default();
        assert_eq!(c.step(1, false, false), Step::Nothing);
        assert_eq!(c.step(1, false, true), Step::Open);
        c.opened(1);
        assert_eq!(c.step(1, true, true), Step::Keep);
        // The server's next window takes our screen with it.
        assert_eq!(c.step(2, false, true), Step::Open);
        c.opened(2);
        assert_eq!(c.step(2, true, true), Step::Keep);
    }

    #[test]
    fn one_escape_closes_the_menu_and_nothing_reopens() {
        let mut c = Cover::default();
        c.opened(1);
        assert_eq!(c.step(1, false, true), Step::Close);
        // The close did not take: the window stays as it is.
        assert_eq!(c.step(1, false, true), Step::Nothing);
        assert_eq!(c.step(1, false, true), Step::Nothing);
        assert_eq!(c.step(2, false, true), Step::Open);
    }

    #[test]
    fn a_server_close_is_not_escape_and_the_menu_is_left_alone() {
        let mut c = Cover::default();
        c.opened(1);
        // Closed by the server: the inventory is what is open.
        assert_eq!(c.step(0, false, false), Step::Nothing);
        assert_eq!(c.menu(), None);
        // Our menu or HUD editor shows: never covered over, never drawn as a terminal.
        assert_eq!(c.step(3, true, true), Step::Nothing);
        assert_eq!(c.menu(), None);
    }

    #[test]
    fn nothing_to_show_takes_the_screen_off() {
        let mut c = Cover::default();
        c.opened(1);
        assert_eq!(c.step(1, true, false), Step::Uncover);
        // And it may come back.
        assert_eq!(c.step(1, false, true), Step::Open);
    }

    #[test]
    fn a_judged_click_passes_once() {
        let (mut p, now) = (Pass::default(), Instant::now());
        assert!(!p.take(Some(3), now));
        p.set(Some(3), now);
        assert!(p.take(Some(3), now) && !p.take(Some(3), now));
        p.set(Some(3), now);
        assert!(!p.take(Some(4), now) && !p.take(Some(3), now));
        p.set(Some(3), now);
        assert!(!p.take(Some(3), now + PASS));
        p.set(None, now);
        assert!(p.take(None, now));
    }

    #[test]
    fn a_dropped_clicks_leftovers_are_put_right() {
        let mut g = Ghost::default();
        // Slot 0 was picked up by the client only.
        g.dropped(1, 0, stack("lime"), stack(""));
        let mut slots = vec![stack(""), stack("red")];
        assert!(!g.apply(1, &mut slots, true));
        assert_eq!(slots[0].id, "lime");
        // Then put down on slot 1, dropped too.
        g.dropped(1, 1, stack("red"), stack("lime"));
        let mut slots = vec![stack(""), stack("lime")];
        assert!(!g.apply(1, &mut slots, true));
        assert_eq!((slots[0].id.as_str(), slots[1].id.as_str()), ("lime", "red"));
        // The server sends slot 1: believed.
        let mut slots = vec![stack(""), stack("blue")];
        g.apply(1, &mut slots, true);
        assert_eq!(slots[1].id, "blue");
        // Another window: an item on the pointer is not ours.
        assert!(g.apply(2, &mut [], true));
        assert!(g.apply(1, &mut [], true));
    }
}
