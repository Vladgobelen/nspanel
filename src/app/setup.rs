//! `Runtime::setup` — инициализация окна панели, загрузка виджетов и восстановление дочерних панелей.

use std::path::Path;
use std::process::Command;
use std::rc::Rc;

use nstk::edge_corner_radii;
use nstk::field::{Anchor, Scale, Theme};
use nstk::font::Font;
use nstk::x11::window::WindowType;
use nstk::x11::X11Backend;
use nstk::{Color, Field};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, EventMask, PropMode,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::app::autohide::{edge_sensor_rect, EdgeSensor};
use crate::app::geometry::{panel_rect_for, position_str};
use crate::app::runtime::{Runtime, XdndAtoms};
use crate::bridge::connect::socket_path;
use crate::config::save::list_secondary_instance_configs;
use crate::config::Config;
use crate::panel::Panel;
use crate::widget::{PanelWidget, WidgetHost};

impl Runtime {
    pub fn setup() -> Result<Self, Box<dyn std::error::Error>> {
        let is_primary = std::env::var_os("NSPANEL_CONFIG").is_none();

        let (x11, screen_w, screen_h, atom_panel_locked, atom_widgets_locked, xdnd) = setup_x11()?;
        let config = Config::load_default()?;
        let host = WidgetHost::new(config.widgets.dir.clone())?;
        let theme = setup_theme(&config)?;
        let mut panel = setup_panel(&config, &theme, Rc::clone(&x11), screen_w, screen_h, &xdnd)?;
        setup_widgets(&host, &config, &theme, Rc::clone(&x11), &mut panel);

        let bridge_path = socket_path();
        let position = panel.position;

        let panel_locked = config.panel.panel_locked;
        let widgets_locked = config.panel.widgets_locked;
        let panel_centered = config.panel.centered;
        let auto_hide = config.panel.auto_hide;
        panel.sync_flags(panel_locked, widgets_locked, panel_centered, auto_hide);

        let sensor_rect = edge_sensor_rect(position, panel.area(), screen_w, screen_h);
        let edge_sensor = EdgeSensor::new(Rc::clone(&x11), sensor_rect)?;
        edge_sensor.enable_root_substructure_watch();

        let mut rt = Self {
            host,
            x11,
            panel,
            config,
            theme,
            position,
            panel_locked,
            widgets_locked,
            panel_centered,
            auto_hide,
            panel_hidden: false,
            pointer_inside_panel: false,
            edge_sensor,
            screen_w,
            screen_h,
            bridge_path,
            shared_socket: None,
            atom_panel_locked,
            atom_widgets_locked,
            xdnd,
            last_dnd_hover: None,
        };
        if rt.panel_centered || rt.auto_hide {
            rt.sync_panel_window_geometry();
            rt.panel.reflow();
        }

        if is_primary {
            rt.publish_lock_atoms();
            rt.sync_host_state();
            spawn_secondary_panels();
        } else {
            rt.sync_locks_from_x11();
            rt.sync_host_state();
        }

        if rt.auto_hide {
            rt.conceal_panel();
        }

        Ok(rt)
    }
}

pub fn spawn_detached_panel(exe: &Path, cfg_path: &Path) {
    let _ = Command::new("sh")
        .arg("-c")
        .arg("exec \"$1\" >/dev/null 2>&1 &")
        .arg("sh")
        .arg(exe)
        .env("NSPANEL_CONFIG", cfg_path)
        .status();
}

fn spawn_secondary_panels() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    for cfg_path in list_secondary_instance_configs() {
        spawn_detached_panel(&exe, &cfg_path);
    }
}

fn setup_theme(config: &Config) -> Result<Theme, Box<dyn std::error::Error>> {
    let font = Font::load(&config.theme.font_path)?;
    Ok(Theme {
        bg: Color(config.theme.bg),
        fg: Color(config.theme.fg),
        font,
        font_size: config.theme.font_size,
    })
}

