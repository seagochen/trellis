//! Form fields in the look: a label, the line under a field, text inputs with the CJK margin,
//! a search box, a help icon, and path fields whose file picker is the program's.
//! The words a program shows are its own; the few Trellis says are in `locales/`.

use crate::look::{FIELD_MARGIN, ICON_SIZE, INFO_BOX, Palette, RADIUS, SEARCH_MARGIN, SPACE_XXS};
use egui::{ImageSource, Response, RichText, TextBuffer, TextEdit, Ui, Vec2};

use super::button::{Button, ButtonVariant};
use crate::icons::Icon;

/// A single-line text field with the look's margin.
pub fn text_field(text: &mut dyn TextBuffer) -> TextEdit<'_> {
    TextEdit::singleline(text).margin(FIELD_MARGIN)
}

/// Select the chars `chars` (char indices) of the text in the field `id`, kept in its state
/// for the field to show: the one place a field's text is selected for the person (a quick
/// pick's prefilled text, a table cell being edited, a name without its suffix).
pub(crate) fn select_chars(ctx: &egui::Context, id: egui::Id, chars: std::ops::Range<usize>) {
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let range =
        egui::text::CCursorRange::two(egui::text::CCursor::new(chars.start), egui::text::CCursor::new(chars.end));
    state.cursor.set_char_range(Some(range));
    state.store(ctx, id);
}

/// A multi-line text field with the look's margin.
pub fn text_area(text: &mut dyn TextBuffer) -> TextEdit<'_> {
    TextEdit::multiline(text).margin(FIELD_MARGIN)
}

/// A search box `width` wide saying `hint` while empty.
pub fn search_field(text: &mut dyn TextBuffer, hint: impl Into<egui::WidgetText>, width: f32) -> TextEdit<'_> {
    TextEdit::singleline(text).margin(SEARCH_MARGIN).hint_text(hint).desired_width(width)
}

/// A form field's label: strong, a red `*` when it must be filled.
pub fn field_label(ui: &mut Ui, text: &str, required: bool) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_XXS;
        ui.label(RichText::new(text).strong());
        if required {
            ui.label(RichText::new("*").color(Palette::of(ui).danger));
        }
    })
    .response
}

/// The line under a form field: what it takes, or (`problem`) what is wrong with what was
/// typed, in the danger colour; small, and no line starts with punctuation.
pub fn field_hint(ui: &mut Ui, text: &str, problem: bool) -> Response {
    let text = crate::text::held_lines(ui, text);
    let colours = Palette::of(ui);
    let colour = if problem { colours.danger } else { colours.text_muted };
    ui.add(egui::Label::new(RichText::new(text).small().color(colour)).wrap())
}

/// What is wrong with the field drawn at `rect`: the field outlined in the danger colour, and
/// why under it; the response is the line saying why.
pub fn field_error(ui: &mut Ui, rect: egui::Rect, message: &str) -> Response {
    let palette = Palette::of(ui);
    ui.painter().rect_stroke(rect, RADIUS, palette.line(palette.danger), egui::StrokeKind::Outside);
    field_hint(ui, message, true)
}

/// A help `icon` saying `text` on hover, in the information ink (softer until hovered).
pub fn info<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, text: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(INFO_BOX, egui::Sense::hover());
    let colours = Palette::of(ui);
    let ink = if response.hovered() { colours.info_ink } else { colours.info_resting() };
    crate::icons::paint_raw(
        ui.painter(),
        egui::Rect::from_center_size(rect.center(), Vec2::splat(ICON_SIZE)),
        icon.into(),
        ink,
    );
    response.on_hover_text(text)
}

/// What a [`path_field`]'s buttons ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathAction {
    /// … : list what is under the path.
    Browse,
    /// ✓, or a click in the field while browsing: keep the path.
    Confirm,
    /// × : go back to the path from before browsing.
    Cancel,
}

