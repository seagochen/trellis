//! A pixel layer: an 8-bit [`Raster`] painted with a brush and shown over the content as a
//! texture, each value in the program's colour ([`ValueColours`]), translucent as the look
//! says. Only the pixels that changed since the last frame are uploaded again, through the
//! one texture upload trellis has (`trellis_egui::texture::Texture::set_region`, shared with
//! the live view).
//!
//! A stroke is an edit: [`PixelLayer::begin`], any number of stamps, then
//! [`PixelLayer::commit`] hands back a [`Patch`] of the pixels it covered as they were, which
//! the program keeps as one undo step; [`Patch::swap`] undoes it, and swapping the same patch
//! again redoes it. [`PixelLayer::cancel`] puts the pixels back instead.

use egui::{Color32, ColorImage, Pos2, Rect, TextureId, TextureOptions, Ui};
use trellis_egui::canvas::View;
use trellis_egui::look::annotate::ANNOTATE_MASK_OPACITY;
use trellis_egui::look::{NO_TINT, Palette};
use trellis_egui::texture::Texture;

use crate::colour::ValueColours;
use crate::raster::{PixelRect, Raster};

/// A texture's whole extent, to show it over a rect.
const WHOLE: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

/// The pixels of a layer's rect as they were before a stroke: one undo step. Swapping it into
/// the layer undoes the stroke, and leaves the stroke's pixels in it to redo it with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    rect: PixelRect,
    pixels: Vec<u8>,
}

impl Patch {
    /// The rect it covers.
    pub fn rect(&self) -> PixelRect {
        self.rect
    }

    /// How many bytes it keeps: what an undo history counts.
    pub fn len(&self) -> usize {
        self.pixels.len()
    }

    /// Whether it keeps no pixel.
    pub fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }

    /// Exchange its pixels with the layer's: undo, then (the same patch again) redo. Whether it
    /// fitted the layer.
    pub fn swap(&mut self, layer: &mut PixelLayer) -> bool {
        let swapped = layer.raster.swap_region(self.rect, &mut self.pixels);
        if swapped {
            layer.mark(self.rect);
        }
        swapped
    }
}

/// An editable 8-bit raster shown as a texture over the content.
pub struct PixelLayer {
    raster: Raster,
    texture: Texture,
    /// Changed pixels since the last upload.
    dirty: Option<PixelRect>,
    /// Upload every pixel next (the first time, a whole replacement).
    whole: bool,
    /// The colour each value was last uploaded in.
    shown: Option<Box<[Color32; 256]>>,
    /// The pixels as they were when the stroke going on began, and the rect it covered.
    before: Option<(Vec<u8>, Option<PixelRect>)>,
}

impl PixelLayer {
    /// A layer of `raster`, its texture named `name` once made.
    pub fn new(raster: Raster, name: impl Into<String>) -> Self {
        Self {
            raster,
            texture: Texture::new(name, TextureOptions::NEAREST),
            dirty: None,
            whole: true,
            shown: None,
            before: None,
        }
    }

    /// Its pixels.
    pub fn raster(&self) -> &Raster {
        &self.raster
    }

    /// Its pixels to change in any way: all of them are uploaded again.
    pub fn raster_mut(&mut self) -> &mut Raster {
        self.whole = true;
        &mut self.raster
    }

    /// Upload `rect` again: its pixels were changed.
    pub fn mark(&mut self, rect: PixelRect) {
        let rect = rect.within(self.raster.width(), self.raster.height());
        if !rect.is_empty() {
            self.dirty = Some(self.dirty.map_or(rect, |dirty| dirty.union(rect)));
        }
    }

    /// The pixels waiting to be uploaded: `None` when nothing changed or all will be.
    pub fn pending(&self) -> Option<PixelRect> {
        if self.whole { None } else { self.dirty }
    }

    /// Begin a stroke (nothing when one is going on): what it changes is one undo step.
    pub fn begin(&mut self) {
        if self.before.is_none() {
            self.before = Some((self.raster.data().to_vec(), None));
        }
    }

