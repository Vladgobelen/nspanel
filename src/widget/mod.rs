//! Виджет панели: тонкая обёртка над `nstk::lua::LuaWidget` и команды самой панели.

use std::cell::RefCell;
use std::collections::HashSet;
use std::os::fd::BorrowedFd;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use nstk::field::Theme;
use nstk::geometry::Rect;
use nstk::lua::{
    create_engine, set_host_prop, HostArg, HostObject, LuaWidget, ScriptEngine, SocketWriteFn,
};
use nstk::x11::X11Backend;
use nstk::Field;
use x11rb::protocol::Event;

use crate::app::geometry::position_str;
use crate::bridge::ipc::UnixStreamClient;
use crate::config::save::widget_library_dirs;
use crate::config::widgets::{ParamValue, WidgetEntry, WidgetsConfig};
use crate::config::Config;
use crate::panel::PanelPosition;

#[derive(Debug, Clone)]
pub enum PanelCommand {
    SetPanelLocked(bool),
    SetWidgetsLocked(bool),
    SetCentered(bool),
    SetAutoHide(bool),
    CreatePanel { side: String, centered: bool },
    ClosePanel,
    AddWidget(String),
    RemoveWidget(String),
    DispatchWidget { widget_id: String, msg: String },
}

pub type PanelCommandQueue = Rc<RefCell<Vec<PanelCommand>>>;

pub struct WidgetHost {
    pub engine: ScriptEngine,
    pub queue: PanelCommandQueue,
}

impl WidgetHost {
    pub fn new(widgets_dir: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        let mut search_paths: Vec<PathBuf> = vec![widgets_dir];
        if let Ok(base) = Config::base_config_dir() {
            let shared = base.join("widgets");
            if !search_paths.contains(&shared) {
                search_paths.push(shared);
            }
        }
        let path_refs: Vec<&Path> = search_paths.iter().map(PathBuf::as_path).collect();
        let engine = create_engine(&path_refs)?;
        let queue: PanelCommandQueue = Rc::new(RefCell::new(Vec::new()));

        let panel_obj = HostObject::new(&engine, "panel")?;
        {
            let q = Rc::clone(&queue);
            panel_obj.add_fn1_bool("set_locked", move |v| {
                q.borrow_mut().push(PanelCommand::SetPanelLocked(v));
            })?;
        }
        {
            let q = Rc::clone(&queue);
            panel_obj.add_fn1_bool("set_widgets_locked", move |v| {
                q.borrow_mut().push(PanelCommand::SetWidgetsLocked(v));
            })?;
        }
        {
            let q = Rc::clone(&queue);
            panel_obj.add_fn1_bool("set_centered", move |v| {
                q.borrow_mut().push(PanelCommand::SetCentered(v));
            })?;
        }
        {
            let q = Rc::clone(&queue);
            panel_obj.add_fn1_bool("set_auto_hide", move |v| {
                q.borrow_mut().push(PanelCommand::SetAutoHide(v));
            })?;
        }
        {
            let q = Rc::clone(&queue);
            panel_obj.add_fn2_str_bool("create", move |side, centered| {
                q.borrow_mut()
                    .push(PanelCommand::CreatePanel { side, centered });
            })?;
        }
        {
            let q = Rc::clone(&queue);
            panel_obj.add_fn0("close", move || {
                q.borrow_mut().push(PanelCommand::ClosePanel);
            })?;
        }
        {
            let q = Rc::clone(&queue);
            panel_obj.add_fn1_str("add_widget", move |id| {
                if !id.is_empty() {
                    q.borrow_mut().push(PanelCommand::AddWidget(id));
                }
            })?;
        }
        {
            let q = Rc::clone(&queue);
            panel_obj.add_fn1_str("remove_widget", move |id| {
                if !id.is_empty() {
                    q.borrow_mut().push(PanelCommand::RemoveWidget(id));
                }
            })?;
        }
        {
            let q = Rc::clone(&queue);
            panel_obj.add_fn2_str_str("dispatch", move |wid, msg| {
                if !wid.is_empty() {
                    q.borrow_mut()
                        .push(PanelCommand::DispatchWidget { widget_id: wid, msg });
                }
            })?;
        }
        panel_obj.add_fn_list_str("list_templates", || {
            let mut out = Vec::new();
            let mut seen = HashSet::new();
            for lib_dir in widget_library_dirs() {
                let Ok(entries) = std::fs::read_dir(&lib_dir) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() || !path.join("widget.lua").is_file() {
                        continue;
                    }
                    let dir_name = entry.file_name().to_string_lossy().to_string();
                    if dir_name == "lib" || dir_name == "menu" {
                        continue;
                    }
                    let id = WidgetsConfig::load_dir_entry(&path)
                        .map(|e| e.id)
                        .unwrap_or(dir_name);
                    if id == "0" || !seen.insert(id.clone()) {
                        continue;
                    }
                    out.push(id);
                }
            }
            out
        })?;

        Ok(Self { engine, queue })
    }

    pub fn sync_state(
        &self,
        locked: bool,
        widgets_locked: bool,
        centered: bool,
        auto_hide: bool,
        pos: PanelPosition,
        active_ids: &[&str],
    ) {
        set_host_prop(&self.engine, "panel", "locked", HostArg::Bool(locked));
        set_host_prop(
            &self.engine,
            "panel",
            "widgets_locked",
            HostArg::Bool(widgets_locked),
        );
        set_host_prop(&self.engine, "panel", "centered", HostArg::Bool(centered));
        set_host_prop(&self.engine, "panel", "auto_hide", HostArg::Bool(auto_hide));
        set_host_prop(
            &self.engine,
            "panel",
            "position",
            HostArg::Str(position_str(pos).to_string()),
        );
        set_host_prop(
            &self.engine,
            "panel",
            "active_widgets",
            HostArg::List(active_ids.iter().map(|s| (*s).to_string()).collect()),
        );
    }
}

