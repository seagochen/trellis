//! Text as people read it: a note wrapped so that no line starts with full-width punctuation,
//! a long name cut in the middle or shortened to fit a narrow row, a size in bytes as
//! people write it, a label fitted to the room its English text takes.

use std::sync::Arc;

use egui::text::{LayoutJob, LayoutSection, TextFormat, TextWrapping};
use egui::{Color32, FontId, Galley, Painter, Rect, RichText, Ui};
use trellis_i18n::{Arg, Catalog, Fitted};
use unicode_segmentation::UnicodeSegmentation;

use crate::look::{DisabledStyle, Ink, Palette};

/// Full-width punctuation a line must not start with. epaint's line breaker keeps `、` and `。`
/// off a line start, not these.
pub const NO_LINE_START: &str = "，；：！？）」』】》〉";

/// A small muted note, wrapped so that no line starts with [`NO_LINE_START`] punctuation:
/// what a control means, where data goes, the help under a side panel.
pub fn note(ui: &mut Ui, text: impl AsRef<str>) -> egui::Response {
    let palette = Palette::of(ui);
    let text = held_lines(ui, text.as_ref());
    ui.add(egui::Label::new(note_text(&text).color(palette.text_muted)).wrap())
}

/// A note's text style: small.
fn note_text(text: &str) -> RichText {
    RichText::new(text).small()
}

/// `text` with the line breaks [`NO_LINE_START`] needs at `ui`'s width, for small text: a
/// note, a field's hint.
pub fn held_lines(ui: &Ui, text: &str) -> String {
    held_lines_as(ui, text, note_text)
}

/// [`held_lines`] for body text: a dialog's message.
pub fn held_body_lines(ui: &Ui, text: &str) -> String {
    held_lines_as(ui, text, |text: &str| RichText::new(text))
}

/// `text` with line breaks added so that it wraps at `ui`'s width in `style` without a line
/// starting with punctuation.
fn held_lines_as(ui: &Ui, text: &str, style: impl Fn(&str) -> RichText) -> String {
    let rows_of = |text: &str| -> Vec<(usize, bool)> {
        let galley = egui::WidgetText::from(style(text)).into_galley(
            ui,
            Some(egui::TextWrapMode::Wrap),
            ui.available_width(),
            egui::TextStyle::Body,
        );
        galley.rows.iter().map(|row| (row.char_count_including_newline().0, row.ends_with_newline)).collect()
    };
    let mut text = text.to_string();
    for _ in 0..32 {
        let Some((held, punctuation)) = hold_punctuation(&text, &rows_of(&text)) else { break };
        // What follows the punctuation may not fit after the character brought down either (a
        // long path, say): the punctuation then starts a row all the same, and the break only
        // cut a character off. Such a break is not made.
        if starts_wrapped_row(&rows_of(&held), punctuation) {
            break;
        }
        text = held;
    }
    text
}

/// Whether the character at `index` starts a row the layout wrapped (not one after a line
/// break of the text's own); `rows` as for [`hold_punctuation`].
fn starts_wrapped_row(rows: &[(usize, bool)], index: usize) -> bool {
    let mut start = 0;
    let mut after_newline = true;
    for &(length, newline) in rows {
        if start == index {
            return !after_newline;
        }
        start += length;
        after_newline = newline;
    }
    false
}

/// `text` with a line break before the last character of the first wrapped row that the next
/// row's punctuation would otherwise follow, and where that punctuation now is; `rows` are the
/// laid out rows' lengths in characters (newlines included) and whether each ends with a
/// newline. `None` when no row starts with such punctuation.
fn hold_punctuation(text: &str, rows: &[(usize, bool)]) -> Option<(String, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let mut start = 0;
    for &(length, newline) in rows {
        let next = start + length;
        if !newline && length >= 2 && chars.get(next).is_some_and(|c| NO_LINE_START.contains(*c)) {
            let mut held: String = chars[..next - 1].iter().collect();
            held.push('\n');
            held.extend(&chars[next - 1..]);
            return Some((held, next + 1));
        }
        start = next;
    }
    None
}

/// A name's first three visible characters (graphemes), with literal dots only when some were
/// left out: a name in a row too narrow for it.
pub fn abbreviated(text: &str) -> String {
    let mut characters = text.graphemes(true);
    let mut short: String = characters.by_ref().take(3).collect();
    if characters.next().is_some() {
        short.push_str("...");
    }
    short
}

