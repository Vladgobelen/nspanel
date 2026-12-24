//! `field { ... }` — декларативное описание `Field` из Lua.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Function, Lua, Table};

use nstk::color::Color;
use nstk::field::{Field, Invalidate, TextAnchor};
use nstk::x11::X11Backend;

use super::slider_lua::build_slider;

pub fn install(lua: &Lua, globals: &Table) -> mlua::Result<()> {
    let f = lua.create_function(|_, t: Table| {
        t.set("__field", true)?;
        Ok(t)
    })?;
    globals.set("field", f)?;
    Ok(())
}

fn apply_border_radius(t: &Table, field: &mut Field) {
    if let Ok(rt) = t.get::<Table>("border_radius") {
        let tl: i32 = rt.get("tl").unwrap_or(0);
        let tr: i32 = rt.get("tr").unwrap_or(0);
        let br: i32 = rt.get("br").unwrap_or(0);
        let bl: i32 = rt.get("bl").unwrap_or(0);
        field.set_border_radius_each(tl.max(0), tr.max(0), br.max(0), bl.max(0));
    } else if let Ok(r) = t.get::<i32>("border_radius") {
        field.set_border_radius(r);
    }
}

pub fn apply_table_to_field(
    t: &Table,
    field: &mut Field,
    lua: &Rc<Lua>,
    state: &Table,
    _x11: Option<&Rc<X11Backend>>,
) {
    if let Ok(Some(v)) = t.get::<Option<bool>>("visible") {
        field.set_visible(v);
    }
    if let Ok(Some(c)) = t.get::<Option<bool>>("closes_popup") {
        field.set_closes_popup(c);
    }
    if let Ok(layer) = t.get::<i32>("layer") {
        field.set_layer(layer.clamp(0, 255) as u8);
    }
    if let Ok(alpha) = t.get::<f32>("alpha") {
        field.set_alpha(alpha);
    }
    if let Ok(Some(iso)) = t.get::<Option<bool>>("alpha_isolate") {
        field.set_alpha_isolate(iso);
    }
    if let Ok(Some(v)) = t.get::<Option<bool>>("clamp_to_screen") {
        field.set_clamp_to_screen(v);
    }
    if let Ok(bg) = t.get::<u32>("bg") {
        field.set_bg(Some(Color(bg)));
    } else if t.get::<bool>("bg").is_ok() {
        field.set_bg(None);
    }
    if let Ok(bg) = t.get::<u32>("bg_hover") {
        field.set_bg_hover(Some(Color(bg)));
    }
    if let Ok(bg) = t.get::<u32>("bg_pressed") {
        field.set_bg_pressed(Some(Color(bg)));
    }
    if let Ok(border) = t.get::<u32>("border") {
        field.set_border(Some(Color(border)));
    }
    if let Ok(bw) = t.get::<i32>("border_width") {
        field.set_border_width(bw);
    }
    apply_border_radius(t, field);
    if let Ok(bh) = t.get::<u32>("border_hover") {
        field.set_border_hover(Some(Color(bh)));
    }
    if let Ok(bp) = t.get::<u32>("border_pressed") {
        field.set_border_pressed(Some(Color(bp)));
    }
    if let Ok(text) = t.get::<String>("text") {
        field.set_text(text);
    } else if t.get::<bool>("text").is_ok() {
        field.clear_text();
    }
    if let Ok(size) = t.get::<f32>("text_size") {
        field.set_text_size(size);
    }
    if let Ok(color) = t.get::<u32>("text_color") {
        field.set_text_color(Color(color));
    }
    if let Ok(anchor) = t.get::<String>("text_anchor") {
        let a = match anchor.as_str() {
            "topleft" => TextAnchor::TopLeft { padding: 4 },
            "centertop" => TextAnchor::CenterTop { padding: 4 },
            "centerbottom" => TextAnchor::CenterBottom { padding: 4 },
            "center" => TextAnchor::Center { padding: 4 },
            _ => TextAnchor::TopLeft { padding: 4 },
        };
        field.set_text_anchor(a);
    }
    if let Ok(fit) = t.get::<bool>("text_fit") {
        if fit {
            let pad: i32 = t.get("text_fit_padding").unwrap_or(2);
            field.set_text_fit(pad);
        }
    }
    if let Ok(one_line) = t.get::<bool>("text_one_line") {
        field.set_text_one_line(one_line);
    }
    if let Ok(img_t) = t.get::<Table>("image") {
        let iw: i32 = img_t.get("w").unwrap_or(0);
        let ih: i32 = img_t.get("h").unwrap_or(0);
        if iw > 0 && ih > 0 {
            if let Ok(pixels_t) = img_t.get::<Table>("pixels") {
                let pixels: Vec<u32> = pixels_t
                    .sequence_values::<u32>()
                    .flatten()
                    .collect();
                if pixels.len() >= (iw * ih) as usize {
                    field.set_image(iw, ih, pixels);
                }
            }
        }
    }
    if let Ok(f) = t.get::<Function>("on_click") {
        let f = Rc::new(RefCell::new(f));
        let state = state.clone();
        let lua = Rc::clone(lua);
        field.set_on_click(move |_field, x, y, button| {
            let _ = lua;
            if let Err(e) = f.borrow().call::<()>((&state, x, y, button)) {
                eprintln!("[lua] field on_click error: {e}");
            }
        });
    }
    if let Ok(x) = t.get::<i32>("x") {
        if let Ok(y) = t.get::<i32>("y") {
            field.set_position(x, y);
        }
    }
    if let Ok(w) = t.get::<i32>("w") {
        if let Ok(h) = t.get::<i32>("h") {
            field.set_size(w, h);
        }
    }
    if let Ok(children_t) = t.get::<Table>("children") {
        apply_children(children_t, field, lua, state);
    }
}

