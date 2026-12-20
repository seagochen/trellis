//! The scenes each kind builds: their marks, hover targets and tables, and the errors of a
//! chart that cannot be drawn.

use super::build;
use crate::frame::{ColumnKind, Frame, FrameError};
use crate::scene::{Axis, Hover, Mark};
use crate::spec::{self, Chart, ChartError, Kind, Mapping};
use crate::stats::StatError;
use trellis_colormap::{Colormap, Shading};

/// Twelve rows: x and y numbers, a category of three levels, a group of two.
fn frame() -> Frame {
    let x: Vec<f64> = (0..12).map(f64::from).collect();
    let y: Vec<f64> = x.iter().map(|x| 2.0 * x + (x * 1.7).sin()).collect();
    let cat: Vec<&str> = (0..12).map(|i| ["a", "b", "c"][i % 3]).collect();
    let group: Vec<&str> = (0..12).map(|i| if i < 6 { "g" } else { "h" }).collect();
    Frame::default()
        .with_numeric("x", x)
        .and_then(|f| f.with_numeric("y", y))
        .and_then(|f| f.with_categorical("cat", cat))
        .and_then(|f| f.with_categorical("group", group))
        .expect("the test frame")
}

fn scene(chart: Chart<'_>) -> Result<crate::scene::Scene, ChartError> {
    build(chart.frame, &chart.spec)
}

/// Every kind draws marks, can be hovered and lists rows, with and without hue.
#[test]
fn every_kind_draws_hovers_and_lists() {
    let frame = frame();
    let charts = [
        spec::scatter(&frame).x("x").y("y"),
        spec::line(&frame).x("x").y("y"),
        spec::hist(&frame).x("y"),
        spec::kde(&frame).x("y"),
        spec::ecdf(&frame).x("y"),
        spec::bar(&frame).x("cat").y("y"),
        spec::count(&frame).x("cat"),
        spec::boxplot(&frame).x("cat").y("y"),
        spec::violin(&frame).x("cat").y("y"),
        spec::heatmap(&frame).x("cat").y("group").value("y"),
        spec::reg(&frame).x("x").y("y"),
    ];
    for chart in charts {
        let kind = chart.spec.kind;
        for hue in [false, true] {
            let chart = if hue && kind != Kind::Heatmap { chart.clone().hue("group") } else { chart.clone() };
            let found = scene(chart).unwrap_or_else(|error| panic!("{kind:?}: {error}"));
            assert!(!found.marks.is_empty(), "{kind:?}");
            assert!(!found.table.rows.is_empty(), "{kind:?}");
            assert!(found.table.rows.iter().all(|(_, row)| row.len() <= found.table.titles.len()), "{kind:?}");
            assert!(!matches!(found.hover, Hover::None), "{kind:?}");
            if hue && kind != Kind::Heatmap {
                assert_eq!(found.hues.len(), 2, "{kind:?}");
            }
        }
    }
}

/// A line through x with several values a point goes through their mean, with a band.
#[test]
fn a_line_estimates_repeated_x() {
    let frame = Frame::default()
        .with_numeric("x", vec![1.0, 1.0, 1.0, 2.0, 2.0, 2.0])
        .and_then(|f| f.with_numeric("y", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]))
        .expect("the test frame");
    let found = scene(spec::line(&frame).x("x").y("y")).unwrap_or_else(|error| panic!("{error}"));
    let path = found.marks.iter().find_map(|mark| match mark {
        Mark::Path { points, .. } => Some(points.clone()),
        _ => None,
    });
    assert_eq!(path, Some(vec![[1.0, 2.0], [2.0, 5.0]]));
    assert!(found.marks.iter().any(|mark| matches!(mark, Mark::Area { .. })));
}

