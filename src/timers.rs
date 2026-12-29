//! Ports of Odin's `InvincibilityTimer`, `TickTimers` and `TerminalTimes`.
//! Odin counts server ticks, so the `now` given to the invincibility and boss
//! timers is server time (`Tps::server`). Terminal times use real time.
use std::time::Instant;

/// Name, seconds of invincibility, cooldown seconds.
const SAVES: [(&str, f32, f32); 3] = [("Spirit", 3.0, 30.0), ("Bonzo", 3.0, 180.0), ("Phoenix", 4.0, 60.0)];

#[derive(Debug, Default)]
pub struct Invincibility {
    /// When each one fired and its cooldown.
    fired: [Option<(Instant, f32)>; 3],
}

impl Invincibility {
    /// The name of the save that just fired. `helmet` is the worn mask's lore.
    pub fn chat(&mut self, message: &str, helmet: &[String], now: Instant) -> Option<&'static str> {
        let i = if message == "Second Wind Activated! Your Spirit Mask saved your life!" {
            0
        } else if message.starts_with("Your ") && message.ends_with("Bonzo's Mask saved your life!") {
            1
        } else if message == "Your Phoenix Pet saved you from certain death!" {
            2
        } else {
            return None;
        };
        let (name, _, default) = SAVES[i];
        let lore = helmet.iter().rev().find_map(|l| {
            l.trim().strip_prefix("Cooldown: ")?.strip_suffix('s')?.parse::<f32>().ok()
        });
        let cooldown = if i == 1 { lore.unwrap_or(default) } else { default };
        self.fired[i] = Some((now, cooldown));
        Some(name)
    }

    /// Name, seconds left, and whether that is invincibility (not cooldown).
    pub fn rows(&self, now: Instant) -> impl Iterator<Item = (&'static str, f32, bool)> + '_ {
        SAVES.iter().zip(&self.fired).filter_map(move |((name, active, _), fired)| {
            let (at, cooldown) = (*fired)?;
            let age = now.duration_since(at).as_secs_f32();
            if age < *active {
                Some((*name, active - age, true))
            } else {
                (age < cooldown).then(|| (*name, cooldown - age, false))
            }
        })
    }
}

#[derive(Debug, Default)]
pub struct BossTimers {
    goldor_start: Option<Instant>,
    goldor: Option<Instant>,
    storm: Option<Instant>,
    py: Option<Instant>,
    fire_freeze: Option<Instant>,
    livid: Option<Instant>,
}

impl BossTimers {
    pub fn chat(&mut self, message: &str, now: Instant) {
        match message {
            "[BOSS] Goldor: Who dares trespass into my domain?" => self.goldor = Some(now),
            "The Core entrance is opening!" => {
                self.goldor = None;
                self.goldor_start = None;
            }
            "[BOSS] Storm: I should have known that I stood no chance." => {
                self.goldor_start = Some(now);
                self.storm = None;
            }
            "[BOSS] Storm: Pathetic Maxor, just like expected." => self.storm = Some(now),
            "[BOSS] Storm: ENERGY HEED MY CALL!" | "[BOSS] Storm: THUNDER LET ME BE YOUR CATALYST!" => {
                // Only the first one counts.
                self.py.get_or_insert(now);
            }
            "[BOSS] Livid: Welcome, you've arrived right on time. I am Livid, the Master of Shadows." => {
                self.livid = Some(now)
            }
            "[BOSS] The Professor: Oh? You found my Guardians' one weakness?" => {
                self.fire_freeze = Some(now)
            }
            _ => {}
        }
    }

    /// Label and seconds left (or passed, for "Storm").
    pub fn rows(&self, now: Instant) -> Vec<(&'static str, f32)> {
        let age = |at: Option<Instant>| at.map(|t| now.duration_since(t).as_secs_f32());
        let mut rows = Vec::new();
        // Odin's 340 ticks of invulnerability.
        if let Some(a) = age(self.livid).filter(|a| *a < 17.0) {
            rows.push(("Livid invuln", 17.0 - a));
        }
        match age(self.goldor_start) {
            Some(a) if a < 3.2 => rows.push(("Goldor in", 3.2 - a)),
            _ => {
                if let Some(a) = age(self.goldor) {
                    rows.push(("Goldor", 3.0 - a % 3.0));
                }
            }
        }
        if let Some(a) = age(self.storm) {
            rows.push(("Pad", 1.0 - a % 1.0));
            if a < 26.0 {
                rows.push(("Lightning", 26.0 - a));
            }
            rows.push(("Storm", a));
        }
        if let Some(a) = age(self.py).filter(|a| *a < 2.75) {
            rows.push(("PY", 2.75 - a));
        }
        if let Some(a) = age(self.fire_freeze).filter(|a| *a < 8.0) {
            // Use it when 5 seconds remain.
            rows.push(if a < 3.0 { ("Fire Freeze in", 3.0 - a) } else { ("USE Fire Freeze", 8.0 - a) });
        }
        rows
    }
}

