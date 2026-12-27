//! Port of Odin's `HidePlayers`. Odin's test for a real player is a version 4
//! UUID (Hypixel NPCs have version 2). The client's player ticks give it, so
//! nobody is hidden before one has ticked. Teammates are also known by name.
//! Entity ids are gathered on ticks, because the draw hook only knows the id.
use crate::dungeon::Teammate;
use mod_api::ClientHost;
use std::collections::HashSet;
use std::ops::ControlFlow;

/// A real account's UUID is random (version 4).
pub fn real(uuid: u128) -> bool {
    (uuid >> 76) & 0xF == 4
}

/// Within `range` blocks; 0 is any distance.
pub fn in_range(a: [f64; 3], b: [f64; 3], range: u8) -> bool {
    range == 0 || (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>() <= f64::from(range).powi(2)
}

#[derive(Default)]
pub struct Hidden {
    pub ids: HashSet<u32>,
}

impl Hidden {
    /// A full scan is costly with range "all", so call this every few ticks;
    /// the ids are kept in between.
    pub fn tick(&mut self, host: &dyn ClientHost, team: &[Teammate], real: &HashSet<u32>, range: u8, active: bool) {
        self.ids.clear();
        if !active || (team.is_empty() && real.is_empty()) {
            return;
        }
        let Some(own) = host.local_player().map(|p| p.entity()) else { return };
        let (Some(at), Some(level)) = (own.position_at(host, 1.0), own.level(host)) else { return };
        // A dungeon is under 200 blocks across.
        let reach = if range == 0 { 200.0 } else { f64::from(range) + 1.0 };
        let _ = level.visit_entities_in(host, at.map(|v| v - reach), at.map(|v| v + reach), &mut |e| {
            if e.id() != own.id()
                && e.kind(host).and_then(|k| k.id(host)).is_some_and(|id| id == "minecraft:player")
                && e.position_at(host, 1.0).is_some_and(|p| in_range(at, p, range))
                && (real.contains(&e.id()) || e.name(host).is_some_and(|name| team.iter().any(|t| t.name == name)))
            {
                self.ids.insert(e.id());
            }
            ControlFlow::Continue(())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_random_uuids_are_real_players() {
        assert!(real(0x1234_5678_9abc_4def_8123_4567_89ab_cdef));
        // Hypixel NPCs are version 2; offline-style names are version 3.
        for other in [0x1234_5678_9abc_2def_8123_4567_89ab_cdef_u128, 0x1234_5678_9abc_3def_8123_4567_89ab_cdef, 0] {
            assert!(!real(other));
        }
    }

    #[test]
    fn measures_range() {
        assert!(in_range([0.0; 3], [3.0, 0.0, 0.0], 3));
        assert!(!in_range([0.0; 3], [2.0, 2.0, 2.0], 3));
        assert!(in_range([0.0; 3], [500.0, 0.0, 0.0], 0));
    }
}