/// Синхронизировать открытый попап из обновлённой Lua-таблицы.
pub fn sync_popup_from_table(t: &Table, popup: &mut Field, lua: &Rc<Lua>, state: &Table) {
    if let (Ok(w), Ok(h)) = (t.get::<i32>("w"), t.get::<i32>("h")) {
        if w > 0 && h > 0 && (popup.w != w || popup.h != h) {
            popup.set_size(w, h);
        }
    }

    let Ok(children_t) = t.get::<Table>("children") else {
        return;
    };
    let n = children_t.raw_len();
    let existing = popup.child_count();
    let common = n.min(existing);

    for i in 0..common {
        let Ok(child_t) = children_t.get::<Table>(i + 1) else {
            continue;
        };
        if child_t.get::<bool>("__input").unwrap_or(false) {
            continue;
        }
        if child_t.get::<bool>("__slider").unwrap_or(false) {
            if let Some(child) = popup.child_mut(i) {
                let cur_v = child_t.get::<f64>("value").unwrap_or(0.0);
                let prev_v = child_t.get::<f64>("_synced_value").unwrap_or(f64::NAN);
                eprintln!(
                    "[HK-DEBUG] slider[{}] pressed={} cur_v={} prev_v={}",
                    i,
                    child.is_pressed(),
                    cur_v,
                    prev_v
                );
                if !child.is_pressed() {
                    if (cur_v - prev_v).abs() > f64::EPSILON {
                        let _ = child_t.set("_synced_value", cur_v);
                        if let Some(s) = build_slider(&child_t, lua, state) {
                            *child = s.into_field();
                            eprintln!("[HK-DEBUG] slider[{}] rebuilt with value={}", i, cur_v);
                        }
                    }
                }
            }
            continue;
        }
        if let Some(child) = popup.child_mut(i) {
            apply_table_to_field(&child_t, child, lua, state, None);
        }
    }
}

fn apply_children(children_t: Table, field: &mut Field, lua: &Rc<Lua>, state: &Table) {
    let n = children_t.raw_len();
    let existing = field.child_count();

    let common = n.min(existing);
    for i in 0..common {
        let child_t: Table = match children_t.get(i + 1) {
            Ok(t) => t,
            Err(_) => continue,
        };
        if let Some(child) = field.child_mut(i) {
            apply_table_to_field(&child_t, child, lua, state, None);
        }
    }

    if n > existing {
        for i in existing..n {
            let child_t: Table = match children_t.get(i + 1) {
                Ok(t) => t,
                Err(_) => continue,
            };
            let mut child = Field::new(0, 0, 1, 1);
            apply_table_to_field(&child_t, &mut child, lua, state, None);
            field.add_child(child);
        }
        field.invalidate(Invalidate::Recursive);
    }

    if n < existing {
        for _ in n..existing {
            field.remove_child(n);
        }
        field.invalidate(Invalidate::Recursive);
    }
}
