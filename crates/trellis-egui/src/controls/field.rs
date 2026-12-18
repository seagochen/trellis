//! Form fields in the look: a label, the line under a field, text inputs with the CJK margin,
//! a search box, a help icon, and path fields whose file picker is the program's.
//! The words a program shows are its own; the few Trellis says are in `locales/`.

use crate::look::{FIELD_MARGIN, ICON_SIZE, Palette, RADIUS, SEARCH_MARGIN, SPACE_XXS, mix};
use egui::{ImageSource, Response, RichText, TextBuffer, TextEdit, Ui, Vec2};

use super::button::{ButtonVariant, icon_button};
use crate::icons::Icon;

/// A single-line text field with the look's margin.
pub fn text_field(text: &mut dyn TextBuffer) -> TextEdit<'_> {
    TextEdit::singleline(text).margin(FIELD_MARGIN)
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
pub fn field_hint(ui: &mut Ui, text: &str, problem: bool) {
    let text = crate::text::held_lines(ui, text);
    let colours = Palette::of(ui);
    let colour = if problem { colours.danger } else { colours.text_muted };
    ui.add(egui::Label::new(RichText::new(text).small().color(colour)).wrap());
}

/// What is wrong with the field drawn at `rect`: the field outlined in the danger colour, and
/// why under it.
pub fn field_error(ui: &mut Ui, rect: egui::Rect, message: &str) {
    let palette = Palette::of(ui);
    ui.painter().rect_stroke(rect, RADIUS, palette.line(palette.danger), egui::StrokeKind::Outside);
    field_hint(ui, message, true);
}

/// A help `icon` saying `text` on hover, in the information ink (softer until hovered).
pub fn info<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, text: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ICON_SIZE + 4.0, ICON_SIZE + 8.0), egui::Sense::hover());
    let colours = Palette::of(ui);
    let ink = if response.hovered() { colours.info_ink } else { mix(colours.info_ink, colours.surface, 0.18) };
    crate::icons::paint(
        ui.painter(),
        egui::Rect::from_center_size(rect.center(), Vec2::splat(ICON_SIZE)),
        icon.into(),
        ink,
    );
    response.on_hover_text(text);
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

/// A path field with a … button saying `browse` on hover (what it lists: a server's folders),
/// or, while `browsing`, a green ✓ and a red × in its place. Without `browsable` it is the
/// field alone. The field's response and what was asked.
pub fn path_field(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    browse: &str,
    browsing: bool,
    browsable: bool,
) -> (Response, Option<PathAction>) {
    ui.horizontal(|ui| {
        let buttons = match (browsable, browsing) {
            (false, _) => 0.0,
            (true, false) => 1.0,
            (true, true) => 2.0,
        };
        let height = ui.spacing().interact_size.y;
        let width = ui.available_width() - buttons * (height + ui.spacing().item_spacing.x);
        let field = ui.add(text_field(text).hint_text(hint).desired_width(width));
        let size = Vec2::splat(field.rect.height());
        let mut action = (browsing && field.clicked()).then_some(PathAction::Confirm);
        let words = crate::words();
        if browsable && !browsing {
            if icon_button(ui, Icon::Folder, browse, ButtonVariant::Secondary, size).on_hover_text(browse).clicked() {
                action = Some(PathAction::Browse);
            }
        } else if browsable {
            let (keep, back) = (words.text("trellis-ok"), words.text("trellis-cancel"));
            if icon_button(ui, Icon::Check, &keep, ButtonVariant::Success, size).on_hover_text(&keep).clicked() {
                action = Some(PathAction::Confirm);
            }
            if icon_button(ui, Icon::Close, &back, ButtonVariant::Danger, size).on_hover_text(&back).clicked() {
                action = Some(PathAction::Cancel);
            }
        }
        (field, action)
    })
    .inner
}

/// A path field `width` wide and a Browse button. `pick` is the program's file picker: given
/// the field's id and whether Browse was clicked this frame, the path chosen once it answers.
/// The path goes in the field as if typed there, without the field's response saying
/// `changed`. The field's response.
pub fn browse_field(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    width: f32,
    pick: impl FnOnce(&Ui, egui::Id, bool) -> Option<String>,
) -> Response {
    let field = ui.add(text_field(text).hint_text(hint).desired_width(width));
    let clicked = ui.button(crate::words().text("trellis-browse")).clicked();
    if let Some(path) = pick(ui, field.id, clicked) {
        *text = path;
    }
    field
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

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
        for theme in crate::testing::variants() {
            let ctx = theme.ctx();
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

    #[test]
    fn a_path_field_offers_browse_then_keep_and_back() {
        let ctx = themed(true);
        let mut text = String::from("/data");
        let mut run = |events, browsing: bool| {
            let mut shown = (Rect::NOTHING, None);
            frame_ctx(&ctx, events, |ui| {
                ui.set_width(400.0);
                let (field, action) = path_field(ui, &mut text, "Path", "Browse", browsing, true);
                shown = (field.rect, action);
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
                out = (None::<()>, path_field(ui, &mut text, "Path", "Browse", false, false).1)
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
}
