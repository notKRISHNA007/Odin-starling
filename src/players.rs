//! Port of Odin's `HidePlayers`. Odin's test for a real player is a version 4
//! UUID (Hypixel NPCs and player-shaped mobs have version 2). The client's
//! player ticks give it, so each player is judged when they first tick. It has
//! its own lock: the draw hook reads it for every player on every frame.
use mod_api::{ClientHost, EntityRef};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};

/// A real account's UUID is random (version 4).
pub fn real(uuid: u128) -> bool {
    (uuid >> 76) & 0xF == 4
}

/// Within `range` blocks; 0 is any distance.
pub fn in_range(a: [f64; 3], b: [f64; 3], range: u8) -> bool {
    range == 0 || (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>() <= f64::from(range).powi(2)
}

struct Player {
    entity: EntityRef,
    /// Close enough to be hidden.
    near: bool,
}

/// Real players by entity id, and whether to hide them.
#[derive(Default)]
pub struct Players {
    seen: RwLock<HashMap<u32, Player>>,
    on: AtomicBool,
    /// Blocks; 0 is all.
    range: AtomicU8,
}

impl Players {
    fn read(&self) -> RwLockReadGuard<'_, HashMap<u32, Player>> {
        self.seen.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> RwLockWriteGuard<'_, HashMap<u32, Player>> {
        self.seen.write().unwrap_or_else(|e| e.into_inner())
    }

    /// The switch and the range, from the client tick.
    pub fn set(&self, on: bool, range: u8) {
        self.on.store(on, Ordering::Relaxed);
        if self.range.swap(range, Ordering::Relaxed) != range {
            // A range is measured on the next call of `measure`.
            self.write().values_mut().for_each(|p| p.near = range == 0);
        }
    }

    pub fn hiding(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    /// A player ticked.
    pub fn saw(&self, entity: EntityRef, uuid: u128) {
        let id = entity.id();
        let known = self.read().get(&id).map(|p| p.entity);
        if !real(uuid) {
            // An id can be used again.
            if known.is_some() {
                self.write().remove(&id);
            }
        } else if known != Some(entity) {
            let near = self.range.load(Ordering::Relaxed) == 0;
            self.write().insert(id, Player { entity, near });
        }
    }

    /// Whether this player is not to be drawn.
    pub fn hides(&self, id: u32) -> bool {
        self.hiding() && self.read().get(&id).is_some_and(|p| p.near)
    }

    pub fn is_real(&self, id: u32) -> bool {
        self.read().contains_key(&id)
    }

    /// Every real player seen, hidden or not.
    pub fn entities(&self) -> Vec<EntityRef> {
        self.read().values().map(|p| p.entity).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.read().is_empty()
    }

    /// Who is within the range. Nothing to do when everyone is hidden.
    pub fn measure(&self, host: &dyn ClientHost) {
        let range = self.range.load(Ordering::Relaxed);
        if range == 0 || !self.hiding() {
            return;
        }
        let Some(at) = host.local_player().and_then(|p| p.entity().position_at(host, 1.0)) else { return };
        for player in self.write().values_mut() {
            player.near = player.entity.position_at(host, 1.0).is_some_and(|p| in_range(at, p, range));
        }
    }

    /// Entity ids start again in the next level.
    pub fn clear(&self) {
        self.write().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::WorldEpoch;

    const PLAYER: u128 = 0x1234_5678_9abc_4def_8123_4567_89ab_cdef;
    const NPC: u128 = 0x1234_5678_9abc_2def_8123_4567_89ab_cdef;

    #[test]
    fn only_random_uuids_are_real_players() {
        assert!(real(PLAYER));
        // Hypixel NPCs are version 2; offline-style names are version 3.
        for other in [NPC, 0x1234_5678_9abc_3def_8123_4567_89ab_cdef, 0] {
            assert!(!real(other));
        }
    }

    #[test]
    fn measures_range() {
        assert!(in_range([0.0; 3], [3.0, 0.0, 0.0], 3));
        assert!(!in_range([0.0; 3], [2.0, 2.0, 2.0], 3));
        assert!(in_range([0.0; 3], [500.0, 0.0, 0.0], 0));
    }

    #[test]
    fn all_hides_every_real_player_at_once_and_never_an_npc() {
        let entity = |id| EntityRef::new(WorldEpoch::new(1), id);
        let players = Players::default();
        players.saw(entity(7), PLAYER);
        players.saw(entity(8), NPC);
        assert!(!players.hides(7), "off");
        players.set(true, 0);
        assert!(players.hides(7));
        assert!(!players.hides(8));
        // A range waits to be measured; back to all hides again.
        players.set(true, 5);
        assert!(!players.hides(7));
        players.set(true, 0);
        assert!(players.hides(7));
        // The id is used again by an NPC.
        players.saw(entity(7), NPC);
        assert!(!players.hides(7) && players.is_empty());
    }
}
