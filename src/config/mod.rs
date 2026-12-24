pub mod parse;
pub mod save;
pub mod widgets;

use std::path::{Path, PathBuf};

use mlua::{Lua, Table};

use crate::config::widgets::WidgetsConfig;
use crate::panel::PanelPosition;

const DEFAULT_CONFIG: &str = include_str!("default.lua");

#[derive(Debug, Clone)]
pub struct Config {
    pub panel: PanelConfig,
    pub theme: ThemeConfig,
    #[allow(dead_code)]
    pub modules: Vec<String>,
    #[allow(dead_code)]
    pub bindings: BindingsConfig,
    #[allow(dead_code)]
    pub menu_items: Vec<MenuItemConfig>,
    pub widgets: WidgetsConfig,
}

#[derive(Debug, Clone)]
pub struct PanelConfig {
    pub height: u16,
    pub position: PanelPosition,
    pub show_borders: bool,
    pub panel_locked: bool,
    pub widgets_locked: bool,
}

#[derive(Debug, Clone)]
pub struct ThemeConfig {
    pub bg: u32,
    pub fg: u32,
    pub font_path: String,
    pub font_size: f32,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct BindingsConfig {
    pub right_click_panel: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct MenuItemConfig {
    pub id: String,
    pub label: String,
    pub action: MenuItemAction,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum MenuItemAction {
    Run(String),
    Log(String),
    Quit,
}

#[derive(Debug)]
pub enum ConfigError {
    Io(std::io::Error),
    Lua(mlua::Error),
    Invalid(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Io(e) => write!(f, "io error: {e}"),
            ConfigError::Lua(e) => write!(f, "lua error: {e}"),
            ConfigError::Invalid(s) => write!(f, "invalid config: {s}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<std::io::Error> for ConfigError {
    fn from(e: std::io::Error) -> Self {
        ConfigError::Io(e)
    }
}

impl From<mlua::Error> for ConfigError {
    fn from(e: mlua::Error) -> Self {
        ConfigError::Lua(e)
    }
}

impl Config {
    pub fn load_default(lua: &Lua) -> Result<Self, ConfigError> {
        if let Ok(p) = std::env::var("NSPANEL_CONFIG") {
            let path = PathBuf::from(p);
            if path.exists() {
                return Self::load(lua, &path);
            }
            return Err(ConfigError::Invalid(format!(
                "NSPANEL_CONFIG points to non-existent file: {}",
                path.display()
            )));
        }

        let user_path = Self::user_config_path()?;
        if !user_path.exists() {
            Self::create_user_config(&user_path)?;
        }
        Self::load(lua, &user_path)
    }

    pub fn user_config_path() -> Result<PathBuf, ConfigError> {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return Ok(Path::new(&xdg).join("nspanel/config.lua"));
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            return Ok(Path::new(&home).join(".config/nspanel/config.lua"));
        }
        Err(ConfigError::Invalid(
            "cannot determine config path: neither XDG_CONFIG_HOME nor HOME is set".into(),
        ))
    }

    fn create_user_config(path: &Path) -> Result<(), ConfigError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, DEFAULT_CONFIG)?;
        eprintln!("[config] created default config at {}", path.display());
        Ok(())
    }

    pub fn load(lua: &Lua, path: &Path) -> Result<Self, ConfigError> {
        let env = lua.create_table()?;
        let meta = lua.create_table()?;
        meta.set("__index", lua.globals())?;
        env.set_metatable(Some(meta))?;

        let chunk = lua.load(path).set_environment(env).into_function()?;
        let table: Table = chunk.call(())?;
        let mut cfg = parse::from_lua_table(&table)?;

        let dir = path
            .parent()
            .map(|p| p.join("widgets"))
            .unwrap_or_else(|| PathBuf::from("widgets"));

        cfg.widgets = WidgetsConfig::load(lua, dir)?;

        Ok(cfg)
    }

    pub fn save_panel_position(&self, position: &str) -> Result<(), ConfigError> {
        save::save_panel_position(position)
    }

    pub fn save_locked_state(
        &self,
        panel_locked: bool,
        widgets_locked: bool,
    ) -> Result<(), ConfigError> {
        save::save_locked_state(panel_locked, widgets_locked)
    }
}
