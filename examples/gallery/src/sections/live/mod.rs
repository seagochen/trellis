//! Live: trellis::egui::live with synthetic sources only. CPU frames a thread computes from
//! their number, shown in a canvas with the status and frame rate; the six statuses; a cube
//! rendered with wgpu into the view's GPU target and turned by dragging, drawn only when
//! dragged, resized or the theme changes. A PNG shows one fixed frame and a fixed angle, with
//! no thread and a clock that steps a thirtieth of a second a frame.

mod cube;
mod synthetic;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use egui::{Ui, Vec2};
use trellis::egui::canvas::{self, ViewBar, ViewTool};
use trellis::egui::icons::Icon;
use trellis::egui::live::gpu::egui_wgpu::{RenderState, wgpu};
use trellis::egui::live::{FrameSlot, Live, Mode, Status};
use trellis::egui::look::{self as tokens, Look, Palette};
use trellis::egui::nav;

use super::{boxed, caption, group};
use cube::{Camera, Cube, Target};
use synthetic::{Producer, Seen};

/// The frame a PNG shows, and the statuses' pictures.
const SHOT_FRAME: u64 = 42;
/// A PNG's clock: a thirtieth of a second a frame.
const SHOT_STEP: Duration = Duration::from_nanos(1_000_000_000 / 30);
/// What the page says of its pictures.
const SYNTHETIC: &str = "Synthetic frames: a sliding gradient, a grid and a dot computed from the frame number, not a \
                         camera.";

/// What the CPU example's source is doing, as the page lets it be chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Playing,
    Paused,
    NoSignal,
}

/// The page's views, their sources and the cube.
pub struct State {
    /// Drawn for a PNG: no thread, the fixed frame and angle.
    shot: bool,
    /// eframe's wgpu device and renderer, for the cube.
    render_state: Option<RenderState>,
    /// The CPU example.
    video: Live,
    slot: FrameSlot,
    choice: Choice,
    playing: Arc<AtomicBool>,
    seen: Seen,
    producer: Option<Producer>,
    /// Why there is no thread, if the system gave none.
    no_thread: Option<String>,
    /// A PNG's clock and the frames shown so far.
    start: Instant,
    shown: u32,
    /// One small view per status.
    statuses: Vec<(Live, FrameSlot, &'static str)>,
    /// The GPU example.
    scene: Live,
    cube: Option<Cube>,
    camera: Camera,
    /// The theme the cube was last drawn in.
    drawn_for: Option<(bool, Look)>,
}

impl Default for State {
    fn default() -> Self {
        let statuses = [
            (Status::Waiting, "Status::Waiting"),
            (Status::Connecting, "Status::Connecting"),
            (Status::Playing, "Status::Playing"),
            (Status::Paused, "Status::Paused"),
            (Status::NoSignal, "Status::NoSignal"),
            (Status::Error("the camera closed the connection".to_string()), "Status::Error"),
        ]
        .into_iter()
        .map(|(status, name)| {
            let slot = FrameSlot::new();
            if matches!(status, Status::Playing | Status::Paused) {
                let _ = slot.put_rgba(synthetic::SIZE[0], synthetic::SIZE[1], &synthetic::frame(SHOT_FRAME));
            }
            let mut live = Live::new(name).mode(Mode::Scene);
            live.set_status(status);
            (live, slot, name)
        })
        .collect();
        Self {
            shot: false,
            render_state: None,
            video: Live::new("Synthetic camera").stats_badge(true),
            slot: FrameSlot::new(),
            choice: Choice::Playing,
            playing: Arc::new(AtomicBool::new(true)),
            seen: Seen::new(),
            producer: None,
            no_thread: None,
            start: Instant::now(),
            shown: 0,
            statuses,
            scene: scene_view(true),
            cube: None,
            camera: Camera::default(),
            drawn_for: None,
        }
    }
}

impl State {
    /// The page as a PNG shows it: no thread, a fixed frame, the cube at its first angle and
    /// no frame rate over it (its frames come when the size does, at no fixed time).
    pub fn for_shot() -> Self {
        let mut state = Self { shot: true, ..Self::default() };
        state.scene = scene_view(false);
        state
    }

    /// Draw the cube with `render_state`'s device.
    pub fn set_render_state(&mut self, render_state: RenderState) {
        self.render_state = Some(render_state);
    }
}

/// The GPU example's view: a 3D scene, rendering (its status), the frame rate shown when
/// `figures`.
fn scene_view(figures: bool) -> Live {
    let mut live = Live::new("Cube").mode(Mode::Scene).stats_badge(figures);
    live.set_status(Status::Playing);
    live
}

/// The zoom buttons' icons and keys.
fn bar() -> ViewBar<'static> {
    ViewBar {
        zoom_out: ViewTool::new(Icon::ZoomOut).keys("Ctrl+−"),
        zoom_in: ViewTool::new(Icon::ZoomIn).keys("Ctrl+="),
        fit: ViewTool::new(Icon::FitView).keys("Ctrl+0"),
    }
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    group(ui, "CPU frames in a canvas: FrameSlot, Mode::Canvas", |ui| video(ui, state));
    group(ui, "Every status, said in words", |ui| statuses(ui, state));
    group(ui, "A GPU scene: live::gpu, Mode::Scene, Pace::OnDemand", |ui| scene(ui, state));
}

