//! A canvas: content (an image, a diagram) panned and zoomed in a view, and the mapping
//! between the content's points and the screen's.
//!
//! - [`Viewport`]: where the content's origin is in the view and its zoom, held within the
//!   zooms it allows; zooming about a point, the wheel, fitting content into the view;
//! - [`View`]: one frame's transform, for drawing over the content and reading the pointer;
//! - [`Canvas`]: a viewport kept between frames with what the user and the program ask of it
//!   (a fit, a zoom and centre, a zoom about the middle), shown over the whole area left:
//!   the wheel zooms about the pointer, the middle or right button drags (or the left with
//!   Space held, or always when asked), a double click fits;
//! - [`area`]: a diagram's canvas, for a view that handles its own dragging;
//! - [`bar`]: the zoom buttons, the bar under a canvas with the program's slots, the navigator;
//! - [`label`]: a label drawn on the content, as a class's chip over a shape.

pub mod bar;
pub mod label;
#[cfg(test)]
mod tests;

use std::ops::RangeInclusive;

use egui::{Painter, Pos2, Rect, Response, Sense, Ui, Vec2};

use crate::look::{CANVAS_FIT_MARGIN, Palette};

pub use bar::{ViewBar, ViewTool, ZoomAsk, navigator, view_bar, view_bar_panel, zoom_buttons};
pub use label::label_chip;

/// What a press of a zoom button multiplies the zoom by (its inverse for zooming out).
pub const ZOOM_STEP: f32 = 1.25;

/// The zooms an image is shown at (screen points per image pixel): a fiftieth to 64 times.
pub const IMAGE_ZOOMS: RangeInclusive<f32> = 0.02..=64.0;

/// How fast the wheel zooms: the zoom is multiplied by `exp(scroll × WHEEL_RATE)`.
pub const WHEEL_RATE: f32 = 0.0015;

/// How far a fit may zoom content in: the one rule of every canvas's fit, chosen by what the
/// content is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Never past 100 %: content looked at (a picture in a viewer, a diagram), whose small
    /// pictures and boxes keep their own size.
    Natural,
    /// As large as the view holds, up to the most zoom there is: a picture worked on (an
    /// annotation canvas), whose small details are blown up to be reached.
    Fill,
}

impl Fit {
    /// The most zoom a fit may reach in a viewport whose zooms end at `most`.
    pub fn most(self, most: f32) -> f32 {
        match self {
            Fit::Natural => 1.0_f32.min(most),
            Fit::Fill => most,
        }
    }
}

/// Where content's origin is in its view, and its zoom (screen points per content unit),
/// held within the zooms it allows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Where the content's origin is, from the view's top left.
    pub pan: Vec2,
    /// Screen points per content unit.
    pub zoom: f32,
    /// The least zoom there is.
    least: f32,
    /// The most zoom there is.
    most: f32,
}

impl Viewport {
    /// Content at the view's top left at zoom 1 (held within `zooms`).
    pub fn new(zooms: RangeInclusive<f32>) -> Self {
        let (least, most) = (*zooms.start(), *zooms.end());
        Viewport { pan: Vec2::ZERO, zoom: 1.0_f32.clamp(least, most), least, most }
    }

    /// The viewport with the content's origin at `pan` from the view's top left.
    pub fn with_pan(mut self, pan: Vec2) -> Self {
        self.pan = pan;
        self
    }

    /// The zooms it allows.
    pub fn zooms(&self) -> RangeInclusive<f32> {
        self.least..=self.most
    }

    /// `zoom` held within the zooms it allows.
    pub fn within(&self, zoom: f32) -> f32 {
        zoom.clamp(self.least, self.most)
    }

    /// Where `point` of the content is on the screen, for a view whose top left is at
    /// `origin`.
    pub fn to_screen(self, point: Pos2, origin: Vec2) -> Pos2 {
        Pos2::new(point.x * self.zoom, point.y * self.zoom) + self.pan + origin
    }

    /// Which point of the content is at `point` on the screen, for a view whose top left is
    /// at `origin`.
    pub fn to_content(self, point: Pos2, origin: Vec2) -> Pos2 {
        Pos2::ZERO + (point.to_vec2() - origin - self.pan) / self.zoom
    }

    /// Zoom by `factor` keeping `fixed` (a point of the view, from its top left) where it is.
    pub fn zoom_by(&mut self, factor: f32, fixed: Vec2) {
        let zoom = self.within(self.zoom * factor);
        let content = (fixed - self.pan) / self.zoom;
        self.zoom = zoom;
        self.pan = fixed - content * zoom;
    }

    /// Show `centre` (of the content) in the middle of a view of `size`, at `zoom`.
    pub fn centre_on(&mut self, zoom: f32, centre: Pos2, size: Vec2) {
        self.zoom = self.within(zoom);
        self.pan = size / 2.0 - centre.to_vec2() * self.zoom;
    }