fn setup_x11() -> Result<(Rc<X11Backend>, i32, i32, u32, u32, XdndAtoms), Box<dyn std::error::Error>>
{
    let x11 = Rc::new(X11Backend::new()?);
    let (atom_panel_locked, atom_widgets_locked, xdnd) = {
        let conn = x11.conn.borrow();
        let _ = conn.change_window_attributes(
            x11.root,
            &ChangeWindowAttributesAux::new()
                .event_mask(EventMask::PROPERTY_CHANGE | EventMask::SUBSTRUCTURE_NOTIFY),
        );
        let a_pl = conn.intern_atom(false, b"_NSPANEL_LOCKED")?.reply()?.atom;
        let a_wl = conn
            .intern_atom(false, b"_NSPANEL_WIDGETS_LOCKED")?
            .reply()?
            .atom;
        let xdnd = XdndAtoms {
            aware: conn.intern_atom(false, b"XdndAware")?.reply()?.atom,
            enter: conn.intern_atom(false, b"XdndEnter")?.reply()?.atom,
            position: conn.intern_atom(false, b"XdndPosition")?.reply()?.atom,
            status: conn.intern_atom(false, b"XdndStatus")?.reply()?.atom,
            leave: conn.intern_atom(false, b"XdndLeave")?.reply()?.atom,
            drop: conn.intern_atom(false, b"XdndDrop")?.reply()?.atom,
            finished: conn.intern_atom(false, b"XdndFinished")?.reply()?.atom,
        };
        let _ = conn.flush();
        (a_pl, a_wl, xdnd)
    };
    let (sw, sh) = x11.screen_size();
    Ok((
        x11,
        sw as i32,
        sh as i32,
        atom_panel_locked,
        atom_widgets_locked,
        xdnd,
    ))
}

fn setup_panel(
    config: &Config,
    theme: &Theme,
    x11: Rc<X11Backend>,
    screen_w: i32,
    screen_h: i32,
    xdnd: &XdndAtoms,
) -> Result<Panel, Box<dyn std::error::Error>> {
    let thickness = config.panel.height as i32;
    let position = config.panel.position;
    let area = panel_rect_for(position, thickness, screen_w, screen_h);
    let (tl, tr, br, bl) = edge_corner_radii(position_str(position), 6);

    let mut root = Field::window_with_type(
        Rc::clone(&x11),
        WindowType::Dock,
        false,
        area.x,
        area.y,
        area.w as u16,
        area.h as u16,
    )?;
    root.set_title("nspanel")?;
    root.set_bg(Some(theme.bg));
    root.set_border_radius_each(tl, tr, br, bl);

    if let Some(wid) = root.window_id() {
        let conn = x11.conn.borrow();
        let _ = conn.change_property32(
            PropMode::REPLACE,
            wid,
            xdnd.aware,
            AtomEnum::ATOM,
            &[5u32],
        );
        let _ = conn.flush();
    }

    if config.panel.auto_hide {
        let _ = root.clear_strut();
    } else {
        let edge = match position {
            crate::panel::PanelPosition::Top => 2u32,
            crate::panel::PanelPosition::Bottom => 3,
            crate::panel::PanelPosition::Left => 0,
            crate::panel::PanelPosition::Right => 1,
        };
        let length = if matches!(
            position,
            crate::panel::PanelPosition::Top | crate::panel::PanelPosition::Bottom
        ) {
            screen_w as u32
        } else {
            screen_h as u32
        };
        root.set_strut(edge, thickness as u32, length)?;
    }

    if config.panel.panel_locked {
        root.lock_drag();
    } else {
        root.unlock_drag();
    }

    if !config.panel.auto_hide {
        root.show()?;
    }

    let mut panel_field = Field::new(0, 0, area.w, area.h);
    panel_field.set_bg(Some(theme.bg));
    panel_field.set_border_radius_each(tl, tr, br, bl);
    panel_field.set_anchor(Anchor::TOP_LEFT);
    panel_field.set_scale(Scale::BOTH);
    panel_field.invalidate(nstk::field::Invalidate::Recursive);
    let panel_idx = root.add_child(panel_field);

    let mut panel = Panel::new(root, panel_idx, position);
    panel.centered = config.panel.centered;
    panel.auto_hide = config.panel.auto_hide;
    panel.show_borders = config.panel.show_borders;
    panel.widgets_locked = config.panel.widgets_locked;

    Ok(panel)
}

fn setup_widgets(
    host: &WidgetHost,
    config: &Config,
    theme: &Theme,
    x11: Rc<X11Backend>,
    panel: &mut Panel,
) {
    for entry in &config.widgets.entries {
        let mut w = match PanelWidget::load(host, entry, theme, Rc::clone(&x11), panel.position) {
            Some(w) => w,
            None => continue,
        };

        let mut field = Field::new(0, 0, 1, 1);
        w.render(&mut field, theme);

        field.set_draggable(true);
        field.set_drag_button(1);
        if config.panel.widgets_locked {
            field.lock_drag();
        } else {
            field.unlock_drag();
        }

        panel.add_widget(w, field);
    }

    panel.apply_prefs(&config.widgets.prefs);
    panel.refresh_sizes();
}
