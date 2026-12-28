//! When items need reading again. Reading one item makes the game copy all of
//! its data, so nothing is read while nothing can have changed.
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// Read again after this long, whatever was heard.
const SAFETY: Duration = Duration::from_secs(1);

/// Raised by every packet that can change an item on this client.
static CHANGES: AtomicU32 = AtomicU32::new(0);

/// A packet came in or is about to go out: does it change items here?
pub fn packet(id: &str) {
    if matches!(
        id,
        "minecraft:open_screen"
            | "minecraft:container_close"
            | "minecraft:container_set_content"
            | "minecraft:container_set_slot"
            | "minecraft:set_cursor_item"
            | "minecraft:set_player_inventory"
            | "minecraft:container_click"
            | "minecraft:player_action"
    ) {
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
}

/// One reader's memory: what it read last, and when. `K` is what it read from,
/// such as the menu and the screen's size.
#[derive(Debug)]
pub struct Fresh<K>(Option<(K, u32, Instant)>);

impl<K> Default for Fresh<K> {
    fn default() -> Self {
        Self(None)
    }
}

impl<K: PartialEq> Fresh<K> {
    /// True when `from` must be read now. False: what was read still holds.
    pub fn due(&mut self, from: K) -> bool {
        self.due_at(from, CHANGES.load(Ordering::Relaxed), Instant::now())
    }

    fn due_at(&mut self, from: K, change: u32, now: Instant) -> bool {
        let holds = self.0.as_ref().is_some_and(|(k, c, at)| *k == from && *c == change && now.duration_since(*at) < SAFETY);
        if !holds {
            self.0 = Some((from, change, now));
        }
        !holds
    }

    /// Reads again next time.
    pub fn forget(&mut self) {
        self.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_again_only_when_something_may_have_changed() {
        let (mut f, now) = (Fresh::default(), Instant::now());
        assert!(f.due_at(1, 0, now));
        assert!(!f.due_at(1, 0, now));
        // A packet, another window, and time.
        assert!(f.due_at(1, 1, now) && !f.due_at(1, 1, now));
        assert!(f.due_at(2, 1, now) && !f.due_at(2, 1, now));
        assert!(f.due_at(2, 1, now + SAFETY) && !f.due_at(2, 1, now + SAFETY));
        f.forget();
        assert!(f.due_at(2, 1, now + SAFETY));
    }
}
