//! The pages as PNG files, drawn without a window: each page in the themes asked for (light
//! and dark unless told otherwise), through egui_kittest's wgpu renderer (any adapter wgpu finds, a software one included), as
//! tall as the page so nothing is cut off. The live page's cube is rendered on the same
//! device, so it is drawn with wgpu in the PNG too.

use std::path::Path;

use egui::Vec2;
use egui_kittest::Harness;

use trellis::egui::look::Look;

use crate::app::Gallery;
use crate::sections::Section;

/// A PNG's width in points.
const WIDTH: f32 = 1280.0;
/// The height a page is first laid out in, to learn how tall it is.
const FIRST_HEIGHT: f32 = 4000.0;
/// A PNG's least height: room for a dialog over a short page.
const LEAST_HEIGHT: f32 = 900.0;
/// Room under a page's last line.
const FOOT: f32 = 24.0;
/// Pixels per point: sharp enough to review the icons' strokes.
const PIXELS_PER_POINT: f32 = 2.0;
/// The tallest texture wgpu promises on every adapter, in pixels: a taller page is drawn at
/// fewer pixels per point.
const MOST_PIXELS: f32 = 8192.0;
/// Frames drawn before reading the page's height, and again before rendering: enough for the
/// fonts and the icons to load and the layout to settle.
const FRAMES: usize = 8;

/// A theme a page is drawn in: its name in the files' names, its look, and light or dark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Variant {
    /// Its name in the files' names (`glass-dark`).
    pub name: &'static str,
    /// Its material and contrast.
    pub look: Look,
    /// egui's light or dark theme.
    pub theme: egui::Theme,
}

/// Every theme a page can be drawn in, in the order they are written.
pub const VARIANTS: [Variant; 6] = [
    Variant { name: "light", look: Look::STANDARD, theme: egui::Theme::Light },
    Variant { name: "dark", look: Look::STANDARD, theme: egui::Theme::Dark },
    Variant { name: "glass-light", look: Look::GLASS, theme: egui::Theme::Light },
    Variant { name: "glass-dark", look: Look::GLASS, theme: egui::Theme::Dark },
    Variant { name: "contrast-light", look: Look::HIGH_CONTRAST, theme: egui::Theme::Light },
    Variant { name: "contrast-dark", look: Look::HIGH_CONTRAST, theme: egui::Theme::Dark },
];

/// The themes drawn unless others are asked for: light and dark.
pub const DEFAULT_THEMES: &str = "light,dark";

/// The themes `asked` names: `all`, or names of [`VARIANTS`] separated by commas.
pub fn variants(asked: &str) -> Result<Vec<Variant>, String> {
    if asked == "all" {
        return Ok(VARIANTS.to_vec());
    }
    asked
        .split(',')
        .map(|name| {
            VARIANTS.iter().find(|variant| variant.name == name.trim()).copied().ok_or_else(|| {
                let names: Vec<&str> = VARIANTS.iter().map(|variant| variant.name).collect();
                format!("no theme named {name}; the themes are all, {}", names.join(", "))
            })
        })
        .collect()
}

/// Write every page (or the one named `only`) in each of `themes` into `folder` as
/// `<nn>-<page>-<theme>.png`; how many files were written.
pub fn write_all(folder: &Path, only: Option<&str>, themes: &[Variant]) -> Result<usize, String> {
    let pages: Vec<(usize, Section)> = Section::ALL
        .into_iter()
        .enumerate()
        .filter(|(_, section)| only.is_none_or(|name| name == section.name()))
        .collect();
    if pages.is_empty() {
        let names: Vec<&str> = Section::ALL.iter().map(|section| section.name()).collect();
        return Err(format!("no page named {}; the pages are {}", only.unwrap_or_default(), names.join(", ")));
    }
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut written = 0;
    for variant in themes {
        for (at, section) in &pages {
            let image = shot(*section, variant)?;
            let file = folder.join(format!("{:02}-{}-{}.png", at + 1, section.name(), variant.name));
            image.save(&file).map_err(|error| format!("{}: {error}", file.display()))?;
            written += 1;
        }
    }
    Ok(written)
}

/// `section` drawn in `variant`, as tall as it is.
fn shot(section: Section, variant: &Variant) -> Result<image::RgbaImage, String> {
    // One render state for egui's renderer and the live page's GPU scene, so the scene's
    // target is registered where the page is drawn.
    let render_state = egui_kittest::wgpu::create_render_state(
        egui_kittest::wgpu::default_wgpu_setup(),
        eframe::egui_wgpu::RendererOptions::PREDICTABLE,
    );
    let gallery = Gallery::for_shot(section, variant.look).with_render_state(Some(render_state.clone()));
    let mut harness = Harness::builder()
        .with_size(Vec2::new(WIDTH, FIRST_HEIGHT))
        .with_pixels_per_point(PIXELS_PER_POINT)
        .with_theme(variant.theme)
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::from_render_state(render_state))
        .build_ui_state(|ui, gallery: &mut Gallery| gallery.ui(ui), gallery);
    harness.run_steps(FRAMES);
    let height = (harness.state().bottom + FOOT).max(LEAST_HEIGHT);
    let scale = PIXELS_PER_POINT.min(MOST_PIXELS / height);
    if scale != harness.ctx.pixels_per_point() {
        // A page taller than MOST_PIXELS at PIXELS_PER_POINT: the new scale takes a frame to
        // apply, and a size set before it would be rescaled with the window's pixels kept.
        harness.set_pixels_per_point(scale);
        harness.step();
    }
    harness.set_size(Vec2::new(WIDTH, height));
    // Windows were placed for the first, taller size: forget where, so each is placed again
    // for the page's own height.
    harness.ctx.memory_mut(|memory| memory.reset_areas());
    harness.run_steps(FRAMES);
    harness.render().map_err(|error| format!("{}: {error}", section.name()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `all` is the six themes, the default light and dark, names are read between commas,
    /// and an unknown one is refused with the names there are.
    #[test]
    fn themes_are_read_from_their_names() {
        assert_eq!(variants("all").map(|found| found.len()), Ok(6));
        let default: Vec<&str> = variants(DEFAULT_THEMES).unwrap_or_default().iter().map(|v| v.name).collect();
        assert_eq!(default, ["light", "dark"]);
        let named = variants("glass-dark, contrast-light").unwrap_or_default();
        assert_eq!(named, [VARIANTS[3], VARIANTS[4]]);
        assert!(variants("sepia").is_err_and(|problem| problem.contains("contrast-dark")));
    }
}
