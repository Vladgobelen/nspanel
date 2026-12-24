//! Lua-виджеты (общий `Rc<Lua>` + изолированные `_ENV` на каждый виджет).

pub mod api;
pub mod field_lua;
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

use image::LuaImage;

pub use widget::LuaWidget;

/// Создать единственный на всю панель экземпляр `Rc<Lua>` и один раз
/// зарегистрировать общие API (`Color`, `json`, `field`, `slider`, `input`, `img`, `eprintln`).
pub fn create_shared_lua() -> Result<Rc<Lua>, Box<dyn std::error::Error>> {
    let lua = Rc::new(Lua::new());
    let globals = lua.globals();

    // Добавляем каталог виджетов в package.path, чтобы работал require("window_list.storage")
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

    api::install(&lua, &globals)?;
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
