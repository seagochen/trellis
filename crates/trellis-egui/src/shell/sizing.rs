//! The window's content at the size a program asks for on Windows, where the system's caption
//! is the client's (`trellis_winframe`). winit sizes a window as if the caption it keeps were outside the content;
//! [`Sizing`] learns the caption's height and takes it off every size sent. Off Windows, or
//! before the caption is taken, it only sends the size asked for.

use egui::{Vec2, ViewportCommand};

/// Whether the window's content is sized around the caption `trellis_winframe` took:
/// on Windows once it is taken; never on macOS or Linux, whose sizes are left as they were.
pub fn sizes_around_caption() -> bool {
    super::title_bar::SYSTEM_FRAME && trellis_winframe::installed()
}

/// The heights in points a caption the client was given can have: a size
/// missed by more, or by less, is the screen's or the user's doing.
const CAPTION_RANGE: std::ops::RangeInclusive<f32> = 1.0..=120.0;

/// How far, in points, a caption measured at a new scale may be from the
/// one carried over from the old scale and still be taken as the caption.
const ESTIMATE_SLACK: f32 = 8.0;

/// How many frames a size sent may take to show before it is given up.
const WAIT_FRAMES: u8 = 30;

/// How many corrections one size asked for gets: never a loop.
const RETRIES: u8 = 2;

/// How the window is this frame, as [`Sizing`] reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// The content's size in points, once the system has placed the window.
    pub inner: Option<Vec2>,
    pub maximized: bool,
    /// egui's points per physical pixel, the zoom included.
    pub pixels_per_point: f32,
    /// The screen's own scale, without egui's zoom.
    pub native_pixels_per_point: f32,
}

impl Seen {
    /// The window as egui saw it this frame.
    pub fn of_ctx(ctx: &egui::Context) -> Self {
        ctx.input(|input| {
            let viewport = input.viewport();
            Self {
                inner: viewport.inner_rect.map(|rect| rect.size()),
                maximized: viewport.maximized.unwrap_or(false),
                pixels_per_point: input.pixels_per_point,
                native_pixels_per_point: viewport.native_pixels_per_point.unwrap_or(input.pixels_per_point),
            }
        })
    }

    /// How close in points a size counts as the one asked for: a physical
    /// pixel of rounding, at least one point.
    fn tolerance(&self) -> f32 {
        (1.0 / self.pixels_per_point.max(0.01)).max(1.0)
    }
}

/// The caption's height the client was given, in physical pixels at the
/// screen scale it was measured at: the same pixels whatever egui's zoom,
/// and about the same points on a screen of another scale.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Caption {
    pixels: f32,
    native: f32,
    /// A size sent with it came out as asked; else it is one measurement.
    confirmed: bool,
}

impl Caption {
    /// A caption of `points` at the scale `seen` has.
    fn measured(points: f32, seen: &Seen, confirmed: bool) -> Self {
        Self { pixels: points * seen.pixels_per_point, native: seen.native_pixels_per_point, confirmed }
    }

    /// Its height in points now.
    fn points(&self, seen: &Seen) -> f32 {
        self.pixels * (seen.native_pixels_per_point / self.native.max(0.01)) / seen.pixels_per_point.max(0.01)
    }

    /// Whether it is known for the screen scale `seen` has, not carried
    /// over from another.
    fn exact(&self, seen: &Seen) -> bool {
        self.confirmed && (seen.native_pixels_per_point - self.native).abs() <= 0.001
    }
}

/// A content size asked for and not yet seen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pending {
    /// The content size asked for, in points.
    target: Vec2,
    /// What was sent for it, the caption taken off.
    sent: Vec2,
    /// The size when it was sent; `None` when it is already applied (the
    /// window's first size).
    before: Option<Vec2>,
    retries: u8,
    waited: u8,
}