/// `text` on one line in `font` and `ink` (in the theme of the painter's context), cut short
/// with `…` to `width` points when longer (whole when `width` is not finite). The single
/// owner of eliding one line of text; see [`elided_job`].
pub fn elided_galley(painter: &Painter, text: &str, width: f32, font: FontId, ink: Ink) -> Arc<Galley> {
    elided_galley_raw(painter, text, width, font, ink.resolve_ctx(painter.ctx()))
}

/// [`elided_galley`] in a colour a part of Trellis works out itself (a state's, a tag's).
pub(crate) fn elided_galley_raw(painter: &Painter, text: &str, width: f32, font: FontId, ink: Color32) -> Arc<Galley> {
    elided_job(painter, LayoutJob::simple_singleline(text.to_owned(), font, ink), width)
}

/// `job` on one line, cut short with `…` to `width` points when longer (whole when `width` is
/// not finite): for a line of several styles, such as a name followed by a fainter detail.
/// egui fits the cut by the glyphs' widths; where that cut falls inside a grapheme (a letter
/// and its combining marks, an emoji sequence), it moves back to the grapheme's start, so no
/// character is shown half.
pub fn elided_job(painter: &Painter, mut job: LayoutJob, width: f32) -> Arc<Galley> {
    if !width.is_finite() {
        return painter.layout_job(job);
    }
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    let galley = painter.layout_job(job);
    if !galley.elided {
        return galley;
    }
    // A row has a glyph a character, the overflow character last.
    let kept = galley.rows.first().map_or(0, |row| row.glyphs.len().saturating_sub(1));
    let text = galley.job.text.as_str();
    let cut = text.char_indices().nth(kept).map_or(text.len(), |(at, _)| at);
    let start = text.grapheme_indices(true).map(|(at, _)| at).take_while(|at| *at <= cut).last().unwrap_or(0);
    if start == cut {
        return galley;
    }
    painter.layout_job(cut_at(&galley.job, start))
}

/// `job`'s text up to byte `at` and `…` after it, in the style of the section it ends in, on
/// one line without wrapping.
fn cut_at(job: &LayoutJob, at: usize) -> LayoutJob {
    let text = format!("{}…", job.text.get(..at).unwrap_or_default());
    let mut sections: Vec<LayoutSection> = job
        .sections
        .iter()
        .filter(|section| section.byte_range.start.0 < at || (at == 0 && section.byte_range.start.0 == 0))
        .cloned()
        .collect();
    for section in &mut sections {
        section.byte_range.end = section.byte_range.end.0.min(at).into();
    }
    if let Some(last) = sections.last_mut() {
        last.byte_range.end = text.len().into();
    }
    LayoutJob { text, sections, wrap: TextWrapping::default(), ..job.clone() }
}

/// How [`paint`] shortens text that does not fit its rect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shorten {
    /// Whole when it fits, otherwise [`abbreviated`]: a name whose short form is its first
    /// letters (the name itself stays the row's identity).
    Abbreviate,
    /// As much as fits, ending in `…` when cut short: a name whose readable start matters more
    /// than a short form.
    Elide,
    /// Whole when it fits, otherwise not at all: a detail of low priority that the caller also
    /// shows on hover.
    WholeOrNothing,
}

/// Paint `text` at `rect`'s left, centred on its height, `size` points in `ink` (in the theme
/// of the painter's context), clipped inside `rect` and shortened as `shorten` says; where it
/// was painted, so a description after it can use the rest ([`Rect::NOTHING`] when
/// [`Shorten::WholeOrNothing`] left it out).
pub fn paint(painter: &Painter, rect: Rect, text: &str, size: f32, ink: Ink, shorten: Shorten) -> Rect {
    paint_name(painter, rect, text, size, ink.resolve_ctx(painter.ctx()), shorten, None)
}

