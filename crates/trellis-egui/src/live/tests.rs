//! The live view: frames handed across threads, the newest kept and the rest counted, waking
//! only when a frame comes, sizes changing, bytes that do not fit refused; the 3D input
//! handed on; the two paces; the status in words in every theme, on an opaque ground, named
//! for AccessKit; the GPU target made and remade at the view's pixels (feature `wgpu`).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::*;
use crate::look::Theme;
use crate::testing::{fills, frame_ctx, texts};
use crate::texture::PixelError;

/// A frame of `size` whose every pixel is `value` grey, opaque.
fn frame(size: [usize; 2], value: u8) -> Frame {
    let rgba: Vec<u8> = [value, value, value, 255].repeat(size[0] * size[1]);
    Frame::from_rgba(size[0], size[1], &rgba).expect("the pixels fill the size")
}

/// How many times `ctx` asks to be drawn again, counted from now.
fn repaints(ctx: &egui::Context) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let counter = count.clone();
    ctx.set_request_repaint_callback(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    count
}

#[test]
#[expect(clippy::disallowed_methods, reason = "the frame's grey, made from the number the test wrote")]
fn the_slot_is_shared_across_threads_and_keeps_only_the_newest_frame() {
    fn shared<T: Send + Sync + Clone>() {}
    shared::<FrameSlot>();
    let slot = FrameSlot::new();
    let producer = slot.clone();
    std::thread::spawn(move || {
        for value in 1..=5 {
            producer.put(frame([2, 2], value));
        }
    })
    .join()
    .expect("the producer thread does not panic");
    let taken = slot.take().expect("a frame was put");
    assert_eq!(taken.size(), [2, 2]);
    assert_eq!(taken.into_image().pixels[0], egui::Color32::from_gray(5), "the newest frame");
    assert!(slot.take().is_none(), "taken once");
    assert_eq!(slot.stats(), SlotStats { received: 5, taken: 1, dropped: 4 });
}

#[test]
fn bytes_that_do_not_fit_the_size_are_refused_and_nothing_is_put() {
    let slot = FrameSlot::new();
    assert_eq!(slot.put_rgba(2, 2, &[0; 15]), Err(PixelError::Length { width: 2, height: 2, expected: 16, found: 15 }));
    assert_eq!(slot.put_rgba(0, 2, &[]), Err(PixelError::Empty { width: 0, height: 2 }));
    assert!(Frame::from_image(egui::ColorImage::new([0, 0], Vec::new())).is_err());
    assert_eq!(slot.stats(), SlotStats::default());
    assert_eq!(slot.put_rgba(2, 2, &[9; 16]), Ok(()));
    assert_eq!(slot.stats().received, 1);
}

#[test]
fn the_view_wakes_when_a_frame_is_put_and_not_otherwise() {
    let ctx = crate::testing::themed(false);
    let slot = FrameSlot::new();
    let mut live = Live::new("camera");
    for _ in 0..3 {
        frame_ctx(&ctx, vec![], |ui| {
            live.show_frames(ui, &slot);
        });
    }
    let count = repaints(&ctx);
    let mut shown = Vec::new();
    for _ in 0..3 {
        frame_ctx(&ctx, vec![], |ui| shown.push(live.show_frames(ui, &slot).new_frame));
    }
    assert_eq!(count.load(Ordering::SeqCst), 0, "no frame, no repaint");
    let producer = slot.clone();
    std::thread::spawn(move || producer.put(frame([4, 3], 7))).join().expect("the producer thread does not panic");
    assert_eq!(count.load(Ordering::SeqCst), 1, "a frame put wakes the view");
    frame_ctx(&ctx, vec![], |ui| shown.push(live.show_frames(ui, &slot).new_frame));
    assert_eq!(shown, [false, false, false, true]);
    assert_eq!(live.frame_size(), Some([4, 3]));
}

#[test]
fn continuous_pace_asks_for_every_frame() {
    let ctx = crate::testing::themed(true);
    let slot = FrameSlot::new();
    let mut live = Live::new("scene").pace(Pace::Continuous);
    frame_ctx(&ctx, vec![], |ui| {
        live.show_frames(ui, &slot);
    });
    let count = repaints(&ctx);
    for _ in 0..4 {
        frame_ctx(&ctx, vec![], |ui| {
            live.show_frames(ui, &slot);
        });
    }
    assert!(count.load(Ordering::SeqCst) >= 4, "{}", count.load(Ordering::SeqCst));
}

