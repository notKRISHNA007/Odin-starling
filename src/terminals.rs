//! F7 terminal solver, ported from Odin. Highlights only: it never clicks.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stack {
    /// Item id without "minecraft:".
    pub id: String,
    pub name: String,
    pub count: u32,
    pub glint: bool,
}

/// Slots already read, so names and tags are read only when a stack changes.
/// `K` is the game's stack.
pub struct Cache<K> {
    title: String,
    slots: Vec<(Option<K>, Stack)>,
}

impl<K> Default for Cache<K> {
    fn default() -> Self {
        Self { title: String::new(), slots: Vec::new() }
    }
}

impl<K: PartialEq> Cache<K> {
    pub fn clear(&mut self) {
        self.slots.clear();
    }

    /// The window's slots, given what each holds now. `read` runs for a
    /// slot whose stack differs from last time; another title starts over.
    pub fn update(
        &mut self,
        title: &str,
        now: impl ExactSizeIterator<Item = Option<K>>,
        mut read: impl FnMut(&K) -> Stack,
    ) -> Vec<Stack> {
        if self.title != title {
            self.title = title.into();
            self.slots.clear();
        }
        self.slots.resize_with(now.len(), || (None, Stack::default()));
        for (slot, key) in self.slots.iter_mut().zip(now) {
            if slot.0 != key {
                slot.1 = key.as_ref().map(&mut read).unwrap_or_default();
                slot.0 = key;
            }
        }
        self.slots.iter().map(|s| s.1.clone()).collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Panes,
    Rubix,
    Numbers,
    Starts(char),
    Select(String),
    Melody,
}

pub fn kind(title: &str) -> Option<Kind> {
    Some(match title {
        "Correct all the panes!" => Kind::Panes,
        "Change all to same color!" => Kind::Rubix,
        "Click in order!" => Kind::Numbers,
        "Click the button on time!" => Kind::Melody,
        _ => {
            if let Some(rest) = title.strip_prefix("What starts with: '") {
                Kind::Starts(rest.strip_suffix("'?")?.chars().next()?)
            } else {
                let color = title.strip_prefix("Select all the ")?.strip_suffix(" items!")?;
                Kind::Select(color.to_ascii_lowercase())
            }
        }
    })
}

impl Kind {
    /// Slots in the terminal's own window.
    pub fn size(&self) -> usize {
        match self {
            Kind::Numbers => 36,
            Kind::Select(_) | Kind::Melody => 54,
            _ => 45,
        }
    }
}

/// The English name of an item that has no name of its own, where its id says
/// something else. "What starts with" goes by the first letter.
pub fn item_name(id: &str) -> String {
    let name = match id {
        "cooked_beef" => "Steak",
        "beef" => "Raw Beef",
        "porkchop" => "Raw Porkchop",
        "chicken" => "Raw Chicken",
        "mutton" => "Raw Mutton",
        "cod" => "Raw Cod",
        "salmon" => "Raw Salmon",
        "rabbit" => "Raw Rabbit",
        "chest_minecart" => "Minecart with Chest",
        "furnace_minecart" => "Minecart with Furnace",
        "tnt_minecart" => "Minecart with TNT",
        "hopper_minecart" => "Minecart with Hopper",
        "command_block_minecart" => "Minecart with Command Block",
        "writable_book" => "Book and Quill",
        "map" => "Empty Map",
        "filled_map" => "Map",
        "spawner" => "Monster Spawner",
        "quartz" => "Nether Quartz",
        "comparator" => "Redstone Comparator",
        "repeater" => "Redstone Repeater",
        "experience_bottle" => "Bottle o' Enchanting",
        "ender_eye" => "Eye of Ender",
        "quartz_block" => "Block of Quartz",
        "iron_block" => "Block of Iron",
        "gold_block" => "Block of Gold",
        "diamond_block" => "Block of Diamond",
        "emerald_block" => "Block of Emerald",
        "lapis_block" => "Block of Lapis Lazuli",
        "redstone_block" => "Block of Redstone",
        "coal_block" => "Block of Coal",
        "netherite_block" => "Block of Netherite",
        "copper_block" => "Block of Copper",
        "raw_iron_block" => "Block of Raw Iron",
        "raw_gold_block" => "Block of Raw Gold",
        "raw_copper_block" => "Block of Raw Copper",
        "amethyst_block" => "Block of Amethyst",
        "bamboo_block" => "Block of Bamboo",
        "stripped_bamboo_block" => "Block of Stripped Bamboo",
        "resin_block" => "Block of Resin",
        _ => return id.replace('_', " "),
    };
    name.into()
}

const RUBIX: [&str; 5] = ["orange", "yellow", "green", "blue", "red"];

fn prefixes(color: &str) -> Vec<&str> {
    match color {
        "black" => vec!["black", "ink"],
        "blue" => vec!["blue", "lapis"],
        "brown" => vec!["brown", "cocoa"],
        "white" => vec!["white", "bone", "wool"],
        "green" => vec!["green", "cactus"],
        "red" => vec!["red", "rose"],
        "yellow" => vec!["yellow", "dandelion"],
        "silver" | "light gray" => vec!["silver", "light gray"],
        other => vec![other],
    }
}

/// One slot to mark: index, colour and an optional number.
pub type Mark = (usize, u32, Option<String>);

const GREEN: u32 = 0xC0468F68;
const DIM: u32 = 0xA0507C9C;
const RED: u32 = 0xC0B05454;

/// `goal` keeps the Rubix target colour between frames.
/// Rubix by left clicks alone: the colour that takes the fewest, and how
/// many each pane needs.
pub fn solve_left(slots: &[Stack], goal: &mut Option<usize>) -> Vec<Mark> {
    let panes: Vec<(usize, usize)> = slots
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let color = s.id.strip_suffix("_stained_glass_pane")?;
            Some((i, RUBIX.iter().position(|c| *c == color)?))
        })
        .collect();
    if panes.len() < 9 {
        return Vec::new();
    }
    let clicks = |to: usize, from: usize| (to + 5 - from) % 5;
    let target = *goal
        .get_or_insert_with(|| (0..5).min_by_key(|&g| panes.iter().map(|p| clicks(g, p.1)).sum::<usize>()).unwrap_or(0));
    panes
        .into_iter()
        .filter_map(|(i, color)| {
            let n = clicks(target, color);
            (n != 0).then(|| (i, GREEN, Some(n.to_string())))
        })
        .collect()
}

