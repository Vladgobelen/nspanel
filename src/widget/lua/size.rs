//! `size:set_length(n)` — изменить длину виджета вдоль панели.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mlua::{UserData, UserDataMethods};

pub struct LuaSize {
    pub length: Rc<Cell<Option<u32>>>,
    pub dirty: Arc<AtomicBool>,
    #[allow(dead_code)]
    pub widget_id: String,
}

impl UserData for LuaSize {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("set_length", |_, this, n: u32| {
            this.length.set(Some(n));
            this.dirty.store(true, Ordering::Relaxed);
            Ok(())
        });
    }
}
