
#[cfg(test)]
mod preview {
    use super::*;
    use std::fmt::Write;

    struct Record([f32; 2], String);
    impl mod_api::DrawContext for Record {
        fn size(&self) -> [f32; 2] {
            self.0
        }
        fn fill(&mut self, [x, y, w, h]: [f32; 4], c: u32) {
            writeln!(self.1, "f\t{x}\t{y}\t{w}\t{h}\t{c}").unwrap();
        }
        fn quad(&mut self, p: [[f32; 2]; 4], c: u32) {
            let points: Vec<String> = p.iter().flatten().map(f32::to_string).collect();
            writeln!(self.1, "q\t{}\t{c}", points.join("\t")).unwrap();
        }
        fn text(&mut self, t: &str, at: [f32; 2], c: u32, s: bool) {
            self.text_scaled(t, at, 1.0, c, s);
        }
        fn text_scaled(&mut self, t: &str, [x, y]: [f32; 2], scale: f32, c: u32, sh: bool) {
            writeln!(self.1, "t\t{x}\t{y}\t{scale}\t{c}\t{t}\t{}", u8::from(sh)).unwrap();
        }
        fn text_width(&self, t: &str) -> f32 {
            t.chars().map(|c| match c { ' ' => 4.0, '!' | ',' | '.' | ':' | ';' | '|' | 'i' => 2.0, '\'' | '`' | 'l' => 3.0, 'I' | '[' | ']' | 't' => 4.0, '"' | '(' | ')' | '*' | '<' | '>' | 'f' | 'k' | '{' | '}' => 5.0, '@' | '~' => 7.0, _ => 6.0 }).sum()
        }
        fn with_scissor(&mut self, _: [f32; 4], body: &mut dyn FnMut(&mut dyn mod_api::DrawContext)) -> Result<(), mod_api::GuiClipRefusal> {
            body(self);
            Ok(())
        }
    }

    /// Every kind of door and mark at once.
    fn busy_map() -> map::View {
        use crate::data::ROOMS;
        use crate::scan::{Door, DoorKind, Scanner};
        let pick = |secrets: bool, n: usize| {
            ROOMS.iter().filter(|r| r.kind == "NORMAL" && r.shape == "1x1" && (r.secrets > 1) == secrets && (secrets || r.secrets == 0)).nth(n).unwrap().name
        };
        let shaped = |shape: &str| ROOMS.iter().find(|r| r.kind == "NORMAL" && r.shape == shape && r.secrets > 1).unwrap().name;
        let mut scan = Scanner::default();
        let rooms: Vec<(&str, Vec<[i32; 2]>, bool)> = vec![
            ("Entrance", vec![[0, 0]], true),
            (shaped("1x3"), vec![[1, 0], [2, 0], [3, 0]], true),
            (pick(true, 0), vec![[4, 0]], true),
            (pick(false, 0), vec![[5, 0]], true),
            ("Quiz", vec![[0, 1]], true),
            (shaped("2x2"), vec![[1, 1], [2, 1], [1, 2], [2, 2]], true),
            (shaped("L"), vec![[3, 1], [3, 2], [4, 2]], true),
            ("Fairy", vec![[4, 1]], true),
            ("Ice Fill", vec![[5, 1]], true),
            ("Old Trap", vec![[0, 2]], true),
            ("Dragon", vec![[5, 2]], true),
            (shaped("1x2"), vec![[0, 3], [0, 4]], true),
            (pick(true, 1), vec![[1, 3]], true),
            (pick(true, 2), vec![[2, 3]], false),
            ("Blood", vec![[3, 3]], true),
            (pick(true, 3), vec![[4, 3]], false),
        ];
        for (name, cells, seen) in &rooms {
            let def = ROOMS.iter().find(|r| r.name == *name).unwrap();
            for &c in cells {
                scan.test_add(c, def);
            }
            scan.rooms.last_mut().unwrap().visited = *seen;
        }
        use DoorKind::{Blood, Normal, Wither};
        for (a, b, kind) in [
            ([0, 0], [1, 0], Normal), ([3, 0], [4, 0], Normal), ([4, 0], [5, 0], Normal), ([0, 0], [0, 1], Normal),
            ([1, 0], [1, 1], Normal), ([3, 0], [3, 1], Normal), ([4, 0], [4, 1], Normal), ([5, 0], [5, 1], Normal),
            ([1, 2], [0, 2], Normal), ([5, 1], [5, 2], Normal), ([0, 2], [0, 3], Normal), ([1, 2], [1, 3], Wither),
            ([1, 3], [2, 3], Wither), ([3, 2], [3, 3], Blood), ([4, 2], [4, 3], Normal), ([2, 2], [2, 3], Normal),
        ] {
            let cells = if (a[1], a[0]) < (b[1], b[0]) { [a, b] } else { [b, a] };
            scan.doors.push(Door { cells, kind });
        }
        let mut marks = map::Map::default();
        
        let index = |scan: &Scanner, c: [i32; 2]| scan.at(c).unwrap();
        let puzzle = |name: &str, mark| crate::dungeon::Puzzle { name: name.into(), mark, by: String::new() };
        let puzzles = [puzzle("Quiz", '\u{2714}'), puzzle("Ice Fill", '\u{2716}')];
        let mut ticks = 0;
        let mut percent = 5;
        // Walk each room: see every cell, read its secrets, and see "Cleared" rise.
        for (cell, found) in [([1, 0], 1), ([4, 0], 1), ([5, 0], 0), ([3, 1], 99), ([5, 2], 0), ([0, 3], 99), ([1, 3], 0), ([1, 1], 1)] {
            let here = index(&scan, cell);
            let max = u64::from(scan.rooms[here].def.secrets);
            let secrets = (max > 0).then(|| (found.min(max), max));
            let clear = cell != [1, 3];
            let cells = scan.rooms[here].cells.clone();
            let mid = |c: [i32; 2]| [f64::from(crate::rooms::center(c[0])), 70.0, f64::from(crate::rooms::center(c[1]))];
            for (wait, up) in [(0, 0), (50, 0), (54, u64::from(clear) * 5), (100, 0), (150, 0)] {
                percent += up;
                for (n, &c) in cells.iter().enumerate() {
                    marks.update(&mut scan, &map::Facts { ticks: ticks + wait + n as u32, puzzles: &puzzles, blood_done: false, percent, here: Some(here), at: mid(c), secrets, mates: &[], starred: &[], completed: 0 });
                }
            }
            ticks += 300;
        }
        let mate = |x: f64, z: f64, class: &str, n: &str| map::Mate { at: Some([x, 70.0, z]), color: crate::leap::color(class), initial: n.into(), ..Default::default() };
        let mates = [mate(-57.0, -153.0, "Mage", "S"), mate(-185.0, -60.0, "Archer", "A"), mate(-96.0, -82.0, "Tank", "N"), mate(-89.0, -185.0, "Healer", "K")];
        let here = &scan.rooms[index(&scan, [1, 1])];
        let title = format!("{} 2/{}", here.def.name, here.def.secrets);
        let max = u64::from(here.def.secrets);
        let mut view = marks.view(&scan, "F7", [-112.0, 70.0, -136.0], 215.0, Some((2, 6)), &mates);
        view.title = title;
        TITLE_MAX.with(|m| m.set(max));
        view
    }
    thread_local!(static TITLE_MAX: std::cell::Cell<u64> = const { std::cell::Cell::new(4) });


