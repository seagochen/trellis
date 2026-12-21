//! A canvas: content (an image, a diagram) panned and zoomed in a view, and the mapping
//! between the content's points and the screen's.
//!
//! - [`Viewport`]: where the content's origin is in the view and its zoom, held within the
//!   zooms it allows; zooming about a point, the wheel, fitting content into the view;
//! - [`View`]: one frame's transform, for drawing over the content and reading the pointer,
//!   the one mapping between content and screen every canvas use goes through;
//! - [`wheel_zoom`]: the wheel and a touchpad's pinch over a view, as a zoom factor, the
//!   scroll kept from the page around it: the one gesture every canvas use zooms with;
//! - [`Canvas`]: a viewport kept between frames with what the user and the program ask of it
//!   (a fit, a zoom and centre, a zoom about the middle), shown over the whole area left:
//!   the wheel zooms about the pointer, and the drags that pan are its [`Pan`]'s: the middle
//!   or right button (or the left with Space held), the left as well with a double click
//!   fitting (a view without a drawing tool), or none for a diagram whose program reads
//!   its drags itself ([`Canvas::pan_by`], [`Canvas::fit_to`]);
//! - [`bar`]: the zoom buttons ([`ViewBar::standard`] the icon set's, with the standard
//!   shortcuts' keys), the bar under a canvas with the program's slots, the navigator;
//! - [`label`]: a label drawn on the content, as a class's chip over a shape;
//! - [`View::font`]: text that grows and shrinks with the content (a diagram box's name), its
//!   size the look's times the zoom, held where a glyph is still drawn and still fits the
//!   font atlas. It is the one entry for such text:
//!
//! ```
//! use egui::{Rect, pos2, vec2};
//! use trellis_egui::canvas::View;
//! use trellis_egui::look::BODY_SIZE;
//!
//! let view = View::fitted(Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 200.0)), vec2(100.0, 100.0));
//! assert_eq!(view.font(BODY_SIZE), egui::FontId::proportional(2.0 * BODY_SIZE));
//! ```
//!
//! # Drawing a program's own content
//!
//! A program that draws and edits content of its own over a canvas (marks, a measurement, a
//! mask or a paint layer) builds on four steps; [`crate::texture`] adds the pixels' side of
//! the last one.
//!
//! 1. **Where the canvas is.** [`Canvas::show`] takes all the room left in the `Ui` (put it
//!    in a panel or a sized child to give it a place) and gives the frame's [`View`]. Content
//!    is measured in content units, an image's pixels: `(0, 0)` is its top left and the
//!    `size` given its far corner. A point on the screen is `view.origin + point × view.zoom`:
//!    [`View::to_screen`] and [`View::to_content`] map one way and the other
//!    ([`View::to_content_clamped`] held inside the content),
//!    [`View::content_rect`] is where the whole content is on the screen and [`View::shown`]
//!    the part of it in view.
//! 2. **Reading the pointer.** The canvas's `Response` says what the pointer did on it
//!    (`clicked_by`, `is_pointer_button_down_on`, `drag_started_by`, `dragged_by`,
//!    `drag_stopped_by`) and where, on the screen (`interact_pointer_pos`, `hover_pos`);
//!    [`View::to_content`] turns that into content units and [`View::clamp`] holds it inside
//!    the content. The canvas pans with the middle or right button, and with the left while
//!    Space is held ([`Canvas::space_held`]), and zooms with the wheel or a pinch; a program
//!    leaves the left button's presses to itself when Space is not held. The zoom is `view.zoom`
//!    ([`Canvas::zoom`] between frames): a reach meant on the screen (how near a point is
//!    grabbed, a brush's radius) is divided by it to give content units, so it reaches as far
//!    on the screen at every zoom.
//! 3. **Handling the edit.** The canvas keeps no data: the program holds its own (shapes, a
//!    pixel buffer) and its undo history. Each edit notes what it changed (a shape's index,
//!    the region of pixels a stroke covered), so an undo step keeps only that, and only that
//!    is uploaded again.
//! 4. **Drawing.** `ui.painter_at(view.rect)` draws clipped to the canvas: geometry goes at
//!    [`View::to_screen`] and [`View::rect_to_screen`], its widths and radii in screen points
//!    from the look. Pixels go through a [`crate::texture::Texture`], shown over
//!    [`View::content_rect`].
//!
//! A program that places points with clicks, a click near a point picking it instead:
//!
//! ```
//! use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Ui, pos2, vec2};
//! use trellis_egui::canvas::{Canvas, CanvasResponse, Pan};
//! use trellis_egui::look::Palette;
//!
//! /// How near a point the pointer picks it, in screen points.
//! const REACH: f32 = 8.0;
//!
//! /// The program's data: its points in content units, the picked one, the canvas.
//! #[derive(Default)]
//! struct Points {
//!     canvas: Canvas,
//!     points: Vec<Pos2>,
//!     picked: Option<usize>,
//! }
//!
//! impl Points {
//!     fn show(&mut self, ui: &mut Ui) {
//!         // 1. The canvas fills what is left, for content 200 × 100 pixels.
//!         let CanvasResponse { response, view } = self.canvas.show(ui, vec2(200.0, 100.0), Pan::Secondary);
//!         // 2. A primary click, in content units; the reach divided by the zoom.
//!         if response.clicked_by(PointerButton::Primary)
//!             && let Some(at) = response.interact_pointer_pos()
//!         {
//!             let at = view.to_content(at);
//!             // 3. The program's own data: pick a point near, else add one (an undo
//!             //    step would remove it again).
//!             self.picked = self.points.iter().position(|point| point.distance(at) <= REACH / view.zoom);
//!             if self.picked.is_none() {
//!                 self.points.push(view.clamp(at));
//!             }
//!         }
//!         // 4. Drawn over the content, sizes in screen points.
//!         let palette = Palette::of(ui);
//!         let painter = ui.painter_at(view.rect);
//!         for (index, point) in self.points.iter().enumerate() {
//!             let colour = if self.picked == Some(index) { palette.accent } else { palette.text };
//!             painter.circle_filled(view.to_screen(*point), REACH / 2.0, colour);
//!         }
//!     }
//! }
//!
//! let ctx = egui::Context::default();
//! let mut points = Points::default();
//! let screen = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0));
//! let mut frame = |points: &mut Points, events: Vec<Event>| {
//!     let input = RawInput { screen_rect: Some(screen), events, ..Default::default() };
//!     let mut output = ctx.run_ui(input, |ui| points.show(ui));
//!     // A program's integration hands the textures to the renderer; here there is none.
//!     output.textures_delta.clear();
//! };
//! frame(&mut points, Vec::new());
//! // A click on the content's point (50, 25), wherever the fit put it on the screen.
//! let at = points.canvas.last().map_or(Pos2::ZERO, |view| view.to_screen(pos2(50.0, 25.0)));
//! let button = |pressed| Event::PointerButton {
//!     pos: at,
//!     button: PointerButton::Primary,
//!     pressed,
//!     modifiers: Modifiers::NONE,
//! };
//! for event in [Event::PointerMoved(at), button(true), button(false)] {
//!     frame(&mut points, vec![event]);
//! }
//! assert_eq!(points.points.len(), 1);
//! assert!(points.points[0].distance(pos2(50.0, 25.0)) < 0.01);
//! ```