/// [`paint`] in a colour the caller worked out: the name of a part one acts on (a row's, a
/// header's), drawn in the look's [`DisabledStyle`] instead of `ink` while it has one
/// (`disabled`, [`DisabledStyle::of`]).
pub(crate) fn paint_name(
    painter: &Painter,
    rect: Rect,
    text: &str,
    size: f32,
    ink: Color32,
    shorten: Shorten,
    disabled: Option<DisabledStyle>,
) -> Rect {
    let font = FontId::proportional(size);
    let (format, ink) = match disabled {
        Some(style) => (style.text_format(font), style.text),
        None => (TextFormat::simple(font, ink), ink),
    };
    let lay = |text: String, one_line: bool| {
        let mut job = LayoutJob::single_section(text, format.clone());
        job.break_on_newline = !one_line;
        job
    };
    let galley = match shorten {
        Shorten::Elide => elided_job(painter, lay(text.to_owned(), true), rect.width()),
        Shorten::Abbreviate | Shorten::WholeOrNothing => {
            let full = painter.layout_job(lay(text.to_owned(), false));
            match (full.size().x > rect.width(), shorten) {
                (false, _) => full,
                (true, Shorten::Abbreviate) => painter.layout_job(lay(abbreviated(text), false)),
                (true, _) => return Rect::NOTHING,
            }
        }
    };
    let width = galley.size().x.min(rect.width()).max(0.0);
    let at = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    let height = galley.size().y;
    painter.with_clip_rect(painter.clip_rect().intersect(rect)).galley(at, galley, ink);
    Rect::from_min_size(at, egui::vec2(width, height))
}

/// `name` in `keep` visible characters (graphemes): its start, … and its end, so the end that
/// tells files apart (a number, the suffix) stays.
pub fn middle_cut(name: &str, keep: usize) -> String {
    let graphemes: Vec<&str> = name.graphemes(true).collect();
    if graphemes.len() <= keep {
        return name.to_string();
    }
    let tail = keep * 3 / 5;
    let head = keep.saturating_sub(tail + 1);
    graphemes[..head]
        .iter()
        .copied()
        .chain(std::iter::once("…"))
        .chain(graphemes[graphemes.len() - tail..].iter().copied())
        .collect()
}

/// A size for people: B, KB, MB, GB, TB (powers of 1024), one decimal past bytes.
pub fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// The width of `text` on one line in `font`, as `ui` lays it out.
pub fn width(ui: &Ui, text: &str, font: &FontId) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER).size().x
}

