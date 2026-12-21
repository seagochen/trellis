//! A chart's legend, above the plot when there are two or more series (or a style or size
//! mapping): each entry its key, mirroring the mark (a swatch, a short stroke, a marker; under
//! high contrast with the marker or dash the series' marks carry), and its name in the text
//! colour. A hue or style entry is a check box: clicking it, or Space
//! with it focused, hides or shows its series; a hidden entry's key is hollow and its name
//! quieter, so its state does not rest on colour.

use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2, WidgetInfo, WidgetType};
use trellis_egui::look::chart::{CHART_GAP, CHART_KEY, CHART_LEGEND_VEIL, CHART_LINE_WIDTH, CHART_MARKER};
use trellis_egui::look::{DisabledStyle, MarkerShape, Palette, SPACE_L, SPACE_XS};

use crate::paint::{Inks, line, marker, marker_shapes, rect_edge};
use crate::scene::{Key, Scene, Tag};
use crate::view::{ChartState, Semantic};

/// Whether `scene` has a legend to show.
pub(crate) fn wanted(scene: &Scene) -> bool {
    scene.has_hue_legend() || !scene.styles.is_empty() || scene.sizes.is_some()
}

/// Draw `scene`'s legend, toggling the entries clicked in `state`.
pub(crate) fn show(ui: &mut Ui, id: egui::Id, scene: &Scene, ink: &Inks, state: &mut ChartState) {
    let palette = Palette::of(ui);
    let groups = usize::from(scene.has_hue_legend())
        + usize::from(!scene.styles.is_empty())
        + usize::from(scene.sizes.is_some());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_XS;
        if scene.has_hue_legend() {
            heading(ui, groups, scene.hue_title(), &palette);
            for index in 0..scene.hues.len() {
                entry_ui(ui, id.with(("hue", index)), scene, ink, EntryKey::Hue(Tag::hue(index)), state);
            }
            ui.add_space(SPACE_L);
        }
        if !scene.styles.is_empty() {
            heading(ui, groups, scene.style_title(), &palette);
            for index in 0..scene.styles.len() {
                entry_ui(ui, id.with(("style", index)), scene, ink, EntryKey::Style(index), state);
            }
            ui.add_space(SPACE_L);
        }
        if let Some(sizes) = &scene.sizes {
            heading(ui, groups, Some(sizes.title.clone()), &palette);
            for (label, diameter) in &sizes.steps {
                size_entry(ui, label, *diameter, ink, &palette);
            }
        }
    });
}

/// A group's heading, when the legend has more than one group.
fn heading(ui: &mut Ui, groups: usize, title: Option<String>, palette: &Palette) {
    if let (true, Some(title)) = (groups > 1, title) {
        ui.label(egui::RichText::new(title).color(palette.text_muted));
    }
}

/// What an entry's key shows.
#[derive(Clone, Copy, Debug)]
enum EntryKey {
    Hue(Tag),
    Style(usize),
}

impl EntryKey {
    /// Which legend the entry is in, and its name there.
    fn entry(self, scene: &Scene) -> (Semantic, &str) {
        let (semantic, entry) = match self {
            EntryKey::Hue(tag) => (Semantic::Hue, scene.hues.get(tag.hue)),
            EntryKey::Style(index) => (Semantic::Style, scene.styles.get(index)),
        };
        (semantic, entry.map_or("", |entry| entry.label.as_str()))
    }
}

/// One entry: its key and name, a check box for its series.
fn entry_ui(ui: &mut Ui, id: egui::Id, scene: &Scene, ink: &Inks, key: EntryKey, state: &mut ChartState) {
    let (semantic, label) = key.entry(scene);
    let palette = Palette::of(ui);
    let hidden = state.is_hidden(semantic, label);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let (galley, ink_text) = match DisabledStyle::of(ui) {
        Some(style) => {
            let mut job = egui::text::LayoutJob::single_section(label.to_owned(), style.text_format(font));
            job.break_on_newline = false;
            (ui.painter().layout_job(job), style.text)
        }
        None => {
            let ink = if hidden { palette.text_muted } else { palette.text };
            (ui.painter().layout_no_wrap(label.to_owned(), font, ink), ink)
        }
    };
    let height = galley.size().y.max(CHART_KEY);
    let size = Vec2::new(CHART_KEY + SPACE_XS + galley.size().x + SPACE_XS, height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, !hidden, label));
    trellis_egui::look::focus_ring_for(ui, &response, rect.expand(CHART_GAP));
    if response.clicked() {
        state.toggle(semantic, label);
    }
    if response.hovered() {
        ui.painter().rect_filled(
            rect.expand(CHART_GAP),
            trellis_egui::look::RADIUS_SMALL,
            palette.veil(CHART_LEGEND_VEIL),
        );
    }
    let key_rect =
        Rect::from_min_size(Pos2::new(rect.left(), rect.center().y - CHART_KEY / 2.0), Vec2::splat(CHART_KEY));
    paint_key(ui.painter(), key_rect, scene, ink, key, hidden, &palette);
    let text_at = Pos2::new(key_rect.right() + SPACE_XS, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_at, galley, ink_text);
}

