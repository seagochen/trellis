//! The system's fonts installed in an egui context: what
//! `trellis_fonts::resolve` finds, the system's interface and code fonts before egui's when
//! the program asks for them, then the CJK fonts, each moved onto its family's baseline and
//! placed before egui's symbol font; egui's code font comes last, for what no other draws. Only files that read as fonts are installed (the rule
//! of [`trellis_fonts::first_readable`]): a broken file, the program's named font too, is
//! passed over for the next, and egui's own fonts draw where none is left, so a bad file
//! never stops the first frame.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;

use trellis_fonts::{Choice, Resolved, baseline_shift, line_metrics, resolve};

/// egui's last fallback, a symbol font that also draws `（` `）` `！` `？` heavier than the
/// CJK text around them: CJK fonts go before it.
pub const ICON_FONT: &str = "emoji-icon-font";

/// egui's code font, which draws what its interface fonts have no glyph for, the arrows
/// `←` `↑` `→` `↓` among them: the interface's last fallback, after [`ICON_FONT`].
const CODE_FONT: &str = "Hack";

/// The fonts for `choice` ([`definitions`]), installed in `ctx` unless the same choice is
/// there already (its language, named font, general list and system text; a context keeps
/// the choice it was given): the first CJK font used, when one was found.
///
/// A file that is no font (empty, damaged, truncated, a web font) is passed over for the next
/// of its list. So a program learns its [`Choice::named`] font was not used when another path
/// comes back, and that no CJK font was found when none does: egui's own fonts then draw,
/// without CJK glyphs. The system's interface and code fonts fall back to egui's the same way.
pub fn install(ctx: &egui::Context, choice: &Choice<'_>) -> Option<PathBuf> {
    let id = egui::Id::new("trellis-fonts");
    let key = choice_key(choice);
    let installed = ctx.data(|data| data.get_temp::<(u64, Option<PathBuf>)>(id));
    if let Some((_, path)) = installed.filter(|(done, _)| *done == key) {
        return path;
    }
    let (fonts, cjk) = definitions(choice);
    ctx.set_fonts(fonts);
    ctx.data_mut(|data| data.insert_temp(id, (key, cjk.clone())));
    cjk
}

/// What tells one `choice` from another for [`install`]: everything but how files are read.
fn choice_key(choice: &Choice<'_>) -> u64 {
    let mut hasher = DefaultHasher::new();
    (choice.language, choice.named, choice.general, choice.system_text).hash(&mut hasher);
    hasher.finish()
}

/// The fonts for `choice`: the system's interface and code fonts first when it asks for
/// them, then the CJK ones on each family's baseline, then egui's, its code font last in the
/// interface's too; the first CJK font used, when one was found. Each font is one [`resolve`] gives, so it reads as a
/// font; what comes back when one does not is as for [`install`].
pub fn definitions(choice: &Choice<'_>) -> (egui::FontDefinitions, Option<PathBuf>) {
    with(egui::FontDefinitions::default(), &resolve(choice))
}

/// `fonts` with the `resolved` ones added: [`resolve`]'s, each a file that reads as a font.
fn with(mut fonts: egui::FontDefinitions, resolved: &Resolved) -> (egui::FontDefinitions, Option<PathBuf>) {
    for (family, font, name) in [
        (egui::FontFamily::Proportional, &resolved.interface, "interface"),
        (egui::FontFamily::Monospace, &resolved.code, "code"),
    ] {
        if let Some(font) = font {
            fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(font.bytes)));
            fonts.families.entry(family).or_default().insert(0, name.into());
        }
    }
    for cjk in &resolved.cjk {
        add_cjk(&mut fonts, cjk.name, cjk.font.bytes, cjk.index);
    }
    if fonts.font_data.contains_key(CODE_FONT) {
        let names = fonts.families.entry(egui::FontFamily::Proportional).or_default();
        if !names.iter().any(|name| name == CODE_FONT) {
            names.push(CODE_FONT.into());
        }
    }
    let first = resolved.cjk.first().map(|cjk| cjk.font.path.clone());
    (fonts, first)
}

/// Add face `index` of the CJK font `bytes` as `name` to the interface's fonts and as
/// `name-code` to the code's, each on that family's baseline.
fn add_cjk(fonts: &mut egui::FontDefinitions, name: &str, bytes: &'static [u8], index: u32) {
    for (family, name) in
        [(egui::FontFamily::Proportional, name.to_string()), (egui::FontFamily::Monospace, format!("{name}-code"))]
    {
        let primary = fonts
            .families
            .get(&family)
            .and_then(|names| names.first())
            .and_then(|first| fonts.font_data.get(first))
            .and_then(|data| line_metrics(&data.font, data.index));
        let shift = primary.zip(line_metrics(bytes, index)).map_or(0.0, |(primary, own)| baseline_shift(primary, own));
        let mut data = egui::FontData::from_static(bytes);
        data.index = index;
        data.tweak.y_offset_factor = shift;
        fonts.font_data.insert(name.clone(), Arc::new(data));
        add_fallback(fonts.families.entry(family).or_default(), &name);
    }
}

