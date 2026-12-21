use egui::Color32;

use super::*;
use crate::look::contract::palette_breaches;
use crate::look::scheme::tests::BRAND;
use crate::look::{Handle, Scheme, SchemeError};
use crate::testing::{frame_ctx, in_theme};

const BRAND_INK: TextColour = TextColour::named("brand");
const BRAND_FILL: FillColour = FillColour::named("brand-fill");
const BRAND_EDGE: BorderColour = BorderColour::named("brand-edge");
const LANE: crate::look::DataHue = crate::look::DataHue::named("lane-gpu");

/// The brand's scheme, read.
fn brand() -> Scheme {
    Scheme::parse(BRAND).unwrap_or_else(|errors| panic!("{errors}"))
}

/// What `ui` resolves each kind of colour to: `(ink, fill, edge, data, palette)`.
fn seen(ctx: &egui::Context) -> (Color32, Color32, Color32, Color32, Palette) {
    let mut seen = None;
    frame_ctx(ctx, Vec::new(), |ui| {
        seen = Some((
            Ink::Custom(BRAND_INK).resolve(ui),
            Fill::Custom(BRAND_FILL).resolve(ui),
            Edge::Custom(BRAND_EDGE).resolve(ui),
            LANE.colour(ui).colour(),
            Palette::of(ui),
        ));
    });
    seen.unwrap_or_else(|| panic!("no frame"))
}

/// Acceptance: in each of the six themes a custom colour is the scheme's value for that
/// theme, and the palette the scheme's palette.
#[test]
fn custom_colours_take_the_scheme_s_value_in_each_of_the_six_themes() {
    let scheme = brand();
    for theme in Theme::ALL {
        let ctx = in_theme(theme);
        scheme.clone().install(&ctx);
        let (ink, fill, edge, data, palette) = seen(&ctx);
        let value = |name: &str| scheme.colour(name).map(|colour| colour.value(theme));
        assert_eq!(Some(ink), value("brand"), "{}", theme.name());
        assert_eq!(Some(fill), value("brand-fill"), "{}", theme.name());
        assert_eq!(Some(edge), value("brand-edge"), "{}", theme.name());
        assert_eq!(Some(data), value("lane-gpu"), "{}", theme.name());
        assert_eq!(palette, scheme.palette(theme), "{}", theme.name());
        assert_eq!(Ink::Custom(BRAND_INK).resolve_ctx(&ctx), ink, "a painter's colour is the ui's");
    }
}

/// Acceptance: switching the theme in one context switches every custom colour with it, at
/// the next frame; the value the scheme gives for high-contrast light wins over the derived.
#[test]
fn switching_the_theme_switches_the_custom_colours() {
    let scheme = brand();
    let ctx = egui::Context::default();
    scheme.clone().install(&ctx);
    let mut inks = Vec::new();
    for theme in Theme::ALL {
        theme.install(&ctx);
        let (ink, ..) = seen(&ctx);
        assert_eq!(Some(ink), scheme.colour("brand").map(|colour| colour.value(theme)), "{}", theme.name());
        inks.push(ink);
    }
    assert_eq!(inks[4], Color32::from_rgb(0x3B, 0x0F, 0x7A), "given for contrast-light");
    let distinct: std::collections::BTreeSet<[u8; 4]> = inks.iter().map(|ink| ink.to_array()).collect();
    assert!(distinct.len() >= 4, "light, dark, glass and high contrast apart: {inks:?}");
}

/// Acceptance: with no scheme, a name not declared or one declared for another use, a
/// custom colour is its use's neutral slot, and nothing panics; `require` says which.
#[test]
fn a_missing_colour_takes_its_neutral_slot_and_require_names_it() {
    for theme in Theme::ALL {
        let ctx = in_theme(theme);
        let palette = theme.palette();
        let neutral = (palette.text, palette.surface, palette.border_strong, palette.text_muted, palette);
        assert_eq!(seen(&ctx), neutral, "no scheme: {}", theme.name());
        Scheme::parse("version = 1\n[colour.brand]\nuse = \"fill\"\nlight = \"#F5F3FF\"\ndark = \"#2E1065\"\n")
            .unwrap_or_else(|e| panic!("{e}"))
            .install(&ctx);
        assert_eq!(seen(&ctx).0, palette.text, "declared as a fill, drawn as text: {}", theme.name());
        Scheme::uninstall(&ctx);
        assert_eq!(seen(&ctx), neutral, "uninstalled: {}", theme.name());
    }
    let scheme = brand();
    assert_eq!(scheme.require(&[BRAND_INK.into(), BRAND_FILL.into(), BRAND_EDGE.into(), LANE.into()]), Ok(()));
    let missing = TextColour::named("brand-title");
    let wrong = Handle::Border(BorderColour::named("brand"));
    let Err(errors) = scheme.require(&[missing.into(), wrong, BRAND_INK.into()]) else { panic!("required") };
    assert_eq!(
        errors.0,
        [
            SchemeError::Undeclared { colour: "brand-title", usage: Usage::Text },
            SchemeError::WrongUse { colour: "brand", declared: Usage::Text, wanted: Usage::Border },
        ]
    );
    assert_eq!(
        errors.to_string(),
        "brand-title: drawn as text but not declared\nbrand: drawn as border but declared as text"
    );
}

