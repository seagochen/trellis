//! An 8-bit raster: one byte a pixel, row by row, its size checked once when it is made. A
//! round brush stamps it, a stroke stamps it every half radius, and a region of it is read
//! or exchanged whole (what an undo step of a stroke keeps, [`crate::layer::Patch`]).
//!
//! A pixel `(column, row)` covers `[column, column + 1) × [row, row + 1)`; a brush reaches
//! the pixels whose centres (`+ 0.5`) lie within its radius.

use egui::{Pos2, Rect};

/// A rectangle of whole pixels: from `left`, `top` up to (not including) `right`, `bottom`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PixelRect {
    /// The first column.
    pub left: usize,
    /// The first row.
    pub top: usize,
    /// One past the last column.
    pub right: usize,
    /// One past the last row.
    pub bottom: usize,
}

impl PixelRect {
    /// The pixels from `left`, `top` up to (not including) `right`, `bottom`.
    pub const fn new(left: usize, top: usize, right: usize, bottom: usize) -> Self {
        PixelRect { left, top, right, bottom }
    }

    /// Every pixel of a raster `width` × `height`.
    pub const fn whole(width: usize, height: usize) -> Self {
        PixelRect { left: 0, top: 0, right: width, bottom: height }
    }

    /// Its width in pixels (none when it is turned inside out).
    pub fn width(&self) -> usize {
        self.right.saturating_sub(self.left)
    }

    /// Its height in pixels.
    pub fn height(&self) -> usize {
        self.bottom.saturating_sub(self.top)
    }

    /// Whether it holds no pixel.
    pub fn is_empty(&self) -> bool {
        self.width() == 0 || self.height() == 0
    }