    /// Whether a stroke is going on.
    pub fn is_stroking(&self) -> bool {
        self.before.is_some()
    }

    /// Stamp `value` within `radius` of `centre` (content units); the rect it covered.
    pub fn stamp(&mut self, centre: Pos2, radius: f32, value: u8) -> Option<PixelRect> {
        let rect = self.raster.stamp(centre, radius, &mut |pixel| *pixel = value)?;
        self.changed(rect);
        Some(rect)
    }

    /// Stamp `value` with a brush of `radius` along `from`–`to` (content units), every half
    /// radius; the rect it covered.
    pub fn stroke(&mut self, from: Pos2, to: Pos2, radius: f32, value: u8) -> Option<PixelRect> {
        let rect = self.raster.stroke(from, to, radius, &mut |pixel| *pixel = value)?;
        self.changed(rect);
        Some(rect)
    }

    /// `rect` changed: uploaded again, and part of the stroke going on.
    fn changed(&mut self, rect: PixelRect) {
        self.mark(rect);
        if let Some((_, covered)) = &mut self.before {
            *covered = Some(covered.map_or(rect, |covered| covered.union(rect)));
        }
    }

    /// End the stroke: the pixels it covered as they were, when any changed.
    pub fn commit(&mut self) -> Option<Patch> {
        let (before, rect) = self.before.take()?;
        let rect = rect?;
        let width = self.raster.width();
        let pixels: Vec<u8> = (rect.top..rect.bottom)
            .flat_map(|y| before.get(y * width + rect.left..y * width + rect.right).unwrap_or_default().iter().copied())
            .collect();
        (pixels != self.raster.region(rect)).then_some(Patch { rect, pixels })
    }

    /// Give the stroke up: its pixels put back.
    pub fn cancel(&mut self) {
        if let Some((before, rect)) = self.before.take()
            && self.raster.replace(before)
            && let Some(rect) = rect
        {
            self.mark(rect);
        }
    }

    /// The texture, uploaded where pixels changed, each value in `colours[value]`; all of it
    /// when the colours changed or nothing was uploaded yet. `None` for a layer without pixels.
    pub fn upload(&mut self, ctx: &egui::Context, colours: &[Color32; 256]) -> Option<TextureId> {
        let whole = PixelRect::whole(self.raster.width(), self.raster.height());
        if whole.is_empty() {
            return None;
        }
        let recoloured = self.shown.as_deref() != Some(colours);
        let region = match (self.whole || recoloured || self.texture.id().is_none(), self.dirty) {
            (true, _) => None,
            (false, Some(dirty)) => Some(dirty),
            (false, None) => return self.texture.id(),
        };
        let uploaded = region
            .is_some_and(|rect| self.texture.set_region([rect.left, rect.top], self.image(rect, colours)).is_ok());
        if !uploaded {
            self.texture.set(ctx, self.image(whole, colours));
        }
        self.whole = false;
        self.dirty = None;
        if recoloured {
            self.shown = Some(Box::new(*colours));
        }
        self.texture.id()
    }

    /// The pixels of `rect` in `colours`.
    fn image(&self, rect: PixelRect, colours: &[Color32; 256]) -> ColorImage {
        let pixels = self.raster.region(rect).into_iter().map(|value| colours[usize::from(value)]).collect();
        ColorImage::new([rect.width(), rect.height()], pixels)
    }

    /// Draw it over the content in `view`, each value in the program's colour made
    /// translucent as the look says, values without one left clear.
    pub fn paint(&mut self, ui: &Ui, view: &View, colours: &ValueColours) {
        let mut table = [Color32::TRANSPARENT; 256];
        for (value, slot) in (0..=u8::MAX).zip(table.iter_mut()) {
            if let Some(colour) = colours.get(value) {
                *slot = colour.colour().gamma_multiply(ANNOTATE_MASK_OPACITY);
            }
        }
        self.show(ui, view, &table);
    }

