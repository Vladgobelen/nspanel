//! Геометрия панели: прямоугольник окна (на весь экран или по центру) и ближайший край.

use nstk::Rect;

use crate::panel::PanelPosition;

pub fn panel_rect_for(position: PanelPosition, thickness: i32, sw: i32, sh: i32) -> Rect {
    match position {
        PanelPosition::Top => Rect::new(0, 0, sw, thickness),
        PanelPosition::Bottom => Rect::new(0, sh - thickness, sw, thickness),
        PanelPosition::Left => Rect::new(0, 0, thickness, sh),
        PanelPosition::Right => Rect::new(sw - thickness, 0, thickness, sh),
    }
}

pub fn centered_panel_rect_for(
    position: PanelPosition,
    thickness: i32,
    content_len: i32,
    sw: i32,
    sh: i32,
) -> Rect {
    let max_len = match position {
        PanelPosition::Top | PanelPosition::Bottom => sw,
        PanelPosition::Left | PanelPosition::Right => sh,
    };
    let len = content_len.clamp(32, max_len.max(32));
    match position {
        PanelPosition::Top => Rect::new((sw - len) / 2, 0, len, thickness),
        PanelPosition::Bottom => Rect::new((sw - len) / 2, sh - thickness, len, thickness),
        PanelPosition::Left => Rect::new(0, (sh - len) / 2, thickness, len),
        PanelPosition::Right => Rect::new(sw - thickness, (sh - len) / 2, thickness, len),
    }
}

pub fn nearest_edge(area: Rect, sw: i32, sh: i32) -> PanelPosition {
    let cx = area.x + area.w / 2;
    let cy = area.y + area.h / 2;
    let d_top = cy;
    let d_bottom = sh - cy;
    let d_left = cx;
    let d_right = sw - cx;
    let min = d_top.min(d_bottom).min(d_left).min(d_right);
    if min == d_top {
        PanelPosition::Top
    } else if min == d_bottom {
        PanelPosition::Bottom
    } else if min == d_left {
        PanelPosition::Left
    } else {
        PanelPosition::Right
    }
}

pub fn position_str(p: PanelPosition) -> &'static str {
    match p {
        PanelPosition::Top => "top",
        PanelPosition::Bottom => "bottom",
        PanelPosition::Left => "left",
        PanelPosition::Right => "right",
    }
}
