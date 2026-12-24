//! Сохранение `side`/`priority` и строковых параметров виджета обратно в его `config.lua`
//! (merge, без затирания остальных полей).

use std::collections::HashMap;
use std::path::Path;

use super::{Side, WidgetPrefs, WidgetsConfig};

impl WidgetsConfig {
    pub fn save_all(
        &self,
        prefs: &HashMap<String, WidgetPrefs>,
    ) -> Result<(), std::io::Error> {
        for e in &self.entries {
            let p = match prefs.get(&e.id) {
                Some(p) => *p,
                None => continue,
            };
            let side = match p.side {
                Side::Left => "left",
                Side::Right => "right",
            };
            let src = std::fs::read_to_string(&e.config_path)?;
            let mut out = replace_key(&src, "side", &format!("\"{}\"", side));
            out = replace_key(&out, "priority", &p.priority.to_string());
            std::fs::write(&e.config_path, out)?;
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub fn save_one(
        &self,
        id: &str,
        prefs: &HashMap<String, WidgetPrefs>,
    ) -> Result<(), std::io::Error> {
        let e = match self.entries.iter().find(|e| e.id == id) {
            Some(e) => e,
            None => return Ok(()),
        };
        let p = match prefs.get(id) {
            Some(p) => *p,
            None => return Ok(()),
        };
        let side = match p.side {
            Side::Left => "left",
            Side::Right => "right",
        };
        let src = std::fs::read_to_string(&e.config_path)?;
        let mut out = replace_key(&src, "side", &format!("\"{}\"", side));
        out = replace_key(&out, "priority", &p.priority.to_string());
        std::fs::write(&e.config_path, out)?;
        Ok(())
    }
}

pub fn save_config_str(config_path: &Path, key: &str, val: &str) -> Result<(), std::io::Error> {
    let src = std::fs::read_to_string(config_path)?;
    let out = replace_key(&src, key, &format!("\"{}\"", val));
    std::fs::write(config_path, out)?;
    Ok(())
}

fn replace_key(src: &str, key: &str, value: &str) -> String {
    let needle = format!("{} =", key);
    if let Some(pos) = src.find(&needle) {
        let rest = &src[pos + needle.len()..];
        let end = rest
            .find(|c: char| c == ',' || c == '\n' || c == '}')
            .unwrap_or(rest.len());
        let value_start = pos + needle.len();
        let value_end = value_start + end;
        let mut result = String::new();
        result.push_str(&src[..value_start]);
        result.push(' ');
        result.push_str(value);
        result.push_str(&src[value_end..]);
        result
    } else if let Some(pos) = src.rfind('}') {
        let mut result = String::new();
        result.push_str(&src[..pos]);
        result.push_str(&format!("    {} = {},\n", key, value));
        result.push_str(&src[pos..]);
        result
    } else {
        src.to_string()
    }
}