/// Put font `name` in a family's list before [`ICON_FONT`].
fn add_fallback(names: &mut Vec<String>, name: &str) {
    let at = names.iter().position(|existing| existing == ICON_FONT).unwrap_or(names.len());
    names.insert(at, name.into());
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use trellis_fonts::{CjkFont, Font, FontFiles};

    /// Only `named.ttf` and `general.ttf` can be read as fonts, each egui's own Latin font
    /// standing in for a CJK one; the [`BROKEN`] files read, but are no fonts.
    struct StandIn;

    /// Files that read but are no font to draw with: empty, not a font, a web font, truncated.
    const BROKEN: [&str; 4] = ["empty.ttf", "not-a-font.ttf", "web.woff2", "truncated.ttf"];

    impl FontFiles for StandIn {
        fn read(&self, path: &Path) -> Option<&'static [u8]> {
            let font = || -> &'static [u8] {
                Box::leak(egui::FontDefinitions::default().font_data["Ubuntu-Light"].font.to_vec().into_boxed_slice())
            };
            match path.to_str()? {
                "named.ttf" | "general.ttf" => Some(font()),
                "empty.ttf" => Some(b""),
                "not-a-font.ttf" => Some(b"not a font, only text in a file of the wrong kind"),
                // A WOFF2 header: compressed, no font as it is.
                "web.woff2" => Some(b"wOF2\x00\x01\x00\x00\x00\x00\x00\x30\x00\x01\x00\x00\x00\x00\x00\x00"),
                "truncated.ttf" => {
                    let font = font();
                    font.get(..font.len() / 2)
                }
                _ => None,
            }
        }
        fn list(&self, _dir: &Path) -> Vec<PathBuf> {
            Vec::new()
        }
    }

    /// A choice in English with `named` and `general`, the system's text fonts left out.
    fn choice<'a>(named: Option<&'a Path>, general: &'a [&'a str]) -> Choice<'a> {
        Choice::new("en").named(named).general(general).system_text(false).files(&StandIn)
    }

    #[test]
    fn a_changed_named_font_or_general_list_is_installed_in_the_same_language() {
        let ctx = egui::Context::default();
        assert_eq!(install(&ctx, &choice(None, &[])), None);
        let named = Path::new("named.ttf");
        assert_eq!(install(&ctx, &choice(Some(named), &[])), Some(named.to_path_buf()), "the named font");
        assert_eq!(install(&ctx, &choice(None, &["general.ttf"])), Some(PathBuf::from("general.ttf")), "the list");
        assert_eq!(install(&ctx, &choice(None, &[])), None, "back to none");
    }

    /// Without any font of the system's, the arrows are drawn all the same, and by egui's code font
    /// only what no other font has.
    #[test]
    fn arrows_are_drawn_without_a_cjk_font() {
        let (fonts, cjk) = definitions(&choice(None, &[]));
        assert_eq!(cjk, None);
        let own = &egui::FontDefinitions::default().families[&egui::FontFamily::Proportional];
        let names = &fonts.families[&egui::FontFamily::Proportional];
        assert_eq!(names.split_last(), Some((&CODE_FONT.to_string(), own.as_slice())));
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts);
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        // The code's text has them from that font first; `has_glyph` does not say so of its glyphs
        // there, since the sign for a missing one is its own too.
        for arrow in ['←', '↑', '→', '↓'] {
            assert!(ctx.fonts_mut(|fonts| fonts.has_glyph(&egui::FontId::proportional(14.0), arrow)), "{arrow}");
        }
    }

    #[test]
    fn cjk_fonts_go_before_the_symbol_font() {
        let mut names: Vec<String> = ["interface", "Ubuntu-Light", ICON_FONT].map(String::from).to_vec();
        add_fallback(&mut names, "cjk");
        assert_eq!(names, ["interface", "Ubuntu-Light", "cjk", ICON_FONT]);
    }

    /// egui's own Latin font standing in for a CJK one: where it goes is what is checked.
    #[test]
    fn resolved_fonts_are_added_to_both_families_before_the_symbol_font() {
        let defaults = egui::FontDefinitions::default();
        let bytes: &'static [u8] = Box::leak(defaults.font_data["Ubuntu-Light"].font.to_vec().into_boxed_slice());
        let font = Font { path: PathBuf::from("stand-in.ttf"), bytes };
        let resolved = Resolved {
            interface: None,
            code: Some(font.clone()),
            cjk: vec![CjkFont { name: "cjk", font: font.clone(), index: 0 }],
        };
        let (fonts, first) = with(egui::FontDefinitions::default(), &resolved);
        assert_eq!(first, Some(PathBuf::from("stand-in.ttf")));
        let proportional = &fonts.families[&egui::FontFamily::Proportional];
        let monospace = &fonts.families[&egui::FontFamily::Monospace];
        assert_eq!(monospace.first().map(String::as_str), Some("code"));
        for (names, name) in [(proportional, "cjk"), (monospace, "cjk-code")] {
            let (at, icon) = (names.iter().position(|n| n == name), names.iter().position(|n| n == ICON_FONT));
            assert!(
                at.expect("the CJK font is in the family") + 1 == icon.expect("the icon font is in the family"),
                "{names:?}"
            );
        }
        // The same font as the primary: nothing to move.
        assert_eq!(fonts.font_data["cjk-code"].tweak.y_offset_factor, 0.0);
    }

    /// A named font that is no font, the program's own setting kept from an earlier run, is
    /// passed over for the next, or egui's own fonts where none is left; the first frame draws.
    #[test]
    fn a_named_font_that_is_no_font_falls_back_and_the_first_frame_draws() {
        for broken in BROKEN.map(Path::new) {
            let ctx = egui::Context::default();
            let general = ["general.ttf"];
            assert_eq!(
                install(&ctx, &choice(Some(broken), &general)),
                Some(PathBuf::from("general.ttf")),
                "{broken:?}"
            );
            let fresh = egui::Context::default();
            assert_eq!(install(&fresh, &choice(Some(broken), &BROKEN)), None, "{broken:?}: egui's own fonts");
            for ctx in [ctx, fresh] {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    ui.label("字 text");
                });
                assert!(!output.shapes.is_empty(), "{broken:?}: the first frame draws");
                // Its glyphs' texture is there to upload; no renderer here takes it.
                output.textures_delta.clear();
            }
        }
    }
}
