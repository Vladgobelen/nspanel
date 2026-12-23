//! Чистая логика размещения вдоль панели (полоса вставки, индекс).
//!
//! Сам drag делает `nstk`: `Field::handle_press` ставит `dragging`
//! и `drag_offset`, `Field::handle_motion` двигает `x/y`.

use nstk::geometry::Rect;

/// Состояние drag виджета панели.
#[derive(Debug, Clone, Copy)]
pub struct WidgetDragState {
    pub original_index: usize,
    /// Координата вдоль панели для полосы вставки.
    pub strip: i32,
}

pub fn drag_main(root_x: i32, root_y: i32, area: Rect, vertical: bool) -> i32 {
    if vertical {
        root_y - area.y
    } else {
        root_x - area.x
    }
}

pub fn strip_coord(
    coord: i32,
    panel_len: i32,
    vertical: bool,
    layout_items: &[(String, Rect, i32)],
    drag_from: Option<usize>,
) -> i32 {
    let others: Vec<(i32, i32)> = layout_items
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != drag_from)
        .map(|(_, (_, r, _))| {
            if vertical {
                (r.y, r.y + r.h)
            } else {
                (r.x, r.x + r.w)
            }
        })
        .collect();

    if others.is_empty() {
        return coord.clamp(0, panel_len);
    }

    let first_start = others[0].0;
    let last_end = others.last().unwrap().1;

    let dist_left = coord.abs();
    let dist_first = (coord - first_start).abs();
    if dist_left < dist_first {
        return 0;
    }
    let dist_right = (panel_len - coord).abs();
    let dist_last = (coord - last_end).abs();
    if dist_right < dist_last {
        return panel_len;
    }

    coord.clamp(0, panel_len)
}

pub fn insert_index(
    strip: i32,
    to_left: bool,
    panel_len: i32,
    positions: &[i32],
    sizes: &[i32],
) -> usize {
    let mid = panel_len / 2;

    let mut left_count = 0;
    for i in 0..positions.len() {
        if positions[i] + sizes[i] / 2 < mid {
            left_count += 1;
        } else {
            break;
        }
    }

    if to_left {
        let mut at = left_count;
        for k in 0..left_count {
            if positions[k] + sizes[k] / 2 > strip {
                at = k;
                break;
            }
        }
        at
    } else {
        let mut at = positions.len();
        for k in left_count..positions.len() {
            if positions[k] + sizes[k] / 2 > strip {
                at = k;
                break;
            }
        }
        at
    }
}