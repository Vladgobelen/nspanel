//! X11-сенсор края экрана для режима «Показывать при наведении» (`auto_hide`) без таймеров.

use std::rc::Rc;

use nstk::x11::X11Backend;
use nstk::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux,
    EventMask, StackMode, Window, WindowClass,
};

use crate::panel::PanelPosition;

pub struct EdgeSensor {
    x11: Rc<X11Backend>,
    pub win: Window,
    pub mapped: bool,
    last_rect: Rect,
}

impl EdgeSensor {
    pub fn new(x11: Rc<X11Backend>, rect: Rect) -> Result<Self, Box<dyn std::error::Error>> {
        let win = {
            let conn = x11.conn.borrow();
            let id = conn.generate_id()?;
            let aux = CreateWindowAux::new()
                .override_redirect(1)
                .event_mask(EventMask::ENTER_WINDOW | EventMask::STRUCTURE_NOTIFY);

            conn.create_window(
                0,
                id,
                x11.root,
                rect.x as i16,
                rect.y as i16,
                rect.w.max(1) as u16,
                rect.h.max(1) as u16,
                0,
                WindowClass::INPUT_ONLY,
                x11rb::COPY_FROM_PARENT,
                &aux,
            )?;
            conn.flush()?;
            id
        };

        Ok(Self {
            x11,
            win,
            mapped: false,
            last_rect: rect,
        })
    }

    pub fn set_rect(&mut self, rect: Rect) {
        if self.last_rect == rect {
            return;
        }
        self.last_rect = rect;
        let conn = self.x11.conn.borrow();
        let _ = conn.configure_window(
            self.win,
            &ConfigureWindowAux::new()
                .x(rect.x)
                .y(rect.y)
                .width(rect.w.max(1) as u32)
                .height(rect.h.max(1) as u32),
        );
        let _ = conn.flush();
    }

    pub fn show(&mut self) {
        let conn = self.x11.conn.borrow();
        if !self.mapped {
            let _ = conn.map_window(self.win);
            self.mapped = true;
        }
        let _ = conn.configure_window(
            self.win,
            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
        );
        let _ = conn.flush();
    }

    pub fn raise(&self) {
        if !self.mapped {
            return;
        }
        let conn = self.x11.conn.borrow();
        let _ = conn.configure_window(
            self.win,
            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
        );
        let _ = conn.flush();
    }

    pub fn hide(&mut self) {
        if !self.mapped {
            return;
        }
        let conn = self.x11.conn.borrow();
        let _ = conn.unmap_window(self.win);
        let _ = conn.flush();
        self.mapped = false;
    }

    pub fn enable_root_substructure_watch(&self) {
        let conn = self.x11.conn.borrow();
        let _ = conn.change_window_attributes(
            self.x11.root,
            &ChangeWindowAttributesAux::new()
                .event_mask(EventMask::PROPERTY_CHANGE | EventMask::SUBSTRUCTURE_NOTIFY),
        );
        let _ = conn.flush();
    }
}

impl Drop for EdgeSensor {
    fn drop(&mut self) {
        let conn = self.x11.conn.borrow();
        let _ = conn.destroy_window(self.win);
        let _ = conn.flush();
    }
}

pub fn edge_sensor_rect(
    position: PanelPosition,
    panel_rect: Rect,
    sw: i32,
    sh: i32,
) -> Rect {
    match position {
        PanelPosition::Top => Rect::new(panel_rect.x, 0, panel_rect.w.max(1), 1),
        PanelPosition::Bottom => Rect::new(panel_rect.x, (sh - 1).max(0), panel_rect.w.max(1), 1),
        PanelPosition::Left => Rect::new(0, panel_rect.y, 1, panel_rect.h.max(1)),
        PanelPosition::Right => Rect::new((sw - 1).max(0), panel_rect.y, 1, panel_rect.h.max(1)),
    }
}
