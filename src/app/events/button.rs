//! `ButtonPress` / `ButtonRelease`.

use std::time::Instant;
use x11rb::protocol::xproto::{ButtonPressEvent, ButtonReleaseEvent};

use crate::app::runtime::Runtime;
use crate::widget::{EventResult, WidgetEvent};

pub fn handle_press(
    rt: &mut Runtime,
    e: ButtonPressEvent,
) -> Result<EventResult, Box<dyn std::error::Error>> {
    let main_id = rt.panel.root.window_id();
    let x = e.root_x as i32;
    let y = e.root_y as i32;
    let button = e.detail;

    eprintln!(
        "[btn-dbg] PRESS btn={} event_win=0x{:x} main_win={:?} root=({},{}) local=({},{}) state=0x{:x} popup_open={}",
        button,
        e.event,
        main_id.map(|id| format!("0x{:x}", id)),
        x,
        y,
        e.event_x,
        e.event_y,
        u16::from(e.state),
        rt.popup.is_some(),
    );

    if Some(e.event) != main_id {
        eprintln!("[btn-dbg] PRESS ignored: event_win != main_win");
        return Ok(EventResult::None);
    }

    let t0 = Instant::now();
    let res = rt.panel.dispatch(
        WidgetEvent::Click {
            x,
            y,
            root_x: x,
            root_y: y,
            button,
        },
        &rt.theme,
    );
    let dt_ms = t0.elapsed().as_millis();
    eprintln!(
        "[btn-dbg] PRESS dispatch took {}ms -> {:?}",
        dt_ms,
        std::mem::discriminant(&res)
    );

    Ok(res)
}

pub fn handle_release(
    rt: &mut Runtime,
    e: ButtonReleaseEvent,
) -> Result<EventResult, Box<dyn std::error::Error>> {
    let main_id = rt.panel.root.window_id();
    let x = e.root_x as i32;
    let y = e.root_y as i32;
    let button = e.detail;

    eprintln!(
        "[btn-dbg] RELEASE btn={} event_win=0x{:x} root=({},{})",
        button, e.event, x, y
    );

    if Some(e.event) != main_id {
        return Ok(EventResult::None);
    }

    Ok(rt.panel.dispatch(
        WidgetEvent::Release {
            x,
            y,
            root_x: x,
            root_y: y,
            button,
        },
        &rt.theme,
    ))
}
