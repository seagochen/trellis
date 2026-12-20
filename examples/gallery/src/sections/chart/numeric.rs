//! The chart page's numeric images: every colour map as a strip, a synthetic depth map shaded
//! through a chosen map over a range set with the range picker, and a heatmap in viridis.

use egui::{TextureOptions, Ui, Vec2};
use trellis::chart::{self, RangePicker};
use trellis::colormap::{Colormap, Range, Shading, ValueHistogram};
use trellis::egui::controls;
use trellis::egui::look::chart::CHART_COLOUR_BAR;
use trellis::egui::look::data_colour;
use trellis::egui::look::{Palette, SPACE_L, SPACE_S, SPACE_XS};
use trellis::egui::texture::{Texture, rgba_image};

use super::{Random, SYNTHETIC, caption};

/// The depth map's size in samples.
const WIDTH: usize = 160;
const HEIGHT: usize = 96;
/// The width of a colour map's name before its strip.
const NAME_WIDTH: f32 = 64.0;
/// The most height the depth map's picture takes.
const IMAGE_HEIGHT: f32 = 280.0;
/// The heatmap's plot height, short enough to sit under the picker.
const HEATMAP_HEIGHT: f32 = 180.0;

/// The depth map, its histogram, the range and map it is shown with, and its picture.
pub struct Numeric {
    values: Vec<f64>,
    histogram: ValueHistogram,
    range: (f64, f64),
    reset: (f64, f64),
    colormap: Colormap,
    reverse: bool,
    texture: Texture,
    /// What the picture was last shaded with.
    shaded: Option<(Shading, (f64, f64))>,
}

impl Numeric {
    /// The depth map drawn from `random`, shown in turbo over its 2nd to 98th percentile.
    pub(super) fn new(random: &mut Random) -> Self {
        let values = depth(random);
        let reset = Range::default_percentile().resolve(&values);
        Self {
            histogram: ValueHistogram::new(&values),
            values,
            range: reset,
            reset,
            colormap: Colormap::Turbo,
            reverse: false,
            texture: Texture::new("gallery-depth", TextureOptions::NEAREST),
            shaded: None,
        }
    }

    /// How the picture and the picker's bar are shaded: the map chosen, reversed or not.
    fn shading(&self) -> Shading {
        Shading::new(self.colormap).reversed(self.reverse)
    }

    /// The picture, shaded again when the map or the range changed.
    fn picture(&mut self, ui: &Ui) -> Option<egui::TextureId> {
        let shading = self.shading();
        if self.shaded != Some((shading, self.range)) {
            let mut rgba = Vec::with_capacity(self.values.len() * 4);
            shading.shade_into(&self.values, self.range, &mut rgba);
            if let Ok(image) = rgba_image([WIDTH, HEIGHT], &rgba)
                && self.texture.set(ui.ctx(), image).is_ok()
            {
                self.shaded = Some((shading, self.range));
            }
        }
        self.texture.id()
    }
}

/// A synthetic depth map in metres: a tilted floor with two mounds and a pit, sensor noise, a
/// round hole of no readings (`NaN`), a few saturated ones (`+∞`) and a few stray far ones.
fn depth(random: &mut Random) -> Vec<f64> {
    let mut values = Vec::with_capacity(WIDTH * HEIGHT);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (u, v) = (x as f64 / WIDTH as f64, y as f64 / HEIGHT as f64);
            let mound = |cx: f64, cy: f64, r: f64| (-((u - cx).powi(2) + (v - cy).powi(2)) / (r * r)).exp();
            let floor = 2.0 + 1.2 * v + 0.3 * u;
            let value =
                floor - 0.9 * mound(0.3, 0.4, 0.15) - 0.6 * mound(0.7, 0.65, 0.1) + 0.5 * mound(0.75, 0.25, 0.08);
            let hole = (u - 0.52).powi(2) + (v - 0.5).powi(2) < 0.004;
            let draw = random.uniform();
            values.push(if hole {
                f64::NAN
            } else if draw < 0.002 {
                f64::INFINITY
            } else if draw < 0.006 {
                5.5 + 0.5 * random.uniform()
            } else {
                value + random.normal(0.0, 0.02)
            });
        }
    }
    values
}

