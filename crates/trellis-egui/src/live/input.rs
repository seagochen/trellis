//! What the pointer and the keyboard did over a 3D view this frame, handed to the program to
//! move its camera: the view itself pans and zooms nothing.

use egui::{Event, EventFilter, Key, Modifiers, PointerButton, Pos2, Response, Ui, Vec2};

use crate::canvas::{View, point_within};

/// One frame's input over a view in [`Mode::Scene`](super::Mode::Scene).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneInput {
    /// How far the pointer moved with the primary (left) button held, in points.
    pub primary_drag: Vec2,
    /// How far it moved with the secondary (right) button held, in points.
    pub secondary_drag: Vec2,
    /// How far it moved with the middle button held, in points.
    pub middle_drag: Vec2,
    /// The wheel or touchpad scroll over the view, in points (kept from the page around it).
    pub scroll: Vec2,
    /// A pinch or Ctrl+wheel zoom over the view: a factor, 1 for none.
    pub zoom: f32,
    /// The modifier keys held.
    pub modifiers: Modifiers,
    /// The picture's pixel under the pointer (from its top left), when over it.
    pub hover: Option<Pos2>,
    /// Whether the view has the keyboard's focus (a click gives it, Escape takes it).
    pub focused: bool,
    /// The keys pressed this frame while focused, in the order pressed: none while a modal is
    /// above the view or a popup is open.
    pub pressed: Vec<Key>,
    /// The keys held while focused, in [`Key`]'s order: none while a modal is above the view or
    /// a popup is open.
    pub held: Vec<Key>,
}

impl Default for SceneInput {
    fn default() -> Self {
        Self {
            primary_drag: Vec2::ZERO,
            secondary_drag: Vec2::ZERO,
            middle_drag: Vec2::ZERO,
            scroll: Vec2::ZERO,
            zoom: 1.0,
            modifiers: Modifiers::NONE,
            hover: None,
            focused: false,
            pressed: Vec::new(),
            held: Vec::new(),
        }
    }
}

impl SceneInput {
    /// Whether anything here would move a camera: a drag, a scroll, a zoom, a key pressed or
    /// held.
    pub fn moves(&self) -> bool {
        self.primary_drag != Vec2::ZERO
            || self.secondary_drag != Vec2::ZERO
            || self.middle_drag != Vec2::ZERO
            || self.scroll != Vec2::ZERO
            || self.zoom != 1.0
            || !self.pressed.is_empty()
            || !self.held.is_empty()
    }
}

/// How far `response` was dragged by `button` this frame.
fn drag(response: &Response, button: PointerButton) -> Vec2 {
    if response.dragged_by(button) { response.drag_delta() } else { Vec2::ZERO }
}

/// The pixel of the picture shown in `view` (its size in pixels) under `pointer`, when over
/// it.
pub(super) fn pixel_at(view: &View, pointer: Pos2) -> Option<Pos2> {
    let content = view.content_rect();
    if !content.is_positive() || !content.contains(pointer) {
        return None;
    }
    // Held on the last pixel's corner: a pixel is one wide.
    Some(point_within(view.to_content(pointer).floor(), view.size - Vec2::splat(1.0)))
}

/// This frame's input over the view `response`, whose picture is shown as `view` says: a
/// click or drag gives it focus; while focused, the arrows and Tab stay with it, and its keys
/// are handed on unless a modal is above it or a popup is open
/// ([`crate::input::keys_reach`]); the scroll over it is taken from the page.
pub(super) fn read(ui: &Ui, response: &Response, view: &View) -> SceneInput {
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let focused = response.has_focus();
    if focused {
        let keep = EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, keep));
    }
    let keyed = focused && crate::input::keys_reach(ui.ctx(), response.layer_id);
    let hovered = response.hovered();
    let (scroll, zoom) =
        if hovered { ui.input(|input| (input.smooth_scroll_delta, input.zoom_delta())) } else { (Vec2::ZERO, 1.0) };
    if scroll != Vec2::ZERO {
        ui.ctx().input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
    }
    let (modifiers, pressed, held) = ui.input(|input| {
        let pressed = input
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Key { key, pressed: true, .. } if keyed => Some(*key),
                _ => None,
            })
            .collect();
        let mut held: Vec<Key> = if keyed { input.keys_down.iter().copied().collect() } else { Vec::new() };
        held.sort();
        (input.modifiers, pressed, held)
    });
    SceneInput {
        primary_drag: drag(response, PointerButton::Primary),
        secondary_drag: drag(response, PointerButton::Secondary),
        middle_drag: drag(response, PointerButton::Middle),
        scroll,
        zoom,
        modifiers,
        hover: response.hover_pos().and_then(|pointer| pixel_at(view, pointer)),
        focused,
        pressed,
        held,
    }
}
