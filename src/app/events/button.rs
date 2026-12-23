//! `ButtonPress` / `ButtonRelease`.

use x11rb::protocol::xproto::{ButtonPressEvent, ButtonReleaseEvent};

use crate::app::runtime::Runtime;
use crate::widget::{EventResult, WidgetEvent};

pub fn handle_press(
    rt: &mut Runtime,
    e: ButtonPressEvent,
) -> Result<EventResult, Box<dyn std::error::Error>> {
    let main_id = rt.panel.root.window_id();
    if Some(e.event) != main_id {
        return Ok(EventResult::None);
    }

    let x = e.root_x as i32;
    let y = e.root_y as i32;
    let button = e.detail;

    Ok(rt.panel.dispatch(
        WidgetEvent::Click { x, y, root_x: x, root_y: y, button },
        &rt.theme,
    ))
}

pub fn handle_release(
    rt: &mut Runtime,
    e: ButtonReleaseEvent,
) -> Result<EventResult, Box<dyn std::error::Error>> {
    let main_id = rt.panel.root.window_id();
    if Some(e.event) != main_id {
        return Ok(EventResult::None);
    }

    let x = e.root_x as i32;
    let y = e.root_y as i32;
    let button = e.detail;

    Ok(rt.panel.dispatch(
        WidgetEvent::Release { x, y, root_x: x, root_y: y, button },
        &rt.theme,
    ))
}