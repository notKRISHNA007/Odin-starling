//! Port of Odin's `HidePlayers`. Odin's test for a real player is a version 4
//! UUID (Hypixel NPCs and player-shaped mobs have version 2). The client's
//! player ticks give it, so each player is judged when they first tick. It has
//! its own lock: the draw hook reads it for every player on every frame.
use mod_api::{ClientHost, EntityRef};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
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

/// Real players by entity id, and whether to hide them. This window's own
/// player is never among them.
#[derive(Default)]
pub struct Players {
    seen: RwLock<HashMap<u32, Player>>,
    on: AtomicBool,
    /// Blocks; 0 is all.
    range: AtomicU8,
    /// The own entity id plus one; 0 while unknown.
    own: AtomicU32,
    /// The own player has ticked: player ticks tell who is real.
    own_heard: AtomicBool,
    /// Players that are not real accounts, for the report.
    others: RwLock<HashSet<u32>>,
    /// Draws left out since the last report.
    skipped: AtomicU32,
    /// Someone new, or a new range or switch: measure at the next tick.
    fresh: AtomicBool,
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
        let switched = self.on.swap(on, Ordering::Relaxed) != on;
        let changed = self.range.swap(range, Ordering::Relaxed) != range;
        if changed {
            // A range is measured on the next call of `measure`.
            self.write().values_mut().for_each(|p| p.near = range == 0);
        }
        if switched || changed {
            self.fresh.store(true, Ordering::Relaxed);
        }
    }

    pub fn hiding(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    pub fn is_own(&self, id: u32) -> bool {
        self.own.load(Ordering::Relaxed) == id.wrapping_add(1)
    }

    /// The own entity id, from the client tick. It changes with the level.
    pub fn set_own(&self, id: Option<u32>) {
        let held = id.map_or(0, |id| id.wrapping_add(1));
        if self.own.swap(held, Ordering::Relaxed) == held {
            return;
        }
        let Some(id) = id else { return };
        if self.write().remove(&id).is_some() {
            self.own_heard.store(true, Ordering::Relaxed);
        }
    }

    /// A player ticked.
    pub fn saw(&self, entity: EntityRef, uuid: u128) {
        let id = entity.id();
        if self.is_own(id) {
            if real(uuid) {
                self.own_heard.store(true, Ordering::Relaxed);
            }
            return;
        }
        let other = |id| self.others.read().unwrap_or_else(|e| e.into_inner()).contains(&id);
        let others = || self.others.write().unwrap_or_else(|e| e.into_inner());
        let known = self.read().get(&id).map(|p| p.entity);
        if !real(uuid) {
            // An id can be used again.
            if known.is_some() {
                self.write().remove(&id);
            }
            if !other(id) {
                others().insert(id);
            }
        } else if known != Some(entity) {
            if other(id) {
                others().remove(&id);
            }
            let near = self.range.load(Ordering::Relaxed) == 0;
            self.write().insert(id, Player { entity, near });
            if !near {
                self.fresh.store(true, Ordering::Relaxed);
            }
        }
    }

    /// Whether this player is not to be drawn.
    pub fn hides(&self, id: u32) -> bool {
        self.hiding() && self.read().get(&id).is_some_and(|p| p.near)
    }

    /// `hides` for the draw hook that is not told a player's name, and runs
    /// for every mob: with hiding off it costs one load.
    pub fn hides_living(&self, kind: &str, id: u32) -> bool {
        self.hiding() && kind == "minecraft:player" && !self.is_own(id) && self.hides(id)
    }

    /// A draw was left out.
    pub fn skipped(&self) {
        self.skipped.fetch_add(1, Ordering::Relaxed);
    }

    /// `/odin players`, for a bug report. No names.
    pub fn report(&self, switched_on: bool, in_skyblock: bool) -> [String; 3] {
        let state = match (switched_on, in_skyblock) {
            (false, _) => "off (switched off)",
            (true, false) => "off (not in SkyBlock)",
            (true, true) => "on",
        };
        let range = self.range.load(Ordering::Relaxed);
        let range = if range == 0 { "all".to_string() } else { format!("{range} blocks") };
        let seen = self.read();
        let hidden = if self.hiding() { seen.values().filter(|p| p.near).count() } else { 0 };
        let others = self.others.read().unwrap_or_else(|e| e.into_inner()).len();
        [
            format!("Hide players: {state}, distance {range}"),
            format!("Real players seen: {}, to hide: {hidden}, NPCs: {others}", seen.len()),
            format!("Draws skipped since last asked: {}", self.skipped.swap(0, Ordering::Relaxed)),
        ]
    }

    pub fn is_real(&self, id: u32) -> bool {
        self.read().contains_key(&id)
    }

    /// Every real player seen, hidden or not.
    pub fn entities(&self) -> Vec<EntityRef> {
        self.read().values().map(|p| p.entity).collect()
    }

    /// No player tick has told who is real.
    pub fn is_empty(&self) -> bool {
        !self.own_heard.load(Ordering::Relaxed) && self.read().is_empty()
    }

    /// Who is within the range, and who has left. Called every tick.
    pub fn measure(&self, host: &dyn ClientHost, ticks: u32) {
        let at = |entity: EntityRef| entity.position_at(host, 1.0);
        self.update(ticks, || host.local_player().and_then(|p| at(p.entity())), at);
    }

    /// A range is measured every fourth tick, or at once when `fresh`. Without
    /// one (all, or hiding off), once a second is enough to drop who left.
    fn update(&self, ticks: u32, me: impl FnOnce() -> Option<[f64; 3]>, position: impl Fn(EntityRef) -> Option<[f64; 3]>) {
        let range = self.range.load(Ordering::Relaxed);
        let ranged = range != 0 && self.hiding();
        let fresh = self.fresh.swap(false, Ordering::Relaxed);
        let due = if ranged { fresh || ticks % 4 == 2 } else { ticks % 20 == 2 };
        if !due {
            return;
        }
        let me = if ranged {
            let Some(at) = me() else { return };
            Some(at)
        } else {
            None
        };
        // Not found: gone from the level. One who is back ticks and is added again.
        self.write().retain(|_, player| {
            let Some(at) = position(player.entity) else { return false };
            if let Some(me) = me {
                player.near = in_range(me, at, range);
            }
            true
        });
    }

    /// Entity ids start again in the next level.
    pub fn clear(&self) {
        self.write().clear();
        self.others.write().unwrap_or_else(|e| e.into_inner()).clear();
        self.own.store(0, Ordering::Relaxed);
        self.own_heard.store(false, Ordering::Relaxed);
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

    fn entity(id: u32) -> EntityRef {
        EntityRef::new(WorldEpoch::new(1), id)
    }

    const KIND: &str = "minecraft:player";

    #[test]
    fn a_player_without_a_name_is_hidden_and_other_mobs_are_not() {
        let players = Players::default();
        players.saw(entity(7), PLAYER);
        assert!(!players.hides_living(KIND, 7), "off");
        players.set(true, 0);
        assert!(players.hides_living(KIND, 7));
        assert!(!players.hides_living("minecraft:zombie", 7));
        assert!(!players.hides_living(KIND, 9), "never seen");
    }

    #[test]
    fn the_own_player_is_never_hidden() {
        let players = Players::default();
        players.set(true, 0);
        // It ticks before the client tick has said which it is.
        players.saw(entity(1), PLAYER);
        players.set_own(Some(1));
        assert!(!players.hides(1) && !players.hides_living(KIND, 1));
        players.saw(entity(1), PLAYER);
        assert!(!players.hides(1) && players.entities().is_empty());
        // Alone, player ticks have still been heard.
        assert!(!players.is_empty());
        // The id changes: the old one is anyone's again.
        players.saw(entity(2), PLAYER);
        players.set_own(Some(2));
        assert!(!players.hides(2));
        players.saw(entity(1), PLAYER);
        assert!(players.hides(1));
    }

    #[test]
    fn switching_off_and_on_a_new_lobby_and_range_to_all() {
        let players = Players::default();
        // Seen before hiding is switched on: found at its next tick.
        players.set(true, 0);
        players.saw(entity(7), PLAYER);
        assert!(players.hides(7));
        players.set(false, 0);
        assert!(!players.hides(7) && !players.hides_living(KIND, 7));
        players.set(true, 0);
        assert!(players.hides(7));
        // A new lobby forgets everyone until they tick.
        players.clear();
        assert!(!players.hides(7) && players.is_empty());
        players.saw(entity(7), PLAYER);
        assert!(players.hides(7));
        // From a number back to all.
        players.set(true, 4);
        players.saw(entity(8), PLAYER);
        assert!(!players.hides(8));
        players.set(true, 0);
        assert!(players.hides(7) && players.hides(8));
    }

    #[test]
    fn the_report_counts_without_names() {
        let players = Players::default();
        players.set(true, 0);
        players.set_own(Some(1));
        players.saw(entity(1), PLAYER);
        players.saw(entity(7), PLAYER);
        players.saw(entity(8), NPC);
        players.saw(entity(8), NPC);
        players.skipped();
        players.skipped();
        assert_eq!(
            players.report(true, true),
            [
                "Hide players: on, distance all",
                "Real players seen: 1, to hide: 1, NPCs: 1",
                "Draws skipped since last asked: 2",
            ]
        );
        assert_eq!(players.report(true, true)[2], "Draws skipped since last asked: 0");
        players.set(false, 12);
        assert_eq!(players.report(true, false)[0], "Hide players: off (not in SkyBlock), distance 12 blocks");
        assert_eq!(players.report(false, true)[1], "Real players seen: 1, to hide: 0, NPCs: 1");
    }

    #[test]
    fn players_who_left_are_forgotten() {
        let players = Players::default();
        players.set(true, 0);
        players.saw(entity(7), PLAYER);
        players.saw(entity(8), PLAYER);
        let there = |e: EntityRef| (e.id() == 7).then_some([0.0; 3]);
        // With no range there is nothing to measure: only now and then.
        players.update(3, || None, there);
        assert_eq!(players.entities().len(), 2);
        players.update(22, || None, there);
        assert_eq!(players.entities(), [entity(7)]);
        assert!(players.hides(7) && !players.hides(8));
        // With a range, at a measure; with hiding off too, once a second.
        players.set(true, 5);
        players.update(2, || Some([0.0; 3]), |_| None);
        assert!(players.entities().is_empty());
        players.set(false, 5);
        players.saw(entity(7), PLAYER);
        players.update(42, || None, |_| None);
        assert!(players.entities().is_empty());
    }

    #[test]
    fn someone_new_or_a_new_range_is_measured_at_once() {
        let players = Players::default();
        let near = |_| Some([3.0, 0.0, 0.0]);
        let me = || Some([0.0; 3]);
        players.set(true, 5);
        players.update(3, me, near);
        players.saw(entity(7), PLAYER);
        assert!(!players.hides(7));
        // Not a fourth tick.
        players.update(3, me, near);
        assert!(players.hides(7));
        players.set(true, 2);
        players.update(4, me, near);
        assert!(!players.hides(7));
        players.set(true, 4);
        players.update(5, me, near);
        assert!(players.hides(7));
        // Nothing new: it waits for the fourth tick.
        let far = |_| Some([9.0, 0.0, 0.0]);
        players.update(7, me, far);
        assert!(players.hides(7));
        players.update(10, me, far);
        assert!(!players.hides(7));
    }
}
