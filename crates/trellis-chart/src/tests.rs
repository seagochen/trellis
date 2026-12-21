//! Charts drawn in a harness: every theme, the plot's ground, the look's sizes, hovering,
//! zooming and resetting, the legend's check boxes, the table view and AccessKit.

use egui::accesskit::Role;
use egui::epaint::ClippedShape;
use egui::{Color32, Event, Modifiers, MouseWheelUnit, PointerButton, Pos2, Shape, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use trellis_egui::look::chart::{CHART_BAR_MAX, CHART_GAP, CHART_LINE_WIDTH, CHART_MARKER};
use trellis_egui::look::{self, ChartColours, Look, Theme};
use trellis_egui::testing;

use crate::frame::Frame;
use crate::spec::{self, Chart, Kind};
use crate::view::{ChartState, Semantic};

mod extremes;
mod live;

/// Six rows: x, y, a group of two (a, b).
fn frame() -> Frame {
    Frame::default()
        .with_numeric("x", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
        .and_then(|f| f.with_numeric("y", vec![10.0, 20.0, 30.0, 25.0, 15.0, 35.0]))
        .and_then(|f| f.with_categorical("g", ["a", "b", "a", "b", "a", "b"]))
        .expect("the test frame")
}

/// A harness drawing `chart` (a 60th of a second a step, so two clicks make a double click) in `look` (dark when `dark`); its state the chart's id.
fn harness<'a>(chart: impl Fn() -> Chart<'a> + 'a, look: Look, dark: bool) -> Harness<'a, Option<egui::Id>> {
    let mut harness = Harness::builder().with_size(Vec2::new(640.0, 420.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        move |ui, id: &mut Option<egui::Id>| {
            *id = Some(ui.make_persistent_id("chart"));
            chart().show(ui, "chart");
        },
        None,
    );
    Theme { look, dark }.install(&harness.ctx);
    harness.run_steps(3);
    harness
}

fn state(harness: &Harness<'_, Option<egui::Id>>) -> ChartState {
    ChartState::load(&harness.ctx, harness.state().expect("the chart was shown, so its id is kept"))
}

fn colours(look: Look, dark: bool) -> ChartColours {
    Theme { look, dark }.palette().chart()
}

/// Every shape painted, nested ones included.
fn shapes<'a>(harness: &'a Harness<'_, Option<egui::Id>>) -> Vec<&'a Shape> {
    testing::shapes(&harness.output().shapes)
}

/// The centres of filled circles of `radius` in `fill`.
fn circles(harness: &Harness<'_, Option<egui::Id>>, radius: f32, fill: Color32) -> Vec<Pos2> {
    circles_in(&harness.output().shapes, plot(harness), radius, fill)
}

/// The centres of filled circles of `clipped` in `plot`, of `radius` in `fill`.
pub(crate) fn circles_in(clipped: &[ClippedShape], plot: egui::Rect, radius: f32, fill: Color32) -> Vec<Pos2> {
    testing::shapes(clipped)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Circle(circle)
                if (circle.radius - radius).abs() < 0.01 && circle.fill == fill && plot.contains(circle.center) =>
            {
                Some(circle.center)
            }
            _ => None,
        })
        .collect()
}

fn plot(harness: &Harness<'_, Option<egui::Id>>) -> egui::Rect {
    crate::show::plot_rect(&harness.ctx, harness.state().expect("the chart was shown, so its id is kept"))
        .expect("the chart was drawn, so its plot rect is kept")
}

/// A scheme that changes the surface (warm in light) and the dividers, not the plot.
const SURFACE_SCHEME: &str = "version = 1\n\
    [slot.surface]\nlight = \"#FFFDF8\"\ndark = \"#1C1A17\"\n\
    [slot.border]\nlight = \"#D6D3CC\"\ndark = \"#3A3631\"\n";

/// A scheme that changes the plot: in dark; in light it stays white, as the series' hues keep
/// only 3:1 on white.
const PLOT_SCHEME: &str = "version = 1\n[slot.plot]\nlight = \"#FFFFFF\"\ndark = \"#1E1E22\"\n";

/// Draw a scatter in `theme` with `scheme` installed: the chart's colours in effect, and
/// whether its plot was painted in them.
fn with_scheme(scheme: &look::Scheme, theme: Theme) -> (ChartColours, bool) {
    let frame = frame();
    let mut harness = harness(|| spec::scatter(&frame).x("x").y("y").hue("g"), theme.look, theme.dark);
    scheme.clone().install(&harness.ctx);
    harness.run_steps(2);
    let colours = look::Palette::of_ctx(&harness.ctx).chart();
    let painted = shapes(&harness)
        .iter()
        .any(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == colours.plot && rect.rect.width() > 300.0));
    (colours, painted)
}

