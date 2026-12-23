//! `Runtime` — всё, что живёт через весь poll-цикл.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use nstk::field::Theme;
use nstk::popup_menu::PopupMenu;
use nstk::x11::X11Backend;
use nstk::{Field, Tooltip};

use crate::config::Config;
use crate::panel::{Panel, PanelPosition};

#[derive(Default)]
pub struct MenuAction {
    pub toggle_panel_lock: bool,
    pub toggle_widgets_lock: bool,
    pub custom_action: Option<(String, String)>,
}

/// Открытый попап: либо готовое меню, либо сырой Field (слайдер и т.п.).
pub enum Popup {
    Menu(PopupMenu),
    Field(Field),
}

pub struct Runtime {
    pub x11: Rc<X11Backend>,
    pub panel: Panel,
    pub popup: Option<Popup>,
    pub tooltip: Option<Tooltip>,
    pub menu_action: Rc<RefCell<MenuAction>>,
    pub config: Config,
    pub theme: Theme,
    pub position: PanelPosition,
    pub panel_locked: bool,
    pub widgets_locked: bool,
    pub screen_w: i32,
    pub screen_h: i32,
    pub bridge_path: PathBuf,
}
