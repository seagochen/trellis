//! A pixel brush, built the way a program that edits pixels (a mask, a paint layer) builds
//! its own: only `trellis::egui::canvas` and `trellis::egui::texture`, nothing from
//! trellis::annotate. It follows the four steps the two modules' documents describe:
//!
//! 1. the canvas places the content (its pixels) in the view, panned and zoomed;
//! 2. the canvas's response says what the primary button did, and the frame's `View` maps the
//!    pointer into content pixels; the brush's reach is in screen points, so it is divided by
//!    the zoom;
//! 3. the page holds the pixels and the undo steps, and notes the region each stamp changed;
//! 4. the texture takes the pixels whole the first time, then only the region changed, and the
//!    painter shows it over the content's rect.

use egui::{PointerButton, Pos2, Response, StrokeKind, TextureOptions, Ui, Vec2, pos2};
use trellis::egui::canvas::{Canvas, CanvasResponse, Pan, View};
use trellis::egui::controls::{self, ButtonVariant};
use trellis::egui::look::data_colour;
use trellis::egui::look::{NO_TINT, Palette};
use trellis::egui::texture::{PixelError, Texture, WHOLE, rgba_image};

use crate::sections::{boxed, caption, group};

/// The layer's size in pixels.
const WIDTH: usize = 160;
const HEIGHT: usize = 100;
/// The paper under the layer, RGBA: part of the content, so the program's data, the same in
/// every theme, opaque, and apart from every theme's canvas ground.
const PAPER: [u8; 4] = [244, 241, 234, 255];
/// The brush's radius in screen points: it reaches as far on the screen at every zoom.
const BRUSH_REACH: f32 = 6.0;
/// The undo steps kept.
const UNDO_STEPS: usize = 32;

/// Pixels `left..right` across and `top..bottom` down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
}

impl Region {
    /// The pixels whose centres lie within `radius` of `centre` could be in it: the circle's
    /// box, cut to the layer; `None` when that is off the layer.
    fn around(centre: Pos2, radius: f32) -> Option<Region> {
        let low = |at: f32| (at - radius).floor().max(0.0) as usize;
        let high = |at: f32, end: usize| ((at + radius).ceil().max(0.0) as usize).min(end);
        let region = Region {
            left: low(centre.x),
            top: low(centre.y),
            right: high(centre.x, WIDTH),
            bottom: high(centre.y, HEIGHT),
        };
        (region.left < region.right && region.top < region.bottom).then_some(region)
    }

    /// The least region holding both.
    fn union(self, other: Region) -> Region {
        Region {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    /// Its size, columns and rows.
    fn size(self) -> [usize; 2] {
        [self.right - self.left, self.bottom - self.top]
    }

    /// The byte range of `row` of it in an RGBA layer.
    fn row_bytes(self, row: usize) -> std::ops::Range<usize> {
        (row * WIDTH + self.left) * 4..(row * WIDTH + self.right) * 4
    }

    /// Its bytes in the RGBA layer `pixels`, row by row.
    fn bytes(self, pixels: &[u8]) -> Vec<u8> {
        (self.top..self.bottom).filter_map(|row| pixels.get(self.row_bytes(row))).flatten().copied().collect()
    }
}

/// One undo step: the region a stroke changed, and its RGBA bytes as they were.
struct Step {
    region: Region,
    before: Vec<u8>,
}

/// A stroke going on: the layer as it was when it began, what it changed, where it got to.
struct Stroke {
    before: Vec<u8>,
    changed: Option<Region>,
    last: Pos2,
}

/// The brush's canvas, its pixels and texture, the stroke going on and the undo steps.
pub struct Brush {
    canvas: Canvas,
    texture: Texture,
    /// RGBA row by row; clear where nothing was painted.
    pixels: Vec<u8>,
    /// Changed since the last upload, when only a region is to go.
    dirty: Option<Region>,
    stroke: Option<Stroke>,
    undo: Vec<Step>,
    /// Drawn for a PNG: a stroke already painted.
    shot: bool,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            canvas: Canvas::default(),
            texture: Texture::new("gallery-pixel-brush", TextureOptions::NEAREST),
            pixels: vec![0; WIDTH * HEIGHT * 4],
            dirty: None,
            stroke: None,
            undo: Vec::new(),
            shot: false,
        }
    }
}

impl Brush {
    /// The brush as a PNG shows it.
    pub fn for_shot() -> Self {
        Self { shot: true, ..Self::default() }
    }

