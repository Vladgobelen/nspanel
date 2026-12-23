//! Таймер виджета. Создаётся только если в `widget.lua` есть
//! `M.interval` (мс) и `M.update`.

use std::time::Duration;

use mlua::{Function, Value};

use nstk::{Field, Timer};

use super::LuaWidget;

impl LuaWidget {
    pub(super) fn setup_timer(&mut self) {
        let interval_ms: Option<u64> = self.api.get::<u64>("interval").ok();
        let update_fn = match self.api.get::<Function>("update") {
            Ok(f) => f,
            Err(_) => return,
        };
        let ms = match interval_ms {
            Some(m) => m.max(1),
            None => return,
        };
        let state = self.state.clone();
        self.timer = Some(Timer::new(Duration::from_millis(ms), move || {
            let _ = update_fn.call::<()>(&state);
            true
        }));
    }

    pub fn take_timer(&mut self) -> Option<Timer> {
        self.timer.take()
    }

    pub fn update_lua(&mut self, field: &mut Field) {
        if self.disabled {
            return;
        }
        self.install_size();
        self.install_socket();
        if let Ok(f) = self.api.get::<Function>("update") {
            let _ = f.call::<Value>(&self.state);
        }
        self.render_field(field);
    }
}