/// An entry's key in `rect`: hollow when hidden.
fn paint_key(
    painter: &egui::Painter,
    rect: Rect,
    scene: &Scene,
    ink: &Inks,
    key: EntryKey,
    hidden: bool,
    palette: &Palette,
) {
    let (colour, marker_shape, dash) = match key {
        EntryKey::Hue(tag) => (ink.hue(scene, tag), ink.marker(scene, tag), ink.dash(scene, tag)),
        EntryKey::Style(index) => {
            let style_index = scene.styles.get(index).map_or(index, crate::scene::Entry::style_index);
            (
                palette.text_muted,
                trellis_egui::look::ChartColours::marker(style_index),
                trellis_egui::look::ChartColours::dash(style_index),
            )
        }
    };
    let centre = rect.center();
    let swatch = Rect::from_center_size(centre, Vec2::splat(CHART_MARKER + CHART_GAP * 2.0));
    let cut = match key {
        EntryKey::Hue(tag) => ink.cut_marker(scene, tag),
        EntryKey::Style(_) => None,
    };
    match (scene.key, hidden) {
        (Key::Swatch, _) => swatch_key(painter, swatch, (colour, ink.colours.plot), cut, hidden),
        (Key::Outline, _) if ink.colours.redundant => outline_key(painter, swatch, colour, dash, hidden),
        (Key::Outline, _) => swatch_key(painter, swatch, (colour, ink.colours.plot), None, hidden),
        (Key::Stroke, _) => {
            let points = vec![Pos2::new(rect.left(), centre.y), Pos2::new(rect.right(), centre.y)];
            line(painter, points, if hidden { Color32::TRANSPARENT } else { colour }, dash);
            if hidden {
                painter.rect_stroke(swatch, 0, Stroke::new(CHART_LINE_WIDTH, colour), egui::StrokeKind::Inside);
            } else if !dash.is_empty() || marker_shape != MarkerShape::Circle {
                marker(painter, centre, CHART_MARKER, marker_shape, colour, ink.colours.plot);
            }
        }
        (Key::Marker, false) => {
            marker(painter, centre, CHART_MARKER, marker_shape, colour, ink.colours.plot);
        }
        (Key::Marker, true) => {
            painter.extend(marker_shapes(centre, CHART_MARKER / 2.0 + CHART_LINE_WIDTH, marker_shape, colour));
            painter.extend(marker_shapes(centre, CHART_MARKER / 2.0, marker_shape, ink.colours.plot));
        }
    }
}

/// A swatch key in `swatch`: filled in `colour`, or hollow when `hidden`; with the series'
/// `cut` marker as its bars carry it, cut out in the plot's `ground` (in `colour` when hollow).
fn swatch_key(
    painter: &egui::Painter,
    swatch: Rect,
    (colour, ground): (Color32, Color32),
    cut: Option<MarkerShape>,
    hidden: bool,
) {
    if hidden {
        painter.rect_stroke(swatch, 0, Stroke::new(CHART_LINE_WIDTH, colour), egui::StrokeKind::Inside);
    } else {
        painter.rect_filled(swatch, 0, colour);
    }
    if let Some(shape) = cut {
        painter.extend(marker_shapes(swatch.center(), CHART_MARKER / 2.0, shape, if hidden { colour } else { ground }));
    }
}

/// An outline key in `swatch` under high contrast: edged in the series' `dash` as its marks
/// are, a square of `colour` inside unless `hidden`.
fn outline_key(painter: &egui::Painter, swatch: Rect, colour: Color32, dash: &[f32], hidden: bool) {
    rect_edge(painter, swatch, colour, dash);
    if !hidden {
        painter.rect_filled(swatch.shrink(CHART_LINE_WIDTH + CHART_GAP), 0, colour);
    }
}

/// A size entry: a circle of its diameter and its value; not a check box.
fn size_entry(ui: &mut Ui, label: &str, diameter: f32, ink: &Inks, palette: &Palette) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, palette.text);
    let side = diameter.max(CHART_KEY);
    let size = Vec2::new(side + SPACE_XS + galley.size().x + SPACE_XS, side.max(galley.size().y));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let centre = Pos2::new(rect.left() + side / 2.0, rect.center().y);
    marker(ui.painter(), centre, diameter, MarkerShape::Circle, ink.colours.other, ink.colours.plot);
    ui.painter().galley(
        Pos2::new(rect.left() + side + SPACE_XS, rect.center().y - galley.size().y / 2.0),
        galley,
        palette.text,
    );
}
