use egui::{Color32, Stroke, TextStyle};

use super::*;

/// The system's settings: `high_contrast` and `reduce_transparency`, each said or not.
fn system(high_contrast: Option<bool>, reduce_transparency: Option<bool>) -> SystemLook {
    SystemLook { high_contrast, reduce_transparency }
}

#[test]
fn unknown_or_quiet_system_settings_leave_the_user_s_choice() {
    for look in [Look::STANDARD, Look::GLASS, Look::HIGH_CONTRAST] {
        assert_eq!(look.with_system(SystemLook::default(), true), look, "{look:?}");
        assert_eq!(look.with_system(system(Some(false), Some(false)), true), look, "{look:?}");
    }
}

#[test]
fn the_system_s_high_contrast_wins_and_drops_glass() {
    for look in [Look::STANDARD, Look::GLASS, Look::HIGH_CONTRAST] {
        assert_eq!(look.with_system(system(Some(true), None), true), Look::HIGH_CONTRAST, "{look:?}");
    }
    assert_eq!(
        Look::GLASS.with_system(system(Some(true), Some(false)), true),
        Look::HIGH_CONTRAST,
        "glass is dropped even where transparency is welcome"
    );
}

#[test]
fn less_transparency_or_no_material_makes_glass_solid() {
    assert_eq!(Look::GLASS.with_system(system(None, Some(true)), true), Look::STANDARD);
    assert_eq!(Look::GLASS.with_system(SystemLook::default(), false), Look::STANDARD, "no material behind");
    assert_eq!(Look::GLASS.with_system(system(Some(false), Some(true)), false), Look::STANDARD);
    assert_eq!(Look::GLASS.with_system(system(None, Some(false)), true), Look::GLASS);
}

#[test]
fn a_solid_choice_stays_solid_whatever_the_material() {
    assert_eq!(Look::STANDARD.with_system(system(Some(false), Some(false)), true), Look::STANDARD);
    assert_eq!(Look::STANDARD.with_system(SystemLook::default(), false), Look::STANDARD);
    assert_eq!(Look::HIGH_CONTRAST.with_system(system(Some(false), None), false), Look::HIGH_CONTRAST);
}

/// The page, surface and muted grounds of `palette`: what text and lines sit on.
fn grounds(palette: &Palette) -> [Color32; 3] {
    contract::grounds(palette).map(|(_, ground)| ground)
}

/// Every built-in theme's breaches of one rule of the contract ([`contract`]), each with
/// its theme's label: empty when every theme keeps it.
fn breaches_of(rule: fn(&Palette) -> Vec<contract::Breach>) -> Vec<String> {
    Theme::ALL
        .into_iter()
        .flat_map(|theme| rule(&theme.palette()).into_iter().map(move |breach| format!("{}: {breach}", theme.label())))
        .collect()
}

/// Body text is readable on every ground: 7:1 in every theme, glass over any desktop.
#[test]
fn text_is_readable_on_every_surface_in_every_theme() {
    assert_eq!(breaches_of(contract::text_breaches), Vec::<String>::new());
}

/// The contract of every ink with the ground it actually sits on: 4.5:1 in the standard
/// and glass themes (glass over any desktop), 7:1 under high contrast. In all six themes.
#[test]
fn every_ink_reads_on_the_grounds_it_sits_on() {
    assert_eq!(breaches_of(contract::ink_breaches), Vec::<String>::new());
}

/// The whole contract, every rule at once: what a colour scheme's palettes are held to.
#[test]
fn every_built_in_palette_keeps_the_whole_contract() {
    assert_eq!(breaches_of(contract::palette_breaches), Vec::<String>::new());
}

/// A breach says its rule, its slots, the contrast found and the one asked.
#[test]
fn a_breach_names_its_rule_slots_and_contrasts() {
    let palette = Palette { text_muted: LIGHT.surface, ..LIGHT };
    let breaches = contract::ink_breaches(&palette);
    let breach = breaches.iter().find(|breach| breach.ground == "surface").expect("muted text on the surface");
    assert_eq!((breach.rule, breach.ink.as_str(), breach.least), (contract::Rule::Ink, "text-muted", INK_CONTRAST));
    assert_eq!(breach.to_string(), "ink on the grounds it sits on: text-muted on surface: 1.00:1, at least 4.5:1");
}