/// Message `id` of `catalog` as it fits the room its English text takes in `font` (an
/// interface laid out for English): the language's full text, else its `.short`, else English
/// ([`Catalog::fitted`]), each measured as `ui` lays it out.
pub fn fit(ui: &Ui, catalog: &Catalog, id: &str, args: &[(&str, Arg<'_>)], font: &FontId) -> Fitted {
    catalog.fitted(id, args, |text| width(ui, text, font))
}

/// A body-text label of message `id` fitted to English's room ([`fit`]): hover text shows the
/// full text when a shorter one is shown, and the accessibility name is always the full text.
pub fn fitted_label(ui: &mut Ui, catalog: &Catalog, id: &str, args: &[(&str, Arg<'_>)]) -> egui::Response {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let fitted = fit(ui, catalog, id, args, &font);
    let response = ui.add(egui::Label::new(RichText::new(&fitted.shown).font(font)).selectable(false));
    named(response, &fitted)
}

/// `response` of a control showing `fitted`: hover text with the full text when the shown one
/// is shorter, and the full text as its accessibility name.
pub fn named(response: egui::Response, fitted: &Fitted) -> egui::Response {
    let full = fitted.full.clone();
    let enabled = response.enabled();
    response.widget_info(move || egui::WidgetInfo::labeled(egui::WidgetType::Label, enabled, full.clone()));
    if fitted.shortened() { response.on_hover_text(&fitted.full) } else { response }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abbreviations_keep_visible_characters_and_short_names() {
        assert_eq!(abbreviated("publication_recovery.rs"), "pub...");
        assert_eq!(abbreviated("中文名称"), "中文名...");
        assert_eq!(abbreviated("a\u{301}👨‍👩‍👧‍👦文件"), "a\u{301}👨‍👩‍👧‍👦文...");
        for name in ["", "中", "ab", "中文名"] {
            assert_eq!(abbreviated(name), name);
        }
    }

    #[test]
    fn names_are_painted_whole_short_or_cut_inside_their_rect() {
        for theme in crate::look::Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
                let ink = Ink::Text;
                let narrow = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(40.0, 20.0));
                let wide = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 20.0));
                let long = "publication_recovery.rs";
                let painter = ui.painter();
                let painted = |rect, shorten| paint(painter, rect, long, 13.0, ink, shorten);
                assert!(painted(narrow, Shorten::Abbreviate).width() <= 40.0);
                assert!(painted(narrow, Shorten::Elide).width() <= 40.0);
                assert_eq!(painted(narrow, Shorten::WholeOrNothing), Rect::NOTHING);
                assert!(painted(wide, Shorten::WholeOrNothing).width() > 40.0);
                assert!(painted(wide, Shorten::Abbreviate).width() > 40.0, "whole when it fits");
                let shown = painted(wide, Shorten::Elide);
                assert!(wide.contains_rect(shown), "inside its rect: {shown:?}");
            });
        }
    }

    /// However narrow, an elided line shows a start of the text that ends between graphemes:
    /// a letter keeps its combining mark, an emoji sequence is shown whole or not at all.
    #[test]
    fn elision_cuts_between_graphemes() {
        let ctx = crate::testing::in_theme(crate::look::Theme::ALL[0]);
        crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
            let ink = Ink::Text;
            for text in ["cafe\u{301} cre\u{300}me bru\u{302}le\u{301}e", "go 👩‍👩‍👧 and 👍🏽 back", "plain ascii name"]
            {
                for width in (0..300).step_by(3) {
                    let galley = elided_galley(ui.painter(), text, width as f32, FontId::proportional(13.0), ink);
                    // A row has a glyph a character (a shaped cluster's continuations included).
                    let glyphs: usize = galley.rows.iter().map(|row| row.glyphs.len()).sum();
                    let shown: String = if galley.elided {
                        galley.job.text.chars().take(glyphs.saturating_sub(1)).chain(std::iter::once('…')).collect()
                    } else {
                        galley.job.text.clone()
                    };
                    let kept = shown.strip_suffix('…').unwrap_or(&shown);
                    assert!(text.starts_with(kept), "{text:?} at {width}: {shown:?}");
                    let whole = kept.len() == text.len() || text.grapheme_indices(true).any(|(at, _)| at == kept.len());
                    assert!(whole, "{text:?} at {width}: cut inside a grapheme ({shown:?})");
                }
                let wide = elided_galley(ui.painter(), text, f32::INFINITY, FontId::proportional(13.0), ink);
                assert!(!wide.elided, "whole when the width is not finite");
            }
        });
    }

    #[test]
    fn punctuation_takes_the_character_before_it_to_the_next_line() {
        let text = "拖动已有的点移动它；看不见的点按 S 跳过";
        assert_eq!(
            hold_punctuation(text, &[(9, false), (12, false)]),
            Some(("拖动已有的点移动\n它；看不见的点按 S 跳过".to_string(), 10))
        );
        assert_eq!(hold_punctuation(text, &[(10, false), (11, false)]), None, "another character starts the row");
        assert_eq!(hold_punctuation("第一行\n；", &[(4, true), (1, false)]), None, "the text's own break is kept");
        assert_eq!(hold_punctuation("它；", &[(1, false), (1, false)]), None, "a one-character row gives nothing");
    }

    #[test]
    fn a_break_that_does_not_help_is_not_made() {
        let text = "导出文件保存在项目的 outputs 文件夹：/home/someone/projects/fruit-detection/outputs";
        let (held, punctuation) = hold_punctuation(text, &[(22, false), (60, false)]).unwrap_or_default();
        assert_eq!(held.chars().nth(punctuation), Some('：'));
        assert!(starts_wrapped_row(&[(22, true), (1, false), (60, false)], punctuation));
        assert!(!starts_wrapped_row(&[(22, true), (62, false)], punctuation));
    }

    fn body_text(text: &str) -> RichText {
        RichText::new(text)
    }

    #[test]
    fn help_text_never_starts_a_line_with_punctuation() {
        let text =
            "按模板顺序点击放下关节点，拖动已有的点移动它；看不见的点按 S 跳过，被遮挡的点 Shift+点击或选中后按 O。"
                .repeat(3);
        let ctx = crate::testing::themed(false);
        crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
            for width in (60..240).step_by(7) {
                ui.scope(|ui| {
                    ui.set_max_width(width as f32);
                    for (held, style) in [
                        (held_lines(ui, &text), note_text as fn(&str) -> RichText),
                        (held_body_lines(ui, &text), body_text as fn(&str) -> RichText),
                    ] {
                        let galley = egui::WidgetText::from(style(&held)).into_galley(
                            ui,
                            Some(egui::TextWrapMode::Wrap),
                            ui.available_width(),
                            egui::TextStyle::Body,
                        );
                        let starts: Vec<char> =
                            galley.rows.iter().filter_map(|row| row.glyphs.first().map(|glyph| glyph.chr)).collect();
                        assert!(!starts.iter().any(|c| NO_LINE_START.contains(*c)), "{width}: {starts:?}");
                    }
                    note(ui, &text);
                });
            }
        });
    }

    #[test]
    fn sizes_read_as_people_write_them() {
        assert_eq!(size_text(512), "512 B");
        assert_eq!(size_text(2048), "2.0 KB");
        assert_eq!(size_text(5 * 1_048_576), "5.0 MB");
        assert_eq!(size_text(3 * 1_073_741_824 / 2), "1.5 GB");
        assert_eq!(size_text(u64::MAX), "16777216.0 TB");
    }

    #[test]
    fn a_long_name_keeps_its_start_and_its_end() {
        assert_eq!(middle_cut("short.txt", 20), "short.txt");
        assert_eq!(middle_cut("a-very-long-file-name-0042.png", 15), "a-ver…-0042.png");
        assert_eq!(middle_cut("中文文件名很长很长很长.txt", 8).chars().count(), 8);
        // A letter with its combining mark, an emoji sequence: kept or cut whole.
        assert_eq!(middle_cut("e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}-01.png", 9), "e\u{301}e\u{301}e\u{301}…1.png");
        assert_eq!(middle_cut("👩‍👩‍👧👩‍👩‍👧👩‍👩‍👧👩‍👩‍👧-1.txt", 6).graphemes(true).count(), 6);
    }

    /// The catalog of the fitted-label tests: French wider than English, with and without a
    /// short form that fits.
    fn fitted_catalog() -> Catalog {
        Catalog::parse(&[
            ("en", "reset = Reset all\nsave = Save\nok = OK"),
            (
                "fr",
                "reset = Tout réinitialiser\n    .short = Réinit.\nsave = Enregistrer\n    .short = Enregistrement\nok = OK",
            ),
            ("ja", "reset = 戻す"),
        ])
    }

    /// Measured with the interface's body font: French's full text is wider than
    /// English's, so its short form shows; one whose short is wider still shows English.
    #[test]
    fn a_fitted_text_is_measured_in_the_interface_font() {
        let catalog = fitted_catalog();
        let ctx = crate::testing::themed(false);
        crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
            let font = egui::TextStyle::Body.resolve(ui.style());
            assert_eq!(font.size, crate::look::BODY_SIZE, "the size comes from the look");
            trellis_i18n::set_thread_language(Some("fr"));
            let english = width(ui, "Reset all", &font);
            assert!(width(ui, "Tout réinitialiser", &font) > english && width(ui, "Réinit.", &font) <= english);
            let reset = fit(ui, &catalog, "reset", &[], &font);
            assert_eq!((reset.shown.as_str(), reset.full.as_str()), ("Réinit.", "Tout réinitialiser"));
            assert_eq!(fit(ui, &catalog, "save", &[], &font).shown, "Save");
            assert_eq!(fit(ui, &catalog, "ok", &[], &font).shown, "OK");
            trellis_i18n::set_thread_language(Some("en"));
            assert_eq!(fit(ui, &catalog, "reset", &[], &font).shown, "Reset all");
        });
    }

    /// The label shows the fitted text in either theme and enabled or not; its accessibility
    /// name is the full text, and hovering it shows the full text.
    #[test]
    fn a_fitted_label_is_named_by_its_full_text() {
        use egui_kittest::kittest::Queryable;
        let catalog = fitted_catalog();
        for (dark, enabled) in [(false, true), (true, true), (false, false), (true, false)] {
            trellis_i18n::set_thread_language(Some("fr"));
            let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(400.0, 120.0)).build_ui(|ui| {
                crate::look::Look::STANDARD.install(ui.ctx());
                ui.ctx().set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
                crate::layout::enabled(ui, enabled, |ui| {
                    fitted_label(ui, &catalog, "reset", &[]);
                    fitted_label(ui, &catalog, "ok", &[]);
                });
            });
            harness.run();
            let label = harness.get_by_label("Tout réinitialiser");
            assert_eq!(
                egui_kittest::kittest::NodeT::accesskit_node(&label).is_disabled(),
                !enabled,
                "dark {dark}, enabled {enabled}"
            );
            harness.get_by_label("OK");
            label.hover();
            harness.run();
            if enabled {
                assert_eq!(harness.query_all_by_label("Tout réinitialiser").count(), 2, "the tooltip");
            }
        }
        trellis_i18n::set_thread_language(Some("en"));
    }
}