#[test]
fn a_new_frame_size_keeps_the_texture_and_fits_the_canvas_again() {
    let ctx = crate::testing::themed(false);
    let slot = FrameSlot::new();
    let mut live = Live::new("video");
    slot.put(frame([40, 30], 1));
    let mut view = None;
    frame_ctx(&ctx, vec![], |ui| view = live.show_frames(ui, &slot).view);
    let (id, first) = (live.texture_id(), view.expect("a frame is shown"));
    assert_eq!(first.size, Vec2::new(40.0, 30.0));
    slot.put(frame([80, 20], 2));
    frame_ctx(&ctx, vec![], |ui| view = live.show_frames(ui, &slot).view);
    let second = view.expect("a frame is shown");
    assert_eq!((live.texture_id(), live.frame_size()), (id, Some([80, 20])));
    assert_eq!(second.size, Vec2::new(80.0, 20.0));
    // Fitted again to the new shape: the wider picture fills the width.
    assert!((second.content_rect().width() - (second.rect.width() - 2.0 * crate::look::CANVAS_FIT_MARGIN)).abs() < 0.5);
}

#[test]
fn the_figures_show_the_rate_and_the_dropped_frames() {
    let ctx = crate::testing::themed(false);
    let slot = FrameSlot::new();
    let mut live = Live::new("video").stats_badge(true);
    let start = Instant::now();
    let mut output = None;
    for at in 0..=30 {
        slot.put(frame([8, 8], 3));
        if at == 30 {
            slot.put(frame([8, 8], 4));
        }
        let now = start + Duration::from_secs_f32(at as f32 / 30.0);
        output = Some(frame_ctx(&ctx, vec![], |ui| {
            live.show_frames_at(ui, &slot, now);
        }));
    }
    let said = texts(&output.expect("31 frames were run").shapes);
    assert!(said.iter().any(|text| text == "30 fps · 1 dropped"), "{said:?}");
}

/// A harness showing a 3D scene from `slot`, its input kept in the state.
fn scene(slot: FrameSlot) -> Harness<'static, Option<SceneInput>> {
    let mut live = Live::new("scene").mode(Mode::Scene);
    Harness::builder().with_size(Vec2::new(400.0, 300.0)).with_pixels_per_point(2.0).build_ui_state(
        move |ui, input: &mut Option<SceneInput>| {
            *input = live.show_frames(ui, &slot).input;
        },
        None,
    )
}

/// The input of the next frame, after `events`.
fn after(harness: &mut Harness<'static, Option<SceneInput>>, events: Vec<Event>) -> SceneInput {
    for event in events {
        harness.event(event);
    }
    harness.step();
    harness.state().clone().expect("a scene view always hands on input")
}

/// `button` pressed or released at `pos`.
fn button(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }
}

#[test]
fn a_scene_hands_on_drags_by_each_button_the_wheel_and_the_pixel_under_the_pointer() {
    let slot = FrameSlot::new();
    // A picture of 800 × 600 pixels filling the 400 × 300 view: 2 pixels a point.
    slot.put(frame([800, 600], 9));
    let mut harness = scene(slot);
    harness.step();
    let first = after(&mut harness, vec![Event::PointerMoved(Pos2::new(100.0, 50.0))])
        .hover
        .expect("the pointer is over the picture");
    let input = after(&mut harness, vec![Event::PointerMoved(Pos2::new(110.0, 55.0))]);
    let moved = input.hover.map(|second| second - first).expect("the pointer is over the picture");
    assert!((moved - Vec2::new(20.0, 10.0)).length() <= 1.5, "about two pixels a point: {moved:?}");
    assert!(!input.moves());
    assert_eq!(after(&mut harness, vec![Event::PointerMoved(Pos2::new(1.0, 1.0))]).hover, None, "off the picture");
    for (pressed, field) in
        [(PointerButton::Primary, 0_usize), (PointerButton::Secondary, 1), (PointerButton::Middle, 2)]
    {
        let start = Pos2::new(100.0, 100.0);
        after(&mut harness, vec![Event::PointerMoved(start), button(start, pressed, true)]);
        let mut moved = Vec2::ZERO;
        for step in 1..=4 {
            let input = after(&mut harness, vec![Event::PointerMoved(start + Vec2::new(10.0, 5.0) * step as f32)]);
            moved += [input.primary_drag, input.secondary_drag, input.middle_drag][field];
        }
        after(&mut harness, vec![button(start + Vec2::new(40.0, 20.0), pressed, false)]);
        assert_eq!(moved, Vec2::new(40.0, 20.0), "{pressed:?}");
    }
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -30.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    let mut scrolled = Vec2::ZERO;
    for _ in 0..30 {
        scrolled += after(&mut harness, vec![]).scroll;
    }
    assert!((scrolled.y + 30.0).abs() < 0.5, "{scrolled:?}");
}

