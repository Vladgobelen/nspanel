//! Загрузка виджетов: чтение папки `widgets/` и парсинг `config.lua`
//! каждого виджета в `WidgetEntry` с использованием общего `mlua::Lua`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mlua::{Lua, Table};

use super::{ParamValue, Side, WidgetEntry, WidgetPrefs, WidgetsConfig};

impl WidgetsConfig {
    pub fn load(lua: &Lua, dir: PathBuf) -> Result<Self, std::io::Error> {
        std::fs::create_dir_all(&dir)?;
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
                eprintln!(
                    "[config] widget '{}' has no config.lua, skipping",
                    dir_name
                );
                continue;
            }

            let widget_path = {
                let p = path.join("widget.lua");
                if p.exists() { Some(p) } else { None }
            };

            match load_one(lua, &dir_name, &config_path, widget_path) {
                Ok(e) => {
                    prefs.insert(e.id.clone(), e.prefs);
                    entries.push(e);
                }
                Err(e) => {
                    eprintln!(
                        "[config] failed to load widget '{}': {}",
                        dir_name, e
                    );
                }
            }
        }

        entries.sort_by(|a, b| a.id.cmp(&b.id));

        Ok(Self { dir, entries, prefs })
    }
}

fn load_one(
    lua: &Lua,
    dir_name: &str,
    config_path: &Path,
    widget_path: Option<PathBuf>,
) -> Result<WidgetEntry, mlua::Error> {
    let env = lua.create_table()?;
    let meta = lua.create_table()?;
    meta.set("__index", lua.globals())?;
    env.set_metatable(Some(meta))?;

    let chunk = lua.load(config_path).set_environment(env).into_function()?;
    let t: Table = chunk.call(())?;

    let id: String = match t.get::<String>("id") {
        Ok(s) if !s.is_empty() => s,
        _ => dir_name.to_string(),
    };

    let type_name: Option<String> = t.get("type").ok();
    let side_s: String = t.get("side").unwrap_or_else(|_| "left".into());
    let side = match side_s.as_str() {
        "right" => Side::Right,
        _ => Side::Left,
    };
    let priority: u32 = t.get("priority").unwrap_or(u32::MAX);
    let prefs = WidgetPrefs { side, priority };
    let enabled: bool = t.get("enabled").unwrap_or(true);
    let tooltip_enabled: bool = t.get("tooltip_enabled").unwrap_or(true);

    let mut hotkeys: HashMap<String, String> = HashMap::new();
    if let Ok(hk_tbl) = t.get::<Table>("hotkeys") {
        for pair in hk_tbl.pairs::<String, String>() {
            if let Ok((action, combo)) = pair {
                let c = combo.trim();
                if !action.is_empty() && !c.is_empty() {
                    hotkeys.insert(action, c.to_string());
                }
            }
        }
    }

    let mut params: HashMap<String, ParamValue> = HashMap::new();
    for pair in t.pairs::<String, mlua::Value>() {
        let (k, v) = pair?;
        if k == "id"
            || k == "type"
            || k == "side"
            || k == "priority"
            || k == "enabled"
            || k == "tooltip_enabled"
            || k == "hotkeys"
        {
            continue;
        }
        let pv = match v {
            mlua::Value::Integer(i) => Some(ParamValue::Int(i)),
            mlua::Value::Number(n) => Some(ParamValue::Float(n)),
            mlua::Value::String(s) => {
                Some(ParamValue::Str(s.to_str().map(|x| x.to_string()).unwrap_or_default()))
            }
            mlua::Value::Boolean(b) => Some(ParamValue::Bool(b)),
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
