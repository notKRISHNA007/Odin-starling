//! Switches for the More tab: the render tweaks and the Croesus profit list.
//! All start off. Saved as `extra<TAB>name<TAB>value` lines.
use crate::helditem;

/// Name, menu label.
pub const SWITCHES: [(&str, &str); 14] = [
    ("bar-numbers", "Hide bar numbers"),
    ("beam-particles", "Hide beam particles"),
    ("hide-players", "Hide players"),
    ("no-front-cam", "No front camera"),
    ("death-anim", "Hide dying mobs"),
    ("explosions", "Hide explosions"),
    ("fire-overlay", "Hide fire overlay"),
    ("own-name", "Custom own name"),
    ("size", "Own player size"),
    ("profit", "Croesus profit"),
    ("hide-hearts", "Hide hearts"),
    ("hide-armor", "Hide armor bar"),
    ("hide-food", "Hide food bar"),
    ("hide-xp", "Hide XP bar"),
];

/// Each hiding switch and the one HUD layer it stops, in SkyBlock only.
const LAYERS: [(&str, &str); 4] = [
    ("hide-hearts", "minecraft:player_health"),
    ("hide-armor", "minecraft:armor_level"),
    ("hide-food", "minecraft:food_level"),
    ("hide-xp", "minecraft:contextual_info_bar"),
];

/// Whether a `layers` mask stops this HUD layer.
pub fn hides(mask: u8, layer: &str) -> bool {
    LAYERS.iter().position(|l| l.1 == layer).is_some_and(|i| mask & (1 << i) != 0)
}

/// Hide-players distances in blocks; 0 is every player.
pub const RANGES: [u8; 7] = [0, 1, 2, 3, 5, 8, 16];

#[derive(Debug, PartialEq)]
pub struct Extras {
    on: [bool; SWITCHES.len()],
    pub range: u8,
    /// Replacement for the player's own name, `§` codes allowed.
    pub name: String,
    pub size: [f32; 3],
    /// How big the item in your own hand looks, in percent.
    pub item_size: u16,
}

impl Default for Extras {
    fn default() -> Self {
        Self { on: [false; SWITCHES.len()], range: 0, name: String::new(), size: [1.0; 3], item_size: 100 }
    }
}

/// "x y z", each from -1 to 3 as in Odin.
pub fn parse_size(text: &str) -> Option<[f32; 3]> {
    let mut parts = text.split_whitespace().map(|p| p.parse::<f32>().ok().filter(|v| (-1.0..=3.0).contains(v)));
    let size = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(size)
}

impl Extras {
    pub fn on(&self, name: &str) -> bool {
        SWITCHES.iter().position(|s| s.0 == name).is_some_and(|i| self.on[i])
    }

    /// Flips a switch and gives its new state.
    pub fn toggle(&mut self, name: &str) -> Option<bool> {
        let i = SWITCHES.iter().position(|s| s.0 == name)?;
        self.on[i] = !self.on[i];
        Some(self.on[i])
    }

    /// The layers to stop, one bit each as `hides` reads them.
    pub fn layers(&self) -> u8 {
        LAYERS.iter().enumerate().filter(|(_, l)| self.on(l.0)).map(|(i, _)| 1 << i).sum()
    }

    /// The range before or after this one; none at the ends.
    pub fn next_range(&self, up: bool) -> Option<u8> {
        let at = RANGES.iter().position(|r| *r == self.range)?;
        RANGES.get(if up { at + 1 } else { at.checked_sub(1)? }).copied()
    }

    pub fn step_range(&mut self, up: bool) {
        self.range = self.next_range(up).unwrap_or(self.range);
    }

    /// One step bigger or smaller, kept within the limits.
    pub fn step_item_size(&mut self, up: bool) {
        self.item_size = if up {
            (self.item_size + helditem::STEP).min(helditem::MAX)
        } else {
            self.item_size.saturating_sub(helditem::STEP).max(helditem::MIN)
        };
    }

    pub fn range_label(&self) -> String {
        match self.range {
            0 => "all".into(),
            blocks => blocks.to_string(),
        }
    }