/// A scheme that changes the surface (a warm light one included) is accepted and leaves the
/// plot the built-in one in each of the six themes; its grid follows the scheme's divider.
#[test]
fn a_scheme_s_surface_leaves_the_plot_alone() {
    let scheme = look::Scheme::parse(SURFACE_SCHEME).unwrap_or_else(|errors| panic!("{errors}"));
    for theme in Theme::ALL {
        let (colours, painted) = with_scheme(&scheme, theme);
        assert_eq!(colours.plot, theme.palette().chart().plot, "{}", theme.name());
        assert_eq!(colours.grid, look::opaque(scheme.palette(theme).border), "{}", theme.name());
        assert!(painted, "{}: the plot painted", theme.name());
    }
}

/// With a scheme that changes the plot installed, the plot is its value, opaque, in each of
/// the six themes: the one given in light and dark, the one derived from it elsewhere.
#[test]
fn the_plot_follows_an_installed_scheme_s_plot_in_every_theme() {
    let scheme = look::Scheme::parse(PLOT_SCHEME).unwrap_or_else(|errors| panic!("{errors}"));
    for theme in Theme::ALL {
        let (colours, painted) = with_scheme(&scheme, theme);
        assert_eq!(colours.plot, scheme.palette(theme).plot, "{}", theme.name());
        assert!(colours.plot.is_opaque(), "{}", theme.name());
        if theme.look == Look::STANDARD {
            #[expect(clippy::disallowed_methods, reason = "the value the test's scheme gives, as written there")]
            let given = if theme.dark { Color32::from_rgb(0x1E, 0x1E, 0x22) } else { Color32::WHITE };
            assert_eq!(colours.plot, given, "{}", theme.name());
        }
        if theme.dark {
            assert_ne!(colours.plot, theme.palette().chart().plot, "{}: not the built-in plot", theme.name());
        }
        assert!(painted, "{}: the plot painted in the scheme's plot", theme.name());
    }
}

/// In every theme the plot's ground is the look's opaque chart ground, points are the series'
/// hues, and high contrast gives the second series its own marker (a square).
#[test]
fn every_theme_paints_an_opaque_plot() {
    let frame = frame();
    for Theme { look, dark } in Theme::ALL {
        let harness = harness(|| spec::scatter(&frame).x("x").y("y").hue("g"), look, dark);
        let colours = colours(look, dark);
        assert!(colours.plot.is_opaque());
        let ground = shapes(&harness)
            .iter()
            .any(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == colours.plot && rect.rect.width() > 300.0));
        assert!(ground, "{look:?} {dark}");
        let first = circles(&harness, CHART_MARKER / 2.0, colours.categorical[0]);
        assert_eq!(first.len(), 3, "{look:?} {dark}");
        let squares = shapes(&harness)
            .iter()
            .filter(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == colours.categorical[1]))
            .count();
        if colours.redundant {
            assert!(squares >= 3, "{look:?} {dark}: squares {squares}");
            assert_eq!(circles(&harness, CHART_MARKER / 2.0, colours.categorical[1]).len(), 0);
        } else {
            assert_eq!(circles(&harness, CHART_MARKER / 2.0, colours.categorical[1]).len(), 3, "{look:?} {dark}");
        }
    }
}

/// Markers are the look's size in a surface ring, lines its width, bars no thicker than its
/// greatest.
#[test]
fn sizes_come_from_the_look() {
    let frame = frame();
    let colours = colours(Look::STANDARD, false);
    let points = harness(|| spec::scatter(&frame).x("x").y("y"), Look::STANDARD, false);
    let centres = circles(&points, CHART_MARKER / 2.0, colours.categorical[0]);
    let rings = circles(&points, CHART_MARKER / 2.0 + CHART_GAP, colours.plot);
    assert_eq!(centres.len(), 6);
    assert!(centres.iter().all(|centre| rings.contains(centre)));
    let lines = harness(|| spec::line(&frame).x("x").y("y"), Look::STANDARD, false);
    let widths: Vec<f32> = shapes(&lines)
        .iter()
        .filter_map(|shape| match shape {
            Shape::Path(path) if path.points.len() == 6 => Some(path.stroke.width),
            _ => None,
        })
        .collect();
    assert_eq!(widths, [CHART_LINE_WIDTH]);
    let bars = harness(|| spec::bar(&frame).x("g").y("y"), Look::STANDARD, false);
    let thick: Vec<f32> = shapes(&bars)
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) if rect.fill == colours.categorical[0] => Some(rect.rect.width()),
            _ => None,
        })
        .collect();
    assert_eq!(thick.len(), 2);
    assert!(thick.iter().all(|width| *width <= CHART_BAR_MAX && *width > CHART_BAR_MAX - 1.0));
}

