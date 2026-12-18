//! The live view's GPU source (feature `wgpu`): a target texture Trellis keeps at the view's
//! size in pixels, which the program's 3D renderer draws into with its own wgpu device and
//! egui then shows without a copy. The device and queue are eframe's ([`RenderState`]), so
//! the texture is registered with the same egui renderer that draws the window.
//!
//! The target is [`FORMAT`] (`Rgba8Unorm`, what egui's renderer samples): a shader writes
//! sRGB-encoded colours into [`GpuFrame::view`], or linear ones into
//! [`GpuFrame::srgb_view`] where the adapter allows such a view.

pub use egui_wgpu;
use egui_wgpu::{RenderState, wgpu};

use std::fmt;
use std::time::Instant;

use egui::{TextureId, Ui, Vec2};

use super::{Live, LiveResponse, Pace, Picture};

/// The target's format: what egui's wgpu renderer samples.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The same pixels read as sRGB: rendering linear colours through it encodes them.
pub const SRGB_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Why there is no target at the size asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetError {
    /// The view has no pixels: a side of zero (a collapsed panel).
    Empty {
        /// The size asked, in pixels.
        size: [u32; 2],
    },
    /// A side past the most the device allows for a 2D texture.
    TooLarge {
        /// The size asked, in pixels.
        size: [u32; 2],
        /// The device's most for either side.
        most: u32,
    },
}

impl fmt::Display for TargetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TargetError::Empty { size } => write!(f, "a target of {} × {} has no pixels", size[0], size[1]),
            TargetError::TooLarge { size, most } => {
                write!(f, "a target of {} × {} is past the device's {most} pixels a side", size[0], size[1])
            }
        }
    }
}

impl std::error::Error for TargetError {}

/// What preparing the target did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prepared {
    /// It was made and registered: the first frame.
    Created,
    /// It was made again at another size; its egui texture id stays.
    Rebuilt,
    /// It was kept as it was.
    Kept,
}

impl Prepared {
    /// Whether its pixels are new (and so empty): a frame must be rendered.
    pub fn is_new(self) -> bool {
        self != Prepared::Kept
    }
}

/// The texture made, its views and size.
struct Built {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    srgb_view: Option<wgpu::TextureView>,
    size: [u32; 2],
}

/// The target texture, kept between frames and registered as one egui texture.
#[derive(Default)]
pub struct Target {
    built: Option<Built>,
    id: Option<TextureId>,
}

/// The size in pixels of `points` shown at `pixels_per_point`, rounded to whole pixels.
pub fn pixel_size(points: Vec2, pixels_per_point: f32) -> [u32; 2] {
    let side = |points: f32| (points * pixels_per_point).round().max(0.0) as u32;
    [side(points.x), side(points.y)]
}

impl Target {
    /// No texture yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The target at `size` pixels on `render_state`'s device: made and registered the first
    /// time, made again when the size changed (the egui id kept), else kept; an error, and
    /// the texture kept as it was, for a size of zero or past the device's most.
    pub fn prepare(&mut self, render_state: &RenderState, size: [u32; 2]) -> Result<Prepared, TargetError> {
        if size[0] == 0 || size[1] == 0 {
            return Err(TargetError::Empty { size });
        }
        let most = render_state.device.limits().max_texture_dimension_2d;
        if size[0] > most || size[1] > most {
            return Err(TargetError::TooLarge { size, most });
        }
        if self.built.as_ref().is_some_and(|built| built.size == size) {
            return Ok(Prepared::Kept);
        }
        let built = build(render_state, size);
        let mut renderer = render_state.renderer.write();
        let prepared = match self.id {
            Some(id) => {
                renderer.update_egui_texture_from_wgpu_texture(
                    &render_state.device,
                    &built.view,
                    wgpu::FilterMode::Linear,
                    id,
                );
                Prepared::Rebuilt
            }
            None => {
                self.id =
                    Some(renderer.register_native_texture(&render_state.device, &built.view, wgpu::FilterMode::Linear));
                Prepared::Created
            }
        };
        self.built = Some(built);
        Ok(prepared)
    }

    /// Its egui texture id, once made.
    pub fn id(&self) -> Option<TextureId> {
        self.id
    }

    /// Its size in pixels, once made.
    pub fn size(&self) -> Option<[u32; 2]> {
        self.built.as_ref().map(|built| built.size)
    }

    /// The texture, once made.
    pub fn texture(&self) -> Option<&wgpu::Texture> {
        self.built.as_ref().map(|built| &built.texture)
    }

    /// Its view in [`FORMAT`], once made.
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        self.built.as_ref().map(|built| &built.view)
    }

    /// Its view in [`SRGB_FORMAT`], once made, where the adapter allows one.
    pub fn srgb_view(&self) -> Option<&wgpu::TextureView> {
        self.built.as_ref().and_then(|built| built.srgb_view.as_ref())
    }

    /// Free the texture and its egui id from `render_state`'s renderer (when the view goes
    /// away for good: a target dropped without this keeps one texture until the renderer
    /// does).
    pub fn release(&mut self, render_state: &RenderState) {
        if let Some(id) = self.id.take() {
            render_state.renderer.write().free_texture(&id);
        }
        self.built = None;
    }
}

