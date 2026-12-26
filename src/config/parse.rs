//! Парсинг `ConfigValue` в `Config`.

use std::collections::HashMap;
use std::path::PathBuf;

use nstk::lua::ConfigValue;

use crate::config::widgets::WidgetsConfig;
use crate::config::{Config, ConfigError, PanelConfig, ThemeConfig};
use crate::panel::PanelPosition;

pub fn from_config_map(
    root: &HashMap<String, ConfigValue>,
    path: PathBuf,
) -> Result<Config, ConfigError> {
    let panel_t = root
        .get("panel")
        .and_then(|v| v.as_table())
        .ok_or_else(|| ConfigError::Invalid("missing 'panel' table".into()))?;

    let height = panel_t
        .get("height")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| ConfigError::Invalid("missing 'panel.height'".into()))? as u16;

    let position_s = panel_t
        .get("position")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ConfigError::Invalid("missing 'panel.position'".into()))?;

    let position = match position_s {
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

    let centered = panel_t.get("centered").and_then(|v| v.as_bool()).unwrap_or(false);
    let auto_hide = panel_t.get("auto_hide").and_then(|v| v.as_bool()).unwrap_or(false);
    let show_borders = panel_t.get("show_borders").and_then(|v| v.as_bool()).unwrap_or(true);
    let panel_locked = panel_t.get("panel_locked").and_then(|v| v.as_bool()).unwrap_or(true);
    let widgets_locked = panel_t.get("widgets_locked").and_then(|v| v.as_bool()).unwrap_or(true);

    let theme_t = root
        .get("theme")
        .and_then(|v| v.as_table())
        .ok_or_else(|| ConfigError::Invalid("missing 'theme' table".into()))?;

    let bg = theme_t
        .get("bg")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| ConfigError::Invalid("missing 'theme.bg'".into()))? as u32;
    let fg = theme_t
        .get("fg")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| ConfigError::Invalid("missing 'theme.fg'".into()))? as u32;
    let font_path = theme_t
        .get("font")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ConfigError::Invalid("missing 'theme.font'".into()))?
        .to_string();
    let font_size = theme_t
        .get("font_size")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| ConfigError::Invalid("missing 'theme.font_size'".into()))? as f32;

    Ok(Config {
        path,
        panel: PanelConfig {
            height,
            position,
            centered,
            auto_hide,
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