pub struct PanelWidget {
    inner: LuaWidget,
}

impl PanelWidget {
    pub fn load(
        host: &WidgetHost,
        entry: &WidgetEntry,
        theme: &Theme,
        x11: Rc<X11Backend>,
        pos: PanelPosition,
    ) -> Option<Self> {
        if !entry.enabled {
            return None;
        }
        let path = entry.widget_path.as_deref()?;
        let icon_mode = match entry.params.get("icon_mode") {
            Some(ParamValue::Str(s)) if s == "dark" || s == "light" || s == "auto" => s.clone(),
            _ => "auto".to_string(),
        };
        let inner = LuaWidget::load(
            Rc::clone(&host.engine),
            x11,
            entry.id.clone(),
            path,
            entry.tooltip_enabled,
            icon_mode,
            &entry.hotkeys,
            theme,
            position_str(pos),
        )
        .ok()?;
        Some(Self { inner })
    }

    pub fn id(&self) -> &str {
        &self.inner.id
    }

    pub fn layer(&self) -> i32 {
        self.inner.layer()
    }

    pub fn timer_fd(&self) -> Option<BorrowedFd<'_>> {
        self.inner.timer_fd()
    }

    pub fn handle_timer(&mut self, field: &mut Field, theme: &Theme) -> bool {
        self.inner.handle_timer(field, theme)
    }

    pub fn has_open_overlay(&self) -> bool {
        self.inner.has_open_overlay()
    }

    pub fn render(&mut self, field: &mut Field, theme: &Theme) {
        self.inner.render(field, theme);
    }

    pub fn refresh_size(
        &mut self,
        field: &mut Field,
        panel_len: i32,
        thickness: u32,
        vertical: bool,
    ) -> bool {
        self.inner
            .refresh_size(field, panel_len, thickness, vertical)
    }

    pub fn set_shared_socket(&self, socket: Option<Rc<RefCell<UnixStreamClient>>>) {
        let writer: Option<SocketWriteFn> = socket.map(|s| {
            let f: SocketWriteFn =
                Rc::new(move |bytes: &[u8]| s.borrow_mut().write_all(bytes).is_ok());
            f
        });
        self.inner.set_socket_writer(writer);
    }

    pub fn on_socket_frames(
        &mut self,
        field: &mut Field,
        frames: &[Vec<u8>],
        theme: &Theme,
    ) -> bool {
        self.inner.handle_socket_frames(field, frames, theme)
    }

    pub fn handle_overlay_event(&mut self, ev: &Event, theme: &Theme) -> bool {
        self.inner.handle_overlay_x11_event(ev, theme)
    }

    pub fn handle_global_hotkey(&mut self, field: &mut Field, ev: &Event, theme: &Theme) -> bool {
        self.inner.handle_global_hotkey(field, ev, theme)
    }

    pub fn handle_click(
        &mut self,
        field: &mut Field,
        lx: i32,
        ly: i32,
        root_x: i32,
        root_y: i32,
        button: u8,
        theme: &Theme,
    ) -> bool {
        self.inner
            .handle_click(field, lx, ly, root_x, root_y, button, theme)
    }

    pub fn handle_hover(
        &mut self,
        field: &mut Field,
        host_area: Rect,
        lx: i32,
        ly: i32,
        root_x: i32,
        root_y: i32,
        show_tooltip: bool,
        theme: &Theme,
    ) -> bool {
        let changed = self.inner.handle_hover(field, lx, ly, root_x, root_y, theme);
        if show_tooltip && lx >= 0 && ly >= 0 {
            self.inner.update_tooltip(field, host_area, lx, ly, theme);
        } else {
            self.inner.hide_tooltip();
        }
        changed
    }

    pub fn handle_scroll(
        &mut self,
        field: &mut Field,
        lx: i32,
        ly: i32,
        dir: i32,
        theme: &Theme,
    ) -> bool {
        self.inner.handle_scroll(field, lx, ly, dir, theme)
    }

    pub fn handle_custom(&mut self, field: &mut Field, msg: &str, theme: &Theme) -> bool {
        self.inner.handle_custom_action(field, msg, theme)
    }

    pub fn handle_tooltip_expose(&mut self, win: u32, theme: &Theme) -> bool {
        self.inner.handle_tooltip_expose(win, theme)
    }

    pub fn render_overlay_if_dirty(&mut self, theme: &Theme) {
        self.inner.render_overlay_if_dirty(theme);
    }

    pub fn close_overlays(&mut self) {
        self.inner.close_overlay();
        self.inner.hide_tooltip();
    }

    pub fn set_panel_position(&mut self, pos: PanelPosition) {
        self.inner.set_position_str(position_str(pos));
    }

    pub fn set_host_flags(
        &self,
        panel_locked: bool,
        widgets_locked: bool,
        centered: bool,
        auto_hide: bool,
    ) {
        self.inner
            .set_host_flags(panel_locked, widgets_locked, centered);
        self.inner.set_bool_state("panel_auto_hide", auto_hide);
    }
}