impl Pending {
    /// `sent` for `target`, the window being `before`.
    fn new(target: Vec2, sent: Vec2, before: Option<Vec2>) -> Self {
        Self { target, sent, before, retries: RETRIES, waited: 0 }
    }
}

/// The window's content at the size asked for, though the system's caption
/// is the client's. winit sizes a window as if the caption it keeps
/// (`WS_CAPTION`) were outside the content, and `trellis::winframe` gives
/// it to the content: every inner size, the first one, the smallest one
/// and `ui.navigate`'s `window_size`, came out taller by the caption. The
/// caption's height is not asked of the system (that would take FFI): it is
/// read off the first size that comes out taller than sent, and then taken
/// off every size sent, the smallest too. Each size asked for is checked
/// and corrected at most `RETRIES` times, never while maximized, and a
/// miss that is not the caption's (a screen too small, the user dragging)
/// is left as it is. Off Windows it does nothing but send the size.
#[derive(Debug)]
pub struct Sizing {
    /// The smallest content the program allows, in points (its `with_min_inner_size`).
    min: Vec2,
    caption: Option<Caption>,
    pending: Option<Pending>,
    /// The smallest content height sent, in points, at the points per
    /// pixel it was sent at (winit keeps it in pixels).
    min_sent: Option<(f32, f32)>,
    /// The size the window opened at, in points of the screen's scale
    /// ([`Self::starting`]).
    opened: Option<Vec2>,
}

impl Sizing {
    /// Nothing to check yet; the program's smallest content is `min` points.
    pub fn new(min: Vec2) -> Self {
        Self { min, caption: None, pending: None, min_sent: None, opened: None }
    }

    /// At start: the window's first size is checked against `initial`, the
    /// size it was opened at; the smallest content is `min`.
    pub fn starting(initial: Vec2, min: Vec2) -> Self {
        Self { pending: Some(Pending::new(initial, initial, None)), opened: Some(initial), ..Self::new(min) }
    }

    /// At start ([`Self::starting`]), egui's zoom `zoom` (a saved one other
    /// than 1.0) in effect from the first frame: the window opened at
    /// `initial` points of the screen's scale, `initial / zoom` of egui's.
    /// Checked against `initial` itself, its width never matched what the
    /// first frame saw, and the caption was never learnt. A zoom not finite
    /// and positive is 1.0; set again, the last one counts. Once the first
    /// size is checked, or without [`Self::starting`], it changes nothing.
    pub fn zoom(mut self, zoom: f32) -> Self {
        let zoom = if zoom.is_finite() && zoom > 0.0 { zoom } else { 1.0 };
        if let Some(initial) = self.opened
            && self.pending.as_ref().is_some_and(|pending| pending.before.is_none())
        {
            self.pending = Some(Pending::new(initial / zoom, initial / zoom, None));
        }
        self
    }

    /// Whether a size sent is still to be checked: the window draws again
    /// until it is.
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// The commands that give the content `target` points (`ui.navigate`'s
    /// `window_size`); `active` is [`sizes_around_caption`].
    pub fn request(&mut self, active: bool, target: Vec2, seen: &Seen) -> Vec<ViewportCommand> {
        if !active {
            self.pending = None;
            return vec![ViewportCommand::InnerSize(target)];
        }
        // The smallest size first, or winit would hold a small target to the old one.
        let mut commands = if seen.maximized { Vec::new() } else { self.min_commands(seen) };
        let sent = compensated(target, self.caption.map_or(0.0, |caption| caption.points(seen)));
        commands.push(ViewportCommand::InnerSize(sent));
        self.pending = Some(Pending::new(target, sent, seen.inner));
        commands
    }

    /// Each frame: the size sent checked, and corrected when the caption
    /// made it taller; the smallest size kept right when the scale changes.
    pub fn frame(&mut self, active: bool, seen: &Seen) -> Vec<ViewportCommand> {
        if !active {
            self.pending = None;
            return Vec::new();
        }
        match self.pending.take() {
            Some(pending) => self.check(pending, seen),
            None => self.follow_scale(seen),
        }
    }