/// Acceptance: once installed, the scheme's palette is what every part draws with and what
/// egui's styles carry, in either order of installing the look and the scheme; it keeps the
/// contract; the built-in palettes stay as they are.
#[test]
fn an_installed_scheme_s_palette_is_drawn_with_and_written_into_egui_s_styles() {
    let scheme = brand();
    for theme in Theme::ALL {
        for scheme_first in [false, true] {
            let ctx = egui::Context::default();
            if scheme_first {
                scheme.clone().install(&ctx);
                theme.install(&ctx);
            } else {
                theme.install(&ctx);
                scheme.clone().install(&ctx);
            }
            let palette = scheme.palette(theme);
            assert!(palette_breaches(&palette).is_empty(), "{}", theme.name());
            assert_eq!(Palette::of_ctx(&ctx), palette, "{}", theme.name());
            let visuals = ctx.style_of(theme.egui_theme()).visuals.clone();
            assert_eq!(visuals.hyperlink_color, palette.accent_ink, "{}", theme.name());
            assert_eq!(visuals.selection.bg_fill, palette.accent_soft, "{}", theme.name());
            assert_eq!(visuals.widgets.active.bg_stroke.color, palette.accent_ink, "{}", theme.name());
            assert_ne!(palette.accent, theme.palette().accent, "the brand's accent: {}", theme.name());
        }
    }
}

/// The look's own inks are the palette's slots; data as ink is moved until it reads, data as a
/// hue is taken as it is.
#[test]
fn inks_name_the_palette_s_slots_and_data_reads() {
    for theme in Theme::ALL {
        let ctx = in_theme(theme);
        let palette = theme.palette();
        let yellow = ClassColour::rgb(0xF0, 0xDC, 0x28);
        frame_ctx(&ctx, Vec::new(), |ui| {
            assert_eq!(Ink::Text.resolve(ui), palette.text);
            assert_eq!(Ink::Muted.resolve(ui), palette.text_muted);
            assert_eq!(Ink::Accent.resolve(ui), palette.accent_ink);
            assert_eq!(Ink::Tone(Tone::Warning).resolve(ui), palette.warning);
            assert_eq!(Ink::Disabled.resolve(ui), palette.disabled_ink());
            assert_eq!(Fill::Solid(Tone::Info).resolve(ui), palette.accent_solid);
            assert_eq!(Fill::Tone(Tone::Danger).resolve(ui), palette.danger_soft);
            assert_eq!(Edge::Divider.resolve(ui), palette.border);
            assert_eq!(Ink::Data(yellow).hue(ui), yellow.colour());
            let ink = Ink::Data(yellow).resolve(ui);
            for ground in [palette.page, palette.surface, palette.muted] {
                assert!(least_contrast(ink, ground) >= palette.ink_floor(), "{}: {ink:?}", theme.name());
            }
        });
    }
}

