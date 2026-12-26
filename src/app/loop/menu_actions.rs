//! Выполнение команд `PanelCommand` для самой панели.

use std::rc::Rc;

use nstk::field::Invalidate;
use nstk::Field;

use crate::app::runtime::Runtime;
use crate::app::setup::spawn_detached_panel;
use crate::bridge::ipc::build_frame;
use crate::config::save::{
    copy_dir_recursive, create_instance_config, find_widget_template_dir, save_all_locked_state,
};
use crate::config::widgets::WidgetsConfig;
use crate::widget::{PanelCommand, PanelWidget};

pub fn flush_panel_commands(rt: &mut Runtime) {
    loop {
        let cmds: Vec<PanelCommand> = std::mem::take(&mut *rt.host.queue.borrow_mut());
        if cmds.is_empty() {
            break;
        }
        for cmd in cmds {
            match cmd {
                PanelCommand::SetPanelLocked(locked) => {
                    rt.apply_lock_state(locked, rt.widgets_locked);
                    let _ = save_all_locked_state(
                        &rt.config.path,
                        rt.panel_locked,
                        rt.widgets_locked,
                    );
                    rt.publish_lock_atoms();
                }
                PanelCommand::SetWidgetsLocked(locked) => {
                    rt.apply_lock_state(rt.panel_locked, locked);
                    let _ = save_all_locked_state(
                        &rt.config.path,
                        rt.panel_locked,
                        rt.widgets_locked,
                    );
                    rt.publish_lock_atoms();
                }
                PanelCommand::SetCentered(centered) => {
                    if rt.panel_centered == centered {
                        continue;
                    }
                    if !rt.panel_centered {
                        let prefs = rt.panel.prefs_for_current();
                        rt.panel.prefs = prefs;
                    }
                    rt.panel_centered = centered;
                    rt.panel.sync_flags(
                        rt.panel_locked,
                        rt.widgets_locked,
                        rt.panel_centered,
                        rt.auto_hide,
                    );
                    let _ = rt.config.save_panel_centered(rt.panel_centered);

                    rt.sync_panel_window_geometry();
                    let prefs_snapshot = rt.panel.prefs.clone();
                    rt.panel.apply_prefs(&prefs_snapshot);
                    rt.panel.refresh_sizes();
                    rt.sync_panel_window_geometry();
                    rt.panel.reflow();
                    rt.panel.rerender_all(&rt.theme);
                    rt.panel.root.invalidate(Invalidate::Recursive);
                    if !rt.panel_hidden {
                        rt.panel.render(&rt.theme);
                    }
                    rt.panel.root.clear_dirty();
                    rt.sync_host_state();
                }
                PanelCommand::SetAutoHide(enabled) => {
                    rt.set_auto_hide(enabled);
                }
                PanelCommand::CreatePanel { side, centered } => {
                    if let Ok(cfg_path) = create_instance_config(
                        &side,
                        centered,
                        rt.panel_locked,
                        rt.widgets_locked,
                    ) {
                        if let Ok(exe) = std::env::current_exe() {
                            spawn_detached_panel(&exe, &cfg_path);
                        }
                    }
                }
                PanelCommand::ClosePanel => {
                    rt.panel.close_all_overlays();
                    rt.edge_sensor.hide();
                    let _ = rt.panel.root.clear_strut();
                    let _ = rt.panel.root.hide();
                    {
                        let conn = rt.x11.conn.borrow();
                        let _ = x11rb::connection::Connection::flush(&*conn);
                    }
                    rt.config.remove_if_secondary();
                    std::process::exit(0);
                }
                PanelCommand::AddWidget(widget_id) => {
                    add_widget_to_panel(rt, &widget_id);
                }
                PanelCommand::RemoveWidget(widget_id) => {
                    remove_widget_from_panel(rt, &widget_id);
                }
                PanelCommand::DispatchWidget { widget_id, msg } => {
                    if let Some(idx) = rt.panel.index_of(&widget_id) {
                        let field = &mut rt.panel.root.children[rt.panel.panel_idx].children[idx];
                        if rt.panel.widgets[idx].handle_custom(field, &msg, &rt.theme) {
                            field.invalidate(Invalidate::Recursive);
                            rt.panel.root.mark_dirty();
                        }
                        if rt.panel.refresh_sizes() {
                            if rt.panel_centered {
                                rt.sync_panel_window_geometry();
                                rt.panel.reflow();
                            }
                            rt.panel.rerender_all(&rt.theme);
                        }
                        if !rt.panel_hidden {
                            rt.panel.render(&rt.theme);
                        }
                        rt.panel.root.clear_dirty();
                    }
                }
            }
        }
    }
}