/// A chart's plot is its own slot, apart from the surface, and the contract holds the
/// series' hues, the "Other" grey and the axes on it; and the status text drawn on a canvas, in the ink that reads there,
/// at body text's contrast. A glass chart is drawn on its solid theme's opaque grounds.
#[test]
fn the_chart_s_marks_and_a_canvas_s_text_keep_the_contract() {
    let grey = Color32::from_rgb(0x77, 0x77, 0x77);
    let warm = Color32::from_rgb(0xF5, 0xF0, 0xE6);
    assert_eq!(contract::chart_breaches(&Palette { surface: warm, ..LIGHT }), Vec::new(), "not the plot");
    let breaches = contract::chart_breaches(&Palette { plot: warm, ..LIGHT });
    assert!(breaches.iter().all(|breach| breach.rule == contract::Rule::Chart && breach.ground == "plot"));
    assert!(breaches.iter().any(|breach| breach.ink.starts_with("series")), "{breaches:?}");
    let canvas = contract::canvas_breaches(&Palette { canvas: grey, ..DARK });
    assert_eq!(canvas.len(), 1);
    assert_eq!(
        (canvas[0].rule, canvas[0].ground.as_str(), canvas[0].least),
        (contract::Rule::Canvas, "canvas", TEXT_CONTRAST)
    );
    for (glass, solid) in [(GLASS_LIGHT, LIGHT), (GLASS_DARK, DARK)] {
        assert_eq!(glass.chart(), solid.chart());
    }
}

/// The accent's ink is its fill wherever the fill reads as ink, and its own colour only
/// where it does not (the dark themes, whose fill must carry white text, and glass).
#[test]
fn the_accent_s_ink_splits_from_its_fill_only_where_the_fill_cannot_be_read() {
    for theme in Theme::ALL {
        let palette = theme.palette();
        let fill_reads = grounds(&palette)
            .into_iter()
            .chain([palette.accent_soft])
            .all(|ground| least_contrast(palette.accent, ground) >= palette.ink_floor());
        assert_eq!(palette.accent_ink == palette.accent, fill_reads, "{}", theme.label());
    }
}

/// A tag's text and icon read on its fill whatever its colour (a class's, a tone's ink or
/// fill, the extremes), and the fill is opaque, so the ground under the tag (a glass one
/// over any desktop) cannot take that away.
#[test]
fn a_tag_s_ink_reads_on_its_tint_whatever_its_colour() {
    for theme in Theme::ALL {
        let palette = theme.palette();
        let named = [palette.accent, palette.accent_ink, palette.danger, palette.warning, palette.success];
        let extremes = [Color32::WHITE, Color32::BLACK, Color32::GRAY, Color32::YELLOW, Color32::from_rgb(0, 255, 255)];
        for colour in palette.chart().categorical.into_iter().chain(named).chain(extremes) {
            let (ink, fill) = (palette.tag_ink(colour), palette.tint(colour));
            assert!(fill.is_opaque(), "{}: {fill:?}", theme.label());
            let ratio = contrast_ratio(ink, fill);
            assert!(ratio >= palette.ink_floor(), "{}: {colour:?} as {ink:?} on {fill:?}: {ratio:.2}", theme.label());
        }
    }
}

/// A control's edge (an input's, an unticked checkbox's, a key cap's: egui's resting
/// border, which is `border_strong`) stands 3:1 against every ground beside it, and a
/// divider or card edge never vanishes: 1.1:1, 3:1 under high contrast. Glass over any
/// desktop.
#[test]
fn edges_stand_out_against_the_grounds_beside_them() {
    for theme in Theme::ALL {
        let palette = theme.palette();
        let ctx = egui::Context::default();
        theme.install(&ctx);
        let resting = ctx.style_of(theme.egui_theme()).visuals.widgets.inactive.bg_stroke.color;
        assert_eq!(resting, palette.border_strong, "{}", theme.label());
    }
    assert_eq!(breaches_of(contract::edge_breaches), Vec::<String>::new());
}

