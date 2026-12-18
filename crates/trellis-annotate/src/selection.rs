//! A pixel selection: which pixels of a raster an operation touches, one byte a pixel, 1
//! inside and 0 outside, kept in a [`Raster`] (and shown over the content as a
//! [`crate::layer::PixelLayer`]). A rect, a lasso or brush strokes make a region, which
//! replaces the selection, is added to it (Shift) or taken from it (Alt).

use egui::{Pos2, Rect};

use crate::raster::Raster;

/// How a new region meets the selection there is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Combine {
    /// The region becomes the selection.
    #[default]
    Replace,
    /// The region is added to it (Shift).
    Add,
    /// The region is taken from it (Alt).
    Subtract,
}

impl Combine {
    /// How a gesture combines: Shift adds, Alt takes away, neither replaces.
    pub fn of(shift: bool, alt: bool) -> Self {
        match (shift, alt) {
            (true, _) => Combine::Add,
            (false, true) => Combine::Subtract,
            (false, false) => Combine::Replace,
        }
    }
}

/// The pixels of a raster `width` × `height` whose centres lie in `rect` (content units).
pub fn rect(width: usize, height: usize, rect: Rect) -> Raster {
    let mut mask = Raster::new(width, height, 0);
    let low = |edge: f32, size: usize| ((edge - 0.5).ceil().max(0.0) as usize).min(size);
    let high = |edge: f32, size: usize| ((edge - 0.5).floor() + 1.0).clamp(0.0, size as f32) as usize;
    let (x0, y0) = (low(rect.min.x, width), low(rect.min.y, height));
    let (x1, y1) = (high(rect.max.x, width), high(rect.max.y, height));
    let data = mask.data_mut();
    for y in y0..y1 {
        if let Some(line) = data.get_mut(y * width + x0.min(x1)..y * width + x1) {
            line.fill(1);
        }
    }
    mask
}

/// The pixels of a raster `width` × `height` whose centres lie inside the closed outline
/// `points` (content units), by the even-odd rule: a lasso. Fewer than three points enclose
/// nothing.
pub fn polygon(width: usize, height: usize, points: &[Pos2]) -> Raster {
    let mut mask = Raster::new(width, height, 0);
    if points.len() >= 3 {
        crate::geometry::fill_polygon(mask.data_mut(), width, height, points, 1);
    }
    mask
}

/// Put `region` into `selection` as `combine` says; nothing when their sizes differ. Whether
/// the selection changed.
pub fn combine(selection: &mut Raster, region: &Raster, combine: Combine) -> bool {
    if (selection.width(), selection.height()) != (region.width(), region.height()) {
        return false;
    }
    let data: Vec<u8> = match combine {
        Combine::Replace => region.data().iter().map(|pixel| u8::from(*pixel != 0)).collect(),
        Combine::Add => selection.data().iter().zip(region.data()).map(|(a, b)| u8::from(*a != 0 || *b != 0)).collect(),
        Combine::Subtract => {
            selection.data().iter().zip(region.data()).map(|(a, b)| u8::from(*a != 0 && *b == 0)).collect()
        }
    };
    let changed = data != selection.data();
    selection.replace(data);
    changed
}

/// Select every pixel (`value` 1) or none (0).
pub fn fill(selection: &mut Raster, value: u8) {
    selection.data_mut().fill(value);
}

/// Select what was not selected, and not what was.
pub fn invert(selection: &mut Raster) {
    for pixel in selection.data_mut() {
        *pixel = u8::from(*pixel == 0);
    }
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;
    use crate::raster::PixelRect;

    fn picture(mask: &Raster) -> Vec<String> {
        mask.data()
            .chunks(mask.width())
            .map(|row| row.iter().map(|pixel| if *pixel == 0 { '.' } else { '#' }).collect())
            .collect()
    }

    #[test]
    fn a_rect_takes_the_pixels_whose_centres_it_holds() {
        let mask = rect(5, 3, Rect::from_min_max(pos2(1.0, 0.4), pos2(3.6, 2.0)));
        assert_eq!(picture(&mask), [".###.", ".###.", "....."]);
        assert_eq!(mask.set_bounds(), Some(PixelRect::new(1, 0, 4, 2)));
        let all = rect(5, 3, Rect::from_min_max(pos2(-9.0, -9.0), pos2(99.0, 99.0)));
        assert_eq!(all.count_set(), 15, "clipped to the raster");
        let none = rect(5, 3, Rect::from_min_max(pos2(90.0, 90.0), pos2(99.0, 99.0)));
        assert_eq!(none.count_set(), 0, "off the raster");
    }

    #[test]
    fn a_lasso_fills_its_outline_even_odd() {
        let mask = polygon(6, 4, &[pos2(0.0, 0.0), pos2(6.0, 0.0), pos2(3.0, 4.0)]);
        assert_eq!(picture(&mask), ["######", ".####.", "..##..", "......"]);
        assert_eq!(polygon(6, 4, &[pos2(0.0, 0.0), pos2(6.0, 0.0)]).count_set(), 0, "two points enclose nothing");
    }

    #[test]
    fn regions_replace_add_and_subtract() {
        let a = rect(4, 1, Rect::from_min_max(pos2(0.0, 0.0), pos2(2.0, 1.0)));
        let b = rect(4, 1, Rect::from_min_max(pos2(1.0, 0.0), pos2(4.0, 1.0)));
        let mut selection = a.clone();
        assert!(combine(&mut selection, &b, Combine::Add));
        assert_eq!(picture(&selection), ["####"]);
        assert!(combine(&mut selection, &a, Combine::Subtract));
        assert_eq!(picture(&selection), ["..##"]);
        assert!(combine(&mut selection, &a, Combine::Replace));
        assert_eq!(picture(&selection), ["##.."]);
        assert!(!combine(&mut selection, &a, Combine::Replace), "no change");
        invert(&mut selection);
        assert_eq!(picture(&selection), ["..##"]);
        fill(&mut selection, 0);
        assert_eq!(selection.set_bounds(), None);
        assert!(!combine(&mut selection, &Raster::new(3, 1, 1), Combine::Add), "another size");
        assert_eq!(
            [Combine::of(true, true), Combine::of(false, true), Combine::of(false, false)],
            [Combine::Add, Combine::Subtract, Combine::Replace]
        );
    }
}
