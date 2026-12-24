//! Конфиг виджетов: папка `widgets/<dir>/` рядом с `config.lua`.
//!
//! В каждой папке:
//! - `config.lua` (обязательно) — таблица: `id`, `type`, `side`,
//!   `priority`, `enabled`, `tooltip_enabled`, `layer`, `alpha`,
//!   `size_mode`, `length`, `margin`, `icon_mode`, плюс любые параметры виджета
//!   (`format`, `text`, `font_size`, ...).
//! - `widget.lua` (опционально) — код Lua-виджета.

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
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct WidgetEntry {
    pub id: String,
    pub config_path: PathBuf,
    pub widget_path: Option<PathBuf>,
    pub type_name: Option<String>,
    pub prefs: WidgetPrefs,
    pub enabled: bool,
    pub tooltip_enabled: bool,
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
    #[allow(dead_code)]
    pub dir: PathBuf,
    pub entries: Vec<WidgetEntry>,
    pub prefs: HashMap<String, WidgetPrefs>,
}
