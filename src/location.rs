//! Port of Odin's `LocationUtils.kt` and `Island.kt`.
//! Odin listens to packets; this polls the client's scoreboard and tab list.
use crate::text::{raw, strip_codes};
use mod_api::{ClientHost, DisplaySlot};
use std::collections::HashMap;
use std::ops::ControlFlow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Island {
    PrivateIsland, Garden, SpiderDen, CrimsonIsle, TheEnd, GoldMine, DeepCaverns,
    DwarvenMines, CrystalHollows, FarmingIsland, ThePark, Dungeon, DungeonHub, Hub,
    DarkAuction, JerryWorkshop, Kuudra, Mineshaft, Rift, BackwaterBayou,
    MoongladeMarsh, LotusAtoll, TorrhusCanyon, Safari,
    #[default]
    Unknown,
}

/// Odin's order matters: "Dungeon Hub" must be tried before "Hub".
const ISLANDS: &[(Island, &str)] = &[
    (Island::PrivateIsland, "Private Island"),
    (Island::Garden, "Garden"),
    (Island::SpiderDen, "Spider's Den"),
    (Island::CrimsonIsle, "Crimson Isle"),
    (Island::TheEnd, "The End"),
    (Island::GoldMine, "Gold Mine"),
    (Island::DeepCaverns, "Deep Caverns"),
    (Island::DwarvenMines, "Dwarven Mines"),
    (Island::CrystalHollows, "Crystal Hollows"),
    (Island::FarmingIsland, "The Farming Islands"),
    (Island::ThePark, "The Park"),
    (Island::Dungeon, "Catacombs"),
    (Island::DungeonHub, "Dungeon Hub"),
    (Island::Hub, "Hub"),
    (Island::DarkAuction, "Dark Auction"),
    (Island::JerryWorkshop, "Jerry's Workshop"),
    (Island::Kuudra, "Kuudra"),
    (Island::Mineshaft, "Mineshaft"),
    (Island::Rift, "The Rift"),
    (Island::BackwaterBayou, "Backwater Bayou"),
    (Island::MoongladeMarsh, "Moonglade Marsh"),
    (Island::LotusAtoll, "Lotus Atoll"),
    (Island::TorrhusCanyon, "Torrhus Canyon"),
    (Island::Safari, "Safari"),
];

impl Island {
    pub fn name(self) -> &'static str {
        ISLANDS.iter().find(|(i, _)| *i == self).map_or("Unknown", |(_, n)| n)
    }

    pub fn is_mining(self) -> bool {
        matches!(
            self,
            Island::GoldMine | Island::DeepCaverns | Island::DwarvenMines
                | Island::CrystalHollows | Island::Mineshaft
        )
    }

    fn from_line(line: &str) -> Self {
        let line = line.to_ascii_lowercase();
        ISLANDS
            .iter()
            .find(|(_, n)| line.contains(&n.to_ascii_lowercase()))
            .map_or(Island::Unknown, |(i, _)| *i)
    }
}

