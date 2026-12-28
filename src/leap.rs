//! Odin's `LeapMenu` as marks on the game's own menu: each teammate's head
//! gets their class colour and letter, with a name strip large enough to read
//! on a phone. Taps still go to the game's slots. Display only.
use crate::fresh::Fresh;
use crate::dungeon::Teammate;
use mod_api::{DrawContext, MenuRef};

const WHITE: u32 = 0xFFFFFFFF;
const BLACK: u32 = 0xFF101010;
const RED: u32 = 0xFFB05454;

pub fn is_menu(title: &str) -> bool {
    matches!(title, "Spirit Leap" | "Teleport to Player")
}

/// Odin's class colours, softened.
pub fn color(class: &str) -> u32 {
    match class {
        "Archer" => 0xFFE8B45A,
        "Berserk" => 0xFFC25A5A,
        "Healer" => 0xFFE09AC8,
        "Mage" => 0xFF8EC5E8,
        "Tank" => 0xFF6FAF80,
        _ => 0xFF777777,
    }
}

fn ink(back: u32) -> u32 {
    let [_, r, g, b] = back.to_be_bytes().map(u32::from);
    if r * 3 + g * 6 + b > 1500 { BLACK } else { WHITE }
}

/// The item name in each slot, so that it is read only when the stack changes.
/// `K` is the game's stack.
pub struct Cache<K> {
    names: Vec<(Option<K>, String)>,
    pub fresh: Fresh<(MenuRef, [f32; 2])>,
    pub boxes: Vec<Option<[f32; 4]>>,
}

impl<K> Default for Cache<K> {
    fn default() -> Self {
        Self { names: Vec::new(), fresh: Fresh::default(), boxes: Vec::new() }
    }
}

impl<K: PartialEq> Cache<K> {
    pub fn name(&mut self, i: usize, now: Option<K>, read: impl FnOnce(&K) -> String) -> &str {
        if i >= self.names.len() {
            self.names.resize_with(i + 1, || (None, String::new()));
        }
        let slot = &mut self.names[i];
        if slot.0 != now {
            slot.1 = now.as_ref().map(read).unwrap_or_default();
            slot.0 = now;
        }
        &slot.1
    }

    /// The name last read in slot `i`.
    pub fn kept(&self, i: usize) -> &str {
        self.names.get(i).map_or("", |slot| &slot.1)
    }
}

/// The teammate a head item is named after: "Name" or "[RANK] Name".
pub fn teammate<'a>(team: &'a [Teammate], item: &str) -> Option<&'a Teammate> {
    let name = item.split_whitespace().last()?;
    team.iter().find(|t| t.name == name)
}

/// The top of the `n`th name strip. Heads sit side by side, so the strips take
/// turns above and below them and then one line further out.
fn strip_top(n: usize, [_, y, _, h]: [f32; 4]) -> f32 {
    let further = (n / 2) as f32 * 12.0;
    if n % 2 == 0 { y - 12.0 - further } else { y + h + 1.0 + further }
}

/// Marks the `n`th teammate found, whose head is in `slot`.
pub fn mark(draw: &mut dyn DrawContext, n: usize, slot: [f32; 4], mate: &Teammate) {
    let [x, y, w, h] = slot;
    let back = if mate.dead { RED } else { color(&mate.class) };
    draw.fill(slot, back & 0x00FF_FFFF | 0xD000_0000);
    // A teammate first seen dead has no class to show.
    let letter = mate.class.get(..1).filter(|_| mate.class != "DEAD").unwrap_or("X");
    let left = x + (w - draw.text_width(letter) * 1.8) / 2.0;
    draw.text_scaled(letter, [left.floor(), (y + (h - 14.0) / 2.0).floor()], 1.8, ink(back), false);
    let name = if mate.dead { format!("DEAD {}", mate.name) } else { mate.name.clone() };
    let width = draw.text_width(&name) + 4.0;
    let [screen, _] = draw.size();
    let left = (x + (w - width) / 2.0).clamp(0.0, (screen - width).max(0.0)).floor();
    let top = strip_top(n, slot);
    draw.fill([left, top, width, 11.0], back);
    draw.text(&name, [left + 2.0, top + 2.0], ink(back), false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_read_only_when_its_stack_changes() {
        let mut cache = Cache::<u32>::default();
        let reads = std::cell::Cell::new(0);
        let mut get = |now: Option<u32>| {
            cache
                .name(2, now, |k| {
                    reads.set(reads.get() + 1);
                    k.to_string()
                })
                .to_string()
        };
        assert_eq!((get(Some(7)), get(Some(7)), reads.get()), ("7".into(), "7".into(), 1));
        assert_eq!((get(Some(8)), get(None), reads.get()), ("8".into(), "".into(), 2));
        cache.name(2, Some(9), |k| k.to_string());
        assert_eq!((cache.kept(2), cache.kept(5)), ("9", ""));
    }

    #[test]
    fn heads_are_matched_by_the_last_word_and_strips_do_not_overlap() {
        let mate = Teammate { name: "Steve".into(), class: "Mage".into(), level: "L".into(), dead: false };
        let team = [mate];
        for item in ["Steve", "[MVP+] Steve"] {
            assert!(teammate(&team, item).is_some(), "{item}");
        }
        assert!(teammate(&team, "Stevens").is_none());
        assert!(teammate(&team, " ").is_none());
        let slot = [50.0, 60.0, 16.0, 16.0];
        let mut tops: Vec<f32> = (0..4).map(|n| strip_top(n, slot)).collect();
        tops.sort_by(f32::total_cmp);
        assert!(tops.windows(2).all(|p| p[1] - p[0] >= 11.0), "{tops:?}");
        assert!(tops.iter().all(|t| t + 11.0 <= slot[1] || *t >= slot[1] + slot[3]));
        assert!(is_menu("Spirit Leap") && !is_menu("Chest"));
    }
}
