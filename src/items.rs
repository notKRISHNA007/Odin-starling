//! Ports of Odin's `QuiverDisplay`, `SpringBoots` and `Ragnarock`.
use crate::fresh::Fresh;
use crate::text::{number, raw, strip_codes};
use mod_api::{ClientHost, ItemStack, Tag};

/// What the item features need to know about one stack.
#[derive(Clone, Debug, Default)]
pub struct Item {
    /// Hypixel's `custom_data.id`, e.g. `SPRING_BOOTS`.
    pub id: String,
    pub name: String,
    pub lore: Vec<String>,
    /// Etherwarp added to this item, and its extra range.
    pub ethermerge: bool,
    pub tuned: i32,
}

#[derive(Debug, Default)]
pub struct Gear {
    pub held: Item,
    pub feet: Item,
    pub head: Item,
    /// The ninth hotbar slot, where M7 relics go.
    pub ninth: Item,
    pub sneaking: bool,
    pub quiver: Option<(String, u64)>,
    /// Dungeon Breaker charges left and most, while it is in the hotbar.
    pub breaker: Option<(u64, u64)>,
    /// Hotbar stacks last looked at, with the charges each one had.
    bar: [(Option<ItemStack>, Option<(u64, u64)>); 9],
    /// The selected slot and hotbar flag the items were last read with.
    fresh: Fresh<(u32, bool)>,
    /// The stacks last converted, so unchanged ones are not read again.
    seen: [Option<ItemStack>; 5],
}

fn item_id(stack: &ItemStack) -> String {
    stack
        .components()
        .and_then(|c| match c.as_nbt().get(&"minecraft:custom_data".into()) {
            Some(Tag::Compound(data)) => match data.get(&"id".into()) {
                Some(Tag::String(id)) => Some(id.to_string_lossy()),
                _ => None,
            },
            _ => None,
        })
        .unwrap_or_default()
}

fn lore(host: &dyn ClientHost, stack: &ItemStack) -> Vec<String> {
    stack.lore(host).unwrap_or_default().iter().map(|t| strip_codes(&raw(t))).collect()
}

fn convert(host: &dyn ClientHost, stack: &ItemStack) -> Item {
    let id = item_id(stack);
    let number = |key: &str| {
        let components = stack.components()?;
        let Some(Tag::Compound(data)) = components.as_nbt().get(&"minecraft:custom_data".into()) else {
            return None;
        };
        match data.get(&key.into()) {
            Some(Tag::Byte(v)) => Some(i32::from(*v)),
            Some(Tag::Int(v)) => Some(*v),
            _ => None,
        }
    };
    let ethermerge = number("ethermerge") == Some(1);
    let tuned = number("tuned_transmission").unwrap_or(0);
    let name = stack
        .custom_name(host)
        .ok()
        .flatten()
        .map(|t| strip_codes(&raw(&t)))
        .unwrap_or_default();
    Item { id, name, lore: lore(host, stack), ethermerge, tuned }
}

/// The sneak key is read on its own, far more often than the items: a Spring
/// Boots pling right after it is pressed has to count.
pub fn sneaking(host: &dyn ClientHost) -> bool {
    host.local_player().is_some_and(|p| p.entity().is_shift_key_down(host).unwrap_or(false))
}

/// `hotbar` also looks for the Dungeon Breaker.
pub fn read(host: &dyn ClientHost, gear: &mut Gear, hotbar: bool) {
    let Some(player) = host.local_player() else { return };
    let selected = player.selected_slot(host).unwrap_or(0) as u32;
    gear.sneaking = sneaking(host);
    if !gear.fresh.due((selected, hotbar)) {
        return;
    }
    // Copy the stacks out first: converting needs the host again.
    let stacks = player.with_inventory(host, |inv| {
        // 36 is feet, 39 head; 8 and 9 are where Hypixel shows the arrows.
        let stack = |slot| inv.get(slot).and_then(|v| v.project());
        let bar: [u32; 9] = std::array::from_fn(|i| i as u32);
        ([selected, 36, 39, 8, 9].map(stack), hotbar.then(|| bar.map(stack)))
    });
    let Some((stacks, bar)) = stacks else { return gear.fresh.forget() };
    if let Some(bar) = bar {
        for (seen, stack) in gear.bar.iter_mut().zip(bar) {
            if seen.0 != stack {
                let breaker = stack.as_ref().filter(|s| item_id(s) == "DUNGEONBREAKER");
                *seen = (stack.clone(), breaker.and_then(|s| charges(&lore(host, s))));
            }
        }
        gear.breaker = gear.bar.iter().find_map(|seen| seen.1);
    } else {
        gear.breaker = None;
    }
    for (i, stack) in stacks.into_iter().enumerate() {
        if gear.seen[i] == stack {
            continue;
        }
        let item = stack.as_ref().map(|s| convert(host, s)).unwrap_or_default();
        gear.seen[i] = stack;
        match i {
            0 => gear.held = item,
            1 => gear.feet = item,
            2 => gear.head = item,
            // Keeps the last count while the arrow is not shown (bow put away).
            _ => {
                if let Some(quiver) = arrows(&item) {
                    gear.quiver = Some(quiver);
                }
                if i == 3 {
                    gear.ninth = item;
                }
            }
        }
    }
}

