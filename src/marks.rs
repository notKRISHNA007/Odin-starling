//! Dungeon marks: wither/blood doors, dropped keys, terracotta timers, mimic kill.
use crate::dungeon::Dungeon;
use mod_api::{ClientHost, EntityRef, LevelRef};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Marks {
    /// Door centre column and whether it is the blood door.
    pub doors: Vec<([i32; 2], bool)>,
    pub wither_keys: u32,
    pub blood_key: bool,
    pub blood_opened: bool,
    /// Dropped key position and whether it is the blood key.
    pub key: Option<([f64; 3], bool)>,
    /// The key entity already announced, and an alert waiting to be shown.
    pub announced: Option<u32>,
    pub alert: Option<&'static str>,
    /// Flower pot position and when the terracotta comes back.
    pub pots: Vec<([i32; 3], Instant)>,
}

impl Marks {
    /// Only the server's exact lines count, so chat from players can't.
    pub fn chat(&mut self, message: &str) {
        let by = |end: &str| message.strip_suffix(end).is_some_and(player);
        if by(" has obtained Wither Key!")
            || by(" has obtained Wither Key")
            || message == "A Wither Key was picked up!"
        {
            self.wither_keys += 1;
        } else if by(" opened a WITHER door!") {
            self.wither_keys = self.wither_keys.saturating_sub(1);
        } else if by(" has obtained Blood Key!") || message == "A Blood Key was picked up!" {
            self.blood_key = true;
        } else if message == "The BLOOD DOOR has been opened!" {
            self.blood_key = false;
            self.blood_opened = true;
        }
    }

    /// Doors sit midway between rooms, on a 16 block grid starting at -185.
    /// Looks at a quarter of the gaps, `part` 0 to 3.
    pub fn scan_doors(&mut self, host: &dyn ClientHost, level: LevelRef, part: usize) {
        for gx in 0..11 {
            for gz in 0..11 {
                // Every other place is a gap: half their index numbers them.
                if (gx + gz) % 2 == 0 || (gx * 11 + gz) as usize / 2 % 4 != part {
                    continue;
                }
                let at = [-185 + 16 * gx, -185 + 16 * gz];
                // An unloaded column keeps what was seen before.
                let id = |y| level.block_state(host, [at[0], y, at[1]]).and_then(|s| s.block().id(host));
                let first = id(69);
                if first.is_none_or(|id| id == "minecraft:void_air") {
                    continue;
                }
                let ids = [first, id(70), id(71), id(72)];
                let door = if ids.contains(&Some("minecraft:coal_block")) {
                    Some(false)
                } else if ids.contains(&Some("minecraft:red_terracotta")) {
                    Some(true)
                } else {
                    None
                };
                // In place: the list only changes when a door does.
                match (self.doors.iter().position(|d| d.0 == at), door) {
                    (Some(i), Some(blood)) => self.doors[i].1 = blood,
                    (Some(i), None) => {
                        self.doors.remove(i);
                    }
                    (None, Some(blood)) => self.doors.push((at, blood)),
                    (None, None) => {}
                }
            }
        }
    }

    /// A flower pot appeared during the floor 6 fight.
    pub fn pot(&mut self, at: [i32; 3], floor: &str) {
        let now = Instant::now();
        self.pots.retain(|p| p.1 > now);
        if self.pots.iter().all(|p| p.0 != at) {
            let secs = if floor == "M6" { 12 } else { 15 };
            self.pots.push((at, now + Duration::from_secs(secs)));
        }
    }
}

/// `Name` or `[RANK] Name`, and nothing else.
fn player(who: &str) -> bool {
    let name = match who.split_once("] ") {
        Some((rank, name)) if rank.starts_with('[') => name,
        _ => who,
    };
    (1..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// True once a baby zombie (the mimic) is seen dying. A client only keeps
/// whether other mobs are alive, so a baby is told apart by its height.
pub fn mimic_died(host: &dyn ClientHost, dungeon: &Dungeon, entity: EntityRef) -> bool {
    if dungeon.mimic || !matches!(dungeon.floor.as_str(), "F6" | "F7" | "M6" | "M7") {
        return false;
    }
    // Alive is the cheap question, and nearly always the answer.
    entity.is_alive(host) == Some(false)
        && entity.name(host).as_deref() == Some("Zombie")
        && entity.bounding_box(host).is_some_and(|[min, max]| max[1] - min[1] < 1.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_from_chat() {
        let mut m = Marks::default();
        m.chat("[MVP+] Someone has obtained Wither Key!");
        m.chat("A Wither Key was picked up!");
        m.chat("Someone opened a WITHER door!");
        assert_eq!(m.wither_keys, 1);
        m.chat("Party > [MVP+] Troll: Bob has obtained Wither Key!");
        m.chat("[VIP] Troll: x opened a WITHER door!");
        assert_eq!(m.wither_keys, 1);
        m.chat("The BLOOD DOOR has been opened!");
        assert!(m.blood_opened);
    }
}
