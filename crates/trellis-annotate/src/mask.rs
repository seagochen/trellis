//! Binary masks: a region's pixels cropped to the box they fill ([`Mask`]), and what tidies a
//! layer drawn with brushes and shapes before it becomes one: closing small gaps
//! ([`close_gaps`]), dropping specks ([`remove_specks`]), filling small holes
//! ([`fill_holes`]), all three as [`clean`] does them; and a mask's outline, traced along the
//! pixels' corners ([`outer_contours`]) and simplified ([`simplify_ring`], Douglas–Peucker).
//!
//! A pixel is set when it is not 0. Nothing here draws or reads input.

use egui::{Pos2, Rect, Vec2};

use crate::raster::{PixelRect, Raster};

/// How a layer is tidied by [`clean`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cleaning {
    /// How far apart (pixels) two strokes or shapes may be and still be joined.
    pub close_radius: usize,
    /// A part smaller than this share of the largest one is a speck and goes.
    pub speck_share: f64,
    /// A hole smaller than this share of the mask is filled; larger ones were cut on purpose
    /// and stay.
    pub hole_share: f64,
}

impl Default for Cleaning {
    /// Gaps of up to 2 pixels closed, specks under 1 % of the largest part dropped, holes
    /// under 1 % of the mask filled.
    fn default() -> Self {
        Cleaning { close_radius: 2, speck_share: 0.01, hole_share: 0.01 }
    }
}

/// What [`Mask::without_noise`] takes as noise: a part, a burr or a hole of fewer pixels.
pub const NOISE: usize = 4;

/// The pixels of one region: set (1) or not (0), row by row, in the box `x`, `y`, `width`,
/// `height` of the content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mask {
    /// The box's left column.
    pub x: usize,
    /// The box's top row.
    pub y: usize,
    /// The box's width.
    pub width: usize,
    /// The box's height.
    pub height: usize,
    /// Its pixels, `width × height` of them, 1 where set.
    pub data: Vec<u8>,
}

impl Mask {
    /// The set pixels of `full` as a mask cropped to them; `None` when none is.
    pub fn crop(full: &Raster) -> Option<Mask> {
        let bounds = full.set_bounds()?;
        let data = full.region(bounds).into_iter().map(|pixel| u8::from(pixel != 0)).collect();
        Some(Mask { x: bounds.left, y: bounds.top, width: bounds.width(), height: bounds.height(), data })
    }

    /// Where it is on the content.
    pub fn rect(&self) -> Rect {
        Rect::from_min_size(Pos2::new(self.x as f32, self.y as f32), Vec2::new(self.width as f32, self.height as f32))
    }

    /// Where it is, in whole pixels.
    pub fn pixel_rect(&self) -> PixelRect {
        PixelRect::new(self.x, self.y, self.x + self.width, self.y + self.height)
    }

    /// Whether the content's pixel `x`, `y` is set.
    pub fn get(&self, x: usize, y: usize) -> bool {
        x >= self.x
            && y >= self.y
            && x < self.x + self.width
            && y < self.y + self.height
            && self.data.get((y - self.y) * self.width + (x - self.x)).is_some_and(|pixel| *pixel != 0)
    }

    /// Whether the pixel under `point` (content units) is set.
    pub fn contains(&self, point: Pos2) -> bool {
        point.x >= 0.0 && point.y >= 0.0 && self.get(point.x as usize, point.y as usize)
    }

    /// How many pixels it covers.
    pub fn pixels(&self) -> usize {
        self.data.iter().filter(|pixel| **pixel != 0).count()
    }

    /// Write `value` into `full` where it is set (the part on `full`).
    pub fn paint_into(&self, full: &mut Raster, value: u8) {
        let width = full.width();
        let data = full.data_mut();
        for (row, line) in self.data.chunks_exact(self.width.max(1)).enumerate() {
            for (column, pixel) in line.iter().enumerate() {
                let (x, y) = (self.x + column, self.y + row);
                if *pixel != 0
                    && x < width
                    && let Some(target) = data.get_mut(y * width + x)
                {
                    *target = value;
                }
            }
        }
    }

    /// The whole content `width` × `height`, 1 where it is set.
    pub fn full(&self, width: usize, height: usize) -> Raster {
        let mut full = Raster::new(width, height, 0);
        self.paint_into(&mut full, 1);
        full
    }

    /// Whether a set pixel's centre lies within `radius` of `centre`.
    pub fn touches_circle(&self, centre: Pos2, radius: f32) -> bool {
        self.pixels_in_circle(centre, radius).next().is_some()
    }

    /// Unset the pixels within `radius` of `centre` (an eraser); whether any was set.
    pub fn erase_circle(&mut self, centre: Pos2, radius: f32) -> bool {
        let found: Vec<usize> = self.pixels_in_circle(centre, radius).collect();
        for index in &found {
            if let Some(pixel) = self.data.get_mut(*index) {
                *pixel = 0;
            }
        }
        !found.is_empty()
    }

