//! The egui parts every program built on Trellis shares (homology#68), moved from Crescent (where
//! homology#29 had put them for AnnotaryCat to use) and from the two programs' own copies:
//!
//! - [`theme`]: the colours one theme is made of, installed by the program, read by the
//!   parts below; [`theme::mix`];
//! - [`fonts`]: the system's fonts (`trellis-fonts`) installed in an egui context, each
//!   CJK font on the Latin font's baseline;
//! - [`window`]: the window's edges for a program that draws its frame, and the pointer
//!   read behind a dialog;
//! - [`title_bar`]: the title bar a program draws: the window's buttons, the space that
//!   moves and maximizes it, the system's frame kept on Windows (`trellis-winframe`);
//! - [`icons`]: SVG icons drawn in white and tinted when drawn (the icons are the program's);
//! - [`widgets`]: small helpers ([`widgets::middle_cut`], [`widgets::size_text`]);
//! - [`host_key`]: what the host-key dialog says and shows, in eight languages.
//!
//! What is a product's stays in it: its colours, its icons, its words, its editor's look.
//! Trellis's own words for these parts are in `locales/` ([`words`]).

pub mod button;
pub mod chip;
pub mod dialog;
pub mod empty;
pub mod field;
pub mod fonts;
pub mod host_key;
pub mod icons;
pub mod pager;
pub mod surface;
pub mod theme;
pub mod title_bar;
pub mod widgets;
pub mod window;

use std::sync::OnceLock;

use trellis_i18n::Catalog;

/// Every language's file of Trellis's own words for these parts, compiled in.
pub const SOURCES: &[(&str, &str)] = &[
    ("en", include_str!("../locales/en.ftl")),
    ("zh-Hans", include_str!("../locales/zh-Hans.ftl")),
    ("zh-Hant-TW", include_str!("../locales/zh-Hant-TW.ftl")),
    ("pt-BR", include_str!("../locales/pt-BR.ftl")),
    ("es", include_str!("../locales/es.ftl")),
    ("ja", include_str!("../locales/ja.ftl")),
    ("ko", include_str!("../locales/ko.ftl")),
    ("fr", include_str!("../locales/fr.ftl")),
];

/// Trellis's own words for these parts, parsed once; shown in the language in effect
/// (`trellis_i18n::set_language`), the program's too.
pub fn words() -> &'static Catalog {
    static WORDS: OnceLock<Catalog> = OnceLock::new();
    WORDS.get_or_init(|| Catalog::parse(SOURCES))
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_language_has_exactly_english_s_words() {
        assert_eq!(trellis_i18n::testing::same_messages(super::SOURCES), Ok(()));
    }
}
