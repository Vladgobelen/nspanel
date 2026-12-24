//! Парсинг, регистрация (`XGrabKey`) и захват глобальных горячих клавиш для Lua-виджетов.

use std::collections::HashMap;
use std::rc::Rc;

use nstk::x11::X11Backend;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, Keysym, ModMask};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrabbedHotkey {
    pub widget_idx: usize,
    pub keycode: u8,
    pub mods: u16,
}

#[derive(Default)]
pub struct WidgetHotkeys {
    bindings: Vec<(GrabbedHotkey, String)>,
}

/// Запрещаем любые одиночные клавиши без Ctrl/Alt/Super (кроме аппаратных XF86*).
pub fn is_safe_hotkey(mods: u16, key_name: &str) -> bool {
    if mods != 0 {
        return true;
    }
    key_name.starts_with("XF86")
}

impl WidgetHotkeys {
    pub fn clear(&mut self, x11: &Rc<X11Backend>) {
        if self.bindings.is_empty() {
            return;
        }
        let conn = x11.conn.borrow();
        let extra_masks = [
            0u16,
            u16::from(ModMask::M2),
            u16::from(ModMask::LOCK),
            u16::from(ModMask::M2 | ModMask::LOCK),
        ];
        for (hk, _) in self.bindings.drain(..) {
            for &extra in &extra_masks {
                let _ = conn.ungrab_key(hk.keycode, x11.root, ModMask::from(hk.mods | extra));
            }
        }
        let _ = conn.flush();
    }

    pub fn bind_widget(
        &mut self,
        x11: &Rc<X11Backend>,
        widget_idx: usize,
        hotkeys: &HashMap<String, String>,
    ) {
        self.unbind_widget(x11, widget_idx);
        let conn = x11.conn.borrow();
        let extra_masks = [
            0u16,
            u16::from(ModMask::M2),
            u16::from(ModMask::LOCK),
            u16::from(ModMask::M2 | ModMask::LOCK),
        ];

        for (action, combo) in hotkeys {
            let Some((keycode, mods)) = parse_combo_to_x11(&conn, combo) else {
                eprintln!("[hotkeys] ignored unsafe or unknown combo '{}' for '{}'", combo, action);
                continue;
            };

            let mut grabbed_ok = false;
            for &extra in &extra_masks {
                if let Ok(cookie) = conn.grab_key(
                    false,
                    x11.root,
                    ModMask::from(mods | extra),
                    keycode,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                ) {
                    if cookie.check().is_ok() {
                        grabbed_ok = true;
                    }
                }
            }

            if !grabbed_ok {
                eprintln!(
                    "[hotkeys] CONFLICT: combo '{}' (keycode={}) already grabbed by another app!",
                    combo, keycode
                );
                continue;
            }

            eprintln!(
                "[hotkeys] registered '{}' -> {} (keycode={}, mods=0x{:x})",
                action, combo, keycode, mods
            );
            self.bindings.push((
                GrabbedHotkey {
                    widget_idx,
                    keycode,
                    mods,
                },
                action.clone(),
            ));
        }
        let _ = conn.flush();
    }

    pub fn unbind_widget(&mut self, x11: &Rc<X11Backend>, widget_idx: usize) {
        let conn = x11.conn.borrow();
        let extra_masks = [
            0u16,
            u16::from(ModMask::M2),
            u16::from(ModMask::LOCK),
            u16::from(ModMask::M2 | ModMask::LOCK),
        ];
        self.bindings.retain(|(hk, _)| {
            if hk.widget_idx == widget_idx {
                for &extra in &extra_masks {
                    let _ = conn.ungrab_key(hk.keycode, x11.root, ModMask::from(hk.mods | extra));
                }
                false
            } else {
                true
            }
        });
        let _ = conn.flush();
    }

    pub fn match_event(&self, keycode: u8, state: u16) -> Option<(usize, String)> {
        let clean_state = normalize_mods(state);
        for (hk, action) in &self.bindings {
            if hk.keycode == keycode && hk.mods == clean_state {
                return Some((hk.widget_idx, action.clone()));
            }
        }
        None
    }
}