    /// `pending` against the size seen.
    fn check(&mut self, pending: Pending, seen: &Seen) -> Vec<ViewportCommand> {
        let Some(actual) = seen.inner.filter(|_| !seen.maximized) else { return self.wait(pending) };
        let tolerance = seen.tolerance();
        if near(actual, pending.target, tolerance) {
            // What was taken off was the caption, now known at this scale.
            if self.caption.is_some_and(|caption| !caption.exact(seen)) {
                self.caption = Some(Caption::measured(pending.target.y - pending.sent.y, seen, true));
            }
            return Vec::new();
        }
        if pending.before.is_some_and(|before| near(actual, before, tolerance)) {
            return self.wait(pending);
        }
        let measured = actual.y - pending.sent.y;
        let caption_like = (actual.x - pending.sent.x).abs() <= tolerance && CAPTION_RANGE.contains(&measured);
        let believable = match self.caption {
            None => true,
            Some(known) if known.exact(seen) => false,
            Some(known) if known.confirmed => (measured - known.points(seen)).abs() <= ESTIMATE_SLACK,
            Some(_) => true,
        };
        if !caption_like || !believable || pending.retries == 0 {
            return Vec::new();
        }
        self.caption = Some(Caption::measured(measured, seen, false));
        let mut commands = self.min_commands(seen);
        let sent = compensated(pending.target, measured);
        commands.push(ViewportCommand::InnerSize(sent));
        self.pending = Some(Pending { sent, before: Some(actual), retries: pending.retries - 1, waited: 0, ..pending });
        commands
    }

    /// One frame more for `pending` to show, until [`WAIT_FRAMES`].
    fn wait(&mut self, pending: Pending) -> Vec<ViewportCommand> {
        if pending.waited + 1 < WAIT_FRAMES {
            self.pending = Some(Pending { waited: pending.waited + 1, ..pending });
        }
        Vec::new()
    }

    /// The scale changed (another screen, egui's zoom): winit keeps the
    /// smallest size in pixels, so it is sent again, with the size the
    /// window has (sending it alone would make the window taller).
    fn follow_scale(&mut self, seen: &Seen) -> Vec<ViewportCommand> {
        let (Some(caption), Some(inner)) = (self.caption, seen.inner) else { return Vec::new() };
        if seen.maximized
            || self.min_sent.is_some_and(|sent| same_min(sent, min_wanted(self.min.y, caption.points(seen), seen)))
        {
            return Vec::new();
        }
        self.request(true, inner, seen)
    }

    /// `MinInnerSize` with the caption taken off, if not sent already at
    /// this scale.
    fn min_commands(&mut self, seen: &Seen) -> Vec<ViewportCommand> {
        let Some(caption) = self.caption else { return Vec::new() };
        let wanted = min_wanted(self.min.y, caption.points(seen), seen);
        if self.min_sent.is_some_and(|sent| same_min(sent, wanted)) {
            return Vec::new();
        }
        self.min_sent = Some(wanted);
        vec![ViewportCommand::MinInnerSize(egui::vec2(self.min.x, wanted.1))]
    }
}

/// The points per pixel and the smallest height to send, `least` with the caption taken off.
fn min_wanted(least: f32, caption: f32, seen: &Seen) -> (f32, f32) {
    (seen.pixels_per_point, (least - caption).max(1.0))
}

/// Whether two of [`min_wanted`]'s answers are the same, rounding aside:
/// sending it again would resize the window for nothing.
fn same_min(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() <= 0.001 && (a.1 - b.1).abs() <= 0.05
}

/// `target` with `caption` taken off its height.
fn compensated(target: Vec2, caption: f32) -> Vec2 {
    egui::vec2(target.x, (target.y - caption).max(1.0))
}