pub mod bar;
pub mod label;
#[cfg(test)]
mod tests;

use std::ops::RangeInclusive;

use egui::{FontId, Pos2, Rect, Response, Sense, Ui, Vec2};

use crate::look::{
    CANVAS_FIT_MARGIN, CANVAS_TEXT_MAX_SIZE, CANVAS_TEXT_MIN_SIZE, DISABLED_EDGE_WIDTH, DisabledStyle, Palette,
};

pub use bar::{
    ViewBar, ViewTool, ZOOM_FIT, ZOOM_IN, ZOOM_OUT, ZoomAsk, navigator, view_bar, view_bar_panel, zoom_buttons,
};
pub use label::paint_label_chip;

/// What a press of a zoom button multiplies the zoom by (its inverse for zooming out).
pub const ZOOM_STEP: f32 = 1.25;

/// The zooms an image is shown at (screen points per image pixel): a fiftieth to 64 times.
pub const IMAGE_ZOOMS: RangeInclusive<f32> = 0.02..=64.0;

/// How fast the wheel zooms: the zoom is multiplied by `exp(scroll × WHEEL_RATE)`.
const WHEEL_RATE: f32 = 0.0015;

/// The zoom the wheel and a touchpad's pinch (or Ctrl and the wheel) asked for over
/// `response` this frame, as a factor (`exp(scroll × WHEEL_RATE)` times the pinch's), while
/// the pointer is over it; none when nothing zoomed. The scroll read there is taken from the
/// page, so a scroll area around the view does not scroll along. The one wheel and pinch
/// rule of every canvas use: [`Viewport::wheel`], [`Canvas::show`] and a chart's plot.
pub fn wheel_zoom(ui: &Ui, response: &Response) -> Option<f32> {
    if !response.hovered() {
        return None;
    }
    let (scroll, pinch) = ui.input(|input| (input.smooth_scroll_delta, input.zoom_delta()));
    if scroll != Vec2::ZERO {
        ui.ctx().input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
    }
    let factor = (scroll.y * WHEEL_RATE).exp() * pinch;
    (factor != 1.0).then_some(factor)
}

