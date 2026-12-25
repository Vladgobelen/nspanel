//! Общие утилиты построчного обновления ключей в Lua-конфигах без повреждения комментариев.

pub fn find_active_key_offset(line: &str, needle: &str) -> Option<usize> {
    let code_part = line.split("--").next().unwrap_or("");
    let pos = code_part.find(needle)?;
    let before = code_part[..pos].chars().last();
    if before.map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false) {
        return None;
    }
    Some(pos)
}

pub fn replace_string_field(src: &str, key: &str, new_val: &str) -> String {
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

pub fn upsert_scalar_field(src: &str, key: &str, value: &str, indent: &str) -> String {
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
            inserted.push_str(&format!("{indent}{key} = {value},\n"));
            inserted.push_str(&out[pos..]);
            return inserted;
        }
    }
    out
}
