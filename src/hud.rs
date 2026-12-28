//! What each widget shows.
use crate::dungeon::Dungeon;
use crate::alerts::Alerts;
use crate::items::{Gear, Spring};
use crate::kuudra::Kuudra;
use crate::location::{Island, Location};
use crate::splits::{self, Splits};
use crate::stats::{Performance, Stats};
use crate::timers::{BossTimers, Invincibility};
use crate::ui::{ACCENT, GRAY, Line, WHITE, pair};
use std::time::Instant;

const ALERT_RED: u32 = 0xFFFF5555;

pub struct Data<'a> {
    pub location: &'a Location,
    pub stats: &'a Stats,
    pub performance: &'a Performance,
    pub gear: &'a Gear,
    pub spring: &'a Spring,
    pub splits: &'a Splits,
    pub dungeon: &'a Dungeon,
    pub saves: &'a Invincibility,
    pub ticks: &'a BossTimers,
    /// Seconds until the party's warp cooldown ends.
    pub warp: Option<u32>,
    /// Seconds of Gyro Wand cooldown left.
    pub gyro: Option<u32>,
    /// Unclaimed Croesus chests.
    pub chests: Option<u64>,
    /// Secrets found and total in this room.
    pub room: Option<(u64, u64)>,
    pub alerts: &'a Alerts,
    /// The room box is on, so the score box leaves its line out.
    pub room_box: bool,
    pub kuudra: &'a Kuudra,
    /// The Kuudra tracker's lines.
    pub tracker: &'a [Line],
}

