use super::*;
use crate::data::ROOMS;
use crate::scan::Door;

fn scanner(rooms: &[(&str, &[[i32; 2]], bool)]) -> Scanner {
    let mut s = Scanner::default();
    for &(name, cells, seen) in rooms {
        let def = ROOMS.iter().find(|r| r.name == name).unwrap();
        for &cell in cells {
            s.test_add(cell, def);
        }
        s.rooms.last_mut().unwrap().visited = seen;
    }
    s
}

/// A normal room with secrets.
fn normal(skip: usize) -> &'static str {
    ROOMS.iter().filter(|r| r.kind == "NORMAL" && r.shape == "1x1" && r.secrets > 1).nth(skip).unwrap().name
}

fn bare() -> &'static str {
    ROOMS.iter().find(|r| r.kind == "NORMAL" && r.shape == "1x1" && r.secrets == 0).unwrap().name
}

const PLAYER: [f64; 3] = [-185.0, 70.0, -185.0];

fn view(map: &mut Map, s: &Scanner) -> View {
    map.view(s, "F7", PLAYER, 0.0, None, &[])
}

fn painted(view: &View, color: u32) -> Vec<[f32; 4]> {
    view.base.0.iter().filter(|f| f.1 == color).map(|f| f.0).collect()
}

/// The stubs between rooms, without a wither door's rim.
fn stubs(view: &View) -> Vec<u32> {
    let width = |w| w == DOOR || w == LOCK;
    let stub = |f: &&Fill| f.0[2] == GAP && width(f.0[3]) || width(f.0[2]) && f.0[3] == GAP;
    view.base.0.iter().filter(stub).map(|f| f.1).filter(|&c| c != SHADE).collect()
}

fn cell(x: i32, z: i32) -> [f32; 4] {
    [PAD + x as f32 * PITCH, PAD + z as f32 * PITCH, CELL, CELL]
}

fn facts<'a>(ticks: u32, here: Option<usize>, mates: &'a [Option<usize>], starred: &'a [Star]) -> Facts<'a> {
    Facts { ticks, puzzles: &[], blood_done: false, percent: 10, here, at: PLAYER, secrets: None, mates, starred, completed: 0 }
}

/// A starred mob beside the player.
fn star(id: u32, room: usize) -> Star {
    Star { id, room, at: PLAYER }
}

/// Has been in the room a while, then "Cleared" rises and settles.
fn rise(map: &mut Map, s: &mut Scanner, ticks: u32, here: Option<usize>, mates: &[Option<usize>], starred: &[Star]) {
    let percent = map.percent.unwrap_or(10);
    map.update(s, &Facts { percent, ..facts(ticks, here, mates, starred) });
    for at in [ticks + INSIDE, ticks + INSIDE + SETTLE] {
        map.update(s, &Facts { percent: percent + 5, ..facts(at, here, mates, starred) });
    }
}

fn marks(map: &Map, s: &Scanner) -> Vec<Option<Mark>> {
    (0..s.rooms.len()).map(|i| map.mark_of(i, &s.rooms[i])).collect()
}

const WHITE: Option<Mark> = Some(Mark::White);
const GREEN: Option<Mark> = Some(Mark::Green);

#[test]
fn a_wither_door_is_plain_black() {
    let mut s = scanner(&[(normal(0), &[[0, 0]], true), (normal(1), &[[1, 0]], false)]);
    s.doors.push(Door { cells: [[0, 0], [1, 0]], kind: DoorKind::Wither });
    let v = view(&mut Map::default(), &s);
    assert_eq!(painted(&v, LOCKED), [[PAD + CELL, PAD + 3.0, GAP, LOCK]]);
    // Nothing else is drawn in the gap.
    assert_eq!(v.base.0.iter().filter(|f| f.0[0] == PAD + CELL && f.0[2] == GAP).count(), 1);
}

#[test]
fn a_blood_door_is_red() {
    let mut s = scanner(&[(normal(0), &[[0, 0]], true), ("Blood", &[[1, 0]], false)]);
    s.doors.push(Door { cells: [[0, 0], [1, 0]], kind: DoorKind::Blood });
    let v = view(&mut Map::default(), &s);
    assert_eq!(stubs(&v), [BLOOD]);
}

#[test]
fn an_opened_wither_door_is_a_normal_door() {
    let mut s = scanner(&[(normal(0), &[[0, 0]], true), (normal(1), &[[1, 0]], true)]);
    s.doors.push(Door { cells: [[0, 0], [1, 0]], kind: DoorKind::Wither });
    let mut map = Map::default();
    assert_eq!(stubs(&view(&mut map, &s)), [LOCKED]);
    // The scanner does this once the coal blocks are gone.
    s.doors[0].kind = DoorKind::Normal;
    let v = view(&mut map, &s);
    assert_eq!(stubs(&v), [NORMAL]);
    assert!(painted(&v, LOCKED).is_empty());
}

#[test]
fn a_cleared_room_gets_a_white_check() {
    let mut s = scanner(&[(normal(0), &[[0, 0]], true)]);
    let mut map = Map::default();
    rise(&mut map, &mut s, 0, Some(0), &[], &[]);
    assert_eq!(marks(&map, &s), [WHITE]);
    let v = view(&mut map, &s);
    assert_eq!((painted(&v, DONE).len(), painted(&v, FULL).len()), (7, 0));
}

#[test]
fn all_secrets_turn_the_white_check_green() {
    let mut s = scanner(&[(normal(0), &[[0, 0]], true)]);
    let max = u64::from(s.rooms[0].def.secrets);
    let mut map = Map::default();
    let read = |map: &mut Map, s: &mut Scanner, ticks, here, found, max| {
        let percent = map.percent.unwrap_or(10);
        map.update(s, &Facts { percent, secrets: Some((found, max)), ..facts(ticks, here, &[], &[]) });
    };
    // Just walked in: the bar may still show the last room.
    read(&mut map, &mut s, 0, Some(0), 1, max);
    // Another room's count.
    read(&mut map, &mut s, ARRIVED, Some(0), 1, max + 1);
    assert_eq!(map.known[0].found, None);
    read(&mut map, &mut s, ARRIVED, Some(0), 1, max);
    rise(&mut map, &mut s, ARRIVED + 4, Some(0), &[], &[]);
    assert_eq!(marks(&map, &s), [WHITE]);
    // Not in the room you stand in: the arrow would cover it.
    assert!(view(&mut map, &s).base.1.is_empty());
    read(&mut map, &mut s, 400, None, 0, 0);
    assert_eq!(view(&mut map, &s).base.1[0].1, format!("1/{max}"));
    map.secrets = false;
    assert!(view(&mut map, &s).base.1.is_empty());
    map.secrets = true;
    // A later visit, after a teammate found the rest.
    read(&mut map, &mut s, 500, None, 0, 0);
    read(&mut map, &mut s, 600, Some(0), max, max);
    read(&mut map, &mut s, 600 + ARRIVED, Some(0), max, max);
    assert_eq!(marks(&map, &s), [GREEN]);
    let v = view(&mut map, &s);
    assert_eq!((painted(&v, FULL).len(), painted(&v, DONE).len(), v.base.1.len()), (7, 0, 0));
    // All secrets alone do not clear a room.
    let mut map = Map::default();
    read(&mut map, &mut s, 0, Some(0), max, max);
    read(&mut map, &mut s, ARRIVED, Some(0), max, max);
    assert_eq!(marks(&map, &s), [None]);
}

