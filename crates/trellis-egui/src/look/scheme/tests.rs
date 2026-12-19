use egui::Color32;

use super::derive::derived;
use super::*;
use crate::look::contract::{Rule, colour_breaches, palette_breaches};
use crate::look::{Look, mix};
use crate::random::SplitMix64;

/// A brand's scheme: its own colours of every use, a high-contrast value given where the
/// derived one would do, and the accent made the brand's violet (its family derived).
pub(in crate::look) const BRAND: &str = r##"
# A product's colours.
version = 1

[colour.brand]
use = "text"
about = "The product's name"
light = "#6D28D9"
dark = "#C4B5FD"
contrast-light = "#3B0F7A"   # given: darker than the derived one

[colour.brand-fill]
use = "fill"
light = "#F5F3FF"
dark = "#2E1065"

[colour.brand-edge]
use = "border"
light = "#7C3AED"
dark = "#A78BFA"

[colour.lane-gpu]
use = "data"
light = "#0E7490"
dark = "#22D3EE"

[slot.accent]
light = "#6D28D9"
dark = "#6D28D9"
"##;

/// The scheme of `source`, which must read.
fn scheme(source: &str) -> Scheme {
    match Scheme::parse(source) {
        Ok(scheme) => scheme,
        Err(errors) => panic!("the scheme does not read:\n{errors}"),
    }
}

/// The errors of `source`, which must not read.
fn errors(source: &str) -> Vec<SchemeError> {
    match Scheme::parse(source) {
        Ok(_) => panic!("the scheme reads:\n{source}"),
        Err(SchemeErrors(errors)) => errors,
    }
}

/// `body` after `version = 1`.
fn versioned(body: &str) -> String {
    format!("version = 1\n{body}")
}

#[test]
fn a_brand_s_scheme_reads_with_its_values_given_and_derived() {
    let scheme = scheme(BRAND);
    let brand = scheme.colour("brand").expect("declared");
    assert_eq!((brand.usage(), brand.about()), (Usage::Text, Some("The product's name")));
    let [light, dark, glass_light, glass_dark, contrast_light, contrast_dark] = Theme::ALL;
    assert_eq!(brand.value(light), Color32::from_rgb(0x6D, 0x28, 0xD9));
    assert_eq!(brand.value(dark), Color32::from_rgb(0xC4, 0xB5, 0xFD));
    assert_eq!(brand.value(contrast_light), Color32::from_rgb(0x3B, 0x0F, 0x7A), "given wins");
    assert!(brand.is_given(contrast_light) && !brand.is_given(contrast_dark) && !brand.is_given(glass_dark));
    for theme in [glass_light, glass_dark, contrast_dark] {
        let derived =
            derived(Usage::Text, "brand", brand.value(Theme::ALL[usize::from(theme.dark)]), &scheme.palette(theme));
        assert_eq!(brand.value(theme), derived, "{}", theme.name());
    }
    let names: Vec<&str> = scheme.colours().iter().map(Colour::name).collect();
    assert_eq!(names, ["brand", "brand-fill", "brand-edge", "lane-gpu"]);
    assert!(scheme.colour("no-such").is_none());
}

/// Every declared colour keeps its use's contract in every theme, the derived ones too.
#[test]
fn every_declared_colour_keeps_its_use_s_contract_in_every_theme() {
    let scheme = scheme(BRAND);
    for colour in scheme.colours() {
        for theme in Theme::ALL {
            let breaches = colour_breaches(colour.usage(), colour.name(), colour.value(theme), &scheme.palette(theme));
            assert!(breaches.is_empty(), "{} in {}: {breaches:?}", colour.name(), theme.name());
        }
    }
}

