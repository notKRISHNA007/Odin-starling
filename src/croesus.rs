//! Port of Odin's `Croesus` chest states and chest count. Display only: nothing
//! is clicked. Profit is in `profit.rs`.
use crate::fresh::Fresh;
use crate::text::{raw, strip_codes};
use mod_api::{ClientHost, DrawContext, ItemStack, MenuRef};

/// Odin warns above this many unclaimed chests.
const LIMIT: u64 = 55;
/// Slots of the biggest chest window.
const SLOTS: usize = 54;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Unopened,
    Opened,
    Done,
}

/// "Croesus" or "(1/3) Croesus".
pub fn is_menu(title: &str) -> bool {
    is_paged(title, "Croesus")
}

/// `name`, or `(1/3) name`.
pub fn is_paged(title: &str, name: &str) -> bool {
    let name = title.strip_suffix(name);
    name.is_some_and(|rest| {
        rest.is_empty()
            || rest.strip_prefix('(').and_then(|r| r.strip_suffix(") ")).is_some_and(|pages| {
                pages.split_once('/').is_some_and(|(a, b)| a.parse::<u32>().is_ok() && b.parse::<u32>().is_ok())
            })
    })
}

/// A run's state from its item name and lore, codes stripped.
pub fn status(name: &str, lore: &[String]) -> Option<Status> {
    if !matches!(name, "The Catacombs" | "Master Mode The Catacombs") {
        return None;
    }
    Some(lore_status(lore))
}

/// What a run's lore says about its chests.
pub fn lore_status(lore: &[String]) -> Status {
    if lore.iter().any(|l| l == "No more chests to open!") {
        Status::Done
    } else if lore.iter().any(|l| l.strip_prefix("Opened Chest: ").is_some_and(|c| !c.is_empty())) {
        Status::Opened
    } else {
        Status::Unopened
    }
}

/// Translucent, so the item stays visible.
fn color(status: Status) -> u32 {
    match status {
        Status::Unopened => 0x704C9A70,
        Status::Opened => 0x80B8863C,
        Status::Done => 0x80801010,
    }
}

/// The tab list line " Unclaimed chests: N", codes stripped.
pub fn unclaimed(line: &str) -> Option<u64> {
    line.strip_prefix(" Unclaimed chests: ")?.trim_end().parse().ok()
}

pub struct Croesus {
    pub on: bool,
    /// Unclaimed chests as last listed.
    pub chests: Option<u64>,
    /// Each slot's stack and what it showed, so lore is read once.
    seen: Vec<(Option<ItemStack>, Option<Status>)>,
    fresh: Fresh<(MenuRef, [f32; 2])>,
    boxes: Vec<Option<[f32; 4]>>,
}

impl Default for Croesus {
    fn default() -> Self {
        Self { on: true, chests: None, seen: Vec::new(), fresh: Fresh::default(), boxes: Vec::new() }
    }
}

impl Croesus {
    /// Reads the tab list. True when the count has just gone over the limit.
    pub fn tab(&mut self, lines: &[String]) -> bool {
        let Some(now) = lines.iter().find_map(|l| unclaimed(&strip_codes(l))) else { return false };
        let before = self.chests.replace(now);
        now > LIMIT && before.is_none_or(|b| b <= LIMIT)
    }

    pub fn mark(&mut self, host: &dyn ClientHost, draw: &mut dyn DrawContext) {
        self.mark_with(host, draw, &status);
    }

    /// Reads every slot again on the next draw.
    pub fn forget(&mut self) {
        self.seen.clear();
        self.fresh.forget();
    }

    /// Fills the slots `status` gives a state, from each item's name and lore.
    pub fn mark_with(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        status: &dyn Fn(&str, &[String]) -> Option<Status>,
    ) {
        let Some(menu) = host.local_player().and_then(|p| p.container_menu(host)) else { return };
        if self.fresh.due((menu, draw.size())) {
            let Some(boxes) = menu.slot_boxes(host) else { return self.fresh.forget() };
            self.boxes = boxes;
            self.seen.resize(SLOTS, (None, None));
            for (i, seen) in self.seen.iter_mut().enumerate().take(self.boxes.len()) {
                let stack = menu.slot(host, i).flatten();
                if seen.0 != stack {
                    let state = stack.as_ref().and_then(|s| {
                        let name = s.custom_name(host).ok().flatten().map(|t| strip_codes(&raw(&t)))?;
                        let lore: Vec<String> =
                            s.lore(host).unwrap_or_default().iter().map(|t| strip_codes(&raw(t))).collect();
                        status(&name, &lore)
                    });
                    *seen = (stack, state);
                }
            }
        }
        for (seen, rect) in self.seen.iter().zip(&self.boxes) {
            if let (Some(state), Some(rect)) = (seen.1, rect) {
                draw.fill(*rect, color(state));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_titles() {
        assert!(is_menu("Croesus"));
        assert!(is_menu("(1/3) Croesus"));
        assert!(!is_menu("Croesus Rewards"));
        assert!(!is_menu("Old Croesus"));
        assert!(!is_menu("(a/3) Croesus"));
    }

    #[test]
    fn status_from_lore() {
        let lore = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let name = "The Catacombs";
        assert_eq!(status(name, &lore(&["Floor VII", "No chests opened yet!"])), Some(Status::Unopened));
        assert_eq!(status(name, &lore(&["Opened Chest: Obsidian"])), Some(Status::Opened));
        assert_eq!(
            status("Master Mode The Catacombs", &lore(&["Opened Chest: Gold", "No more chests to open!"])),
            Some(Status::Done)
        );
        assert_eq!(status("Kuudra's Hollow", &lore(&["No more chests to open!"])), None);
    }

    #[test]
    fn chest_count_alerts_once_above_the_limit() {
        let tab = |n: u64| vec![format!("§r Unclaimed chests: §r§c{n}")];
        let mut c = Croesus::default();
        assert!(!c.tab(&tab(55)));
        assert!(c.tab(&tab(56)));
        assert!(!c.tab(&tab(57)));
        assert!(!c.tab(&["Area: Dungeon Hub".into()]));
        assert_eq!(c.chests, Some(57));
        assert!(!c.tab(&tab(10)));
        assert!(c.tab(&tab(60)));
    }
}