/// Where a view over `whole` (a canvas, a live picture) shows its content: all of it, or
/// while disabled where the look has a [`DisabledStyle`] inside its dashed edge, painted
/// here, so what is drawn in the view never covers the edge.
pub(crate) fn view_inside_edge(ui: &Ui, whole: Rect) -> Rect {
    match DisabledStyle::of(ui) {
        Some(style) => {
            style.paint_outline(ui.painter(), whole, 0.0);
            whole.shrink(DISABLED_EDGE_WIDTH)
        }
        None => whole,
    }
}

/// The size text of the look's `size` (a look `*_SIZE`) is drawn at on content shown at
/// `zoom`, so it grows and shrinks with the content it labels: `size × zoom`, held between
/// [`CANVAS_TEXT_MIN_SIZE`] and [`CANVAS_TEXT_MAX_SIZE`] (a NaN gives the least). For text that
/// keeps its size on the screen whatever the zoom (a label over a picture), use the look's
/// size as it is.
pub fn zoomed_size(size: f32, zoom: f32) -> f32 {
    let zoomed = size * zoom;
    if zoomed.is_nan() { CANVAS_TEXT_MIN_SIZE } else { zoomed.clamp(CANVAS_TEXT_MIN_SIZE, CANVAS_TEXT_MAX_SIZE) }
}

/// The zoom at which content `size` across fits `room`, keeping its shape: the one rule of
/// putting content into a rectangle ([`View::fitted`], [`Viewport::fit`]).
fn fit_zoom(room: Vec2, size: Vec2) -> f32 {
    let size = size.max(Vec2::splat(f32::EPSILON));
    (room.x / size.x).min(room.y / size.y).max(0.0)
}

/// Content `size` as the canvas keeps things inside it: a negative or NaN side counts as
/// none. The one rule of what content of a size a program gives holds: [`point_within`] and
/// the annotation shapes kept inside the content.
pub fn content_size(size: Vec2) -> Vec2 {
    // `max` drops a NaN side.
    size.max(Vec2::ZERO)
}