/// Not part of Odin: zones where each slayer is usually done. Edit as needed.
const SLAYER_ZONES: &[(&str, &str)] = &[
    ("Graveyard", "Revenant"),
    ("Coal Mine", "Revenant"),
    ("Spider Mound", "Tarantula"),
    ("Arachne's Burrow", "Tarantula"),
    ("Ruins", "Sven"),
    ("Howling Cave", "Sven"),
    ("Void Sepulture", "Voidgloom"),
    ("Dragon's Nest", "Voidgloom"),
    ("Stronghold", "Inferno"),
    ("Smoldering Tomb", "Inferno"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Location {
    pub in_skyblock: bool,
    pub island: Island,
    pub zone: Option<String>,
    pub floor: Option<String>,
    pub lobby: Option<String>,
    pub slayer_zone: Option<&'static str>,
    /// Boss name and progress line from the sidebar.
    pub slayer_quest: Option<String>,
}

/// Raw strings read from the client, codes included.
#[derive(Debug, Default)]
pub struct Snapshot {
    pub objective: String,
    /// Top to bottom.
    pub sidebar: Vec<String>,
    pub tab: Vec<String>,
    /// The tab list footer, where dungeon blessings are.
    pub footer: String,
}

pub fn parse(snap: &Snapshot) -> Location {
    let mut loc = Location {
        in_skyblock: snap.objective == "SBScoreboard",
        ..Default::default()
    };
    if !loc.in_skyblock {
        return loc;
    }
    let sidebar: Vec<String> =
        snap.sidebar.iter().map(|l| strip_codes(l).trim().to_string()).collect();

    for line in &snap.tab {
        let line = strip_codes(line);
        let line = line.trim();
        if line.starts_with("Area: ") || line.starts_with("Dungeon: ") {
            loc.island = Island::from_line(line);
            break;
        }
    }

    for (i, line) in sidebar.iter().enumerate() {
        if line == "Slayer Quest" {
            let quest: Vec<&str> = sidebar[i + 1..]
                .iter()
                .take(2)
                .map(String::as_str)
                .filter(|l| !l.is_empty())
                .collect();
            if !quest.is_empty() {
                loc.slayer_quest = Some(quest.join(": "));
            }
        } else if loc.lobby.is_none() {
            loc.lobby = lobby_id(line);
        }
    }

    loc.zone = zone_line(&sidebar).map(clean_zone).filter(|z| !z.is_empty());
    // "The Catacombs (F7)", "Kuudra's Hollow (T5)".
    if let Some((name, tier)) = loc.zone.as_deref().and_then(|z| z.split_once(" (")) {
        let tier = tier.trim_end_matches(')').to_string();
        if name.ends_with("The Catacombs") {
            loc.island = Island::Dungeon;
            loc.floor = Some(tier);
        } else if name.ends_with("Kuudra's Hollow") {
            loc.island = Island::Kuudra;
            loc.floor = Some(tier);
        }
    }

    loc.slayer_zone = loc.zone.as_deref().and_then(|z| {
        SLAYER_ZONES.iter().find(|(name, _)| *name == z).map(|(_, boss)| *boss)
    });
    loc
}

/// Hypixel now draws the zone icon with a custom-font glyph whose code can
/// change, so fall back to position: the zone is the line under the clock.
fn zone_line(sidebar: &[String]) -> Option<&str> {
    let marked = sidebar.iter().find(|l| {
        l.starts_with(|c| c == '⏣' || c == 'ф')
    });
    let line = match marked {
        Some(line) => line,
        None => {
            let clock = sidebar.iter().position(|l| is_clock(l))?;
            sidebar[clock + 1..].iter().find(|l| !l.is_empty())?
        }
    };
    // Drop the leading icon, whatever it is.
    Some(line.trim_start_matches(|c: char| !c.is_ascii_alphanumeric()))
}

/// "6:10am", optionally followed by a day or weather icon.
fn is_clock(line: &str) -> bool {
    let Some(word) = line.split_whitespace().next() else { return false };
    let Some(time) = word.strip_suffix("am").or_else(|| word.strip_suffix("pm")) else {
        return false;
    };
    time.split_once(':').is_some_and(|(h, m)| {
        h.parse::<u8>().is_ok() && m.len() == 2 && m.parse::<u8>().is_ok()
    })
}

/// Hypixel pads sidebar lines with emoji to keep them unique; keep name characters only.
fn clean_zone(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .collect::<String>()
        .trim()
        .to_string()
}

/// Odin's `\d\d/\d\d/\d\d (\w{0,6})`, without the regex crate.
fn lobby_id(line: &str) -> Option<String> {
    let mut words = line.split_whitespace();
    while let Some(word) = words.next() {
        let b = word.as_bytes();
        let is_date = b.len() == 8
            && b.iter().enumerate().all(|(i, c)| {
                if i == 2 || i == 5 { *c == b'/' } else { c.is_ascii_digit() }
            });
        if is_date {
            let id: String = words.next()?.chars().filter(char::is_ascii_alphanumeric).collect();
            return (!id.is_empty()).then_some(id);
        }
    }
    None
}

/// Copies what `parse` needs out of the client.
pub fn read(host: &dyn ClientHost) -> Snapshot {
    let mut snap = Snapshot::default();
    if let Ok(Some(board)) = host.client_scoreboard() {
        let mut scores: Vec<(i32, String, Option<String>)> = Vec::new();
        let _ = board.with_slot(DisplaySlot::Sidebar, &mut |objective| {
            snap.objective = objective.name().to_string();
            let _ = objective.visit_scores(&mut |score| {
                let display = score.copy_display().ok().flatten().map(|t| raw(&t));
                scores.push((score.value(), score.holder().to_string(), display));
                ControlFlow::Continue(())
            });
        });
        scores.sort_by(|a, b| b.0.cmp(&a.0));
        // Without an explicit display, a line is the holder's team prefix + name + suffix.
        // One pass over the teams serves every line.
        let mut teamed = HashMap::new();
        let _ = board.visit_teams(&mut |team| {
            let _ = team.visit_members(&mut |m| {
                if scores.iter().any(|(_, holder, display)| display.is_none() && holder == m) {
                    let prefix = team.copy_prefix().map(|t| raw(&t)).unwrap_or_default();
                    let suffix = team.copy_suffix().map(|t| raw(&t)).unwrap_or_default();
                    teamed.insert(m.to_string(), format!("{prefix}{m}{suffix}"));
                }
                ControlFlow::Continue(())
            });
            ControlFlow::Continue(())
        });
        for (_, holder, display) in scores {
            snap.sidebar.push(display.unwrap_or_else(|| teamed.remove(&holder).unwrap_or(holder)));
        }
    }
    // Outside SkyBlock nothing reads the tab list.
    if snap.objective != "SBScoreboard" {
        return snap;
    }
    if let Ok(Some(tab)) = host.client_session().client_tab_list() {
        if let Ok(Some(footer)) = tab.copy_footer() {
            snap.footer = raw(&footer);
        }
        let _ = tab.visit_entries(&mut |entry| {
            if let Ok(display) = entry.copy_display() {
                snap.tab.push(raw(&display));
            }
            ControlFlow::Continue(())
        });
    }
    snap
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(sidebar: &[&str], tab: &[&str]) -> Snapshot {
        Snapshot {
            objective: "SBScoreboard".into(),
            sidebar: sidebar.iter().map(|s| s.to_string()).collect(),
            tab: tab.iter().map(|s| s.to_string()).collect(),
            footer: String::new(),
        }
    }

    #[test]
    fn dungeon_floor() {
        let l = parse(&snap(&[" §7⏣ §cThe Catacombs §7(F7)"], &["§b§lDungeon: §7Catacombs"]));
        assert_eq!(l.island, Island::Dungeon);
        assert_eq!(l.floor.as_deref(), Some("F7"));
    }

    #[test]
    fn custom_icon_zone() {
        let l = parse(&snap(&["12/27/26 m191BA", "", "Summer 2nd", "6:10am", " \u{E067} §aYour Island"], &[]));
        assert_eq!(l.zone.as_deref(), Some("Your Island"));
    }

    #[test]
    fn kuudra_tier() {
        let l = parse(&snap(&["⏣ Kuudra's Hollow (T5)"], &[]));
        assert_eq!((l.island, l.floor.as_deref()), (Island::Kuudra, Some("T5")));
    }

    #[test]
    fn dungeon_hub_is_not_hub() {
        let l = parse(&snap(&[], &["Area: Dungeon Hub"]));
        assert_eq!(l.island, Island::DungeonHub);
    }

    #[test]
    fn mining_lobby_and_slayer() {
        let l = parse(&snap(
            &["§712/27/26 §8m12AB", "§7⏣ §aGrave🍭§ayard", "Slayer Quest", "§cRevenant Horror IV", "§7(§e12§7/§c150§7) Combat XP"],
            &["Area: Dwarven Mines"],
        ));
        assert!(l.island.is_mining());
        assert_eq!(l.lobby.as_deref(), Some("m12AB"));
        assert_eq!(l.slayer_zone, Some("Revenant"));
        assert_eq!(l.slayer_quest.as_deref(), Some("Revenant Horror IV: (12/150) Combat XP"));
    }

    #[test]
    fn other_servers_are_ignored() {
        let mut s = snap(&[], &["Area: Hub"]);
        s.objective = "bedwars".into();
        assert_eq!(parse(&s), Location::default());
    }
}