/// Empty data, data all missing and a missing column say so in the chart's place.
#[test]
fn nothing_to_draw_is_said() {
    let empty = Frame::default()
        .with_numeric("x", Vec::new())
        .and_then(|f| f.with_numeric("y", Vec::new()))
        .expect("empty columns of one length");
    let nan = Frame::default()
        .with_numeric("x", vec![f64::NAN; 3])
        .and_then(|f| f.with_numeric("y", vec![f64::NAN; 3]))
        .expect("columns of one length");
    for frame in [&empty, &nan] {
        let harness = harness(|| spec::scatter(frame).x("x").y("y"), Look::STANDARD, false);
        assert!(harness.query_by_label_contains("Nothing to draw").is_some());
    }
    let frame = frame();
    let broken = harness(|| spec::scatter(&frame).x("x").y("nope"), Look::STANDARD, true);
    assert!(broken.query_by_label_contains("“nope”").is_some());
}

/// One point is drawn, and its axes hold it.
#[test]
fn one_point_is_drawn() {
    let frame = Frame::default()
        .with_numeric("x", vec![2.0])
        .and_then(|f| f.with_numeric("y", vec![7.0]))
        .expect("columns of one length");
    let harness = harness(|| spec::scatter(&frame).x("x").y("y"), Look::HIGH_CONTRAST, true);
    let colours = colours(Look::HIGH_CONTRAST, true);
    let centre = circles(&harness, CHART_MARKER / 2.0, colours.categorical[0]);
    assert_eq!(centre.len(), 1);
    assert!(plot(&harness).contains(centre[0]));
}

/// Hovering a point shows its values; hovering empty plot shows none. A line is read with a
/// crosshair wherever the pointer is.
#[test]
fn hovering_finds_values() {
    let frame = frame();
    let mut points = harness(|| spec::scatter(&frame).x("x").y("y"), Look::STANDARD, false);
    assert!(points.query_by_label("35").is_none());
    let colours = colours(Look::STANDARD, false);
    let centres = circles(&points, CHART_MARKER / 2.0, colours.categorical[0]);
    let highest = centres.iter().copied().fold(Pos2::new(0.0, f32::INFINITY), |a, b| if b.y < a.y { b } else { a });
    // Off the dot's painted pixels but within its larger target.
    points.hover_at(highest + Vec2::new(8.0, 0.0));
    points.run_steps(3);
    assert!(points.query_by_label("35").is_some());
    let mut lines = harness(|| spec::line(&frame).x("x").y("y"), Look::STANDARD, false);
    let rect = plot(&lines);
    lines.hover_at(rect.center());
    lines.run_steps(3);
    assert!(lines.query_by_label_contains("x 3").is_some() || lines.query_by_label_contains("x 4").is_some());
}