#[test]
fn a_cleared_room_without_secrets_is_green_at_once() {
    let mut s = scanner(&[(bare(), &[[0, 0]], true)]);
    let mut map = Map::default();
    rise(&mut map, &mut s, 0, Some(0), &[], &[]);
    assert_eq!(marks(&map, &s), [GREEN]);
}

#[test]
fn your_room_is_settled_even_when_you_leave_early() {
    let two = || scanner(&[(normal(0), &[[0, 0]], true), (normal(1), &[[1, 0]], true)]);
    // Seen to die: yours is taken first, whether the teammate is seen or not.
    for mates in [&[Some(1)][..], &[None]] {
        let (mut s, mut map) = (two(), Map::default());
        map.update(&mut s, &facts(0, Some(0), mates, &[star(1, 0)]));
        rise(&mut map, &mut s, 4, Some(0), mates, &[]);
        assert_eq!(marks(&map, &s), [WHITE, None]);
    }
    // A mob left while the number moves: nothing, until it is gone, you have
    // left and come back and stayed a while.
    let (mut s, mut map) = (two(), Map::default());
    rise(&mut map, &mut s, 0, Some(0), &[None], &[star(1, 0)]);
    assert_eq!(marks(&map, &s), [None, None]);
    let later = |map: &mut Map, s: &mut Scanner, ticks, here| {
        map.update(s, &Facts { percent: 15, ..facts(ticks, here, &[], &[]) });
    };
    later(&mut map, &mut s, 100, Some(0));
    later(&mut map, &mut s, 200, Some(0));
    assert_eq!(marks(&map, &s), [None, None]);
    later(&mut map, &mut s, 204, None);
    later(&mut map, &mut s, 300, Some(0));
    later(&mut map, &mut s, 300 + BEFORE - 4, Some(0));
    assert_eq!(marks(&map, &s), [None, None]);
    later(&mut map, &mut s, 300 + BEFORE, Some(0));
    assert_eq!(marks(&map, &s), [WHITE, None]);
    // Its last mob dies and you are gone before the number moves.
    let (mut s, mut map) = (two(), Map::default());
    map.update(&mut s, &facts(0, Some(0), &[], &[star(1, 0)]));
    map.update(&mut s, &facts(100, Some(0), &[], &[star(1, 0)]));
    map.update(&mut s, &facts(104, Some(0), &[], &[]));
    map.update(&mut s, &facts(108, None, &[], &[]));
    rise(&mut map, &mut s, 112, None, &[None], &[]);
    assert_eq!(marks(&map, &s), [WHITE, None]);
}

#[test]
fn a_teammates_room_needs_to_be_certain() {
    let two = || scanner(&[(normal(0), &[[0, 0]], false), (normal(1), &[[1, 0]], false)]);
    let (mut s, mut map) = (two(), Map::default());
    rise(&mut map, &mut s, 0, None, &[Some(1)], &[]);
    assert_eq!(marks(&map, &s), [None, WHITE]);
    assert!(s.rooms[1].visited && !s.rooms[0].visited);
    // Two places it could be, someone out of sight, or a mob left.
    for (mates, starred) in [(&[Some(0), Some(1)][..], &[][..]), (&[Some(1), None], &[]), (&[Some(1)], &[star(1, 1)])] {
        let (mut s, mut map) = (two(), Map::default());
        rise(&mut map, &mut s, 0, None, mates, starred);
        assert_eq!(marks(&map, &s), [None, None], "{mates:?} {starred:?}");
    }
    // The first reading and a rejoin's jump are no rise.
    let (mut s, mut map) = (scanner(&[("Old Trap", &[[0, 0]], false), (normal(1), &[[1, 0]], false)]), Map::default());
    for (ticks, percent) in [(0, 0), (30, 60), (100, 60)] {
        map.update(&mut s, &Facts { percent, ..facts(ticks, Some(0), &[], &[]) });
    }
    assert_eq!(marks(&map, &s), [None, None]);
}

#[test]
fn puzzles_blood_and_entrance_are_marked_from_what_the_game_says() {
    let mut s = scanner(&[("Higher Blaze", &[[0, 0]], false), ("Quiz", &[[1, 0]], false), ("Blood", &[[2, 0]], true), ("Entrance", &[[3, 0]], true), ("Fairy", &[[4, 0]], true)]);
    let mut map = Map::default();
    map.update(&mut s, &facts(0, None, &[], &[]));
    assert_eq!(marks(&map, &s), [None; 5]);
    let puzzle = |name: &str, mark| Puzzle { name: name.into(), mark, by: String::new() };
    let puzzles = [puzzle("Higher Or Lower", '✔'), puzzle("Quiz", '✖')];
    map.update(&mut s, &Facts { puzzles: &puzzles, blood_done: true, ..facts(4, None, &[], &[]) });
    // Blaze has a secret still to get; blood has none.
    assert_eq!(marks(&map, &s), [WHITE, Some(Mark::Failed), GREEN, None, None]);
    assert!(s.rooms[0].visited);
    // The blood room has the cross's red, so count only its thin strokes.
    assert_eq!(painted(&view(&mut map, &s), CROSS).iter().filter(|r| r[3] == 1.0).count(), 12);
    // A puzzle finishing explains a rise: your room is not marked for it.
    let mut s = scanner(&[("Old Trap", &[[0, 0]], true), ("Quiz", &[[1, 0]], false)]);
    let mut map = Map::default();
    let done = [puzzle("Quiz", '✔')];
    map.update(&mut s, &facts(0, Some(0), &[], &[]));
    for (at, percent) in [(30, 15), (30 + SETTLE, 15)] {
        map.update(&mut s, &Facts { puzzles: &done, percent, ..facts(at, Some(0), &[], &[]) });
    }
    assert_eq!(marks(&map, &s), [None, GREEN]);
}