/// Acceptance: what the drawing functions paint with a custom ink is the scheme's value in
/// each of the six themes: an icon's tint and a name's text.
#[test]
fn icons_and_names_are_painted_in_the_scheme_s_colour_in_each_theme() {
    let scheme = brand();
    for theme in Theme::ALL {
        let ctx = in_theme(theme);
        crate::testing::with_icons(&ctx);
        scheme.clone().install(&ctx);
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::Vec2::splat(crate::look::ICON_SIZE));
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            crate::icons::paint(ui.painter(), rect, crate::icons::Icon::Search, Ink::Custom(BRAND_INK));
            let name = rect.translate(egui::vec2(40.0, 0.0));
            crate::text::paint(
                ui.painter(),
                name,
                "Brand",
                13.0,
                Ink::Custom(BRAND_INK),
                crate::text::Shorten::Abbreviate,
            );
        });
        let expected = scheme.colour("brand").map(|colour| colour.value(theme));
        let shapes = crate::testing::shapes(&output.shapes);
        let tint = shapes.iter().find_map(|shape| match shape {
            egui::Shape::Mesh(mesh) => mesh.vertices.first().map(|vertex| vertex.color),
            _ => None,
        });
        let text = shapes.iter().find_map(|shape| match shape {
            egui::Shape::Text(text) => text.galley.job.sections.first().map(|section| section.format.color),
            _ => None,
        });
        assert_eq!((tint, text), (expected, expected), "{}", theme.name());
    }
}

#[test]
fn a_class_colour_is_its_numbers_and_comes_from_egui_unchanged() {
    let colour = ClassColour::rgba(200, 40, 10, 128);
    assert_eq!(colour.to_array(), [200, 40, 10, 128]);
    let [r, g, b, a] = colour.colour().to_srgba_unmultiplied();
    assert!(r.abs_diff(200) <= 1 && (g, b, a) == (40, 10, 128), "premultiplied, within rounding");
    assert_eq!(ClassColour::rgb(200, 40, 10).colour().to_srgba_unmultiplied(), [200, 40, 10, 255]);
    assert_eq!(ClassColour::from_resolved(ClassColour::rgb(1, 2, 3).colour()), ClassColour::rgb(1, 2, 3));
}

#[test]
fn a_class_colour_round_trips_through_hex() {
    for (text, colour, written) in [
        ("#000000", ClassColour::rgb(0, 0, 0), "#000000"),
        ("#ffffff", ClassColour::rgb(255, 255, 255), "#ffffff"),
        ("#FFFFFF", ClassColour::rgb(255, 255, 255), "#ffffff"),
        ("#22aaff", ClassColour::rgb(0x22, 0xaa, 0xff), "#22aaff"),
        ("#22AaFf", ClassColour::rgb(0x22, 0xaa, 0xff), "#22aaff"),
        ("#0a0b0c", ClassColour::rgb(10, 11, 12), "#0a0b0c"),
    ] {
        assert_eq!(ClassColour::from_hex_rgb(text), Some(colour), "{text}");
        assert_eq!(colour.to_hex_rgb(), written, "{text}");
        assert_eq!(ClassColour::from_hex_rgb(&colour.to_hex_rgb()), Some(colour), "{text}");
    }
}

#[test]
fn every_channel_value_round_trips_through_hex() {
    for value in 0..=u8::MAX {
        for colour in [
            ClassColour::rgb(value, 0, 0),
            ClassColour::rgb(0, value, 0),
            ClassColour::rgb(0, 0, value),
            ClassColour::rgb(value, value.wrapping_add(85), value.wrapping_add(170)),
        ] {
            let text = colour.to_hex_rgb();
            assert_eq!(text, text.to_ascii_lowercase());
            assert_eq!(text.len(), 7);
            assert_eq!(ClassColour::from_hex_rgb(&text), Some(colour), "{text}");
            assert_eq!(ClassColour::from_hex_rgb(&text.to_ascii_uppercase()), Some(colour), "{text}");
        }
    }
}

#[test]
fn hex_that_is_not_hash_and_six_digits_is_refused() {
    for text in [
        "", "#", "22aaff", "0x22aaff", "+#22aaff", "#+22aaf", "#-22aaf", "# 22aaff", " #22aaff", "#22aaff ",
        "#22aaff\n", "#2af", "#22aaf", "#22aaff0", "#22aaff80", "#22aaffé", "#22aaé", "#２２aaff", "#22aagg",
        "#zzzzzz", "##22aaf",
    ] {
        assert_eq!(ClassColour::from_hex_rgb(text), None, "{text:?}");
    }
}

#[test]
fn hex_keeps_a_translucent_colour_s_numbers_and_leaves_out_its_alpha() {
    for alpha in [0, 1, 128, 254] {
        let colour = ClassColour::rgba(0x12, 0x34, 0xab, alpha);
        assert_eq!(colour.to_hex_rgb(), "#1234ab", "alpha {alpha}");
        assert_eq!(ClassColour::from_hex_rgb(&colour.to_hex_rgb()), Some(ClassColour::rgb(0x12, 0x34, 0xab)));
    }
}
