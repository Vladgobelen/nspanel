//! `img:load(path, size)` — загрузка PNG с ресайзом.
//!
//! Тонкая обёртка над `nstk::img::ImageLoader`: декод/ресайз/кеш — в `nstk`.

use std::path::Path;
use std::sync::Arc;

use mlua::{UserData, UserDataMethods, Value};

use nstk::img::{Filter, ImageLoader};

pub struct LuaImage {
    pub loader: Arc<ImageLoader>,
}

impl UserData for LuaImage {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        // img:load(path, size[, filter]) -> Lua-таблица ARGB u32 | nil
        methods.add_method(
            "load",
            |lua, this, (path, size, filter): (String, u32, Option<String>)| {
                let path = Path::new(&path);
                let filter = filter
                    .as_deref()
                    .map(Filter::from_str)
                    .unwrap_or(Filter::Bilinear);

                match this.loader.load(path, size, filter) {
                    Some(pixels) => {
                        let t = lua.create_table()?;
                        for (i, &px) in pixels.iter().enumerate() {
                            t.set(i + 1, px)?;
                        }
                        Ok(Value::Table(t))
                    }
                    None => Ok(Value::Nil),
                }
            },
        );
    }
}