    /// The indices into `data` of the set pixels whose centres lie within `radius` of
    /// `centre`.
    fn pixels_in_circle(&self, centre: Pos2, radius: f32) -> impl Iterator<Item = usize> + '_ {
        let reach = |from: f32, offset: usize, size: usize| {
            let low = ((from - radius).floor().max(0.0) as usize).saturating_sub(offset).min(size);
            let high = (((from + radius).ceil().max(0.0) as usize).saturating_sub(offset) + 1).min(size);
            low..high
        };
        let (columns, rows) = (reach(centre.x, self.x, self.width), reach(centre.y, self.y, self.height));
        rows.flat_map(move |row| columns.clone().map(move |column| (row, column))).filter_map(move |(row, column)| {
            let at = Pos2::new((self.x + column) as f32 + 0.5, (self.y + row) as f32 + 0.5);
            let index = row * self.width + column;
            (self.data.get(index).is_some_and(|pixel| *pixel != 0) && at.distance(centre) <= radius).then_some(index)
        })
    }

    /// Moved by whole pixels `dx`, `dy` (rounded), kept inside content `width` × `height`.
    pub fn moved(&self, dx: f32, dy: f32, width: usize, height: usize) -> Mask {
        let shift = |at: usize, by: f32, room: usize| (at as f32 + by.round()).clamp(0.0, room as f32) as usize;
        let x = shift(self.x, dx, width.saturating_sub(self.width));
        let y = shift(self.y, dy, height.saturating_sub(self.height));
        Mask { x, y, ..self.clone() }
    }

    /// Without its noise: parts of fewer than [`NOISE`] pixels go, as do burrs on its edge
    /// (what a 3 × 3 opening takes off, in pieces of fewer than [`NOISE`] pixels: a long thin
    /// part stays), and holes of fewer than [`NOISE`] pixels are filled. With how many pixels
    /// changed; `None` when none would, or nothing would be left.
    pub fn without_noise(&self) -> Option<(Mask, usize)> {
        // A pixel of margin all round: the opening treats it as unset.
        let (width, height) = (self.width + 2, self.height + 2);
        let mut full = vec![0u8; width * height];
        for (row, line) in self.data.chunks_exact(self.width.max(1)).enumerate() {
            for (column, pixel) in line.iter().enumerate() {
                full[(row + 1) * width + column + 1] = u8::from(*pixel != 0);
            }
        }
        let opened = pass(&pass(&full, width, height, 1, true), width, height, 1, false);
        let burrs: Vec<u8> =
            full.iter().zip(&opened).map(|(pixel, kept)| u8::from(*pixel != 0 && *kept == 0)).collect();
        let small = |part: &Vec<usize>| part.len() < NOISE;
        let burrs = components(&burrs, width, height, 1, true);
        set_parts(&mut full, burrs.iter().filter(|part| small(part)), 0);
        let specks = components(&full, width, height, 1, true);
        set_parts(&mut full, specks.iter().filter(|part| small(part)), 0);
        let holes = components(&full, width, height, 0, false);
        set_parts(&mut full, holes.iter().filter(|part| small(part)), 1);
        let changed = (0..self.height)
            .flat_map(|row| (0..self.width).map(move |column| (row, column)))
            .filter(|(row, column)| {
                (self.data[row * self.width + column] != 0) != (full[(row + 1) * width + column + 1] != 0)
            })
            .count();
        let kept = Mask::crop(&Raster::from_data(width, height, full)?)?;
        // The margin is never set, so the crop starts at 1 or more.
        let mask = Mask { x: self.x + kept.x - 1, y: self.y + kept.y - 1, ..kept };
        (changed > 0).then_some((mask, changed))
    }

    /// The outlines of its parts (content units, along the pixels' corners), simplified within
    /// half a pixel.
    pub fn outline(&self) -> Vec<Vec<Pos2>> {
        let offset = Vec2::new(self.x as f32, self.y as f32);
        let Some(raster) = Raster::from_data(self.width, self.height, self.data.clone()) else { return Vec::new() };
        outer_contours(&raster)
            .iter()
            .map(|ring| simplify_ring(ring, 0.5).into_iter().map(|point| point + offset).collect())
            .collect()
    }
}

/// Set every pixel of `parts` in `full` to `value`.
fn set_parts<'a>(full: &mut [u8], parts: impl Iterator<Item = &'a Vec<usize>>, value: u8) {
    for index in parts.flatten() {
        if let Some(pixel) = full.get_mut(*index) {
            *pixel = value;
        }
    }
}

