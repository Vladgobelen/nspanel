//! Парсинг Lua-таблицы конфига в `Config` (без `widgets`).

use mlua::Table;

use crate::config::widgets::WidgetsConfig;
use crate::config::{Config, ConfigError, PanelConfig, ThemeConfig};
use crate::panel::PanelPosition;

pub fn from_lua_table(root: &Table) -> Result<Config, ConfigError> {
    let panel_t: Table = root
        .get("panel")
        .map_err(|_| ConfigError::Invalid("missing 'panel' table".into()))?;
    let height: u16 = panel_t
        .get("height")
        .map_err(|_| ConfigError::Invalid("missing 'panel.height'".into()))?;
    let position_s: String = panel_t
        .get("position")
        .map_err(|_| ConfigError::Invalid("missing 'panel.position'".into()))?;
    let position = match position_s.as_str() {
        "top" => PanelPosition::Top,
        "bottom" => PanelPosition::Bottom,
        "left" => PanelPosition::Left,
        "right" => PanelPosition::Right,
        other => {
            return Err(ConfigError::Invalid(format!(
                "panel.position must be 'top'|'bottom'|'left'|'right', got '{other}'"
            )))
        }
    };
    let show_borders: bool = panel_t.get("show_borders").unwrap_or(true);
    let panel_locked: bool = panel_t.get("panel_locked").unwrap_or(true);
    let widgets_locked: bool = panel_t.get("widgets_locked").unwrap_or(true);

    let theme_t: Table = root
        .get("theme")
        .map_err(|_| ConfigError::Invalid("missing 'theme' table".into()))?;
    let bg: u32 = theme_t
        .get("bg")
        .map_err(|_| ConfigError::Invalid("missing 'theme.bg'".into()))?;
    let fg: u32 = theme_t
        .get("fg")
        .map_err(|_| ConfigError::Invalid("missing 'theme.fg'".into()))?;
    let font_path: String = theme_t
        .get("font")
        .map_err(|_| ConfigError::Invalid("missing 'theme.font'".into()))?;
    let font_size: f32 = theme_t
        .get("font_size")
        .map_err(|_| ConfigError::Invalid("missing 'theme.font_size'".into()))?;

    Ok(Config {
        panel: PanelConfig {
            height,
            position,
            show_borders,
            panel_locked,
            widgets_locked,
        },
        theme: ThemeConfig {
            bg,
            fg,
            font_path,
            font_size,
        },
        widgets: WidgetsConfig::default(),
    })
}