/// The wheel zooms the numeric axes; a double click shows all the data again.
#[test]
fn zoom_then_double_click_resets() {
    let frame = frame();
    let mut harness = harness(|| spec::scatter(&frame).x("x").y("y"), Look::GLASS, false);
    let centre = plot(&harness).center();
    harness.hover_at(centre);
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(0.0, 120.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    // egui spreads a wheel's scroll over several frames: let it settle.
    harness.run_steps(60);
    let window = state(&harness).window;
    assert!(window.is_some_and(|(x, _)| x.1 - x.0 < 6.0), "{window:?}");
    for pressed in [true, false, true, false] {
        harness.event(Event::PointerButton {
            pos: centre,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
    harness.run_steps(2);
    assert_eq!(state(&harness).window, None);
}

/// A pinch zooms the plot as the wheel does; in a scroll area, the wheel over the plot zooms
/// and leaves the page where it is (the canvas's gesture, `canvas::wheel_zoom`).
#[test]
fn a_pinch_zooms_and_the_wheel_over_the_plot_leaves_the_page_still() {
    let frame = frame();
    let mut harness = Harness::builder().with_size(Vec2::new(640.0, 420.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, (id, offset): &mut (Option<egui::Id>, f32)| {
            let output = egui::ScrollArea::vertical().show(ui, |ui| {
                *id = Some(ui.make_persistent_id("chart"));
                spec::scatter(&frame).x("x").y("y").show(ui, "chart");
                ui.allocate_space(Vec2::new(ui.available_width(), 1000.0));
            });
            *offset = output.state.offset.y;
        },
        (None, 0.0),
    );
    harness.run_steps(3);
    let id = harness.state().0.expect("the chart was shown, so its id is kept");
    let centre =
        crate::show::plot_rect(&harness.ctx, id).expect("the chart was drawn, so its plot rect is kept").center();
    harness.hover_at(centre);
    harness.event(Event::Zoom(2.0));
    harness.run_steps(2);
    let pinched = ChartState::load(&harness.ctx, id).window;
    assert!(pinched.is_some_and(|(x, _)| x.1 - x.0 < 4.0), "{pinched:?}");
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -120.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(60);
    let wheeled = ChartState::load(&harness.ctx, id).window;
    assert!(wheeled.zip(pinched).is_some_and(|(after, before)| after.0.1 - after.0.0 > before.0.1 - before.0.0));
    assert_eq!(harness.state().1, 0.0, "the page does not scroll under the plot");
}

/// A legend entry is a check box: clicking it hides its series (its points go), the others
/// keep their hue; Space on it focused shows it again.
#[test]
fn legend_entries_toggle_their_series() {
    let frame = frame();
    let mut harness = harness(|| spec::scatter(&frame).x("x").y("y").hue("g"), Look::STANDARD, false);
    let colours = colours(Look::STANDARD, false);
    harness.get_by_label("a").click();
    harness.run_steps(3);
    assert!(state(&harness).is_hidden(Semantic::Hue, "a"));
    assert_eq!(circles(&harness, CHART_MARKER / 2.0, colours.categorical[0]).len(), 0);
    assert_eq!(circles(&harness, CHART_MARKER / 2.0, colours.categorical[1]).len(), 3);
    let entry = harness.get_by_label("a");
    assert_eq!(entry.accesskit_node().role(), Role::CheckBox);
    entry.focus();
    harness.run_steps(1);
    harness.key_press(egui::Key::Space);
    harness.run_steps(3);
    assert!(!state(&harness).is_hidden(Semantic::Hue, "a"));
}

/// More than eight levels show seven and "Other" in the look's grey, never a ninth hue.
#[test]
fn many_levels_fold_into_other() {
    let levels: Vec<String> = (0..10).map(|i| format!("L{i}")).collect();
    let frame = Frame::default()
        .with_categorical("q", vec!["Q"; 10])
        .and_then(|f| f.with_categorical("line", levels))
        .expect("columns of one length");
    let harness = harness(|| spec::count(&frame).x("q").hue("line"), Look::STANDARD, false);
    assert!(harness.query_by_label("Other").is_some());
    assert!(harness.query_by_label("L7").is_none());
    let other = colours(Look::STANDARD, false).other;
    assert!(shapes(&harness).iter().any(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == other)));
}

/// The table button switches to the table view and back; the plot goes while the table shows.
#[test]
fn the_table_view_switches() {
    let frame = frame();
    let mut harness = harness(|| spec::scatter(&frame).x("x").y("y"), Look::STANDARD, true);
    assert!(harness.query_by_role(Role::Image).is_some());
    harness.get_by_label("Show as table").click();
    harness.run_steps(3);
    assert!(state(&harness).table);
    assert!(harness.query_by_role(Role::Image).is_none());
    harness.get_by_label("Show as chart").click();
    harness.run_steps(3);
    assert!(!state(&harness).table);
}

/// The plot is an image named by the chart and described by its kind, series and ranges.
#[test]
fn the_plot_is_named_and_described() {
    let frame = frame();
    let harness = harness(|| spec::scatter(&frame).x("x").y("y").hue("g").title("Readings"), Look::STANDARD, false);
    let image = harness.get_by_role(Role::Image);
    assert_eq!(image.accesskit_node().label().as_deref(), Some("Readings"));
    let description = image.accesskit_node().description().unwrap_or_default().to_owned();
    assert!(description.contains("Scatter plot"), "{description}");
    assert!(description.contains("series: 2"), "{description}");
    assert!(description.contains("x from 0 to 7"), "{description}");
}

/// A heatmap with a colour map paints its cells in the map's colours: the greatest cell in the
/// map's high end, through the look's one door for data colours.
#[test]
fn a_heatmap_paints_its_colour_map() {
    use trellis_colormap::Colormap;
    let frame = Frame::default()
        .with_categorical("c", ["a", "b"])
        .and_then(|f| f.with_categorical("r", ["r", "r"]))
        .and_then(|f| f.with_numeric("v", vec![1.0, 6.0]))
        .expect("the test frame");
    let harness =
        harness(|| spec::heatmap(&frame).x("c").y("r").value("v").colormap(Colormap::Viridis), Look::STANDARD, false);
    let [r, g, b] = Colormap::Viridis.sample(1.0);
    let high = look::data_colour([r, g, b, 255]);
    assert!(shapes(&harness).iter().any(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == high)));
    let sequential = colours(Look::STANDARD, false).sequential;
    assert!(!shapes(&harness).iter().any(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == sequential[6])));
}

/// However short, a heatmap's colour bar has at least two ticks.
#[test]
fn a_colour_bar_has_two_ticks_at_any_height() {
    let frame = Frame::default()
        .with_categorical("c", ["a", "b", "a", "b"])
        .and_then(|f| f.with_categorical("r", ["r", "r", "s", "s"]))
        .and_then(|f| f.with_numeric("v", vec![0.31, 0.38, 0.42, 0.49]))
        .expect("the test frame");
    for height in [90.0, 120.0, 160.0, 240.0, 380.0] {
        let harness = harness(|| spec::heatmap(&frame).x("c").y("r").value("v").height(height), Look::STANDARD, false);
        let plot = plot(&harness);
        let ticks = shapes(&harness)
            .into_iter()
            .filter(|shape| {
                matches!(shape, Shape::LineSegment { points, .. }
                if points[0].y == points[1].y && points[0].x > plot.right())
            })
            .count();
        assert!(ticks >= 2, "{height}: {ticks} ticks");
    }
}

/// A focused legend entry shows exactly one focus ring in every theme; Tab walks the legend's
/// entries but never stops on the plot, which has no keys (the table view is the keyboard's
/// way to the data).
#[test]
fn legend_entries_ring_once_and_the_plot_takes_no_focus() {
    let frame = frame();
    for theme in Theme::ALL {
        let mut harness = harness(|| spec::scatter(&frame).x("x").y("y").hue("g"), theme.look, theme.dark);
        harness.get_by_label("a").focus();
        harness.run_steps(2);
        let ring = theme.palette().focus_ring();
        let rings = shapes(&harness)
            .into_iter()
            .filter(|shape| matches!(shape, Shape::Rect(rect) if rect.stroke == ring))
            .count();
        assert_eq!(rings, 1, "{theme:?}");
        let plot = plot(&harness);
        for _ in 0..6 {
            harness.key_press(egui::Key::Tab);
            harness.run_steps(1);
            let focused = harness.ctx.memory(|memory| memory.focused());
            let rect = focused.and_then(|id| harness.ctx.read_response(id)).map(|response| response.rect);
            assert_ne!(rect, Some(plot), "{theme:?}: the plot took the keyboard");
        }
    }
}

/// The line segments `harness` painted in `colour`, inside its plot or (`inside` false) out of
/// it, in the legend: a dashed line is drawn as segments.
fn segments(harness: &Harness<'_, Option<egui::Id>>, colour: Color32, inside: bool) -> usize {
    let plot = plot(harness);
    shapes(harness)
        .iter()
        .filter(|shape| match shape {
            Shape::LineSegment { points, stroke } => {
                stroke.color == colour && plot.contains(points[0].lerp(points[1], 0.5)) == inside
            }
            _ => false,
        })
        .count()
}

/// The squares of a marker's size `harness` painted in `ground` (a marker cut out of a bar or
/// a legend's swatch), inside its plot or out of it.
fn cut_squares(harness: &Harness<'_, Option<egui::Id>>, ground: Color32, inside: bool) -> usize {
    let plot = plot(harness);
    let side = CHART_MARKER / 2.0 * 1.8;
    shapes(harness)
        .iter()
        .filter(|shape| match shape {
            Shape::Rect(rect) => {
                rect.fill == ground
                    && (rect.rect.width() - side).abs() < 0.01
                    && plot.contains(rect.rect.center()) == inside
            }
            _ => false,
        })
        .count()
}

/// High contrast codes every series by more than its hue, the same way in the plot and in its
/// legend: bars and their swatches carry the series' marker, a layered histogram's steps and
/// boxes and their swatches the series' dash. The other themes key series by hue alone. The
/// second series takes the second marker (a square) and the first dash.
#[test]
fn legends_carry_the_plot_s_redundant_code_under_high_contrast() {
    let frame = frame().with_categorical("h", ["p", "q", "q", "p", "p", "q"]).expect("the test frame");
    for Theme { look, dark } in Theme::ALL {
        let colours = colours(look, dark);
        let high = colours.redundant;
        let (first, second) = (colours.categorical[0], colours.categorical[1]);
        let bars = harness(|| spec::bar(&frame).x("g").y("y").hue("h"), look, dark);
        assert_eq!(cut_squares(&bars, colours.plot, true) >= 2, high, "{look:?} {dark}: bars' markers");
        assert_eq!(cut_squares(&bars, colours.plot, false), usize::from(high), "{look:?} {dark}: the swatch's");
        let steps = harness(|| spec::hist(&frame).x("y").hue("h"), look, dark);
        assert_eq!(segments(&steps, second, true) > 0, high, "{look:?} {dark}: steps dashed");
        assert_eq!(segments(&steps, second, false) > 0, high, "{look:?} {dark}: the swatch's edge dashed");
        let boxes = harness(|| spec::boxplot(&frame).x("g").y("y").hue("h"), look, dark);
        let (solid, dashed) = (segments(&boxes, first, true), segments(&boxes, second, true));
        assert_eq!(dashed > solid, high, "{look:?} {dark}: boxes' outlines dashed: {dashed} against {solid}");
        assert_eq!(segments(&boxes, second, false) > 0, high, "{look:?} {dark}: the swatch's edge dashed");
    }
}

/// A chart of `kind` over [`frame`] with a second category `h`: every kind has an arm, so a
/// new kind does not compile until it is drawn in [`every_kind_draws_in_every_theme`].
fn chart_of(kind: Kind, frame: &Frame) -> Chart<'_> {
    match kind {
        Kind::Scatter => spec::scatter(frame).x("x").y("y").hue("g"),
        Kind::Line => spec::line(frame).x("x").y("y").hue("g"),
        Kind::Hist => spec::hist(frame).x("y").hue("g"),
        Kind::Kde => spec::kde(frame).x("y").hue("g"),
        Kind::Ecdf => spec::ecdf(frame).x("y").hue("g"),
        Kind::Bar => spec::bar(frame).x("g").y("y").hue("h"),
        Kind::Count => spec::count(frame).x("g").hue("h"),
        Kind::Box => spec::boxplot(frame).x("g").y("y").hue("h"),
        Kind::Violin => spec::violin(frame).x("g").y("y").hue("h"),
        Kind::Heatmap => spec::heatmap(frame).x("g").y("h").value("y"),
        Kind::Reg => spec::reg(frame).x("x").y("y").hue("g"),
    }
}

/// The colours of a heatmap's cells in `colours`: its sequential ramp, the stops and every
/// 256th between each pair.
fn ramp_colours(colours: &ChartColours) -> Vec<Color32> {
    colours
        .sequential
        .windows(2)
        .flat_map(|pair| (0..=256).map(move |step| pair[0].lerp_to_gamma(pair[1], step as f32 / 256.0)))
        .collect()
}

/// The colours a chart in `theme` may paint inside its plot: the ground, the grid and axis,
/// the series' hues and those washed for bands and bodies, a heatmap's ramp, and the
/// palette's ink (error bars).
fn look_colours(theme: Theme) -> Vec<Color32> {
    let palette = theme.palette();
    let colours = palette.chart();
    let mut allowed = vec![colours.plot, colours.grid, colours.axis, colours.other, palette.text, Color32::TRANSPARENT];
    allowed.extend(colours.categorical);
    allowed.extend(colours.diverging);
    let washed: Vec<Color32> =
        allowed.iter().map(|colour| colour.gamma_multiply(look::chart::CHART_WASH_OPACITY)).collect();
    allowed.extend(washed);
    allowed.extend(ramp_colours(&colours));
    allowed
}

/// Whether `colour` is one of `known`, within a unit a channel (a lerp's rounding).
fn among(colour: Color32, known: &[Color32]) -> bool {
    known.iter().any(|known| known.to_array().iter().zip(colour.to_array()).all(|(a, b)| a.abs_diff(b) <= 1))
}

/// The fill and stroke colours of a shape that is not text (text takes the palette's ink).
fn shape_colours(shape: &Shape) -> Vec<Color32> {
    match shape {
        Shape::Circle(circle) => vec![circle.fill, circle.stroke.color],
        Shape::LineSegment { stroke, .. } => vec![stroke.color],
        Shape::Path(path) => match path.stroke.color {
            egui::epaint::ColorMode::Solid(stroke) => vec![path.fill, stroke],
            egui::epaint::ColorMode::UV(_) => vec![path.fill, Color32::PLACEHOLDER],
        },
        Shape::Rect(rect) => vec![rect.fill, rect.stroke.color],
        Shape::Mesh(mesh) => mesh.vertices.iter().map(|vertex| vertex.color).collect(),
        _ => Vec::new(),
    }
}

/// Every kind of chart ([`Kind::ALL`]) in every theme ([`Theme::ALL`]): it is drawn (a plot
/// on the look's opaque ground, its first series in the look's first hue or, for a heatmap,
/// its cells on the look's sequential ramp), every shape is finite, and every colour of a
/// shape within the plot comes from the look.
#[test]
fn every_kind_draws_in_every_theme() {
    let frame = frame().with_categorical("h", ["p", "q", "q", "p", "p", "q"]).expect("the test frame");
    for kind in Kind::ALL {
        assert_eq!(chart_of(kind, &frame).spec.kind, kind);
        for theme in Theme::ALL {
            let case = format!("{kind:?} in {}", theme.name());
            let harness = harness(|| chart_of(kind, &frame), theme.look, theme.dark);
            assert_finite_shapes(&harness, &case);
            let plot = plot(&harness);
            let colours = colours(theme.look, theme.dark);
            let painted: Vec<Color32> = shapes(&harness)
                .into_iter()
                .filter(|shape| {
                    !matches!(shape, Shape::Text(_)) && plot.expand(1.0).contains_rect(shape.visual_bounding_rect())
                })
                .flat_map(shape_colours)
                .collect();
            assert!(painted.contains(&colours.plot), "{case}: no plot ground");
            let series = if kind == Kind::Heatmap { ramp_colours(&colours) } else { vec![colours.categorical[0]] };
            assert!(painted.iter().any(|colour| among(*colour, &series)), "{case}: its first series is not drawn");
            let allowed = look_colours(theme);
            for colour in painted {
                assert!(among(colour, &allowed), "{case}: {colour:?} is not the look's");
            }
        }
    }
}

/// The positions a shape is drawn at.
pub(crate) fn positions(shape: &Shape) -> Vec<Pos2> {
    match shape {
        Shape::Circle(circle) => vec![circle.center, Pos2::new(circle.radius, circle.radius)],
        Shape::LineSegment { points, .. } => points.to_vec(),
        Shape::Path(path) => path.points.clone(),
        Shape::Rect(rect) => vec![rect.rect.min, rect.rect.max],
        Shape::Text(text) => vec![text.pos],
        Shape::Mesh(mesh) => mesh.vertices.iter().map(|vertex| vertex.pos).collect(),
        _ => Vec::new(),
    }
}

/// No shape painted has a NaN or infinite position, and tessellating them (where epaint
/// asserts on NaN) passes.
fn assert_finite_shapes(harness: &Harness<'_, Option<egui::Id>>, case: &str) {
    for shape in shapes(harness) {
        let positions = positions(shape);
        assert!(positions.iter().all(|at| at.is_finite()), "{case}: {shape:?}");
    }
    let _ = harness.ctx.tessellate(harness.output().shapes.clone(), harness.ctx.pixels_per_point());
}

/// Data as far apart as the finite numbers go, values a ulp apart, NaN and the infinities in
/// every kind of chart: drawn, zoomed in and out and panned, nothing panics and no shape is
/// NaN or infinite.
#[test]
fn extreme_numbers_draw_finite_shapes() {
    let columns: [(&str, Vec<f64>); 4] = [
        ("huge", vec![1.2e-46, 7.9e223, -3.1e83, 7.6e299, -1.7e308, 1.7e308, 14.5, 0.0]),
        (
            "ulp",
            vec![
                -2.637503341224071e-193, -2.6375033412240706e-193, -2.637503341224071e-193, -2.6375033412240706e-193,
                -2.637503341224071e-193, -2.6375033412240706e-193, -2.637503341224071e-193, -2.6375033412240706e-193,
            ],
        ),
        ("subnormal", vec![-5e-324, -5e-324, 0.0, 5e-324, -5e-324, 0.0, 5e-324, 0.0]),
        ("broken", vec![f64::NAN, 1.0, f64::INFINITY, 2.0, f64::NEG_INFINITY, 3.0, f64::NAN, 4.0]),
    ];
    let kinds: [fn(&Frame) -> Chart<'_>; 6] = [
        |frame| spec::scatter(frame).x("x").y("y"),
        |frame| spec::line(frame).x("x").y("y"),
        |frame| spec::hist(frame).x("x").hist_stat(crate::stats::hist::HistStat::Density),
        |frame| spec::kde(frame).x("x"),
        |frame| spec::ecdf(frame).x("x"),
        |frame| spec::reg(frame).x("x").y("y"),
    ];
    for (name, values) in &columns {
        let frame = Frame::default()
            .with_numeric("x", values.clone())
            .and_then(|f| f.with_numeric("y", values.iter().rev().copied().collect::<Vec<f64>>()))
            .expect("the test frame");
        for (index, kind) in kinds.iter().enumerate() {
            let case = format!("{name} kind {index}");
            let mut harness = harness(|| kind(&frame), Look::STANDARD, false);
            assert_finite_shapes(&harness, &case);
            let id = harness.state().expect("the chart was shown, so its id is kept");
            // A chart left with nothing to draw says so and has no plot to zoom.
            let Some(centre) = crate::show::plot_rect(&harness.ctx, id).map(|plot| plot.center()) else { continue };
            for delta in [2400.0, -4800.0, 9600.0] {
                harness.hover_at(centre);
                harness.event(Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, delta),
                    phase: egui::TouchPhase::Move,
                    modifiers: Modifiers::NONE,
                });
                harness.run_steps(30);
                assert_finite_shapes(&harness, &case);
            }
            harness.drag_at(centre);
            harness.hover_at(centre + Vec2::new(150.0, -90.0));
            harness.run_steps(2);
            harness.event(Event::PointerButton {
                pos: centre + Vec2::new(150.0, -90.0),
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            });
            harness.run_steps(2);
            assert_finite_shapes(&harness, &case);
        }
    }
}

