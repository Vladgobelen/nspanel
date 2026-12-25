//! `Runtime` — всё, что живёт через весь poll-цикл.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use mlua::{Lua, RegistryKey, Table};
use nstk::field::{Invalidate, Theme};
use nstk::lua::sync_popup_from_table;
use nstk::popup_menu::{PopupMenu, PopupStyle};
use nstk::popup_window::PopupWindowStyle;
use nstk::x11::X11Backend;
use nstk::{Color, PopupWindow, Rect, Tooltip, TooltipStyle};

use crate::config::Config;
use crate::panel::{Panel, PanelPosition};
use crate::widget::lua::hotkeys::WidgetHotkeys;

#[derive(Default)]
pub struct MenuAction {
    pub toggle_panel_lock: bool,
    pub toggle_widgets_lock: bool,
    pub custom_action: Option<(String, String)>,
}

/// Открытый попап: либо контекстное меню (`PopupMenu`), либо окно (`PopupWindow`) с опциональной Lua-спецификацией.
pub enum Popup {
    Menu(PopupMenu),
    Window(PopupWindow, Option<(RegistryKey, RegistryKey)>),
}

pub struct Runtime {
    pub lua: Rc<Lua>,
    pub x11: Rc<X11Backend>,
    pub panel: Panel,
    pub hotkeys: WidgetHotkeys,
    pub popup: Option<Popup>,
    pub tooltip: Option<Tooltip>,
    pub tooltip_target: Option<(usize, Rect)>,
    pub menu_action: Rc<RefCell<MenuAction>>,
    pub config: Config,
    pub theme: Theme,
    pub popup_style: PopupStyle,
    pub tooltip_style: TooltipStyle,
    pub position: PanelPosition,
    pub panel_locked: bool,
    pub widgets_locked: bool,
    pub screen_w: i32,
    pub screen_h: i32,
    pub bridge_path: PathBuf,
}

impl Runtime {
    pub fn rebind_all_hotkeys(&mut self) {
        self.hotkeys.clear(&self.x11);
        for idx in 0..self.panel.widgets.len() {
            let hks = self.panel.widgets[idx].hotkeys();
            if !hks.is_empty() {
                self.hotkeys.bind_widget(&self.x11, idx, &hks);
            }
        }
    }

    pub fn apply_de_theme_json(&mut self, data: &serde_json::Value) {
        let panel_bg = data.get("panel_bg").and_then(|v| v.as_u64()).unwrap_or(0xFF202020) as u32;
        let panel_fg = data.get("panel_fg").and_then(|v| v.as_u64()).unwrap_or(0xFFFFFFFF) as u32;
        let button_hover = data.get("button_hover").and_then(|v| v.as_u64()).unwrap_or(0xFF3E4A68) as u32;
        let button_pressed = data.get("button_pressed").and_then(|v| v.as_u64()).unwrap_or(0xFF323C56) as u32;
        let accent = data.get("accent").and_then(|v| v.as_u64()).unwrap_or(0xFF6888C0) as u32;
        let border = data.get("border").and_then(|v| v.as_u64()).unwrap_or(0xFF4A4E5E) as u32;
        let popup_bg = data
            .get("popup_bg")
            .and_then(|v| v.as_u64())
            .unwrap_or(panel_bg as u64) as u32;

        self.theme.bg = Color(panel_bg);
        self.theme.fg = Color(panel_fg);

        self.popup_style.bg = Color(popup_bg);
        self.popup_style.bg_hover = Color(button_hover);
        self.popup_style.bg_pressed = Color(button_pressed);
        self.popup_style.border = Color(border);
        self.popup_style.border_hover = Color(accent);
        self.popup_style.text_color = Color(panel_fg);

        self.tooltip_style.bg = Color(popup_bg);
        self.tooltip_style.border = Color(border);
        self.tooltip_style.text_color = Color(panel_fg);
        if let Some(tt) = self.tooltip.as_mut() {
            tt.set_style(self.tooltip_style);
        }

        self.panel.root.set_bg(Some(Color(panel_bg)));
        self.panel.panel_field_mut().set_bg(Some(Color(panel_bg)));
        self.panel.set_de_theme(data, self.popup_style);
        self.panel.root.invalidate(Invalidate::Recursive);
        self.panel.render(&self.theme);
        self.panel.root.clear_dirty();

        if let Some(Popup::Window(win, spec_opt)) = self.popup.as_mut() {
            win.set_style(PopupWindowStyle {
                bg: self.popup_style.bg,
                border: self.popup_style.border,
                border_width: self.popup_style.border_width,
                radius: (6, 6, 6, 6),
            });
            if let Some((tbl_key, state_key)) = spec_opt {
                if let (Ok(tbl), Ok(st)) = (
                    self.lua.registry_value::<Table>(tbl_key),
                    self.lua.registry_value::<Table>(state_key),
                ) {
                    if let Ok(on_th) = tbl.get::<mlua::Function>("on_theme_changed") {
                        let _ = on_th.call::<()>(&st);
                    }
                    sync_popup_from_table(&tbl, &mut win.field, Some(&st));
                }
            }
            win.field.invalidate(Invalidate::Recursive);
            win.render_if_dirty(&self.theme);
        }
    }
}
