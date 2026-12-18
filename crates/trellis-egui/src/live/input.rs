//! What the pointer and the keyboard did over a 3D view this frame, handed to the program to
//! move its camera: the view itself pans and zooms nothing.

use egui::{Event, EventFilter, Key, Modifiers, PointerButton, Pos2, Rect, Response, Ui, Vec2};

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
    /// The keys pressed this frame while focused, in the order pressed.
    pub pressed: Vec<Key>,
    /// The keys held while focused, in [`Key`]'s order.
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

/// The pixel of a picture of `pixels` shown at `content` under `pointer`, when over it.
pub(super) fn pixel_at(content: Rect, pixels: Vec2, pointer: Pos2) -> Option<Pos2> {
    if !content.contains(pointer) || content.width() <= 0.0 || content.height() <= 0.0 {
        return None;
    }
    let at = (pointer - content.min) / content.size() * pixels;
    let most = (pixels - Vec2::splat(1.0)).max(Vec2::ZERO);
    Some(Pos2::new(at.x.floor().clamp(0.0, most.x), at.y.floor().clamp(0.0, most.y)))
}

/// This frame's input over the view `response`, whose picture of `pixels` is shown at
/// `content`: a click or drag gives it focus; while focused, the arrows and Tab stay with it;
/// the scroll over it is taken from the page.
pub(super) fn read(ui: &Ui, response: &Response, content: Rect, pixels: Vec2) -> SceneInput {
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let focused = response.has_focus();
    if focused {
        let keep = EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, keep));
    }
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
                Event::Key { key, pressed: true, .. } if focused => Some(*key),
                _ => None,
            })
            .collect();
        let mut held: Vec<Key> = if focused { input.keys_down.iter().copied().collect() } else { Vec::new() };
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
        hover: response.hover_pos().and_then(|pointer| pixel_at(content, pixels, pointer)),
        focused,
        pressed,
        held,
    }
}