pub fn normalize_mods(state: u16) -> u16 {
    let allowed = u16::from(ModMask::SHIFT | ModMask::CONTROL | ModMask::M1 | ModMask::M4);
    state & allowed
}

pub fn format_combo(
    conn: &x11rb::rust_connection::RustConnection,
    keycode: u8,
    state: u16,
) -> Option<String> {
    let mods = normalize_mods(state);
    let key_name = keycode_to_name(conn, keycode)?;
    if !is_safe_hotkey(mods, &key_name) {
        return None;
    }
    let mut parts = Vec::new();
    if (mods & u16::from(ModMask::CONTROL)) != 0 {
        parts.push("Ctrl".to_string());
    }
    if (mods & u16::from(ModMask::M1)) != 0 {
        parts.push("Alt".to_string());
    }
    if (mods & u16::from(ModMask::M4)) != 0 {
        parts.push("Super".to_string());
    }
    if (mods & u16::from(ModMask::SHIFT)) != 0 {
        parts.push("Shift".to_string());
    }
    parts.push(key_name);
    Some(parts.join("+"))
}

fn parse_combo_to_x11(
    conn: &x11rb::rust_connection::RustConnection,
    combo: &str,
) -> Option<(u8, u16)> {
    let mut mods: u16 = 0;
    let mut key_part: Option<&str> = None;

    for raw_tok in combo.split('+') {
        let tok = raw_tok.trim();
        if tok.is_empty() {
            continue;
        }
        match tok.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= u16::from(ModMask::CONTROL),
            "alt" | "mod1" => mods |= u16::from(ModMask::M1),
            "shift" => mods |= u16::from(ModMask::SHIFT),
            "super" | "win" | "mod4" => mods |= u16::from(ModMask::M4),
            _ => key_part = Some(tok),
        }
    }

    let key_str = key_part?;
    let keysym = name_to_keysym(key_str)?;
    let canon_name = keysym_to_name(keysym)?;
    if !is_safe_hotkey(mods, &canon_name) {
        return None;
    }
    let keycode = find_keycode_for_keysym(conn, keysym)?;
    Some((keycode, mods))
}

fn find_keycode_for_keysym(
    conn: &x11rb::rust_connection::RustConnection,
    target: Keysym,
) -> Option<u8> {
    let setup = conn.setup();
    let min_kc = setup.min_keycode;
    let max_kc = setup.max_keycode;
    if max_kc < min_kc {
        return None;
    }
    let reply = conn
        .get_keyboard_mapping(min_kc, max_kc - min_kc + 1)
        .ok()?
        .reply()
        .ok()?;
    let syms_per_kc = reply.keysyms_per_keycode as usize;
    if syms_per_kc == 0 {
        return None;
    }
    for (idx, chunk) in reply.keysyms.chunks(syms_per_kc).enumerate() {
        if chunk.contains(&target) {
            return Some(min_kc + idx as u8);
        }
    }
    None
}

fn keycode_to_name(
    conn: &x11rb::rust_connection::RustConnection,
    keycode: u8,
) -> Option<String> {
    let setup = conn.setup();
    if keycode < setup.min_keycode || keycode > setup.max_keycode {
        return None;
    }
    let reply = conn.get_keyboard_mapping(keycode, 1).ok()?.reply().ok()?;
    for &sym in &reply.keysyms {
        if sym == 0 {
            continue;
        }
        if matches!(sym, 0xFFE1..=0xFFEE | 0xFE03 | 0xFE11) {
            return None;
        }
        if let Some(name) = keysym_to_name(sym) {
            return Some(name);
        }
    }
    None
}

