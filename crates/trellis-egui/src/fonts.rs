//! The system's fonts installed in an egui context (homology#68, Crescent's `fonts::install`): what
//! `trellis_fonts::resolve` finds, the system's interface and code fonts before egui's when
//! the program asks for them, then the CJK fonts, each moved onto its family's baseline and
//! placed before egui's symbol font.

use std::path::PathBuf;
use std::sync::Arc;

use trellis_fonts::{Choice, Resolved, baseline_shift, line_metrics, resolve};

/// egui's last fallback, a symbol font that also draws `（` `）` `！` `？` heavier than the
/// CJK text around them: CJK fonts go before it.
pub const ICON_FONT: &str = "emoji-icon-font";

/// The fonts for `choice` ([`definitions`]), installed in `ctx` unless they are there
/// already (a context keeps the language it was given): the first CJK font used, when one
/// was found.
pub fn install(ctx: &egui::Context, choice: &Choice<'_>) -> Option<PathBuf> {
    let id = egui::Id::new("trellis-fonts");
    let key = (choice.language.to_string(), choice.system_text);
    let installed = ctx.data(|data| data.get_temp::<((String, bool), Option<PathBuf>)>(id));
    if let Some((_, path)) = installed.filter(|(done, _)| *done == key) {
        return path;
    }
    let (fonts, cjk) = definitions(choice);
    ctx.set_fonts(fonts);
    ctx.data_mut(|data| data.insert_temp(id, (key, cjk.clone())));
    cjk
}

/// The fonts for `choice`: the system's interface and code fonts first when it asks for
/// them, then the CJK ones on each family's baseline, then egui's; the first CJK font used,
/// when one was found.
pub fn definitions(choice: &Choice<'_>) -> (egui::FontDefinitions, Option<PathBuf>) {
    with(egui::FontDefinitions::default(), &resolve(choice))
}

/// `fonts` with the `resolved` ones added.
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
    #![allow(clippy::unwrap_used)]

    use super::*;
    use trellis_fonts::{CjkFont, Font};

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
            assert!(at.unwrap() + 1 == icon.unwrap(), "{names:?}");
        }
        // The same font as the primary: nothing to move.
        assert_eq!(fonts.font_data["cjk-code"].tweak.y_offset_factor, 0.0);
    }
}
