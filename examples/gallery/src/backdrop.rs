//! What stands in for the desktop behind a glass window in the gallery: a window drawn here
//! (and every PNG, drawn off screen) has no desktop showing through it, so soft blobs of the
//! palette's colours over a gradient show what the translucent grounds let through. Each blob
//! fades out to its edge, as a blurred desktop would, so no page shows a hard band or rim
//! through the glass. Only the gallery paints it; a program's glass window shows the system's
//! material.

use egui::epaint::Mesh;
use egui::{Color32, Painter, Pos2, Rect};
use trellis::egui::look::{self as tokens, Palette};

/// How far each corner of the gradient moves from the page's colour to its own.
const GRADIENT: f32 = 0.55;
/// How far each blob's centre moves from the page's colour to its own; its edge fades out.
const BLOB: f32 = 0.8;
/// The segments of a blob's rim: enough that its fade reads as round.
const BLOB_SEGMENTS: usize = 48;

/// A blob: its centre as a share of the backdrop's width and height, its radius as a share of
/// the backdrop's width, and which of the palette's colours it takes. The text's colour among
/// them is the worst ground for text over the glass, kept soft and to one side.
const BLOBS: [(f32, f32, f32, Ink); 6] = [
    (0.18, 0.12, 0.22, Ink::Accent),
    (0.78, 0.22, 0.18, Ink::Warning),
    (0.42, 0.55, 0.24, Ink::Success),
    (0.88, 0.72, 0.2, Ink::Danger),
    (0.12, 0.86, 0.18, Ink::Accent),
    (0.66, 0.42, 0.16, Ink::Text),
];

/// A colour of the palette a part of the backdrop takes.
#[derive(Clone, Copy)]
enum Ink {
    Accent,
    Warning,
    Success,
    Danger,
    Text,
}

impl Ink {
    fn of(self, palette: &Palette) -> egui::Color32 {
        match self {
            Ink::Accent => palette.accent_ink,
            Ink::Warning => palette.warning,
            Ink::Success => palette.success,
            Ink::Danger => palette.danger,
            Ink::Text => palette.text,
        }
    }
}

/// Paint the backdrop over `rect` in `palette`'s colours.
pub fn paint(painter: &Painter, rect: Rect, palette: &Palette) {
    let ground = tokens::opaque(palette.page);
    let towards = |ink: Ink, amount: f32| tokens::mix(ground, ink.of(palette), amount);
    let mut mesh = Mesh::default();
    for (corner, ink) in [
        (rect.left_top(), Ink::Accent),
        (rect.right_top(), Ink::Warning),
        (rect.right_bottom(), Ink::Success),
        (rect.left_bottom(), Ink::Danger),
    ] {
        mesh.colored_vertex(corner, towards(ink, GRADIENT));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
    for (x, y, radius, ink) in BLOBS {
        let centre = Pos2::new(rect.left() + rect.width() * x, rect.top() + rect.height() * y);
        painter.add(soft_blob(centre, rect.width() * radius, towards(ink, BLOB)));
    }
}

/// A disc of `colour` at its centre fading to nothing at `radius`: a fan of triangles whose
/// rim is transparent.
fn soft_blob(centre: Pos2, radius: f32, colour: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, colour);
    for step in 0..BLOB_SEGMENTS {
        let angle = std::f32::consts::TAU * step as f32 / BLOB_SEGMENTS as f32;
        mesh.colored_vertex(centre + radius * egui::Vec2::angled(angle), Color32::TRANSPARENT);
    }
    for step in 0..BLOB_SEGMENTS as u32 {
        mesh.add_triangle(0, 1 + step, 1 + (step + 1) % BLOB_SEGMENTS as u32);
    }
    mesh
}
