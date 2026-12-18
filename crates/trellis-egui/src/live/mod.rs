//! A live picture (issue #10): video, a camera, a stream already decoded, or what a program's
//! 3D renderer draws, shown in one view with its status.
//!
//! Two sources share the view ([`Live`]):
//!
//! - CPU frames: a [`FrameSlot`] any thread puts RGBA frames into. It keeps the newest only
//!   (a frame put over one not taken is dropped and counted), and wakes the view when a frame
//!   comes, so nothing is drawn again while none does. The view uploads it through
//!   [`crate::texture::Texture`], reusing one texture.
//! - GPU frames (feature `wgpu`, [`gpu`]): a target texture kept at the view's size in pixels,
//!   which the program renders into with eframe's wgpu device; shown without a copy.
//!
//! Two ways to look at it ([`Mode`]): as a picture panned and zoomed in a [`Canvas`] (video),
//! or as a 3D scene whose input (drags by each button, the wheel, keys, the pixel under the
//! pointer) is handed to the program for its camera ([`SceneInput`]). Two paces ([`Pace`]):
//! a frame when there is one (when a frame comes, or the program asks for one), or every
//! frame. The status ([`Status`]) is said in words over the picture, never by colour alone,
//! with the frame rate and dropped frames in the other corner when asked. Decoding and
//! streaming are the program's: Trellis takes decoded frames only.

#[cfg(feature = "wgpu")]
pub mod gpu;
mod input;
mod rate;
mod slot;
#[cfg(test)]
mod tests;

use std::time::Instant;

use egui::{Align2, Pos2, Rect, Response, Sense, TextureId, TextureOptions, Ui, Vec2, WidgetInfo, WidgetType};

use crate::canvas::{Canvas, View};
use crate::layout::{OverlayCorner, overlay_badge};
use crate::look::{BODY_SIZE, NO_TINT, Palette, SPACE_L, Tone, ink_on};
use crate::texture::Texture;

pub use crate::texture::PixelError as FrameError;
pub use input::SceneInput;
pub use rate::{FrameRate, RATE_WINDOW};
pub use slot::{Frame, FrameSlot, SlotStats};

/// What the source is doing, said in words over the picture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Status {
    /// Nothing asked for yet: waiting for the first frame.
    #[default]
    Waiting,
    /// Reaching the source.
    Connecting,
    /// Frames are coming.
    Playing,
    /// Stopped on the last frame, by the user.
    Paused,
    /// The source is reached but sends nothing.
    NoSignal,
    /// The source failed; why, in the user's words.
    Error(String),
}

impl Status {
    /// Its name, short, for the corner badge.
    pub fn word(&self) -> String {
        let id = match self {
            Status::Waiting => "trellis-live-waiting",
            Status::Connecting => "trellis-live-connecting",
            Status::Playing => "trellis-live-playing",
            Status::Paused => "trellis-live-paused",
            Status::NoSignal => "trellis-live-no-signal",
            Status::Error(_) => "trellis-live-error",
        };
        crate::words().text(id)
    }

    /// What it says in full: its name, with the reason for an error.
    pub fn detail(&self) -> String {
        match self {
            Status::Error(reason) if !reason.is_empty() => {
                crate::words().text_with("trellis-live-error-detail", &[("reason", reason.as_str().into())])
            }
            _ => self.word(),
        }
    }

    /// The tone of its badge: its name says it, the tone repeats it.
    pub fn tone(&self) -> Tone {
        match self {
            Status::Waiting | Status::Paused => Tone::Muted,
            Status::Connecting => Tone::Info,
            Status::Playing => Tone::Success,
            Status::NoSignal => Tone::Warning,
            Status::Error(_) => Tone::Danger,
        }
    }
}

/// How the view is looked at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// A picture in a [`Canvas`]: the wheel zooms, a drag pans, a double click fits; the
    /// canvas's zoom buttons work on [`Live::canvas_mut`].
    #[default]
    Canvas,
    /// A 3D scene: the picture fills the view, which moves nothing itself and hands its
    /// input to the program ([`LiveResponse::input`]).
    Scene,
}

/// When a new frame is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pace {
    /// Only when there is one: a CPU frame put, or a GPU frame asked for (the camera or data
    /// changed) or needed (the target is new). Nothing is drawn again meanwhile.
    #[default]
    OnDemand,
    /// Every frame: the view asks egui for the next one each time it is shown.
    Continuous,
}

/// What the view did this frame.
pub struct LiveResponse {
    /// What the pointer did on it.
    pub response: Response,
    /// The canvas's transform, in [`Mode::Canvas`]: frame pixels to the screen and back.
    pub view: Option<View>,
    /// The input for the program's camera, in [`Mode::Scene`].
    pub input: Option<SceneInput>,
    /// Whether a new frame was shown (uploaded, or rendered through [`gpu::GpuPass::frame`]).
    pub new_frame: bool,
}