/// Acceptance: the palette with the brand's accent (its family derived) keeps the whole
/// contract the built-in palettes keep, in all six themes; the slots it does not change are
/// the built-in ones.
#[test]
fn a_brand_s_accent_keeps_the_built_in_contract_in_every_theme() {
    let scheme = scheme(BRAND);
    assert_eq!(scheme.slots(), ["accent", "accent-ink", "accent-hover", "accent-soft", "accent-solid"]);
    for theme in Theme::ALL {
        let palette = scheme.palette(theme);
        let breaches: Vec<String> = palette_breaches(&palette).iter().map(ToString::to_string).collect();
        assert_eq!(breaches, Vec::<String>::new(), "{}", theme.name());
        let built_in = theme.palette();
        assert_eq!((palette.text, palette.danger, palette.look), (built_in.text, built_in.danger, built_in.look));
    }
    let light = scheme.palette(Theme::ALL[0]);
    assert_eq!(light.accent, Color32::from_rgb(0x6D, 0x28, 0xD9));
    assert_eq!(light.accent_ink, light.accent, "the violet reads as ink on the light grounds");
    assert_ne!(light.accent_soft, LIGHT_SOFT, "the soft fill follows the accent");
}

/// The built-in light theme's soft accent.
const LIGHT_SOFT: Color32 = crate::look::LIGHT.accent_soft;

/// Any slot can change: the grounds, the text, a status colour; a glass theme makes the
/// grounds given translucent.
#[test]
fn any_slot_can_change_and_glass_keeps_its_grounds_translucent() {
    let source = versioned(
        "[slot.page]\nlight = \"#FBF8F1\"\ndark = \"#14120F\"\n\
         [slot.surface]\nlight = \"#FFFDF8\"\ndark = \"#1C1A17\"\n\
         [slot.danger]\nlight = \"#B91C1C\"\ndark = \"#FCA5A5\"\n",
    );
    let scheme = scheme(&source);
    assert!(scheme.slots().contains(&"danger-soft"), "the soft fill follows the danger colour");
    for theme in Theme::ALL {
        let palette = scheme.palette(theme);
        assert!(palette_breaches(&palette).is_empty(), "{}", theme.name());
        if palette.is_glass() {
            assert_eq!((palette.page.a(), palette.surface.a()), (GLASS, GLASS), "{}", theme.name());
        } else {
            assert!(palette.page.is_opaque(), "{}", theme.name());
        }
    }
    assert_eq!(scheme.palette(Theme::ALL[0]).page, Color32::from_rgb(0xFB, 0xF8, 0xF1));
}

/// A glass ground's alpha.
const GLASS: u8 = crate::look::GLASS_ALPHA;

/// Acceptance: changes that would break the contract are refused, each error naming its slot,
/// its theme, the rule, the contrast found and the one asked.
#[test]
fn slots_that_break_the_contract_are_refused_with_their_slot_and_theme() {
    let cases = [
        // The soft accent too dark: quieter text on a chosen row does not read.
        ("[slot.accent-soft]\nlight = \"#9CA3AF\"\ndark = \"#1C2A45\"\n", "slot.accent-soft", "light"),
        // A danger too light to read on the light grounds.
        ("[slot.danger]\nlight = \"#FCA5A5\"\ndark = \"#F87171\"\n", "slot.danger", "light"),
        // Grey text on the dark grounds.
        ("[slot.text]\nlight = \"#18181B\"\ndark = \"#52525B\"\n", "slot.text", "dark"),
        // Dark text on the accent.
        ("[slot.on-accent]\nlight = \"#1E1E1E\"\ndark = \"#FFFFFF\"\n", "slot.on-accent", "light"),
        // A given high-contrast value that does not reach 7:1.
        (
            "[slot.warning]\nlight = \"#AF500A\"\ndark = \"#FBBF24\"\ncontrast-light = \"#AF500A\"\n",
            "slot.warning",
            "contrast-light",
        ),
        // A warm light plot: the series' hues no longer stand out from it at 3:1.
        ("[slot.plot]\nlight = \"#F5F0E6\"\ndark = \"#18181B\"\n", "slot.plot", "light"),
        // A dark plot too light: the dark theme's hues are lost on it.
        ("[slot.plot]\nlight = \"#FFFFFF\"\ndark = \"#5A5A60\"\n", "slot.plot", "dark"),
        // A help icon as light as the light grounds, hovered and at rest.
        ("[slot.info-ink]\nlight = \"#B8BEC2\"\ndark = \"#ACB5BA\"\n", "slot.info-ink", "light"),
        // A mid-grey canvas: neither black nor white status text reads on it at 7:1.
        ("[slot.canvas]\nlight = \"#777777\"\ndark = \"#777777\"\n", "slot.canvas", "dark"),
    ];
    for (body, slot, theme) in cases {
        let errors = errors(&versioned(body));
        let found = errors.iter().find_map(|error| match error {
            SchemeError::Contrast { colour, theme: at, breach } if colour == slot && at.name() == theme => Some(breach),
            _ => None,
        });
        let Some(breach) = found else { panic!("{slot} in {theme} not refused: {errors:?}") };
        assert!(breach.ratio < breach.least);
        let message = SchemeErrors(errors.clone()).to_string();
        assert!(message.contains(slot) && message.contains(theme), "{message}");
        assert!(message.contains(breach.rule.describe()) && message.contains(&format!("{}:1", breach.least)));
    }
}

