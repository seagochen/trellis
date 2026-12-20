//! What a chart keeps between frames in egui's memory, by its id: the zoomed window on its
//! numeric axes, the series hidden from its legend, whether it shows its table; and the
//! mapping between the data's units and the screen's for one frame.

use egui::{Pos2, Rect};
use trellis_egui::data::TableState;

use crate::scene::{Axis, Scene};
use crate::stats::{part_of, saturate, value_at};
use crate::ticks::{Ticks, ends, nice_ticks, ticks_within};
use trellis_colormap::share_of;

/// A range of an axis in the data's units, low to high.
pub(crate) type Range = (f64, f64);

/// What a chart keeps between frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ChartState {
    /// The window on the numeric axes once zoomed or panned (x, y); `None`: the data's, or the
    /// newest span's when following (a window stops following until reset).
    pub window: Option<(Range, Range)>,
    /// The hidden series, by legend entry ("hue" or "style" entries, by name).
    pub hidden: Vec<(Semantic, String)>,
    /// Whether the table view is shown.
    pub table: bool,
}

/// Which legend an entry is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Semantic {
    Hue,
    Style,
}

impl ChartState {
    /// The state kept for `id`.
    pub fn load(ctx: &egui::Context, id: egui::Id) -> ChartState {
        ctx.data(|data| data.get_temp(id)).unwrap_or_default()
    }

    /// Keep this state for `id`.
    pub fn store(self, ctx: &egui::Context, id: egui::Id) {
        ctx.data_mut(|data| data.insert_temp(id, self));
    }

    /// Whether the entry `label` of `semantic` is hidden.
    pub fn is_hidden(&self, semantic: Semantic, label: &str) -> bool {
        self.hidden.iter().any(|(of, name)| *of == semantic && name == label)
    }

    /// Show the entry if hidden, hide it if shown.
    pub fn toggle(&mut self, semantic: Semantic, label: &str) {
        if self.is_hidden(semantic, label) {
            self.hidden.retain(|(of, name)| !(*of == semantic && name == label));
        } else {
            self.hidden.push((semantic, label.to_owned()));
        }
    }
}

/// Which series of a scene are shown: by hue entry and by style entry.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    pub hues: Vec<bool>,
    pub styles: Vec<bool>,
}

impl Shown {
    /// The entries of `scene` that `state` does not hide.
    pub fn of(scene: &Scene, state: &ChartState) -> Shown {
        Shown {
            hues: scene.hues.iter().map(|entry| !state.is_hidden(Semantic::Hue, &entry.label)).collect(),
            styles: scene.styles.iter().map(|entry| !state.is_hidden(Semantic::Style, &entry.label)).collect(),
        }
    }

    /// Whether what belongs to `tag` is shown (`None`: every series', always).
    pub fn tag(&self, tag: Option<crate::scene::Tag>) -> bool {
        let Some(tag) = tag else {
            return true;
        };
        let style = tag.style.is_none_or(|style| self.styles.get(style).copied().unwrap_or(true));
        self.hues.get(tag.hue).copied().unwrap_or(true) && style
    }
}

/// A chart's table view's state, kept apart from [`ChartState`] (it is not compared).
#[derive(Clone, Default)]
pub(crate) struct TableKept(pub TableState);

/// One axis's mapping: the data's `low` to `high` onto the screen's `from` to `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scale {
    pub low: f64,
    pub high: f64,
    pub from: f32,
    pub to: f32,
}

/// How far past its ends, in its own lengths, a scale places a value: a value further off
/// the plot is held there, so no screen position overflows `f32` and a line to it still
/// leaves the plot towards it.
const PLACE_REACH: f64 = 1_000.0;

impl Scale {
    /// Where `value` is on the screen ([`share_of`]), held within [`PLACE_REACH`] of the
    /// plot; `NaN` stays `NaN`.
    pub fn place(&self, value: f64) -> f32 {
        let share = if self.high != self.low { share_of(value, (self.low, self.high)) } else { 0.5 };
        self.from + (self.to - self.from) * share.clamp(-PLACE_REACH, 1.0 + PLACE_REACH) as f32
    }

    /// The value at screen position `at` ([`value_at`]).
    pub fn value(&self, at: f32) -> f64 {
        let span = f64::from(self.to - self.from);
        let share = if span != 0.0 { f64::from(at - self.from) / span } else { 0.5 };
        value_at((self.low, self.high), share)
    }

    /// How many screen points one unit of the data takes (its magnitude), held within `f32`
    /// (a span narrower than a screen point's share of `f32` takes `f32::MAX`).
    pub fn points_per_unit(&self) -> f32 {
        let span = self.high - self.low;
        let per = if span != 0.0 { (f64::from(self.to - self.from) / span).abs() } else { 0.0 };
        per.min(f64::from(f32::MAX)) as f32
    }
}

/// One frame's mapping of both axes onto the plot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Transform {
    pub x: Scale,
    pub y: Scale,
    pub plot: Rect,
}

impl Transform {
    /// Where the data point `at` is on the screen.
    pub fn pos(&self, at: [f64; 2]) -> Pos2 {
        Pos2::new(self.x.place(at[0]), self.y.place(at[1]))
    }

    /// The data point at screen position `pos`.
    pub fn at(&self, pos: Pos2) -> [f64; 2] {
        [self.x.value(pos.x), self.y.value(pos.y)]
    }
}