/// The least distance between two status colours under high contrast, in OKLab ΔE ×100
/// (the measure the chart's hues are held to): the data-viz method's normal-vision floor
/// for colours meant to be told apart, the one neighbouring series keep. The 7:1 floor
/// drives every status ink of the light theme dark, towards each other; this keeps them
/// apart for normal vision. Colour-vision deficiency is not held to it (red and orange meet
/// there by nature): a tone's icon carries it for every vision.
const STATUS_DISTANCE: f64 = 15.0;

/// Under high contrast danger, warning and success stand apart as inks (text, icons) and
/// as solid fills (badges): a warning is never read as an error.
#[test]
fn status_colours_stand_apart_under_high_contrast() {
    use chart::tests::{delta_e, linear};
    for theme in Theme::ALL.into_iter().filter(|theme| theme.look.contrast == Contrast::High) {
        let palette = theme.palette();
        for (what, set) in [
            ("ink", [palette.danger, palette.warning, palette.success]),
            ("solid", [palette.danger, palette.warning_solid, palette.success_solid]),
        ] {
            for (index, a) in set.iter().enumerate() {
                for b in &set[index + 1..] {
                    let distance = delta_e(linear(*a), linear(*b));
                    let label = theme.label();
                    assert!(distance >= STATUS_DISTANCE, "{label}: {what} {a:?} and {b:?}: ΔE {distance:.1}");
                }
            }
        }
    }
}

/// Text that cannot be used now (a disabled control, an entry or a step that does not
/// apply) is exempt from the text floors, as WCAG exempts inactive components, but under
/// high contrast it still reads at [`INK_CONTRAST`] on its ground as shown: faded by
/// [`Palette::faint`] where Trellis fades it, by egui's `disabled_alpha` in a disabled
/// `Ui`. In the other themes `faint` is the plain mix and egui's fade its own.
#[test]
fn faint_text_still_reads_under_high_contrast() {
    for theme in Theme::ALL {
        let palette = theme.palette();
        let ctx = egui::Context::default();
        theme.install(&ctx);
        let alpha = ctx.style_of(theme.egui_theme()).visuals.disabled_alpha;
        assert_eq!(alpha, palette.disabled_alpha(), "{}", theme.label());
        if !palette.is_high_contrast() {
            for ((what, ink), (_, ground)) in contract::inks_on_their_grounds(&palette) {
                for amount in [MIX_FAINT, MIX_INAPPLICABLE, MIX_DISABLED_TEXT] {
                    let faint = palette.faint(ink, ground, amount);
                    assert_eq!(faint, mix(ink, ground, amount), "{}: {what}", theme.label());
                }
            }
        }
    }
    assert_eq!(breaches_of(contract::faint_breaches), Vec::<String>::new());
}

/// A translucent ground can match any ink between its colours over black and over white.
#[test]
fn the_least_contrast_on_glass_takes_any_desktop() {
    let grey = Color32::from_gray(0x80);
    assert_eq!(least_contrast(grey, Color32::from_white_alpha(0x80)), 1.0);
    assert_eq!(least_contrast(Color32::BLACK, Color32::WHITE), contrast_ratio(Color32::BLACK, Color32::WHITE));
    let glass = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, GLASS_ALPHA);
    let worst = contrast_ratio(Color32::BLACK, over(glass, Color32::BLACK));
    assert_eq!(least_contrast(Color32::BLACK, glass), worst);
}

/// WCAG AA for every fill and its text, at rest, hovered and pressed as buttons show them
/// (the accent through its hover colour and [`press_from`], the others moved towards the
/// shade); AAA (7:1) under high contrast. No theme and no fill is let off.
#[test]
fn text_on_solid_fills_is_readable_in_every_theme() {
    assert_eq!(breaches_of(contract::solid_breaches), Vec::<String>::new());
}

