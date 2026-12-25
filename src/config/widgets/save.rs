//! Сохранение `side`/`priority` виджета обратно в его `config.lua`
//! (построчный merge без повреждения комментариев).

use std::collections::HashMap;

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

fn find_active_key_offset(line: &str, needle: &str) -> Option<usize> {
    let code_part = line.split("--").next().unwrap_or("");
    let pos = code_part.find(needle)?;
    let before = code_part[..pos].chars().last();
    if before.map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false) {
        return None;
    }
    Some(pos)
}

fn replace_key(src: &str, key: &str, value: &str) -> String {
    let needle = format!("{key} =");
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
                updated.push_str(value);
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
            inserted.push_str(&format!("    {key} = {value},\n"));
            inserted.push_str(&out[pos..]);
            return inserted;
        }
    }
    out
}