/// Bars grow from zero, the numeric axis reaching it; the categorical axis lists the levels.
#[test]
fn bars_grow_from_zero() {
    let frame = frame();
    let found = scene(spec::count(&frame).x("cat")).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(found.x, Axis::Categorical(vec!["a".into(), "b".into(), "c".into()]));
    assert!(matches!(found.y, Axis::Continuous { low, high } if low == 0.0 && high == 4.0));
}

/// Empty data and data all missing draw nothing, and say so.
#[test]
fn empty_and_missing_data_have_nothing_to_draw() {
    let empty = Frame::default()
        .with_numeric("x", Vec::new())
        .and_then(|f| f.with_numeric("y", Vec::new()))
        .expect("the test frame");
    let nan = Frame::default()
        .with_numeric("x", vec![f64::NAN; 4])
        .and_then(|f| f.with_numeric("y", vec![f64::NAN; 4]))
        .expect("the test frame");
    for frame in [&empty, &nan] {
        for chart in [
            spec::scatter(frame).x("x").y("y"),
            spec::line(frame).x("x").y("y"),
            spec::hist(frame).x("x"),
            spec::ecdf(frame).x("x"),
            spec::reg(frame).x("x").y("y"),
        ] {
            let kind = chart.spec.kind;
            assert!(scene(chart).is_err_and(|error| error == ChartError::NoData), "{kind:?}");
        }
    }
}

/// One point is drawn where it can be; a density of one value says why it cannot.
#[test]
fn one_point() {
    let frame = Frame::default()
        .with_numeric("x", vec![3.0])
        .and_then(|f| f.with_numeric("y", vec![4.0]))
        .expect("the test frame");
    assert!(scene(spec::scatter(&frame).x("x").y("y")).is_ok());
    assert!(scene(spec::hist(&frame).x("x")).is_ok());
    assert!(scene(spec::ecdf(&frame).x("x")).is_ok());
    assert!(matches!(scene(spec::kde(&frame).x("x")), Err(ChartError::Stat(StatError::TooFew { .. }))));
}

/// Mappings are checked: missing columns, wrong kinds, required and refused channels.
#[test]
fn mappings_are_checked() {
    let frame = frame();
    assert_eq!(
        spec::scatter(&frame).x("x").y("nope").check(),
        Err(ChartError::Frame(FrameError::MissingColumn("nope".into())))
    );
    assert_eq!(
        spec::scatter(&frame).x("cat").y("y").check(),
        Err(ChartError::Frame(FrameError::WrongKind { column: "cat".into(), expected: ColumnKind::Numeric }))
    );
    assert_eq!(
        spec::bar(&frame).x("x").y("y").check(),
        Err(ChartError::Frame(FrameError::WrongKind { column: "x".into(), expected: ColumnKind::Categorical }))
    );
    assert_eq!(spec::scatter(&frame).x("x").check(), Err(ChartError::Missing(Mapping::Y)));
    assert_eq!(spec::hist(&frame).x("x").y("y").check(), Err(ChartError::Unsupported(Mapping::Y)));
    assert_eq!(spec::bar(&frame).x("cat").y("y").size("x").check(), Err(ChartError::Unsupported(Mapping::Size)));
    assert_eq!(
        spec::heatmap(&frame).x("cat").y("group").value("y").hue("cat").check(),
        Err(ChartError::Unsupported(Mapping::Hue))
    );
    assert!(spec::scatter(&frame).x("x").y("y").size("cat").style("group").hue("cat").check().is_ok());
}

/// A hue of eleven levels shows seven and "Other": no series past the eighth entry.
#[test]
fn many_levels_fold_into_other() {
    let levels: Vec<String> = (0..11).map(|i| format!("L{i}")).collect();
    let frame = Frame::default()
        .with_categorical("q", vec!["Q"; 11])
        .and_then(|f| f.with_categorical("line", levels))
        .expect("the test frame");
    let found = scene(spec::count(&frame).x("q").hue("line")).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(found.hues.len(), 8);
    assert_eq!(found.hues[7].slot, None);
    let other = found.marks.iter().find_map(|mark| match mark {
        Mark::Bar { tag, tip, .. } if tag.hue == 7 => Some(*tip),
        _ => None,
    });
    assert_eq!(other, Some(4.0));
}

