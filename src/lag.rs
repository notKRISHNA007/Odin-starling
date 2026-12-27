//! Times the mod's busy hooks and the game's frames, for `/odin lag`: is a
//! freeze ours? It has its own lock, so a busy mod cannot hold it up.
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub enum Hook {
    FramePost,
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
    ParticleAdd,
    LevelUnload,
    PlayerPre,
    LivingPre,
    ModelPosed,
    CameraCycle,
    ScreenEffect,
    NameTag,
    RenderHand,
}

/// In `Hook` order.
const NAMES: [&str; 22] = [
    "render_frame_post", "client_tick_post", "client_tick_pre", "screen_render_post", "screen_init_post",
    "render_gui_post", "submit_custom_geometry", "client_block_changed", "right_click_block",
    "client_packet_send", "client_packet", "client_chat_received", "play_sound", "client_particle_add",
    "client_level_unload", "render_player_pre", "render_living_pre", "living_model_posed",
    "camera_type_cycle", "extract_block_screen_effect", "render_name_tag_can_render", "render_hand",
];
/// The last minute, kept as six slices so that old peaks drop out.
const SLICE: u64 = 10;
const SLICES: u64 = 6;
/// A container opened this long before a frame began still counts for it.
const OPENED: Duration = Duration::from_secs(2);

/// The longest time and when it ended, per hook.
type Worst = [Option<(Duration, Instant)>; NAMES.len()];

/// One frame and what the mod did during it.
#[derive(Clone, Copy)]
struct Frame {
    took: Duration,
    at: Instant,
    /// Time inside all of the mod's hooks.
    ours: Duration,
    top: Option<(Hook, Duration)>,
    container: bool,
}

#[derive(Clone, Copy)]
struct Slice {
    number: u64,
    hooks: Worst,
    frame: Option<Frame>,
}

struct Data {
    since: Instant,
    slices: [Slice; SLICES as usize],
    /// Hook time since the last frame, and the longest single call.
    ours: Duration,
    top: Option<(Hook, Duration)>,
    opened: Option<Instant>,
}

impl Data {
    fn new(since: Instant) -> Self {
        let empty = Slice { number: 0, hooks: [None; NAMES.len()], frame: None };
        Self { since, slices: [empty; SLICES as usize], ours: Duration::ZERO, top: None, opened: None }
    }

    fn number(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.since).as_secs() / SLICE
    }

    fn slice(&mut self, now: Instant) -> &mut Slice {
        let number = self.number(now);
        let slot = &mut self.slices[(number % SLICES) as usize];
        if slot.number != number {
            *slot = Slice { number, hooks: [None; NAMES.len()], frame: None };
        }
        slot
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

fn ms(took: Duration) -> f64 {
    took.as_secs_f64() * 1000.0
}

/// Whose fault a frame looks, from the share spent in the mod.
fn verdict(ours: Duration, frame: Duration) -> &'static str {
    if ours * 2 >= frame {
        "the mod"
    } else if ours * 10 >= frame {
        "partly the mod"
    } else {
        "not the mod"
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
        data.ours += took;
        if data.top.is_none_or(|t| took > t.1) {
            data.top = Some((hook, took));
        }
        keep(&mut data.slice(now).hooks[hook as usize], took, now);
    }

    /// A frame ended: it takes the hook time gathered since the last one.
    pub fn frame(&self, took: Duration, now: Instant) {
        let mut data = self.data();
        let container = data.opened.is_some_and(|o| now.saturating_duration_since(o) <= took + OPENED);
        let ours = std::mem::take(&mut data.ours).min(took);
        let frame = Frame { took, at: now, ours, top: data.top.take(), container };
        let slot = data.slice(now);
        if slot.frame.is_none_or(|f| took > f.took) {
            slot.frame = Some(frame);
        }
    }

    /// The server opened a container screen.
    pub fn container(&self, now: Instant) {
        self.data().opened = Some(now);
    }

    pub fn reset(&self, now: Instant) {
        *self.data() = Data::new(now);
    }

    /// The worst frame and the slowest hooks of the last minute.
    pub fn report(&self, now: Instant) -> Vec<String> {
        let mut worst: Worst = [None; NAMES.len()];
        let mut frame: Option<Frame> = None;
        {
            let data = self.data();
            let n = data.number(now);
            for slice in data.slices.iter().filter(|s| n.saturating_sub(s.number) < SLICES) {
                for (all, one) in worst.iter_mut().zip(&slice.hooks) {
                    if let &Some((took, at)) = one {
                        keep(all, took, at);
                    }
                }
                if let Some(f) = slice.frame.filter(|f| frame.is_none_or(|w| f.took > w.took)) {
                    frame = Some(f);
                }
            }
        }
        let ago = |at: Instant| now.saturating_duration_since(at).as_secs();
        let mut lines = Vec::new();
        match frame {
            Some(f) => {
                lines.push(format!(
                    "Worst frame {} ms, Odin used {:.0} ms of it ({}), {}s ago",
                    f.took.as_millis(),
                    ms(f.ours),
                    verdict(f.ours, f.took),
                    ago(f.at)
                ));
                let top = f.top.map_or("none".into(), |(h, t)| format!("{} {:.1} ms", NAMES[h as usize], ms(t)));
                let opened = if f.container { "yes" } else { "no" };
                lines.push(format!("Slowest hook in it: {top}. Container opened just before: {opened}"));
            }
            None => lines.push("No frames timed yet".into()),
        }
        let mut hooks: Vec<(Duration, Instant, &str)> = worst
            .iter()
            .zip(NAMES)
            .filter_map(|(w, name)| w.map(|(took, at)| (took, at, name)))
            .collect();
        hooks.sort_by(|a, b| b.0.cmp(&a.0));
        lines.push("Slowest mod hooks, last 60s or since reset:".into());
        for (took, at, name) in hooks.into_iter().take(4) {
            lines.push(format!("{name} {:.1} ms, {}s ago", ms(took), ago(at)));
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
        lag.container(at(0));
        lag.record(Hook::Chat, ms(1), at(1));
        lag.record(Hook::TickPost, ms(2), at(1));
        lag.frame(ms(1450), at(1));
        lag.record(Hook::TickPost, ms(3), at(30));
        lag.frame(ms(20), at(30));
        let got = lag.report(at(41));
        assert_eq!(got[0], "Worst frame 1450 ms, Odin used 3 ms of it (not the mod), 40s ago");
        assert_eq!(got[1], "Slowest hook in it: client_tick_post 2.0 ms. Container opened just before: yes");
        assert_eq!(got[3], "client_tick_post 3.0 ms, 11s ago");
        assert_eq!(got[4], "client_chat_received 1.0 ms, 40s ago");
        // The big frame is now over a minute old.
        let later = lag.report(at(65));
        assert!(later[0].starts_with("Worst frame 20 ms, Odin used 3 ms of it (partly the mod)"));
        assert!(later[1].ends_with("before: no"));
        assert_eq!(lag.report(at(200)).len(), 2);
        assert_eq!(verdict(ms(60), ms(100)), "the mod");
        lag.reset(at(200));
        assert_eq!(lag.report(at(200))[0], "No frames timed yet");
        drop(lag.time(Hook::Sound));
        assert!(lag.report(Instant::now() + Duration::from_secs(200))[2].starts_with("play_sound"));
    }
}