    /// The smallest rect holding both.
    pub fn union(self, other: PixelRect) -> PixelRect {
        PixelRect {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    /// The part of it inside a raster `width` × `height`.
    pub fn within(self, width: usize, height: usize) -> PixelRect {
        let (right, bottom) = (self.right.min(width), self.bottom.min(height));
        PixelRect { left: self.left.min(right), top: self.top.min(bottom), right, bottom }
    }

    /// The pixels of a raster `width` × `height` that `rect` (content units) covers.
    pub fn covering(rect: Rect, width: usize, height: usize) -> PixelRect {
        let low = |edge: f32, size: usize| (edge.floor().max(0.0) as usize).min(size);
        let high = |edge: f32, size: usize| (edge.ceil().max(0.0) as usize).min(size);
        PixelRect {
            left: low(rect.min.x, width),
            top: low(rect.min.y, height),
            right: high(rect.max.x, width),
            bottom: high(rect.max.y, height),
        }
    }
}

/// Where a brush of `radius` stamps along `from`–`to`: every half radius (at least half a
/// pixel), both ends included, so a stroke leaves no gaps.
pub fn stroke_points(from: Pos2, to: Pos2, radius: f32) -> impl Iterator<Item = Pos2> {
    let step = (radius / 2.0).max(0.5);
    let count = (from.distance(to) / step).ceil().max(1.0) as usize;
    (0..=count).map(move |index| from.lerp(to, index as f32 / count as f32))
}

/// One byte per pixel, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raster {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

impl Raster {
    /// A raster `width` × `height` every pixel of which is `fill`.
    pub fn new(width: usize, height: usize, fill: u8) -> Self {
        Raster { width, height, data: vec![fill; width.saturating_mul(height)] }
    }

    /// A raster of `data`, when it holds exactly `width × height` pixels.
    pub fn from_data(width: usize, height: usize, data: Vec<u8>) -> Option<Self> {
        (width.checked_mul(height) == Some(data.len())).then_some(Raster { width, height, data })
    }

    /// Its width in pixels.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Its height in pixels.
    pub fn height(&self) -> usize {
        self.height
    }

    /// Its pixels, row by row.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Its pixels to change in place (their count stays).
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Its pixels, given up.
    pub fn into_data(self) -> Vec<u8> {
        self.data
    }

    /// The pixel at `x`, `y`; `None` off the raster.
    pub fn get(&self, x: usize, y: usize) -> Option<u8> {
        (x < self.width).then(|| self.data.get(y * self.width + x).copied()).flatten()
    }

    /// Replace every pixel with `data`, when it holds as many; whether it did.
    pub fn replace(&mut self, data: Vec<u8>) -> bool {
        let fits = data.len() == self.data.len();
        if fits {
            self.data = data;
        }
        fits
    }

    /// How many pixels are not 0.
    pub fn count_set(&self) -> usize {
        self.data.iter().filter(|pixel| **pixel != 0).count()
    }

    /// The smallest rect holding every pixel that is not 0; `None` when none is.
    pub fn set_bounds(&self) -> Option<PixelRect> {
        let mut bounds: Option<PixelRect> = None;
        for (row, line) in self.data.chunks_exact(self.width.max(1)).enumerate() {
            let (Some(first), Some(last)) =
                (line.iter().position(|pixel| *pixel != 0), line.iter().rposition(|pixel| *pixel != 0))
            else {
                continue;
            };
            let found = PixelRect::new(first, row, last + 1, row + 1);
            bounds = Some(bounds.map_or(found, |bounds| bounds.union(found)));
        }
        bounds
    }

    /// Apply `paint` to every pixel whose centre lies within `radius` (at least half a pixel)
    /// of `centre`; the rect it covered, `None` when that is off the raster.
    pub fn stamp(&mut self, centre: Pos2, radius: f32, paint: &mut impl FnMut(&mut u8)) -> Option<PixelRect> {
        let radius = radius.max(0.5);
        let reach = Rect::from_center_size(centre, egui::Vec2::splat(2.0 * radius));
        let rect = PixelRect::covering(reach, self.width, self.height);
        if rect.is_empty() {
            return None;
        }
        let squared = radius * radius;
        for y in rect.top..rect.bottom {
            for x in rect.left..rect.right {
                let (dx, dy) = (x as f32 + 0.5 - centre.x, y as f32 + 0.5 - centre.y);
                if dx * dx + dy * dy <= squared
                    && let Some(pixel) = self.data.get_mut(y * self.width + x)
                {
                    paint(pixel);
                }
            }
        }
        Some(rect)
    }

    /// Stamp a brush of `radius` along `from`–`to` (every half radius); the rect it covered.
    pub fn stroke(&mut self, from: Pos2, to: Pos2, radius: f32, paint: &mut impl FnMut(&mut u8)) -> Option<PixelRect> {
        stroke_points(from, to, radius).filter_map(|at| self.stamp(at, radius, paint)).reduce(PixelRect::union)
    }

    /// The pixels of `rect` (the part on the raster), row by row.
    pub fn region(&self, rect: PixelRect) -> Vec<u8> {
        let rect = rect.within(self.width, self.height);
        (rect.top..rect.bottom)
            .flat_map(|y| self.data[y * self.width + rect.left..y * self.width + rect.right].iter().copied())
            .collect()
    }

    /// Exchange the pixels of `rect` with `pixels` (as [`Raster::region`] gives them):
    /// exchanging again puts both back. Whether it did: nothing happens when `pixels` does
    /// not hold the rect's count or the rect is not wholly on the raster.
    pub fn swap_region(&mut self, rect: PixelRect, pixels: &mut [u8]) -> bool {
        let width = rect.width();
        let fits = rect.within(self.width, self.height) == rect && pixels.len() == width * rect.height();
        if !fits || rect.is_empty() {
            return false;
        }
        for (row, y) in (rect.top..rect.bottom).enumerate() {
            let start = y * self.width + rect.left;
            self.data[start..start + width].swap_with_slice(&mut pixels[row * width..(row + 1) * width]);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_stay_on_the_raster() {
        let mut raster = Raster::new(10, 10, 0);
        assert_eq!(raster.stamp(Pos2::new(0.0, 0.0), 2.0, &mut |pixel| *pixel = 1), Some(PixelRect::new(0, 0, 2, 2)));
        assert_eq!((raster.get(0, 0), raster.get(9, 0), raster.get(10, 0)), (Some(1), Some(0), None));
        assert_eq!(raster.stamp(Pos2::new(-5.0, 5.0), 1.0, &mut |pixel| *pixel = 7), None, "off the raster");
        assert_eq!(Raster::from_data(3, 2, vec![0; 5]), None);
        assert_eq!(Raster::from_data(usize::MAX, 2, vec![]), None);
    }

    #[test]
    fn a_region_swaps_back_exactly() {
        let Some(mut raster) = Raster::from_data(3, 2, vec![1, 2, 3, 4, 5, 6]) else { panic!("3 × 2") };
        let rect = PixelRect::new(1, 0, 3, 2);
        assert_eq!(raster.region(rect), [2, 3, 5, 6]);
        let mut pixels = vec![9, 9, 9, 9];
        assert!(raster.swap_region(rect, &mut pixels));
        assert_eq!((raster.data(), pixels.as_slice()), (&[1, 9, 9, 4, 9, 9][..], &[2, 3, 5, 6][..]));
        assert!(raster.swap_region(rect, &mut pixels));
        assert_eq!(raster.data(), [1, 2, 3, 4, 5, 6]);
        assert!(!raster.swap_region(PixelRect::new(2, 0, 4, 2), &mut pixels), "past the edge");
        assert!(!raster.swap_region(rect, &mut [0; 3]), "a count that does not fit");
    }

    #[test]
    fn a_stroke_stamps_every_half_radius_and_rects_join() {
        let points: Vec<Pos2> = stroke_points(Pos2::new(0.0, 0.0), Pos2::new(10.0, 0.0), 4.0).collect();
        assert_eq!(points, (0..=5).map(|step| Pos2::new(step as f32 * 2.0, 0.0)).collect::<Vec<_>>());
        assert_eq!(stroke_points(Pos2::ZERO, Pos2::ZERO, 4.0).count(), 2, "a dab: both ends");
        assert_eq!(PixelRect::new(1, 2, 3, 4).union(PixelRect::new(0, 3, 2, 9)), PixelRect::new(0, 2, 3, 9));
        let covered = PixelRect::covering(Rect::from_min_max(Pos2::new(-1.5, 0.5), Pos2::new(2.5, 9.0)), 4, 4);
        assert_eq!(covered, PixelRect::new(0, 0, 3, 4));
        let mut raster = Raster::new(40, 20, 0);
        let row = raster.stroke(Pos2::new(-5.0, 15.5), Pos2::new(45.0, 15.5), 0.5, &mut |pixel| *pixel = 7);
        assert!(row.is_some_and(|rect| rect.left == 0 && rect.right == 40), "{row:?}");
        assert_eq!(raster.count_set(), 40, "the whole row it crosses, no more");
        assert_eq!(raster.set_bounds(), Some(PixelRect::new(0, 15, 40, 16)));
    }
}
