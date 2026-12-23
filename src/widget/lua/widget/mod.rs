//! `LuaWidget`: модель Lua-виджета.

pub mod adapter;
pub mod events;
pub mod popup;
pub mod render;
pub mod size;
pub mod socket;
pub mod timer;

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use mlua::{Lua, Table};

use nstk::field::Theme;
use nstk::img::ImageLoader;
use nstk::x11::X11Backend;
use nstk::{Field, Timer};

use crate::app::runtime::MenuAction;
use crate::bridge::ipc::UnixStreamClient;
use crate::panel::PanelPosition;

use super::api;
use super::field_lua::install as install_field;
use super::image::LuaImage;
use super::json;

pub struct LuaWidget {
    pub id: String,
    pub lua: Rc<Lua>,
    pub api: Table,
    pub state: Table,
    pub socket: Option<Rc<RefCell<UnixStreamClient>>>,
    pub length: Rc<Cell<Option<u32>>>,
    pub relayout_dirty: Arc<AtomicBool>,
    pub tooltip_enabled: bool,
    pub errors: u32,
    pub disabled: bool,
    pub timer: Option<Timer>,
    pub x11: Rc<X11Backend>,
    pub panel_position: PanelPosition,
    pub menu_action: Rc<RefCell<MenuAction>>,
    pub image_loader: Arc<ImageLoader>,
}

impl LuaWidget {
    pub fn load(
        id: String,
        path: &Path,
        tooltip_enabled: bool,
        _theme: &Theme,
        x11: Rc<X11Backend>,
        panel_position: PanelPosition,
        menu_action: Rc<RefCell<MenuAction>>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let lua = Rc::new(Lua::new());
        let globals = lua.globals();

        api::install(&lua, &globals)?;
        json::install(&lua, &globals)?;
        install_field(&lua, &globals)?;

        let image_loader = nstk::img::global();
        let _ = globals.set(
            "img",
            LuaImage {
                loader: Arc::clone(&image_loader),
            },
        );

        let chunk = lua.load(path).into_function()?;
        let api: Table = chunk.call(())?;
        let state = lua.create_table()?;

        let pos_str = match panel_position {
            PanelPosition::Top => "top",
            PanelPosition::Bottom => "bottom",
            PanelPosition::Left => "left",
            PanelPosition::Right => "right",
        };
        state.set("panel_position", pos_str)?;

        let mut widget = Self {
            id,
            lua,
            api,
            state,
            socket: None,
            length: Rc::new(Cell::new(None)),
            relayout_dirty: Arc::new(AtomicBool::new(false)),
            tooltip_enabled,
            errors: 0,
            disabled: false,
            timer: None,
            x11,
            panel_position,
            menu_action,
            image_loader,
        };
        widget.sync_length_from_api();
        widget.setup_timer();
        Ok(widget)
    }

    pub(crate) fn sync_screen_coords(&self, field: &Field, root_x: i32, root_y: i32, local_x: i32, local_y: i32) {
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