/// A texture of `size` in [`FORMAT`] on `render_state`'s device, rendered into and sampled,
/// with an sRGB view where the adapter allows views of another format.
fn build(render_state: &RenderState, size: [u32; 2]) -> Built {
    let srgb = render_state.adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::VIEW_FORMATS);
    let view_formats: &[wgpu::TextureFormat] = if srgb { &[SRGB_FORMAT] } else { &[] };
    let texture = render_state.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("trellis-live-target"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let srgb_view = srgb
        .then(|| texture.create_view(&wgpu::TextureViewDescriptor { format: Some(SRGB_FORMAT), ..Default::default() }));
    Built { texture, view, srgb_view, size }
}

/// A frame to render: the program's device and queue, the target and its size.
pub struct GpuFrame<'a> {
    /// The device the target was made on (eframe's).
    pub device: &'a wgpu::Device,
    /// Its queue: submit the frame's commands here.
    pub queue: &'a wgpu::Queue,
    /// The target texture.
    pub texture: &'a wgpu::Texture,
    /// The target in [`FORMAT`]: write sRGB-encoded colours.
    pub view: &'a wgpu::TextureView,
    /// The target in [`SRGB_FORMAT`], where the adapter allows: write linear colours.
    pub srgb_view: Option<&'a wgpu::TextureView>,
    /// Its size in pixels.
    pub size: [u32; 2],
}

/// One frame of a view showing the GPU target: what the pointer and keyboard did, and the
/// frame to render when one is due.
pub struct GpuPass<'a> {
    live: &'a mut Live,
    render_state: &'a RenderState,
    prepared: Result<Prepared, TargetError>,
    response: LiveResponse,
    now: Instant,
}

impl GpuPass<'_> {
    /// What the view did this frame: its response, the 2D view or the 3D input.
    pub fn response(&self) -> &LiveResponse {
        &self.response
    }

    /// The 3D input, in [`Mode::Scene`](super::Mode::Scene).
    pub fn input(&self) -> Option<&super::SceneInput> {
        self.response.input.as_ref()
    }

    /// What preparing the target did, or why there is none at the view's size.
    pub fn prepared(&self) -> Result<Prepared, TargetError> {
        self.prepared
    }

    /// Ask for a frame now (the camera or the data changed): [`GpuPass::frame`] gives one.
    pub fn request_frame(&mut self) {
        self.live.due = true;
    }

    /// The frame to render, when one is due: every frame at [`Pace::Continuous`]; else when
    /// asked for, and when the target is new (first shown, resized, another DPI). `None`
    /// without a target.
    pub fn frame(&mut self) -> Option<GpuFrame<'_>> {
        let due = self.live.due || self.live.pace == Pace::Continuous;
        if !due || self.prepared.is_err() {
            return None;
        }
        let target = &self.live.target;
        let (Some(texture), Some(view), Some(size)) = (target.texture(), target.view(), target.size()) else {
            return None;
        };
        self.live.due = false;
        self.live.rate.record(self.now);
        self.response.new_frame = true;
        Some(GpuFrame {
            device: &self.render_state.device,
            queue: &self.render_state.queue,
            texture,
            view,
            srgb_view: self.live.target.srgb_view(),
            size,
        })
    }

    /// What the view did this frame (whether a frame was rendered included).
    pub fn finish(self) -> LiveResponse {
        self.response
    }
}

impl Live {
    /// Show the GPU target over the area left in `ui`: made or rebuilt at the view's size in
    /// pixels (or the size given by [`Live::render_size`]) on `render_state`'s device, drawn
    /// as the view's picture, the status over it. Render into [`GpuPass::frame`] when it
    /// gives one; the picture is drawn after, at the end of egui's frame.
    pub fn show_gpu<'a>(&'a mut self, ui: &mut Ui, render_state: &'a RenderState) -> GpuPass<'a> {
        self.show_gpu_at(ui, render_state, Instant::now())
    }

    /// [`Live::show_gpu`] with the frame's time given: a frame rendered counts at `now`.
    pub fn show_gpu_at<'a>(&'a mut self, ui: &mut Ui, render_state: &'a RenderState, now: Instant) -> GpuPass<'a> {
        self.ctx = Some(ui.ctx().clone());
        let size = self.render_size.unwrap_or_else(|| pixel_size(ui.available_size(), ui.ctx().pixels_per_point()));
        let prepared = self.target.prepare(render_state, size);
        if prepared.is_ok_and(Prepared::is_new) {
            self.due = true;
        }
        let picture = match (self.target.id(), self.target.size()) {
            (Some(id), Some([width, height])) if prepared.is_ok() => {
                Some(Picture { id, size: Vec2::new(width as f32, height as f32) })
            }
            _ => None,
        };
        let response = self.view(ui, picture, None, now);
        GpuPass { live: self, render_state, prepared, response, now }
    }

    /// Free the GPU target from `render_state`'s renderer ([`Target::release`]).
    pub fn release_gpu(&mut self, render_state: &RenderState) {
        self.target.release(render_state);
    }

    /// The GPU target.
    pub fn target(&self) -> &Target {
        &self.target
    }
}
