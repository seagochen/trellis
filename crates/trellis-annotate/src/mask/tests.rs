use egui::{Pos2, Rect, pos2, vec2};

use super::*;
use crate::geometry::{area, fill_polygon};

/// A raster from rows of `#` (set) and `.`.
fn picture(rows: &[&str]) -> Raster {
    let data = rows.iter().flat_map(|row| row.bytes().map(|byte| u8::from(byte == b'#'))).collect();
    Raster::from_data(rows[0].len(), rows.len(), data).unwrap()
}

fn drawn(raster: &Raster) -> Vec<String> {
    raster
        .data()
        .chunks(raster.width())
        .map(|row| row.iter().map(|pixel| if *pixel != 0 { '#' } else { '.' }).collect())
        .collect()
}

/// `rings` filled back into a raster the size of `like`.
fn filled(rings: &[Vec<Pos2>], like: &Raster) -> Raster {
    let mut back = Raster::new(like.width(), like.height(), 0);
    for ring in rings {
        fill_polygon(back.data_mut(), like.width(), like.height(), ring, 1);
    }
    back
}

#[test]
fn a_mask_is_its_set_pixels_cropped_and_painted_back_where_it_was() {
    let full = picture(&["......", "..##..", "..#...", "......"]);
    let mask = Mask::crop(&full).unwrap();
    assert_eq!((mask.x, mask.y, mask.width, mask.height, mask.pixels()), (2, 1, 2, 2, 3));
    assert_eq!(mask.pixel_rect(), PixelRect::new(2, 1, 4, 3));
    assert!(mask.get(3, 1) && !mask.get(3, 2) && !mask.get(0, 0));
    assert!(mask.contains(pos2(2.5, 2.9)) && !mask.contains(pos2(3.5, 2.5)) && !mask.contains(pos2(-1.0, 1.0)));
    assert_eq!(mask.full(6, 4), full);
    assert_eq!(Mask::crop(&Raster::new(2, 2, 0)), None);
    assert_eq!(mask.moved(10.0, -5.0, 6, 4).rect(), Rect::from_min_size(pos2(4.0, 0.0), vec2(2.0, 2.0)), "kept inside");
}

#[test]
fn the_eraser_takes_pixels_out() {
    let mut mask = Mask::crop(&picture(&["####", "####"])).unwrap();
    assert!(!mask.erase_circle(pos2(20.0, 20.0), 1.0));
    assert!(mask.touches_circle(pos2(0.5, 0.5), 0.6));
    assert!(mask.erase_circle(pos2(0.5, 0.5), 0.6));
    assert_eq!(mask.pixels(), 7);
    assert!(!mask.touches_circle(pos2(0.5, 0.5), 0.6));
}

#[test]
fn noise_goes_specks_burrs_and_pinholes_and_thin_parts_stay() {
    let full = picture(&[
        "..............", ".#....######..", "......######..", "......###.##..", "......######..", "....########..",
        "......######..", "......#######.", "......#.......", "......#.......", "......#.......", "......#.......",
        "..............",
    ]);
    let mask = Mask { x: 10, y: 20, ..Mask::crop(&full).unwrap() };
    let (clean, changed) = mask.without_noise().unwrap();
    // The speck, the 2-pixel burr on the left, the 1-pixel one on the right and the pinhole;
    // the 4-pixel tail stays.
    assert_eq!(changed, 5);
    assert_eq!((clean.x, clean.y), (mask.x + 5, mask.y));
    let back = clean.full(40, 50);
    let shown: Vec<String> = (clean.y..clean.y + clean.height)
        .map(|y| (clean.x..clean.x + clean.width).map(|x| if back.get(x, y) == Some(1) { '#' } else { '.' }).collect())
        .collect();
    assert_eq!(
        shown,
        ["######", "######", "######", "######", "######", "######", "######", "#.....", "#.....", "#.....", "#....."]
    );
    assert_eq!(clean.without_noise(), None, "nothing more to take");
    assert_eq!(Mask::crop(&picture(&["##", ".."])).unwrap().without_noise(), None, "nothing would be left");
}

#[test]
fn cleaning_closes_gaps_drops_specks_and_fills_small_holes() {
    // Two strokes 2 pixels apart, a speck far off, and a 1-pixel hole.
    let empty = ".".repeat(34);
    let stroke = "....#########..##########.........";
    let mut full = picture(&[
        &empty,
        &empty,
        &empty,
        stroke,
        stroke,
        "....####.####..##########.........",
        stroke,
        "....#########..##########......#..",
        &empty,
        &empty,
        &empty,
    ]);
    clean(&mut full, Cleaning::default());
    let joined = "....#####################.........";
    assert_eq!(drawn(&full), [&empty, &empty, &empty, joined, joined, joined, joined, joined, &empty, &empty, &empty]);
}