/// A scheme's body, what its error must be, and words its message must say.
type Case = (&'static str, fn(&SchemeError) -> bool, &'static [&'static str]);

/// Every kind of mistake in writing a scheme is an error naming its line, colour and theme.
#[test]
fn a_scheme_written_wrong_is_an_error_naming_where() {
    let cases: [Case; 14] = [
        ("[colour.a]\nuse = text\n", |e| matches!(e, SchemeError::Syntax { line: 3, .. }), &["line 3"]),
        ("[colour.a\n", |e| matches!(e, SchemeError::Syntax { line: 2, .. }), &["line 2"]),
        (
            "[colour.a]\nuse = \"text\"\nlight = \"#000000\"\ndark = \"#FFFFFF\"\nshade = \"#000000\"\n",
            |e| matches!(e, SchemeError::UnknownKey { line: 6, key, .. } if key == "shade"),
            &["a", "shade"],
        ),
        ("[palette.a]\n", |e| matches!(e, SchemeError::UnknownTable { line: 2, .. }), &["palette.a"]),
        (
            "[colour.a]\nuse = \"text\"\nlight = \"#12345\"\ndark = \"#FFFFFF\"\n",
            |e| matches!(e, SchemeError::BadValue { colour, theme: Some(t), .. } if colour == "a" && t.name() == "light"),
            &["a", "light", "#12345"],
        ),
        (
            "[colour.a]\nuse = \"text\"\nlight = \"#18181B\"\ndark = \"#GGGGGG\"\n",
            |e| matches!(e, SchemeError::BadValue { theme: Some(t), .. } if t.name() == "dark"),
            &["dark", "#GGGGGG"],
        ),
        (
            "[colour.a]\nuse = \"text\"\nlight = \"#18181BFF\"\ndark = \"#FFFFFF\"\n",
            |e| matches!(e, SchemeError::BadValue { .. }),
            &["#18181BFF"],
        ),
        (
            "[colour.a]\nuse = \"text\"\nlight = \"#18181B\"\ndark = \"#ECECEF\"\n[colour.a]\n",
            |e| matches!(e, SchemeError::Duplicate { line: 6, key: None, .. }),
            &["a declared twice"],
        ),
        (
            "[colour.a]\nuse = \"text\"\nuse = \"fill\"\n",
            |e| matches!(e, SchemeError::Duplicate { line: 4, key: Some(_), .. }),
            &["`use` given twice"],
        ),
        ("[colour.Brand]\n", |e| matches!(e, SchemeError::BadName { .. }), &["Brand"]),
        (
            "[colour.a]\nuse = \"paint\"\nlight = \"#18181B\"\ndark = \"#ECECEF\"\n",
            |e| matches!(e, SchemeError::UnknownUse { .. }),
            &["a", "paint"],
        ),
        (
            "[colour.a]\nlight = \"#18181B\"\ndark = \"#ECECEF\"\n",
            |e| matches!(e, SchemeError::MissingUse { .. }),
            &["a"],
        ),
        ("[slot.accent-glow]\n", |e| matches!(e, SchemeError::UnknownSlot { .. }), &["accent-glow"]),
        (
            "[colour.a]\nuse = \"text\"\nlight = \"#18181B\"\n",
            |e| matches!(e, SchemeError::Missing { colour, theme } if colour == "a" && theme.name() == "dark"),
            &["a", "dark"],
        ),
    ];
    for (body, expected, words) in cases {
        let errors = errors(&versioned(body));
        let error = errors.iter().find(|error| expected(error));
        let Some(error) = error else { panic!("{body}: {errors:?}") };
        let message = error.to_string();
        assert!(words.iter().all(|word| message.contains(word)), "{body}: {message}");
    }
}

/// The version comes first and is 1.
#[test]
fn a_scheme_has_version_one_first() {
    assert!(errors("[colour.a]\n").contains(&SchemeError::NoVersion));
    assert!(matches!(&errors("version = 2\n")[..], [SchemeError::Version { line: 1, found }] if found == "2"));
    assert!(errors("colours = 1\n").iter().any(|error| matches!(error, SchemeError::UnknownKey { .. })));
    assert!(Scheme::parse("version = 1 # the first\n").is_ok_and(|scheme| scheme.colours().is_empty()));
    assert_eq!(Scheme::parse("version = 1\n").map(|scheme| scheme.palette(Theme::ALL[3])), Ok(Theme::ALL[3].palette()));
}

/// Acceptance: a value given that falls short of its use's contract is an error naming the
/// colour, the theme, the rule and the contrasts: text that is too light in high contrast,
/// a glass value that a white desktop washes out, a fill too dark for text.
#[test]
fn colours_that_fall_short_name_their_colour_and_theme() {
    let cases = [
        (
            "[colour.brand]\nuse = \"text\"\nlight = \"#6D28D9\"\ndark = \"#C4B5FD\"\ncontrast-light = \"#7C3AED\"\n",
            "brand",
            "contrast-light",
            Rule::Ink,
        ),
        (
            "[colour.brand]\nuse = \"text\"\nlight = \"#6D28D9\"\ndark = \"#C4B5FD\"\nglass-dark = \"#7C6CA8\"\n",
            "brand",
            "glass-dark",
            Rule::Ink,
        ),
        ("[colour.hero]\nuse = \"fill\"\nlight = \"#6D28D9\"\ndark = \"#2E1065\"\n", "hero", "light", Rule::Fill),
        ("[colour.edge]\nuse = \"border\"\nlight = \"#E4E4E7\"\ndark = \"#A78BFA\"\n", "edge", "light", Rule::Edge),
        ("[colour.lane]\nuse = \"data\"\nlight = \"#0E7490\"\ndark = \"#164E63\"\n", "lane", "dark", Rule::Data),
    ];
    for (body, name, theme, rule) in cases {
        let errors = errors(&versioned(body));
        let found = errors.iter().any(|error| {
            matches!(error, SchemeError::Contrast { colour, theme: at, breach }
                if colour == name && at.name() == theme && breach.rule == rule)
        });
        assert!(found, "{name} in {theme}: {errors:?}");
        let message = SchemeErrors(errors).to_string();
        assert!(message.contains(&format!("{name} in {theme}: {}", rule.describe())), "{message}");
    }
}

/// Every error is returned at once, not only the first.
#[test]
fn every_error_is_returned_at_once() {
    let body = "[colour.a]\nuse = \"text\"\nlight = \"#12345\"\ndark = \"#ECECEF\"\n\
                [colour.b]\nuse = \"text\"\nlight = \"#18181B\"\n\
                [slot.nothing]\n";
    let errors = errors(&versioned(body));
    assert!(errors.iter().any(|e| matches!(e, SchemeError::BadValue { .. })), "{errors:?}");
    assert!(errors.iter().any(|e| matches!(e, SchemeError::Missing { .. })), "{errors:?}");
    assert!(errors.iter().any(|e| matches!(e, SchemeError::UnknownSlot { .. })), "{errors:?}");
    assert_eq!(SchemeErrors(errors.clone()).to_string().lines().count(), errors.len());
}

/// Reading never panics: every prefix of a scheme, and schemes with lines dropped, doubled or
/// cut at random.
#[test]
fn reading_any_text_never_panics() {
    for end in 0..=BRAND.len() {
        if let Some(prefix) = BRAND.get(..end) {
            let _ = Scheme::parse(prefix);
        }
    }
    let lines: Vec<&str> = BRAND.lines().collect();
    let mut rng = SplitMix64::new(38);
    for _ in 0..200 {
        let mut text = String::new();
        for line in &lines {
            match rng.below(6) {
                0 => {}
                1 => text.push_str(&format!("{line}\n{line}\n")),
                2 => text.push_str(&format!("{}\n", line.get(..rng.below(line.len() + 1)).unwrap_or(line))),
                _ => text.push_str(&format!("{line}\n")),
            }
        }
        let _ = Scheme::parse(&text);
    }
    for odd in ["", "=", "[", "]", "[.]", "[colour.]", "a = \"", "version = ", "\u{feff}version = 1", "[colour.é]"] {
        let _ = Scheme::parse(odd);
    }
}

/// A left-out value is derived so that it keeps its use's contract in every theme, whatever
/// the colour it starts from, and the same every time.
#[test]
fn derived_values_keep_their_use_s_contract_from_any_colour() {
    for hue in 0..24 {
        for lightness in [0.25_f32, 0.5, 0.75] {
            let base = hue_colour(hue as f32 / 24.0, lightness);
            for usage in Usage::ALL {
                for theme in Theme::ALL {
                    let palette = theme.palette();
                    let value = derived(usage, "x", base, &palette);
                    assert_eq!(value, derived(usage, "x", base, &palette), "the same every time");
                    let breaches = colour_breaches(usage, "x", value, &palette);
                    assert!(breaches.is_empty(), "{base:?} as {} in {}: {breaches:?}", usage.name(), theme.name());
                }
            }
        }
    }
}

/// A colour of `hue` (0 to 1 round the wheel) at `lightness` (0 black to 1 white), by mixing
/// the wheel's fully saturated colour with black or white.
fn hue_colour(hue: f32, lightness: f32) -> Color32 {
    let wheel = |offset: f32| {
        let x = ((hue + offset).fract() * 6.0 - 3.0).abs() - 1.0;
        (x.clamp(0.0, 1.0) * 255.0) as u8
    };
    let pure = Color32::from_rgb(wheel(0.0), wheel(2.0 / 3.0), wheel(1.0 / 3.0));
    if lightness < 0.5 {
        mix(Color32::BLACK, pure, lightness * 2.0)
    } else {
        mix(pure, Color32::WHITE, lightness * 2.0 - 1.0)
    }
}

/// The scheme's palettes are what a theme draws with once changed: the look and light or
/// dark stay the theme's.
#[test]
fn a_scheme_s_palettes_keep_their_theme() {
    let scheme = scheme(BRAND);
    for theme in Theme::ALL {
        let palette = scheme.palette(theme);
        assert_eq!((palette.dark, palette.look), (theme.dark, theme.look.effective()));
    }
    let high_glass =
        Theme { look: Look { material: crate::look::Material::Glass, ..Look::HIGH_CONTRAST }, dark: false };
    assert_eq!(scheme.palette(high_glass), scheme.palette(Theme::ALL[4]), "high contrast drops glass");
    assert!(slot_names().any(|name| name == "on-accent-solid"));
    assert_eq!(slot_names().count(), 32);
}
