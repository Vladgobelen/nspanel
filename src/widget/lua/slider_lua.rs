//! `slider { ... }` — декларативный слайдер из Lua.
//!
//! Возвращает таблицу-описание. В отличие от `field {}`, это не
//! `Field`-дерево, а отдельный элемент: `LuaWidget::render_field`
//! увидит `__slider = true` и создаст/обновит `nstk::slider::Slider`
//! как дочерний `Field` (через `Slider::into_field()`).
//!
//! В Lua:
//! ```lua
//! return slider {
//!     x = 0, y = 0, w = 28, h = 120,
//!     min = 0, max = 100, value = state.volume, step = 5,
//!     orientation = "vertical",   -- "vertical" | "horizontal"
//!     fill = Color.rgb(0x80, 0x80, 0x80),
//!     on_change = function(v) state.volume = v; return true end,
//!     on_release = function(v) eprintln("applied", v); return true end,
//! }
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Function, Lua, Table};

use nstk::color::Color;
use nstk::slider::{Orientation, Slider, SliderStyle};

pub fn install(lua: &Lua, globals: &Table) -> mlua::Result<()> {
    let f = lua.create_function(|_, t: Table| {
        t.set("__slider", true)?;
        Ok(t)
    })?;
    globals.set("slider", f)?;
    Ok(())
}

/// Собрать `nstk::slider::Slider` из Lua-таблицы.
///
/// Колбэки `on_change`/`on_release` вызываются из Rust-слайдера;
/// они замыкают `Rc<Lua>` + `state`, чтобы писать в состояние виджета.
pub fn build_slider(
    t: &Table,
    lua: &Rc<Lua>,
    state: &Table,
) -> Option<Slider> {
    let x: i32 = t.get("x").unwrap_or(0);
    let y: i32 = t.get("y").unwrap_or(0);
    let w: i32 = t.get("w").unwrap_or(28);
    let h: i32 = t.get("h").unwrap_or(120);
    let min: f64 = t.get("min").unwrap_or(0.0);
    let max: f64 = t.get("max").unwrap_or(100.0);
    let value: f64 = t.get("value").unwrap_or(min);
    let step: f64 = t.get("step").unwrap_or(1.0);
    let orient_s: String = t
        .get("orientation")
        .unwrap_or_else(|_| "vertical".into());
    let orientation = if orient_s == "horizontal" {
        Orientation::Horizontal
    } else {
        Orientation::Vertical
    };

    let fill: Color = match t.get::<u32>("fill") {
        Ok(c) => Color(c),
        Err(_) => Color::rgb(0x80, 0x80, 0x80),
    };

    let mut slider = Slider::new(
        x, y, w, h, min, max, value, step, orientation,
        SliderStyle { fill, ..Default::default() },
    );

    if let Ok(cb) = t.get::<Function>("on_change") {
        let cb = Rc::new(RefCell::new(cb));
        let st = state.clone();
        let lua = Rc::clone(lua);
        slider.set_on_change(move |v| {
            let _ = lua;
            let _ = cb.borrow().call::<()>((&st, v));
        });
    }

    if let Ok(cb) = t.get::<Function>("on_release") {
        let cb = Rc::new(RefCell::new(cb));
        let st = state.clone();
        let lua = Rc::clone(lua);
        slider.set_on_release(move |v| {
            let _ = lua;
            let _ = cb.borrow().call::<()>((&st, v));
        });
    }

    Some(slider)
}