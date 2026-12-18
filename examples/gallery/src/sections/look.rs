//! The look: the palette's every slot, every theme's palette side by side, the tones, the line
//! widths, the type scale, the spacing scale, the radii and the heights, read from
//! `trellis::egui::look` as the theme shown has them.

use egui::{Color32, RichText, Sense, StrokeKind, Ui, Vec2};
use trellis::egui::controls::tag_frame;
use trellis::egui::look::{self as tokens, Look, Palette, Tone};

use super::{caption, group};

/// A swatch's size: its colour over its name and value.
const SWATCH: Vec2 = Vec2::new(148.0, 64.0);
/// The height of a swatch's colour.
const SWATCH_COLOUR: f32 = 32.0;

/// Every slot of `palette` with its name.
fn slots(palette: &Palette) -> [(&'static str, Color32); 30] {
    [
        ("page", palette.page),
        ("surface", palette.surface),
        ("muted", palette.muted),
        ("border", palette.border),
        ("border_strong", palette.border_strong),
        ("text", palette.text),
        ("text_muted", palette.text_muted),
        ("accent", palette.accent),
        ("accent_hover", palette.accent_hover),
        ("accent_soft", palette.accent_soft),
        ("on_accent", palette.on_accent),
        ("accent_solid", palette.accent_solid),
        ("on_accent_solid", palette.on_accent_solid),
        ("danger", palette.danger),
        ("danger_soft", palette.danger_soft),
        ("on_danger", palette.on_danger),
        ("success", palette.success),
        ("success_solid", palette.success_solid),
        ("on_success", palette.on_success),
        ("success_soft", palette.success_soft),
        ("warning", palette.warning),
        ("warning_solid", palette.warning_solid),
        ("on_warning", palette.on_warning),
        ("warning_soft", palette.warning_soft),
        ("overlay_neutral", palette.overlay_neutral),
        ("on_overlay_neutral", palette.on_overlay_neutral),
        ("info_ink", palette.info_ink),
        ("canvas", palette.canvas),
        ("log", palette.log),
        ("log_ink", palette.log_ink),
    ]
}

/// A small swatch's side, in the row of every theme's palette.
const CHIP: f32 = 22.0;
/// The width of a theme's name before its row of small swatches.
const THEME_NAME_WIDTH: f32 = 170.0;

/// Every theme's palette, a row each: its name, then a small swatch per slot. Each swatch lies
/// over white on its left half and black on its right, so a glass ground shows through.
fn every_palette(ui: &mut Ui, shown: &Palette) {
    let (white, black) = (tokens::HIGH_CONTRAST_LIGHT.page, tokens::HIGH_CONTRAST_DARK.page);
    for look in Look::ALL {
        for dark in [false, true] {
            let palette = look.palette(dark);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::SPACE_XXS;
                let name = crate::app::theme_name(&palette);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(THEME_NAME_WIDTH, CHIP), Sense::hover());
                let font = egui::FontId::proportional(tokens::SMALL_SIZE);
                ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, name, font, shown.text);
                for (slot, colour) in slots(&palette) {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(CHIP), Sense::hover());
                    let (left, right) = rect.split_left_right_at_fraction(0.5);
                    ui.painter().rect_filled(left, 0.0, white);
                    ui.painter().rect_filled(right, 0.0, black);
                    ui.painter().rect_filled(rect, 0.0, colour);
                    ui.painter().rect_stroke(rect, 0.0, shown.line(shown.border), StrokeKind::Inside);
                    response.on_hover_text(format!("{slot} {}", hex(colour)));
                }
            });
        }
    }
}

/// The line widths of the theme shown: a border, the focus ring, side by side.
fn lines(ui: &mut Ui, palette: &Palette) {
    ui.horizontal(|ui| {
        for (name, width) in [("line_width", palette.line_width()), ("focus_width", palette.focus_width())] {
            ui.vertical(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(tokens::SPACE_XXL * 3.0, tokens::CONTROL_HEIGHT), Sense::hover());
                ui.painter().rect_filled(rect, tokens::RADIUS, palette.surface);
                if name == "focus_width" {
                    tokens::paint_focus_ring(ui.painter(), rect, palette);
                } else {
                    ui.painter().rect_stroke(
                        rect,
                        tokens::RADIUS,
                        palette.line(palette.border_strong),
                        StrokeKind::Inside,
                    );
                }
                caption(ui, &format!("{name} {width}"));
            });
            ui.add_space(tokens::SPACE_L);
        }
    });
}