#[test]
fn only_explored_rooms_show_and_doors_hint_the_rest() {
    let mut s = scanner(&[("Quiz", &[[0, 0]], true), ("Altar", &[[1, 0], [2, 0]], false), ("Blood", &[[4, 4]], false)]);
    let mut map = Map::default();
    let v = view(&mut map, &s);
    // Without a door, the unexplored rooms are not there at all.
    assert_eq!(painted(&v, PUZZLE), [cell(0, 0)]);
    assert!(painted(&v, UNKNOWN).is_empty() && painted(&v, QUESTION).is_empty());
    s.doors.push(Door { cells: [[0, 0], [1, 0]], kind: DoorKind::Normal });
    let v = view(&mut map, &s);
    // A grey square with a "?", and a grey door to it: not the room's shape.
    assert_eq!(painted(&v, UNKNOWN), [cell(1, 0), [PAD + CELL, PAD + 4.0, GAP, DOOR]]);
    assert_eq!(painted(&v, QUESTION).len(), 5);
    assert!(painted(&v, NORMAL).is_empty());
}

#[test]
fn doors_into_special_rooms_take_their_colour() {
    let mut s = scanner(&[
        (normal(0), &[[0, 0]], true),
        (normal(1), &[[1, 0]], true),
        ("Quiz", &[[2, 0]], true),
        ("Fairy", &[[3, 0]], true),
        ("Blood", &[[4, 0]], true),
        ("Old Trap", &[[0, 1]], true),
        ("Dragon", &[[1, 1]], true),
        ("Entrance", &[[2, 1]], true),
        (normal(2), &[[3, 1]], true),
    ]);
    let cases = [
        ([0, 0], [1, 0], NORMAL),
        ([1, 0], [2, 0], PUZZLE),
        ([2, 0], [3, 0], PUZZLE),
        ([3, 0], [4, 0], BLOOD),
        ([0, 0], [0, 1], TRAP),
        ([1, 0], [1, 1], MINIBOSS),
        ([2, 1], [3, 1], ENTRANCE),
    ];
    for (a, b, want) in cases {
        s.doors = vec![Door { cells: [a, b], kind: DoorKind::Normal }];
        assert_eq!(stubs(&view(&mut Map::default(), &s)), [want], "{a:?} {b:?}");
    }
    let mut s = scanner(&[(normal(0), &[[0, 0]], true), ("Fairy", &[[1, 0]], true)]);
    s.doors = vec![Door { cells: [[0, 0], [1, 0]], kind: DoorKind::Normal }];
    assert_eq!(stubs(&view(&mut Map::default(), &s)), [FAIRY]);
}

#[test]
fn rooms_merge_into_their_shape_with_one_mark() {
    let s = scanner(&[(normal(0), &[[0, 0], [1, 0], [2, 0]], true), ("Quiz", &[[0, 1], [1, 1], [0, 2], [1, 2]], true)]);
    let v = view(&mut Map::default(), &s);
    assert_eq!(painted(&v, NORMAL), [[PAD, PAD, 3.0 * PITCH - GAP, CELL]]);
    assert_eq!(painted(&v, PUZZLE), [[PAD, PAD + PITCH, 2.0 * PITCH - GAP, 2.0 * PITCH - GAP]]);
    let mut s = scanner(&[(shaped("L"), &[[0, 0], [0, 1], [1, 1]], true)]);
    let mut map = Map::default();
    // Its mobs were seen, so the rise is safe to take as yours.
    map.update(&mut s, &facts(0, Some(0), &[], &[star(1, 0)]));
    rise(&mut map, &mut s, 4, Some(0), &[], &[]);
    // All of this L is not seen from one spot.
    for (ticks, at) in [(100, [-185.0, 70.0, -153.0]), (104, [-153.0, 70.0, -153.0])] {
        map.update(&mut s, &Facts { percent: 15, at, ..facts(ticks, Some(0), &[], &[]) });
    }
    let v = view(&mut map, &s);
    assert_eq!(painted(&v, NORMAL), [[PAD, PAD + PITCH, PITCH + CELL, CELL], [PAD, PAD, CELL, PITCH + CELL]]);
    let check = painted(&v, DONE);
    assert!(check.len() == 7 && check.iter().all(|r| r[0] < PAD + CELL && r[1] < PAD + CELL));
}

#[test]
fn small_floors_sit_in_the_middle() {
    let s = scanner(&[(normal(0), &[[0, 0]], true)]);
    let v = Map::default().view(&s, "F1", PLAYER, 0.0, None, &[]);
    assert_eq!(painted(&v, NORMAL)[0][..2], [PAD + PITCH, PAD + PITCH / 2.0]);
    // A room outside the expected size widens it.
    let s = scanner(&[(normal(0), &[[5, 0]], true)]);
    let v = Map::default().view(&s, "F1", PLAYER, 0.0, None, &[]);
    assert_eq!(painted(&v, NORMAL)[0][0], PAD + 5.0 * PITCH);
}

#[test]
fn rectangles_are_rebuilt_only_on_a_change() {
    let mut s = scanner(&[(normal(0), &[[0, 0]], true), ("Quiz", &[[1, 0]], false)]);
    let mut map = Map::default();
    let first = view(&mut map, &s).base;
    assert!(Arc::ptr_eq(&first, &map.view(&s, "F7", [-150.0, 70.0, -185.0], 90.0, None, &[]).base));
    s.rooms[1].visited = true;
    assert!(!Arc::ptr_eq(&first, &view(&mut map, &s).base));
}

fn mate(x: f64, z: f64, color: u32, initial: &str) -> Mate {
    Mate { at: Some([x, 70.0, z]), color, initial: initial.into(), ..Default::default() }
}

/// Keeps what is drawn, in order: rectangles and texts.
#[derive(Default)]
struct Drawn(Vec<(Option<String>, [f32; 4], u32)>);

impl mod_api::DrawContext for Drawn {
    fn size(&self) -> [f32; 2] {
        [427.0, 240.0]
    }
    fn fill(&mut self, rect: [f32; 4], color: u32) {
        self.0.push((None, rect, color));
    }
    fn quad(&mut self, _: [[f32; 2]; 4], _: u32) {}
    fn text(&mut self, _: &str, _: [f32; 2], _: u32, _: bool) {}
    fn text_scaled(&mut self, text: &str, [x, y]: [f32; 2], scale: f32, color: u32, _: bool) {
        self.0.push((Some(text.into()), [x, y, 0.0, scale], color));
    }
    fn text_width(&self, text: &str) -> f32 {
        6.0 * text.len() as f32
    }
    fn with_scissor(&mut self, _: [f32; 4], body: &mut dyn FnMut(&mut dyn mod_api::DrawContext)) -> Result<(), mod_api::GuiClipRefusal> {
        body(self);
        Ok(())
    }
}

