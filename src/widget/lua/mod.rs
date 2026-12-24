//! Lua-виджеты (общий `Rc<Lua>` + изолированные `_ENV` на каждый виджет).

pub mod api;
pub mod field_lua;
pub mod hotkeys;
pub mod image;
pub mod json;
pub mod size;
pub mod slider_lua;
pub mod socket;
pub mod widget;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use mlua::{Lua, Table};
use nstk::x11::X11Backend;

use image::LuaImage;

pub use widget::LuaWidget;

pub fn create_shared_lua(x11: Rc<X11Backend>) -> Result<Rc<Lua>, Box<dyn std::error::Error>> {
    let lua = Rc::new(Lua::new());
    let globals = lua.globals();

    if let Ok(pkg) = globals.get::<Table>("package") {
        let cur_path: String = pkg.get("path").unwrap_or_default();
        let cfg_base = if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            PathBuf::from(xdg).join("nspanel/widgets")
        } else {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/tmp"));
            home.join(".config/nspanel/widgets")
        };
        let extra = format!(
            "{}/?.lua;{}/?/init.lua;{}",
            cfg_base.display(),
            cfg_base.display(),
            cur_path
        );
        let _ = pkg.set("path", extra);
    }

    api::install(&lua, &globals, x11)?;
    json::install(&lua, &globals)?;
    field_lua::install(&lua, &globals)?;

    let image_loader = nstk::img::global();
    globals.set(
        "img",
        LuaImage {
            loader: Arc::clone(&image_loader),
        },
    )?;

    Ok(lua)
}
