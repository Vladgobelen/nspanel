//! `Runtime` — состояние приложения панели (окно, геометрия, автоскрытие, тема и список виджетов).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use nstk::edge_corner_radii;
use nstk::field::{Invalidate, Theme};
use nstk::x11::props::get_u32;
use nstk::x11::X11Backend;
use nstk::{Color, Rect};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, PropMode};
use x11rb::wrapper::ConnectionExt as _;

use crate::app::autohide::{edge_sensor_rect, EdgeSensor};
use crate::app::geometry::{centered_panel_rect_for, panel_rect_for, position_str};
use crate::bridge::ipc::UnixStreamClient;
use crate::config::Config;
use crate::panel::{Panel, PanelPosition};
use crate::widget::WidgetHost;

#[derive(Debug, Clone, Copy)]
pub struct XdndAtoms {
    pub aware: u32,
    pub enter: u32,
    pub position: u32,
    pub status: u32,
    pub leave: u32,
    pub drop: u32,
    pub finished: u32,
}

pub struct Runtime {
    pub host: WidgetHost,
    pub x11: Rc<X11Backend>,
    pub panel: Panel,
    pub config: Config,
    pub theme: Theme,
    pub position: PanelPosition,
    pub panel_locked: bool,
    pub widgets_locked: bool,
    pub panel_centered: bool,
    pub auto_hide: bool,
    pub panel_hidden: bool,
    pub pointer_inside_panel: bool,
    pub edge_sensor: EdgeSensor,
    pub screen_w: i32,
    pub screen_h: i32,
    pub bridge_path: PathBuf,
    pub shared_socket: Option<Rc<RefCell<UnixStreamClient>>>,
    pub atom_panel_locked: u32,
    pub atom_widgets_locked: u32,
    pub xdnd: XdndAtoms,
    pub last_dnd_hover: Option<(usize, i32, i32)>,
}

impl Runtime {
    pub fn sync_host_state(&self) {
        let ids: Vec<&str> = self.panel.widgets.iter().map(|w| w.id()).collect();
        self.host.sync_state(
            self.panel_locked,
            self.widgets_locked,
            self.panel_centered,
            self.auto_hide,
            self.panel.position,
            &ids,
        );
    }

    pub fn apply_lock_state(&mut self, panel_locked: bool, widgets_locked: bool) {
        self.panel_locked = panel_locked;
        self.widgets_locked = widgets_locked;
        if self.panel_locked {
            self.panel.root.lock_drag();
        } else {
            self.panel.root.unlock_drag();
        }
        self.panel.sync_flags(
            self.panel_locked,
            self.widgets_locked,
            self.panel_centered,
            self.auto_hide,
        );
        self.sync_host_state();
        self.evaluate_auto_hide(false);
    }

    pub fn set_auto_hide(&mut self, enabled: bool) {
        if self.auto_hide == enabled {
            return;
        }
        self.auto_hide = enabled;
        self.panel.sync_flags(
            self.panel_locked,
            self.widgets_locked,
            self.panel_centered,
            self.auto_hide,
        );
        let _ = self.config.save_panel_auto_hide(self.auto_hide);
        self.sync_host_state();
        self.sync_panel_window_geometry();

        if self.auto_hide {
            self.evaluate_auto_hide(false);
        } else {
            self.reveal_panel();
        }
    }

    pub fn reveal_panel(&mut self) {
        self.edge_sensor.hide();
        if self.panel_hidden {
            self.panel_hidden = false;
            let _ = self.panel.root.show();
            let _ = self.panel.root.raise();
            self.panel.root.invalidate(Invalidate::Recursive);
            self.panel.render(&self.theme);
            self.panel.root.clear_dirty();
        }
    }

    pub fn conceal_panel(&mut self) {
        let s_rect = edge_sensor_rect(
            self.panel.position,
            self.panel.area(),
            self.screen_w,
            self.screen_h,
        );
        self.edge_sensor.set_rect(s_rect);

        if !self.panel_hidden {
            self.panel_hidden = true;
            self.pointer_inside_panel = false;
            self.panel.close_all_overlays();
            let _ = self.panel.root.hide();
        }
        self.edge_sensor.show();
    }