fn drawn(view: &View) -> Vec<(Option<String>, [f32; 4], u32)> {
    let mut draw = Drawn::default();
    paint(view, &mut draw, [0.0, 0.0], 1.0);
    draw.0
}

#[test]
fn teammates_are_dots() {
    let s = scanner(&[(normal(0), &[[0, 0]], true)]);
    let mates = [mate(-153.0, -185.0, 0xFF123456, "S"), Mate { color: 0xFF654321, initial: "T".into(), ..Default::default() }];
    let mut map = Map::default();
    let v = map.view(&s, "F7", PLAYER, 0.0, None, &mates);
    // In the middle of the second cell; one never seen has none.
    assert_eq!(v.dots.len(), 1);
    assert_eq!((v.dots[0].at, v.dots[0].color), ([PAD + PITCH + CELL / 2.0, PAD + CELL / 2.0], 0xFF123456));
    assert!(v.dots[0].letter.is_none());
    map.names = true;
    assert_eq!(map.view(&s, "F7", PLAYER, 0.0, None, &mates).dots[0].letter.as_deref(), Some("S"));
}

#[test]
fn counts_lie_under_teammates_and_letters_stay_on_the_map() {
    let s = scanner(&[(normal(0), &[[0, 0]], true)]);
    let mut map = Map { names: true, ..Default::default() };
    map.known = vec![Known { found: Some((0, 4)), ..Default::default() }];
    let mates = [mate(-185.0, -200.0, 0xFF123456, "S"), mate(-185.0, -90.0, 0xFF654321, "T")];
    let out = drawn(&map.view(&s, "F7", PLAYER, 0.0, None, &mates));
    let at = |what: &str| out.iter().position(|d| d.0.as_deref() == Some(what)).unwrap();
    let dot = |color| out.iter().position(|d| d.0.is_none() && d.2 == color).unwrap();
    assert!(at("0/4") < dot(0xFF123456) && dot(0xFF654321) < at("S"));
    // The top row's letter goes below its dot, the other stays above.
    assert!(out[at("S")].1[1] > out[dot(0xFF123456)].1[1]);
    assert!(out[at("T")].1[1] < out[dot(0xFF654321)].1[1]);
}

#[test]
fn counts_are_as_large_as_their_square_allows() {
    let s = scanner(&[(normal(0), &[[0, 0]], true)]);
    for (found, size) in [((0, 4), 0.7), ((10, 10), 14.0 / 30.0)] {
        let mut map = Map { known: vec![Known { found: Some(found), ..Default::default() }], ..Default::default() };
        let v = view(&mut map, &s);
        let text = drawn(&v).into_iter().find(|d| d.0.is_some()).unwrap().1;
        assert_eq!(text[3], size);
        // Its middle is the label's point.
        assert_eq!(text[1] + 4.0 * size, v.base.1[0].0[1]);
    }
}

#[test]
fn a_dot_follows_its_teammate_every_frame() {
    let s = scanner(&[(normal(0), &[[0, 0]], true)]);
    let body = EntityRef::new(mod_api::WorldEpoch::new(1), 7);
    let mates = [Mate { body: Some(body), ..mate(-185.0, -185.0, 1, "S") }, mate(-185.0, -185.0, 2, "T")];
    let mut v = Map::default().view(&s, "F7", PLAYER, 0.0, None, &mates);
    v.follow(|e| (e == body).then_some([-153.0, 70.0, -185.0]));
    assert_eq!(v.dots.iter().map(|d| d.at).collect::<Vec<_>>(), [[24.0, 9.0], [9.0, 9.0]]);
}

fn member(name: &str) -> Teammate {
    Teammate { name: name.into(), class: "Mage".into(), level: "1".into(), dead: false }
}

#[test]
fn a_teammate_out_of_view_leaves_a_faded_dot() {
    let s = scanner(&[(normal(0), &[[0, 0]], true)]);
    let mut team = [member("Steve")];
    let mut map = Map { names: true, ..Default::default() };
    let body = EntityRef::new(mod_api::WorldEpoch::new(1), 7);
    let there = [-153.0, 70.0, -185.0];
    let seen = map.lineup(&team, "Me", 0, |_| Some((body, there)));
    assert_eq!((seen[0].at, seen[0].ghost), (Some(there), None));
    let gone = map.lineup(&team, "Me", REMEMBER, |_| None);
    // Not "in view" for the clear rules.
    assert_eq!((gone[0].at, gone[0].ghost), (None, Some(there)));
    let v = map.view(&s, "F7", PLAYER, 0.0, None, &gone);
    assert!(v.dots[0].ghost && v.dots[0].letter.is_none() && v.dots[0].follow.is_none());
    assert!(drawn(&v).iter().any(|d| d.2 >> 24 == 0x99 && d.1[2] == 2.0));
    // Too long ago.
    assert_eq!(map.lineup(&team, "Me", REMEMBER + 4, |_| None)[0].ghost, None);
    // Dead.
    map.lineup(&team, "Me", 400, |_| Some((body, there)));
    team[0].dead = true;
    assert!(map.lineup(&team, "Me", 404, |_| None).is_empty());
    team[0].dead = false;
    assert_eq!(map.lineup(&team, "Me", 408, |_| None)[0].ghost, None);
    // A new run.
    map.lineup(&team, "Me", 412, |_| Some((body, there)));
    map.reset();
    assert_eq!(map.lineup(&team, "Me", 416, |_| None)[0].ghost, None);
}

#[test]
fn teammates_with_one_first_letter_get_two() {
    let team = [member("Steve"), member("sam"), member("Alex"), member("Me"), member("Mo")];
    let mates = Map::default().lineup(&team, "Me", 0, |_| None);
    assert_eq!(mates.iter().map(|m| m.initial.as_str()).collect::<Vec<_>>(), ["St", "sa", "A", "M"]);
}

#[test]
fn every_arrow_points_where_you_look_and_stays_small() {
    for (style, _) in Arrow::ALL {
        for yaw in [0.0f32, 30.0, 135.0, 250.0] {
            let mut quads = Vec::new();
            arrow::shapes(style, [50.0, 40.0], yaw, &mut quads);
            let (sin, cos) = yaw.to_radians().sin_cos();
            // How far the shapes reach ahead, behind and to the sides.
            let (mut ahead, mut behind, mut side) = (0.0f32, 0.0f32, 0.0f32);
            for [x, y] in quads.iter().flat_map(|q| q.0) {
                let [dx, dy] = [x - 50.0, y - 40.0];
                let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
                (ahead, behind, side) = (ahead.max(v), behind.max(-v), side.max(u.abs()));
            }
            assert!(ahead > behind + 0.5, "{style:?} {yaw}: {ahead} {behind}");
            // Under half a room square each way from the middle.
            assert!(ahead < 5.0 && behind < 4.0 && side < 4.0, "{style:?}: {ahead} {behind} {side}");
        }
    }
}