/// Whether `a` and `b` are the same size give or take `tolerance` points.
fn near(a: Vec2, b: Vec2, tolerance: f32) -> bool {
    (a.x - b.x).abs() <= tolerance && (a.y - b.y).abs() <= tolerance
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A typical program's window: opened at this size, never smaller than the other.
    const INITIAL_WINDOW: [f32; 2] = [1360.0, 860.0];
    const MIN_WINDOW: [f32; 2] = [800.0, 500.0];

    /// The smallest content as a size.
    fn least() -> Vec2 {
        Vec2::from(MIN_WINDOW)
    }

    /// A window as winit and `trellis::winframe` size it on Windows, in
    /// physical pixels: winit adds the caption's height to every inner size
    /// it is asked for, the smallest one too, and the caption is then the
    /// client's.
    struct Windows {
        caption: f32,
        native: f32,
        zoom: f32,
        client: Vec2,
        min: Vec2,
        maximized: bool,
        /// The tallest client the screen allows.
        tallest: Option<f32>,
        inner_sizes_sent: usize,
    }

    impl Windows {
        /// Opened at `INITIAL_WINDOW` with `MIN_WINDOW` on a screen of
        /// `native` scale whose caption is `caption` pixels high.
        fn opened(native: f32, caption: f32) -> Self {
            let mut window = Self {
                caption,
                native,
                zoom: 1.0,
                client: Vec2::ZERO,
                min: (Vec2::from(MIN_WINDOW) * native).round(),
                maximized: false,
                tallest: None,
                inner_sizes_sent: 0,
            };
            window.resize((Vec2::from(INITIAL_WINDOW) * native).round());
            window
        }

        fn pixels_per_point(&self) -> f32 {
            self.native * self.zoom
        }

        fn seen(&self) -> Seen {
            Seen {
                inner: Some(self.client / self.pixels_per_point()),
                maximized: self.maximized,
                pixels_per_point: self.pixels_per_point(),
                native_pixels_per_point: self.native,
            }
        }

        /// The smallest content in points the user can drag the window to.
        fn smallest(&self) -> Vec2 {
            egui::vec2(self.min.x, self.min.y + self.caption) / self.pixels_per_point()
        }

        /// winit's `request_inner_size`: the outer size as if the caption
        /// were outside, held to the smallest and the screen.
        fn resize(&mut self, inner: Vec2) {
            self.maximized = false;
            let height = inner.y.max(self.min.y) + self.caption;
            self.client = egui::vec2(inner.x.max(self.min.x), self.tallest.map_or(height, |most| height.min(most)));
        }

        fn apply(&mut self, commands: &[ViewportCommand]) {
            let pixels_per_point = self.pixels_per_point();
            for command in commands {
                match command {
                    ViewportCommand::MinInnerSize(size) => {
                        self.min = (*size * pixels_per_point).round();
                        // winit asks for the size the window has, to check it against the new smallest.
                        self.resize(egui::vec2(self.client.x, self.client.y - self.caption));
                    }
                    ViewportCommand::InnerSize(size) => {
                        self.inner_sizes_sent += 1;
                        self.resize((*size * pixels_per_point).round());
                    }
                    other => panic!("unexpected {other:?}"),
                }
            }
        }

        /// Onto a screen of `native` scale whose caption is `caption`
        /// pixels: the system scales the outer size, winit keeps the
        /// smallest size in pixels.
        fn move_to_screen(&mut self, native: f32, caption: f32) {
            let scale = native / self.native;
            self.client =
                egui::vec2((self.client.x * scale).round(), ((self.client.y - self.caption) * scale).round() + caption);
            (self.native, self.caption) = (native, caption);
        }
    }

    /// Frames until `sizing` has nothing more to check; how many.
    fn settle(sizing: &mut Sizing, window: &mut Windows) -> usize {
        for frame in 1..=100 {
            let commands = sizing.frame(true, &window.seen());
            window.apply(&commands);
            if commands.is_empty() && !sizing.busy() {
                // And it stays quiet: nothing more is sent while nothing changes.
                for _ in 0..50 {
                    assert!(sizing.frame(true, &window.seen()).is_empty(), "sent again: {sizing:?}");
                }
                return frame;
            }
        }
        panic!("never settled: {sizing:?}");
    }

    /// `ui.navigate`'s `window_size` of `target`, and the frames after.
    fn navigate(sizing: &mut Sizing, window: &mut Windows, target: [f32; 2]) {
        let commands = sizing.request(true, Vec2::from(target), &window.seen());
        window.apply(&commands);
        settle(sizing, window);
    }

    fn assert_size(window: &Windows, expected: [f32; 2]) {
        let inner = window.seen().inner.expect("the fake window always has an inner size");
        let tolerance = window.seen().tolerance();
        assert!(near(inner, Vec2::from(expected), tolerance), "content {inner:?}, asked for {expected:?}");
    }

    /// The scales tested, with a caption's pixels at each.
    const SCREENS: [(f32, f32); 2] = [(1.0, 31.0), (1.5, 46.0)];

    /// A window opened and its first size corrected.
    fn started(native: f32, caption: f32) -> (Sizing, Windows) {
        let mut window = Windows::opened(native, caption);
        let mut sizing = Sizing::starting(Vec2::from(INITIAL_WINDOW), least());
        settle(&mut sizing, &mut window);
        (sizing, window)
    }

    #[test]
    fn the_first_size_and_the_smallest_lose_the_caption() {
        for (native, caption) in SCREENS {
            let mut window = Windows::opened(native, caption);
            // Uncorrected, the caption's height more.
            assert!(
                window.seen().inner.expect("the fake window always has an inner size").y > INITIAL_WINDOW[1] + 29.0,
                "{native}"
            );
            let mut sizing = Sizing::starting(Vec2::from(INITIAL_WINDOW), least());
            settle(&mut sizing, &mut window);
            assert_size(&window, INITIAL_WINDOW);
            assert!(near(window.smallest(), Vec2::from(MIN_WINDOW), window.seen().tolerance()), "{native}");
            assert_eq!(window.inner_sizes_sent, 1, "{native}: corrected once");
            assert!(sizing.caption.is_some_and(|caption| caption.confirmed));
        }
    }

    #[test]
    fn window_sizes_asked_for_are_the_content_at_both_scales() {
        for (native, caption) in SCREENS {
            let (mut sizing, mut window) = started(native, caption);
            for target in [[1366.0, 768.0], [1000.0, 600.0], MIN_WINDOW, [1280.0, 800.0], INITIAL_WINDOW] {
                let sent = window.inner_sizes_sent;
                navigate(&mut sizing, &mut window, target);
                assert_size(&window, target);
                assert_eq!(window.inner_sizes_sent - sent, 1, "{native} {target:?}: right the first time");
            }
        }
    }

    #[test]
    fn a_caption_not_known_yet_is_learnt_from_the_size_asked_for() {
        for (native, caption) in SCREENS {
            for target in [[1366.0, 768.0], [1000.0, 600.0], MIN_WINDOW] {
                // The first size told nothing (the screen held it, say).
                let mut window = Windows::opened(native, caption);
                let mut sizing = Sizing::new(least());
                navigate(&mut sizing, &mut window, target);
                assert_size(&window, target);
                assert!(window.inner_sizes_sent <= 2, "{native} {target:?}: {}", window.inner_sizes_sent);
                assert!(near(window.smallest(), Vec2::from(MIN_WINDOW), window.seen().tolerance()));
            }
        }
    }

    #[test]
    fn another_screen_scale_keeps_the_size_and_the_smallest() {
        let (mut sizing, mut window) = started(1.0, 31.0);
        navigate(&mut sizing, &mut window, [1366.0, 768.0]);
        window.move_to_screen(1.5, 46.0);
        let before = window.seen().inner.expect("the fake window always has an inner size");
        settle(&mut sizing, &mut window);
        assert_size(&window, before.into());
        assert!(near(window.smallest(), Vec2::from(MIN_WINDOW), window.seen().tolerance()), "{:?}", window.smallest());
        for target in [[1000.0, 600.0], MIN_WINDOW] {
            navigate(&mut sizing, &mut window, target);
            assert_size(&window, target);
        }
        // And back.
        window.move_to_screen(1.0, 31.0);
        settle(&mut sizing, &mut window);
        assert!(near(window.smallest(), Vec2::from(MIN_WINDOW), 1.0), "{:?}", window.smallest());
        navigate(&mut sizing, &mut window, [1366.0, 768.0]);
        assert_size(&window, [1366.0, 768.0]);
    }

    #[test]
    fn egui_zoom_is_followed_exactly() {
        let (mut sizing, mut window) = started(1.0, 31.0);
        window.zoom = 1.25;
        settle(&mut sizing, &mut window);
        assert!(near(window.smallest(), Vec2::from(MIN_WINDOW), window.seen().tolerance()));
        let sent = window.inner_sizes_sent;
        navigate(&mut sizing, &mut window, [1000.0, 600.0]);
        assert_size(&window, [1000.0, 600.0]);
        assert_eq!(window.inner_sizes_sent - sent, 1);
    }

    #[test]
    fn a_saved_zoom_still_learns_the_caption_from_the_first_size() {
        for (native, caption) in SCREENS {
            // The settings' zoom is in effect from the first frame; the
            // window opened at INITIAL_WINDOW of the screen's scale.
            let opened = || {
                let mut window = Windows::opened(native, caption);
                window.zoom = 1.25;
                window
            };
            let at_zoom = Vec2::from(INITIAL_WINDOW) / 1.25;
            let mut window = opened();
            let mut sizing = Sizing::starting(Vec2::from(INITIAL_WINDOW), least()).zoom(1.25);
            settle(&mut sizing, &mut window);
            assert_size(&window, at_zoom.into());
            assert!(near(window.client, (Vec2::from(INITIAL_WINDOW) * native).round(), 1.0), "{native}: as opened");
            assert!(near(window.smallest(), Vec2::from(MIN_WINDOW), window.seen().tolerance()), "{native}");
            assert_eq!(window.inner_sizes_sent, 1, "{native}: corrected once");
            assert!(sizing.caption.is_some_and(|known| known.confirmed), "{native}: the caption learnt");
            let sent = window.inner_sizes_sent;
            navigate(&mut sizing, &mut window, [1000.0, 600.0]);
            assert_size(&window, [1000.0, 600.0]);
            assert_eq!(window.inner_sizes_sent - sent, 1, "{native}: the caption known, sent once");

            // Checked against the size unzoomed, nothing would be learnt.
            let mut window = opened();
            let mut sizing = Sizing::starting(Vec2::from(INITIAL_WINDOW), least());
            settle(&mut sizing, &mut window);
            assert!(sizing.caption.is_none(), "{native}");
            assert!(
                window.seen().inner.expect("the fake window always has an inner size").y > at_zoom.y + 20.0,
                "{native}: the caption's height more"
            );
        }
        let twice = Sizing::starting(Vec2::from(INITIAL_WINDOW), least()).zoom(2.0).zoom(1.25);
        assert_eq!(twice.pending.map(|p| p.target), Some(Vec2::from(INITIAL_WINDOW) / 1.25), "the last zoom counts");
        assert!(Sizing::new(least()).zoom(1.25).pending.is_none(), "nothing to check, nothing zoomed");
        for zoom in [1.0, 0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                Sizing::starting(Vec2::from(INITIAL_WINDOW), least()).zoom(zoom).pending.map(|p| p.target),
                Some(Vec2::from(INITIAL_WINDOW)),
                "{zoom}"
            );
        }
    }

    #[test]
    fn a_maximized_window_is_never_corrected() {
        let mut window = Windows::opened(1.0, 31.0);
        window.maximized = true;
        let mut sizing = Sizing::starting(Vec2::from(INITIAL_WINDOW), least());
        for _ in 0..WAIT_FRAMES {
            assert!(sizing.frame(true, &window.seen()).is_empty());
        }
        assert!(!sizing.busy(), "given up");
        assert!(sizing.caption.is_none());
        // Maximized by the user while a size is checked: left alone too.
        let (mut sizing, mut window) = started(1.0, 31.0);
        let commands = sizing.request(true, egui::vec2(1000.0, 600.0), &window.seen());
        window.apply(&commands);
        window.maximized = true;
        for _ in 0..=WAIT_FRAMES {
            assert!(sizing.frame(true, &window.seen()).is_empty());
        }
        assert!(!sizing.busy());
    }

    #[test]
    fn a_screen_too_small_ends_the_corrections() {
        for (native, caption) in SCREENS {
            let (mut sizing, mut window) = started(native, caption);
            window.tallest = Some((740.0 * native).round());
            let sent = window.inner_sizes_sent;
            navigate(&mut sizing, &mut window, [1366.0, 768.0]);
            assert!(window.inner_sizes_sent - sent <= 1 + usize::from(RETRIES), "{native}");
            // The caption known is kept: a size the screen allows is right at once.
            window.tallest = None;
            let sent = window.inner_sizes_sent;
            navigate(&mut sizing, &mut window, [1000.0, 600.0]);
            assert_size(&window, [1000.0, 600.0]);
            assert_eq!(window.inner_sizes_sent - sent, 1, "{native}");
        }
        // Held part of the way while the caption is not known yet: bounded, and learnt again later.
        let mut window = Windows::opened(1.0, 31.0);
        window.tallest = Some(780.0);
        let mut sizing = Sizing::new(least());
        navigate(&mut sizing, &mut window, [1366.0, 768.0]);
        assert!(window.inner_sizes_sent <= 1 + usize::from(RETRIES));
        window.tallest = None;
        navigate(&mut sizing, &mut window, [1000.0, 600.0]);
        assert_size(&window, [1000.0, 600.0]);
    }

    #[test]
    fn a_window_dragged_meanwhile_is_left_as_dragged() {
        let (mut sizing, mut window) = started(1.0, 31.0);
        let commands = sizing.request(true, egui::vec2(1000.0, 600.0), &window.seen());
        window.apply(&commands);
        window.client = egui::vec2(1200.0, 900.0);
        assert!(sizing.frame(true, &window.seen()).is_empty());
        assert!(!sizing.busy());
        assert_eq!(window.client, egui::vec2(1200.0, 900.0));
    }

    #[test]
    fn off_windows_the_size_is_sent_as_asked_and_nothing_more() {
        let seen = Windows::opened(1.0, 0.0).seen();
        let mut sizing = Sizing::starting(Vec2::from(INITIAL_WINDOW), least());
        assert!(sizing.frame(false, &seen).is_empty());
        assert!(!sizing.busy());
        let target = egui::vec2(1366.0, 768.0);
        assert_eq!(sizing.request(false, target, &seen), vec![ViewportCommand::InnerSize(target)]);
        assert!(!sizing.busy());
        assert!(sizing.frame(false, &seen).is_empty());
        // Not on macOS or Linux, where the window is framed by the system or by nobody.
        if !cfg!(windows) {
            assert!(!sizes_around_caption());
        }
    }

    #[test]
    fn a_window_without_a_caption_in_its_content_is_not_changed() {
        // The caption not taken: the first size is as opened.
        let mut window = Windows::opened(1.0, 0.0);
        let mut sizing = Sizing::starting(Vec2::from(INITIAL_WINDOW), least());
        settle(&mut sizing, &mut window);
        assert_eq!(window.inner_sizes_sent, 0);
        assert!(sizing.caption.is_none());
    }
}
