//! The egui parts every program built on Trellis shares: its look, its components, its icons
//! and the frame around it. The modules, from the look up:
//!
//! - [`look`]: the one look of every program: the light and dark palettes, the six themes,
//!   the spacing, radius, height and type scales, and egui's styles made from them;
//! - [`text`]: text as people read it: notes wrapped so no line starts with punctuation,
//!   names cut in the middle or shortened to a row, sizes in bytes;
//! - [`controls`]: buttons, tool buttons, fields, chips, sliders, toggles and choice lists;
//! - [`feedback`]: notices, toasts stacked at the window's bottom, banners, callouts, wells,
//!   spinners, the window's notice slot and the notification centre;
//! - [`dialog`]: the dialog builder, the question before a step, and their keyboard and
//!   backdrop rules;
//! - [`nav`]: menu entries, tabs and segmented controls, a side navigation's rows, tree rows,
//!   quick input's rows, a part's title and a section's header, activity and status items;
//! - [`layout`]: a page's chrome, headings, cards and surfaces, card grids, boards, overlays
//!   over pictures, and panels whose edge is dragged;
//! - [`data`]: long lists drawn only where in view, the data table, quick pick and its fuzzy
//!   match;
//! - [`canvas`]: content panned and zoomed in a view, the zoom buttons, the bar under a canvas
//!   with the program's slots, the navigator, labels drawn on the content;
//! - [`live`]: a live picture (video, a camera, a 3D renderer's output) in one view: the
//!   newest frame handed from any thread, or a GPU target rendered with the program's wgpu
//!   device (feature `wgpu`); looked at as a canvas or a 3D scene, with its status in words;
//! - [`texture`]: RGBA bytes checked into an image, and one texture replaced whole or in part;
//! - [`input`]: who this frame's keys and presses belong to: a text field holding the
//!   keyboard, the top layer under a press, no modal or popup above, Escape and Enter taken by
//!   the innermost holder;
//! - [`shortcuts`]: chords, how they read and match, the user's bindings and their conflicts,
//!   the table that changes them and the sheet that lists them;
//! - [`history`]: bounded undo and redo;
//! - [`empty`], [`pager`]: empty views and paging;
//! - [`random`]: a seeded random number generator, the same numbers on every platform: what a
//!   chart resamples with and tests draw operation sequences from;
//! - [`fonts`]: the system's fonts (`trellis-fonts`) installed in an egui context, each
//!   CJK font on the Latin font's baseline;
//! - [`window`]: the window's edges for a program that draws its frame, and the pointer
//!   read behind a dialog;
//! - [`shell`]: the frame around a program: the title bar it draws (the window's buttons, the
//!   space that moves it, the system's frame kept on Windows through `trellis-winframe`), the
//!   window's size around Windows's caption, the menu bar, the command centre, the workbench's
//!   bars, side bar, panel and editing area, split panes, a welcome page and a preferences
//!   window;
//! - [`icons`]: every program's icons, one named set of SVG line art drawn in white and
//!   tinted when drawn, with a lighter copy for depth when large;
//! - [`host_key`]: what the host-key dialog says and shows, in eight languages;
//! - [`conventions`]: the look's rules checked by reading the sources, for Trellis's and each
//!   program's tests;
//! - `testing` (feature `testing`, for `[dev-dependencies]`): what components' tests share: a
//!   context in each [`look::Theme`], frames with pointer and key events, the shapes painted.
//!
//! Every colour and size comes from [`look`]; a program adds its pages, its words and its
//! logo and illustrations, never a look or icons of its own. Where it gives colours at run
//! time (a class's, a colour map's), they enter through [`look::chart::data_colour`]; its own
//! named colours come from a [`look::Scheme`] it installs, checked in every theme.
//! Some state is the whole process's, not one egui `Context`'s, as a process serves one
//! program: the user's shortcut bindings and the shortcut sheet ([`shortcuts`]), and what
//! `trellis-i18n`, `trellis-fonts` and `trellis-winframe` keep. The gallery
//! (`examples/gallery`) shows every module's parts in both themes.
//! Trellis's own words for these parts are in `locales/` ([`words`]).

pub mod canvas;
pub mod controls;
pub mod conventions;
pub mod data;
pub mod dialog;
pub mod empty;
pub mod feedback;
pub mod fonts;
pub mod history;
pub mod host_key;
pub mod icons;
pub mod input;
pub mod layout;
pub mod live;
pub mod look;
pub mod nav;
pub mod pager;
pub mod random;
pub mod shell;
pub mod shortcuts;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod text;
pub mod texture;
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
        assert_eq!(trellis_i18n::testing::same_variables(super::SOURCES), Ok(()));
    }
}
