//! Pixels into an egui texture: RGBA bytes checked against their size before they become an
//! image, and one texture kept between frames that a whole image replaces (its id kept, even
//! when the size changes) or a region of one updates in place. The live view uploads its
//! frames through it; an editable pixel layer updates the part a brush touched.

use std::fmt;

use egui::{ColorImage, TextureHandle, TextureId, TextureOptions};

/// Why pixels could not become an image, or a region could not be uploaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PixelError {
    /// The image has no pixels: its width or height is zero.
    Empty {
        /// Its width in pixels.
        width: usize,
        /// Its height in pixels.
        height: usize,
    },
    /// Its size in bytes cannot be counted: width × height × 4 overflows.
    TooLarge {
        /// Its width in pixels.
        width: usize,
        /// Its height in pixels.
        height: usize,
    },
    /// The bytes given are not four for every pixel of the size given.
    Length {
        /// Its width in pixels.
        width: usize,
        /// Its height in pixels.
        height: usize,
        /// The bytes its size needs: width × height × 4.
        expected: usize,
        /// The bytes given.
        found: usize,
    },
    /// A region was uploaded before any whole image was.
    NoTexture,
    /// A region reaches past the texture's edge.
    Outside {
        /// Where the region's top left was to go.
        at: [usize; 2],
        /// The region's size.
        size: [usize; 2],
        /// The texture's size.
        texture: [usize; 2],
    },
}

impl fmt::Display for PixelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PixelError::Empty { width, height } => write!(f, "an image of {width} × {height} has no pixels"),
            PixelError::TooLarge { width, height } => write!(f, "an image of {width} × {height} is too large"),
            PixelError::Length { width, height, expected, found } => {
                write!(f, "an RGBA image of {width} × {height} needs {expected} bytes, not {found}")
            }
            PixelError::NoTexture => write!(f, "no texture to update yet: upload a whole image first"),
            PixelError::Outside { at, size, texture } => write!(
                f,
                "a region of {} × {} at ({}, {}) reaches past a texture of {} × {}",
                size[0], size[1], at[0], at[1], texture[0], texture[1]
            ),
        }
    }
}

impl std::error::Error for PixelError {}

/// The bytes an RGBA image of `width` × `height` takes, or why it has none to take.
pub fn rgba_len(width: usize, height: usize) -> Result<usize, PixelError> {
    if width == 0 || height == 0 {
        return Err(PixelError::Empty { width, height });
    }
    width.checked_mul(height).and_then(|pixels| pixels.checked_mul(4)).ok_or(PixelError::TooLarge { width, height })
}

/// An image of `size` (width, height) from `rgba`, four bytes a pixel row by row, its alpha
/// not yet multiplied in; an error when the bytes do not fit the size.
pub fn rgba_image(size: [usize; 2], rgba: &[u8]) -> Result<ColorImage, PixelError> {
    let [width, height] = size;
    let expected = rgba_len(width, height)?;
    if rgba.len() != expected {
        return Err(PixelError::Length { width, height, expected, found: rgba.len() });
    }
    Ok(ColorImage::from_rgba_unmultiplied(size, rgba))
}

/// What a whole image did to the texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upload {
    /// The texture was made: the first image.
    Created,
    /// Its pixels were replaced, its size the same.
    Replaced,
    /// It took another size; its id stays.
    Resized,
}

/// One texture kept between frames: made by the first whole image, replaced by the next ones
/// under the same id, a region of it updated in place.
pub struct Texture {
    /// Its name, for egui's texture list.
    name: String,
    /// How it is sampled.
    options: TextureOptions,
    /// The texture, once an image was uploaded.
    handle: Option<TextureHandle>,
}

impl Texture {
    /// No texture yet, named `name` and sampled as `options` once made.
    pub fn new(name: impl Into<String>, options: TextureOptions) -> Self {
        Self { name: name.into(), options, handle: None }
    }