#[test]
fn a_canvas_zooms_with_a_pinch_and_the_wheel_and_a_double_click_fits_it_again() {
    let slot = FrameSlot::new();
    slot.put(frame([80, 60], 5));
    let mut harness = Harness::builder().with_size(Vec2::new(400.0, 300.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        move |ui, live: &mut Live| {
            live.show_frames(ui, &slot);
        },
        Live::new("video"),
    );
    harness.run_steps(2);
    let fitted = harness.state_mut().canvas_mut().zoom();
    let over = Pos2::new(200.0, 150.0);
    harness.hover_at(over);
    harness.event(Event::Zoom(2.0));
    harness.run_steps(2);
    assert!((harness.state_mut().canvas_mut().zoom() - fitted * 2.0).abs() < 1e-4, "a pinch zooms");
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(0.0, 120.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(60);
    assert!(harness.state_mut().canvas_mut().zoom() > fitted * 2.0, "the wheel up zooms in");
    for pressed in [true, false, true, false] {
        harness.event(button(over, PointerButton::Primary, pressed));
        harness.step();
    }
    harness.run_steps(2);
    assert_eq!(harness.state_mut().canvas_mut().zoom(), fitted, "a double click fits again");
}

#[test]
fn the_pixel_under_the_pointer_is_counted_from_the_picture_s_top_left() {
    // A picture of 200 × 100 pixels letterboxed into a view 100 × 80 at (10, 5): shown at
    // (10, 20), 100 × 50.
    let view =
        View::fitted(egui::Rect::from_min_size(Pos2::new(10.0, 5.0), Vec2::new(100.0, 80.0)), Vec2::new(200.0, 100.0));
    assert_eq!(view.content_rect(), egui::Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(100.0, 50.0)));
    assert_eq!(input::pixel_at(&view, Pos2::new(60.0, 45.0)), Some(Pos2::new(100.0, 50.0)));
    assert_eq!(input::pixel_at(&view, Pos2::new(10.0, 20.0)), Some(Pos2::ZERO));
    assert_eq!(input::pixel_at(&view, Pos2::new(110.0, 70.0)), Some(Pos2::new(199.0, 99.0)), "its last");
    assert_eq!(input::pixel_at(&view, Pos2::new(9.0, 45.0)), None);
}

#[test]
fn a_scene_takes_focus_on_a_click_and_hands_on_its_keys() {
    let slot = FrameSlot::new();
    let mut harness = scene(slot);
    harness.step();
    let at = Pos2::new(200.0, 150.0);
    assert!(!after(&mut harness, vec![Event::PointerMoved(at)]).focused);
    after(&mut harness, vec![button(at, PointerButton::Primary, true)]);
    let input = after(&mut harness, vec![button(at, PointerButton::Primary, false)]);
    let input = if input.focused { input } else { after(&mut harness, vec![]) };
    assert!(input.focused);
    let shift = Modifiers::SHIFT;
    let input = after(
        &mut harness,
        vec![
            Event::ModifiersChanged(shift),
            Event::Key { key: Key::W, physical_key: None, pressed: true, repeat: false, modifiers: shift },
        ],
    );
    assert_eq!(input.pressed, [Key::W]);
    assert_eq!(input.held, [Key::W]);
    assert!(input.modifiers.shift && input.moves());
    // The arrows stay with the view rather than moving the focus.
    let input = after(&mut harness, vec![crate::testing::key(Key::ArrowLeft)]);
    assert!(input.focused && input.pressed == [Key::ArrowLeft]);
}

/// What covers a scene in [`a_scene_hands_on_no_key_under_a_popup_or_a_modal`].
#[derive(Clone, Copy, PartialEq)]
enum Cover {
    None,
    Popup,
    Modal,
}

/// A scene holding focus hands on no key while a popup is open or a modal is over it
/// (`crate::input::keys_reach`); with the cover gone, its keys come again.
#[test]
fn a_scene_hands_on_no_key_under_a_popup_or_a_modal() {
    type State = (Option<SceneInput>, Cover);
    let slot = FrameSlot::new();
    let mut live = Live::new("scene").mode(Mode::Scene);
    let mut harness = Harness::builder().with_size(Vec2::new(400.0, 300.0)).build_ui_state(
        move |ui, (input, cover): &mut State| {
            *input = live.show_frames(ui, &slot).input;
            match cover {
                Cover::None => egui::Popup::close_all(ui.ctx()),
                Cover::Popup => egui::Popup::open_id(ui.ctx(), egui::Id::new("a-popup")),
                Cover::Modal => {
                    crate::dialog::Dialog::new(egui::Id::new("over-scene"), "Over")
                        .show(ui.ctx(), |dialog| dialog.body(|ui| ui.label("x")));
                }
            }
        },
        (None, Cover::None),
    );
    let step = |harness: &mut Harness<'static, State>, events: Vec<Event>| {
        for event in events {
            harness.event(event);
        }
        harness.step();
        harness.state().0.clone().expect("a scene view always hands on input")
    };
    let at = Pos2::new(200.0, 150.0);
    for cover in [Cover::Popup, Cover::Modal] {
        harness.state_mut().1 = Cover::None;
        step(&mut harness, vec![Event::PointerMoved(at)]);
        step(&mut harness, vec![button(at, PointerButton::Primary, true)]);
        step(&mut harness, vec![button(at, PointerButton::Primary, false)]);
        assert!(step(&mut harness, Vec::new()).focused);
        assert_eq!(step(&mut harness, vec![crate::testing::key(Key::D)]).pressed, [Key::D], "uncovered");
        harness.state_mut().1 = cover;
        step(&mut harness, Vec::new());
        step(&mut harness, Vec::new());
        let input = step(&mut harness, vec![crate::testing::key(Key::W)]);
        assert!(input.pressed.is_empty() && input.held.is_empty(), "covered: {input:?}");
    }
}