/// F7 terminal section times.
#[derive(Debug, Default)]
pub struct Terminals {
    started: Option<(Instant, Instant)>,
    done: (u32, u32),
    gate: bool,
    sections: Vec<f32>,
}

impl Terminals {
    fn next_section(&mut self, now: Instant) {
        if let Some((_, section)) = &mut self.started {
            self.sections.push(now.duration_since(*section).as_secs_f32());
            *section = now;
        }
        self.done = (0, 7);
        self.gate = false;
    }

    /// The summary line once the core opens.
    pub fn chat(&mut self, message: &str, now: Instant) -> Option<String> {
        if message == "[BOSS] Goldor: Who dares trespass into my domain?" {
            *self = Self { started: Some((now, now)), done: (0, 7), ..Default::default() };
            return None;
        }
        let (phase, _) = self.started?;
        if message == "The gate has been destroyed!" {
            if self.done.0 == self.done.1 {
                self.next_section(now);
            } else {
                self.gate = true;
            }
        } else if message == "The Core entrance is opening!" {
            self.next_section(now);
            let sections: Vec<String> = self.sections.iter().map(|s| format!("{s:.1}s")).collect();
            self.started = None;
            let total = now.duration_since(phase).as_secs_f32();
            return Some(format!("Terminals: {} | total {total:.1}s", sections.join(" | ")));
        } else if let Some((done, total)) = progress(message) {
            if (done == total && self.gate) || done < self.done.0 {
                self.next_section(now);
            } else {
                self.done = (done, total);
            }
        }
        None
    }
}

/// "Name activated a terminal! (3/7)" to (3, 7). Player chat does not start
/// with a bare name.
fn progress(message: &str) -> Option<(u32, u32)> {
    let (name, rest) = message.split_once(' ')?;
    crate::party::Name::new(name)?;
    let rest = ["activated a ", "completed a "].iter().find_map(|p| rest.strip_prefix(p))?;
    let (what, count) = rest.strip_suffix(')')?.split_once("! (")?;
    if !matches!(what, "terminal" | "lever" | "device") {
        return None;
    }
    let (done, total) = count.split_once('/')?;
    Some((done.parse().ok()?, total.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn bonzo_uses_lore_cooldown() {
        let mut i = Invincibility::default();
        let t = Instant::now();
        let lore = vec!["Cooldown: 100s".to_string()];
        assert_eq!(i.chat("Your ⚚ Bonzo's Mask saved your life!", &lore, t), Some("Bonzo"));
        assert!(i.rows(t).next().unwrap().2);
        assert_eq!(i.rows(t + Duration::from_secs(10)).next(), Some(("Bonzo", 90.0, false)));
        assert!(i.rows(t + Duration::from_secs(101)).next().is_none());
    }

    #[test]
    fn chat_about_a_terminal_is_no_progress() {
        assert_eq!(progress("Alex_1 activated a lever! (3/7)"), Some((3, 7)));
        assert_eq!(progress("Party > [MVP+] Bob: i activated a terminal! (7/7)"), None);
        assert_eq!(progress("Party > Bob: i completed a device! (7/7)"), None);
        assert_eq!(progress("Bob: activated a terminal! (7/7)"), None);
    }

    #[test]
    fn terminal_sections() {
        let mut term = Terminals::default();
        let t = Instant::now();
        let at = |s| t + Duration::from_secs(s);
        term.chat("[BOSS] Goldor: Who dares trespass into my domain?", at(0));
        term.chat("Alex activated a terminal! (7/7)", at(10));
        term.chat("The gate has been destroyed!", at(12));
        let line = term.chat("The Core entrance is opening!", at(20));
        assert_eq!(line.as_deref(), Some("Terminals: 12.0s | 8.0s | total 20.0s"));
    }
}
