//! Размер виджета.

use std::sync::atomic::Ordering;

use nstk::Field;

use super::super::size::LuaSize;
use super::LuaWidget;

impl LuaWidget {
    pub(super) fn install_size(&self) {
        let _ = self.lua.globals().set(
            "size",
            LuaSize {
                length: self.length.clone(),
                dirty: self.relayout_dirty.clone(),
                widget_id: self.id.clone(),
            },
        );
    }

    pub(super) fn sync_length_from_api(&self) {
        if self.length.get().is_some() {
            return;
        }
        if let Ok(v) = self.api.get::<u32>("length") {
            self.length.set(Some(v));
        }
    }

    pub(super) fn compute_size(
        &self,
        panel_len: i32,
        thickness: u32,
        vertical: bool,
    ) -> (u32, u32) {
        self.sync_length_from_api();
        let margin: u32 = self.api.get("margin").unwrap_or(1);
        let across = thickness.saturating_sub(2 * margin).max(1);

        let size_mode: String = self
            .api
            .get("size_mode")
            .unwrap_or_else(|_| "<none>".into());
        let api_length: Option<u32> = self.api.get::<u32>("length").ok();

        let along = if let Some(len) = self.length.get() {
            if len == 0 {
                panel_len.max(1) as u32
            } else {
                len.max(1)
            }
        } else {
            if size_mode == "fixed" {
                self.api.get::<u32>("length").unwrap_or(32).max(1)
            } else {
                panel_len.max(1) as u32
            }
        };

        eprintln!(
            "[size] '{}' self.length={:?} api.size_mode={:?} api.length={:?} margin={} panel_len={} vertical={} -> along={} across={}",
            self.id, self.length.get(), size_mode, api_length, margin, panel_len, vertical, along, across
        );

        if vertical {
            (across, along)
        } else {
            (along, across)
        }
    }

    pub fn update_size(
        &mut self,
        field: &mut Field,
        panel_len: i32,
        thickness: u32,
        vertical: bool,
    ) -> bool {
        if self.disabled {
            return false;
        }
        let dirty = self.relayout_dirty.swap(false, Ordering::Relaxed);
        let unset = field.w <= 1 && field.h <= 1;
        if !dirty && !unset {
            return false;
        }
        let (w, h) = self.compute_size(panel_len, thickness, vertical);
        if field.w != w as i32 || field.h != h as i32 {
            field.set_size(w as i32, h as i32);
            true
        } else {
            false
        }
    }
}