//! `ConfigureNotify`.

use x11rb::protocol::xproto::ConfigureNotifyEvent;

use nstk::field::Invalidate;

use crate::app::runtime::Runtime;
use crate::widget::EventResult;

pub fn handle(
    rt: &mut Runtime,
    e: ConfigureNotifyEvent,
) -> Result<EventResult, Box<dyn std::error::Error>> {
    let main_id = rt.panel.root.window_id();
    if Some(e.event) != main_id {
        return Ok(EventResult::None);
    }

    let x = e.x as i32;
    let y = e.y as i32;
    let w = e.width as i32;
    let h = e.height as i32;

    rt.panel.root.sync_geometry(x, y, w, h);
    rt.panel.invalidate(Invalidate::Recursive);
    Ok(EventResult::Handled)
}