fn name_to_keysym(name: &str) -> Option<Keysym> {
    let low = name.to_ascii_lowercase();
    let sym = match low.as_str() {
        "xf86monbrightnessup" | "brightnessup" => 0x1008_FF02,
        "xf86monbrightnessdown" | "brightnessdown" => 0x1008_FF03,
        "xf86audioraisevolume" => 0x1008_FF13,
        "xf86audiolowervolume" => 0x1008_FF11,
        "xf86audiomute" => 0x1008_FF12,
        "up" => 0xFF52,
        "down" => 0xFF54,
        "left" => 0xFF51,
        "right" => 0xFF53,
        "home" => 0xFF50,
        "end" => 0xFF57,
        "pageup" | "prior" => 0xFF55,
        "pagedown" | "next" => 0xFF56,
        "insert" => 0xFF63,
        "delete" => 0xFFFF,
        "space" => 0x0020,
        "tab" => 0xFF09,
        "return" | "enter" => 0xFF0D,
        "escape" | "esc" => 0xFF1B,
        "backspace" => 0xFF08,
        "plus" | "equal" | "=" => 0x003D,
        "minus" | "-" => 0x002D,
        "slash" | "/" => 0x002F,
        "backslash" | "\\" => 0x005C,
        "comma" | "," => 0x002C,
        "period" | "." => 0x002E,
        "semicolon" | ";" => 0x003B,
        "apostrophe" | "'" => 0x0027,
        "bracketleft" | "[" => 0x005B,
        "bracketright" | "]" => 0x005D,
        "grave" | "`" => 0x0060,
        "f1" => 0xFFBE,
        "f2" => 0xFFBF,
        "f3" => 0xFFC0,
        "f4" => 0xFFC1,
        "f5" => 0xFFC2,
        "f6" => 0xFFC3,
        "f7" => 0xFFC4,
        "f8" => 0xFFC5,
        "f9" => 0xFFC6,
        "f10" => 0xFFC7,
        "f11" => 0xFFC8,
        "f12" => 0xFFC9,
        _ => {
            let mut chars = low.chars();
            let ch = chars.next()?;
            if chars.next().is_none() && ch.is_ascii_alphanumeric() {
                ch as u32
            } else {
                return None;
            }
        }
    };
    Some(sym)
}

fn keysym_to_name(sym: Keysym) -> Option<String> {
    let s = match sym {
        0x1008_FF02 => "XF86MonBrightnessUp".to_string(),
        0x1008_FF03 => "XF86MonBrightnessDown".to_string(),
        0x1008_FF13 => "XF86AudioRaiseVolume".to_string(),
        0x1008_FF11 => "XF86AudioLowerVolume".to_string(),
        0x1008_FF12 => "XF86AudioMute".to_string(),
        0xFF52 => "Up".to_string(),
        0xFF54 => "Down".to_string(),
        0xFF51 => "Left".to_string(),
        0xFF53 => "Right".to_string(),
        0xFF50 => "Home".to_string(),
        0xFF57 => "End".to_string(),
        0xFF55 => "PageUp".to_string(),
        0xFF56 => "PageDown".to_string(),
        0xFF63 => "Insert".to_string(),
        0xFFFF => "Delete".to_string(),
        0x0020 => "Space".to_string(),
        0xFF09 => "Tab".to_string(),
        0xFF0D => "Enter".to_string(),
        0x003D => "=".to_string(),
        0x002D => "-".to_string(),
        0x002F => "/".to_string(),
        0x005C => "\\".to_string(),
        0x002C => ",".to_string(),
        0x002E => ".".to_string(),
        0x003B => ";".to_string(),
        0x0027 => "'".to_string(),
        0x005B => "[".to_string(),
        0x005D => "]".to_string(),
        0x0060 => "`".to_string(),
        0xFFBE..=0xFFC9 => format!("F{}", sym - 0xFFBE + 1),
        0x0030..=0x0039 | 0x0061..=0x007A => {
            char::from_u32(sym)?.to_ascii_uppercase().to_string()
        }
        0x0041..=0x005A => char::from_u32(sym)?.to_string(),
        _ => return None,
    };
    Some(s)
}
