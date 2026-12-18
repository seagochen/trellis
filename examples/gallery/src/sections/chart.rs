//! Charts: every kind of trellis::chart over synthetic data, made the same on every run by a
//! fixed-seed generator (C1's SplitMix64), with hue, size and style mappings, a heatmap on its
//! sequential and its diverging scale, and a hue of eleven levels folded into "Other"; and a
//! live line: rows made up twenty times a second into a rolling frame, the chart following
//! the newest seconds (frozen at a fixed row in a PNG); and numeric images: every colour map, a
//! synthetic depth map shaded through one over a range set with the range picker, a heatmap in
//! viridis.

mod numeric;

use egui::Ui;
use trellis::chart::stats::SplitMix64;
use trellis::chart::stats::estimate::ErrorBar;
use trellis::chart::{self, Categorical, Column, Frame, Value};

use super::{caption, group};

/// The seed every frame of synthetic data is drawn from.
const SEED: u64 = 7;
/// The note every chart carries: its data is made up.
const SYNTHETIC: &str = "Synthetic data: drawn by a fixed-seed generator (SplitMix64, seed 7), not measurements.";

/// The live example's step between rows, in seconds.
const TICK: f64 = 0.05;
/// How many ticks the live frame keeps (two rows a tick, one a sensor).
const KEPT_TICKS: u64 = 240;
/// The span of time the live chart follows, in seconds.
const FOLLOWED: f64 = 10.0;
/// The ticks made before the page is first shown, and the frame a PNG freezes at.
const SHOT_TICKS: u64 = 400;

/// The page's data, made once; the live frame grows while the page is shown.
pub struct State {
    samples: Frame,
    days: Frame,
    grid: Frame,
    many: Frame,
    numeric: numeric::Numeric,
    live: Frame,
    /// The ticks made so far: the live frame's revision.
    ticks: u64,
    /// When the page was first shown (egui's time), the live rows counted from then.
    started: Option<f64>,
    /// Whether the page is drawn for a PNG: the live frame stays at [`SHOT_TICKS`].
    shot: bool,
}

impl Default for State {
    fn default() -> Self {
        let mut random = Random(SplitMix64::new(SEED));
        let mut state = Self {
            samples: samples(&mut random),
            days: days(&mut random),
            grid: grid(&mut random),
            many: many(&mut random),
            numeric: numeric::Numeric::new(&mut random),
            live: live_frame(),
            ticks: 0,
            started: None,
            shot: false,
        };
        state.tick_to(SHOT_TICKS);
        state
    }
}

impl State {
    /// The page as a PNG shows it: the live frame frozen at [`SHOT_TICKS`].
    pub fn for_shot() -> Self {
        Self { shot: true, ..Self::default() }
    }

    /// Make the live rows up to tick `target` (at most the frame's worth at once).
    fn tick_to(&mut self, target: u64) {
        self.ticks = self.ticks.max(target.saturating_sub(KEPT_TICKS));
        let rows: Vec<[Value<'static>; 3]> = (self.ticks..target).flat_map(reading).collect();
        let _ = self.live.extend_rows(rows);
        self.ticks = self.ticks.max(target);
    }

    /// Bring the live frame up to now, and ask for the next tick, unless drawn for a PNG.
    fn advance(&mut self, ui: &Ui) {
        if self.shot {
            return;
        }
        let now = ui.input(|input| input.time);
        let started = *self.started.get_or_insert(now);
        self.tick_to(SHOT_TICKS + ((now - started) / TICK) as u64);
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(TICK));
    }
}

/// The live example's frame: time, reading and sensor, keeping [`KEPT_TICKS`] ticks.
fn live_frame() -> Frame {
    Frame::from_columns([
        ("time (s)", Column::numeric(Vec::new())),
        ("sensor", Column::categorical(Vec::<&str>::new())),
        ("reading", Column::numeric(Vec::new())),
    ])
    .map(|f| f.with_max_rows(2 * KEPT_TICKS as usize))
    .unwrap_or_default()
}

