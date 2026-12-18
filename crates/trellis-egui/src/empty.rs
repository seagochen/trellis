//! Empty views measured at the available width before centering.
use crate::icons::{self, Icon};
use crate::look::{HEADLINE_SIZE, Palette, SPACE_M};
use egui::{Rect, RichText, Sense, Ui, UiBuilder, Vec2};

/// Side of the soft circle behind an empty view's icon, and of the icon in it.
const BADGE: f32 = 88.0;
/// See [`BADGE`].
const BADGE_ICON: f32 = 48.0;

/// Draw `icon` in a soft circle, `title`, `body` and `actions` (buttons, or nothing; a
/// caller wanting room above them adds it), centred in the space left, which it takes. The
/// actions take part in an invisible measurement pass before display. An unbounded scroll
/// area takes only the measured content height. The group's rect.
pub fn empty_state(
    ui: &mut Ui,
    icon: Option<Icon>,
    title: Option<&str>,
    body: &str,
    mut actions: impl FnMut(&mut Ui),
) -> Rect {
    let colours = Palette::of(ui);
    let mut content = |ui: &mut Ui| {
        ui.vertical_centered(|ui| {
            if let Some(icon) = icon {
                let (circle, _) = ui.allocate_exact_size(Vec2::splat(BADGE), Sense::hover());
                ui.painter().circle_filled(circle.center(), BADGE / 2.0, colours.accent_soft);
                let at = Rect::from_center_size(circle.center(), Vec2::splat(BADGE_ICON));
                icons::paint(ui.painter(), at, icon, colours.accent);
                ui.add_space(SPACE_M);
            }
            if let Some(title) = title {
                ui.label(RichText::new(title).size(HEADLINE_SIZE).strong().color(colours.text));
            }
            ui.label(RichText::new(body).color(colours.text_muted));
            actions(ui);
        });
    };
    let available = ui.available_rect_before_wrap();
    let mut measure = ui.new_child(UiBuilder::new().id_salt("empty-state-measure").max_rect(available).invisible());
    content(&mut measure);
    let room = available.height() - measure.min_rect().height();
    let top = available.top() + if room.is_finite() { (room / 2.0).max(0.0) } else { 0.0 };
    let rect = Rect::from_min_max(egui::pos2(available.left(), top), available.right_bottom());
    let group = ui.scope_builder(UiBuilder::new().id_salt("empty-state").max_rect(rect), content);
    ui.allocate_rect(if room.is_finite() { available } else { group.response.rect }, Sense::hover());
    group.response.rect
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;

    /// The group stays centred in the
    /// space left at any window size, its body wrapped, with or without an action, in both
    /// themes.
    #[test]
    fn an_empty_view_stays_centred_when_resized_and_wrapped() {
        for theme in crate::testing::variants() {
            let ctx = theme.ctx();
            for size in [Vec2::new(800.0, 500.0), Vec2::new(1360.0, 860.0), Vec2::new(2560.0, 1440.0)] {
                for create in [true, false] {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        egui::CentralPanel::default().show(ui, |ui| {
                            // Room for a page's header above, and a body that wraps.
                            ui.add_space(crate::look::SPACE_XXL);
                            let available = ui.available_rect_before_wrap();
                            let icon = if create { Icon::Folder } else { Icon::Search };
                            let body = "Create a project to start annotating. ".repeat(8);
                            let group = empty_state(ui, Some(icon), Some("No projects yet"), &body, |ui| {
                                if create {
                                    ui.add_space(SPACE_M);
                                    let _ = crate::controls::primary_button(ui, "New project");
                                }
                            });
                            assert!((group.center().x - available.center().x).abs() < 1.0);
                            assert!((group.center().y - available.center().y).abs() < 1.0);
                            assert!(group.top() >= available.top());
                            assert!(group.bottom() <= available.bottom());
                        });
                    });
                    output.textures_delta.clear();
                }
            }
        }
    }
}