    pub fn serialize(&self) -> String {
        let mut out: String =
            SWITCHES.iter().zip(self.on).map(|((n, _), on)| format!("extra\t{n}\t{on}\n")).collect();
        let [x, y, z] = self.size;
        out += &format!("extra\thide-range\t{}\n", self.range);
        out += &format!("extra\tsize-xyz\t{x} {y} {z}\n");
        out += &format!("extra\tname-text\t{}\n", self.name);
        out += &format!("extra\titem-size\t{}\n", self.item_size);
        out
    }

    pub fn load(&mut self, data: &str) {
        for line in data.lines() {
            let Some((name, value)) = line.strip_prefix("extra\t").and_then(|l| l.split_once('\t')) else {
                continue;
            };
            match name {
                "hide-range" => self.range = value.parse().ok().filter(|r| RANGES.contains(r)).unwrap_or(self.range),
                "size-xyz" => self.size = parse_size(value).unwrap_or(self.size),
                "name-text" => self.name = value.into(),
                "item-size" => {
                    self.item_size = value
                        .parse()
                        .ok()
                        .filter(|v| (helditem::MIN..=helditem::MAX).contains(v))
                        .unwrap_or(self.item_size)
                }
                _ => {
                    if let Some(i) = SWITCHES.iter().position(|s| s.0 == name) {
                        self.on[i] = value == "true";
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_start_off_and_settings_round_trip() {
        let mut e = Extras::default();
        assert!(SWITCHES.iter().all(|(n, _)| !e.on(n)));
        assert_eq!(e.toggle("size"), Some(true));
        assert_eq!(e.toggle("nope"), None);
        e.step_range(true);
        e.size = [1.5, -1.0, 0.5];
        e.name = "§6Big Name".into();
        e.item_size = 64;
        let mut other = Extras::default();
        other.load(&("paul\ttrue\n".to_string() + &e.serialize()));
        assert_eq!(other, e);
        assert_eq!(other.range, 1);
    }

    #[test]
    fn item_size_round_trips_and_old_saves_load() {
        let mut e = Extras::default();
        assert_eq!(e.item_size, 100);
        e.load("extra\tsize-xyz\t1 1 1\n");
        assert_eq!(e.item_size, 100);
        for bad in ["extra\titem-size\t29\n", "extra\titem-size\t151\n", "extra\titem-size\tbig\n"] {
            e.load(bad);
            assert_eq!(e.item_size, 100, "{bad}");
        }
        e.load("extra\titem-size\t30\n");
        assert_eq!(e.item_size, 30);
        let mut other = Extras::default();
        other.load(&e.serialize());
        assert_eq!(other.item_size, 30);
    }

    #[test]
    fn stepping_stops_at_both_ends() {
        let mut e = Extras::default();
        for _ in 0..10 {
            e.step_item_size(true);
        }
        assert_eq!(e.item_size, 150);
        e.step_item_size(true);
        assert_eq!(e.item_size, 150);
        for _ in 0..20 {
            e.step_item_size(false);
        }
        assert_eq!(e.item_size, 30);
        e.step_item_size(false);
        assert_eq!(e.item_size, 30);
        e.item_size = 35;
        e.step_item_size(false);
        assert_eq!(e.item_size, 30);
    }

    #[test]
    fn size_and_range_are_checked() {
        assert_eq!(parse_size("1 2 -1"), Some([1.0, 2.0, -1.0]));
        for bad in ["1 2", "1 2 3 4", "1 2 4", "a b c", "nan 1 1"] {
            assert_eq!(parse_size(bad), None, "{bad}");
        }
        let mut e = Extras::default();
        // All first, and the old default of 3 blocks is not carried over.
        e.load("extra\trange\t3\nextra\thide-range\t200\n");
        assert_eq!((e.range, e.next_range(false), e.range_label()), (0, None, "all".into()));
        for _ in RANGES {
            e.step_range(true);
        }
        assert_eq!((e.range, e.next_range(true)), (16, None));
    }

    #[test]
    fn each_switch_hides_exactly_its_own_layer() {
        let mut e = Extras::default();
        assert_eq!(e.layers(), 0);
        for (switch, layer) in LAYERS {
            e.toggle(switch);
            for (_, other) in LAYERS {
                assert_eq!(hides(e.layers(), other), other == layer);
            }
            // The mount's health and the air bubbles stay.
            for kept in ["minecraft:vehicle_health", "minecraft:air_level", "minecraft:hotbar"] {
                assert!(!hides(e.layers(), kept));
            }
            e.toggle(switch);
        }
    }
}