/// The CPU example: the source's choice, the canvas with its zoom buttons.
fn video(ui: &mut Ui, state: &mut State) {
    caption(
        ui,
        &format!(
            "{SYNTHETIC} A thread puts them into a FrameSlot about 30 times a second; the view keeps the newest. Drag \
             to pan, scroll to zoom, double-click to fit."
        ),
    );
    if let Some(problem) = &state.no_thread {
        caption(ui, &format!("No thread for the frames: {problem}"));
    }
    let options = [(Choice::Playing, "Playing"), (Choice::Paused, "Paused"), (Choice::NoSignal, "No signal")];
    if let Some(choice) = nav::segmented(ui, state.choice, &options) {
        state.choice = choice;
    }
    ui.add_space(tokens::SPACE_S);
    let status = match state.choice {
        Choice::Playing => Status::Playing,
        Choice::Paused => Status::Paused,
        Choice::NoSignal => Status::NoSignal,
    };
    state.playing.store(state.choice == Choice::Playing, Ordering::Relaxed);
    state.video.set_status(status);
    feed(state);
    boxed(ui, 340.0, |ui| {
        ui.allocate_ui(Vec2::new(ui.available_width(), tokens::VIEW_BAR_HEIGHT), |ui| {
            canvas::view_bar(ui, state.video.canvas_mut(), &bar(), |_| {}, |_| {});
        });
        if state.shot {
            let now = state.start + SHOT_STEP * state.shown;
            state.shown += 1;
            state.video.show_frames_at(ui, &state.slot, now);
        } else {
            state.video.show_frames(ui, &state.slot);
        }
    });
}

/// Frames for the CPU example: the fixed one each frame of a PNG, else the thread started
/// once and told the page is shown.
fn feed(state: &mut State) {
    if state.shot {
        let _ = state.slot.put_rgba(synthetic::SIZE[0], synthetic::SIZE[1], &synthetic::frame(SHOT_FRAME));
        return;
    }
    state.seen.touch();
    if state.producer.is_none() && state.no_thread.is_none() {
        match Producer::start(state.slot.clone(), state.playing.clone(), state.seen.clone()) {
            Ok(producer) => state.producer = Some(producer),
            Err(error) => {
                state.no_thread = Some(error.to_string());
                state.video.set_status(Status::Error(error.to_string()));
            }
        }
    }
}

/// The six statuses, three a row: without a picture the status is said in full in the middle.
fn statuses(ui: &mut Ui, state: &mut State) {
    caption(ui, &format!("{SYNTHETIC} Playing and Paused have a picture; the others have none yet."));
    for row in state.statuses.chunks_mut(3) {
        ui.columns(row.len(), |columns| {
            for (column, (live, slot, name)) in columns.iter_mut().zip(row.iter_mut()) {
                caption(column, name);
                boxed(column, 150.0, |ui| {
                    live.show_frames(ui, slot);
                });
            }
        });
        ui.add_space(tokens::SPACE_M);
    }
}

/// The GPU example: the cube rendered into the view's target when a frame is due.
fn scene(ui: &mut Ui, state: &mut State) {
    caption(
        ui,
        "A cube rendered with wgpu (WGSL shader, depth buffer) into the view's target texture, shown without a copy. \
         Drag to turn it, scroll to move closer; it is drawn again only when dragged, resized or the theme changes.",
    );
    let Some(render_state) = state.render_state.clone() else {
        caption(ui, "No wgpu device here: the cube needs eframe's wgpu renderer.");
        return;
    };
    boxed(ui, 360.0, |ui| {
        let palette = Palette::of(ui);
        let theme = (palette.dark, palette.look);
        let mut pass = state.scene.show_gpu(ui, &render_state);
        if state.drawn_for != Some(theme) {
            pass.request_frame();
        }
        let (drag, scroll) = pass.input().map_or((Vec2::ZERO, 0.0), |input| (input.primary_drag, input.scroll.y));
        if !state.shot && state.camera.moved(drag, scroll) {
            pass.request_frame();
        }
        if let Some(frame) = pass.frame() {
            let cube = state.cube.get_or_insert_with(|| Cube::new(frame.device));
            let target = Target { device: frame.device, queue: frame.queue, view: frame.view, size: frame.size };
            cube.render(target, state.camera, faces(&palette), ground(&palette));
            state.drawn_for = Some(theme);
        }
        let _ = pass.finish();
    });
}

/// The cube's faces: the theme's first six series hues, sRGB-encoded.
fn faces(palette: &Palette) -> [[f32; 3]; 6] {
    let hues = palette.chart().categorical;
    std::array::from_fn(|face| {
        let hue = hues[face];
        [hue.r(), hue.g(), hue.b()].map(|channel| f32::from(channel) / 255.0)
    })
}

/// The scene's ground: the view's opaque canvas colour, sRGB-encoded as the target stores it.
fn ground(palette: &Palette) -> wgpu::Color {
    let [r, g, b] =
        [palette.canvas.r(), palette.canvas.g(), palette.canvas.b()].map(|channel| f64::from(channel) / 255.0);
    wgpu::Color { r, g, b, a: 1.0 }
}
