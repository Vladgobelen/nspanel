//! Запись позиции панели и флагов блокировки обратно в `config.lua`.

use crate::config::lua_edit::{replace_string_field, upsert_scalar_field};
use crate::config::{Config, ConfigError};

pub fn save_panel_position(position: &str) -> Result<(), ConfigError> {
    let path = Config::user_config_path()?;
    let src = std::fs::read_to_string(&path)?;
    let out = replace_string_field(&src, "position", position);
    std::fs::write(&path, out)?;
    Ok(())
}

pub fn save_locked_state(panel_locked: bool, widgets_locked: bool) -> Result<(), ConfigError> {
    let path = Config::user_config_path()?;
    let src = std::fs::read_to_string(&path)?;
    let mut out = upsert_scalar_field(
        &src,
        "panel_locked",
        if panel_locked { "true" } else { "false" },
        "        ",
    );
    out = upsert_scalar_field(
        &out,
        "widgets_locked",
        if widgets_locked { "true" } else { "false" },
        "        ",
    );
    std::fs::write(&path, out)?;
    Ok(())
}
