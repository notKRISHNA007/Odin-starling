//! A small dungeon map drawn from the scanned rooms. Only rooms walked into
//! are shown, plus a grey hint behind each of their doors.
use crate::scan::{DoorKind, Scanner};

const CELL: f32 = 11.0;
const GAP: f32 = 2.0;
/// How wide a door is drawn.
const DOOR: f32 = 4.0;
const HINT: u32 = 0xFF50_5050;
const NORMAL_DOOR: u32 = 0xFFC8_9060;
const WITHER_DOOR: u32 = 0xFFB8_B8B8;
const BLOOD_DOOR: u32 = 0xFFFF_3030;
/// Width and height in GUI pixels at scale 1, with a line for the room name.
pub const SIZE: [f32; 2] = [6.0 * (CELL + GAP) + 1.0, 6.0 * (CELL + GAP) + 11.0];

/// Rectangles to fill, relative to the map's corner.
#[derive(Default)]
pub struct View {
    pub fills: Vec<([f32; 4], u32)>,
    pub title: String,
}

fn color(kind: &str) -> u32 {
    let rgb = match kind {
        "ENTRANCE" => 0x1E9E3C,
        "BLOOD" => 0xD02020,
        "FAIRY" => 0xE060C0,
        "PUZZLE" => 0x9040C0,
        "TRAP" => 0xD07020,
        "CHAMPION" => 0xD0C020,
        _ => 0x8A5A30,
    };
    0xFF00_0000 | rgb
}

/// World position to a point on the map. Rooms are 31 blocks, gaps 1.
fn point(v: f64) -> f32 {
    ((v + 201.0) / 32.0).clamp(0.0, 6.0) as f32 * (CELL + GAP)
}

pub fn view(scan: &Scanner, player: [f64; 3]) -> View {
    let mut fills = Vec::new();
    let at = |c: i32| c as f32 * (CELL + GAP) + 1.0;
    let visited = |cell| scan.at(cell).is_some_and(|i| scan.rooms[i].visited);
    for (i, room) in scan.rooms.iter().enumerate().filter(|r| r.1.visited) {
        let paint = color(room.def.kind);
        for &[x, z] in &room.cells {
            fills.push(([at(x), at(z), CELL, CELL], paint));
            // Fill the gaps between cells of the same room.
            if x < 5 && scan.at([x + 1, z]) == Some(i) {
                fills.push(([at(x) + CELL, at(z), GAP, CELL], paint));
            }
            if z < 5 && scan.at([x, z + 1]) == Some(i) {
                fills.push(([at(x), at(z) + CELL, CELL, GAP], paint));
            }
        }
    }
    let doors = || scan.doors.iter().filter(|d| d.cells.into_iter().any(visited));
    // Just the cell a door leads to: nothing of the room's kind or shape.
    for door in doors() {
        for [x, z] in door.cells.into_iter().filter(|&c| !visited(c)) {
            fills.push(([at(x), at(z), CELL, CELL], HINT));
        }
    }
    for door in doors() {
        let [[x, z], other] = door.cells;
        let inset = (CELL - DOOR) / 2.0;
        let rect = if other[0] != x {
            [at(x) + CELL, at(z) + inset, GAP, DOOR]
        } else {
            [at(x) + inset, at(z) + CELL, DOOR, GAP]
        };
        let paint = match door.kind {
            DoorKind::Normal => NORMAL_DOOR,
            DoorKind::Wither => WITHER_DOOR,
            DoorKind::Blood => BLOOD_DOOR,
        };
        fills.push((rect, paint));
    }
    fills.push(([point(player[0]) - 1.0, point(player[2]) - 1.0, 3.0, 3.0], 0xFFFF_FFFF));
    let title = scan.room().map_or(String::new(), |r| match r.def.secrets {
        0 => r.def.name.to_string(),
        n => format!("{} ({n})", r.def.name),
    });
    View { fills, title }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::ROOMS;
    use crate::scan::{Door, Room};

    fn scanner(rooms: &[(&str, &[[i32; 2]], bool)]) -> Scanner {
        let mut s = Scanner::default();
        for &(name, cells, seen) in rooms {
            let def = ROOMS.iter().find(|r| r.name == name).unwrap();
            for &cell in cells {
                s.test_add(cell, def);
            }
            let room: &mut Room = s.rooms.last_mut().unwrap();
            room.visited = seen;
        }
        s
    }

    fn cell(x: i32, z: i32) -> [f32; 4] {
        [x as f32 * 13.0 + 1.0, z as f32 * 13.0 + 1.0, CELL, CELL]
    }

    #[test]
    fn only_visited_rooms_and_hints_show() {
        let mut s = scanner(&[
            ("Quiz", &[[0, 0]], true),
            ("Altar", &[[1, 0], [2, 0]], false),
            ("Blood", &[[4, 4]], false),
        ]);
        let player = [-185.0, 70.0, -185.0];
        // Without a door, the unvisited rooms are not there at all.
        assert_eq!(view(&s, player).fills.len(), 2);
        s.doors.push(Door { cells: [[0, 0], [1, 0]], kind: DoorKind::Wither });
        s.doors.push(Door { cells: [[4, 4], [5, 4]], kind: DoorKind::Blood });
        let fills = view(&s, player).fills;
        assert_eq!(
            fills,
            [
                (cell(0, 0), color("PUZZLE")),
                (cell(1, 0), HINT),
                ([12.0, 4.5, GAP, DOOR], WITHER_DOOR),
                // The dot sits in the middle of the first cell.
                ([5.5, 5.5, 3.0, 3.0], 0xFFFF_FFFF),
            ]
        );
    }

    #[test]
    fn doors_line_up_with_cells() {
        let mut s = scanner(&[("Quiz", &[[2, 2]], true), ("Altar", &[[2, 3]], true)]);
        s.doors.push(Door { cells: [[2, 2], [2, 3]], kind: DoorKind::Normal });
        // Standing in the door, world column -121 by -105.
        let fills = view(&s, [-120.5, 70.0, -104.5]).fills;
        let door = fills[fills.len() - 2];
        assert_eq!(door, ([30.5, 38.0, DOOR, GAP], NORMAL_DOOR));
        let dot = fills[fills.len() - 1].0;
        assert!((dot[0] + 1.0 - 32.5).abs() < 0.5 && (dot[1] + 1.0 - 39.0).abs() < 0.5, "{dot:?}");
        assert!(!fills.iter().any(|f| f.1 == HINT));
    }
}