#[test]
fn each_cleaning_step_does_its_one_thing() {
    let mut gaps = picture(&[".....", "##.##", "##.##", "....."]);
    close_gaps(&mut gaps, 1);
    assert_eq!(drawn(&gaps), [".....", "#####", "#####", "....."], "a 1-pixel gap closed, nothing grown");
    let mut specks = picture(&["####.#", "####.."]);
    remove_specks(&mut specks, 0.5);
    assert_eq!(drawn(&specks), ["####..", "####.."], "a part under half the largest goes");
    let mut holes = picture(&["#####", "#.#.#", "#####", "#...#", "#####"]);
    fill_holes(&mut holes, 0.1);
    assert_eq!(
        drawn(&holes),
        ["#####", "#####", "#####", "#...#", "#####"],
        "1-pixel holes filled, the 3-pixel one kept"
    );
}

#[test]
fn a_mask_on_the_edge_neither_grows_nor_shrinks() {
    let mut full = picture(&["....", ".###", ".###", "...."]);
    let before = full.clone();
    clean(&mut full, Cleaning::default());
    assert_eq!(full, before);
}

#[test]
fn a_big_hole_cut_on_purpose_stays() {
    let mut rows = vec!["#".repeat(20); 20];
    for row in rows.iter_mut().take(15).skip(5) {
        *row = format!("{}{}{}", "#".repeat(5), ".".repeat(10), "#".repeat(5));
    }
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut full = picture(&rows);
    let before = full.clone();
    clean(&mut full, Cleaning::default());
    assert_eq!(full, before, "a 10x10 hole in a 20x20 mask is a quarter of it");
}

#[test]
fn contours_trace_regions_that_fill_back() {
    // Two parts: an L and a single pixel.
    let raster = picture(&["##...", "#...#", "###.."]);
    let rings = outer_contours(&raster);
    assert_eq!(rings.len(), 2);
    let l = [(0, 0), (2, 0), (2, 1), (1, 1), (1, 2), (3, 2), (3, 3), (0, 3)];
    assert_eq!(rings[0], l.map(|(x, y)| pos2(x as f32, y as f32)));
    assert_eq!(rings[1], [pos2(4.0, 1.0), pos2(5.0, 1.0), pos2(5.0, 2.0), pos2(4.0, 2.0)], "a single pixel");
    assert_eq!(filled(&rings, &raster), raster);
    assert_eq!(area(&rings[0]), 6.0);
}

#[test]
fn a_ring_around_a_hole_fills_it() {
    let raster = picture(&["###", "#.#", "###"]);
    let rings = outer_contours(&raster);
    assert_eq!(rings, [vec![pos2(0.0, 0.0), pos2(3.0, 0.0), pos2(3.0, 3.0), pos2(0.0, 3.0)]]);
    assert_eq!(filled(&rings, &raster).count_set(), 9, "the hole is filled");
}

#[test]
fn parts_on_the_edge_and_touching_corners_are_traced() {
    // A part filling the raster's edge row, and two pixels joined at a corner (8-connected).
    let raster = picture(&["#####", ".....", ".#...", "..#..", "....."]);
    let rings = outer_contours(&raster);
    assert_eq!(rings.len(), 2, "{rings:?}");
    assert_eq!(rings[0], [pos2(0.0, 0.0), pos2(5.0, 0.0), pos2(5.0, 1.0), pos2(0.0, 1.0)], "along the edge");
    assert_eq!(filled(&rings, &raster), raster);
    assert!(outer_contours(&Raster::new(3, 3, 0)).is_empty());
    let whole = outer_contours(&Raster::new(3, 2, 1));
    assert_eq!(whole, [vec![pos2(0.0, 0.0), pos2(3.0, 0.0), pos2(3.0, 2.0), pos2(0.0, 2.0)]], "the whole raster");
}

#[test]
fn simplifying_a_ring_keeps_its_corners_within_the_tolerance() {
    // A square traced at every pixel corner along its edges, one dent.
    let mut ring: Vec<Pos2> = (0..10).map(|x| pos2(x as f32, 0.0)).collect();
    ring.extend((0..10).map(|y| pos2(10.0, y as f32)));
    ring.extend((0..10).map(|x| pos2((10 - x) as f32, 10.0)));
    ring.extend((0..10).map(|y| pos2(0.0, (10 - y) as f32)));
    ring[25] = pos2(5.0, 10.4);
    assert_eq!(simplify_ring(&ring, 0.5), [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)]);
    assert!(simplify_ring(&ring, 0.3).contains(&pos2(5.0, 10.4)), "a dent over the tolerance stays");
    assert_eq!(simplify_ring(&ring[..3], 5.0), ring[..3].to_vec());
    // A mask's outline: traced, simplified, placed where the mask is.
    let mask = Mask { x: 7, y: 3, ..Mask::crop(&picture(&["###", "###"])).unwrap() };
    assert_eq!(mask.outline(), [vec![pos2(7.0, 3.0), pos2(10.0, 3.0), pos2(10.0, 5.0), pos2(7.0, 5.0)]]);
}