    /// Set the pixels whose centres lie within `radius` of `centre` (content pixels) to
    /// `colour`; the region it covered.
    fn stamp(&mut self, centre: Pos2, radius: f32, colour: [u8; 4]) -> Option<Region> {
        let region = Region::around(centre, radius)?;
        for row in region.top..region.bottom {
            for column in region.left..region.right {
                let at = (row * WIDTH + column) * 4;
                if pos2(column as f32 + 0.5, row as f32 + 0.5).distance(centre) <= radius
                    && let Some(pixel) = self.pixels.get_mut(at..at + 4)
                {
                    pixel.copy_from_slice(&colour);
                }
            }
        }
        Some(region)
    }

    /// Stamp along `from`–`to` every half radius, and note what changed: for the upload and
    /// for the stroke's undo step.
    fn paint(&mut self, from: Pos2, to: Pos2, radius: f32, colour: [u8; 4]) {
        let steps = (from.distance(to) / (radius / 2.0)).ceil().max(1.0) as usize;
        for step in 0..=steps {
            let Some(region) = self.stamp(from.lerp(to, step as f32 / steps as f32), radius, colour) else { continue };
            self.dirty = Some(self.dirty.map_or(region, |dirty| dirty.union(region)));
            if let Some(stroke) = &mut self.stroke {
                stroke.changed = Some(stroke.changed.map_or(region, |changed| changed.union(region)));
            }
        }
    }

    /// What the primary button did over the canvas: a press begins a stroke, holding it
    /// paints from where it was to where it is, letting go keeps the stroke as one undo step.
    /// Space held pans instead (the canvas does that).
    fn read(&mut self, ui: &Ui, response: &Response, view: &View, colour: [u8; 4]) {
        let held = response.is_pointer_button_down_on()
            && ui.input(|input| input.pointer.button_down(PointerButton::Primary))
            && !Canvas::space_held(ui);
        match (held, response.interact_pointer_pos()) {
            (true, Some(at)) => {
                let at = view.to_content(at);
                let from = self.stroke.as_ref().map_or(at, |stroke| stroke.last);
                if self.stroke.is_none() {
                    self.stroke = Some(Stroke { before: self.pixels.clone(), changed: None, last: at });
                }
                self.paint(from, at, (BRUSH_REACH / view.zoom).max(0.5), colour);
                if let Some(stroke) = &mut self.stroke {
                    stroke.last = at;
                }
            }
            _ => self.end_stroke(),
        }
    }

    /// Keep the stroke going on, if it changed anything, as one undo step: the region it
    /// changed as it was before.
    fn end_stroke(&mut self) {
        let Some(Stroke { before, changed: Some(region), .. }) = self.stroke.take() else { return };
        let before = region.bytes(&before);
        if self.undo.len() == UNDO_STEPS {
            self.undo.remove(0);
        }
        self.undo.push(Step { region, before });
    }

    /// Put the last stroke's region back as it was.
    fn undo(&mut self) {
        let Some(Step { region, before }) = self.undo.pop() else { return };
        let width = region.size()[0] * 4;
        for (row, bytes) in (region.top..region.bottom).zip(before.chunks_exact(width)) {
            if let Some(line) = self.pixels.get_mut(region.row_bytes(row)) {
                line.copy_from_slice(bytes);
            }
        }
        self.dirty = Some(self.dirty.map_or(region, |dirty| dirty.union(region)));
    }

    /// Upload what changed: every pixel the first time, the region changed after.
    fn upload(&mut self, ui: &Ui) -> Result<(), PixelError> {
        if self.texture.id().is_none() {
            self.texture.set(ui.ctx(), rgba_image([WIDTH, HEIGHT], &self.pixels)?)?;
        } else if let Some(region) = self.dirty {
            self.texture
                .set_region([region.left, region.top], rgba_image(region.size(), &region.bytes(&self.pixels))?)?;
        }
        self.dirty = None;
        Ok(())
    }

    /// In a PNG, a wave painted from end to end as one stroke.
    fn seed(&mut self, colour: [u8; 4]) {
        if !std::mem::take(&mut self.shot) {
            return;
        }
        let wave = |x: f32| pos2(x, HEIGHT as f32 / 2.0 + 24.0 * (x / 18.0).sin());
        self.stroke = Some(Stroke { before: self.pixels.clone(), changed: None, last: wave(16.0) });
        for x in (16..=144).step_by(4) {
            self.paint(wave(x as f32 - 4.0), wave(x as f32), 3.0, colour);
        }
        self.end_stroke();
    }
}

