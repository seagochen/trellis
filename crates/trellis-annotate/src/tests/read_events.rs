//! The canvas reads only the input that is its own: no key while a text field holds the
//! keyboard, no press that lands on a menu or popup drawn over it.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2, pos2};
use egui_kittest::Harness;
use trellis_egui::canvas::{Canvas, CanvasResponse, Pan};

use crate::tools::{PolygonTool, read_events};

/// A canvas placing a polygon, a field in an area over its corner (a side panel's), and a
/// menu-like area over its middle when `menu`.
struct Page {
    canvas: Canvas,
    polygon: PolygonTool,
    text: String,
    focus_field: bool,
    menu: bool,
    menu_clicked: bool,
    /// Where the menu's item was last drawn.
    menu_item: egui::Rect,
    /// Where the canvas was last drawn.
    canvas_rect: egui::Rect,
}

impl Page {
    fn show(&mut self, ui: &mut egui::Ui) {
        let CanvasResponse { response, view } = self.canvas.show(ui, Vec2::new(200.0, 100.0), Pan::Secondary);
        self.canvas_rect = response.rect;
        egui::Area::new(egui::Id::new("field")).fixed_pos(pos2(5.0, 5.0)).order(egui::Order::Foreground).show(
            ui.ctx(),
            |ui| {
                let field = ui.add(egui::TextEdit::singleline(&mut self.text).desired_width(120.0));
                if std::mem::take(&mut self.focus_field) {
                    field.request_focus();
                }
            },
        );
        if self.menu {
            egui::Area::new(egui::Id::new("menu")).fixed_pos(pos2(250.0, 150.0)).order(egui::Order::Foreground).show(
                ui.ctx(),
                |ui| {
                    let item = trellis_egui::controls::secondary_button(ui, "menu item");
                    self.menu_item = item.rect;
                    if item.clicked() {
                        self.menu_clicked = true;
                    }
                },
            );
        }
        for event in read_events(ui, &response) {
            let _ = self.polygon.event(&view, &event);
        }
    }
}

fn harness() -> Harness<'static, Page> {
    let page = Page {
        canvas: Canvas::default(),
        polygon: PolygonTool::default(),
        text: "abc".into(),
        focus_field: false,
        menu: false,
        menu_clicked: false,
        menu_item: egui::Rect::NOTHING,
        canvas_rect: egui::Rect::NOTHING,
    };
    let mut harness =
        Harness::builder().with_size(Vec2::new(640.0, 400.0)).build_ui_state(|ui, page: &mut Page| page.show(ui), page);
    harness.run_steps(3);
    harness
}

fn click_at(harness: &mut Harness<'_, Page>, at: Pos2) {
    harness.hover_at(at);
    harness.step();
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
}

#[test]
fn backspace_typed_in_a_field_leaves_the_polygon_under_the_pointer_alone() {
    let mut harness = harness();
    for at in [pos2(300.0, 250.0), pos2(400.0, 250.0), pos2(350.0, 320.0)] {
        click_at(&mut harness, at);
    }
    assert_eq!(harness.state().polygon.points().len(), 3, "the canvas takes its own clicks");
    harness.state_mut().focus_field = true;
    harness.run_steps(2);
    // The pointer rests over the canvas, the field has the keyboard.
    harness.hover_at(pos2(500.0, 300.0));
    harness.step();
    harness.key_press(Key::Backspace);
    harness.run_steps(2);
    assert_eq!(harness.state().text, "ab", "the field took the key");
    assert_eq!(harness.state().polygon.points().len(), 3, "the polygon kept its points");
    // With the field let go, the key is the canvas's again.
    harness.ctx.memory_mut(|memory| memory.stop_text_input());
    harness.run_steps(2);
    harness.key_press(Key::Backspace);
    harness.run_steps(2);
    assert_eq!(harness.state().polygon.points().len(), 2, "the key reaches the canvas");
}

#[test]
fn a_click_on_a_menu_over_the_canvas_adds_no_point() {
    let mut harness = harness();
    harness.state_mut().menu = true;
    harness.run_steps(2);
    let item = harness.state().menu_item;
    assert!(harness.state().canvas_rect.contains(item.center()), "the menu lies over the canvas");
    click_at(&mut harness, item.center());
    assert!(harness.state().menu_clicked, "the menu took the click");
    assert!(harness.state().polygon.points().is_empty(), "the canvas did not");
    click_at(&mut harness, pos2(100.0, 300.0));
    assert_eq!(harness.state().polygon.points().len(), 1, "beside the menu the canvas takes it");
}
