//! Запись позиции панели и флагов блокировки обратно в `config.lua`
//! (merge, без затирания остальных полей).

use crate::config::{Config, ConfigError};

pub fn save_panel_position(position: &str) -> Result<(), ConfigError> {
    let path = Config::user_config_path()?;
    let src = std::fs::read_to_string(&path)?;
    let out = replace_panel_position(&src, position);
    std::fs::write(&path, out)?;
    Ok(())
}

pub fn save_locked_state(panel_locked: bool, widgets_locked: bool) -> Result<(), ConfigError> {
    let path = Config::user_config_path()?;
    let src = std::fs::read_to_string(&path)?;
    let mut out = replace_bool(&src, "panel_locked", panel_locked);
    out = replace_bool(&out, "widgets_locked", widgets_locked);
    std::fs::write(&path, out)?;
    Ok(())
}

fn replace_panel_position(src: &str, new_position: &str) -> String {
    let needle = "position =";
    if let Some(pos) = src.find(needle) {
        let rest = &src[pos + needle.len()..];
        if let Some(q1) = rest.find('"') {
            if let Some(q2_rel) = rest[q1 + 1..].find('"') {
                let q2 = q1 + 1 + q2_rel;
                let value_start = pos + needle.len() + q1;
                let value_end = pos + needle.len() + q2 + 1;
                let mut result = String::new();
                result.push_str(&src[..value_start]);
                result.push('"');
                result.push_str(new_position);
                result.push('"');
                result.push_str(&src[value_end..]);
                return result;
            }
        }
    }
    src.to_string()
}

fn replace_bool(src: &str, key: &str, value: bool) -> String {
    let needle = format!("{} =", key);
    let new_val = if value { "true" } else { "false" };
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
        result.push_str(new_val);
        result.push_str(&src[value_end..]);
        result
    } else {
        if let Some(pos) = src.rfind('}') {
            let mut result = String::new();
            result.push_str(&src[..pos]);
            result.push_str(&format!("        {} = {},\n", key, new_val));
            result.push_str(&src[pos..]);
            result
        } else {
            src.to_string()
        }
    }
}