/// `point` held within content `size` across ([`content_size`]), a NaN coordinate going to
/// 0: whatever the numbers, it does not panic, as `clamp` would on a negative or NaN size.
pub fn point_within(point: Pos2, size: Vec2) -> Pos2 {
    point.max(Pos2::ZERO).min(content_size(size).to_pos2())
}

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
    /// Content at the view's top left at zoom 1, held within `zooms`. The zooms are taken as
    /// a program may give them: ends in either order, a NaN end giving way to the other (both
    /// NaN: zoom 1 alone), each end kept positive and finite.
    pub fn new(zooms: RangeInclusive<f32>) -> Self {
        let (start, end) = zooms.into_inner();
        // `min`/`max` drop a NaN end, and leave none out of order.
        let (least, most) = if start.is_nan() && end.is_nan() { (1.0, 1.0) } else { (start.min(end), start.max(end)) };
        let usable = |zoom: f32| zoom.clamp(f32::MIN_POSITIVE, f32::MAX);
        let viewport = Viewport { pan: Vec2::ZERO, zoom: 1.0, least: usable(least), most: usable(most) };
        Viewport { zoom: viewport.within(1.0), ..viewport }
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

    /// `zoom` held within the zooms it allows (a NaN zoom is the least).
    pub fn within(&self, zoom: f32) -> f32 {
        zoom.max(self.least).min(self.most)
    }

    /// Where `point` of the content is on the screen, for a view whose top left is at
    /// `origin` ([`View::to_screen`]).
    pub fn to_screen(self, point: Pos2, origin: Vec2) -> Pos2 {
        self.placed(origin).to_screen(point)
    }

    /// Which point of the content is at `point` on the screen, for a view whose top left is
    /// at `origin` ([`View::to_content`]).
    pub fn to_content(self, point: Pos2, origin: Vec2) -> Pos2 {
        self.placed(origin).to_content(point)
    }

    /// The transform alone, for a view whose top left is at `origin`.
    fn placed(self, origin: Vec2) -> View {
        self.view(Rect::from_min_size(origin.to_pos2(), Vec2::ZERO), Vec2::ZERO)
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

    /// Zoom with the wheel or a pinch over the view `response` ([`wheel_zoom`]), keeping the
    /// point under the pointer where it is; whether it zoomed.
    pub fn wheel(&mut self, ui: &Ui, response: &Response) -> bool {
        let Some(factor) = wheel_zoom(ui, response) else { return false };
        let origin = response.rect.min.to_vec2();
        let pointer = response.hover_pos().map_or(response.rect.size() / 2.0, |pointer| pointer.to_vec2() - origin);
        self.zoom_by(factor, pointer);
        true
    }

    /// Fit content whose bounds at zoom 1 are `bounds` into a view of `size`, centred, with
    /// [`CANVAS_FIT_MARGIN`] around it, never zoomed in past what `fit` allows.
    pub fn fit(&mut self, bounds: Rect, size: Vec2, fit: Fit) {
        let room = (size - Vec2::splat(2.0 * CANVAS_FIT_MARGIN)).max(Vec2::splat(1.0));
        let zoom = fit_zoom(room, bounds.size()).min(fit.most(self.most));
        self.zoom = self.within(zoom);
        self.pan = (size - bounds.size() * self.zoom) / 2.0 - bounds.min.to_vec2() * self.zoom;
    }

    /// Do what a zoom button asked in a view of `size`: zoom a step about its middle, or to
    /// 100 % about it (what is in the middle stays there); whether a fit was asked (done
    /// where the content's bounds are known). The one meaning of the zoom buttons:
    /// [`Canvas::apply`] does the same at its next frame.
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
/// `view`: the one drawn last of those there, as it is the one seen on top.
pub fn hit(view: View, pointer: Pos2, boxes: impl Iterator<Item = Rect>) -> Option<usize> {
    boxes.enumerate().filter(|(_, rect)| view.rect_to_screen(*rect).contains(pointer)).last().map(|(at, _)| at)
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
    /// Content `size` across as large as fits in `rect` keeping its shape, centred: a
    /// letterboxed picture, a navigator's map.
    pub fn fitted(rect: Rect, size: Vec2) -> View {
        let zoom = fit_zoom(rect.size(), size);
        View { rect, zoom, origin: rect.center() - size * zoom / 2.0, size }
    }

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

    /// A content point held within the content's bounds ([`point_within`]).
    pub fn clamp(&self, point: Pos2) -> Pos2 {
        point_within(point, self.size)
    }

    /// A screen point in content units, held within the content's bounds: where a pointer
    /// off the content edits it.
    pub fn to_content_clamped(&self, point: Pos2) -> Pos2 {
        self.clamp(self.to_content(point))
    }

    /// The part of the content in view, in content units.
    pub fn shown(&self) -> Rect {
        Rect::from_two_pos(self.to_content(self.rect.min), self.to_content(self.rect.max))
    }

    /// The proportional font of text of the look's `size` drawn on the content at this
    /// frame's zoom, its size [`zoomed_size`].
    pub fn font(&self, size: f32) -> FontId {
        FontId::proportional(zoomed_size(size, self.zoom))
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
    /// The zoom buttons pressed (a fit aside), done next frame as [`Viewport::apply`] does.
    asks: Vec<ZoomAsk>,
    /// A part of the content asked to be fitted to the view, applied next frame.
    fit_area: Option<Rect>,
    /// The view of the last frame shown (the navigator's).
    last: Option<View>,
}

/// Which drags pan a [`Canvas`], and whether a double click fits it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pan {
    /// The middle or right button, or the left while Space is held ([`Canvas::space_held`]):
    /// a view with a drawing tool, the left button's presses being the program's.
    Secondary,
    /// Those and the left button always, and a double click fits: a view without a drawing
    /// tool (a picture looked at).
    Primary,
    /// None, and a double click does nothing: a diagram whose program reads every drag
    /// itself (a box moved, or the view panned with [`Canvas::pan_by`]). Its content's size
    /// changing (a box dragged out) does not fit it again: only the first frame,
    /// [`Canvas::fit`] and [`Canvas::fit_to`] do. The wheel still zooms.
    None,
}

/// What a [`Canvas::show`] gives: what the pointer did on the canvas and the frame's transform.
#[derive(Clone, Debug)]
pub struct CanvasResponse {
    /// What the pointer did on the canvas, on the screen.
    pub response: Response,
    /// The frame's transform between the content and the screen.
    pub view: View,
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
        Self {
            viewport: Viewport::new(zooms),
            fit,
            fitted_for: None,
            wanted: None,
            step: None,
            asks: Vec::new(),
            fit_area: None,
            last: None,
        }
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

    /// Fit `area` (of the content: a diagram's boxes, wherever they are) into the view, as far
    /// as the canvas's [`Fit`] allows, from the next frame.
    pub fn fit_to(&mut self, area: Rect) {
        self.fit_area = Some(area);
    }

    /// Move the content by `delta` on the screen, from the next frame: a drag the program
    /// read itself ([`Pan::None`]).
    pub fn pan_by(&mut self, delta: Vec2) {
        self.viewport.pan += delta;
    }

    /// Zoom by `factor` about the middle of the view, from the next frame.
    pub fn zoom_by(&mut self, factor: f32) {
        self.step = Some(self.step.unwrap_or(1.0) * factor);
    }

    /// Do what a zoom button asked, from the next frame, as [`Viewport::apply`] does: a step
    /// or 100 % about the middle of the view, or a fit.
    pub fn apply(&mut self, ask: ZoomAsk) {
        match ask {
            ZoomAsk::Fit => self.fit(),
            ask => self.asks.push(ask),
        }
    }

    /// Whether Space is held for the canvas in `ui`: the left button pans while it is. Not
    /// while a text field has the keyboard (Space held there is typing), nor under a modal or
    /// while a popup is open ([`crate::input::key_held`]).
    pub fn space_held(ui: &Ui) -> bool {
        crate::input::key_held(ui, egui::Key::Space)
    }

    /// The whole area left in `ui`, on the canvas colour, for content `size` across: what was
    /// asked done, then the drags that `pan` says pan (and a double click fit, with
    /// [`Pan::Primary`]) and the wheel or a pinch ([`wheel_zoom`]). What the pointer did and
    /// the frame's transform. Disabled with the `Ui`, the pointer neither pans nor zooms it (what
    /// the program asks still does), and where the look has a [`DisabledStyle`] its edge is
    /// dashed, the view inside it, so what the program draws in the view leaves it whole.
    pub fn show(&mut self, ui: &mut Ui, size: Vec2, pan: Pan) -> CanvasResponse {
        let (whole, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let rect = view_inside_edge(ui, whole);
        let size = size.max(Vec2::splat(1.0));
        self.asked(rect.size(), size, pan);
        let left = match pan {
            Pan::Secondary => Self::space_held(ui),
            Pan::Primary => true,
            Pan::None => false,
        };
        let panning = pan != Pan::None
            && (response.dragged_by(egui::PointerButton::Middle)
                || response.dragged_by(egui::PointerButton::Secondary)
                || (response.dragged_by(egui::PointerButton::Primary) && left));
        if panning {
            self.viewport.pan += response.drag_delta();
        }
        self.viewport.wheel(ui, &response);
        if response.double_clicked() && pan == Pan::Primary {
            self.fitted_for = None;
        }
        let view = self.viewport.view(rect, size);
        self.last = Some(view);
        ui.painter_at(rect).rect_filled(rect, 0.0, Palette::of(ui).canvas);
        CanvasResponse { response, view }
    }

    /// Do what was asked, in a view of `room` for content `size` across: a fit when first
    /// shown, when the content changed (unless the program moves it itself, [`Pan::None`]) or
    /// when one was asked, a zoom and centre, the zoom buttons, a zoom about the middle.
    fn asked(&mut self, room: Vec2, size: Vec2, pan: Pan) {
        let changed = self.fitted_for != Some(size) && (pan != Pan::None || self.fitted_for.is_none());
        if changed {
            self.viewport.fit(Rect::from_min_size(Pos2::ZERO, size), room, self.fit);
            self.fitted_for = Some(size);
        }
        if let Some(area) = self.fit_area.take() {
            self.viewport.fit(area, room, self.fit);
        }
        if let Some((zoom, centre)) = self.wanted.take() {
            self.viewport.centre_on(zoom, centre.unwrap_or((size / 2.0).to_pos2()), room);
        }
        for ask in self.asks.drain(..) {
            self.viewport.apply(ask, room);
        }
        if let Some(factor) = self.step.take() {
            // What is in the middle stays there.
            self.viewport.zoom_by(factor, room / 2.0);
        }
    }
}
