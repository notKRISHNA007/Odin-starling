//! Times the mod's busy hooks and the game's frames, for `/odin lag`: is a
//! freeze ours? It has its own lock, so a busy mod cannot hold it up.
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub enum Hook {
    Frame,
    TickPost,
    TickPre,
    ScreenRender,
    ScreenInit,
    Gui,
    Geometry,
    BlockChanged,
    RightClick,
    PacketSend,
    Packet,
    Chat,
    Sound,
}

/// In `Hook` order.
const NAMES: [&str; 13] = [
    "frame", "client_tick_post", "client_tick_pre", "screen_render_post", "screen_init_post",
    "render_gui_post", "submit_custom_geometry", "client_block_changed", "right_click_block",
    "client_packet_send", "client_packet", "client_chat_received", "play_sound",
];
/// The last minute, kept as six slices so that old peaks drop out.
const SLICE: u64 = 10;
const SLICES: u64 = 6;

/// The longest time and when it ended, per hook.
type Worst = [Option<(Duration, Instant)>; NAMES.len()];

struct Data {
    since: Instant,
    slices: [(u64, Worst); SLICES as usize],
}

impl Data {
    fn new(since: Instant) -> Self {
        Self { since, slices: [(0, [None; NAMES.len()]); SLICES as usize] }
    }

    fn slice(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.since).as_secs() / SLICE
    }
}

fn keep(worst: &mut Option<(Duration, Instant)>, took: Duration, at: Instant) {
    if worst.is_none_or(|w| took > w.0) {
        *worst = Some((took, at));
    }
}

pub struct Lag(Mutex<Data>);

impl Default for Lag {
    fn default() -> Self {
        Self(Mutex::new(Data::new(Instant::now())))
    }
}

/// Records the time until it is dropped. Make it before taking any lock.
pub struct Timer<'a>(&'a Lag, Hook, Instant);

impl Drop for Timer<'_> {
    fn drop(&mut self) {
        let now = Instant::now();
        self.0.record(self.1, now.duration_since(self.2), now);
    }
}

impl Lag {
    fn data(&self) -> MutexGuard<'_, Data> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn time(&self, hook: Hook) -> Timer<'_> {
        Timer(self, hook, Instant::now())
    }

    pub fn record(&self, hook: Hook, took: Duration, now: Instant) {
        let mut data = self.data();
        let n = data.slice(now);
        let slot = &mut data.slices[(n % SLICES) as usize];
        if slot.0 != n {
            *slot = (n, [None; NAMES.len()]);
        }
        keep(&mut slot.1[hook as usize], took, now);
    }

    pub fn reset(&self, now: Instant) {
        *self.data() = Data::new(now);
    }

    /// The worst frame and the slowest hooks of the last minute.
    pub fn report(&self, now: Instant) -> Vec<String> {
        let mut worst: Worst = [None; NAMES.len()];
        {
            let data = self.data();
            let n = data.slice(now);
            for (_, slice) in data.slices.iter().filter(|s| n.saturating_sub(s.0) < SLICES) {
                for (all, one) in worst.iter_mut().zip(slice) {
                    if let &Some((took, at)) = one {
                        keep(all, took, at);
                    }
                }
            }
        }
        let ago = |at: Instant| now.saturating_duration_since(at).as_secs();
        let mut lines = vec![match worst[Hook::Frame as usize] {
            Some((took, at)) => format!("Worst frame {} ms, {}s ago", took.as_millis(), ago(at)),
            None => "No frames timed yet".into(),
        }];
        let mut hooks: Vec<(Duration, Instant, &str)> = worst
            .iter()
            .zip(NAMES)
            .skip(1)
            .filter_map(|(w, name)| w.map(|(took, at)| (took, at, name)))
            .collect();
        hooks.sort_by(|a, b| b.0.cmp(&a.0));
        lines.push("Slowest mod hooks, last 60s or since reset:".into());
        for (took, at, name) in hooks.into_iter().take(4) {
            lines.push(format!("{name} {:.1} ms, {}s ago", took.as_secs_f64() * 1000.0, ago(at)));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_worst_of_the_last_minute() {
        let lag = Lag::default();
        let start = Instant::now();
        lag.reset(start);
        let ms = Duration::from_millis;
        let at = |s| start + Duration::from_secs(s);
        lag.record(Hook::Frame, ms(1500), at(1));
        lag.record(Hook::Frame, ms(20), at(30));
        lag.record(Hook::TickPost, ms(3), at(30));
        lag.record(Hook::Chat, ms(1), at(31));
        lag.record(Hook::TickPost, ms(2), at(32));
        let got = lag.report(at(41));
        assert_eq!(got[0], "Worst frame 1500 ms, 40s ago");
        assert_eq!(got[2], "client_tick_post 3.0 ms, 11s ago");
        assert_eq!(got[3], "client_chat_received 1.0 ms, 10s ago");
        // The big frame is now over a minute old.
        assert_eq!(lag.report(at(65))[0], "Worst frame 20 ms, 35s ago");
        assert_eq!(lag.report(at(200)).len(), 2);
        lag.reset(at(200));
        assert_eq!(lag.report(at(200))[0], "No frames timed yet");
        drop(lag.time(Hook::Sound));
        assert!(lag.report(Instant::now() + Duration::from_secs(200))[2].starts_with("play_sound"));
    }
}
