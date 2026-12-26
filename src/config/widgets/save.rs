//! Сохранение `side`/`priority` виджета обратно в его `config.lua` (атомарно через `.tmp`).

use std::collections::HashMap;
use std::path::Path;

use crate::config::lua_edit::upsert_scalar_field;

use super::{Side, WidgetPrefs, WidgetsConfig};

fn atomic_write_string(path: &Path, content: &str) -> Result<(), std::io::Error> {
    let tmp_path = path.with_extension(format!("lua.tmp.{}", std::process::id()));
    std::fs::write(&tmp_path, content)?;
    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

impl WidgetsConfig {
    pub fn save_all(
        &self,
        prefs: &HashMap<String, WidgetPrefs>,
    ) -> Result<(), std::io::Error> {
        for e in &self.entries {
            let Some(p) = prefs.get(&e.id) else {
                continue;
            };
            let side = match p.side {
                Side::Left => "left",
                Side::Right => "right",
            };
            let src = std::fs::read_to_string(&e.config_path)?;
            if src.trim().is_empty() {
                continue;
            }
            let mut out = upsert_scalar_field(&src, "side", &format!("\"{side}\""), "    ");
            out = upsert_scalar_field(&out, "priority", &p.priority.to_string(), "    ");
            atomic_write_string(&e.config_path, &out)?;
        }
        Ok(())
    }
}