#[test]
fn the_arrow_follows_every_frame() {
    let s = scanner(&[(normal(0), &[[0, 0]], true)]);
    let mut map = Map::default();
    map.arrow = Arrow::Chevron;
    let mut v = view(&mut map, &s);
    assert_eq!(v.arrow, Some((Arrow::Chevron, [9.0, 9.0], 0.0)));
    v.turn([-153.0, 70.0, -185.0], 31.5);
    assert_eq!(v.arrow, Some((Arrow::Chevron, [24.0, 9.0], 31.5)));
}

#[test]
fn settings_save_and_load() {
    let mut a = Map::default();
    a.secrets = false;
    a.names = true;
    a.arrow = a.arrow.next();
    let mut b = Map::default();
    b.load(&a.serialize());
    assert!(!b.secrets && b.names && b.arrow == Arrow::Chevron);
    b.reset();
    assert!(!b.secrets && b.names && b.arrow == Arrow::Chevron);
    let mut old = Map::default();
    old.load("map true 0.8 0.14 1\n");
    assert!(old.secrets && !old.names && old.arrow == Arrow::White);
}

fn shaped(shape: &str) -> &'static str {
    ROOMS.iter().find(|r| r.kind == "NORMAL" && r.shape == shape && r.secrets > 1).unwrap().name
}

/// A long room over cells 0 to 2, and a small one far from it.
fn long() -> (Scanner, Map) {
    let s = scanner(&[(shaped("1x3"), &[[0, 0], [1, 0], [2, 0]], true), (normal(0), &[[4, 0]], true)]);
    (s, Map::default())
}

/// Through all three cells of the long room.
const WALK: [[f64; 3]; 3] = [[-185.0, 70.0, -185.0], [-153.0, 70.0, -185.0], [-121.0, 70.0, -185.0]];

#[test]
fn a_big_room_is_not_yours_until_all_of_it_was_seen() {
    // A teammate clears theirs while the far end of yours is unseen.
    let (mut s, mut map) = long();
    rise(&mut map, &mut s, 0, Some(0), &[Some(1)], &[]);
    assert_eq!(marks(&map, &s), [None, WHITE]);
    // With them out of sight nobody gets it, and a later rise still does not.
    let (mut s, mut map) = long();
    rise(&mut map, &mut s, 0, Some(0), &[None], &[]);
    rise(&mut map, &mut s, 100, None, &[None], &[]);
    assert_eq!(marks(&map, &s), [None, None]);
    // From the middle, mobs at both far ends can still be out of reach.
    for ticks in [200, 200 + ARRIVED] {
        map.update(&mut s, &Facts { percent: 20, at: WALK[1], ..facts(ticks, Some(0), &[], &[]) });
    }
    assert_eq!(marks(&map, &s), [None, None]);
    // Walking through all of it settles it.
    for (i, at) in WALK.into_iter().enumerate() {
        map.update(&mut s, &Facts { percent: 20, at, ..facts(300 + 20 * i as u32, Some(0), &[], &[]) });
    }
    assert_eq!(marks(&map, &s), [WHITE, None]);
    // Only the near mobs were seen and killed: the far end may hold more.
    let (mut s, mut map) = long();
    map.update(&mut s, &facts(0, Some(0), &[None], &[star(1, 0)]));
    rise(&mut map, &mut s, 4, Some(0), &[None], &[]);
    assert_eq!(marks(&map, &s), [None, None]);
    assert_eq!(map.message, None);
    // Walking through the rest shows there were none.
    for (i, at) in WALK.into_iter().enumerate() {
        map.update(&mut s, &Facts { percent: 15, at, ..facts(100 + 20 * i as u32, Some(0), &[None], &[]) });
    }
    assert_eq!(marks(&map, &s), [WHITE, None]);
    assert_eq!(map.message, Some("Room Cleared!"));
}

#[test]
fn a_room_cleared_before_you_came_gets_its_check() {
    let stay = |name: &str, cells: &[[i32; 2]], walk: &[[f64; 3]], until, starred: &[Star]| {
        let mut s = scanner(&[(name, cells, true)]);
        let mut map = Map::default();
        for &at in walk {
            map.update(&mut s, &Facts { at, ..facts(0, Some(0), &[], starred) });
        }
        map.update(&mut s, &Facts { at: walk[0], ..facts(until, Some(0), &[], &[]) });
        marks(&map, &s)[0]
    };
    let rare = ROOMS.iter().find(|r| r.kind == "RARE" && r.shape == "1x1" && r.secrets > 0).unwrap().name;
    for name in [normal(0), rare] {
        assert_eq!(stay(name, &[[0, 0]], &[PLAYER], BEFORE, &[]), WHITE, "{name}");
    }
    assert_eq!(stay(normal(0), &[[0, 0]], &[PLAYER], BEFORE - 1, &[]), None);
    // A star was there.
    assert_eq!(stay(normal(0), &[[0, 0]], &[PLAYER], BEFORE, &[star(1, 0)]), None);
    let champion = ROOMS.iter().find(|r| r.kind == "CHAMPION" && r.shape == "1x1").unwrap().name;
    for name in [champion, "Old Trap", "Fairy", "Blood", "Quiz"] {
        assert_eq!(stay(name, &[[0, 0]], &[PLAYER], BEFORE, &[]), None, "{name}");
    }
    let cells = [[0, 0], [1, 0], [2, 0]];
    assert_eq!(stay(shaped("1x3"), &cells, &WALK[..2], BEFORE, &[]), None);
    assert_eq!(stay(shaped("1x3"), &cells, &WALK, BEFORE, &[]), WHITE);
    // Part of it has not been read yet.
    assert_eq!(stay(shaped("1x3"), &cells[..2], &WALK, BEFORE, &[]), None);
}

#[test]
fn switching_the_map_back_on_is_no_rise() {
    let mut s = scanner(&[(normal(0), &[[0, 0]], false), (normal(1), &[[1, 0]], false)]);
    let mut map = Map::default();
    map.update(&mut s, &facts(0, None, &[], &[]));
    map.pause();
    for at in [900, 900 + SETTLE] {
        map.update(&mut s, &Facts { percent: 60, ..facts(at, None, &[Some(1)], &[]) });
    }
    assert_eq!(marks(&map, &s), [None, None]);
}