    /// Draw it as a selection over the content in `view`: the pixels that are not 0 tinted
    /// with the look's selection colour.
    pub fn paint_selection(&mut self, ui: &Ui, view: &View) {
        let tint = Palette::of(ui).annotate().selection;
        let mut table = [tint; 256];
        table[0] = Color32::TRANSPARENT;
        self.show(ui, view, &table);
    }

    /// Upload and draw in `view` with `table`.
    fn show(&mut self, ui: &Ui, view: &View, table: &[Color32; 256]) {
        if let Some(id) = self.upload(ui.ctx(), table) {
            ui.painter_at(view.rect).image(id, view.content_rect(), WHOLE, NO_TINT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rects egui was asked to update in the last frame's texture changes, `None` for a
    /// whole image.
    fn uploads(ctx: &egui::Context, id: Option<TextureId>) -> Vec<Option<[usize; 2]>> {
        let mut delta = ctx.tex_manager().write().take_delta();
        let found = id.and_then(|id| delta.set.get(&id)).map(|deltas| deltas.iter().map(|delta| delta.pos).collect());
        delta.clear();
        found.unwrap_or_default()
    }

    #[test]
    fn a_stroke_uploads_only_what_it_changed() {
        let ctx = egui::Context::default();
        let mut layer = PixelLayer::new(Raster::new(40, 20, 0), "test");
        let colours = [Color32::TRANSPARENT; 256];
        let id = layer.upload(&ctx, &colours);
        assert_eq!(uploads(&ctx, id), [None], "the first upload is whole");
        layer.stamp(Pos2::new(5.0, 5.0), 3.0, 1);
        assert_eq!(layer.pending(), Some(PixelRect::new(2, 2, 8, 8)));
        assert_eq!(layer.upload(&ctx, &colours), id, "the same texture");
        assert_eq!(uploads(&ctx, id), [Some([2, 2])], "only the brush's rect");
        assert_eq!(layer.upload(&ctx, &colours), id);
        assert!(uploads(&ctx, id).is_empty(), "nothing changed, nothing uploaded");
        let mut other = colours;
        other[1] = Color32::WHITE;
        layer.upload(&ctx, &other);
        assert_eq!(uploads(&ctx, id), [None], "new colours: all of it");
        layer.raster_mut().data_mut()[0] = 3;
        layer.upload(&ctx, &other);
        assert_eq!(uploads(&ctx, id), [None], "a change of any kind: all of it");
    }

    #[test]
    fn a_stroke_is_one_patch_that_swaps_back_and_forth() {
        let mut layer = PixelLayer::new(Raster::new(40, 20, 100), "test");
        let original = layer.raster().clone();
        layer.begin();
        layer.stamp(Pos2::new(5.0, 5.0), 3.0, 7);
        layer.stamp(Pos2::new(8.0, 5.0), 3.0, 7);
        let Some(mut patch) = layer.commit() else { panic!("a stroke that changed pixels") };
        assert_eq!(patch.rect(), PixelRect::new(2, 2, 11, 8), "only the rect the stroke covered");
        assert_eq!(patch.len(), 9 * 6);
        let painted = layer.raster().clone();
        assert!(patch.swap(&mut layer));
        assert_eq!(layer.raster(), &original, "undone");
        assert!(patch.swap(&mut layer));
        assert_eq!(layer.raster(), &painted, "redone");
        // Escape mid-stroke puts the pixels back and makes no patch.
        layer.begin();
        layer.stroke(Pos2::new(30.0, 10.0), Pos2::new(35.0, 10.0), 4.0, 0);
        layer.cancel();
        assert_eq!((layer.raster(), layer.is_stroking()), (&painted, false));
        // A stroke that changed nothing is no step.
        layer.begin();
        layer.stamp(Pos2::new(5.0, 5.0), 1.0, 7);
        assert_eq!(layer.commit(), None);
        assert_eq!(layer.commit(), None, "no stroke going on");
    }
}