/// The pairs of text and fill the palette promises to read (4.5:1, or 3:1 for large text).
fn pairs(palette: &Palette) -> [(&'static str, Color32, Color32); 10] {
    [
        ("text on page", palette.text, palette.page),
        ("text_muted on page", palette.text_muted, palette.page),
        ("text on surface", palette.text, palette.surface),
        ("on_accent on accent", palette.on_accent, palette.accent),
        ("on_accent_solid", palette.on_accent_solid, palette.accent_solid),
        ("on_danger on danger", palette.on_danger, palette.danger),
        ("on_success", palette.on_success, palette.success_solid),
        ("on_warning", palette.on_warning, palette.warning_solid),
        ("on_overlay_neutral", palette.on_overlay_neutral, palette.overlay_neutral),
        ("log_ink on log", palette.log_ink, palette.log),
    ]
}

/// The type scale's sizes with their names.
const SIZES: [(&str, f32); 8] = [
    ("TITLE_SIZE", tokens::TITLE_SIZE),
    ("HEADLINE_SIZE", tokens::HEADLINE_SIZE),
    ("SECTION_SIZE", tokens::SECTION_SIZE),
    ("BODY_SIZE", tokens::BODY_SIZE),
    ("SMALL_SIZE", tokens::SMALL_SIZE),
    ("LABEL_SIZE", tokens::LABEL_SIZE),
    ("OVERLAY_SIZE", tokens::OVERLAY_SIZE),
    ("CODE_SIZE", tokens::CODE_SIZE),
];

/// The spacing scale's steps with their names.
const SPACES: [(&str, f32); 7] = [
    ("SPACE_XXS", tokens::SPACE_XXS),
    ("SPACE_XS", tokens::SPACE_XS),
    ("SPACE_S", tokens::SPACE_S),
    ("SPACE_M", tokens::SPACE_M),
    ("SPACE_L", tokens::SPACE_L),
    ("SPACE_XL", tokens::SPACE_XL),
    ("SPACE_XXL", tokens::SPACE_XXL),
];

/// The heights every bar and control has, with their names.
const HEIGHTS: [(&str, f32); 6] = [
    ("TITLE_BAR_HEIGHT", tokens::TITLE_BAR_HEIGHT),
    ("NAV_ROW_HEIGHT", tokens::NAV_ROW_HEIGHT),
    ("CONTROL_HEIGHT", tokens::CONTROL_HEIGHT),
    ("ROW_HEIGHT", tokens::ROW_HEIGHT),
    ("STATUS_BAR_HEIGHT", tokens::STATUS_BAR_HEIGHT),
    ("DISMISS_SIZE", tokens::DISMISS_SIZE),
];

/// `colour` as `#RRGGBB`, with its alpha when not opaque.
fn hex(colour: Color32) -> String {
    let [r, g, b, a] = colour.to_srgba_unmultiplied();
    if a == u8::MAX { format!("#{r:02X}{g:02X}{b:02X}") } else { format!("#{r:02X}{g:02X}{b:02X} · {a}") }
}

/// One slot's swatch: its colour on the page, its name and value under it.
fn swatch(ui: &mut Ui, name: &str, colour: Color32, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(SWATCH, Sense::hover());
    let colour_rect = rect.with_max_y(rect.top() + SWATCH_COLOUR);
    let painter = ui.painter();
    painter.rect_filled(colour_rect, tokens::RADIUS_SMALL, colour);
    painter.rect_stroke(colour_rect, tokens::RADIUS_SMALL, palette.line(palette.border), StrokeKind::Inside);
    let small = egui::FontId::proportional(tokens::LABEL_SIZE);
    let below = colour_rect.left_bottom() + Vec2::new(0.0, tokens::SPACE_XXS);
    painter.text(below, egui::Align2::LEFT_TOP, name, small.clone(), palette.text);
    let value = below + Vec2::new(0.0, tokens::LABEL_SIZE + tokens::SPACE_XXS);
    painter.text(value, egui::Align2::LEFT_TOP, hex(colour), small, palette.text_muted);
}

/// A bar `length` long and a row high, in the accent: a step of a scale drawn to size.
fn bar(ui: &mut Ui, length: f32, thickness: f32, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(length.max(1.0), thickness), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, palette.accent_soft);
    ui.painter().rect_stroke(rect, 0.0, palette.line(palette.accent), StrokeKind::Inside);
}