#[test]
fn only_news_about_your_own_room_is_said() {
    let mut s = scanner(&[(normal(0), &[[0, 0]], true)]);
    let max = u64::from(s.rooms[0].def.secrets);
    let mut map = Map::default();
    let stars = [star(1, 0)];
    let at = |ticks, found| Facts { secrets: Some((found, max)), ..facts(ticks, Some(0), &[], &stars) };
    map.update(&mut s, &at(0, 0));
    rise(&mut map, &mut s, 1, Some(0), &[], &[]);
    assert_eq!(map.message.take(), Some("Room Cleared!"));
    map.update(&mut s, &at(200, 0));
    assert_eq!(map.message, None);
    map.update(&mut s, &at(201, max));
    assert_eq!(map.message.take(), Some("Room Complete!"));
    // Walking back in says nothing.
    map.update(&mut s, &facts(300, None, &[], &[]));
    map.update(&mut s, &at(301, max));
    map.update(&mut s, &at(400, max));
    assert_eq!(map.message, None);
}

/// Two normal rooms side by side.
fn pair() -> (Scanner, Map) {
    (scanner(&[(normal(0), &[[0, 0]], true), (normal(1), &[[1, 0]], true)]), Map::default())
}

/// Far from where `star` puts its mobs.
const AWAY: [f64; 3] = [-57.0, 70.0, -185.0];

fn done_puzzle(name: &str) -> Puzzle {
    Puzzle { name: name.into(), mark: '✔', by: String::new() }
}

#[test]
fn leaping_away_from_living_mobs_marks_nothing() {
    let (mut s, mut map) = pair();
    map.update(&mut s, &facts(0, Some(0), &[], &[star(1, 0)]));
    map.update(&mut s, &facts(40, Some(0), &[], &[star(1, 0)]));
    let away = |ticks, percent| Facts { percent, at: AWAY, ..facts(ticks, None, &[], &[]) };
    for (ticks, percent) in [(44, 10), (80, 15), (80 + SETTLE, 15)] {
        map.update(&mut s, &away(ticks, percent));
    }
    assert_eq!(marks(&map, &s), [None, None]);
}

#[test]
fn running_past_mobs_marks_nothing() {
    let (mut s, mut map) = long();
    let far = [star(1, 0)];
    map.update(&mut s, &Facts { at: WALK[0], ..facts(0, Some(0), &[], &far) });
    for (ticks, at) in [(20, WALK[1]), (40, WALK[2])] {
        map.update(&mut s, &Facts { at, ..facts(ticks, Some(0), &[], &[]) });
    }
    for (ticks, percent) in [(44, 10), (80, 15), (80 + SETTLE, 15), (400, 15)] {
        map.update(&mut s, &Facts { percent, at: [-57.0, 70.0, -185.0], ..facts(ticks, None, &[], &[]) });
    }
    assert_eq!(marks(&map, &s), [None, None]);
}

#[test]
fn a_mob_that_followed_you_counts_for_its_own_room() {
    let (mut s, mut map) = pair();
    map.update(&mut s, &facts(0, Some(0), &[], &[star(1, 0)]));
    map.update(&mut s, &facts(4, Some(1), &[], &[star(1, 1)]));
    assert!(map.left(0) && !map.left(1));
}

#[test]
fn a_star_far_off_is_forgotten_after_a_minute() {
    let (mut s, mut map) = pair();
    map.update(&mut s, &facts(0, Some(0), &[], &[star(1, 0)]));
    map.update(&mut s, &Facts { at: AWAY, ..facts(FORGET, None, &[], &[]) });
    assert!(map.left(0));
    map.update(&mut s, &Facts { at: AWAY, ..facts(FORGET + 4, None, &[], &[]) });
    assert!(!map.left(0) && map.known[0].emptied.is_none());
}

#[test]
fn two_rises_close_together_both_count() {
    let (mut s, mut map) = pair();
    let mates = [Some(1)];
    map.update(&mut s, &facts(0, Some(0), &mates, &[star(1, 0)]));
    map.update(&mut s, &facts(20, Some(0), &mates, &[star(1, 0)]));
    // The teammate's room, then yours a second later.
    map.update(&mut s, &Facts { percent: 15, ..facts(24, Some(0), &mates, &[star(1, 0)]) });
    map.update(&mut s, &Facts { percent: 15, ..facts(40, Some(0), &mates, &[star(1, 0)]) });
    for ticks in [44, 64, 84] {
        map.update(&mut s, &Facts { percent: 20, ..facts(ticks, Some(0), &mates, &[]) });
    }
    assert_eq!(marks(&map, &s), [WHITE, WHITE]);
}

#[test]
fn your_room_and_a_puzzle_in_one_rise_of_two() {
    let mut s = scanner(&[(normal(0), &[[0, 0]], true), ("Quiz", &[[1, 0]], false)]);
    let mut map = Map::default();
    let puzzles = [done_puzzle("Quiz")];
    map.update(&mut s, &facts(0, Some(0), &[], &[star(1, 0)]));
    map.update(&mut s, &facts(20, Some(0), &[], &[star(1, 0)]));
    // 4 of 20 rooms make 20%: 10% more is two rooms.
    for ticks in [24, 24 + SETTLE] {
        map.update(&mut s, &Facts { puzzles: &puzzles, percent: 20, completed: 4, ..facts(ticks, Some(0), &[], &[]) });
    }
    assert_eq!(marks(&map, &s)[0], WHITE);
}

#[test]
fn your_room_and_a_puzzle_a_second_apart() {
    let mut s = scanner(&[(normal(0), &[[0, 0]], true), ("Quiz", &[[1, 0]], false)]);
    let mut map = Map::default();
    let puzzles = [done_puzzle("Quiz")];
    map.update(&mut s, &facts(0, Some(0), &[], &[star(1, 0)]));
    map.update(&mut s, &facts(20, Some(0), &[], &[star(1, 0)]));
    map.update(&mut s, &Facts { percent: 15, ..facts(24, Some(0), &[], &[]) });
    for ticks in [44, 64, 84] {
        map.update(&mut s, &Facts { puzzles: &puzzles, percent: 20, ..facts(ticks, Some(0), &[], &[]) });
    }
    assert_eq!(marks(&map, &s)[0], WHITE);
    assert!(map.explained.is_empty());
}

#[test]
fn a_trap_waits_when_a_teammate_could_have_done_it() {
    let trap = || scanner(&[("Old Trap", &[[0, 0]], true), (normal(1), &[[1, 0]], true)]);
    let (mut s, mut map) = (trap(), Map::default());
    rise(&mut map, &mut s, 0, Some(0), &[Some(1)], &[]);
    assert_eq!(marks(&map, &s), [None, None]);
    let (mut s, mut map) = (trap(), Map::default());
    rise(&mut map, &mut s, 0, Some(0), &[], &[]);
    assert_eq!(marks(&map, &s), [WHITE, None]);
    // With all its secrets found it is yours, whoever else is where.
    let (mut s, mut map) = (trap(), Map::default());
    let max = u64::from(s.rooms[0].def.secrets);
    let read = |ticks, percent| Facts { percent, secrets: Some((max, max)), ..facts(ticks, Some(0), &[None], &[]) };
    for (ticks, percent) in [(0, 10), (ARRIVED, 10), (44, 15), (44 + SETTLE, 15)] {
        map.update(&mut s, &read(ticks, percent));
    }
    assert_eq!(marks(&map, &s), [GREEN, None]);
}

