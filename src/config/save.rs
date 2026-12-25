//! Запись позиции панели и флагов блокировки обратно в `config.lua`
//! (построчный merge без повреждения комментариев).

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
    let mut out = replace_bool_field(&src, "panel_locked", panel_locked);
    out = replace_bool_field(&out, "widgets_locked", widgets_locked);
    std::fs::write(&path, out)?;
    Ok(())
}

fn find_active_key_offset(line: &str, needle: &str) -> Option<usize> {
    let code_part = line.split("--").next().unwrap_or("");
    let pos = code_part.find(needle)?;
    let before = code_part[..pos].chars().last();
    if before.map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false) {
        return None;
    }
    Some(pos)
}

fn replace_string_field(src: &str, key: &str, new_val: &str) -> String {
    let needle = format!("{key} =");
    let mut lines: Vec<String> = Vec::new();
    for line in src.lines() {
        if let Some(pos) = find_active_key_offset(line, &needle) {
            let rest = &line[pos + needle.len()..];
            if let Some(q1) = rest.find('"') {
                if let Some(q2_rel) = rest[q1 + 1..].find('"') {
                    let q2 = q1 + 1 + q2_rel;
                    let start = pos + needle.len() + q1;
                    let end = pos + needle.len() + q2 + 1;
                    let mut updated = String::new();
                    updated.push_str(&line[..start]);
                    updated.push('"');
                    updated.push_str(new_val);
                    updated.push('"');
                    updated.push_str(&line[end..]);
                    lines.push(updated);
                    continue;
                }
            }
        }
        lines.push(line.to_string());
    }
    let mut out = lines.join("\n");
    if src.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn replace_bool_field(src: &str, key: &str, value: bool) -> String {
    let needle = format!("{key} =");
    let new_val = if value { "true" } else { "false" };
    let mut replaced = false;
    let mut lines: Vec<String> = Vec::new();

    for line in src.lines() {
        if !replaced {
            if let Some(pos) = find_active_key_offset(line, &needle) {
                let rest = &line[pos + needle.len()..];
                let end = rest
                    .find(|c: char| c == ',' || c == '}' || c == '-')
                    .unwrap_or(rest.len());
                let start = pos + needle.len();
                let mut updated = String::new();
                updated.push_str(&line[..start]);
                updated.push(' ');
                updated.push_str(new_val);
                updated.push_str(&rest[end..]);
                lines.push(updated);
                replaced = true;
                continue;
            }
        }
        lines.push(line.to_string());
    }

    let mut out = lines.join("\n");
    if src.ends_with('\n') {
        out.push('\n');
    }
    if !replaced {
        if let Some(pos) = out.rfind('}') {
            let mut inserted = String::new();
            inserted.push_str(&out[..pos]);
            inserted.push_str(&format!("        {key} = {new_val},\n"));
            inserted.push_str(&out[pos..]);
            return inserted;
        }
    }
    out
}