/// The picture to draw: its texture and size in pixels.
#[derive(Clone, Copy, Debug)]
struct Picture {
    id: TextureId,
    size: Vec2,
}

/// A live view kept between frames: how it is looked at, its pace and status, its texture.
pub struct Live {
    /// Its name, for AccessKit.
    name: String,
    mode: Mode,
    pace: Pace,
    status: Status,
    /// Whether the status is shown in the top left corner.
    status_badge: bool,
    /// Whether the frame rate (and dropped frames) are shown in the top right corner.
    stats_badge: bool,
    /// The canvas, in [`Mode::Canvas`].
    canvas: Canvas,
    /// The CPU frames' texture.
    texture: Texture,
    /// When frames were shown, for their rate.
    rate: FrameRate,
    /// Whether a new GPU frame is wanted.
    due: bool,
    /// The context it was last shown in, to wake when a frame is asked for.
    ctx: Option<egui::Context>,
    /// The GPU target.
    #[cfg(feature = "wgpu")]
    target: gpu::Target,
    /// The GPU target's size when fixed, else the view's size in pixels.
    #[cfg(feature = "wgpu")]
    render_size: Option<[u32; 2]>,
}

impl Live {
    /// A view named `name` (for AccessKit), as a canvas, on demand, waiting, its status shown.
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            texture: Texture::new(format!("trellis-live {name}"), TextureOptions::LINEAR),
            name,
            mode: Mode::Canvas,
            pace: Pace::OnDemand,
            status: Status::Waiting,
            status_badge: true,
            stats_badge: false,
            canvas: Canvas::default(),
            rate: FrameRate::new(),
            due: true,
            ctx: None,
            #[cfg(feature = "wgpu")]
            target: gpu::Target::new(),
            #[cfg(feature = "wgpu")]
            render_size: None,
        }
    }

    /// The view looked at as `mode`.
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    /// The view drawing new frames at `pace`.
    pub fn pace(mut self, pace: Pace) -> Self {
        self.pace = pace;
        self
    }

    /// The view with the status badge shown or not (shown unless told).
    pub fn status_badge(mut self, shown: bool) -> Self {
        self.status_badge = shown;
        self
    }

    /// The view with the frame rate and dropped frames shown or not (hidden unless told).
    pub fn stats_badge(mut self, shown: bool) -> Self {
        self.stats_badge = shown;
        self
    }

    /// The GPU target at `size` pixels whatever the view's size (a picture in a canvas), or
    /// at the view's size in pixels with `None` (a 3D scene).
    #[cfg(feature = "wgpu")]
    pub fn render_size(mut self, size: Option<[u32; 2]>) -> Self {
        self.render_size = size;
        self
    }

    /// How it is looked at.
    pub fn current_mode(&self) -> Mode {
        self.mode
    }

    /// Look at it as `mode` from the next frame.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    /// Its pace.
    pub fn current_pace(&self) -> Pace {
        self.pace
    }

    /// Draw new frames at `pace` from the next frame.
    pub fn set_pace(&mut self, pace: Pace) {
        self.pace = pace;
    }

    /// What the source is doing.
    pub fn status(&self) -> &Status {
        &self.status
    }

    /// Say the source is doing `status`.
    pub fn set_status(&mut self, status: Status) {
        self.status = status;
    }

    /// The canvas, in [`Mode::Canvas`]: for its zoom buttons ([`crate::canvas::view_bar`]).
    pub fn canvas_mut(&mut self) -> &mut Canvas {
        &mut self.canvas
    }

    /// When the frames were shown.
    pub fn frame_rate(&self) -> &FrameRate {
        &self.rate
    }

    /// The CPU frames' texture, once a frame came.
    pub fn texture_id(&self) -> Option<TextureId> {
        self.texture.id()
    }

    /// The CPU frames' size in pixels, once a frame came.
    pub fn frame_size(&self) -> Option<[usize; 2]> {
        self.texture.size()
    }

    /// Ask for a new GPU frame (the camera or data changed outside the view's input) and wake
    /// the view to render it.
    pub fn request_frame(&mut self) {
        self.due = true;
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    /// Show the newest frame in `slot` over the area left in `ui`: uploaded when one came,
    /// the last one kept otherwise, the status over it. Putting a frame wakes the view; at
    /// [`Pace::Continuous`] it is drawn every frame.
    pub fn show_frames(&mut self, ui: &mut Ui, slot: &FrameSlot) -> LiveResponse {
        self.show_frames_at(ui, slot, Instant::now())
    }

    /// [`Live::show_frames`] with the frame's time given: a frame taken counts at `now`.
    pub fn show_frames_at(&mut self, ui: &mut Ui, slot: &FrameSlot, now: Instant) -> LiveResponse {
        let ctx = ui.ctx().clone();
        slot.attach(&ctx);
        let new_frame = match slot.take() {
            Some(frame) => {
                self.texture.set(&ctx, frame.into_image());
                self.rate.record(now);
                true
            }
            None => false,
        };
        self.ctx = Some(ctx);
        let picture = match (self.texture.id(), self.texture.size()) {
            (Some(id), Some([width, height])) => Some(Picture { id, size: Vec2::new(width as f32, height as f32) }),
            _ => None,
        };
        let mut response = self.view(ui, picture, Some(slot.stats().dropped), now);
        response.new_frame = new_frame;
        response
    }

    /// The view over the area left in `ui` with `picture` (none yet without), as a canvas or a
    /// scene, its status and figures over it (`dropped` for a slot's frames), named for
    /// AccessKit; the next frame asked for at [`Pace::Continuous`].
    fn view(&mut self, ui: &mut Ui, picture: Option<Picture>, dropped: Option<u64>, now: Instant) -> LiveResponse {
        let palette = Palette::of(ui);
        let (response, view, input) = match self.mode {
            Mode::Canvas => {
                let size = picture.map_or(Vec2::splat(1.0), |picture| picture.size);
                let (response, view) = self.canvas.show(ui, size, true);
                if let Some(picture) = picture {
                    paint(ui, view.rect, view.content_rect(), picture.id);
                }
                (response, Some(view), None)
            }
            Mode::Scene => {
                let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                // Opaque in every theme, glass included: the picture's ground.
                ui.painter_at(rect).rect_filled(rect, 0.0, palette.canvas);
                let size = picture.map_or(rect.size(), |picture| picture.size);
                let content = letterbox(rect, size);
                if let Some(picture) = picture {
                    paint(ui, rect, content, picture.id);
                }
                let input = input::read(ui, &response, content, size);
                (response, None, Some(input))
            }
        };
        let rect = response.rect;
        if picture.is_none() {
            self.message(ui, rect, &palette);
        }
        let figures = self.figures(dropped, now);
        if self.status_badge {
            overlay_badge(ui, rect, OverlayCorner::TopLeft, &self.status.word(), self.status.tone());
        }
        if let Some(figures) = &figures {
            overlay_badge(ui, rect, OverlayCorner::TopRight, figures, Tone::Muted);
        }
        self.describe(ui, &response, figures.as_deref());
        if self.pace == Pace::Continuous {
            ui.ctx().request_repaint();
        }
        LiveResponse { response, view, input, new_frame: false }
    }

    /// The status in full in the middle of a view at `rect` with no picture yet, in the ink
    /// that reads on the canvas.
    fn message(&self, ui: &Ui, rect: Rect, palette: &Palette) {
        let painter = ui.painter_at(rect);
        let ink = ink_on(palette.canvas);
        let wrap = (rect.width() - 2.0 * SPACE_L).max(1.0);
        let galley = painter.layout(self.status.detail(), egui::FontId::proportional(BODY_SIZE), ink, wrap);
        let at = Align2::CENTER_CENTER.anchor_size(rect.center(), galley.size()).min;
        painter.galley(at, galley, ink);
    }

    /// The frame rate and the frames dropped (`dropped`, for a slot's), when asked for and
    /// known at `now`.
    fn figures(&self, dropped: Option<u64>, now: Instant) -> Option<String> {
        if !self.stats_badge {
            return None;
        }
        let words = crate::words();
        let fps = self
            .rate
            .per_second(now)
            .map(|fps| words.text_with("trellis-live-fps", &[("fps", format!("{fps:.0}").as_str().into())]));
        let dropped = dropped
            .map(|count| words.text_with("trellis-live-dropped", &[("count", count.to_string().as_str().into())]));
        let parts: Vec<String> = fps.into_iter().chain(dropped).collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    }

    /// Name the view for AccessKit as an image, its status (and figures) as its description.
    fn describe(&self, ui: &Ui, response: &Response, figures: Option<&str>) {
        let (name, enabled) = (self.name.clone(), response.enabled());
        response.widget_info(move || WidgetInfo::labeled(WidgetType::Image, enabled, name.clone()));
        let mut description = self.status.detail();
        if let Some(figures) = figures {
            description = format!("{description}. {figures}");
        }
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_description(description));
    }
}

/// The texture `id` drawn whole at `content`, clipped to the view at `rect`.
fn paint(ui: &Ui, rect: Rect, content: Rect, id: TextureId) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter_at(rect).image(id, content, uv, NO_TINT);
}

/// A picture of `size` as large as fits in `rect` keeping its shape, centred.
fn letterbox(rect: Rect, size: Vec2) -> Rect {
    let size = size.max(Vec2::splat(1.0));
    let scale = (rect.width() / size.x).min(rect.height() / size.y).max(0.0);
    Rect::from_center_size(rect.center(), size * scale)
}
