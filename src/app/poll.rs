//! Вспомогательные функции главного цикла: таймаут для `poll`.

use std::time::Instant;

use nix::poll::PollTimeout;

/// Дедлайн `Instant` → `PollTimeout` (сколько миллисекунд ещё ждать).
pub fn timeout_until(deadline: Instant) -> PollTimeout {
    let now = Instant::now();
    if deadline <= now {
        return PollTimeout::from(0u16);
    }
    let d = deadline - now;
    let ms = d.as_millis();
    if ms > i32::MAX as u128 {
        PollTimeout::try_from(i32::MAX).unwrap()
    } else {
        PollTimeout::try_from(d).unwrap_or(PollTimeout::NONE)
    }
}

/// Дедлайн из опционального `Instant`: `None` → `PollTimeout::NONE`,
/// `Some(t)` → `timeout_until(t)`.
pub fn timeout_opt(deadline: Option<Instant>) -> PollTimeout {
    match deadline {
        Some(t) => timeout_until(t),
        None => PollTimeout::NONE,
    }
}