/// High contrast: the accent and the focus ring 3:1 against every ground (a focus ring, a
/// chosen tab's bar), the ring's inner line on a primary button, text and the accent on a
/// chosen row 7:1, the bolder widths.
#[test]
fn high_contrast_meets_aaa_and_its_borders_stand_out() {
    for palette in [HIGH_CONTRAST_LIGHT, HIGH_CONTRAST_DARK] {
        assert!(palette.is_high_contrast() && !palette.is_glass());
        assert_eq!(palette.line_width(), LINE_WIDTH_HIGH);
        assert_eq!(palette.focus_width(), FOCUS_WIDTH_HIGH);
    }
    assert_eq!(breaches_of(contract::high_contrast_breaches), Vec::<String>::new());
}

/// Glass: the page, surface and muted grounds are translucent, everything that needs a
/// steady ground (a canvas, a log, fills and inks) is the solid theme's.
#[test]
fn glass_grounds_are_translucent_and_the_rest_solid() {
    for (glass, solid) in [(GLASS_LIGHT, LIGHT), (GLASS_DARK, DARK)] {
        for ground in [glass.page, glass.surface, glass.muted] {
            assert_eq!(ground.a(), GLASS_ALPHA);
        }
        assert_eq!(opaque(glass.surface), solid.surface);
        assert_eq!((glass.canvas, glass.log, glass.log_ink), (solid.canvas, solid.log, solid.log_ink));
        assert_eq!((glass.accent, glass.text), (solid.accent, solid.text));
        assert!(glass.canvas.is_opaque() && glass.log.is_opaque());
        assert_eq!((glass.line_width(), glass.focus_width()), (LINE_WIDTH, FOCUS_WIDTH));
    }
}

/// Each look's palette knows its light or dark and its look; high contrast drops glass;
/// the tints and shadows follow light or dark, not the colours.
#[test]
fn every_palette_knows_its_theme() {
    let high_glass = Look { material: Material::Glass, contrast: Contrast::High };
    assert_eq!(high_glass.effective(), Look::HIGH_CONTRAST);
    for look in Look::ALL.into_iter().chain([high_glass]) {
        for dark in [false, true] {
            let palette = look.palette(dark);
            assert_eq!(palette.is_dark(), dark);
            assert_eq!(palette.look, look.effective());
            assert_eq!(palette.shade(), if dark { Color32::WHITE } else { Color32::BLACK });
            assert_eq!(
                palette.veil(0x14),
                if dark { Color32::from_white_alpha(0x14) } else { Color32::from_black_alpha(0x14) }
            );
        }
    }
    assert_eq!(Look::STANDARD.palette(false), LIGHT);
    assert_eq!(Look::STANDARD.palette(true), DARK);
    assert_eq!(Look::default(), Look::STANDARD);
    assert_eq!((LIGHT.line_width(), LIGHT.focus_width()), (LINE_WIDTH, FOCUS_WIDTH));
}

/// Text on the overlay backdrop stays readable over a white picture.
#[test]
fn the_overlay_backdrop_carries_white_text_over_white() {
    const { assert!(OVERLAY_SIZE >= 12.0) };
    let blended = over(OVERLAY_BACKDROP, Color32::WHITE);
    let ratio = contrast_ratio(blended, OVERLAY_TEXT);
    assert!(ratio >= 4.5, "overlay backdrop over white: {ratio:.2}");
}

#[test]
fn colours_mix_by_amount() {
    assert_eq!(mix(Color32::BLACK, Color32::WHITE, 0.0), Color32::BLACK);
    assert_eq!(mix(Color32::BLACK, Color32::WHITE, 1.0), Color32::WHITE);
    assert_eq!(mix(Color32::BLACK, Color32::from_rgb(200, 100, 50), 0.5), Color32::from_rgb(100, 50, 25));
}

