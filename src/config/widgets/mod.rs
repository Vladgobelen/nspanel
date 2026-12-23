//! Конфиг виджетов: папка `widgets/<dir>/` рядом с `config.lua`.
//!
//! В каждой папке:
//! - `config.lua` (обязательно) — таблица: `id`, `type`, `side`,
//!   `priority`, `enabled`, `tooltip_enabled`, `layer`, `alpha`,
//!   `size_mode`, `length`, `margin`, плюс любые параметры виджета
//!   (`format`, `text`, `font_size`, ...).
//! - `widget.lua` (опционально) — код Lua-виджета.
//!
//! ## `id` — из `config.lua`
//!
//! `id` виджета — **свойство виджета**, задаётся в `config.lua`:
//! ```lua
//! return { id = "0", type = "lua", ... }
//! ```
//!
//! Если `id` в `config.lua` нет — fallback на имя папки (обратная
//! совместимость). Панель грузит виджеты **по порядку `id`**
//! (лексикографически): `"0"`, `"1"`, `"clock"`, `"menu"`, ...
//!
//! ## Файлы
//!
//! - `load.rs` — `WidgetsConfig::load`, `load_one`: чтение папки и
//!   парсинг `config.lua` в `WidgetEntry`. `id` — из `config.lua`
//!   (fallback — имя папки). Сортировка `entries` — по `id`.
//! - `save.rs` — `save_all`, `save_one`, `replace_key`: запись
//!   `side`/`priority` обратно в `config.lua` merge'ом (не затирая
//!   остальные поля).
//! - `mod.rs` — структуры (`WidgetsConfig`, `WidgetEntry`,
//!   `WidgetPrefs`, `Side`, `ParamValue`).
//!
//! `side`/`priority` сохраняются после drag виджета (см.
//! `panel/drag.rs::place_widget_at` → `config.widgets.save_all`).

pub mod load;
pub mod save;

use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy)]
pub struct WidgetPrefs {
    pub side: Side,
    pub priority: u32,
}

/// Один виджет из папки `widgets/<dir>/`.
///
/// `id` — из `config.lua` (`return { id = "0", ... }`). Если `id`
/// не задан — fallback на имя папки (`<dir>`). Панель грузит виджеты
/// по порядку `id`.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct WidgetEntry {
    /// `id` виджета. Из `config.lua` (`id = "0"`), fallback — имя
    /// папки. Используется в `Widget::id()`, `prefs` (ключ),
    /// `index_of`, `set_socket_for`, `notify_socket_ready`.
    pub id: String,
    /// Путь к `config.lua` (обязательно).
    pub config_path: PathBuf,
    /// Путь к `widget.lua` (опционально).
    pub widget_path: Option<PathBuf>,
    /// `type` из `config.lua` (например, "lua").
    pub type_name: Option<String>,
    /// `side`/`priority` из `config.lua` (по умолчанию left/MAX).
    /// Ключ `prefs` — `id` (из `config.lua`).
    pub prefs: WidgetPrefs,
    /// Включён ли виджет. Если `false` — `factory` его пропускает.
    pub enabled: bool,
    /// Показывать ли тултип. Если `false` — панель не зовёт
    /// `Widget::tooltip` у этого виджета.
    pub tooltip_enabled: bool,
    /// Сырая таблица параметров из `config.lua` (всё, кроме
    /// служебных: `id`, `type`, `side`, `priority`, `enabled`,
    /// `tooltip_enabled`).
    pub params: HashMap<String, ParamValue>,
}

/// Значения параметров виджета, прочитанные из `config.lua`.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum ParamValue {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
}

#[derive(Debug, Clone, Default)]
pub struct WidgetsConfig {
    /// Папка `widgets/` рядом с `config.lua`.
    #[allow(dead_code)]
    pub dir: PathBuf,
    /// Все виджеты, найденные в `dir`, отсортированные по `id`
    /// (лексикографически). Панель грузит их в этом порядке.
    pub entries: Vec<WidgetEntry>,
    /// Только `side`/`priority` по `id` (для `Panel::apply_prefs`).
    pub prefs: HashMap<String, WidgetPrefs>,
}