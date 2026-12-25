//! Сохранение `side`/`priority` виджета обратно в его `config.lua`.

use std::collections::HashMap;

use crate::config::lua_edit::upsert_scalar_field;

use super::{Side, WidgetPrefs, WidgetsConfig};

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
            let mut out = upsert_scalar_field(&src, "side", &format!("\"{side}\""), "    ");
            out = upsert_scalar_field(&out, "priority", &p.priority.to_string(), "    ");
            std::fs::write(&e.config_path, out)?;
        }
        Ok(())
    }
}
