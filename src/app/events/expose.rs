//! `Expose` / `LeaveWindow`.

use x11rb::protocol::xproto::{ExposeEvent, LeaveNotifyEvent};

use nstk::field::Invalidate;

use crate::app::runtime::Runtime;
use crate::widget::EventResult;

pub fn handle(
    rt: &mut Runtime,
    e: ExposeEvent,
) -> Result<EventResult, Box<dyn std::error::Error>> {
    let main_id = rt.panel.root.window_id();
    if Some(e.window) == main_id {
        rt.panel.invalidate(Invalidate::Recursive);
        Ok(EventResult::Handled)
    } else {
        Ok(EventResult::None)
    }
}

pub fn handle_leave(
    rt: &mut Runtime,
    e: LeaveNotifyEvent,
) -> Result<EventResult, Box<dyn std::error::Error>> {
    let main_id = rt.panel.root.window_id();
    if Some(e.event) != main_id {
        return Ok(EventResult::None);
    }

    if rt.panel.clear_hover() {
        rt.panel.invalidate(Invalidate::SelfOnly);
        Ok(EventResult::Handled)
    } else {
        Ok(EventResult::None)
    }
}