/// Draw the page.
pub fn show(ui: &mut Ui) {
    let palette = Palette::of(ui);
    group(ui, &format!("Palette ({})", crate::app::theme_name(&palette)), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(tokens::SPACE_S);
            for (name, colour) in slots(&palette) {
                swatch(ui, name, colour, &palette);
            }
        });
    });
    group(ui, "Every theme", |ui| {
        caption(
            ui,
            "Look::ALL in light and dark: standard, glass (translucent page, surface and muted) and high contrast. \
             Each swatch lies over white and black halves, so translucent slots show both.",
        );
        every_palette(ui, &palette);
    });
    group(ui, "Lines", |ui| {
        caption(ui, "A border and the keyboard focus ring at the theme's widths: thicker under high contrast.");
        lines(ui, &palette);
    });
    group(ui, "Contrast", |ui| {
        caption(
            ui,
            "Each foreground on its fill, with its contrast ratio (at least 4.5:1, 3:1 for large text; 7:1 under high contrast).",
        );
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            for (name, ink, fill) in pairs(&palette) {
                let ratio = tokens::contrast_ratio(ink, tokens::over(fill, palette.page));
                tag_frame(fill).show(ui, |ui| ui.label(RichText::new(format!("{name} {ratio:.1}:1")).color(ink)));
            }
        });
    });
    group(ui, "Tones", |ui| {
        caption(ui, "Tone::fill with Tone::ink, and Tone::solid for badges over pictures.");
        for tone in [Tone::Danger, Tone::Warning, Tone::Success, Tone::Info, Tone::Muted] {
            ui.horizontal(|ui| {
                tag_frame(tone.fill(&palette))
                    .show(ui, |ui| ui.label(RichText::new(format!("{tone:?}")).color(tone.ink(&palette))));
                let (fill, ink) = tone.solid(&palette);
                tag_frame(fill).show(ui, |ui| ui.label(RichText::new(format!("{tone:?} solid")).color(ink)));
            });
        }
    });
    group(ui, "Type scale", |ui| {
        for (name, size) in SIZES {
            let sample = format!("{name} {size} · The quick brown fox · 敏捷的狐狸 · 素早い狐");
            let text = if name == "CODE_SIZE" { RichText::new(sample).monospace() } else { RichText::new(sample) };
            ui.label(text.size(size).color(palette.text));
        }
    });
    group(ui, "Spacing scale", |ui| scale(ui, &SPACES, tokens::SPACE_S, &palette));
    group(ui, "Heights", |ui| scale(ui, &HEIGHTS, tokens::SPACE_XXL * 2.0, &palette));
    group(ui, "Radii", |ui| {
        ui.horizontal(|ui| {
            for (name, radius) in [
                ("RADIUS_SMALL", tokens::RADIUS_SMALL),
                ("RADIUS", tokens::RADIUS),
                ("CARD_RADIUS", tokens::CARD_RADIUS),
            ] {
                ui.vertical(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(tokens::SPACE_XXL * 2.0), Sense::hover());
                    ui.painter().rect_filled(rect, radius, palette.surface);
                    ui.painter().rect_stroke(rect, radius, palette.line(palette.border_strong), StrokeKind::Inside);
                    caption(ui, &format!("{name} {radius}"));
                });
                ui.add_space(tokens::SPACE_L);
            }
        });
    });
}

/// `steps` of a scale, each a bar drawn to size (across, `thickness` high when given as a
/// width; down, as a height otherwise) beside its name and value.
fn scale(ui: &mut Ui, steps: &[(&str, f32)], length: f32, palette: &Palette) {
    let heights = steps.iter().any(|(name, _)| name.ends_with("HEIGHT"));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_L;
        for (name, value) in steps {
            ui.vertical(|ui| {
                if heights {
                    bar(ui, length, *value, palette);
                } else {
                    bar(ui, *value, length, palette);
                }
                caption(ui, &format!("{name} {value}"));
            });
        }
    });
}
