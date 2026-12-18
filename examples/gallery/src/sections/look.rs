//! The look: the palette's every slot, every theme's palette side by side, what following the
//! system makes of a look, the tones, the line widths, the type scale, the spacing scale, the
//! radii and the heights, read from `trellis::egui::look` as the theme shown has them.

use egui::{Color32, Grid, RichText, Sense, StrokeKind, Ui, Vec2};
use trellis::egui::controls::tag_frame;
use trellis::egui::look::{self as tokens, Look, Palette, SystemLook, Theme, Tone};

use super::{caption, group};

/// A swatch's size: its colour over its name and value.
const SWATCH: Vec2 = Vec2::new(148.0, 64.0);
/// The height of a swatch's colour.
const SWATCH_COLOUR: f32 = 32.0;

/// Every slot of `palette` with its name.
fn slots(palette: &Palette) -> [(&'static str, Color32); 31] {
    [
        ("page", palette.page),
        ("surface", palette.surface),
        ("muted", palette.muted),
        ("border", palette.border),
        ("border_strong", palette.border_strong),
        ("text", palette.text),
        ("text_muted", palette.text_muted),
        ("accent", palette.accent),
        ("accent_ink", palette.accent_ink),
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

/// What [`Look::with_system`] makes of glass chosen: what the system says, whether the window
/// has the system's material behind it, the look in effect (in the theme's light or dark).
fn following_the_system(ui: &mut Ui) {
    caption(
        ui,
        "Look::with_system merges what trellis::winframe::system_look reads with the look chosen. Theme → Follow \
         the system applies it to this window, read again whenever the window gains focus. Linux says neither \
         setting and gives no material, so glass falls back to solid there.",
    );
    let said = |high_contrast, reduce_transparency| SystemLook { high_contrast, reduce_transparency };
    let cases = [
        ("Nothing, or unknown", said(None, None), true),
        ("High contrast", said(Some(true), None), true),
        ("Less transparency", said(None, Some(true)), true),
        ("Nothing, or unknown", said(None, None), false),
    ];
    let dark = ui.visuals().dark_mode;
    let muted = Palette::of(ui).text_muted;
    Grid::new("gallery-with-system").num_columns(3).spacing(Vec2::new(tokens::SPACE_XL, tokens::SPACE_XS)).show(
        ui,
        |ui| {
            for heading in ["The system asks for", "The system's material behind", "Look::GLASS.with_system"] {
                ui.label(RichText::new(heading).small().color(muted));
            }
            ui.end_row();
            for (asks, system, backdrop) in cases {
                ui.label(asks);
                ui.label(if backdrop { "yes" } else { "no" });
                ui.label(Theme { look: Look::GLASS.with_system(system, backdrop), dark }.label());
                ui.end_row();
            }
        },
    );
}

/// A small swatch's side, in the row of every theme's palette.
const CHIP: f32 = 22.0;
/// The width of a theme's name before its row of small swatches.
const THEME_NAME_WIDTH: f32 = 170.0;

/// Every theme's palette, a row each: its name, then a small swatch per slot. Each swatch lies
/// over white on its left half and black on its right, so a glass ground shows through.
fn every_palette(ui: &mut Ui, shown: &Palette) {
    let (white, black) = (tokens::HIGH_CONTRAST_LIGHT.page, tokens::HIGH_CONTRAST_DARK.page);
    for theme in Theme::ALL {
        let palette = theme.palette();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::SPACE_XXS;
            let name = theme.label();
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

/// The pairs of ink and ground the palette promises to read (4.5:1, 7:1 under high
/// contrast): text on the solid fills, each tone's ink on the page, the surface, the muted
/// ground and its own soft fill, the quieter text on a chosen row, chips on their tints.
fn pairs(palette: &Palette) -> Vec<(String, Color32, Color32)> {
    let mut pairs: Vec<(String, Color32, Color32)> = [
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
        ("text_muted on accent_soft", palette.text_muted, palette.accent_soft),
    ]
    .map(|(name, ink, fill)| (name.to_string(), ink, fill))
    .into();
    for tone in [Tone::Danger, Tone::Warning, Tone::Success, Tone::Info] {
        let grounds = [("page", palette.page), ("surface", palette.surface), ("muted", palette.muted)];
        for (ground, fill) in grounds.into_iter().chain([("its fill", tone.fill(palette))]) {
            pairs.push((format!("{tone:?} on {ground}"), tone.ink(palette), fill));
        }
    }
    for (name, colour) in [
        ("accent_ink", palette.accent_ink),
        ("success", palette.success),
        ("warning", palette.warning),
        ("danger", palette.danger),
    ] {
        pairs.push((format!("chip in {name}"), palette.tag_ink(colour), palette.tint(colour)));
    }
    pairs
}

/// The edges the palette promises to show, each against a ground beside it: a control's
/// (`border_strong`) and a divider's (`border`) on the page, the surface and the muted ground.
fn edges(palette: &Palette) -> Vec<(String, Color32, Color32)> {
    let grounds = [("page", palette.page), ("surface", palette.surface), ("muted", palette.muted)];
    [("border_strong", palette.border_strong), ("border", palette.border)]
        .into_iter()
        .flat_map(|(edge, colour)| grounds.map(|(ground, fill)| (format!("{edge} on {ground}"), colour, fill)))
        .collect()
}

/// One sample: `text` in `ink` on `fill` with `edge` round it, laid out whole so that a row of
/// samples wraps instead of running past the window's edge.
fn sample(ui: &mut Ui, text: String, ink: Color32, fill: Color32, edge: egui::Stroke) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(text, font, ink);
    let (rect, _) = ui.allocate_exact_size(galley.size() + tokens::TAG_MARGIN.sum(), Sense::hover());
    ui.painter().rect(rect, tokens::CHIP_RADIUS, fill, edge, StrokeKind::Inside);
    ui.painter().galley(rect.min + tokens::TAG_MARGIN.left_top(), galley, ink);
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
    group(ui, &format!("Palette ({})", Theme::of(ui).label()), |ui| {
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
    group(ui, "Following the system", following_the_system);
    group(ui, "Lines", |ui| {
        caption(ui, "A border and the keyboard focus ring at the theme's widths: thicker under high contrast.");
        lines(ui, &palette);
    });
    group(ui, "Contrast", |ui| {
        caption(
            ui,
            "Each foreground on the ground it sits on, with its least contrast ratio (glass over any desktop): \
             text on fills, tone inks on the grounds and their soft fills, a chosen row, chips on their tints \
             (at least 4.5:1; 7:1 under high contrast).",
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(tokens::SPACE_S);
            for (name, ink, fill) in pairs(&palette) {
                let ratio = tokens::least_contrast(ink, fill);
                sample(ui, format!("{name} {ratio:.1}:1"), ink, fill, egui::Stroke::NONE);
            }
        });
        caption(ui, "Edges against the grounds beside them (a control's at least 3:1, a divider's 1.1:1).");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(tokens::SPACE_S);
            for (name, edge, ground) in edges(&palette) {
                let ratio = tokens::least_contrast(edge, ground);
                sample(ui, format!("{name} {ratio:.1}:1"), palette.text, ground, palette.line(edge));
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