/// A heatmap's cells take their mean, placed on the scale; centred, the scale is symmetric.
#[test]
fn heatmap_cells_take_their_mean() {
    let frame = Frame::default()
        .with_categorical("c", ["a", "a", "b"])
        .and_then(|f| f.with_categorical("r", ["r", "r", "r"]))
        .and_then(|f| f.with_numeric("v", vec![1.0, 3.0, 6.0]))
        .expect("the test frame");
    let found = scene(spec::heatmap(&frame).x("c").y("r").value("v")).unwrap_or_else(|error| panic!("{error}"));
    let places: Vec<f32> = found
        .marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Cell { place, .. } => Some(*place),
            _ => None,
        })
        .collect();
    assert_eq!(places, [0.0, 1.0]);
    let centred =
        scene(spec::heatmap(&frame).x("c").y("r").value("v").centre(0.0)).unwrap_or_else(|error| panic!("{error}"));
    assert!(centred.scale.is_some_and(|scale| scale.diverging && scale.low == -6.0 && scale.high == 6.0));
    assert!(found.scale.is_some_and(|scale| scale.map.is_none()), "the look's ramp by default");
}

/// A heatmap told a colour map keeps it (reversed when asked) on its scale; reversing alone
/// with no map chosen leaves the look's ramp only when false.
#[test]
fn heatmap_takes_a_colour_map() {
    let frame = Frame::default()
        .with_categorical("c", ["a", "b"])
        .and_then(|f| f.with_categorical("r", ["r", "r"]))
        .and_then(|f| f.with_numeric("v", vec![1.0, 6.0]))
        .expect("the test frame");
    let base = || spec::heatmap(&frame).x("c").y("r").value("v");
    let map = |chart: Chart<'_>| scene(chart).ok().and_then(|found| found.scale).and_then(|scale| scale.map);
    assert_eq!(map(base().colormap(Colormap::Viridis)), Some(Shading::new(Colormap::Viridis)));
    let reversed = Shading::new(Colormap::Inferno).reversed(true);
    assert_eq!(map(base().colormap(Colormap::Inferno).reverse_colormap(true)), Some(reversed));
    assert_eq!(map(base().reverse_colormap(true).colormap(Colormap::Inferno)), Some(reversed), "either order");
    assert_eq!(map(base().reverse_colormap(false)), None);
    assert_eq!(map(base().reverse_colormap(true)), Some(Shading::default().reversed(true)));
    let options = crate::spec::Options {
        colormap: Some(Colormap::Inferno),
        reverse_colormap: true,
        ..crate::spec::Options::default()
    };
    assert_eq!(map(base().options(options)), Some(reversed), "every option is in Options too");
}

/// Following the newest span of x, y fits the values in that span only.
#[test]
fn following_fits_y_to_the_newest_span() {
    let frame = frame();
    let found = scene(spec::line(&frame).x("x").y("x").follow_x(3.0)).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(found.follow, Some(((8.0, 11.0), (8.0, 11.0))));
    assert_eq!(found.y, Axis::Continuous { low: 0.0, high: 11.0 }, "the whole extent is kept for a reset");
    let still = scene(spec::line(&frame).x("x").y("y")).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(still.follow, None);
    let bars = scene(spec::bar(&frame).x("cat").y("y").follow_x(3.0)).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(bars.follow, None, "categories do not follow");
}