/// What a [`path_field`] gives: the field's response and what its buttons asked.
#[derive(Clone, Debug)]
pub struct PathFieldResponse {
    /// The field's response.
    pub response: Response,
    /// What was asked this frame, if anything.
    pub action: Option<PathAction>,
}

/// A path field with a … button saying `browse` on hover (what it lists: a server's folders),
/// or, while `browsing`, a green ✓ and a red × in its place. Without `browsable` it is the
/// field alone. As wide as the space it is in. The field's response and what was asked.
pub fn path_field(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    browse: &str,
    browsing: bool,
    browsable: bool,
) -> PathFieldResponse {
    let buttons = match (browsable, browsing) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    };
    let width = ui.available_width();
    let (response, action) = path_row(ui, text, hint, width, buttons, |ui, field, size| {
        let mut action = (browsing && field.clicked()).then_some(PathAction::Confirm);
        if browsable && !browsing {
            if browse_button(ui, browse, size).clicked() {
                action = Some(PathAction::Browse);
            }
        } else if browsable {
            let words = crate::words();
            let (keep, back) = (words.text("trellis-ok"), words.text("trellis-cancel"));
            if Button::icon_only(Icon::Check, &keep)
                .variant(ButtonVariant::Success)
                .min_size(size)
                .show(ui)
                .on_hover_text(&keep)
                .clicked()
            {
                action = Some(PathAction::Confirm);
            }
            if Button::icon_only(Icon::Close, &back)
                .variant(ButtonVariant::Danger)
                .min_size(size)
                .show(ui)
                .on_hover_text(&back)
                .clicked()
            {
                action = Some(PathAction::Cancel);
            }
        }
        action
    });
    PathFieldResponse { response, action }
}

/// A [`path_field`] `width` wide whose … button opens the program's file picker: `pick`, given
/// the field's id and whether the button was clicked this frame, answers the path chosen once
/// it has one. The path goes in the field as if typed there, without the field's response
/// saying `changed`. The field's response.
pub fn browse_field(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    width: f32,
    pick: impl FnOnce(&Ui, egui::Id, bool) -> Option<String>,
) -> Response {
    let browse = crate::words().text("trellis-browse");
    let (field, clicked) = path_row(ui, text, hint, width, 1, |ui, _, size| browse_button(ui, &browse, size).clicked());
    if let Some(path) = pick(ui, field.id, clicked) {
        *text = path;
    }
    field
}

/// A path field `width` wide in all: the text field, then `buttons` square buttons as tall as
/// it, added by `add` (given the field's response and their size), on one line. The field's
/// response and what `add` answers.
fn path_row<R>(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    width: f32,
    buttons: usize,
    add: impl FnOnce(&mut Ui, &Response, Vec2) -> R,
) -> (Response, R) {
    ui.horizontal(|ui| {
        let height = ui.spacing().interact_size.y;
        let field_width = width - buttons as f32 * (height + ui.spacing().item_spacing.x);
        let field = ui.add(text_field(text).hint_text(hint).desired_width(field_width));
        let answer = add(ui, &field, Vec2::splat(field.rect.height()));
        (field, answer)
    })
    .inner
}

