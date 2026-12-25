//! `LuaWidget`: модель Lua-виджета с изолированным `_ENV` из `nstk::lua`.

pub mod adapter;
pub mod events;
pub mod popup;
pub mod render;
pub mod size;
pub mod socket;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use mlua::{Lua, Table, Value};

use nstk::field::Theme;
use nstk::lua::{create_isolated_env, load_chunk_isolated};
use nstk::popup_menu::PopupStyle;
use nstk::x11::X11Backend;
use nstk::Field;

use crate::app::runtime::MenuAction;
use crate::bridge::ipc::UnixStreamClient;
use crate::config::widgets::{ParamValue, WidgetEntry};
use crate::panel::PanelPosition;

use super::hotkeys::LuaHotkeysHandle;
use super::size::LuaSize;
use super::socket::LuaSocket;

pub struct LuaWidget {
    pub id: String,
    pub widget_dir: PathBuf,
    pub icon_mode: String,
    pub last_panel_bg: u32,
    pub lua: Rc<Lua>,
    pub env: Table,
    pub api: Table,
    pub state: Table,
    pub socket: Option<Rc<RefCell<UnixStreamClient>>>,
    pub incoming_frames: Rc<RefCell<Vec<Vec<u8>>>>,
    pub length: Rc<Cell<Option<u32>>>,
    pub relayout_dirty: Arc<AtomicBool>,
    pub hotkeys_dirty: Arc<AtomicBool>,
    pub tooltip_enabled: bool,
    pub errors: u32,
    pub disabled: bool,
    pub x11: Rc<X11Backend>,
    pub panel_position: PanelPosition,
    pub menu_action: Rc<RefCell<MenuAction>>,
    pub popup_style: PopupStyle,
    pub initial_hotkeys: HashMap<String, String>,
}

fn is_dark_argb(argb: u32) -> bool {
    let r = ((argb >> 16) & 0xFF) as f32;
    let g = ((argb >> 8) & 0xFF) as f32;
    let b = (argb & 0xFF) as f32;
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    luma < 128.0
}