/// Tidy a layer drawn with brushes and shapes, as `cleaning` says: gaps closed, specks dropped,
/// small holes filled. It ends 0 / 1.
pub fn clean(full: &mut Raster, cleaning: Cleaning) {
    for pixel in full.data_mut() {
        *pixel = u8::from(*pixel != 0);
    }
    close_gaps(full, cleaning.close_radius);
    remove_specks(full, cleaning.speck_share);
    fill_holes(full, cleaning.hole_share);
}

/// Morphological closing with a square of side `2 × radius + 1` (dilate, then erode; outside
/// the raster is unset), which only ever adds: what it would take off at the raster's edge is
/// kept, so a mask grows neither onto the edge nor away from it. Set pixels become 1.
pub fn close_gaps(full: &mut Raster, radius: usize) {
    let (width, height) = (full.width(), full.height());
    let dilated = pass(full.data(), width, height, radius, false);
    let closed = pass(&dilated, width, height, radius, true);
    for (pixel, closed) in full.data_mut().iter_mut().zip(closed) {
        *pixel = u8::from(*pixel != 0) | closed;
    }
}

/// Unset the parts (8-connected) smaller than `share` of the largest one.
pub fn remove_specks(full: &mut Raster, share: f64) {
    let (width, height) = (full.width(), full.height());
    let parts = components(&binary(full.data()), width, height, 1, true);
    let largest = parts.iter().map(Vec::len).max().unwrap_or(0) as f64;
    set_parts(full.data_mut(), parts.iter().filter(|part| (part.len() as f64) < largest * share), 0);
}

/// Set the holes (4-connected unset parts that do not reach the raster's edge) smaller than
/// `share` of the mask's set pixels, to 1.
pub fn fill_holes(full: &mut Raster, share: f64) {
    let (width, height) = (full.width(), full.height());
    let area = full.count_set() as f64;
    let holes = components(&binary(full.data()), width, height, 0, false);
    let inside = |hole: &&Vec<usize>| {
        hole.iter().all(|index| {
            let (x, y) = (index % width, index / width);
            x > 0 && y > 0 && x + 1 < width && y + 1 < height
        })
    };
    set_parts(full.data_mut(), holes.iter().filter(inside).filter(|hole| (hole.len() as f64) < area * share), 1);
}

/// 1 where `data` is set, else 0.
fn binary(data: &[u8]) -> Vec<u8> {
    data.iter().map(|pixel| u8::from(*pixel != 0)).collect()
}

/// One separable pass of a square window: a pixel is set when any (dilate) or every (erode)
/// pixel within `radius` along rows, then columns, is.
fn pass(full: &[u8], width: usize, height: usize, radius: usize, erode: bool) -> Vec<u8> {
    let run = |line: &[u8]| -> Vec<u8> {
        let length = line.len();
        let mut sums = vec![0usize; length + 1];
        for (index, pixel) in line.iter().enumerate() {
            sums[index + 1] = sums[index] + usize::from(*pixel != 0);
        }
        (0..length)
            .map(|index| {
                let (low, high) = (index.saturating_sub(radius), (index + radius + 1).min(length));
                let set = sums[high] - sums[low];
                u8::from(if erode { set == 2 * radius + 1 } else { set > 0 })
            })
            .collect()
    };
    let mut rows = vec![0u8; full.len()];
    for (target, line) in rows.chunks_exact_mut(width.max(1)).zip(full.chunks_exact(width.max(1))) {
        target.copy_from_slice(&run(line));
    }
    let mut out = vec![0u8; full.len()];
    for column in 0..width {
        let line: Vec<u8> = (0..height).map(|row| rows[row * width + column]).collect();
        for (row, pixel) in run(&line).into_iter().enumerate() {
            out[row * width + column] = pixel;
        }
    }
    out
}

/// The neighbours of a pixel: the four beside it, then the four on its diagonals.
const NEIGHBOURS: [(i64, i64); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];