/// 1234567 to "1,234,567".
fn commas(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn bar(label: &str, value: Option<(u64, u64)>, color: u32) -> Vec<Line> {
    value.map_or(Vec::new(), |(a, b)| {
        vec![vec![(format!("{label} "), color), (format!("{}/{}", commas(a), commas(b)), WHITE)]]
    })
}

pub fn lines(name: &str, d: &Data) -> Vec<Line> {
    let loc = d.location;
    let in_game = loc.in_skyblock;
    let optional = |label, value: &Option<String>| value.as_ref().map_or(Vec::new(), |v| pair(label, v));
    match name {
        // FPS and alerts are useful everywhere.
        "perf" => {
            let mut lines = pair("FPS", d.performance.fps);
            if let Some(tps) = d.performance.tps.read(Instant::now()) {
                lines[0].extend([(" TPS ".into(), ACCENT), (format!("{tps:.1}"), WHITE)]);
            }
            if let Some(ping) = d.performance.ping {
                lines[0].push((format!(" {ping}ms"), GRAY));
            }
            lines
        }
        "warp" => d.warp.map_or(Vec::new(), |secs| vec![vec![("Warp: ".into(), ACCENT), (format!("{secs}s"), WHITE)]]),
        "gyrocd" => d.gyro.map_or(Vec::new(), |secs| vec![vec![("Gyro: ".into(), 0xFFAA00AA), (format!("{secs}s"), WHITE)]]),
        "alert" => alert_lines(d.alerts),
        _ if !in_game => Vec::new(),
        "kuudra" | "build" | "fresh" => d.kuudra.lines(name, loc.island, Instant::now()),
        // Out of the way while a run is on.
        "ktracker" if loc.island == Island::CrimsonIsle
            || (loc.island == Island::Kuudra && !matches!(d.kuudra.phase, 1..=3)) => d.tracker.to_vec(),
        "area" if loc.island != Island::Unknown => {
            let kind = if loc.island.is_mining() { " (mining)" } else { "" };
            pair("Area", format!("{}{kind}", loc.island.name()))
        }
        "zone" => optional("Zone", &loc.zone),
        "floor" => optional("Floor", &loc.floor),
        "slayer" => match (&loc.slayer_quest, loc.slayer_zone) {
            (Some(quest), _) => pair("Slayer", quest),
            (None, Some(zone)) => pair("Slayer", format!("{zone} zone")),
            _ => Vec::new(),
        },
        "lobby" => optional("Lobby", &loc.lobby),
        "chests" if matches!(loc.island, Island::Dungeon | Island::DungeonHub) => d.chests.map_or(Vec::new(), |n| {
            vec![vec![("Chests: ".into(), GRAY), (n.to_string(), WHITE)]]
        }),
        "saves" => d
            .saves
            .rows(d.performance.tps.server(Instant::now()))
            .map(|(name, left, active)| {
                let color = if active { 0xFFFFAA00 } else { 0xFFFF5555 };
                vec![(format!("{name} "), color), (format!("{left:.1}s"), WHITE)]
            })
            .collect(),
        "score" | "room" | "puzzles" | "blessings" | "team" | "ticks" | "breaker" => dungeon_lines(name, d),
        "health" => bar("Health", d.stats.health, 0xFFFF5555),
        "mana" => bar("Mana", d.stats.mana, 0xFF55FFFF),
        "defense" => d.stats.defense.map_or(Vec::new(), |v| {
            vec![vec![("Defense ".into(), 0xFF55FF55), (commas(v), WHITE)]]
        }),
        "quiver" => d.gear.quiver.as_ref().map_or(Vec::new(), |(arrow, count)| {
            vec![vec![(format!("{arrow} "), GRAY), (format!("x{}", commas(*count)), 0xFF55FF55)]]
        }),
        "spring" => match d.spring.blocks() {
            b if b > 0.0 => pair("Spring", b),
            _ => Vec::new(),
        },
        "splits" => d
            .splits
            .rows(Instant::now())
            .into_iter()
            .map(|r| {
                let color = if r.current { 0xFFFFFF55 } else { ACCENT };
                vec![(format!("{} ", r.name), color), (splits::time(r.seconds), WHITE)]
            })
            .collect(),
        "overflow" => d.stats.overflow.filter(|&v| v > 0).map_or(Vec::new(), |v| {
            vec![vec![("Overflow ".into(), 0xFF00AAAA), (commas(v), WHITE)]]
        }),
        "vitality" => bar("Vitality", d.stats.vitality, 0xFFCC3333),
        "ehp" => d.stats.effective_health().map_or(Vec::new(), |v| {
            vec![vec![("EHP ".into(), 0xFF33BB33), (commas(v), WHITE)]]
        }),
        "speed" => d.stats.speed.map_or(Vec::new(), |v| {
            vec![vec![("Speed ".into(), WHITE), (v.to_string(), WHITE)]]
        }),
        _ => Vec::new(),
    }
}

/// Newest first. A room's news has the colour of its check mark, as in Odin.
pub fn alert_lines(alerts: &Alerts) -> Vec<Line> {
    let color = |text: &str| match text {
        "Room Cleared!" => WHITE,
        "Room Complete!" => 0xFF55FF55,
        _ => ALERT_RED,
    };
    alerts.texts().map(|text| vec![(text.to_string(), color(text))]).collect()
}

fn dungeon_lines(name: &str, d: &Data) -> Vec<Line> {
    let dg = d.dungeon;
    if d.location.island != Island::Dungeon {
        return Vec::new();
    }
    match name {
        "score" if !dg.in_boss => {
            let score = dg.score();
            let color = match score {
                300.. => 0xFF55FF55,
                270.. => 0xFFFFFF55,
                _ => 0xFFFF5555,
            };
            let mark = |on| if on { '✔' } else { '✘' };
            let mimic = if matches!(dg.floor_number(), 6 | 7) {
                format!("M{} ", mark(dg.mimic))
            } else {
                String::new()
            };
            let mut lines = vec![vec![("Score ".into(), ACCENT), (score.to_string(), color)]];
            let total = dg.total_secrets();
            if total > 0 {
                let secrets = format!("{}/{} of {total}", dg.secrets, dg.needed_secrets());
                lines.push(vec![("Secrets ".into(), ACCENT), (secrets, WHITE)]);
            }
            if !d.room_box {
                let secrets = d.room.map_or("-".into(), |(found, max)| format!("{found}/{max}"));
                lines.push(vec![("Room secrets ".into(), ACCENT), (secrets, WHITE)]);
            }
            let crypts = dg.crypts.min(5);
            let crypts_color = match crypts {
                5.. => 0xFF55FF55,
                3.. => 0xFFFFFF55,
                _ => 0xFFFF5555,
            };
            lines.push(vec![
                ("Crypts ".into(), ACCENT),
                (format!("{crypts}/5  "), crypts_color),
                ("Deaths ".into(), ACCENT),
                (dg.deaths.to_string(), WHITE),
            ]);
            lines.push(vec![(format!("{mimic}P{} Bats {}", mark(dg.prince), dg.bats.len()), GRAY)]);
            lines
        }
        "breaker" => d.gear.breaker.filter(|(left, most)| left != most).map_or(Vec::new(), |(left, most)| {
            let yellow = 0xFFFFFF55;
            vec![vec![
                (left.to_string(), yellow),
                ("/".into(), GRAY),
                (most.to_string(), yellow),
                ("⸕".into(), 0xFFFF5555),
            ]]
        }),
        "room" if !dg.in_boss => d.room.map_or(Vec::new(), |(found, max)| {
            pair("Room secrets", format!("{found}/{max}"))
        }),
        "puzzles" if !dg.in_boss && dg.puzzle_count > 0 => {
            let mut lines = vec![vec![(format!("Puzzles ({})", dg.puzzle_count), 0xFFAA00AA)]];
            lines.extend(dg.puzzles.iter().map(|p| {
                let color = match p.mark {
                    '✔' => 0xFF55FF55,
                    '✖' => 0xFFFF5555,
                    _ => 0xFFFFAA00,
                };
                // With a name after it the line must stay short.
                let (puzzle, by) = if p.by.is_empty() {
                    (p.name.as_str(), String::new())
                } else {
                    // Two puzzles start with "Ice"; "Higher" says little.
                    let first = match p.name.as_str() {
                        "Ice Fill" => "Fill",
                        "Ice Path" => "Path",
                        "Higher Or Lower" => "Blaze",
                        name => name.split(' ').next().unwrap_or_default(),
                    };
                    (first, format!(" {}", p.by.chars().take(7).collect::<String>()))
                };
                vec![(format!("{puzzle} "), WHITE), (p.mark.to_string(), color), (by, GRAY)]
            }));
            let unknown = dg.puzzle_count.saturating_sub(dg.puzzles.len() as u64);
            lines.extend((0..unknown.min(6)).map(|_| vec![("???".into(), GRAY)]));
            lines
        }
        // Two to a line keeps the column short.
        "blessings" => {
            let pieces: Vec<(&str, u32)> = dg.blessing_lines().collect();
            pieces
                .chunks(2)
                .map(|pair| {
                    let mut line = Vec::new();
                    for (i, (name, level)) in pair.iter().enumerate() {
                        let gap = if i == 0 { "" } else { "  " };
                        line.push((format!("{gap}{name} "), ACCENT));
                        line.push((level.to_string(), 0xFF55FF55));
                    }
                    line
                })
                .collect()
        }
        "team" => dg
            .team
            .iter()
            .map(|t| {
                let color = if t.dead { 0xFFFF5555 } else { WHITE };
                let class = if t.dead { "dead".into() } else { format!("{} {}", t.class, t.level) };
                vec![(format!("{} ", t.name), color), (class, GRAY)]
            })
            .collect(),
        "ticks" => d
            .ticks
            .rows(d.performance.tps.server(Instant::now()))
            .into_iter()
            .map(|(label, secs)| vec![(format!("{label} "), ACCENT), (format!("{secs:.2}s"), WHITE)])
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon::Puzzle;
    use crate::map;
    use crate::ui::{self, Ui};
    use mod_api::DrawContext;

    /// The lines of one box in an F7 run.
    fn shown(name: &str, island: Island, dungeon: &Dungeon, room_box: bool) -> Vec<Line> {
        let location = Location { in_skyblock: true, island, ..Default::default() };
        let data = Data {
            location: &location,
            stats: &Default::default(),
            performance: &Default::default(),
            gear: &Default::default(),
            spring: &Default::default(),
            splits: &Default::default(),
            dungeon,
            saves: &Default::default(),
            ticks: &Default::default(),
            warp: None,
            gyro: None,
            chests: None,
            room: None,
            alerts: &Default::default(),
            room_box,
            kuudra: &Default::default(),
            tracker: &[],
        };
        lines(name, &data)
    }

    fn text(lines: &[Line]) -> Vec<String> {
        lines.iter().map(|l| l.iter().map(|(t, _)| t.as_str()).collect()).collect()
    }

    fn floor(name: &str) -> Dungeon {
        let mut d = Dungeon::default();
        d.floor = name.into();
        d
    }

    /// A long but real F7 state.
    fn busy() -> Dungeon {
        let mut d = floor("F7");
        (d.secrets, d.secrets_percent, d.crypts, d.deaths) = (40, 66.7, 4, 10);
        d.bats = vec!["a".into(), "b".into()];
        d
    }

    #[test]
    fn score_box_counts_secrets_and_crypts() {
        let mut d = floor("F7");
        let score = |d: &Dungeon| shown("score", Island::Dungeon, d, true);
        assert_eq!(text(&score(&d))[1..], ["Crypts 0/5  Deaths 0", "M✘ P✘ Bats 0"]);
        (d.secrets, d.secrets_percent) = (12, 31.6);
        assert_eq!(text(&score(&d))[1], "Secrets 12/38 of 38");
        let apart = shown("score", Island::Dungeon, &d, false);
        assert_eq!(text(&apart)[1..3], ["Secrets 12/38 of 38", "Room secrets -"]);
        for (crypts, color) in [(2, 0xFFFF5555), (3, 0xFFFFFF55), (4, 0xFFFFFF55), (7, 0xFF55FF55)] {
            d.crypts = crypts;
            assert_eq!(score(&d)[2][1], (format!("{}/5  ", crypts.min(5)), color));
        }
        assert_eq!(score(&d)[3][0].1, GRAY);
        d.floor = "F5".into();
        assert_eq!(text(&score(&d))[3], "P✘ Bats 0");
    }

    #[test]
    fn puzzle_names_stay_apart_beside_a_player() {
        let mut d = Dungeon::default();
        d.puzzle_count = 4;
        for name in ["Ice Fill", "Ice Path", "Higher Or Lower", "Water Board"] {
            d.puzzles.push(Puzzle { name: name.into(), mark: '✔', by: "Alex".into() });
        }
        let lines = text(&shown("puzzles", Island::Dungeon, &d, true));
        assert_eq!(lines[1..], ["Fill ✔ Alex", "Path ✔ Alex", "Blaze ✔ Alex", "Water ✔ Alex"]);
    }

    #[test]
    fn no_area_line_before_the_island_is_known() {
        let d = Dungeon::default();
        assert!(shown("area", Island::Unknown, &d, true).is_empty());
        assert_eq!(text(&shown("area", Island::Hub, &d, true)), ["Area Hub"]);
    }

    /// Keeps the filled rectangles: every box but the map fills its own.
    struct Panels {
        screen: [f32; 2],
        fills: Vec<[f32; 4]>,
    }

    impl DrawContext for Panels {
        fn size(&self) -> [f32; 2] {
            self.screen
        }
        fn fill(&mut self, rect: [f32; 4], color: u32) {
            if color == ui::BACKDROPS[1].1 {
                self.fills.push(rect);
            }
        }
        fn text_scaled(&mut self, _: &str, _: [f32; 2], _: f32, _: u32, _: bool) {}
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
        fn with_scissor(&mut self, _: [f32; 4], _: &mut dyn FnMut(&mut dyn DrawContext)) -> Result<(), mod_api::GuiClipRefusal> {
            Ok(())
        }
    }

    /// The default boxes of the clear phase, at the sizes of ui.rs's test,
    /// with the score box as the game would fill it. On the narrower screen
    /// its long lines reach the middle column, whose place is set in ui.rs.
    #[test]
    fn the_score_box_covers_no_other_box() {
        let others = [
            ("area", 1, 14), ("zone", 1, 23), ("floor", 1, 8), ("health", 1, 22), ("mana", 1, 18),
            ("defense", 1, 14), ("perf", 1, 22), ("quiver", 1, 23), ("spring", 1, 11), ("splits", 4, 21),
            ("alert", 1, 33), ("warp", 1, 9), ("gyrocd", 1, 9), ("puzzles", 6, 18), ("blessings", 3, 16),
            ("saves", 3, 13), ("ticks", 1, 17), ("room", 1, 18),
        ];
        let score = shown("score", Island::Dungeon, &busy(), true);
        assert_eq!(score.len(), 4);
        let content: Vec<Vec<Line>> = ui::names()
            .map(|name| match others.iter().find(|o| o.0 == name) {
                _ if name == "score" => score.clone(),
                Some(&(_, rows, chars)) => vec![vec![("x".repeat(chars), WHITE)]; rows],
                None => Vec::new(),
            })
            .collect();
        for screen in [[537.0, 240.0], [427.0, 240.0]] {
            let mut ui = Ui::default();
            let mut draw = Panels { screen, fills: Vec::new() };
            ui.render(&mut draw, &content, Some(&map::View::default()));
            // Leave out the thin accent bars.
            let panels: Vec<[f32; 4]> = draw.fills.iter().copied().filter(|r| r[2] > 2.0).collect();
            let at = ui::names().filter(|n| content[ui::names().position(|m| m == *n).unwrap()].len() > 0);
            let names: Vec<&str> = at.collect();
            assert_eq!(panels.len(), names.len(), "{panels:?}");
            let s = names.iter().position(|n| *n == "score").unwrap();
            let [x, y, w, h] = panels[s];
            let middle = ["spring", "warp", "gyrocd", "saves", "ticks"];
            for (i, &[x2, y2, w2, h2]) in panels.iter().enumerate().filter(|&(i, _)| i != s) {
                if screen[0] < 537.0 && middle.contains(&names[i]) {
                    continue;
                }
                let apart = x + w <= x2 || x2 + w2 <= x || y + h <= y2 || y2 + h2 <= y;
                assert!(apart, "{screen:?}: score {:?} covers {} {:?}", panels[s], names[i], panels[i]);
            }
            // The longer column still ends clear of the hotbar.
            for name in ["score", "room", "puzzles", "blessings"] {
                let [x, y, w, h] = panels[names.iter().position(|n| *n == name).unwrap()];
                let clear = y + h <= screen[1] - 72.0 || x >= screen[0] * 2.0 / 3.0 || x + w <= screen[0] / 3.0;
                assert!(clear, "{screen:?}: {name} is on the hotbar {:?}", [x, y, w, h]);
            }
        }
    }
}
