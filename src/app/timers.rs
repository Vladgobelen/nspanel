//! Таймеры виджетов.

use std::time::Instant;

use crate::app::runtime::Runtime;

pub fn handle_timers(rt: &mut Runtime, now: Instant) -> bool {
    rt.panel.tick_timers(now, &rt.theme)
}