    /// Zoom with the wheel over the view `response`, keeping the point under the pointer
    /// where it is; whether it zoomed.
    pub fn wheel(&mut self, ui: &Ui, response: &Response) -> bool {
        if !response.hovered() {
            return false;
        }
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll == 0.0 {
            return false;
        }
        let origin = response.rect.min.to_vec2();
        let pointer = response.hover_pos().map_or(response.rect.size() / 2.0, |pointer| pointer.to_vec2() - origin);
        self.zoom_by((scroll * WHEEL_RATE).exp(), pointer);
        true
    }

    /// Fit content whose bounds at zoom 1 are `bounds` into a view of `size`, centred, with
    /// [`CANVAS_FIT_MARGIN`] around it, never zoomed in past what `fit` allows.
    pub fn fit(&mut self, bounds: Rect, size: Vec2, fit: Fit) {
        let room = (size - Vec2::splat(2.0 * CANVAS_FIT_MARGIN)).max(Vec2::splat(1.0));
        let across = bounds.size().max(Vec2::splat(f32::EPSILON));
        let zoom = (room.x / across.x).min(room.y / across.y).min(fit.most(self.most));
        self.zoom = self.within(zoom);
        self.pan = (size - bounds.size() * self.zoom) / 2.0 - bounds.min.to_vec2() * self.zoom;
    }

    /// Do what a zoom button asked in a view of `size`: zoom about its middle, or to 100 %
    /// about it; whether a fit was asked (done where the content's bounds are known).
    pub fn apply(&mut self, ask: ZoomAsk, size: Vec2) -> bool {
        match ask {
            ZoomAsk::In => self.zoom_by(ZOOM_STEP, size / 2.0),
            ZoomAsk::Out => self.zoom_by(1.0 / ZOOM_STEP, size / 2.0),
            ZoomAsk::Actual => self.zoom_by(1.0 / self.zoom, size / 2.0),
            ZoomAsk::Fit => return true,
        }
        false
    }

    /// The frame's transform for a view at `rect` of content `size` across.
    pub fn view(self, rect: Rect, size: Vec2) -> View {
        View { rect, zoom: self.zoom, origin: rect.min + self.pan, size }
    }
}

/// Which of `boxes` (the content's, at zoom 1, in the order drawn) is under `pointer` in
/// `view`, for a canvas whose top left is at `origin`: the one drawn last of those there, as
/// it is the one seen on top.
pub fn hit(view: Viewport, origin: Vec2, pointer: Pos2, boxes: impl Iterator<Item = Rect>) -> Option<usize> {
    let on_screen = |rect: Rect| Rect::from_min_size(view.to_screen(rect.min, origin), rect.size() * view.zoom);
    boxes.enumerate().filter(|(_, rect)| on_screen(*rect).contains(pointer)).last().map(|(at, _)| at)
}

/// The transform of one frame: where the view is, the zoom, where the content's origin is on
/// the screen and the content's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The view on the screen.
    pub rect: Rect,
    /// Screen points per content unit.
    pub zoom: f32,
    /// Where the content's origin is on the screen.
    pub origin: Pos2,
    /// The content's size (an image's pixels).
    pub size: Vec2,
}

impl View {
    /// A content point on the screen.
    pub fn to_screen(self, point: Pos2) -> Pos2 {
        self.origin + point.to_vec2() * self.zoom
    }

    /// A screen point in content units.
    pub fn to_content(self, point: Pos2) -> Pos2 {
        Pos2::ZERO + (point - self.origin) / self.zoom
    }

    /// A content rectangle on the screen.
    pub fn rect_to_screen(&self, rect: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(rect.min), self.to_screen(rect.max))
    }

    /// Where the whole content is on the screen.
    pub fn content_rect(&self) -> Rect {
        Rect::from_min_size(self.origin, self.size * self.zoom)
    }

    /// A content point held within the content's bounds.
    pub fn clamp(&self, point: Pos2) -> Pos2 {
        Pos2::new(point.x.clamp(0.0, self.size.x), point.y.clamp(0.0, self.size.y))
    }

    /// The part of the content in view, in content units.
    pub fn shown(&self) -> Rect {
        Rect::from_two_pos(self.to_content(self.rect.min), self.to_content(self.rect.max))
    }
}

/// A viewport kept from frame to frame, with what was asked of it to do at the next frame.
#[derive(Clone, Debug)]
pub struct Canvas {
    viewport: Viewport,
    /// How far a fit may zoom in.
    fit: Fit,
    /// The content's size the view was last fitted to.
    fitted_for: Option<Vec2>,
    /// A zoom and centre asked for, applied next frame.
    wanted: Option<(f32, Option<Pos2>)>,
    /// A zoom about the middle of the view asked for, as a factor, applied next frame.
    step: Option<f32>,
    /// The view of the last frame shown (the navigator's).
    last: Option<View>,
}

impl Default for Canvas {
    /// A canvas of an image's zooms ([`IMAGE_ZOOMS`]) for a picture worked on ([`Fit::Fill`]).
    fn default() -> Self {
        Self::new(IMAGE_ZOOMS, Fit::Fill)
    }
}

