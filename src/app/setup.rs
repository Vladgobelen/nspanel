//! `Runtime::setup` — по шагам. Только API `nstk`.

use std::cell::RefCell;
use std::rc::Rc;

use nstk::field::{Anchor, Scale, Theme};
use nstk::font::Font;
use nstk::x11::window::WindowType;
use nstk::x11::X11Backend;
use nstk::{Color, Field};

use crate::app::geometry::panel_rect_for;
use crate::app::runtime::{MenuAction, Runtime};
use crate::bridge::connect::socket_path;
use crate::config::Config;
use crate::panel::{Panel, PanelPosition};
use crate::widget;

impl Runtime {
    pub fn setup() -> Result<Self, Box<dyn std::error::Error>> {
        let config = setup_config()?;
        let theme = setup_theme(&config)?;
        let (x11, screen_w, screen_h) = setup_x11()?;
        let menu_action = Rc::new(RefCell::new(MenuAction::default()));
        let mut panel = setup_panel(&config, &theme, Rc::clone(&x11), screen_w, screen_h)?;
        setup_widgets(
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

        Ok(Self {
            x11,
            panel,
            popup: None,
            tooltip: None,
            menu_action,
            config,
            theme,
            position,
            panel_locked,
            widgets_locked,
            screen_w,
            screen_h,
            bridge_path,
        })
    }
}

fn setup_config() -> Result<Config, Box<dyn std::error::Error>> {
    Ok(Config::load_default()?)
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
    _theme: &Theme,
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
    root.set_bg(Some(Color(config.theme.bg)));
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
    panel_field.set_bg(Some(Color(config.theme.bg)));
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
    config: &Config,
    theme: &Theme,
    x11: Rc<X11Backend>,
    panel: &mut Panel,
    menu_action: Rc<RefCell<MenuAction>>,
) {
    for entry in &config.widgets.entries {
        let mut w = match widget::create(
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

    eprintln!(
        "[setup] apply_prefs: {} entries",
        config.widgets.prefs.len()
    );
    for (id, p) in config.widgets.prefs.iter() {
        eprintln!(
            "[setup]   pref widget='{}' side={:?} priority={}",
            id, p.side, p.priority
        );
    }

    panel.apply_prefs(&config.widgets.prefs);
    panel.refresh_sizes();

    eprintln!("[setup] layout after apply_prefs:");
    for (i, (id, r, main_pos)) in panel.layout_items().iter().enumerate() {
        eprintln!(
            "[setup]   [{}] '{}' rect=({},{},{},{}) main_pos={}",
            i, id, r.x, r.y, r.w, r.h, main_pos
        );
    }
    eprintln!("[setup] positions = {:?}", panel.positions);
}