/// Every look installs both of egui's styles from its palettes, keeps itself in the
/// context for `Palette::of`, and leaves light or dark to egui's theme; what is in effect reads
/// the same from a `Ui` and from its context (`of`, `of_ctx`); `Look::STANDARD` installs the
/// standard look again.
#[test]
fn every_look_is_installed_in_both_themes() {
    let ctx = egui::Context::default();
    for look in Look::ALL {
        look.install(&ctx);
        assert_eq!(Look::of_ctx(&ctx), look);
        for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
            ctx.set_theme(theme);
            let palette = look.palette(dark);
            let style = ctx.style_of(theme);
            assert_eq!(style.visuals.panel_fill, palette.page);
            assert_eq!(style.visuals.window_fill, opaque(palette.surface), "windows stay opaque");
            assert!(style.visuals.extreme_bg_color.is_opaque(), "inputs stay opaque");
            assert_eq!(style.visuals.dark_mode, dark);
            assert_eq!(style.visuals.widgets.inactive.bg_stroke.width, palette.line_width());
            // The look rings what has the keyboard: egui's borders are never a second ring.
            assert_ne!(style.visuals.widgets.active.bg_stroke, palette.focus_ring());
            assert_ne!(style.visuals.selection.stroke, palette.focus_ring());
            assert_eq!(style.visuals.window_shadow, palette.window_shadow());
            assert_eq!(Palette::of_ctx(&ctx), palette);
            assert_eq!(Theme::of_ctx(&ctx), Theme { look, dark });
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                assert_eq!(Palette::of(ui), palette);
                assert_eq!((Look::of(ui), Theme::of(ui)), (look, Theme { look, dark }));
                assert!(Scheme::of(ui).is_none() && Scheme::of_ctx(ui.ctx()).is_none());
            });
            output.textures_delta.clear();
        }
    }
    Look::STANDARD.install(&ctx);
    assert_eq!(Look::of_ctx(&ctx), Look::STANDARD);
    assert_eq!(Palette::of_ctx(&ctx), DARK);
}

/// Whatever has the keyboard gets one ring at the end of the pass in every look, a part
/// that shows focus by a fill alone too.
#[test]
fn the_look_rings_what_has_the_keyboard() {
    for look in Look::ALL {
        let ctx = egui::Context::default();
        look.install(&ctx);
        let run = |ctx: &egui::Context| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let response = ui.allocate_response(egui::vec2(80.0, 24.0), egui::Sense::click());
                ui.ctx().memory_mut(|memory| memory.request_focus(response.id));
            });
            output.textures_delta.clear();
            output.shapes
        };
        run(&ctx);
        let shapes = run(&ctx);
        let ring = Palette::of_ctx(&ctx).focus_ring();
        let rings =
            shapes.iter().filter(|shape| matches!(&shape.shape, egui::Shape::Rect(rect) if rect.stroke == ring));
        assert_eq!(rings.count(), 1, "{look:?}");
    }
}

/// A swatch of the ring is painted where asked, in the theme of the painter's context:
/// the ring's stroke, and under high contrast a second line inside it.
#[test]
fn a_painted_focus_ring_takes_the_painter_s_theme() {
    for theme in Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(60.0, 24.0));
        let output = crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
            assert_eq!(paint_focus_ring(ui.painter(), rect), rect);
        });
        let palette = Palette::of_ctx(&ctx);
        let strokes: Vec<Stroke> = crate::testing::shapes(&output.shapes)
            .into_iter()
            .filter_map(|shape| match shape {
                egui::Shape::Rect(drawn) if rect.contains_rect(drawn.rect) => Some(drawn.stroke),
                _ => None,
            })
            .collect();
        assert_eq!(strokes.first(), Some(&palette.focus_ring()), "{}", theme.name());
        assert_eq!(strokes.len(), if palette.is_high_contrast() { 2 } else { 1 }, "{}", theme.name());
    }
}

