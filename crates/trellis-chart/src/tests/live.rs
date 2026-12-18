//! Charts of changing data: the revision that spares reading the data, the rolling window's
//! colours, following the newest x and the "Back to live" button, and the slower pace of
//! costly statistics.

use egui::accesskit::Role;
use egui::{Event, Modifiers, MouseWheelUnit, PointerButton, Shape, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use trellis_egui::look::chart::CHART_MARKER;
use trellis_egui::look::{self, Look, contrast_ratio};

use super::{circles_in as circles, colours, shapes_of as shapes, themes};
use crate::frame::{Frame, Value};
use crate::kinds::{self, tally};
use crate::pace::{STATS_INTERVAL, STATS_SETTLE, kept_scene, tally as hashes};
use crate::scene::Mark;
use crate::spec::{Chart, Kind};
use crate::view::{ChartState, Range};

/// What a live harness draws: a chart of `kind` over `frame` (x "t", y "v", hue "g" when
/// `hue`), by `revision` when given, following `follow` of x when given.
struct Live {
    frame: Frame,
    kind: Kind,
    hue: bool,
    revision: Option<u64>,
    follow: Option<f64>,
    id: Option<egui::Id>,
}

impl Live {
    fn new(kind: Kind, frame: Frame) -> Live {
        Live { frame, kind, hue: false, revision: None, follow: None, id: None }
    }

    fn chart(&self) -> Chart<'_> {
        let mut chart = Chart::new(self.kind, &self.frame).x("t");
        if self.kind != Kind::Kde {
            chart = chart.y("v");
        }
        if self.hue {
            chart = chart.hue("g");
        }
        if let Some(revision) = self.revision {
            chart = chart.revision(revision);
        }
        if let Some(span) = self.follow {
            chart = chart.follow_x(span);
        }
        chart
    }

    /// Push the row (`t`, `v`, `g`).
    fn push(&mut self, t: f64, v: f64, g: &str) {
        self.frame.push_row(&[t.into(), v.into(), Value::from(g)]).unwrap();
    }
}

/// Rows `t` from 0 to `count - 1`, one each, `v` a wave, all in group "a".
fn rows(count: u32) -> Frame {
    let t: Vec<f64> = (0..count).map(f64::from).collect();
    let v: Vec<f64> = t.iter().map(|t| (t / 3.0).sin() * 10.0).collect();
    let g = vec!["a"; t.len()];
    Frame::default()
        .with_numeric("t", t)
        .and_then(|f| f.with_numeric("v", v))
        .and_then(|f| f.with_categorical("g", g))
        .unwrap()
}

fn harness(live: Live, look: Look, dark: bool) -> Harness<'static, Live> {
    let mut harness = Harness::builder().with_size(Vec2::new(640.0, 420.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, live: &mut Live| {
            live.id = Some(ui.make_persistent_id("chart"));
            live.chart().show(ui, "chart");
        },
        live,
    );
    look::install_look(&harness.ctx, look);
    harness.ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    harness.run_steps(3);
    harness
}

fn id(harness: &Harness<'_, Live>) -> egui::Id {
    harness.state().id.unwrap()
}

fn window(harness: &Harness<'_, Live>) -> Option<(Range, Range)> {
    ChartState::load(&harness.ctx, id(harness)).window
}

/// The plot's AccessKit description: its axes' ranges as shown.
fn description(harness: &Harness<'_, Live>) -> String {
    harness.get_by_role(Role::Image).accesskit_node().description().unwrap_or_default().to_owned()
}

fn plot(harness: &Harness<'_, Live>) -> egui::Rect {
    crate::show::plot_rect(&harness.ctx, id(harness)).unwrap()
}