    /// Show `image` whole: the texture made in `ctx` the first time, its pixels replaced
    /// after (reallocated only when the size changed); what it did.
    pub fn set(&mut self, ctx: &egui::Context, image: ColorImage) -> Upload {
        match &mut self.handle {
            Some(handle) => {
                let resized = handle.size() != image.size;
                handle.set(image, self.options);
                if resized { Upload::Resized } else { Upload::Replaced }
            }
            None => {
                self.handle = Some(ctx.load_texture(self.name.as_str(), image, self.options));
                Upload::Created
            }
        }
    }

    /// Put `image` into the texture with its top left at `at`, the rest of the texture kept;
    /// an error when there is no texture yet or the region reaches past its edge.
    pub fn set_region(&mut self, at: [usize; 2], image: ColorImage) -> Result<(), PixelError> {
        let handle = self.handle.as_mut().ok_or(PixelError::NoTexture)?;
        let texture = handle.size();
        let size = image.size;
        let fits = |axis: usize| at[axis].checked_add(size[axis]).is_some_and(|end| end <= texture[axis]);
        if !(fits(0) && fits(1)) {
            return Err(PixelError::Outside { at, size, texture });
        }
        handle.set_partial(at, image, self.options);
        Ok(())
    }

    /// The texture's id, once made.
    pub fn id(&self) -> Option<TextureId> {
        self.handle.as_ref().map(TextureHandle::id)
    }

    /// Its size in pixels, once made.
    pub fn size(&self) -> Option<[usize; 2]> {
        self.handle.as_ref().map(TextureHandle::size)
    }

    /// Forget the texture: egui frees it, and the next image makes a new one.
    pub fn clear(&mut self) {
        self.handle = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grey image of `size`.
    fn grey(size: [usize; 2]) -> ColorImage {
        ColorImage::new(size, vec![egui::Color32::GRAY; size[0] * size[1]])
    }

    #[test]
    fn bytes_that_do_not_fit_their_size_are_refused() {
        assert_eq!(rgba_len(3, 2), Ok(24));
        assert!(rgba_image([3, 2], &[0; 24]).is_ok_and(|image| image.size == [3, 2]));
        assert_eq!(
            rgba_image([3, 2], &[0; 23]),
            Err(PixelError::Length { width: 3, height: 2, expected: 24, found: 23 })
        );
        assert_eq!(rgba_image([0, 2], &[]), Err(PixelError::Empty { width: 0, height: 2 }));
        assert_eq!(rgba_len(usize::MAX, 2), Err(PixelError::TooLarge { width: usize::MAX, height: 2 }));
        let said = PixelError::Length { width: 3, height: 2, expected: 24, found: 23 }.to_string();
        assert!(said.contains("24") && said.contains("23"), "{said}");
    }

    #[test]
    fn the_texture_keeps_its_id_through_new_sizes_and_takes_regions_inside_it() {
        let ctx = egui::Context::default();
        let mut texture = Texture::new("test", TextureOptions::LINEAR);
        assert_eq!(texture.set_region([0, 0], grey([1, 1])), Err(PixelError::NoTexture));
        assert_eq!(texture.set(&ctx, grey([4, 3])), Upload::Created);
        let id = texture.id();
        assert_eq!(texture.set(&ctx, grey([4, 3])), Upload::Replaced);
        assert_eq!(texture.set(&ctx, grey([8, 6])), Upload::Resized);
        assert_eq!((texture.id(), texture.size()), (id, Some([8, 6])));
        assert_eq!(texture.set_region([6, 4], grey([2, 2])), Ok(()));
        assert_eq!(
            texture.set_region([7, 4], grey([2, 2])),
            Err(PixelError::Outside { at: [7, 4], size: [2, 2], texture: [8, 6] })
        );
        assert!(texture.set_region([usize::MAX, 0], grey([2, 2])).is_err());
        // The region went to egui as a partial update at its place.
        let mut delta = ctx.tex_manager().write().take_delta();
        let partial = id.and_then(|id| delta.set.get(&id)).and_then(|deltas| deltas.last()).map(|last| last.pos);
        assert_eq!(partial, Some(Some([6, 4])));
        delta.clear();
        texture.clear();
        assert_eq!(texture.id(), None);
    }
}