/// Odin's `Charges: (\d+)/(\d+)⸕` lore line.
fn charges(lore: &[String]) -> Option<(u64, u64)> {
    lore.iter().find_map(|line| {
        let (_, rest) = line.split_once("Charges: ")?;
        let (left, rest) = rest.split_once('/')?;
        let (most, _) = rest.split_once('⸕')?;
        Some((left.parse().ok()?, most.parse().ok()?))
    })
}

fn arrows(item: &Item) -> Option<(String, u64)> {
    let count = item.lore.iter().find_map(|l| l.trim().strip_prefix("Arrows Remaining: "))?;
    Some((item.name.clone(), number(count)?))
}

const HEIGHTS: [f32; 45] = [
    0.0, 3.0, 6.5, 9.0, 11.5, 13.5, 16.0, 18.0, 19.0, 20.5, 22.5, 25.0, 26.5, 28.0, 29.0, 30.0,
    31.0, 33.0, 34.0, 35.5, 37.0, 38.0, 39.5, 40.0, 41.0, 42.5, 43.5, 44.0, 45.0, 46.0, 47.0,
    48.0, 49.0, 50.0, 51.0, 52.0, 53.0, 54.0, 55.0, 56.0, 57.0, 58.0, 59.0, 60.0, 61.0,
];
const HIGH_PITCHES: [f32; 7] = [0.8253968, 0.8888889, 0.93650794, 1.0476191, 1.1746032, 1.3174603, 1.7777778];

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[derive(Debug, Default)]
pub struct Spring {
    low: usize,
    high: usize,
}

impl Spring {
    pub fn blocks(&self) -> f32 {
        HEIGHTS[(self.low + self.high).min(HEIGHTS.len() - 1)]
    }

    pub fn sound(&mut self, id: &str, pitch: f32, gear: &Gear) {
        if id == "minecraft:block.note_block.pling" && gear.sneaking && gear.feet.id == "SPRING_BOOTS" {
            if near(pitch, 0.6984127) {
                self.low = (self.low + 1).min(2);
            } else if HIGH_PITCHES.iter().any(|p| near(*p, pitch)) {
                self.high += 1;
            }
        } else if id == "minecraft:entity.firework_rocket.launch"
            && (near(pitch, 0.0952381) || near(pitch, 1.6984127))
        {
            *self = Self::default();
        }
    }

    pub fn tick(&mut self, gear: &Gear) {
        if !gear.sneaking && gear.feet.id == "SPRING_BOOTS" {
            *self = Self::default();
        }
    }
}

/// The strength gained if this sound is a Ragnarock cast (0 when unreadable).
pub fn rag_cast(id: &str, pitch: f32, gear: &Gear) -> Option<u64> {
    let cast = near(pitch, 1.4920635)
        && gear.held.id == "RAGNAROCK_AXE"
        && id.starts_with("minecraft:entity.wolf")
        && id.ends_with("death");
    cast.then(|| {
        let strength = gear.held.lore.iter().find_map(|l| l.trim().strip_prefix("Strength: +"));
        let strength = strength.and_then(|s| s.split(' ').next()).and_then(number);
        strength.map_or(0, |s| s * 3 / 2)
    })
}

pub fn rag_cancelled(message: &str) -> bool {
    message == "Ragnarock was cancelled due to being hit!"
        || message == "Ragnarock was cancelled due to taking damage!"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaker_charges() {
        let lore = |line: &str| charges(&["Dungeon Breaker".into(), line.into()]);
        assert_eq!(lore("Charges: 17/20⸕"), Some((17, 20)));
        assert_eq!(lore(&strip_codes("§7Charges: §e0§7/§e20§c⸕")), Some((0, 20)));
        assert_eq!(lore("Charges: 17/20"), None);
        assert_eq!(lore("Charges: /20⸕"), None);
        assert_eq!(charges(&[]), None);
    }

    #[test]
    fn spring_height() {
        let mut gear = Gear { sneaking: true, ..Default::default() };
        gear.feet.id = "SPRING_BOOTS".into();
        let mut s = Spring::default();
        for _ in 0..3 {
            s.sound("minecraft:block.note_block.pling", 0.6984127, &gear);
        }
        s.sound("minecraft:block.note_block.pling", 0.8888889, &gear);
        assert_eq!(s.blocks(), 9.0);
        gear.sneaking = false;
        s.tick(&gear);
        assert_eq!(s.blocks(), 0.0);
    }
}