/// Scroll the wheel over the plot's centre and let egui spread it out.
fn zoom(harness: &mut Harness<'_, Live>) {
    harness.hover_at(plot(harness).center());
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(0.0, 120.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(60);
}

/// While the revision stays, the chart neither hashes the data nor builds its scene, even
/// when rows come; a new revision builds it once. Without one, the data is hashed each frame.
#[test]
fn an_unchanged_revision_reads_nothing() {
    let mut live = Live::new(Kind::Line, rows(40));
    live.revision = Some(1);
    let mut harness = harness(live, Look::STANDARD, false);
    let (builds, hashed) = (tally::builds(), hashes::fingerprints());
    assert_eq!(hashed, 0, "a revision is never a reason to read the data");
    harness.state_mut().push(40.0, 0.0, "a");
    harness.run_steps(30);
    assert_eq!(tally::builds(), builds, "the revision stayed, so the scene did");
    harness.state_mut().revision = Some(2);
    harness.run_steps(30);
    assert_eq!(tally::builds(), builds + 1);
    assert_eq!(hashes::fingerprints(), 0);
    harness.state_mut().revision = None;
    harness.run_steps(10);
    assert!(hashes::fingerprints() >= 10, "without a revision the data is hashed every frame");
}

/// Rows of a level all dropped from a rolling window: the level stays in the legend and the
/// other level keeps its colour.
#[test]
fn dropping_rows_keeps_the_colours() {
    let mut live = Live::new(Kind::Scatter, rows(0).with_max_rows(4));
    live.hue = true;
    for t in 0..3 {
        live.push(f64::from(t), 1.0, "a");
    }
    for t in 3..6 {
        live.push(f64::from(t), f64::from(t), "b");
    }
    let mut harness = harness(live, Look::STANDARD, false);
    let colours = colours(Look::STANDARD, false);
    let dots = |harness: &Harness<'_, Live>, slot: usize| {
        let plot = plot(harness);
        circles(&harness.output().shapes, plot, CHART_MARKER / 2.0, colours.categorical[slot]).len()
    };
    assert_eq!((dots(&harness, 0), dots(&harness, 1)), (1, 3));
    harness.state_mut().push(6.0, 6.0, "b");
    harness.run_steps(3);
    assert_eq!(dots(&harness, 0), 0, "a's rows are gone");
    assert_eq!(dots(&harness, 1), 4, "b keeps its colour, it does not take a's");
    assert!(harness.query_by_label("a").is_some(), "a stays in the legend");
}

/// A following chart shows the newest span of x and moves with new rows.
#[test]
fn following_moves_with_the_data() {
    let mut live = Live::new(Kind::Line, rows(51));
    live.follow = Some(10.0);
    let mut harness = harness(live, Look::STANDARD, false);
    assert!(description(&harness).contains("t from 40 to 50"), "{}", description(&harness));
    for t in 51..=60 {
        harness.state_mut().push(f64::from(t), 0.0, "a");
    }
    harness.run_steps(3);
    assert!(description(&harness).contains("t from 50 to 60"), "{}", description(&harness));
    assert!(harness.query_by_label("Back to live").is_none(), "following, no button");
}

/// A zoom stops following (new rows leave the view where it is) and shows "Back to live";
/// clicking it follows again.
#[test]
fn a_zoom_pauses_and_the_button_resumes() {
    let mut live = Live::new(Kind::Line, rows(51));
    live.follow = Some(10.0);
    let mut harness = harness(live, Look::STANDARD, false);
    zoom(&mut harness);
    let paused = window(&harness);
    assert!(paused.is_some());
    for t in 51..=60 {
        harness.state_mut().push(f64::from(t), 0.0, "a");
    }
    harness.run_steps(3);
    assert_eq!(window(&harness), paused, "paused: the view stays");
    let button = harness.get_by_label("Back to live");
    assert_eq!(button.accesskit_node().role(), Role::Button);
    button.click();
    harness.run_steps(3);
    assert_eq!(window(&harness), None);
    assert!(description(&harness).contains("t from 50 to 60"), "{}", description(&harness));
    assert!(harness.query_by_label("Back to live").is_none());
}

/// The button works from the keyboard: focused, Enter follows again.
#[test]
fn the_button_takes_the_keyboard() {
    let mut live = Live::new(Kind::Line, rows(51));
    live.follow = Some(10.0);
    let mut harness = harness(live, Look::STANDARD, true);
    zoom(&mut harness);
    harness.get_by_label("Back to live").focus();
    harness.run_steps(1);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(window(&harness), None);
}

/// A double click, which shows all the data on any chart, follows again too.
#[test]
fn a_double_click_resumes() {
    let mut live = Live::new(Kind::Line, rows(51));
    live.follow = Some(10.0);
    let mut harness = harness(live, Look::GLASS, false);
    zoom(&mut harness);
    assert!(window(&harness).is_some());
    let centre = plot(&harness).center();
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
    assert_eq!(window(&harness), None);
    assert!(description(&harness).contains("t from 40 to 50"), "{}", description(&harness));
}