#[test]
fn a_room_a_teammate_finished_is_marked_when_you_come_back() {
    let (mut s, mut map) = pair();
    map.update(&mut s, &facts(0, Some(0), &[None], &[star(1, 0)]));
    map.update(&mut s, &Facts { at: AWAY, ..facts(100, None, &[None], &[]) });
    for ticks in [600, 600 + BEFORE] {
        map.update(&mut s, &facts(ticks, Some(0), &[None], &[]));
    }
    assert_eq!(marks(&map, &s), [WHITE, None]);
    // Old news.
    assert_eq!(map.message, None);
}

#[test]
fn one_rise_with_two_rooms_it_could_be_marks_none() {
    let (mut s, mut map) = pair();
    let mates = [Some(1)];
    map.update(&mut s, &facts(0, Some(0), &mates, &[star(1, 0)]));
    // Far from the mob when it goes, so you did not see it die.
    map.update(&mut s, &Facts { at: AWAY, ..facts(20, Some(0), &mates, &[]) });
    map.update(&mut s, &Facts { at: AWAY, ..facts(FORGET + 100, Some(0), &mates, &[]) });
    for ticks in [FORGET + 104, FORGET + 104 + SETTLE] {
        map.update(&mut s, &Facts { percent: 15, at: AWAY, ..facts(ticks, Some(0), &mates, &[]) });
    }
    assert_eq!(marks(&map, &s), [None, None]);
}

#[test]
fn a_teammate_is_remembered_in_the_room_they_just_left() {
    let (mut s, mut map) = pair();
    map.update(&mut s, &facts(0, None, &[Some(0)], &[]));
    map.update(&mut s, &facts(4, None, &[Some(1)], &[]));
    for ticks in [8, 8 + SETTLE] {
        map.update(&mut s, &Facts { percent: 15, ..facts(ticks, None, &[Some(1)], &[]) });
    }
    assert_eq!(marks(&map, &s), [None, None]);
}

#[test]
fn a_room_barely_entered_is_not_yours_yet() {
    let (mut s, mut map) = pair();
    map.update(&mut s, &facts(0, Some(0), &[], &[star(1, 0)]));
    map.update(&mut s, &facts(20, Some(0), &[], &[star(1, 0)]));
    map.update(&mut s, &facts(24, Some(0), &[], &[]));
    for (ticks, percent) in [(28, 15), (28 + SETTLE, 15)] {
        map.update(&mut s, &Facts { percent, ..facts(ticks, Some(1), &[], &[]) });
    }
    assert_eq!(marks(&map, &s), [WHITE, None]);
}

#[test]
fn a_count_in_a_room_the_list_has_wrong_is_taken_later() {
    let mut s = scanner(&[(normal(0), &[[0, 0]], true)]);
    let max = u64::from(s.rooms[0].def.secrets) + 1;
    let mut map = Map::default();
    for ticks in [0, ARRIVED, BEFORE - 4] {
        map.update(&mut s, &Facts { secrets: Some((max, max)), ..facts(ticks, Some(0), &[], &[]) });
    }
    assert_eq!(map.known[0].found, None);
    map.update(&mut s, &Facts { secrets: Some((1, max)), ..facts(BEFORE, Some(0), &[], &[]) });
    assert_eq!(map.known[0].found, Some((1, max)));
    map.update(&mut s, &facts(200, None, &[], &[]));
    assert_eq!(view(&mut map, &s).base.1[0].1, format!("1/{max}"));
}

#[test]
fn the_title_says_what_is_known_of_the_secrets() {
    let stand = |name: &str| {
        let mut s = scanner(&[(name, &[[0, 0]], true)]);
        // Stood in before its facing is known.
        s.test_stand([0, 0]);
        s
    };
    let (s, name) = (stand(normal(0)), normal(0));
    let max = u64::from(s.rooms[0].def.secrets);
    let mut map = Map { known: vec![Known::default()], ..Default::default() };
    assert_eq!(map.title(&s, None), (format!("{name} ?/{max}"), super::WHITE));
    // Another room's count, still on the bar.
    assert_eq!(map.title(&s, Some((1, max + 1))).0, format!("{name} ?/{max}"));
    assert_eq!(map.title(&s, Some((1, max))), (format!("{name} 1/{max}"), super::WHITE));
    map.known[0].found = Some((max, max));
    assert_eq!(map.title(&s, None), (format!("{name} {max}/{max}"), ALL_FOUND));
    assert_eq!(map.title(&stand(bare()), Some((1, 3))), (bare().to_string(), super::WHITE));
    assert_eq!(map.title(&scanner(&[]), None).0, "");
}

#[test]
fn the_entrance_has_no_check() {
    let s = scanner(&[("Entrance", &[[0, 0]], true)]);
    let v = view(&mut Map::default(), &s);
    assert!(painted(&v, FULL).is_empty() && painted(&v, DONE).is_empty());
}

#[test]
fn the_question_mark_is_black_without_an_edge() {
    let mut out = Vec::new();
    question([9.0, 9.0], &mut out);
    assert!(out.len() == 5 && out.iter().all(|f| f.1 == 0xFF0C_0C0C));
}

#[test]
fn a_count_stays_clear_of_a_cross() {
    let s = scanner(&[("Higher Blaze", &[[0, 0]], true)]);
    let known = Known { failed: true, found: Some((0, 1)), ..Default::default() };
    let v = view(&mut Map { known: vec![known], ..Default::default() }, &s);
    // The digits are 8 font pixels high at 0.7.
    let middle = v.base.1[0].0[1];
    let cross = painted(&v, CROSS);
    assert!(cross.len() == 12 && cross.iter().all(|r| r[1] + r[3] <= middle - 4.0 * 0.7), "{cross:?} {middle}");
    assert!(middle + 4.0 * 0.7 <= PAD + CELL);
}

#[test]
fn an_l_without_its_top_left_has_its_mark_on_the_left() {
    let s = scanner(&[(shaped("L"), &[[1, 0], [0, 1], [1, 1]], true)]);
    let known = Known { cleared: true, ..Default::default() };
    let v = view(&mut Map { known: vec![known], ..Default::default() }, &s);
    let check = painted(&v, DONE);
    assert!(check.len() == 7 && check.iter().all(|r| r[0] < PAD + CELL && r[1] > PAD + PITCH), "{check:?}");
}