/// The connected parts of the pixels equal to `value` (8-connected when `diagonal`, else
/// 4-connected), each as its indices.
fn components(full: &[u8], width: usize, height: usize, value: u8, diagonal: bool) -> Vec<Vec<usize>> {
    let mut seen = vec![false; full.len()];
    let mut parts = Vec::new();
    let mut stack = Vec::new();
    let reach = if diagonal { 8 } else { 4 };
    for start in 0..full.len() {
        if seen[start] || full[start] != value {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let mut part = Vec::new();
        while let Some(at) = stack.pop() {
            part.push(at);
            let (x, y) = ((at % width) as i64, (at / width) as i64);
            for (dx, dy) in NEIGHBOURS.into_iter().take(reach) {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= width as i64 || ny >= height as i64 {
                    continue;
                }
                let next = ny as usize * width + nx as usize;
                if !seen[next] && full[next] == value {
                    seen[next] = true;
                    stack.push(next);
                }
            }
        }
        parts.push(part);
    }
    parts
}

/// The outer boundary of every 8-connected region of set pixels, as rings along the pixels'
/// corners (clockwise on screen, y down), largest region first. Holes are not traced: a ring
/// around a hole fills it.
///
/// A region's ring filled back with [`crate::geometry::fill_polygon`] gives the region with
/// its holes filled.
pub fn outer_contours(full: &Raster) -> Vec<Vec<Pos2>> {
    let (width, height) = (full.width(), full.height());
    let parts = components(&binary(full.data()), width, height, 1, true);
    let mut member = vec![false; width * height];
    let mut found: Vec<(usize, Vec<Pos2>)> = Vec::with_capacity(parts.len());
    for part in parts {
        part.iter().for_each(|index| member[*index] = true);
        // The first pixel in row-major order lies on the outer boundary.
        let start = part.iter().copied().min().unwrap_or(0);
        let inside = |x: i64, y: i64| {
            x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height && member[y as usize * width + x as usize]
        };
        let ring = trace((start % width) as i64, (start / width) as i64, &inside);
        part.iter().for_each(|index| member[*index] = false);
        found.push((part.len(), ring));
    }
    found.sort_by_key(|(size, _)| std::cmp::Reverse(*size));
    found.into_iter().map(|(_, ring)| ring).collect()
}

/// Walk a region's boundary along the pixels' corners, from the top-left corner of its first
/// pixel `(x, y)` heading right, keeping the region on the right; collinear corners dropped.
fn trace(x: i64, y: i64, inside: &impl Fn(i64, i64) -> bool) -> Vec<Pos2> {
    // Directions: 0 right, 1 down, 2 left, 3 up (screen coordinates).
    const STEP: [(i64, i64); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    // The pixels on the right and on the left of an edge leaving corner (cx, cy) heading d.
    let right = |cx: i64, cy: i64, d: usize| [(cx, cy), (cx - 1, cy), (cx - 1, cy - 1), (cx, cy - 1)][d % 4];
    let left = |cx: i64, cy: i64, d: usize| [(cx, cy - 1), (cx, cy), (cx - 1, cy), (cx - 1, cy - 1)][d % 4];
    let start = (x, y);
    let (mut cx, mut cy, mut direction) = (x, y, 0usize);
    let mut corners: Vec<(i64, i64)> = vec![start];
    let limit = 4 * 1024 * 1024usize;
    for _ in 0..limit {
        cx += STEP[direction].0;
        cy += STEP[direction].1;
        if (cx, cy) == start {
            break;
        }
        // Prefer turning left, then straight, then right.
        let next = [(direction + 3) % 4, direction, (direction + 1) % 4, (direction + 2) % 4]
            .into_iter()
            .find(|&d| {
                let ((rx, ry), (lx, ly)) = (right(cx, cy, d), left(cx, cy, d));
                inside(rx, ry) && !inside(lx, ly)
            })
            .unwrap_or(direction);
        if next != direction {
            corners.push((cx, cy));
        }
        direction = next;
    }
    corners.into_iter().map(|(cx, cy)| Pos2::new(cx as f32, cy as f32)).collect()
}

/// A closed ring with fewer vertices: no vertex left out lies farther than `tolerance` from
/// the outline that remains (Douglas–Peucker, split at the vertex farthest from the first).
/// Fewer than four vertices stay as they are.
pub fn simplify_ring(ring: &[Pos2], tolerance: f32) -> Vec<Pos2> {
    if ring.len() < 4 {
        return ring.to_vec();
    }
    let far =
        (1..ring.len()).max_by(|a, b| ring[0].distance(ring[*a]).total_cmp(&ring[0].distance(ring[*b]))).unwrap_or(1);
    let mut keep = vec![false; ring.len()];
    keep[0] = true;
    keep[far] = true;
    // The first vertex closes the second half.
    let closed: Vec<Pos2> = ring.iter().copied().chain(std::iter::once(ring[0])).collect();
    let mut spans = vec![(0, far), (far, ring.len())];
    while let Some((start, end)) = spans.pop() {
        let (a, b) = (closed[start], closed[end]);
        let off = |p: Pos2| off_line(a, b, p);
        let farthest = (start + 1..end).max_by(|x, y| off(closed[*x]).total_cmp(&off(closed[*y])));
        if let Some(index) = farthest.filter(|index| off(closed[*index]) > tolerance) {
            keep[index] = true;
            spans.push((start, index));
            spans.push((index, end));
        }
    }
    ring.iter().zip(keep).filter(|(_, kept)| *kept).map(|(point, _)| *point).collect()
}

/// How far `p` is from the line through `a` and `b` (from `a`, when they are one point).
fn off_line(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    let length = a.distance(b);
    if length == 0.0 { a.distance(p) } else { ((b.x - a.x) * (a.y - p.y) - (a.x - p.x) * (b.y - a.y)).abs() / length }
}

#[cfg(test)]
mod tests;
