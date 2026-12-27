//! A small dungeon map drawn from the scanned rooms.
use crate::scan::Scanner;

const CELL: f32 = 11.0;
const GAP: f32 = 2.0;
/// Width and height in GUI pixels at scale 1, with a line for the room name.
pub const SIZE: [f32; 2] = [6.0 * (CELL + GAP) + 1.0, 6.0 * (CELL + GAP) + 11.0];

/// Rectangles to fill, relative to the map's corner.
#[derive(Default)]
pub struct View {
    pub fills: Vec<([f32; 4], u32)>,
    pub title: String,
}

fn color(kind: &str, visited: bool) -> u32 {
    let rgb = match kind {
        "ENTRANCE" => 0x1E9E3C,
        "BLOOD" => 0xD02020,
        "FAIRY" => 0xE060C0,
        "PUZZLE" => 0x9040C0,
        "TRAP" => 0xD07020,
        "CHAMPION" => 0xD0C020,
        _ => 0x8A5A30,
    };
    if visited { 0xFF00_0000 | rgb } else { 0x8000_0000 | rgb }
}

/// World position to a point on the map. Rooms are 31 blocks, gaps 1.
fn point(v: f64) -> f32 {
    ((v + 201.0) / 32.0).clamp(0.0, 6.0) as f32 * (CELL + GAP)
}

pub fn view(scan: &Scanner, player: [f64; 3], doors: &[([i32; 2], bool)]) -> View {
    let mut fills = Vec::new();
    let at = |c: i32| c as f32 * (CELL + GAP) + 1.0;
    for (i, room) in scan.rooms.iter().enumerate() {
        let paint = color(room.def.kind, room.visited);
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
    let mut dot = |[x, z]: [f64; 2], paint| fills.push(([point(x) - 1.0, point(z) - 1.0, 3.0, 3.0], paint));
    for &([x, z], blood) in doors {
        dot([f64::from(x), f64::from(z)], if blood { 0xFFFF3030 } else { 0xFF101010 });
    }
    dot([player[0], player[2]], 0xFFFFFFFF);
    let title = scan.room().map_or(String::new(), |r| match r.def.secrets {
        0 => r.def.name.to_string(),
        n => format!("{} ({n})", r.def.name),
    });
    View { fills, title }
}