#[test]
fn room_in_the_boss_fight_names_no_room() {
    let mut state = crate::State::default();
    state.scan = scanner(&[("Blood", &[[0, 0]], true)]);
    state.scan.test_stand([0, 0]);
    let said = |state: &crate::State| {
        state.describe_room().iter().map(|line| crate::text::raw(line)).collect::<Vec<_>>().join(" ")
    };
    assert!(said(&state).contains("Blood"));
    state.dungeon.in_boss = true;
    assert!(said(&state).ends_with("In the boss fight: no room here") && !said(&state).contains("Blood"));
}

/// A mob at the far end of the long room, 38 blocks from the player.
fn far_end(id: u32) -> Star {
    Star { id, room: 0, at: [-115.0, 70.0, -185.0] }
}

#[test]
fn a_last_mob_shot_from_afar_clears_the_room_after_a_look() {
    let (mut s, mut map) = long();
    let from = [-153.0, 70.0, -185.0];
    let at = |ticks, percent, at, starred| Facts { percent, at, ..facts(ticks, Some(0), &[None], starred) };
    let stars = [far_end(1)];
    map.update(&mut s, &at(0, 10, WALK[0], &[]));
    map.update(&mut s, &at(20, 10, from, &stars));
    map.update(&mut s, &at(40, 10, from, &stars));
    // It dies at the edge of sight.
    for (ticks, percent) in [(44, 10), (60, 15), (60 + SETTLE, 15), (200, 15)] {
        map.update(&mut s, &at(ticks, percent, from, &[]));
    }
    assert_eq!((marks(&map, &s)[0], map.message), (None, None));
    // Near where it stood, it would load within a second.
    map.update(&mut s, &at(220, 15, WALK[2], &[]));
    map.update(&mut s, &at(220 + INSIDE - 4, 15, WALK[2], &[]));
    assert_eq!(marks(&map, &s)[0], None);
    map.update(&mut s, &at(220 + INSIDE, 15, WALK[2], &[]));
    assert_eq!((marks(&map, &s)[0], map.message.take()), (WHITE, Some("Room Cleared!")));
    // The same, but it lives after all: somebody else's rise.
    let (mut s, mut map) = long();
    map.update(&mut s, &at(0, 10, WALK[0], &[]));
    map.update(&mut s, &at(40, 10, from, &stars));
    for (ticks, percent) in [(44, 10), (60, 15), (60 + SETTLE, 15)] {
        map.update(&mut s, &at(ticks, percent, from, &[]));
    }
    map.update(&mut s, &at(220, 15, WALK[2], &[]));
    map.update(&mut s, &at(224, 15, WALK[2], &stars));
    // Killed much later, with no rise of its own yet.
    for ticks in [228, 300] {
        map.update(&mut s, &at(ticks, 15, WALK[2], &[]));
    }
    assert_eq!(marks(&map, &s)[0], None);
}

#[test]
fn leaping_back_to_living_mobs_marks_nothing() {
    let (mut s, mut map) = pair();
    let stars = [star(1, 0)];
    let away = |ticks, percent| Facts { percent, at: AWAY, ..facts(ticks, None, &[None], &[]) };
    map.update(&mut s, &facts(0, Some(0), &[None], &stars));
    map.update(&mut s, &facts(20, Some(0), &[None], &stars));
    map.update(&mut s, &away(24, 10));
    map.update(&mut s, &away(40, 15));
    // Back: the tags take half a second.
    for ticks in [50, 54, 60] {
        map.update(&mut s, &Facts { percent: 15, ..facts(ticks, Some(0), &[None], &[]) });
    }
    for ticks in [64, 80, 100, 200] {
        map.update(&mut s, &Facts { percent: 15, ..facts(ticks, Some(0), &[None], &stars) });
    }
    assert_eq!((marks(&map, &s), map.message), (vec![None, None], None));
}

#[test]
fn a_rise_from_elsewhere_does_not_clear_a_half_seen_room() {
    // Alone: the near mob dies, and nothing rises for it.
    let (mut s, mut map) = long();
    map.update(&mut s, &facts(0, Some(0), &[], &[star(1, 0)]));
    map.update(&mut s, &facts(20, Some(0), &[], &[]));
    rise(&mut map, &mut s, 200, Some(0), &[], &[]);
    assert_eq!((marks(&map, &s)[0], map.message), (None, None));
    // A mob at the far end still lives.
    for (i, at) in WALK.into_iter().enumerate() {
        let stars = [far_end(2)];
        let seen = if i > 0 { &stars[..] } else { &[] };
        map.update(&mut s, &Facts { percent: 15, at, ..facts(300 + 20 * i as u32, Some(0), &[], seen) });
    }
    assert_eq!(marks(&map, &s)[0], None);
}

#[test]
fn mobs_left_at_the_far_end_are_not_taken_for_dead_later() {
    let (mut s, mut map) = long();
    let stars = [far_end(1)];
    for (i, at) in WALK.into_iter().enumerate() {
        map.update(&mut s, &Facts { at, ..facts(20 * i as u32, Some(0), &[], if i == 2 { &stars } else { &[] }) });
    }
    map.update(&mut s, &Facts { at: [-57.0, 70.0, -185.0], ..facts(100, None, &[], &[]) });
    // Back at the near end, long after it was forgotten.
    let later = 100 + FORGET;
    for ticks in [later, later + 20, later + 20 + BEFORE] {
        map.update(&mut s, &facts(ticks, Some(0), &[], &[]));
    }
    assert!(!map.left(0));
    assert_eq!(marks(&map, &s)[0], None);
    // The far end again: nothing there now.
    for ticks in [later + 100, later + 120] {
        map.update(&mut s, &Facts { at: WALK[2], ..facts(ticks, Some(0), &[], &[]) });
    }
    assert_eq!(marks(&map, &s)[0], WHITE);
}

#[test]
fn a_rise_that_may_be_a_room_out_of_sight_marks_nobody() {
    let rooms = [(normal(0), &[[0, 0]][..], true), (normal(1), &[[4, 4]], true)];
    // You saw mobs in the first room and went on; a teammate is in each. Or you
    // left just now, and an arrow of yours may still have hit.
    for (mates, left) in [(vec![Some(0), Some(1)], None), (vec![Some(1)], Some(0))] {
        let (mut s, mut map) = (scanner(&rooms), Map::default());
        for ticks in [0, 20] {
            map.update(&mut s, &facts(ticks, left, &mates, &[star(1, 0)]));
        }
        for (ticks, percent) in [(24, 10), (32, 15), (32 + SETTLE, 15)] {
            map.update(&mut s, &Facts { percent, at: AWAY, ..facts(ticks, None, &mates, &[]) });
        }
        assert_eq!(marks(&map, &s), [None, None]);
    }
}