/// The installed styles carry the palettes and the scales.
#[test]
fn both_themes_are_installed_with_the_scales() {
    let ctx = egui::Context::default();
    Look::STANDARD.install(&ctx);
    for (theme, palette) in [(egui::Theme::Light, LIGHT), (egui::Theme::Dark, DARK)] {
        ctx.set_theme(theme);
        let style = ctx.style_of(theme);
        assert_eq!(style.visuals.panel_fill, palette.page);
        assert_eq!(style.visuals.dark_mode, palette.is_dark());
        assert_eq!(style.spacing.interact_size.y, CONTROL_HEIGHT);
        assert_eq!(style.text_styles[&TextStyle::Body].size, BODY_SIZE);
        assert_eq!(Palette::of_ctx(&ctx), palette);
    }
}

/// The palette follows the `Ui`'s theme.
#[test]
fn the_palette_follows_the_ui_s_theme() {
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.visuals_mut().dark_mode = false;
        assert_eq!(Palette::of(ui), LIGHT);
        ui.visuals_mut().dark_mode = true;
        assert_eq!(Palette::of(ui), DARK);
    });
    output.textures_delta.clear();
}

/// The scales stay ordered, and every spacing step is on the 2-point grid.
#[test]
fn the_scales_are_ordered_and_on_the_grid() {
    let spaces = [SPACE_XXS, SPACE_XS, SPACE_S, SPACE_M, SPACE_L, SPACE_XL, SPACE_XXL];
    assert!(spaces.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(spaces.iter().all(|space| space % 2.0 == 0.0));
    let sizes = [LABEL_SIZE, SMALL_SIZE, BODY_SIZE, SECTION_SIZE, HEADLINE_SIZE, TITLE_SIZE];
    assert!(sizes.windows(2).all(|pair| pair[0] < pair[1]));
    const { assert!(RADIUS_SMALL < RADIUS && RADIUS < CARD_RADIUS) };
    const { assert!(ROW_HEIGHT < CONTROL_HEIGHT && CONTROL_HEIGHT < shell::TITLE_BAR_HEIGHT) };
}

/// A token as its file declares it.
struct Token {
    name: String,
    /// Its type, as written.
    kind: String,
    /// Its value, as written.
    value: String,
    /// Its doc comment, lines joined by spaces.
    doc: String,
}

/// Each `pub const` of a token file's `source`, with the doc comment above it.
fn tokens_in(source: &str) -> Vec<Token> {
    let mut found = Vec::new();
    let mut doc: Vec<&str> = Vec::new();
    for line in source.lines() {
        if let Some(text) = line.strip_prefix("///") {
            doc.push(text.trim());
            continue;
        }
        let declared = line.strip_prefix("pub const ").and_then(|rest| {
            let (name, rest) = rest.split_once(':')?;
            let (kind, value) = rest.split_once('=')?;
            Some((name, kind, value))
        });
        if let Some((name, kind, value)) = declared {
            found.push(Token {
                name: name.trim().to_string(),
                kind: kind.trim().to_string(),
                value: value.trim().trim_end_matches(';').to_string(),
                doc: doc.join(" "),
            });
        }
        if !line.starts_with("#[") {
            doc.clear();
        }
    }
    found
}

/// Each `pub const` of the look's token files.
fn declared_tokens() -> Vec<Token> {
    let files = [
        include_str!("tokens.rs"),
        include_str!("chart.rs"),
        include_str!("annotate.rs"),
        include_str!("markdown.rs"),
        include_str!("shell.rs"),
    ];
    files.iter().flat_map(|source| tokens_in(source)).collect()
}

/// `f32` tokens whose doc speaks of a width or an opacity but whose name carries no `_WIDTH`
/// or `_OPACITY`, each with why: they are sizes or shares, not a line's width or an opacity.
const UNSUFFIXED: &[(&str, &str)] = &[
    ("ACTIVITY_SIZE", "the side of a square button, which is also its bar's width: a size of the scale"),
    ("FADE_HEIGHT", "the height of a fade's band, not how opaque it is"),
    ("CHART_BOX_MAX", "a box's greatest size across, a mark's extent, not a line's width"),
    ("CHART_COLOUR_BAR", "the colour bar's thickness, a heatmap's width and a range picker's height"),
    ("CHART_KEY", "a legend key's length, a mark's extent, not a line's width"),
    ("CHART_LABEL_SHARE", "a share of a chart's width"),
    ("COMMAND_CENTRE_SHARE", "a share of the title bar's width"),
];

/// Whether a token's type follows its suffix, its variant (`_HIGH`, `_DARK`) aside: an
/// `_ALPHA` and a `_STEPS` are a `u8`, an `_OPACITY` an `f32` from 0 to 1, a `MIX_*` an `f32`
/// amount from 0 to 1, a `_WIDTH` an `f32`. And the other way: an `f32` whose doc speaks of
/// how opaque something is (or how it fades) is an `_OPACITY` or a `MIX_*`, and one whose doc
/// speaks of a width is a `_WIDTH`, unless `allowed` says why not.
fn misnamed_tokens(tokens: &[Token], allowed: &[(&str, &str)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for token in tokens {
        let base = token.name.trim_end_matches("_HIGH").trim_end_matches("_DARK");
        let float = token.kind == "f32";
        let amount = token.value.parse::<f32>().ok().filter(|amount| (0.0..=1.0).contains(amount));
        let keeps = if base.ends_with("_ALPHA") || base.ends_with("_STEPS") {
            token.kind == "u8"
        } else if base.ends_with("_OPACITY") || base.ends_with("_WIDTH") {
            float
        } else if base.starts_with("MIX_") {
            float && amount.is_some()
        } else {
            true
        };
        let says = |words: &[&str]| float && words.iter().any(|word| token.doc.contains(word));
        let opacity = says(&["opaque", "opacity", "fade"]) && !base.ends_with("_OPACITY") && !base.starts_with("MIX_");
        let width = says(&["width", "wider"]) && !base.ends_with("_WIDTH");
        let excused = allowed.iter().any(|(name, _)| *name == token.name);
        if !keeps || ((opacity || width) && !excused) {
            wrong.push(format!("{}: {} = {}", token.name, token.kind, token.value));
        }
    }
    wrong
}

/// Every token's name and type agree ([`misnamed_tokens`]).
#[test]
fn a_token_s_type_follows_its_suffix() {
    let tokens = declared_tokens();
    assert!(tokens.len() > 150, "too few tokens read: {}", tokens.len());
    assert_eq!(misnamed_tokens(&tokens, UNSUFFIXED), Vec::<String>::new());
    for (name, reason) in UNSUFFIXED {
        assert!(tokens.iter().any(|token| token.name == *name) && !reason.is_empty(), "{name} is gone");
    }
    let named = |name: &str| tokens.iter().any(|token| token.name == name);
    assert!(named("DISABLED_OPACITY") && named("MIX_HOVER") && named("CHART_COLOUR_BAR_STEPS"));
}

/// The suffix check finds a type that does not follow its suffix and a width or opacity
/// without one, but not an excused one.
#[test]
fn the_token_check_catches_a_misnamed_token() {
    let source = "/// How many steps.\npub const BAR_STEPS: usize = 8;\n\
                  /// The width of a rule.\npub const RULE: f32 = 1.5;\n\
                  /// How opaque a wash is.\npub const WASH: f32 = 0.1;\n\
                  /// How opaque a fill is.\npub const FILL_OPACITY: f32 = 0.1;\n\
                  /// The width of a box.\n#[doc(hidden)]\npub const BOX: f32 = 56.0;\n\
                  pub const LINE_WIDTH: u8 = 1;\n";
    let tokens = tokens_in(source);
    assert_eq!(tokens.len(), 6);
    assert_eq!(
        misnamed_tokens(&tokens, &[("BOX", "a size")]),
        ["BAR_STEPS: usize = 8", "RULE: f32 = 1.5", "WASH: f32 = 0.1", "LINE_WIDTH: u8 = 1"]
    );
}
