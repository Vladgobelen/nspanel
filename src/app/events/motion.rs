//! `MotionNotify`.

use x11rb::protocol::xproto::MotionNotifyEvent;

use crate::app::runtime::Runtime;
use crate::widget::{EventResult, WidgetEvent};

pub fn handle(
    rt: &mut Runtime,
    e: MotionNotifyEvent,
) -> Result<EventResult, Box<dyn std::error::Error>> {
    let main_id = rt.panel.root.window_id();
    if Some(e.event) != main_id {
        return Ok(EventResult::None);
    }

    let x = e.root_x as i32;
    let y = e.root_y as i32;

    Ok(rt.panel.dispatch(
        WidgetEvent::Hover { x, y, root_x: x, root_y: y },
        &rt.theme,
    ))
}