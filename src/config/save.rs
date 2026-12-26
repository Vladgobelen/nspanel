//! Запись позиции панели, режимов центрирования/автоскрытия, создание/удаление конфигов панелей.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::lua_edit::{replace_string_field, upsert_scalar_field};
use crate::config::{Config, ConfigError};

pub fn save_panel_position(path: &Path, position: &str) -> Result<(), ConfigError> {
    let src = std::fs::read_to_string(path)?;
    let out = replace_string_field(&src, "position", position);
    std::fs::write(path, out)?;
    Ok(())
}

pub fn save_panel_centered(path: &Path, centered: bool) -> Result<(), ConfigError> {
    let src = std::fs::read_to_string(path)?;
    let out = upsert_scalar_field(
        &src,
        "centered",
        if centered { "true" } else { "false" },
        "        ",
    );
    std::fs::write(path, out)?;
    Ok(())
}

pub fn save_panel_auto_hide(path: &Path, auto_hide: bool) -> Result<(), ConfigError> {
    let src = std::fs::read_to_string(path)?;
    let out = upsert_scalar_field(
        &src,
        "auto_hide",
        if auto_hide { "true" } else { "false" },
        "        ",
    );
    std::fs::write(path, out)?;
    Ok(())
}

pub fn save_locked_state(
    path: &Path,
    panel_locked: bool,
    widgets_locked: bool,
) -> Result<(), ConfigError> {
    let src = std::fs::read_to_string(path)?;
    let mut out = upsert_scalar_field(
        &src,
        "panel_locked",
        if panel_locked { "true" } else { "false" },
        "        ",
    );
    out = upsert_scalar_field(
        &out,
        "widgets_locked",
        if widgets_locked { "true" } else { "false" },
        "        ",
    );
    std::fs::write(path, out)?;
    Ok(())
}

pub fn save_all_locked_state(
    current_path: &Path,
    panel_locked: bool,
    widgets_locked: bool,
) -> Result<(), ConfigError> {
    let _ = save_locked_state(current_path, panel_locked, widgets_locked);
    if let Ok(primary) = Config::user_config_path() {
        if primary != current_path && primary.is_file() {
            let _ = save_locked_state(&primary, panel_locked, widgets_locked);
        }
    }
    for cfg in list_secondary_instance_configs() {
        if cfg != current_path {
            let _ = save_locked_state(&cfg, panel_locked, widgets_locked);
        }
    }
    Ok(())
}

pub fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else if ty.is_file() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

pub fn widget_library_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(base) = Config::base_config_dir() {
        let d = base.join("widgets");
        if d.is_dir() {
            dirs.push(d);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(repo_root) = exe.parent().and_then(|p| p.parent()) {
            let repo_widgets = repo_root.join("ns-widgets-lua");
            if repo_widgets.is_dir() && !dirs.contains(&repo_widgets) {
                dirs.push(repo_widgets);
            }
        }
    }
    let cwd_widgets = PathBuf::from("ns-widgets-lua");
    if cwd_widgets.is_dir() && !dirs.contains(&cwd_widgets) {
        dirs.push(cwd_widgets);
    }
    dirs
}

pub fn find_widget_template_dir(widget_id: &str) -> Option<PathBuf> {
    for lib_dir in widget_library_dirs() {
        let direct = lib_dir.join(widget_id);
        if direct.join("config.lua").is_file() && direct.join("widget.lua").is_file() {
            return Some(direct);
        }
        let Ok(entries) = std::fs::read_dir(&lib_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let cfg = p.join("config.lua");
            if !cfg.is_file() || !p.join("widget.lua").is_file() {
                continue;
            }
            if let Ok(content) = std::fs::read_to_string(&cfg) {
                let needle = format!("id = \"{widget_id}\"");
                let needle_compact = format!("id=\"{widget_id}\"");
                if content.contains(&needle) || content.contains(&needle_compact) {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn create_instance_config(
    position: &str,
    centered: bool,
    panel_locked: bool,
    widgets_locked: bool,
) -> Result<PathBuf, ConfigError> {
    let base_dir = Config::base_config_dir()?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let inst_dir = base_dir.join("panels").join(format!("panel_{stamp}"));
    let widgets_dir = inst_dir.join("widgets");
    std::fs::create_dir_all(&widgets_dir)?;

    let cfg_path = inst_dir.join("config.lua");
    let mut cfg_src = replace_string_field(super::DEFAULT_CONFIG, "position", position);
    cfg_src = upsert_scalar_field(
        &cfg_src,
        "centered",
        if centered { "true" } else { "false" },
        "        ",
    );
    cfg_src = upsert_scalar_field(
        &cfg_src,
        "panel_locked",
        if panel_locked { "true" } else { "false" },
        "        ",
    );
    cfg_src = upsert_scalar_field(
        &cfg_src,
        "widgets_locked",
        if widgets_locked { "true" } else { "false" },
        "        ",
    );
    std::fs::write(&cfg_path, cfg_src)?;

    if let Some(src_menu) = find_widget_template_dir("0").or_else(|| {
        let p = base_dir.join("widgets/menu");
        if p.is_dir() { Some(p) } else { None }
    }) {
        let _ = copy_dir_recursive(&src_menu, &widgets_dir.join("menu"));
    }

    Ok(cfg_path)
}

pub fn list_secondary_instance_configs() -> Vec<PathBuf> {
    let Ok(base_dir) = Config::base_config_dir() else {
        return Vec::new();
    };
    let panels_root = base_dir.join("panels");
    let Ok(entries) = std::fs::read_dir(&panels_root) else {
        return Vec::new();
    };

    let mut configs = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let cfg = dir.join("config.lua");
        if cfg.is_file() {
            configs.push(cfg);
        }
    }
    configs.sort();
    configs
}

pub fn remove_secondary_instance_dir(config_path: &Path) {
    let Ok(base_dir) = Config::base_config_dir() else {
        return;
    };
    let panels_root = base_dir.join("panels");
    let target_dir = config_path
        .parent()
        .map(Path::to_path_buf)
        .or_else(|| std::env::var_os("NSPANEL_CONFIG").and_then(|p| PathBuf::from(p).parent().map(Path::to_path_buf)));

    if let Some(inst_dir) = target_dir {
        if inst_dir.starts_with(&panels_root) && inst_dir != panels_root {
            let _ = std::fs::remove_dir_all(&inst_dir);
            let _ = std::fs::remove_dir(&panels_root);
        }
    }
}
