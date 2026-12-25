//! Lua-виджеты панели поверх единого движка `nstk::lua`.

pub mod api;
pub mod hotkeys;
pub mod size;
pub mod socket;
pub mod widget;

use std::path::PathBuf;
use std::rc::Rc;

use mlua::Lua;
use nstk::x11::X11Backend;

pub use widget::LuaWidget;

pub fn create_shared_lua(x11: Rc<X11Backend>) -> Result<Rc<Lua>, Box<dyn std::error::Error>> {
    let cfg_base = if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        PathBuf::from(xdg).join("nspanel/widgets")
    } else {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        home.join(".config/nspanel/widgets")
    };

    let lua = nstk::lua::create_engine(&[cfg_base.as_path()])?;
    let globals = lua.globals();
    api::install(&lua, &globals, x11)?;
    Ok(lua)
}
