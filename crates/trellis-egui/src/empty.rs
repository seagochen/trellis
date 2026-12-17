//! Empty views measured at the available width before centering.
use crate::theme::Theme;
use egui::{Color32, Rect, RichText, Sense, Ui, UiBuilder, Vec2};

/// Point size of an empty view's title.
pub const HEADLINE_SIZE: f32 = 18.0;

/// Draw the icon, title, description and optional actions. The actions
/// participate in an invisible disabled measurement pass before display.
/// An unbounded scroll area takes only the measured content height.
pub fn empty_state(
    ui: &mut Ui,
    colours: Theme,
    icon: Option<impl Fn(&Ui, Rect, Color32)>,
    title: Option<&str>,
    body: &str,
    mut actions: impl FnMut(&mut Ui),
) -> Rect {
    let mut content = |ui: &mut Ui| {
        ui.vertical_centered(|ui| {
            if let Some(paint) = &icon {
                let (circle, _) = ui.allocate_exact_size(Vec2::splat(88.0), Sense::hover());
                ui.painter().circle_filled(circle.center(), 44.0, colours.accent_soft);
                paint(ui, Rect::from_center_size(circle.center(), Vec2::splat(48.0)), colours.accent);
                ui.add_space(12.0);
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
