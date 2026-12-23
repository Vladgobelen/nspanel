//! Общие утилиты Lua-слоя.

use mlua::Value;

use crate::widget::Action;

/// Lua-таблица `{type="log"|"run"|"custom", ...}` → `Action`.
pub fn lua_value_to_action(v: &Value) -> Action {
    let t = match v {
        Value::Table(t) => t,
        _ => return Action::None,
    };
    let kind: String = t.get("type").unwrap_or_default();
    match kind.as_str() {
        "log" => Action::Log(t.get::<String>("msg").unwrap_or_default()),
        "run" => Action::RunCommand(t.get::<String>("cmd").unwrap_or_default()),
        "custom" => Action::Custom(t.get::<String>("msg").unwrap_or_default()),
        _ => Action::None,
    }
}