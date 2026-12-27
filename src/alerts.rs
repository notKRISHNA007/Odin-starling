//! Up to three alerts at once, newest first, each fading out on its own.
use std::time::{Duration, Instant};

pub const MAX: usize = 3;
const FADE: f32 = 0.3;

struct Alert {
    text: String,
    important: bool,
    until: Instant,
}

#[derive(Default)]
pub struct Alerts {
    list: Vec<Alert>,
    changed: bool,
}

impl Alerts {
    /// The same text again only refreshes it. A full list drops its oldest
    /// minor alert; a minor one never pushes out an important one.
    pub fn push(&mut self, text: &str, important: bool, secs: u64, now: Instant) {
        let mut alert = Alert { text: text.into(), important, until: now + Duration::from_secs(secs) };
        self.list.retain(|a| a.until > now);
        if let Some(i) = self.list.iter().position(|a| a.text == text) {
            let old = self.list.remove(i);
            alert.important |= old.important;
            alert.until = alert.until.max(old.until);
        } else if self.list.len() == MAX {
            match self.list.iter().rposition(|a| !a.important) {
                Some(i) => drop(self.list.remove(i)),
                None if important => drop(self.list.pop()),
                None => return,
            }
        }
        self.list.insert(0, alert);
        self.changed = true;
    }

    /// Drops what has ended. True when the list differs from the last call.
    pub fn update(&mut self, now: Instant) -> bool {
        let before = self.list.len();
        self.list.retain(|a| a.until > now);
        std::mem::take(&mut self.changed) || before != self.list.len()
    }

    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.list.iter().map(|a| a.text.as_str())
    }

    /// How opaque each alert is, in the order of `texts`.
    pub fn fade(&self, now: Instant) -> [f32; MAX] {
        let mut out = [0.0; MAX];
        for (out, a) in out.iter_mut().zip(&self.list) {
            *out = (a.until.saturating_duration_since(now).as_secs_f32() / FADE).min(1.0);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(a: &Alerts) -> Vec<&str> {
        a.texts().collect()
    }

    #[test]
    fn newest_first_refreshed_and_important_ones_stay() {
        let now = Instant::now();
        let at = |ms| now + Duration::from_millis(ms);
        let mut a = Alerts::default();
        a.push("answer", true, 6, now);
        a.push("joined", false, 2, now);
        assert_eq!(texts(&a), ["joined", "answer"]);
        a.push("rag", false, 2, now);
        a.push("answer", false, 2, now);
        assert_eq!(texts(&a), ["answer", "rag", "joined"]);
        a.push("saved", false, 2, now);
        assert_eq!(texts(&a), ["saved", "answer", "rag"]);
        // Important ones only give way to newer important ones.
        a.push("boss", true, 2, now);
        a.push("key", true, 2, now);
        a.push("minor", false, 2, now);
        assert_eq!(texts(&a), ["key", "boss", "answer"]);
        a.push("core", true, 2, now);
        assert_eq!(texts(&a), ["core", "key", "boss"]);
        assert!(a.update(at(0)) && !a.update(at(0)));
        assert_eq!(a.fade(at(0)), [1.0; 3]);
        assert!((a.fade(at(1850))[0] - 0.5).abs() < 0.01);
        assert!(a.update(at(2001)));
        assert_eq!(a.texts().count(), 0);
    }
}
