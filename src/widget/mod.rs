//! Контракт виджета панели.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use mlua::{Lua, RegistryKey};
use nstk::field::Theme;
use nstk::popup_menu::{PopupMenu, PopupStyle};
use nstk::{Field, PopupWindow};

use crate::app::runtime::MenuAction;
use crate::bridge::ipc::UnixStreamClient;
use crate::panel::PanelPosition;

pub mod lua;
pub use lua::LuaWidget;

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum WidgetEvent {
    Click { x: i32, y: i32, root_x: i32, root_y: i32, button: u8 },
    Release { x: i32, y: i32, root_x: i32, root_y: i32, button: u8 },
    Hover { x: i32, y: i32, root_x: i32, root_y: i32 },
    HoverLeave,
    Scroll { x: i32, y: i32, root_x: i32, root_y: i32, dir: i32 },
    Key { ch: char, mods: u16 },
    Hotkey(String),
    Custom(String),
}

#[allow(dead_code)]
pub enum EventResult {
    None,
    Handled,
    OpenMenu(PopupMenu),
    OpenPopup(PopupWindow, Option<(RegistryKey, RegistryKey)>),
    ClosePopup,
    Custom(String),
    Quit,
}

impl Default for EventResult {
    fn default() -> Self {
        EventResult::None
    }
}

impl EventResult {
    pub fn needs_render(&self) -> bool {
        matches!(
            self,
            EventResult::Handled
                | EventResult::OpenMenu(_)
                | EventResult::OpenPopup(_, _)
                | EventResult::ClosePopup
                | EventResult::Custom(_)
        )
    }
}

#[allow(dead_code)]
pub trait Widget {
    fn id(&self) -> &str;
    fn render(&mut self, field: &mut Field, theme: &Theme);
    fn on_event(&mut self, field: &mut Field, ev: WidgetEvent) -> EventResult;

    fn tooltip(&mut self, _x: i32, _y: i32) -> Option<Vec<String>> {
        None
    }

    fn refresh_size(
        &mut self,
        _field: &mut Field,
        _panel_len: i32,
        _thickness: u32,
        _vertical: bool,
    ) -> bool {
        false
    }

    fn layer(&self) -> i32 {
        0
    }

    fn hotkeys(&self) -> HashMap<String, String> {
        HashMap::new()
    }

    fn take_hotkeys_dirty(&self) -> bool {
        false
    }

    fn set_shared_socket(&mut self, _socket: Option<Rc<RefCell<UnixStreamClient>>>) {}

    fn set_de_theme(
        &mut self,
        _theme_json: &serde_json::Value,
        _popup_style: PopupStyle,
        _field: &mut Field,
    ) {
    }

    fn on_socket_frames(&mut self, _field: &mut Field, _frames: &[Vec<u8>]) -> bool {
        false
    }

    fn take_pending_action(&mut self) -> Option<String> {
        None
    }

    fn set_locked_state(&mut self, _panel_locked: bool, _widgets_locked: bool) {}

    fn set_panel_position(&mut self, _pos: PanelPosition, _field: &mut Field, _theme: &Theme) {}
}

pub fn create(
    lua: Rc<Lua>,
    entry: &crate::config::widgets::WidgetEntry,
    theme: &Theme,
    x11: Rc<nstk::X11Backend>,
    panel_position: PanelPosition,
    menu_action: Rc<RefCell<MenuAction>>,
) -> Option<Box<dyn Widget>> {
    if !entry.enabled {
        eprintln!("[widgets] '{}' disabled in config, skipping", entry.id);
        return None;
    }
    if entry.widget_path.is_none() {
        eprintln!("[widgets] '{}' has no widget.lua, skipping", entry.id);
        return None;
    }
    match LuaWidget::load(lua, entry, theme, x11, panel_position, menu_action) {
        Ok(w) => {
            eprintln!("[widgets] loaded Lua widget '{}'", entry.id);
            Some(Box::new(w))
        }
        Err(e) => {
            eprintln!("[widgets] failed to load Lua widget '{}': {}", entry.id, e);
            None
        }
    }
}