/// The numeric images group: the maps, the depth map and its picker, a heatmap of `grid` in
/// viridis under the picker.
pub fn show(ui: &mut Ui, numeric: &mut Numeric, grid: &chart::Frame) {
    caption(
        ui,
        "Colour maps, low to high. Grayscale, viridis and inferno grow steadily lighter and suit ordered data; turbo \
         and jet are rainbows, for numeric images where telling levels apart matters, never a chart's default; \
         ironbow and hot follow thermal cameras.",
    );
    ui.add_space(SPACE_XS);
    ui.columns(2, |columns| {
        for (index, map) in Colormap::ALL.into_iter().enumerate() {
            if let Some(column) = columns.get_mut(index % 2) {
                strip(column, map);
            }
        }
    });
    ui.add_space(SPACE_S);
    caption(
        ui,
        &format!(
            "{SYNTHETIC} The depth map below is a made-up surface with noise, a hole of no readings (NaN, shown \
             magenta), saturated readings (+inf, the map's high end) and stray far readings that the default 2-98 \
             percentile range leaves out."
        ),
    );
    // The picker (right) first, so the picture (left) shows the range it set this frame.
    ui.columns(2, |columns| {
        if let [left, right] = columns {
            picker(right, numeric);
            right.add_space(SPACE_S);
            heatmap(right, grid);
            if let Some(id) = numeric.picture(left) {
                let height = (left.available_width() * HEIGHT as f32 / WIDTH as f32).min(IMAGE_HEIGHT);
                let size = Vec2::new(height * WIDTH as f32 / HEIGHT as f32, height);
                left.add(egui::Image::new((id, size)));
            }
        }
    });
    ui.add_space(SPACE_L);
}

/// The colour map, the direction and the range picker of the depth map.
fn picker(ui: &mut Ui, numeric: &mut Numeric) {
    ui.horizontal_wrapped(|ui| {
        let choices = Colormap::ALL.map(|map| (map, map.name()));
        controls::combo_box(ui, "gallery-colormap", numeric.colormap.name()).choose(ui, &mut numeric.colormap, choices);
        controls::toggle(ui, &mut numeric.reverse, "Reversed");
    });
    ui.add_space(SPACE_S);
    RangePicker::new(&numeric.histogram)
        .colormap(numeric.shading())
        .reset_to(numeric.reset)
        .label("Depth range")
        .show(ui, "gallery-depth-range", &mut numeric.range);
    ui.add_space(SPACE_XS);
    caption(
        ui,
        "Drag an edge or the band; double-click or Home resets to 2-98%; focused, the arrows move it (Shift: \
         its width).",
    );
}

/// A colour map's name and its strip, low to high.
fn strip(ui: &mut Ui, map: Colormap) {
    ui.horizontal(|ui| {
        let palette = Palette::of(ui);
        ui.add_sized(
            [NAME_WIDTH, CHART_COLOUR_BAR],
            egui::Label::new(egui::RichText::new(map.name()).small().color(palette.text)),
        );
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), CHART_COLOUR_BAR), egui::Sense::hover());
        let colours = map.colour_bar(rect.width().max(1.0) as usize, false);
        let step = rect.width() / colours.len().max(1) as f32;
        let painter = ui.painter_at(rect);
        for (index, [r, g, b]) in colours.into_iter().enumerate() {
            let x = rect.left() + step * index as f32;
            let band = egui::Rect::from_x_y_ranges(x..=x + step + 0.5, rect.y_range());
            painter.rect_filled(band, 0, data_colour([r, g, b, 255]));
        }
    });
}

/// The heatmap of the page's grid in viridis.
fn heatmap(ui: &mut Ui, grid: &chart::Frame) {
    chart::heatmap(grid)
        .x("day")
        .y("site")
        .value("load")
        .colormap(Colormap::Viridis)
        .title("Heatmap: viridis colour map")
        .height(HEATMAP_HEIGHT)
        .show(ui, "heatmap-viridis");
}