/// Recalled statistics: a line's bands where its x is the same, a bar's error bars in the
/// same slot, a violin's shape in the same slot; nothing where there is no counterpart.
#[test]
fn recalled_statistics_match_by_place() {
    use super::{Recall, Stats, build_with};
    let frame = frame();
    let doubled = Frame::default()
        .with_numeric("x", (0..24).map(|i| f64::from(i / 2)).collect::<Vec<_>>())
        .and_then(|f| f.with_numeric("y", (0..24).map(|i| f64::from(i % 5)).collect::<Vec<_>>()))
        .expect("the test frame");
    let line = spec::line(&doubled).x("x").y("y");
    let full = build(line.frame, &line.spec).unwrap_or_else(|error| panic!("{error}"));
    let recall = Recall::of(&full);
    let quick = build_with(line.frame, &line.spec, Stats::Recall(&recall)).unwrap_or_else(|error| panic!("{error}"));
    let bands = |scene: &crate::scene::Scene| {
        scene.marks.iter().find_map(|mark| match mark {
            Mark::Area { low, high, .. } => Some((low.clone(), high.clone())),
            _ => None,
        })
    };
    assert_eq!(bands(&quick), bands(&full), "the same data recalls the same bands");
    for chart in [spec::bar(&frame).x("cat").y("y"), spec::violin(&frame).x("cat").y("y")] {
        let full = build(chart.frame, &chart.spec).unwrap_or_else(|error| panic!("{error}"));
        let quick = build_with(chart.frame, &chart.spec, Stats::Recall(&Recall::of(&full)))
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(format!("{:?}", quick.marks), format!("{:?}", full.marks), "{:?}", chart.spec.kind);
        let none = build_with(chart.frame, &chart.spec, Stats::Recall(&Recall::default()))
            .unwrap_or_else(|error| panic!("{error}"));
        assert!(!none.marks.iter().any(|mark| matches!(mark, Mark::ErrorBar { .. } | Mark::Violin { .. })));
    }
}

/// A heatmap whose cells all hold one value places them where the colour scale puts any value
/// of an empty range ([`trellis_colormap::position`]): at its low end.
#[test]
fn heatmap_of_one_value_sits_at_the_scale_s_low_end() {
    let frame = Frame::default()
        .with_categorical("c", ["a", "b"])
        .and_then(|f| f.with_categorical("r", ["r", "r"]))
        .and_then(|f| f.with_numeric("v", vec![4.0, 4.0]))
        .expect("the test frame");
    let found = scene(spec::heatmap(&frame).x("c").y("r").value("v")).expect("a heatmap");
    let places: Vec<f32> = found
        .marks
        .iter()
        .filter_map(|mark| if let Mark::Cell { place, .. } = mark { Some(*place) } else { None })
        .collect();
    assert_eq!(places, [0.0, 0.0]);
}

/// A live history a hundred times the followed span: points and fits follow the newest span
/// of the data, as lines do, padded as their axes are; the padding does not grow with the
/// history and push the window past the data.
#[test]
fn points_follow_the_newest_span_of_a_long_history() {
    let t: Vec<f64> = (0..=10_000).map(f64::from).collect();
    let v: Vec<f64> = t.iter().map(|t| (t / 3.0).sin()).collect();
    let frame = Frame::default().with_numeric("t", t).and_then(|f| f.with_numeric("v", v)).expect("the test frame");
    let window = |kind: Kind| {
        let chart = Chart::new(kind, &frame).x("t").y("v").follow_x(100.0);
        scene(chart).unwrap_or_else(|error| panic!("{error}")).follow.map(|(x, _)| x)
    };
    assert_eq!(window(Kind::Line), Some((9_900.0, 10_000.0)));
    for kind in [Kind::Scatter, Kind::Reg] {
        let (low, high) = window(kind).unwrap_or_else(|| panic!("{kind:?} follows"));
        assert!((low - 9_897.0).abs() < 1e-9 && (high - 10_003.0).abs() < 1e-9, "{kind:?}: {low}..{high}");
    }
}