impl LuaWidget {
    pub fn load(
        lua: Rc<Lua>,
        entry: &WidgetEntry,
        theme: &Theme,
        x11: Rc<X11Backend>,
        panel_position: PanelPosition,
        menu_action: Rc<RefCell<MenuAction>>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let path = entry
            .widget_path
            .as_deref()
            .ok_or("missing widget.lua path")?;

        let env = create_isolated_env(&lua)?;
        let length = Rc::new(Cell::new(None));
        let relayout_dirty = Arc::new(AtomicBool::new(false));
        let hotkeys_dirty = Arc::new(AtomicBool::new(false));
        let incoming_frames = Rc::new(RefCell::new(Vec::new()));

        env.set(
            "size",
            LuaSize {
                length: Rc::clone(&length),
                dirty: Arc::clone(&relayout_dirty),
                widget_id: entry.id.clone(),
            },
        )?;
        env.set(
            "hotkeys_ctrl",
            LuaHotkeysHandle {
                dirty: Arc::clone(&hotkeys_dirty),
            },
        )?;
        env.set("socket", Value::Nil)?;

        let widget_dir = path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));

        let icon_mode = match entry.params.get("icon_mode") {
            Some(ParamValue::Str(s)) if s == "dark" || s == "light" || s == "auto" => s.clone(),
            _ => "auto".to_string(),
        };

        let api_val = load_chunk_isolated(&lua, path, &entry.id, env.clone())?;
        let Value::Table(api) = api_val else {
            return Err("widget.lua must return a table".into());
        };
        let state = lua.create_table()?;
        state.set("socket", Value::Nil)?;

        let pos_str = match panel_position {
            PanelPosition::Top => "top",
            PanelPosition::Bottom => "bottom",
            PanelPosition::Left => "left",
            PanelPosition::Right => "right",
        };
        state.set("panel_position", pos_str)?;
        state.set("widget_dir", widget_dir.to_string_lossy().as_ref())?;
        state.set("widget_id", entry.id.as_str())?;

        if let Ok(hk_tbl) = lua.create_table() {
            for (k, v) in &entry.hotkeys {
                let _ = hk_tbl.set(k.as_str(), v.as_str());
            }
            let _ = state.set("hotkeys", hk_tbl);
        }

        if let Ok(init_theme) = lua.create_table() {
            let _ = init_theme.set("panel_bg", theme.bg.0);
            let _ = init_theme.set("panel_fg", theme.fg.0);
            let _ = state.set("theme", init_theme);
        }

        let widget = Self {
            id: entry.id.clone(),
            widget_dir,
            icon_mode,
            last_panel_bg: theme.bg.0,
            lua,
            env,
            api,
            state,
            socket: None,
            incoming_frames,
            length,
            relayout_dirty,
            hotkeys_dirty,
            tooltip_enabled: entry.tooltip_enabled,
            errors: 0,
            disabled: false,
            x11,
            panel_position,
            menu_action,
            popup_style: PopupStyle::default(),
            initial_hotkeys: entry.hotkeys.clone(),
        };
        widget.sync_widget_icon();
        widget.sync_length_from_api();
        Ok(widget)
    }

    pub fn current_hotkeys(&self) -> HashMap<String, String> {
        let mut out = HashMap::new();
        if let Ok(tbl) = self.state.get::<Table>("hotkeys") {
            for pair in tbl.pairs::<String, String>() {
                if let Ok((k, v)) = pair {
                    let c = v.trim();
                    if !k.is_empty() && !c.is_empty() {
                        out.insert(k, c.to_string());
                    }
                }
            }
            return out;
        }
        out.extend(self.initial_hotkeys.clone());
        out
    }

    pub fn update_env_socket(&self) {
        if let Some(ref s) = self.socket {
            let _ = self.env.set(
                "socket",
                LuaSocket {
                    widget_id: self.id.clone(),
                    stream: Rc::clone(s),
                    incoming: Rc::clone(&self.incoming_frames),
                },
            );
            let _ = self.state.set(
                "socket",
                LuaSocket {
                    widget_id: self.id.clone(),
                    stream: Rc::clone(s),
                    incoming: Rc::clone(&self.incoming_frames),
                },
            );
        } else {
            let _ = self.env.set("socket", Value::Nil);
            let _ = self.state.set("socket", Value::Nil);
        }
    }

    pub fn sync_widget_icon(&self) {
        let mode = self
            .state
            .get::<String>("icon_mode")
            .unwrap_or_else(|_| self.icon_mode.clone());
        let dark = is_dark_argb(self.last_panel_bg);
        let _ = self.state.set("is_dark_theme", dark);
        let _ = self.state.set("icon_mode", mode.as_str());
        let default_icon = self.widget_dir.join("icon.png");
        if default_icon.is_file() {
            let _ = self
                .state
                .set("widget_icon", default_icon.to_string_lossy().as_ref());
        } else {
            let _ = self.state.set("widget_icon", Value::Nil);
        }
    }

    pub fn apply_de_theme(
        &mut self,
        theme_json: &serde_json::Value,
        popup_style: PopupStyle,
        field: &mut Field,
    ) {
        self.popup_style = popup_style;

        if let Ok(tbl) = self.lua.create_table() {
            if let Some(obj) = theme_json.as_object() {
                if let Some(p) = obj.get("panel_bg").and_then(|v| v.as_u64()) {
                    self.last_panel_bg = p as u32;
                } else if let Some(b) = obj.get("button_bg").and_then(|v| v.as_u64()) {
                    self.last_panel_bg = b as u32;
                }

                for (k, v) in obj {
                    match v {
                        serde_json::Value::Bool(b) => {
                            let _ = tbl.set(k.as_str(), *b);
                        }
                        serde_json::Value::Number(n) => {
                            if let Some(u) = n.as_u64() {
                                let _ = tbl.set(k.as_str(), u as u32);
                            } else if let Some(i) = n.as_i64() {
                                let _ = tbl.set(k.as_str(), i);
                            }
                        }
                        serde_json::Value::String(s) => {
                            let _ = tbl.set(k.as_str(), s.as_str());
                        }
                        _ => {}
                    }
                }
            }
            let _ = self.state.set("theme", tbl);
        }

        self.sync_widget_icon();
        self.render_field(field);
    }

    pub(crate) fn sync_screen_coords(
        &self,
        field: &Field,
        root_x: i32,
        root_y: i32,
        local_x: i32,
        local_y: i32,
    ) {
        let (sw, sh) = self.x11.screen_size();
        let wx = root_x - local_x;
        let wy = root_y - local_y;
        let _ = self.state.set("screen_x", wx);
        let _ = self.state.set("screen_y", wy);
        let _ = self.state.set("screen_w", field.w);
        let _ = self.state.set("screen_h", field.h);
        let _ = self.state.set("screen_total_w", sw as i32);
        let _ = self.state.set("screen_total_h", sh as i32);
    }

    pub(crate) fn mark_error(&mut self) {
        self.errors += 1;
        if self.errors >= 3 && !self.disabled {
            self.disabled = true;
            self.socket = None;
            self.update_env_socket();
            eprintln!(
                "[lua] widget '{}' disabled after {} errors",
                self.id, self.errors
            );
        }
    }

    pub(crate) fn mark_ok(&mut self) {
        self.errors = 0;
    }
}