    pub fn evaluate_auto_hide(&mut self, dragging_panel: bool) {
        if !self.auto_hide {
            if self.panel_hidden {
                self.reveal_panel();
            } else {
                self.edge_sensor.hide();
            }
            return;
        }

        if self.panel_hidden {
            let s_rect = edge_sensor_rect(
                self.panel.position,
                self.panel.area(),
                self.screen_w,
                self.screen_h,
            );
            self.edge_sensor.set_rect(s_rect);
            self.edge_sensor.show();
            return;
        }

        let busy = dragging_panel
            || self.panel.widget_drag.is_some()
            || self.pointer_inside_panel
            || self.panel.has_any_open_overlay();

        if !busy {
            self.conceal_panel();
        }
    }

    pub fn publish_lock_atoms(&self) {
        let conn = self.x11.conn.borrow();
        let _ = conn.change_property32(
            PropMode::REPLACE,
            self.x11.root,
            self.atom_panel_locked,
            AtomEnum::CARDINAL,
            &[if self.panel_locked { 1 } else { 0 }],
        );
        let _ = conn.change_property32(
            PropMode::REPLACE,
            self.x11.root,
            self.atom_widgets_locked,
            AtomEnum::CARDINAL,
            &[if self.widgets_locked { 1 } else { 0 }],
        );
        let _ = conn.flush();
    }

    pub fn sync_locks_from_x11(&mut self) -> bool {
        let (p_val, w_val) = {
            let conn = self.x11.conn.borrow();
            (
                get_u32(&conn, self.x11.root, self.atom_panel_locked),
                get_u32(&conn, self.x11.root, self.atom_widgets_locked),
            )
        };
        let next_panel_locked = p_val.map(|v| v != 0).unwrap_or(self.panel_locked);
        let next_widgets_locked = w_val.map(|v| v != 0).unwrap_or(self.widgets_locked);

        if next_panel_locked != self.panel_locked || next_widgets_locked != self.widgets_locked {
            self.apply_lock_state(next_panel_locked, next_widgets_locked);
            true
        } else {
            false
        }
    }

    pub fn sync_panel_window_geometry(&mut self) {
        let thickness = self.config.panel.height as i32;
        let position = self.panel.position;
        let rect = if self.panel_centered {
            let content_len = self.panel.content_length();
            centered_panel_rect_for(position, thickness, content_len, self.screen_w, self.screen_h)
        } else {
            panel_rect_for(position, thickness, self.screen_w, self.screen_h)
        };

        let (tl, tr, br, bl) = edge_corner_radii(position_str(position), 6);
        self.panel.root.set_border_radius_each(tl, tr, br, bl);
        self.panel.panel_field_mut().set_border_radius_each(tl, tr, br, bl);

        if self.panel.root.rect() != rect {
            self.panel.root.set_position(rect.x, rect.y);
            self.panel.root.set_size(rect.w, rect.h);
            self.panel.root.layout(Rect::new(0, 0, rect.w, rect.h));
        }

        let s_rect = edge_sensor_rect(position, rect, self.screen_w, self.screen_h);
        self.edge_sensor.set_rect(s_rect);

        if self.auto_hide {
            let _ = self.panel.root.clear_strut();
        } else {
            let (strut_edge, length) = match position {
                PanelPosition::Top => (2u32, rect.w as u32),
                PanelPosition::Bottom => (3, rect.w as u32),
                PanelPosition::Left => (0, rect.h as u32),
                PanelPosition::Right => (1, rect.h as u32),
            };
            let _ = self.panel.root.set_strut(strut_edge, thickness as u32, length);
        }
    }

    pub fn apply_de_theme_json(&mut self, data: &serde_json::Value) {
        let panel_bg = data.get("panel_bg").and_then(|v| v.as_u64()).unwrap_or(0xFF202020) as u32;
        let panel_fg = data.get("panel_fg").and_then(|v| v.as_u64()).unwrap_or(0xFFFFFFFF) as u32;

        self.theme.bg = Color(panel_bg);
        self.theme.fg = Color(panel_fg);

        self.panel.root.set_bg(Some(Color(panel_bg)));
        self.panel.panel_field_mut().set_bg(Some(Color(panel_bg)));
        self.panel.root.invalidate(Invalidate::Recursive);
        if !self.panel_hidden {
            self.panel.render(&self.theme);
        }
        self.panel.root.clear_dirty();
    }
}