#[test]
fn every_status_is_said_in_words_on_an_opaque_ground_in_every_theme() {
    let statuses = [
        Status::Waiting,
        Status::Connecting,
        Status::Playing,
        Status::Paused,
        Status::NoSignal,
        Status::Error("the camera closed the connection".to_string()),
    ];
    for theme in Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let palette = theme.palette();
        assert_eq!(palette.canvas.a(), 255, "{theme:?}");
        for status in &statuses {
            for mode in [Mode::Canvas, Mode::Scene] {
                let mut live = Live::new("view").mode(mode);
                live.set_status(status.clone());
                let slot = FrameSlot::new();
                let output = frame_ctx(&ctx, vec![], |ui| {
                    live.show_frames(ui, &slot);
                });
                let said = texts(&output.shapes);
                assert!(said.contains(&status.word()), "{theme:?} {status:?}: {said:?}");
                assert!(said.contains(&status.detail()), "the message in the middle: {said:?}");
                let ground = fills(&output.shapes).into_iter().any(|(rect, fill)| {
                    fill == palette.canvas && rect.width() >= crate::testing::screen().width() - 1.0
                });
                assert!(ground, "{theme:?} {mode:?}: the picture's ground");
                let (badge, ink) = status.tone().solid(&palette);
                assert!(fills(&output.shapes).iter().any(|(_, fill)| *fill == badge), "{theme:?} {status:?}");
                assert_ne!(badge, ink);
            }
        }
    }
    assert!(Status::Error("lost".into()).detail().contains("lost"));
}

#[test]
fn the_view_is_an_image_named_with_its_status_described() {
    let slot = FrameSlot::new();
    let mut live = Live::new("Line camera");
    live.set_status(Status::NoSignal);
    let harness = Harness::new_ui(move |ui| {
        live.show_frames(ui, &slot);
    });
    let node = harness.get_by_role(Role::Image);
    assert_eq!(node.accesskit_node().label().as_deref(), Some("Line camera"));
    assert_eq!(node.accesskit_node().description().as_deref(), Some(Status::NoSignal.detail().as_str()));
}

#[cfg(feature = "wgpu")]
mod gpu {
    //! The GPU target on a headless device: when wgpu finds no adapter (a machine without a
    //! GPU or a software rasteriser), these pass without trying it; every other failure fails.

    use std::future::Future;
    use std::task::{Poll, Waker};

    use egui_wgpu::RenderState;

    use super::*;
    use crate::live::gpu::{Prepared, TargetError, pixel_size};