/// In every theme the button is drawn inside the plot, its words readable on the plot's
/// ground and its frame set apart from it.
#[test]
fn the_button_shows_in_every_theme() {
    for (look, dark) in themes() {
        let mut live = Live::new(Kind::Line, rows(51));
        live.follow = Some(10.0);
        let mut harness = harness(live, look, dark);
        let id = id(&harness);
        let mut state = ChartState::load(&harness.ctx, id);
        state.window = Some(((42.0, 48.0), (-10.0, 10.0)));
        state.store(&harness.ctx, id);
        harness.run_steps(3);
        let button = harness.get_by_label("Back to live");
        let bounds = button.rect();
        assert!(plot(&harness).contains_rect(bounds), "{look:?} {dark}");
        let colours = colours(look, dark);
        let words = shapes(&harness.output().shapes).into_iter().find_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == "Back to live" => Some(text.fallback_color),
            _ => None,
        });
        let ink = words.unwrap_or_else(|| panic!("{look:?} {dark}: no words"));
        assert!(contrast_ratio(ink, colours.plot) >= 4.5, "{look:?} {dark}");
        let framed = shapes(&harness.output().shapes).into_iter().any(|shape| match shape {
            Shape::Rect(rect) if (rect.rect.center() - bounds.center()).length() < 1.0 => {
                rect.fill != colours.plot || rect.stroke.color != colours.plot
            }
            _ => false,
        });
        assert!(framed, "{look:?} {dark}: no frame");
    }
}

/// Rows coming every frame: the line moves with each, the bootstrap bands are computed in
/// full no more often than the pace allows, and once the rows stop the chart ends on what
/// it computes for data that never changed.
#[test]
fn costly_statistics_keep_a_slower_pace_then_settle() {
    // Three values at each t, so each point has a bootstrap interval.
    let frame = rows(0);
    let mut live = Live::new(Kind::Line, frame);
    for row in 0..60 {
        live.push(f64::from(row / 3), f64::from(row % 5), "a");
    }
    let mut harness = harness(live, Look::STANDARD, false);
    let full = tally::full();
    let seconds = 1.0;
    let frames = (seconds * 60.0) as u32;
    for row in 60..60 + frames {
        harness.state_mut().push(f64::from(row / 3), f64::from(row % 7), "a");
        harness.step();
        let scene = kept_scene(&harness.ctx, id(&harness)).unwrap();
        let newest = f64::from(row / 3);
        let reaches = scene.marks.iter().any(|mark| match mark {
            Mark::Path { points, .. } => points.last().is_some_and(|at| at[0] == newest),
            _ => false,
        });
        assert!(reaches, "the line has the newest row at once");
        assert!(scene.marks.iter().any(|mark| matches!(mark, Mark::Area { .. })), "a band is kept meanwhile");
    }
    let computed = tally::full() - full;
    let most = (seconds / STATS_INTERVAL).ceil() as usize + 1;
    assert!(computed >= 1 && computed <= most, "{computed} full computations in {seconds} s");
    let before = tally::full();
    harness.run_steps((STATS_SETTLE * 60.0) as usize + 2);
    assert_eq!(tally::full(), before + 1, "one full computation once the data stands still");
    let live = harness.state();
    let chart = live.chart();
    let settled = kept_scene(&harness.ctx, id(&harness)).unwrap();
    let still = kinds::build(chart.frame, &chart.spec).unwrap();
    assert_eq!(format!("{settled:?}"), format!("{still:?}"), "the same as for data that never changed");
}

/// Densities keep their last curve while the data changes, and settle on the new one.
#[test]
fn densities_keep_their_curve_until_settled() {
    let mut live = Live::new(Kind::Kde, rows(0));
    live.frame = Frame::default()
        .with_numeric("t", (0..80).map(|i| f64::from(i % 9)).collect::<Vec<_>>())
        .and_then(|f| f.with_numeric("v", vec![0.0; 80]))
        .and_then(|f| f.with_categorical("g", vec!["a"; 80]))
        .unwrap();
    let mut harness = harness(live, Look::STANDARD, false);
    let first = kept_scene(&harness.ctx, id(&harness)).unwrap();
    harness.state_mut().push(30.0, 0.0, "a");
    harness.step();
    let meanwhile = kept_scene(&harness.ctx, id(&harness)).unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &meanwhile), "the last curve, not a new one yet");
    harness.run_steps((STATS_SETTLE * 60.0) as usize + 2);
    let settled = kept_scene(&harness.ctx, id(&harness)).unwrap();
    assert!(!std::sync::Arc::ptr_eq(&first, &settled));
}
