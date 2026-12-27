//! Invisible widgets under the drawn menu. The game sends clicks from touch,
//! mouse and on-screen or gamepad controls to widgets, but only real mouse
//! clicks to the screen mouse hooks.
use crate::{State, lock};
use mod_api::{ClientHost, ScreenWidget};
use std::sync::{Arc, Mutex};

pub struct Hit {
    pub state: Arc<Mutex<State>>,
    pub rect: [f32; 4],
    /// The whole-screen surface that drags HUD boxes.
    pub surface: bool,
}

impl ScreenWidget for Hit {
    fn bounds(&self) -> [f32; 4] {
        self.rect
    }

    fn mouse_clicked(&mut self, host: &mut dyn ClientHost, mouse: [f32; 2], button: i32, _: u32, _: bool) -> bool {
        if button != 0 {
            return false;
        }
        let close = lock(&self.state).tap(mouse);
        if close {
            lock(&self.state).ui.stop_editing();
            host.mod_screen_close(crate::menu::MOD_ID);
        }
        true
    }

    fn mouse_dragged(&mut self, _: &mut dyn ClientHost, _: [f32; 2], _: i32, delta: [f32; 2], _: u32) -> bool {
        self.surface && lock(&self.state).ui.drag(delta)
    }

    fn mouse_released(&mut self, _: &mut dyn ClientHost, _: [f32; 2], _: i32, _: u32) -> bool {
        self.surface && lock(&self.state).ui.release()
    }
}