/// A violin's density takes the chart's bandwidth adjustment, as a density curve does.
#[test]
fn violins_respond_to_the_bandwidth_adjustment() {
    let frame = frame();
    let shape = |adjust: f64| {
        let found =
            scene(spec::violin(&frame).x("cat").y("y").bw_adjust(adjust)).unwrap_or_else(|error| panic!("{error}"));
        found.marks.into_iter().find_map(|mark| match mark {
            Mark::Violin { support, half, .. } => Some((support, half)),
            _ => None,
        })
    };
    let (plain, wide) = (shape(1.0), shape(3.0));
    assert!(plain.is_some() && wide.is_some());
    assert_ne!(plain, wide, "a wider bandwidth, another shape");
}

/// A fit through two points has no band (no degrees of freedom left) but still draws its
/// line; any fit with a band draws both.
#[test]
fn a_fit_through_two_points_still_draws_its_line() {
    let count = |frame: &Frame| {
        let found = scene(spec::reg(frame).x("x").y("y")).unwrap_or_else(|error| panic!("{error}"));
        let paths = found.marks.iter().filter(|mark| matches!(mark, Mark::Path { .. })).count();
        let bands = found.marks.iter().filter(|mark| matches!(mark, Mark::Area { .. })).count();
        (paths, bands)
    };
    let two = Frame::default()
        .with_numeric("x", vec![0.0, 1.0])
        .and_then(|f| f.with_numeric("y", vec![1.0, 3.0]))
        .expect("the test frame");
    assert_eq!(count(&two), (1, 0));
    assert_eq!(count(&frame()), (1, 1));
}

/// An option a chart reads is checked with its mappings: a band's coverage outside 0 to 100
/// for a fit, a bandwidth adjustment that is not positive for densities and violins. Kinds
/// that do not read an option ignore it.
#[test]
fn options_out_of_range_are_check_errors() {
    let frame = frame();
    let level = ChartError::Stat(StatError::InvalidParameter("level"));
    for bad in [150.0, 0.0, 100.0, -5.0, f64::NAN, f64::INFINITY] {
        assert_eq!(spec::reg(&frame).x("x").y("y").level(bad).check(), Err(level.clone()), "level {bad}");
        assert_eq!(scene(spec::reg(&frame).x("x").y("y").level(bad)).err(), Some(level.clone()), "level {bad}");
        assert_eq!(spec::scatter(&frame).x("x").y("y").level(bad).check(), Ok(()), "a scatter has no band");
    }
    let adjust = ChartError::Stat(StatError::InvalidParameter("bw_adjust"));
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(spec::kde(&frame).x("y").bw_adjust(bad).check(), Err(adjust.clone()), "bw_adjust {bad}");
        assert_eq!(spec::violin(&frame).x("cat").y("y").bw_adjust(bad).check(), Err(adjust.clone()));
        assert_eq!(spec::boxplot(&frame).x("cat").y("y").bw_adjust(bad).check(), Ok(()), "a box has no density");
    }
    assert_eq!(spec::reg(&frame).x("x").y("y").level(99.9).check(), Ok(()));
}

/// Error bars belong to their bar's series, so hiding a series hides them.
#[test]
fn error_bars_belong_to_their_series() {
    let frame = frame();
    let found = scene(spec::bar(&frame).x("cat").y("y").hue("group")).unwrap_or_else(|error| panic!("{error}"));
    let bars: Vec<_> = found.marks.iter().filter(|mark| matches!(mark, Mark::Bar { .. })).collect();
    let errors: Vec<_> = found
        .marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::ErrorBar { tag, x, .. } => Some((*tag, *x)),
            _ => None,
        })
        .collect();
    assert!(!errors.is_empty());
    for (tag, x) in errors {
        let slot = |bar: &&&Mark| matches!(bar, Mark::Bar { span: crate::scene::Span::Slot { centre, .. }, .. } if *centre == x);
        let bar = bars.iter().find(slot);
        assert_eq!(bar.and_then(|bar| bar.tag()), Some(tag), "the error bar's series is its bar's");
    }
}
