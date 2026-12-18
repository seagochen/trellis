//! A window's edges, for a program that draws its frame: where
//! the pointer resizes the window, reading the pointer behind a dialog, and where the
//! program's title bar is, so a click on it does not dismiss a dialog in front. Whether the
//! program draws its frame at all (not on macOS, say) is the program's to decide
//! ([`crate::shell::title_bar`]); these only do the drawing frame's part.

use egui::viewport::ResizeDirection;
use egui::{CursorIcon, Pos2, Rect, Ui, ViewportCommand};

use crate::look::RESIZE_EDGE;

/// Whether the window is maximized.
pub fn maximized(ctx: &egui::Context) -> bool {
    ctx.input(|input| input.viewport().maximized.unwrap_or(false))
}

/// Whether a dialog in front takes `ui`'s input: egui then gives its
/// widgets none, but a window's title bar must still move, minimize and
/// close it, so the bar reads the pointer itself ([`pressed_on`]).
pub fn behind_dialog(ui: &Ui) -> bool {
    !ui.ctx().memory(|memory| memory.allows_interaction(ui.layer_id()))
}

/// Whether the primary button was pressed on `rect` this frame, read past
/// a dialog.
pub fn pressed_on(ui: &Ui, rect: Rect) -> bool {
    ui.input(|input| {
        let at = input.pointer.interact_pos();
        input.pointer.primary_pressed() && at.is_some_and(|at| rect.contains(at))
    })
}

/// The edge (or corner) of `window` that `pointer` is on, if any.
pub fn edge_at(window: Rect, pointer: Pos2) -> Option<ResizeDirection> {
    if !window.expand(1.0).contains(pointer) {
        return None;
    }
    let (left, right) = (pointer.x - window.left() <= RESIZE_EDGE, window.right() - pointer.x <= RESIZE_EDGE);
    let (top, bottom) = (pointer.y - window.top() <= RESIZE_EDGE, window.bottom() - pointer.y <= RESIZE_EDGE);
    Some(match (left, right, top, bottom) {
        (true, _, true, _) => ResizeDirection::NorthWest,
        (_, true, true, _) => ResizeDirection::NorthEast,
        (true, _, _, true) => ResizeDirection::SouthWest,
        (_, true, _, true) => ResizeDirection::SouthEast,
        (true, ..) => ResizeDirection::West,
        (_, true, ..) => ResizeDirection::East,
        (_, _, true, _) => ResizeDirection::North,
        (_, _, _, true) => ResizeDirection::South,
        _ => return None,
    })
}

/// The pointer's shape over an edge resizing toward `direction`.
pub fn resize_cursor(direction: ResizeDirection) -> CursorIcon {
    match direction {
        ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
        ResizeDirection::East | ResizeDirection::West => CursorIcon::ResizeHorizontal,
        ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
        ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
    }
}

/// Resize the window from its edges, as a system frame would, by asking
/// the system to (`BeginResize`, so its snapping stays); not while the
/// window is maximized. Whether the program draws its frame at all is the
/// caller's to decide.
pub fn resize_from_edges(ctx: &egui::Context) {
    if maximized(ctx) {
        return;
    }
    let window = ctx.content_rect();
    let Some(direction) = ctx.input(|input| input.pointer.hover_pos()).and_then(|at| edge_at(window, at)) else {
        return;
    };
    ctx.set_cursor_icon(resize_cursor(direction));
    if ctx.input(|input| input.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

/// Where the program's title bar is this frame, kept for [`clicked_on_bar`].
fn bar_id() -> egui::Id {
    egui::Id::new("trellis-title-bar")
}

/// Where the bar's empty space is this frame, kept for [`clicked_on_bar`].
fn space_id() -> egui::Id {
    egui::Id::new("trellis-title-bar-space")
}

/// Say where the whole bar the program draws is this frame (its menus and buttons included): a
/// click anywhere on it moves, minimizes, maximizes or closes the window, or opens a menu, so
/// it does not dismiss a dialog in front ([`clicked_on_bar`]).
pub fn set_bar(ctx: &egui::Context, rect: Rect) {
    ctx.data_mut(|data| data.insert_temp(bar_id(), rect));
}

/// Say where the bar's empty space, which moves the window, is this frame
/// ([`crate::shell::title_bar::drag_area`]).
pub(crate) fn set_space(ctx: &egui::Context, rect: Rect) {
    ctx.data_mut(|data| data.insert_temp(space_id(), rect));
}

/// Whether this frame's click was on the bar ([`set_bar`]) or its empty space
/// ([`drag_area`](crate::shell::title_bar::drag_area)):
/// it acted on the window, so it does not dismiss a dialog in front.
pub fn clicked_on_bar(ctx: &egui::Context) -> bool {
    let rects = ctx.data(|data| [data.get_temp::<Rect>(bar_id()), data.get_temp::<Rect>(space_id())]);
    ctx.input(|input| {
        input.pointer.any_click()
            && input.pointer.interact_pos().is_some_and(|at| rects.iter().flatten().any(|rect| rect.contains(at)))
    })
}

/// Where the bar's empty space was this frame
/// ([`drag_area`](crate::shell::title_bar::drag_area)), for a program's own report of its
/// window (a state dump, a test).
pub fn space(ctx: &egui::Context) -> Option<Rect> {
    ctx.data(|data| data.get_temp::<Rect>(space_id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edges_and_corners_resize_and_the_inside_does_not() {
        let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let at = |x: f32, y: f32| edge_at(window, Pos2::new(x, y));
        assert_eq!(at(2.0, 300.0), Some(ResizeDirection::West));
        assert_eq!(at(798.0, 300.0), Some(ResizeDirection::East));
        assert_eq!(at(400.0, 1.0), Some(ResizeDirection::North));
        assert_eq!(at(400.0, 599.0), Some(ResizeDirection::South));
        assert_eq!(at(1.0, 1.0), Some(ResizeDirection::NorthWest));
        assert_eq!(at(799.0, 599.0), Some(ResizeDirection::SouthEast));
        assert_eq!(at(799.0, 1.0), Some(ResizeDirection::NorthEast));
        assert_eq!(at(1.0, 599.0), Some(ResizeDirection::SouthWest));
        assert_eq!(at(400.0, 300.0), None);
        assert_eq!(at(900.0, 300.0), None, "outside the window");
    }

    #[test]
    fn every_direction_has_its_cursor() {
        assert_eq!(resize_cursor(ResizeDirection::North), CursorIcon::ResizeVertical);
        assert_eq!(resize_cursor(ResizeDirection::West), CursorIcon::ResizeHorizontal);
        assert_eq!(resize_cursor(ResizeDirection::SouthEast), CursorIcon::ResizeNwSe);
        assert_eq!(resize_cursor(ResizeDirection::SouthWest), CursorIcon::ResizeNeSw);
    }
}