    /// `future` run to its end on this thread: wgpu's native futures are ready at once, so
    /// polling with a waker that does nothing is enough; `None` if it never is.
    fn block_on<F: Future>(future: F) -> Option<F::Output> {
        let mut future = std::pin::pin!(future);
        let mut context = std::task::Context::from_waker(Waker::noop());
        for _ in 0..2000 {
            if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
                return Some(output);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        None
    }

    /// A render state on any adapter wgpu finds, or `None` when it finds no adapter at all:
    /// the one case in which these tests pass without trying the target. Any other failure
    /// (a future that never ends, an adapter whose device cannot be had) fails the test.
    fn render_state() -> Option<RenderState> {
        let setup = egui_wgpu::WgpuSetup::without_display_handle();
        let instance = block_on(setup.new_instance()).expect("wgpu's native instance is ready at once");
        let config = egui_wgpu::WgpuConfiguration { wgpu_setup: setup, ..Default::default() };
        let created = block_on(RenderState::create(&config, &instance, None, egui_wgpu::RendererOptions::default()))
            .expect("wgpu's native adapter and device requests are ready at once");
        match created {
            Ok(state) => Some(state),
            Err(error) => {
                assert!(
                    matches!(error, egui_wgpu::WgpuError::RequestAdapterError(_)),
                    "an adapter was found but could not be used: {error}"
                );
                None
            }
        }
    }

    #[test]
    fn sizes_in_pixels_follow_the_points_and_the_dpi() {
        assert_eq!(pixel_size(Vec2::new(100.0, 50.0), 1.0), [100, 50]);
        assert_eq!(pixel_size(Vec2::new(100.5, 50.0), 1.5), [151, 75]);
        assert_eq!(pixel_size(Vec2::new(-3.0, 0.0), 2.0), [0, 0]);
    }

    #[test]
    fn the_target_is_made_kept_and_remade_under_one_id_and_refuses_sizes_it_cannot_take() {
        let Some(state) = render_state() else { return };
        let mut target = crate::live::gpu::Target::new();
        assert_eq!(target.prepare(&state, [64, 32]), Ok(Prepared::Created));
        let id = target.id();
        assert!(id.is_some() && target.view().is_some());
        assert!(
            state.renderer.read().texture(&id.expect("the target was created")).is_some(),
            "registered with egui's renderer"
        );
        assert_eq!(target.prepare(&state, [64, 32]), Ok(Prepared::Kept));
        assert_eq!(target.prepare(&state, [128, 48]), Ok(Prepared::Rebuilt));
        assert_eq!((target.id(), target.size()), (id, Some([128, 48])));
        assert_eq!(target.texture().map(|texture| (texture.width(), texture.height())), Some((128, 48)));
        assert_eq!(target.prepare(&state, [0, 10]), Err(TargetError::Empty { size: [0, 10] }));
        let most = state.device.limits().max_texture_dimension_2d;
        assert_eq!(target.prepare(&state, [most + 1, 1]), Err(TargetError::TooLarge { size: [most + 1, 1], most }));
        assert_eq!(target.size(), Some([128, 48]), "kept through a refused size");
        target.release(&state);
        assert!(state.renderer.read().texture(&id.expect("the target was created")).is_none());
    }

    /// One frame of `live` in `ctx` showing the GPU target: what preparing it did, its size,
    /// and whether a frame was given to render (after `ask` asked for one or not).
    fn gpu_frame(
        ctx: &egui::Context,
        live: &mut Live,
        state: &RenderState,
        ask: bool,
    ) -> (Result<Prepared, TargetError>, Option<[u32; 2]>) {
        let mut result = (Err(TargetError::Empty { size: [0, 0] }), None);
        frame_ctx(ctx, vec![], |ui| {
            let mut pass = live.show_gpu(ui, state);
            if ask {
                pass.request_frame();
            }
            let prepared = pass.prepared();
            let rendered = pass.frame().map(|frame| frame.size);
            result = (prepared, rendered);
        });
        result
    }

    #[test]
    fn the_view_s_target_follows_its_pixels_and_frames_come_when_due() {
        let Some(state) = render_state() else { return };
        let ctx = crate::testing::themed(true);
        frame_ctx(&ctx, vec![], |_| {});
        ctx.set_pixels_per_point(2.0);
        frame_ctx(&ctx, vec![], |_| {});
        let mut live = Live::new("scene").mode(Mode::Scene);
        let (prepared, rendered) = gpu_frame(&ctx, &mut live, &state, false);
        let size = live.target().size().expect("the target was created");
        assert_eq!(prepared, Ok(Prepared::Created));
        assert_eq!(rendered, Some(size), "a new target is rendered into");
        let available = crate::testing::screen().size() * 2.0;
        assert!((size[0] as f32 - available.x).abs() <= 2.0 && size[1] > 0, "{size:?}");
        let count = repaints(&ctx);
        assert_eq!(gpu_frame(&ctx, &mut live, &state, false), (Ok(Prepared::Kept), None), "nothing asked");
        assert_eq!(count.load(Ordering::SeqCst), 0, "on demand: no frame asked, no repaint");
        assert_eq!(gpu_frame(&ctx, &mut live, &state, true).1, Some(size), "asked");
        // Another DPI: the target is remade at the new pixels and drawn again.
        ctx.set_pixels_per_point(1.0);
        frame_ctx(&ctx, vec![], |_| {});
        let (prepared, rendered) = gpu_frame(&ctx, &mut live, &state, false);
        assert_eq!(prepared, Ok(Prepared::Rebuilt));
        assert!(rendered.is_some_and(|half| half[0] < size[0]), "{rendered:?}");
        live.set_pace(Pace::Continuous);
        assert!(gpu_frame(&ctx, &mut live, &state, false).1.is_some());
        assert!(gpu_frame(&ctx, &mut live, &state, false).1.is_some(), "every frame");
        live.release_gpu(&state);
    }

    #[test]
    fn a_view_with_no_room_has_no_target_and_no_frame() {
        let Some(state) = render_state() else { return };
        let ctx = crate::testing::themed(false);
        let mut live = Live::new("scene").mode(Mode::Scene).render_size(Some([0, 0]));
        let (prepared, rendered) = gpu_frame(&ctx, &mut live, &state, true);
        assert_eq!(prepared, Err(TargetError::Empty { size: [0, 0] }));
        assert_eq!(rendered, None);
    }

    /// What a texture sends egui reaches the renderer whole: an image with no pixels is
    /// refused before it, as wgpu would stop the program on a texture of no size.
    #[test]
    fn a_texture_s_uploads_reach_the_renderer_and_one_with_no_pixels_never_does() {
        let Some(state) = render_state() else { return };
        let ctx = egui::Context::default();
        let mut texture = crate::texture::Texture::new("renderer", egui::TextureOptions::LINEAR);
        let grey = |size: [usize; 2]| egui::ColorImage::new(size, vec![egui::Color32::GRAY; size[0] * size[1]]);
        assert_eq!(texture.set(&ctx, grey([0, 0])), Err(PixelError::Empty { width: 0, height: 0 }));
        assert!(texture.set(&ctx, grey([4, 3])).is_ok());
        assert!(texture.set_region([1, 1], grey([0, 2])).is_err());
        assert!(texture.set_region([1, 1], grey([2, 2])).is_ok());
        let id = texture.id().expect("the texture was made");
        let mut delta = ctx.tex_manager().write().take_delta();
        let mut renderer = state.renderer.write();
        for set in delta.set.get(&id).into_iter().flatten() {
            renderer.update_texture(&state.device, &state.queue, id, set);
        }
        assert!(renderer.texture(&id).is_some(), "the renderer holds it");
        drop(renderer);
        delta.clear();
    }
}

/// Disabled, a scene takes no drag and hands on no hover; under high contrast its edge is
/// dashed in the look's disabled colour, its picture inside the edge.
#[test]
fn a_disabled_scene_takes_no_pointer_and_is_dashed_under_high_contrast() {
    for theme in Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let mut live = Live::new("scene").mode(Mode::Scene);
        let slot = FrameSlot::new();
        let mut input = None;
        let mut run = |events: Vec<Event>| {
            frame_ctx(&ctx, events, |ui| {
                input = crate::layout::enabled(ui, false, |ui| live.show_frames(ui, &slot)).inner.input;
            })
        };
        let at = Pos2::new(300.0, 200.0);
        run(Vec::new());
        run(vec![Event::PointerMoved(at), button(at, PointerButton::Primary, true)]);
        let output = run(vec![Event::PointerMoved(at + Vec2::new(30.0, 0.0))]);
        let read = input.take().expect("a scene hands on input");
        assert!(read.primary_drag == Vec2::ZERO && read.hover.is_none(), "{}", theme.label());
        let style = theme.palette().disabled_style();
        let dashes = crate::testing::shapes(&output.shapes)
            .into_iter()
            .filter(|shape| {
                matches!(shape, egui::Shape::LineSegment { stroke, .. }
                    if style.is_some_and(|style| stroke.color == style.border))
            })
            .count();
        assert_eq!(dashes > 16, style.is_some(), "{}: {dashes} dashes", theme.label());
    }
}