/// Tick `tick`'s two rows: each sensor's wave plus noise drawn from the tick's own seed, so
/// any tick reads the same whenever it is made.
fn reading(tick: u64) -> [[Value<'static>; 3]; 2] {
    let mut random = Random(SplitMix64::new(SEED ^ tick.wrapping_mul(0x9e37_79b9)));
    let t = tick as f64 * TICK;
    let a = 20.0 + 4.0 * (t * 0.9).sin() + random.normal(0.0, 0.6);
    let b = 14.0 + 3.0 * (t * 0.5 + 1.0).sin() + random.normal(0.0, 0.6);
    [[t.into(), "Sensor A".into(), a.into()], [t.into(), "Sensor B".into(), b.into()]]
}

/// Uniform and normal numbers from SplitMix64.
struct Random(SplitMix64);

impl Random {
    /// A uniform number in [0, 1).
    fn uniform(&mut self) -> f64 {
        (self.0.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A normal number of `mean` and `sd` (Box–Muller).
    fn normal(&mut self, mean: f64, sd: f64) -> f64 {
        let u = self.uniform().max(f64::MIN_POSITIVE);
        let v = self.uniform();
        mean + sd * (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }

    /// One of `count` indices, uniformly.
    fn pick(&mut self, count: usize) -> usize {
        self.0.below(count)
    }
}

/// Samples from three sites: two correlated measurements, a weight and a shift.
fn samples(random: &mut Random) -> Frame {
    const SITES: [(&str, f64, f64); 3] = [("North", 39.0, 18.3), ("Harbour", 48.5, 15.0), ("Ridge", 46.0, 17.5)];
    let (mut site, mut length, mut depth, mut weight, mut shift) = (vec![], vec![], vec![], vec![], vec![]);
    for _ in 0..180 {
        let (name, mean_length, mean_depth) = SITES[random.pick(SITES.len())];
        let along = random.normal(0.0, 1.0);
        site.push(name);
        length.push(mean_length + 2.8 * along);
        depth.push(mean_depth + 0.9 * along + random.normal(0.0, 0.6));
        weight.push(3800.0 + 420.0 * along + random.normal(0.0, 250.0));
        shift.push(if random.uniform() < 0.5 { "Early" } else { "Late" });
    }
    let order = Categorical::with_order(&site, ["North", "Harbour", "Ridge"]).unwrap_or_default();
    Frame::from_columns([
        ("site", Column::Categorical(order)),
        ("length (mm)", Column::numeric(length)),
        ("depth (mm)", Column::numeric(depth)),
        ("weight (g)", Column::numeric(weight)),
        ("shift", Column::categorical(shift)),
    ])
    .unwrap_or_default()
}

/// Thirty days of readings from two sensors, five a day each.
fn days(random: &mut Random) -> Frame {
    let (mut day, mut reading, mut sensor) = (vec![], vec![], vec![]);
    for d in 1..=30 {
        for (name, base, slope) in [("Sensor A", 12.0, 0.35), ("Sensor B", 18.0, -0.12)] {
            for _ in 0..5 {
                day.push(f64::from(d));
                reading.push(base + slope * f64::from(d) + 1.5 * (f64::from(d) / 4.0).sin() + random.normal(0.0, 1.2));
                sensor.push(name);
            }
        }
    }
    Frame::from_columns([
        ("day", Column::numeric(day)),
        ("reading", Column::numeric(reading)),
        ("sensor", Column::categorical(sensor)),
    ])
    .unwrap_or_default()
}

/// A week by four sites of changes against a target, several a cell.
fn grid(random: &mut Random) -> Frame {
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    const SITES: [&str; 4] = ["North", "Harbour", "Ridge", "Delta"];
    let (mut day, mut site, mut load, mut change) = (vec![], vec![], vec![], vec![]);
    for (d, name) in DAYS.iter().enumerate() {
        for (s, place) in SITES.iter().enumerate() {
            for _ in 0..3 {
                day.push(*name);
                site.push(*place);
                load.push(40.0 + 6.0 * d as f64 + 9.0 * s as f64 + random.normal(0.0, 4.0));
                change.push((d as f64 - 3.0) * (s as f64 - 1.5) * 1.6 + random.normal(0.0, 1.5));
            }
        }
    }
    Frame::from_columns([
        ("day", Column::categorical(day)),
        ("site", Column::categorical(site)),
        ("load", Column::numeric(load)),
        ("change vs target", Column::numeric(change)),
    ])
    .unwrap_or_default()
}

/// Eleven product lines over four quarters: more hue levels than hues.
fn many(random: &mut Random) -> Frame {
    let (mut quarter, mut line, mut sales) = (vec![], vec![], vec![]);
    for q in ["Q1", "Q2", "Q3", "Q4"] {
        for l in 0..11 {
            quarter.push(q);
            line.push(format!("Line {}", l + 1));
            sales.push(20.0 + 3.0 * (11 - l) as f64 + random.normal(0.0, 3.0));
        }
    }
    Frame::from_columns([
        ("quarter", Column::categorical(quarter)),
        ("product line", Column::categorical(line)),
        ("sales", Column::numeric(sales)),
    ])
    .unwrap_or_default()
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    caption(ui, SYNTHETIC);
    caption(
        ui,
        "Hover a mark for its values, scroll to zoom, drag to pan, double-click to reset; click a legend entry to hide its series; the table button shows what a chart draws.",
    );
    ui.add_space(trellis::egui::look::SPACE_S);
    let s = &state.samples;
    group(ui, "Relations", |ui| {
        pair(
            ui,
            |ui| {
                chart::scatter(s)
                    .x("length (mm)")
                    .y("depth (mm)")
                    .hue("site")
                    .style("shift")
                    .title("Scatter: hue and style")
                    .show(ui, "scatter");
            },
            |ui| {
                chart::scatter(s)
                    .x("length (mm)")
                    .y("depth (mm)")
                    .size("weight (g)")
                    .title("Scatter: size")
                    .show(ui, "scatter-size");
            },
        );
        pair(
            ui,
            |ui| {
                chart::line(&state.days)
                    .x("day")
                    .y("reading")
                    .hue("sensor")
                    .title("Line: mean of five readings a day, 95% interval")
                    .show(ui, "line");
            },
            |ui| {
                chart::reg(s)
                    .x("length (mm)")
                    .y("weight (g)")
                    .hue("site")
                    .title("Regression: least squares, 95% band")
                    .show(ui, "reg");
            },
        );
    });
    group(ui, "Distributions", |ui| {
        pair(
            ui,
            |ui| {
                chart::hist(s).x("weight (g)").title("Histogram").show(ui, "hist");
            },
            |ui| {
                chart::hist(s)
                    .x("length (mm)")
                    .hue("site")
                    .title("Histogram: hue as outlined steps")
                    .show(ui, "hist-hue");
            },
        );
        pair(
            ui,
            |ui| {
                chart::kde(s).x("length (mm)").hue("site").title("Density").show(ui, "kde");
            },
            |ui| {
                chart::ecdf(s).x("depth (mm)").hue("site").title("Cumulative distribution").show(ui, "ecdf");
            },
        );
    });
    group(ui, "Categories", |ui| {
        pair(
            ui,
            |ui| {
                chart::bar(s)
                    .x("site")
                    .y("weight (g)")
                    .errorbar(ErrorBar::CI95)
                    .title("Bar: mean, 95% interval")
                    .show(ui, "bar");
            },
            |ui| {
                chart::count(s).x("site").hue("shift").title("Count").show(ui, "count");
            },
        );
        pair(
            ui,
            |ui| {
                chart::boxplot(s).x("site").y("depth (mm)").hue("shift").title("Box").show(ui, "box");
            },
            |ui| {
                chart::violin(s).x("site").y("length (mm)").title("Violin").show(ui, "violin");
            },
        );
    });
    group(ui, "Grids and many series", |ui| {
        pair(
            ui,
            |ui| {
                chart::heatmap(&state.grid)
                    .x("day")
                    .y("site")
                    .value("load")
                    .annotate(true)
                    .title("Heatmap: sequential, values written")
                    .show(ui, "heatmap");
            },
            |ui| {
                chart::heatmap(&state.grid)
                    .x("day")
                    .y("site")
                    .value("change vs target")
                    .centre(0.0)
                    .title("Heatmap: diverging around 0")
                    .show(ui, "heatmap-diverging");
            },
        );
        pair(
            ui,
            |ui| {
                chart::bar(&state.many)
                    .x("quarter")
                    .y("sales")
                    .hue("product line")
                    .errorbar(ErrorBar::None)
                    .title("Eleven product lines: the eighth onward fold into Other")
                    .show(ui, "many");
            },
            |ui| {
                chart::scatter(s)
                    .x("length (mm)")
                    .y("no such column")
                    .title("A mistake shown in place")
                    .show(ui, "broken");
            },
        );
    });
    group(ui, "Live data", |ui| live(ui, state));
    group(ui, "Numeric images", |ui| numeric::show(ui, &mut state.numeric, &state.grid));
}

/// The live example: a rolling frame fed twenty rows a second, the chart following the newest
/// ten seconds by the frame's revision.
fn live(ui: &mut Ui, state: &mut State) {
    state.advance(ui);
    caption(
        ui,
        &format!(
            "Synthetic data: two waves with noise from a fixed-seed generator (SplitMix64), not measurements. Rows \
             come every {TICK} s into a frame that keeps the newest {} (push_row, set_max_rows); the chart passes a \
             revision and follows the newest {FOLLOWED} s. Scroll or drag to stop following; Back to live or a \
             double-click follows again.",
            2 * KEPT_TICKS
        ),
    );
    chart::line(&state.live)
        .x("time (s)")
        .y("reading")
        .hue("sensor")
        .errorbar(ErrorBar::None)
        .revision(state.ticks)
        .follow_x(FOLLOWED)
        .title("Live: following the newest 10 s")
        .show(ui, "live");
}

/// Two charts side by side.
fn pair(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    ui.columns(2, |columns| {
        if let [a, b] = columns {
            left(a);
            right(b);
        }
    });
    ui.add_space(trellis::egui::look::SPACE_L);
}