/// A height that is negative, NaN or infinite draws the chart without egui's assertion on a
/// negative size; a negative one takes no room.
#[test]
fn any_height_draws() {
    let frame = frame();
    for height in [-1.0, -2.3e-11, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e9] {
        let harness = harness(|| spec::scatter(&frame).x("x").y("y").height(height), Look::STANDARD, false);
        assert_finite_shapes(&harness, &format!("height {height}"));
    }
}

/// Disabled, a chart answers no pointer: a click on a legend entry hides nothing. Under high
/// contrast its plot is edged in the look's disabled colour in dashes and its legend's words
/// are italic in that colour; elsewhere the legend keeps its ink, faded once by egui.
#[test]
fn a_disabled_chart_answers_no_pointer_and_is_marked_under_high_contrast() {
    let frame = frame();
    for theme in Theme::ALL {
        let mut harness =
            Harness::builder().with_size(Vec2::new(640.0, 420.0)).with_step_dt(1.0 / 60.0).build_ui_state(
                |ui, id: &mut Option<egui::Id>| {
                    trellis_egui::layout::enabled(ui, false, |ui| {
                        *id = Some(ui.make_persistent_id("chart"));
                        spec::scatter(&frame).x("x").y("y").hue("g").show(ui, "chart");
                    });
                },
                None,
            );
        theme.install(&harness.ctx);
        harness.run_steps(3);
        harness.get_by_label("a").click();
        harness.run_steps(3);
        assert!(!state(&harness).is_hidden(Semantic::Hue, "a"), "{}", theme.label());
        let palette = theme.palette();
        let shown = shapes(&harness);
        let entry = shown.iter().find_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == "a" => {
                let glyph = text.galley.rows.iter().flat_map(|row| &row.visuals.mesh.vertices).next()?.color;
                Some((glyph, text.galley.job.sections.iter().all(|section| section.format.italics)))
            }
            _ => None,
        });
        let dashes = |colour: Color32| {
            shown
                .iter()
                .filter(|shape| matches!(shape, Shape::LineSegment { stroke, .. } if stroke.color == colour))
                .count()
        };
        match palette.disabled_style() {
            Some(style) => {
                assert_eq!(entry, Some((style.text, true)), "{}", theme.label());
                assert!(dashes(style.border) > 16, "{}: the plot's dashed edge", theme.label());
            }
            None => {
                let faded = palette.text.gamma_multiply(palette.disabled_alpha());
                assert_eq!(entry, Some((faded, false)), "{}", theme.label());
            }
        }
    }
}
