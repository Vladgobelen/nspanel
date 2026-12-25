//! Обёртка над `nstk::Hotkeys<usize>` для привязки глобальных хоткеев Lua-виджетов.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mlua::{UserData, UserDataMethods};
use nstk::x11::{Hotkeys, X11Backend};

pub struct LuaHotkeysHandle {
    pub dirty: Arc<AtomicBool>,
}

impl UserData for LuaHotkeysHandle {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("rebind", |_, this, ()| {
            this.dirty.store(true, Ordering::Relaxed);
            Ok(())
        });
    }
}

#[derive(Default)]
pub struct WidgetHotkeys {
    inner: Hotkeys<usize>,
}

impl WidgetHotkeys {
    pub fn clear(&mut self, x11: &Rc<X11Backend>) {
        let conn = x11.conn.borrow();
        self.inner.clear(&conn, x11.root);
    }

    pub fn bind_widget(
        &mut self,
        x11: &Rc<X11Backend>,
        widget_idx: usize,
        hotkeys: &HashMap<String, String>,
    ) {
        let conn = x11.conn.borrow();
        self.inner.bind_owner(&conn, x11.root, widget_idx, hotkeys);
    }

    pub fn match_event(&self, keycode: u8, state: u16) -> Option<(usize, String)> {
        self.inner.match_event(keycode, state)
    }
}
