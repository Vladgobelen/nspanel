//! `Runtime::setup` — инициализация окна панели и загрузка виджетов.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;
use nstk::field::{Anchor, Scale, Theme};
use nstk::font::Font;
use nstk::popup_menu::PopupStyle;
use nstk::x11::window::WindowType;
use nstk::x11::X11Backend;
use nstk::{Color, Field, TooltipStyle};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt as _, EventMask};

use crate::app::geometry::panel_rect_for;
use crate::app::runtime::{MenuAction, Runtime};
use crate::bridge::connect::socket_path;
use crate::config::Config;
use crate::panel::{Panel, PanelPosition};
use crate::widget;
use crate::widget::lua::hotkeys::WidgetHotkeys;

impl Runtime {
    pub fn setup() -> Result<Self, Box<dyn std::error::Error>> {
        let (x11, screen_w, screen_h) = setup_x11()?;
        let lua = widget::lua::create_shared_lua(Rc::clone(&x11))?;
        let config = Config::load_default(&lua)?;
        let theme = setup_theme(&config)?;
        let menu_action = Rc::new(RefCell::new(MenuAction::default()));
        let mut panel = setup_panel(&config, &theme, Rc::clone(&x11), screen_w, screen_h)?;
        setup_widgets(
            Rc::clone(&lua),
            &config,
            &theme,
            Rc::clone(&x11),
            &mut panel,
            Rc::clone(&menu_action),
        );
        let bridge_path = socket_path();
        let position = panel.position;

        let panel_locked = config.panel.panel_locked;
        let widgets_locked = config.panel.widgets_locked;
        panel.set_locked_state(panel_locked, widgets_locked);

        let mut popup_style = PopupStyle::default();
        popup_style.bg = theme.bg;
        popup_style.text_color = theme.fg;

        let mut tooltip_style = TooltipStyle::default();
        tooltip_style.bg = theme.bg;
        tooltip_style.text_color = theme.fg;

        let mut rt = Self {
            lua,
            x11,
            panel,
            hotkeys: WidgetHotkeys::default(),
            popup: None,
            tooltip: None,
            tooltip_target: None,
            menu_action,
            config,
            theme,
            popup_style,
            tooltip_style,
            position,
            panel_locked,
            widgets_locked,
            screen_w,
            screen_h,
            bridge_path,
        };
        rt.rebind_all_hotkeys();
        Ok(rt)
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

fn setup_x11() -> Result<(Rc<X11Backend>, i32, i32), Box<dyn std::error::Error>> {
    let x11 = Rc::new(X11Backend::new()?);
    {
        let conn = x11.conn.borrow();
        let _ = conn.change_window_attributes(
            x11.root,
            &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        );
        let _ = conn.flush();
    }
    let (sw, sh) = x11.screen_size();
    Ok((x11, sw as i32, sh as i32))
}

fn panel_corner_radii(position: PanelPosition, round: i32) -> (i32, i32, i32, i32) {
    match position {
        PanelPosition::Top => (0, 0, round, round),
        PanelPosition::Bottom => (round, round, 0, 0),
        PanelPosition::Right => (round, 0, 0, round),
        PanelPosition::Left => (0, round, round, 0),
    }
}

fn setup_panel(
    config: &Config,
    theme: &Theme,
    x11: Rc<X11Backend>,
    screen_w: i32,
    screen_h: i32,
) -> Result<Panel, Box<dyn std::error::Error>> {
    let thickness = config.panel.height as i32;
    let position = config.panel.position;
    let area = panel_rect_for(position, thickness, screen_w, screen_h);
    let (tl, tr, br, bl) = panel_corner_radii(position, 6);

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

    let edge = match position {
        PanelPosition::Top => 2u32,
        PanelPosition::Bottom => 3,
        PanelPosition::Left => 0,
        PanelPosition::Right => 1,
    };
    let length = if matches!(position, PanelPosition::Top | PanelPosition::Bottom) {
        screen_w as u32
    } else {
        screen_h as u32
    };
    root.set_strut(edge, thickness as u32, length)?;

    if config.panel.panel_locked {
        root.lock_drag();
    } else {
        root.unlock_drag();
    }

    root.show()?;

    let mut panel_field = Field::new(0, 0, area.w, area.h);
    panel_field.set_bg(Some(theme.bg));
    panel_field.set_border_radius_each(tl, tr, br, bl);
    panel_field.set_anchor(Anchor::TOP_LEFT);
    panel_field.set_scale(Scale::BOTH);
    panel_field.invalidate(nstk::field::Invalidate::Recursive);
    let panel_idx = root.add_child(panel_field);

    let mut panel = Panel::new(root, panel_idx, position);
    panel.show_borders = config.panel.show_borders;
    panel.widgets_locked = config.panel.widgets_locked;

    Ok(panel)
}

fn setup_widgets(
    lua: Rc<Lua>,
    config: &Config,
    theme: &Theme,
    x11: Rc<X11Backend>,
    panel: &mut Panel,
    menu_action: Rc<RefCell<MenuAction>>,
) {
    for entry in &config.widgets.entries {
        let mut w = match widget::create(
            Rc::clone(&lua),
            entry,
            theme,
            Rc::clone(&x11),
            panel.position,
            Rc::clone(&menu_action),
        ) {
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

        let id = w.id().to_string();
        let idx = panel.add_widget(w, field);
        eprintln!("[setup] added widget '{}' (idx = {})", id, idx);
    }

    panel.apply_prefs(&config.widgets.prefs);
    panel.refresh_sizes();
}