    const SIZE: [f32; 2] = [427.0, 240.0];
    const MENU: [f32; 2] = [427.0, 232.0];
    fn save(d: Record, name: &str) {
        let out = std::env::var("PREVIEW").unwrap();
        std::fs::write(format!("{out}/{name}.txt"), d.1).unwrap();
    }
    fn screen(s: &mut State) -> Record {
        let mut d = Record(MENU, String::new());
        s.draw_screen(&mut d, [-1.0, -1.0]);
        d
    }
    fn page(s: &mut State, tab: Tab, want: &str, name: &str) {
        s.menu.switch(tab);
        s.menu.turn(-30);
        for _ in 0..20 {
            let d = screen(s);
            if d.1.contains(want) {
                return save(d, name);
            }
            s.menu.turn(1);
        }
        panic!("no {want}");
    }

    #[test]
    fn shots() {
        let now = Instant::now();
        let ago = |s| now - std::time::Duration::from_secs(s);
        let mut s = State::default();
        s.location.in_skyblock = true;
        s.location.island = Island::Dungeon;
        s.location.zone = Some("The Catacombs (F7)".into());
        s.location.floor = Some("F7".into());
        s.stats.read("2,340/2,340\u{E010} 612\u{E008} Defense 1,204/1,480\u{E003} Mana", now);
        s.performance.fps = 58;
        s.performance.ping = Some(84);
        s.gear.quiver = Some(("Flint Arrow".into(), 1240));
        s.dungeon.floor = "F7".into();
        s.dungeon.blessings = [19, 5, 8, 3, 10];
        s.dungeon.puzzle_count = 3;
        for line in [" Higher Or Lower: [\u{2726}] ", " Boulder: [\u{2716}] (Kai)", " Quiz: [\u{2714}] ", " Secrets Found: 24", " Crypts: 4", " Team Deaths: 1", " Completed Rooms: 30", " Cleared: 80%", " Secrets Found: 70.0%",
            "[312] Steve (Mage XXIV)", "[287] Alex (Archer XXX)", "[301] Noor (Tank XXI)", "[265] Kai (Healer XIX)", "[290] Sam (Berserk XXV)"] {
            s.dungeon.tab_line(line);
        }
        s.splits.start("F7");
        s.splits.message("[NPC] Mort: Here, I found this map when I first entered the dungeon.", ago(187));
        s.splits.message("The BLOOD DOOR has been opened!", ago(64));
        s.map = Some(busy_map());
        s.room = Some((2, TITLE_MAX.with(|m| m.get()) as _, now));
        s.refresh_hud();
        s.alert("Room Cleared!");
        let mut d = Record(SIZE, String::new());
        s.draw(&mut d);
        save(d, "hud");

        let mut s = State::default();
        s.map_marks.clear_alert = true;
        page(&mut s, Tab::Dungeon, "Room clear alert", "dungeon");
        page(&mut s, Tab::Solve, "Puzzles", "solve");
        s.set(Action::Extra("hide-players"), true);
        page(&mut s, Tab::More, "Hide players", "more");

        let mut s = State::default();
        s.termui.config.term_gui = true;
        s.sim.open(Some("numbers"));
        for n in 1..=5 {
            let (_, buttons) = s.sim.layout(MENU, Some(s.termui.config.cell()));
            let b = buttons.iter().find(|b| b.label == n.to_string()).expect("number");
            let Some(Action::SimSlot(slot)) = b.action else { panic!("slot") };
            s.sim.click(slot, now);
        }
        let d = screen(&mut s);
        save(d, "terminal");
    }
}