fn add_widget_to_panel(rt: &mut Runtime, widget_id: &str) {
    if rt.panel.index_of(widget_id).is_some() {
        return;
    }

    let Some(src_dir) = find_widget_template_dir(widget_id) else {
        return;
    };

    let dir_name = src_dir
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_else(|| widget_id.into());
    let dst_dir = rt.config.widgets.dir.join(dir_name);

    if !dst_dir.exists() && copy_dir_recursive(&src_dir, &dst_dir).is_err() {
        return;
    }

    let Ok(entry) = WidgetsConfig::load_dir_entry(&dst_dir) else {
        return;
    };

    let Some(mut w) = PanelWidget::load(
        &rt.host,
        &entry,
        &rt.theme,
        Rc::clone(&rt.x11),
        rt.panel.position,
    ) else {
        return;
    };

    w.set_host_flags(
        rt.panel_locked,
        rt.widgets_locked,
        rt.panel_centered,
        rt.auto_hide,
    );
    w.set_shared_socket(rt.shared_socket.as_ref().map(Rc::clone));

    let mut field = Field::new(0, 0, 1, 1);
    w.render(&mut field, &rt.theme);

    field.set_draggable(true);
    field.set_drag_button(1);
    if rt.widgets_locked {
        field.lock_drag();
    } else {
        field.unlock_drag();
    }

    rt.config.widgets.prefs.insert(entry.id.clone(), entry.prefs);
    rt.config.widgets.entries.push(entry);

    rt.panel.add_widget(w, field);
    let all_prefs = rt.config.widgets.prefs.clone();
    rt.panel.apply_prefs(&all_prefs);
    rt.panel.refresh_sizes();

    if rt.panel_centered {
        rt.sync_panel_window_geometry();
    }
    rt.panel.reflow();
    rt.panel.rerender_all(&rt.theme);
    rt.panel.root.invalidate(Invalidate::Recursive);
    if !rt.panel_hidden {
        rt.panel.render(&rt.theme);
    }
    rt.panel.root.clear_dirty();

    rt.sync_host_state();

    if let Some(ref sock) = rt.shared_socket {
        if let Ok(frame) = build_frame(br#"{"type":"request"}"#) {
            let _ = sock.borrow_mut().write_all(&frame);
        }
    }
}

fn remove_widget_from_panel(rt: &mut Runtime, widget_id: &str) {
    if widget_id == "0" {
        return;
    }
    let Some(idx) = rt.panel.index_of(widget_id) else {
        return;
    };

    rt.panel.remove_widget_at(idx);
    rt.config.widgets.prefs.remove(widget_id);

    if let Some(pos) = rt.config.widgets.entries.iter().position(|e| e.id == widget_id) {
        let entry = rt.config.widgets.entries.remove(pos);
        if let Some(w_dir) = entry.config_path.parent() {
            if w_dir.starts_with(&rt.config.widgets.dir) && w_dir != rt.config.widgets.dir {
                let _ = std::fs::remove_dir_all(w_dir);
            }
        }
    }

    let all_prefs = rt.config.widgets.prefs.clone();
    rt.panel.apply_prefs(&all_prefs);
    rt.panel.refresh_sizes();
    if rt.panel_centered {
        rt.sync_panel_window_geometry();
    }
    rt.panel.reflow();
    rt.panel.rerender_all(&rt.theme);
    rt.panel.root.invalidate(Invalidate::Recursive);
    if !rt.panel_hidden {
        rt.panel.render(&rt.theme);
    }
    rt.panel.root.clear_dirty();

    rt.sync_host_state();
}