pub fn solve(kind: &Kind, slots: &[Stack], goal: &mut Option<usize>) -> Vec<Mark> {
    let found = |test: &dyn Fn(&Stack) -> bool| -> Vec<Mark> {
        (0..slots.len()).filter(|&i| test(&slots[i])).map(|i| (i, GREEN, None)).collect()
    };
    match kind {
        Kind::Panes => found(&|s| s.id == "red_stained_glass_pane"),
        Kind::Numbers => {
            let mut red: Vec<usize> =
                (0..slots.len()).filter(|&i| slots[i].id == "red_stained_glass_pane").collect();
            red.sort_by_key(|&i| slots[i].count);
            red.into_iter()
                .enumerate()
                .map(|(n, i)| {
                    let color = match n { 0 => GREEN, 1 => DIM, 2 => 0x60507C9C, _ => 0 };
                    (i, color, Some(slots[i].count.to_string()))
                })
                .collect()
        }
        Kind::Starts(letter) => found(&|s| {
            s.name.chars().next().is_some_and(|c| c.eq_ignore_ascii_case(letter))
                && (!s.glint || s.id.ends_with("golden_apple"))
        }),
        Kind::Select(color) => {
            let wanted = prefixes(color);
            found(&|s| {
                let name = s.name.to_ascii_lowercase();
                s.id != "black_stained_glass_pane"
                    && !s.glint
                    && wanted.iter().any(|p| name.starts_with(p))
            })
        }
        Kind::Rubix => {
            let panes: Vec<(usize, usize)> = slots
                .iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    let color = s.id.strip_suffix("_stained_glass_pane")?;
                    Some((i, RUBIX.iter().position(|c| *c == color)?))
                })
                .collect();
            if panes.len() < 9 {
                return Vec::new();
            }
            // Left clicks go forward, right clicks back; take the shorter way.
            let clicks = |to: usize, from: usize| {
                let forward = (to + 5 - from) % 5;
                if forward > 2 { forward as i32 - 5 } else { forward as i32 }
            };
            let target = *goal.get_or_insert_with(|| {
                (0..5)
                    .min_by_key(|&g| panes.iter().map(|p| clicks(g, p.1).abs()).sum::<i32>())
                    .unwrap_or(0)
            });
            panes
                .into_iter()
                .filter_map(|(i, color)| {
                    let n = clicks(target, color);
                    (n != 0).then(|| (i, if n > 0 { GREEN } else { RED }, Some(n.to_string())))
                })
                .collect()
        }
        Kind::Melody => {
            let at = |id: &str| slots.iter().rposition(|s| s.id == id);
            let target = at("magenta_stained_glass_pane");
            let moving = at("lime_stained_glass_pane");
            let mut out: Vec<Mark> = target.into_iter().map(|i| (i, 0x909070B8, None)).collect();
            if let (Some(t), Some(m)) = (target, moving) {
                if t % 9 == m % 9 {
                    out.extend(at("lime_terracotta").map(|i| (i, GREEN, None)));
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_changed_slot_is_read_again() {
        let mut cache = Cache::<u32>::default();
        let reads = std::cell::RefCell::new(Vec::new());
        let go = |cache: &mut Cache<u32>, title: &str, now: [Option<u32>; 3]| {
            cache.update(title, now.into_iter(), |&k| {
                reads.borrow_mut().push(k);
                Stack { count: k, ..Default::default() }
            })
        };
        go(&mut cache, "a", [Some(1), None, Some(3)]);
        go(&mut cache, "a", [Some(1), None, Some(3)]);
        assert_eq!(reads.take(), [1, 3]);
        let got = go(&mut cache, "a", [Some(1), Some(2), Some(3)]);
        assert_eq!(reads.take(), [2]);
        assert_eq!(got.iter().map(|s| s.count).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(go(&mut cache, "a", [None, Some(2), Some(3)])[0].count, 0);
        go(&mut cache, "b", [None, Some(2), Some(3)]);
        assert_eq!(reads.take(), [2, 3]);
    }

    fn s(id: &str, count: u32) -> Stack {
        Stack { id: id.into(), name: id.replace('_', " "), count, glint: false }
    }

    #[test]
    fn titles_and_solutions() {
        assert_eq!(kind("What starts with: 'A'?"), Some(Kind::Starts('A')));
        assert_eq!(kind("Select all the LIGHT GRAY items!"), Some(Kind::Select("light gray".into())));
        assert_eq!(kind("Chest"), None);
        let slots = [s("red_stained_glass_pane", 2), s("lime_stained_glass_pane", 1), s("red_stained_glass_pane", 1)];
        let got = solve(&Kind::Numbers, &slots, &mut None);
        assert_eq!(got.iter().map(|m| m.0).collect::<Vec<_>>(), [2, 0]);
        let mut rubix = vec![s("orange_stained_glass_pane", 1); 8];
        rubix.push(s("red_stained_glass_pane", 1));
        let got = solve(&Kind::Rubix, &rubix, &mut None);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].2.as_deref(), Some("1"));
    }

    fn marked(title: &str, slots: &[Stack]) -> Vec<usize> {
        solve(&kind(title).unwrap(), slots, &mut None).iter().map(|m| m.0).collect()
    }

    #[test]
    fn an_item_without_a_name_goes_by_its_english_name() {
        let item = |id: &str| Stack { name: item_name(id), ..s(id, 1) };
        let slots = [item("cooked_beef"), item("spawner"), item("beef"), item("quartz_block"), item("quartz"), item("stick")];
        assert_eq!(marked("What starts with: 'S'?", &slots), [0, 5]);
        assert_eq!(marked("What starts with: 'R'?", &slots), [2]);
        assert_eq!(marked("What starts with: 'B'?", &slots), [3]);
        assert!(marked("What starts with: 'Q'?", &slots).is_empty());
        assert_eq!(marked("What starts with: 'M'?", &slots), [1]);
        assert_eq!(marked("What starts with: 'N'?", &slots), [4]);
        // The colour words the Select terminal goes by are untouched.
        for (id, color) in [("lapis_lazuli", "BLUE"), ("ink_sac", "BLACK"), ("bone_meal", "WHITE"), ("rose_bush", "RED")] {
            assert_eq!(marked(&format!("Select all the {color} items!"), &[item(id)]), [0], "{id}");
        }
    }

    #[test]
    fn select_goes_by_other_names_of_a_colour() {
        let slots = [s("light_gray_dye", 1), s("gray_dye", 1), s("lapis_lazuli", 1), s("light_blue_dye", 1)];
        assert_eq!(marked("Select all the SILVER items!", &slots), [0]);
        assert_eq!(marked("Select all the BLUE items!", &slots), [2]);
        assert_eq!(marked("Select all the GRAY items!", &slots), [1]);
    }

    #[test]
    fn a_glint_rules_an_item_out_except_a_golden_apple() {
        let glint = |id: &str| Stack { glint: true, ..s(id, 1) };
        let slots = [glint("golden_apple"), glint("gold_ingot"), s("gold_nugget", 1)];
        assert_eq!(marked("What starts with: 'G'?", &slots), [0, 2]);
    }
}