impl Canvas {
    /// A canvas of the zooms `zooms`, fitted to its content as `fit` says when first shown.
    pub fn new(zooms: RangeInclusive<f32>, fit: Fit) -> Self {
        Self { viewport: Viewport::new(zooms), fit, fitted_for: None, wanted: None, step: None, last: None }
    }

    /// Fit the content to the view again in the next frame.
    pub fn fit(&mut self) {
        self.fitted_for = None;
    }

    /// Screen points per content unit.
    pub fn zoom(&self) -> f32 {
        self.viewport.zoom
    }

    /// The view of the last frame shown.
    pub fn last(&self) -> Option<View> {
        self.last
    }

    /// Show `centre` (of the content; its middle without one) at `zoom` from the next frame.
    pub fn set_view(&mut self, zoom: f32, centre: Option<Pos2>) {
        self.wanted = Some((zoom, centre));
    }

    /// Centre `area` (of the content) from the next frame, at the zoom shown, when the last
    /// frame did not show all of it.
    pub fn bring_into_view(&mut self, area: Rect) {
        let Some(view) = self.last else { return };
        if !view.shown().contains_rect(area) {
            self.wanted = Some((self.viewport.zoom, Some(area.center())));
        }
    }

    /// Zoom by `factor` about the middle of the view, from the next frame.
    pub fn zoom_by(&mut self, factor: f32) {
        self.step = Some(self.step.unwrap_or(1.0) * factor);
    }

    /// Do what a zoom button asked, from the next frame.
    pub fn apply(&mut self, ask: ZoomAsk) {
        match ask {
            ZoomAsk::In => self.zoom_by(ZOOM_STEP),
            ZoomAsk::Out => self.zoom_by(1.0 / ZOOM_STEP),
            ZoomAsk::Actual => self.set_view(1.0, None),
            ZoomAsk::Fit => self.fit(),
        }
    }

    /// Whether Space is held: the left button pans while it is.
    pub fn space_held(ui: &Ui) -> bool {
        ui.input(|input| input.key_down(egui::Key::Space))
    }

    /// The whole area left in `ui`, on the canvas colour, for content `size` across: what was
    /// asked done, then the drags that pan (`pan_with_primary` lets the left button pan, and a
    /// double click fit, for a view without a drawing tool) and the wheel. What the pointer did
    /// and the frame's transform.
    pub fn show(&mut self, ui: &mut Ui, size: Vec2, pan_with_primary: bool) -> (Response, View) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let size = size.max(Vec2::splat(1.0));
        self.asked(rect.size(), size);
        let space = Self::space_held(ui);
        let panning = response.dragged_by(egui::PointerButton::Middle)
            || response.dragged_by(egui::PointerButton::Secondary)
            || (response.dragged_by(egui::PointerButton::Primary) && (space || pan_with_primary));
        if panning {
            self.viewport.pan += response.drag_delta();
        }
        self.viewport.wheel(ui, &response);
        if response.double_clicked() && pan_with_primary {
            self.fitted_for = None;
        }
        let view = self.viewport.view(rect, size);
        self.last = Some(view);
        ui.painter_at(rect).rect_filled(rect, 0.0, Palette::of(ui).canvas);
        (response, view)
    }

    /// Do what was asked, in a view of `room` for content `size` across: a fit when the
    /// content changed or one was asked, a zoom and centre, a zoom about the middle.
    fn asked(&mut self, room: Vec2, size: Vec2) {
        if self.fitted_for != Some(size) {
            self.viewport.fit(Rect::from_min_size(Pos2::ZERO, size), room, self.fit);
            self.fitted_for = Some(size);
        }
        if let Some((zoom, centre)) = self.wanted.take() {
            self.viewport.centre_on(zoom, centre.unwrap_or((size / 2.0).to_pos2()), room);
        }
        if let Some(factor) = self.step.take() {
            // What is in the middle stays there.
            self.viewport.zoom_by(factor, room / 2.0);
        }
    }
}

/// A diagram's canvas: what the pointer does on it, the painter clipped to it, and its top
/// left on the screen.
pub struct Area {
    /// What the pointer did on it.
    pub response: Response,
    /// Its painter, clipped to it.
    pub painter: Painter,
    /// Its top left on the screen.
    pub origin: Vec2,
}

/// The canvas filling what is left of `ui`, clicked and dragged: a fit asked through `fit`
/// done to `bounds` (the diagram's at zoom 1; [`Fit::Natural`]), and the wheel zooming
/// `view`. The view handles its own drags (a box's, or the view's pan).
pub fn area(ui: &mut Ui, view: &mut Viewport, fit: &mut bool, bounds: Option<Rect>) -> Area {
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let origin = response.rect.min.to_vec2();
    if std::mem::take(fit)
        && let Some(bounds) = bounds
    {
        view.fit(bounds, response.rect.size(), Fit::Natural);
    }
    view.wheel(ui, &response);
    let painter = painter.with_clip_rect(response.rect);
    Area { response, painter, origin }
}
