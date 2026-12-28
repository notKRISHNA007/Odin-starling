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
        "area" => {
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
            let mut lines = vec![
                vec![("Score ".into(), ACCENT), (score.to_string(), color)],
                vec![
                    ("Crypts ".into(), ACCENT),
                    (format!("{}  ", dg.crypts.min(5)), WHITE),
                    ("Deaths ".into(), ACCENT),
                    (dg.deaths.to_string(), WHITE),
                ],
                vec![(format!("{mimic}P{} Bats {}", mark(dg.prince), dg.bats.len()), GRAY)],
            ];
            if !d.room_box {
                let secrets = d.room.map_or("-".into(), |(found, max)| format!("{found}/{max}"));
                lines.insert(1, vec![("Room secrets ".into(), ACCENT), (secrets, WHITE)]);
            }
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
                    let first = p.name.split(' ').next().unwrap_or_default();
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