/// The … button of a path field, saying `browse` (accessible name and tooltip).
fn browse_button(ui: &mut Ui, browse: &str, size: Vec2) -> Response {
    Button::icon_only(Icon::Folder, browse).min_size(size).show(ui).on_hover_text(browse)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{click, frame_ctx, themed};
    use egui::Rect;

    #[test]
    fn fields_take_the_look_s_margins() {
        let ctx = themed(false);
        frame_ctx(&ctx, Vec::new(), |ui| {
            let mut text = String::new();
            let plain = ui.add(text_field(&mut text));
            let search = ui.add(search_field(&mut text, "Find", 200.0));
            assert!(search.rect.height() > plain.rect.height(), "the search box is roomier");
            assert!((search.rect.width() - 200.0).abs() < 1.0);
        });
    }

    #[test]
    fn a_label_marks_a_required_field_and_a_hint_says_a_problem_in_red() {
        for theme in crate::look::Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                let plain = field_label(ui, "Name", false);
                let required = field_label(ui, "Name", true);
                assert!(required.rect.width() > plain.rect.width());
                field_hint(ui, "Wrong", true);
                field_error(ui, plain.rect, "Wrong");
            });
            let danger = theme.palette().danger;
            let red = format!("{:?}", output.shapes).matches(&format!("{danger:?}")).count();
            assert!(red >= 2, "the star, the hint and the outline are red");
        }
    }

    /// A help icon at rest is drawn in the look's resting ink, which the contract holds on the
    /// grounds, in each of the six themes.
    #[test]
    fn a_help_icon_rests_in_the_look_s_resting_ink() {
        for theme in crate::look::Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            crate::testing::with_icons(&ctx);
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                info(ui, crate::testing::icon(), "Help");
            });
            let resting = theme.palette().info_resting();
            let drawn = crate::testing::shapes(&output.shapes).iter().any(
                |shape| matches!(shape, egui::Shape::Mesh(mesh) if mesh.vertices.first().is_some_and(|v| v.color == resting)),
            );
            assert!(drawn, "{}: the icon in {resting:?}", theme.name());
        }
    }

    #[test]
    fn a_path_field_offers_browse_then_keep_and_back() {
        let ctx = themed(true);
        let mut text = String::from("/data");
        let mut run = |events, browsing: bool| {
            let mut shown = (Rect::NOTHING, None);
            frame_ctx(&ctx, events, |ui| {
                ui.set_width(400.0);
                let shown_field = path_field(ui, &mut text, "Path", "Browse", browsing, true);
                shown = (shown_field.response.rect, shown_field.action);
            });
            shown
        };
        let (field, _) = run(Vec::new(), false);
        let browse = egui::pos2(field.right() + 16.0, field.center().y);
        let mut asked = None;
        for event in click(browse) {
            asked = asked.or(run(vec![event], false).1);
        }
        assert_eq!(asked, Some(PathAction::Browse));
        let (field, _) = run(Vec::new(), true);
        let keep = egui::pos2(field.right() + field.height() / 2.0 + 4.0, field.center().y);
        let mut asked = None;
        for event in click(keep) {
            asked = asked.or(run(vec![event], true).1);
        }
        assert_eq!(asked, Some(PathAction::Confirm));
        let (_, none) = {
            let mut out = (None, None);
            frame_ctx(&ctx, Vec::new(), |ui| {
                out = (None::<()>, path_field(ui, &mut text, "Path", "Browse", false, false).action)
            });
            out
        };
        assert_eq!(none, None, "not browsable: the field alone");
    }

    #[test]
    fn a_browse_field_takes_what_the_picker_answers() {
        let ctx = themed(false);
        let mut text = String::new();
        frame_ctx(&ctx, Vec::new(), |ui| {
            let field = browse_field(ui, &mut text, "Folder", 200.0, |_, _, clicked| {
                assert!(!clicked);
                Some("/picked".to_string())
            });
            assert!(!field.changed());
        });
        assert_eq!(text, "/picked");
    }

    #[test]
    fn a_browse_field_is_a_path_field_its_button_on_the_field_s_line() {
        for theme in crate::look::Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            let mut text = String::new();
            let field = std::cell::Cell::new(Rect::NOTHING);
            let asked = std::cell::Cell::new(false);
            let mut run = |events| {
                frame_ctx(&ctx, events, |ui| {
                    let shown = browse_field(ui, &mut text, "Folder", 300.0, |_, _, clicked| {
                        asked.set(asked.get() | clicked);
                        None
                    });
                    field.set(shown.rect);
                });
            };
            run(Vec::new());
            let field = field.get();
            assert!(field.width() < 300.0 - field.height(), "{}: the button within the width", theme.name());
            for event in click(egui::pos2(field.right() + field.height() / 2.0 + 4.0, field.center().y)) {
                run(vec![event]);
            }
            assert!(asked.get(), "{}: the button beside the field, on its line", theme.name());
        }
    }
}
