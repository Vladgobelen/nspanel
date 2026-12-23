//! Обработка X11-событий панели.

pub mod button;
pub mod configure;
pub mod expose;
pub mod motion;

use crate::app::runtime::Runtime;
use crate::widget::EventResult;

pub fn handle_x11_event(
    rt: &mut Runtime,
    ev: x11rb::protocol::Event,
) -> Result<EventResult, Box<dyn std::error::Error>> {
    use x11rb::protocol::Event;

    match ev {
        Event::Expose(e) => expose::handle(rt, e),
        Event::LeaveNotify(e) => expose::handle_leave(rt, e),
        Event::ConfigureNotify(e) => configure::handle(rt, e),
        Event::ButtonPress(e) => button::handle_press(rt, e),
        Event::ButtonRelease(e) => button::handle_release(rt, e),
        Event::MotionNotify(e) => motion::handle(rt, e),
        _ => Ok(EventResult::None),
    }
}