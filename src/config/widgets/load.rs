//! Загрузка конфигов виджетов через `nstk::lua::eval_config_file`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use nstk::lua::{eval_config_file, ConfigValue, ScriptEngine};

use super::{ParamValue, Side, WidgetEntry, WidgetPrefs, WidgetsConfig};

impl WidgetsConfig {
    pub fn load(dir: PathBuf) -> Result<Self, std::io::Error> {
        std::fs::create_dir_all(&dir)?;
        let lua = nstk::lua::create_engine(&[])
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

        let mut entries = Vec::new();
        let mut prefs = HashMap::new();

        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let dir_name = match path.file_name().and_then(|s| s.to_str()) {
                Some(s) => s.to_string(),
                None => continue,
            };

            let config_path = path.join("config.lua");
            if !config_path.exists() {
                continue;
            }

            let widget_path = {
                let p = path.join("widget.lua");
                if p.exists() { Some(p) } else { None }
            };

            if let Ok(e) = load_one(&lua, &dir_name, &config_path, widget_path) {
                prefs.insert(e.id.clone(), e.prefs);
                entries.push(e);
            }
        }

        entries.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Self { dir, entries, prefs })
    }

    pub fn load_dir_entry(path: &Path) -> Result<WidgetEntry, Box<dyn std::error::Error>> {
        let lua = nstk::lua::create_engine(&[])?;
        let dir_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("widget");
        let config_path = path.join("config.lua");
        let widget_path = {
            let p = path.join("widget.lua");
            if p.exists() { Some(p) } else { None }
        };
        load_one(&lua, dir_name, &config_path, widget_path)
    }
}

fn default_side_for_id(id: &str) -> Side {
    match id {
        "clock" | "tray" | "volume" | "keyboard_layout" | "brightness" => Side::Right,
        _ => Side::Left,
    }
}

fn load_one(
    lua: &ScriptEngine,
    dir_name: &str,
    config_path: &Path,
    widget_path: Option<PathBuf>,
) -> Result<WidgetEntry, Box<dyn std::error::Error>> {
    let t = match eval_config_file(lua, config_path) {
        Ok(map) if !map.is_empty() => map,
        _ => {
            std::thread::sleep(Duration::from_millis(10));
            eval_config_file(lua, config_path)?
        }
    };

    let id = t
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(dir_name)
        .to_string();

    let type_name = t.get("type").and_then(|v| v.as_str()).map(String::from);
    let side = match t.get("side").and_then(|v| v.as_str()) {
        Some("right") => Side::Right,
        Some("left") => Side::Left,
        _ => default_side_for_id(&id),
    };
    let priority = t
        .get("priority")
        .and_then(|v| v.as_i64())
        .map(|n| n.max(0) as u32)
        .unwrap_or(u32::MAX);
    let prefs = WidgetPrefs { side, priority };
    let enabled = t.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
    let tooltip_enabled = t
        .get("tooltip_enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let mut hotkeys: HashMap<String, String> = HashMap::new();
    if let Some(hk_tbl) = t.get("hotkeys").and_then(|v| v.as_table()) {
        for (action, val) in hk_tbl {
            if let Some(combo) = val.as_str() {
                let c = combo.trim();
                if !action.is_empty() && !c.is_empty() {
                    hotkeys.insert(action.clone(), c.to_string());
                }
            }
        }
    }

    let mut params: HashMap<String, ParamValue> = HashMap::new();
    for (k, v) in t {
        if matches!(
            k.as_str(),
            "id" | "type" | "side" | "priority" | "enabled" | "tooltip_enabled" | "hotkeys"
        ) {
            continue;
        }
        let pv = match v {
            ConfigValue::Int(i) => Some(ParamValue::Int(i)),
            ConfigValue::Float(n) => Some(ParamValue::Float(n)),
            ConfigValue::Str(s) => Some(ParamValue::Str(s)),
            ConfigValue::Bool(b) => Some(ParamValue::Bool(b)),
            _ => None,
        };
        if let Some(pv) = pv {
            params.insert(k, pv);
        }
    }

    Ok(WidgetEntry {
        id,
        config_path: config_path.to_path_buf(),
        widget_path,
        type_name,
        prefs,
        enabled,
        tooltip_enabled,
        params,
        hotkeys,
    })
}
