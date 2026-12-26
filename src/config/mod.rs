pub mod lua_edit;
pub mod parse;
pub mod save;
pub mod widgets;

use std::path::{Path, PathBuf};

use nstk::lua::eval_config_file;

use crate::config::widgets::WidgetsConfig;
use crate::panel::PanelPosition;

const DEFAULT_CONFIG: &str = include_str!("default.lua");

#[derive(Debug, Clone)]
pub struct Config {
    pub path: PathBuf,
    pub panel: PanelConfig,
    pub theme: ThemeConfig,
    pub widgets: WidgetsConfig,
}

#[derive(Debug, Clone)]
pub struct PanelConfig {
    pub height: u16,
    pub position: PanelPosition,
    pub centered: bool,
    pub auto_hide: bool,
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

#[derive(Debug)]
pub enum ConfigError {
    Io(std::io::Error),
    Invalid(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Io(e) => write!(f, "io error: {e}"),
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

impl Config {
    pub fn load_default() -> Result<Self, ConfigError> {
        if let Ok(p) = std::env::var("NSPANEL_CONFIG") {
            let path = PathBuf::from(p);
            if path.exists() {
                return Self::load(&path);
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
        Self::load(&user_path)
    }

    pub fn base_config_dir() -> Result<PathBuf, ConfigError> {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return Ok(Path::new(&xdg).join("nspanel"));
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            return Ok(Path::new(&home).join(".config/nspanel"));
        }
        Err(ConfigError::Invalid(
            "cannot determine config path: neither XDG_CONFIG_HOME nor HOME is set".into(),
        ))
    }

    pub fn user_config_path() -> Result<PathBuf, ConfigError> {
        Ok(Self::base_config_dir()?.join("config.lua"))
    }

    fn create_user_config(path: &Path) -> Result<(), ConfigError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, DEFAULT_CONFIG)?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let lua = nstk::lua::create_engine(&[])
            .map_err(|e| ConfigError::Invalid(format!("lua init error: {e}")))?;
        let map = eval_config_file(&lua, path)
            .map_err(|e| ConfigError::Invalid(format!("config eval error: {e}")))?;
        let mut cfg = parse::from_config_map(&map, path.to_path_buf())?;

        let dir = path
            .parent()
            .map(|p| p.join("widgets"))
            .unwrap_or_else(|| PathBuf::from("widgets"));

        cfg.widgets = WidgetsConfig::load(dir)?;
        Ok(cfg)
    }

    pub fn save_panel_position(&self, position: &str) -> Result<(), ConfigError> {
        save::save_panel_position(&self.path, position)
    }

    pub fn save_panel_centered(&self, centered: bool) -> Result<(), ConfigError> {
        save::save_panel_centered(&self.path, centered)
    }

    pub fn save_panel_auto_hide(&self, auto_hide: bool) -> Result<(), ConfigError> {
        save::save_panel_auto_hide(&self.path, auto_hide)
    }

    pub fn remove_if_secondary(&self) {
        save::remove_secondary_instance_dir(&self.path);
    }
}
