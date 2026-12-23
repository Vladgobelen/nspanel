//! Геометрия панели: прямоугольник окна и ближайший край.
//!
//! Одна ответственность: превратить `PanelPosition` + размеры экрана
//! в `Rect` (позиция/размер окна панели) и определить ближайший край
//! к центру прямоугольника (для drag панели — следующий этап).
//!
//! Никаких зависимостей от `Panel`, `X11`, сокетов и событий — только
//! `PanelPosition` и `Rect`. Всё тестируется в изоляции.
//!
//! ## Чего здесь НЕТ
//!
//! - `panel_buf_size` — это `Field` (nstk сам создаёт буфер
//!   `root.buf` при `window_with_type`/`resize_buffer`);
//! - `panel_rect_for` — есть (для `Runtime::setup`).

use nstk::Rect;

use crate::panel::PanelPosition;

/// Прямоугольник панели для заданной позиции и толщины.
///
/// `thickness` — толщина панели (высота для top/bottom, ширина для
/// left/right). `sw`, `sh` — размеры экрана.
pub fn panel_rect_for(position: PanelPosition, thickness: i32, sw: i32, sh: i32) -> Rect {
    match position {
        PanelPosition::Top => Rect::new(0, 0, sw, thickness),
        PanelPosition::Bottom => Rect::new(0, sh - thickness, sw, thickness),
        PanelPosition::Left => Rect::new(0, 0, thickness, sh),
        PanelPosition::Right => Rect::new(sw - thickness, 0, thickness, sh),
    }
}

/// Ближайший край экрана к центру прямоугольника.
///
/// Используется после перетаскивания панели: панель «прилипает» к
/// тому краю, к которому её центр ближе всего.
///
/// Пока не используется (drag панели — следующий этап). Оставлен
/// для будущего.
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

/// Строковое имя позиции для сохранения в `config.lua`.
pub fn position_str(p: PanelPosition) -> &'static str {
    match p {
        PanelPosition::Top => "top",
        PanelPosition::Bottom => "bottom",
        PanelPosition::Left => "left",
        PanelPosition::Right => "right",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_top() {
        let r = panel_rect_for(PanelPosition::Top, 32, 1920, 1080);
        assert_eq!(r, Rect::new(0, 0, 1920, 32));
    }

    #[test]
    fn rect_bottom() {
        let r = panel_rect_for(PanelPosition::Bottom, 32, 1920, 1080);
        assert_eq!(r, Rect::new(0, 1048, 1920, 32));
    }

    #[test]
    fn rect_left() {
        let r = panel_rect_for(PanelPosition::Left, 32, 1920, 1080);
        assert_eq!(r, Rect::new(0, 0, 32, 1080));
    }

    #[test]
    fn rect_right() {
        let r = panel_rect_for(PanelPosition::Right, 32, 1920, 1080);
        assert_eq!(r, Rect::new(1888, 0, 32, 1080));
    }

    #[test]
    fn nearest_edge_top() {
        let area = Rect::new(500, 0, 800, 32);
        assert_eq!(
            nearest_edge(area, 1920, 1080),
            PanelPosition::Top
        );
    }

    #[test]
    fn nearest_edge_bottom() {
        let area = Rect::new(500, 1048, 800, 32);
        assert_eq!(
            nearest_edge(area, 1920, 1080),
            PanelPosition::Bottom
        );
    }

    #[test]
    fn nearest_edge_left() {
        let area = Rect::new(0, 400, 32, 200);
        assert_eq!(
            nearest_edge(area, 1920, 1080),
            PanelPosition::Left
        );
    }

    #[test]
    fn nearest_edge_right() {
        let area = Rect::new(1888, 400, 32, 200);
        assert_eq!(
            nearest_edge(area, 1920, 1080),
            PanelPosition::Right
        );
    }

    #[test]
    fn position_str_roundtrip() {
        assert_eq!(position_str(PanelPosition::Top), "top");
        assert_eq!(position_str(PanelPosition::Bottom), "bottom");
        assert_eq!(position_str(PanelPosition::Left), "left");
        assert_eq!(position_str(PanelPosition::Right), "right");
    }
}