/// Draw the brush's group: what it is, its undo, its canvas.
pub fn show(ui: &mut Ui, brush: &mut Brush) {
    group(ui, "A pixel brush built on canvas and texture", |ui| {
        caption(
            ui,
            "Not part of trellis::annotate: a program that edits pixels holds them and their undo steps itself. Drag \
             to paint, Space or the right button to pan, scroll to zoom; only the region a stroke changed is uploaded.",
        );
        let label = format!("Undo ({})", brush.undo.len());
        let undoable = !brush.undo.is_empty();
        if ui.add_enabled_ui(undoable, |ui| controls::button(ui, label, ButtonVariant::Secondary)).inner.clicked() {
            brush.undo();
        }
        boxed(ui, 260.0, |ui| canvas(ui, brush));
    });
}

/// The canvas: the content's paper and edge, the layer over it, the brush's reach round the pointer.
fn canvas(ui: &mut Ui, brush: &mut Brush) {
    let palette = Palette::of(ui);
    let colour = palette.chart().categorical[4].to_srgba_unmultiplied();
    brush.seed(colour);
    let CanvasResponse { response, view } =
        brush.canvas.show(ui, Vec2::new(WIDTH as f32, HEIGHT as f32), Pan::Secondary);
    brush.read(ui, &response, &view, colour);
    let painter = ui.painter_at(view.rect);
    painter.rect_filled(view.content_rect(), 0.0, data_colour(PAPER));
    painter.rect_stroke(view.content_rect(), 0.0, palette.line(palette.border), StrokeKind::Outside);
    if brush.upload(ui).is_ok()
        && let Some(id) = brush.texture.id()
    {
        painter.image(id, view.content_rect(), WHOLE, NO_TINT);
    }
    if let Some(at) = response.hover_pos() {
        painter.circle_stroke(at, BRUSH_REACH, palette.line(palette.text));
    }
}

#[cfg(test)]
mod tests {
    use trellis::egui::look::{Theme, contrast_ratio};

    use super::*;
    use crate::sections::{painted, pictures_on_canvas};

    #[test]
    fn a_stroke_is_one_undo_step_of_the_region_it_changed() {
        let mut brush = Brush::default();
        let colour = [200, 10, 10, 255];
        brush.stroke = Some(Stroke { before: brush.pixels.clone(), changed: None, last: pos2(10.0, 10.0) });
        brush.paint(pos2(10.0, 10.0), pos2(30.0, 10.0), 2.0, colour);
        brush.end_stroke();
        let at = |x: usize, y: usize| brush.pixels[(y * WIDTH + x) * 4];
        assert_eq!((at(20, 10), at(20, 20)), (200, 0));
        let step = &brush.undo[0];
        assert_eq!(step.region, Region { left: 8, top: 8, right: 32, bottom: 12 });
        assert_eq!(step.before.len(), 24 * 4 * 4);
        brush.undo();
        assert!(brush.pixels.iter().all(|byte| *byte == 0), "undone");
        assert_eq!(brush.dirty, Some(Region { left: 8, top: 8, right: 32, bottom: 12 }));
    }

    #[test]
    fn a_stamp_off_the_layer_changes_nothing() {
        let mut brush = Brush::default();
        assert_eq!(brush.stamp(pos2(-20.0, -20.0), 3.0, [1, 2, 3, 4]), None);
        assert_eq!(Region::around(pos2(1.0, 1.0), 3.0), Some(Region { left: 0, top: 0, right: 4, bottom: 4 }));
    }

    /// The paper in every theme: opaque, and apart from the canvas's ground.
    #[test]
    fn the_paper_is_opaque_and_apart_from_the_canvas_in_every_theme() {
        for theme in Theme::ALL {
            let mut brush = Brush::default();
            let shapes = painted(theme, |ui| show(ui, &mut brush));
            let canvas = theme.palette().canvas;
            let papers = pictures_on_canvas(&shapes, canvas);
            assert_eq!(papers.len(), 1, "{theme:?}: the paper on the canvas");
            assert!(papers[0].is_opaque() && contrast_ratio(papers[0], canvas) >= 3.0, "{theme:?}: {papers:?}");
        }
    }
}