/// An axis's window and its ticks: the data's range widened to nice ticks, or the zoomed
/// window with the ticks inside it; a categorical axis spans its bands.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AxisView {
    pub range: Range,
    pub ticks: Option<Ticks>,
}

impl AxisView {
    /// The view of `axis` with about `target` ticks, through `window` when zoomed (kept to
    /// finite, ordered ends, however far it was zoomed out or panned: [`ends`]).
    pub fn of(axis: &Axis, window: Option<Range>, target: usize) -> AxisView {
        match axis {
            Axis::Categorical(levels) => AxisView { range: (-0.5, levels.len() as f64 - 0.5), ticks: None },
            Axis::Continuous { low, high } => match window.map(|(low, high)| ends(low, high)) {
                Some((low, high)) => AxisView { range: (low, high), ticks: Some(ticks_within(low, high, target)) },
                None => {
                    let ticks = nice_ticks(*low, *high, target);
                    AxisView { range: (ticks.low(), ticks.high()), ticks: Some(ticks) }
                }
            },
        }
    }
}

/// The window after zooming `range` by `factor` (above one: closer) about `centre`.
pub(crate) fn zoomed(range: Range, centre: f64, factor: f64) -> Range {
    let factor = if factor.is_finite() && factor > 0.0 { factor } else { 1.0 };
    (centre - (centre - range.0) / factor, centre + (range.1 - centre) / factor)
}

/// The window after moving `range` by `points` screen points on `scale`: the shift is the
/// points' share of the screen span ([`part_of`] the scale's range, in `f64`), so a window
/// however narrow or wide moves with the pointer, and stays finite.
pub(crate) fn panned(range: Range, scale: &Scale, points: f32) -> Range {
    let span = f64::from(scale.to) - f64::from(scale.from);
    let share = -f64::from(points) / span;
    if !share.is_finite() {
        return range;
    }
    let shift = part_of((scale.low, scale.high), share);
    (saturate(range.0 + shift), saturate(range.1 + shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale() -> Scale {
        Scale { low: 0.0, high: 10.0, from: 100.0, to: 0.0 }
    }

    /// Screen and data positions map back and forth, a reversed axis included.
    #[test]
    fn scales_map_both_ways() {
        let scale = scale();
        assert_eq!(scale.place(0.0), 100.0);
        assert_eq!(scale.place(10.0), 0.0);
        assert!((scale.value(25.0) - 7.5).abs() < 1e-9);
        assert_eq!(scale.points_per_unit(), 10.0);
    }

    /// Zooming keeps the centre where it is; panning moves the window against the drag.
    #[test]
    fn zoom_keeps_the_centre_and_pan_follows_the_drag() {
        assert_eq!(zoomed((0.0, 10.0), 5.0, 2.0), (2.5, 7.5));
        assert_eq!(zoomed((0.0, 10.0), 0.0, 2.0), (0.0, 5.0));
        let along = Scale { low: 0.0, high: 10.0, from: 0.0, to: 100.0 };
        assert_eq!(panned((0.0, 10.0), &along, 10.0), (-1.0, 9.0));
        // Up the screen is up the axis on y: dragging up shows lower values.
        assert_eq!(panned((0.0, 10.0), &scale(), -10.0), (-1.0, 9.0));
    }

    /// A pan moves a window of any width by the points' share of the plot: a span too narrow
    /// or too wide for `f32` points per unit (a subnormal one too, while a tenth of it is
    /// still a step between numbers) moves, and one as wide as the finite numbers stays
    /// finite.
    #[test]
    fn pans_move_windows_of_any_width() {
        for span in [1e-40, 1e-310, 1e300, f64::MAX] {
            let along = Scale { low: 0.0, high: span, from: 0.0, to: 400.0 };
            let (low, high) = panned((0.0, span), &along, -40.0);
            assert!(low > 0.0 && high > span || span == f64::MAX, "span {span:e}: {low:e}..{high:e}");
            assert!(low.is_finite() && high.is_finite(), "span {span:e}");
        }
        let whole = Scale { low: -f64::MAX, high: f64::MAX, from: 0.0, to: 400.0 };
        let (low, high) = panned((-f64::MAX, f64::MAX), &whole, -40.0);
        assert!(low.is_finite() && high == f64::MAX && low > -f64::MAX, "{low:e}..{high:e}");
        let flat = Scale { low: 0.0, high: 1.0, from: 5.0, to: 5.0 };
        assert_eq!(panned((0.0, 1.0), &flat, 3.0), (0.0, 1.0), "no screen span, no pan");
        let narrow = Scale { low: 0.0, high: 1e-40, from: 0.0, to: 400.0 };
        assert_eq!(narrow.points_per_unit(), f32::MAX);
    }

    /// The data's view spans nice ticks; a zoomed window keeps only the ticks inside it.
    #[test]
    fn axis_views_take_nice_ticks() {
        let axis = Axis::Continuous { low: 0.3, high: 9.6 };
        let view = AxisView::of(&axis, None, 5);
        assert_eq!(view.range, (0.0, 10.0));
        let zoomed = AxisView::of(&axis, Some((1.1, 3.9)), 5);
        assert_eq!(zoomed.range, (1.1, 3.9));
        assert!(zoomed.ticks.is_some_and(|ticks| ticks.values.iter().all(|v| (1.1..=3.9).contains(v))));
        let bands = AxisView::of(&Axis::Categorical(vec!["a".into(), "b".into()]), None, 5);
        assert_eq!(bands.range, (-0.5, 1.5));
    }
}
