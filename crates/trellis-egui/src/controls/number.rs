//! A number typed or dragged: egui's drag value at a control's height, with a field's margin
//! and a least width from the look, so a number sits level with the text fields and buttons
//! beside it. A program says what the number may be (its range, how fast a drag changes it,
//! its decimals, a unit before or after it); the look says how it is drawn.
//!
//! ```
//! # fn settings(ui: &mut egui::Ui, limit: &mut f64, port: &mut u16) {
//! use trellis_egui::controls::number_field;
//!
//! ui.add(number_field(limit).range(1.0..=512.0).speed(0.5).decimals(1).suffix(" GB"));
//! ui.add(number_field(port).range(1..=u16::MAX));
//! # }
//! ```

use std::ops::RangeInclusive;

use egui::emath::Numeric;
use egui::{Response, Ui, Vec2, Widget};

use crate::look::{Density, DisabledStyle, FIELD_MARGIN, NUMBER_FIELD_WIDTH};

/// A number field: build it with [`number_field`], add it with `ui.add`.
#[must_use = "a number field does nothing until added with ui.add"]
pub struct NumberField<'a> {
    drag: egui::DragValue<'a>,
    width: f32,
}

/// A field showing `value`: dragged across (right or up for more, Shift for finer steps) or
/// clicked to type a number, which is kept when the field loses the keyboard or Enter is
/// pressed. At least [`NUMBER_FIELD_WIDTH`] wide and a control's height. Disabled where the
/// look has a [`DisabledStyle`], drawn in it with a dashed edge.
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's DragValue made here in the look")]
pub fn number_field<N: Numeric>(value: &mut N) -> NumberField<'_> {
    NumberField { drag: egui::DragValue::new(value), width: NUMBER_FIELD_WIDTH }
}

impl<'a> NumberField<'a> {
    /// The values it may take: a drag or a typed number is held within them.
    pub fn range<N: Numeric>(mut self, range: RangeInclusive<N>) -> Self {
        self.drag = self.drag.range(range);
        self
    }

    /// How much the value changes for each point the pointer is dragged.
    pub fn speed(mut self, speed: impl Into<f64>) -> Self {
        self.drag = self.drag.speed(speed);
        self
    }

    /// Text shown before the number (`"× "`, `"± "`), not typed.
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.drag = self.drag.prefix(prefix.into());
        self
    }

    /// Text shown after the number, its unit (`" px"`, `"%"`), not typed.
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.drag = self.drag.suffix(suffix.into());
        self
    }

    /// Show exactly `decimals` digits after the point.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.drag = self.drag.fixed_decimals(decimals);
        self
    }

    /// Show at most `decimals` digits after the point.
    pub fn max_decimals(mut self, decimals: usize) -> Self {
        self.drag = self.drag.max_decimals(decimals);
        self
    }

    /// Show the value as `format` writes it (given the value and the decimals the field would
    /// show), as a time or a word for a special value (`0` as "automatic"). Pair it with
    /// [`NumberField::parser`] when the text it writes is not a plain number.
    pub fn formatter(mut self, format: impl 'a + Fn(f64, RangeInclusive<usize>) -> String) -> Self {
        self.drag = self.drag.custom_formatter(format);
        self
    }

    /// Read what is typed as `parse` says; text it gives no number for leaves the value.
    pub fn parser(mut self, parse: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        self.drag = self.drag.custom_parser(parse);
        self
    }

    /// At least `width` points wide instead of [`NUMBER_FIELD_WIDTH`]: a column of fields of
    /// one width, a field for a long number.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl Widget for NumberField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        ui.scope(|ui| {
            let (height, margin) = (Density::of(ui).control_height(), FIELD_MARGIN);
            let spacing = ui.spacing_mut();
            spacing.interact_size = Vec2::new(self.width, height);
            spacing.button_padding = Vec2::new(f32::from(margin.left), f32::from(margin.top));
            if let Some(style) = DisabledStyle::of(ui) {
                style.apply_edgeless(ui.visuals_mut());
            }
            let response = ui.add(self.drag);
            super::button::outline(ui, &response);
            response
        })
        .inner
    }
}

#[cfg(test)]
mod tests {
    use egui::{Event, Key, Modifiers, Rect, Shape};

    use super::*;
    use crate::look::{Theme, contrast_ratio};
    use crate::testing::{click, frame_ctx, in_theme, key, themed};

    /// The field in every theme: a control's height, at least its least width, its number
    /// reading on its fill, and one focus ring once it has the keyboard.
    #[test]
    fn a_number_field_is_a_control_s_height_and_reads_in_every_theme() {
        for theme in Theme::ALL {
            let palette = theme.palette();
            let ctx = in_theme(theme);
            let mut value = 42_u32;
            let mut field = Rect::NOTHING;
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                field = ui.add(number_field(&mut value).range(0..=100).suffix(" px")).rect;
            });
            assert_eq!(field.height(), crate::look::CONTROL_HEIGHT, "{}", theme.label());
            assert!(field.width() >= NUMBER_FIELD_WIDTH, "{}: {field:?}", theme.label());
            let shapes = crate::testing::shapes(&output.shapes);
            let fill = shapes
                .iter()
                .find_map(|shape| match shape {
                    Shape::Rect(rect) if rect.rect == field => Some(rect.fill),
                    _ => None,
                })
                .expect("the field's fill");
            let ink = shapes
                .iter()
                .find_map(|shape| match shape {
                    Shape::Text(text) => Some(text.galley.job.sections[0].format.color),
                    _ => None,
                })
                .expect("the number");
            let ink = if ink == egui::Color32::PLACEHOLDER { palette.text } else { ink };
            let ratio = contrast_ratio(ink, crate::look::over(fill, palette.page));
            assert!(ratio >= palette.ink_floor(), "{}: {ink:?} on {fill:?}: {ratio:.2}", theme.label());
            let mut value = 7.5_f64;
            let rings = crate::testing::focus_rings(theme, |ui| ui.add(number_field(&mut value)));
            assert_eq!(rings, 1, "{}", theme.label());
        }
    }

    /// A drag to the right adds the speed for each point, held within the range.
    #[test]
    fn a_drag_changes_the_value_by_its_speed_within_its_range() {
        let ctx = themed(false);
        let mut value = 10.0_f64;
        let run = |value: &mut f64, events: Vec<Event>| {
            let mut field = Rect::NOTHING;
            frame_ctx(&ctx, events, |ui| {
                field = ui.add(number_field(value).range(0.0..=20.0).speed(0.5)).rect;
            });
            field
        };
        let from = run(&mut value, Vec::new()).center();
        run(&mut value, vec![Event::PointerMoved(from), crate::testing::pointer(from, true)]);
        for step in 1..=4 {
            run(&mut value, vec![Event::PointerMoved(from + Vec2::new(4.0 * step as f32, 0.0))]);
        }
        run(&mut value, vec![crate::testing::pointer(from + Vec2::new(16.0, 0.0), false)]);
        assert!(value > 10.0 && value <= 20.0, "{value}");
        for step in 1..=8 {
            run(&mut value, vec![Event::PointerMoved(from + Vec2::new(40.0 * step as f32, 0.0))]);
        }
        assert!(value <= 20.0, "{value}");
    }

    /// A click opens the number for typing; what is typed is kept on Enter, held within the
    /// range.
    #[test]
    fn a_typed_number_is_kept_within_the_range() {
        let ctx = themed(true);
        let mut value = 3_i32;
        let run = |value: &mut i32, events: Vec<Event>| {
            let mut field = Rect::NOTHING;
            frame_ctx(&ctx, events, |ui| {
                field = ui.add(number_field(value).range(1..=50)).rect;
            });
            field
        };
        let field = run(&mut value, Vec::new());
        for event in click(field.center()) {
            run(&mut value, vec![event]);
        }
        run(&mut value, Vec::new());
        let select_all =
            Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
        run(&mut value, vec![select_all, Event::Text("80".to_string())]);
        run(&mut value, vec![key(Key::Enter)]);
        run(&mut value, Vec::new());
        assert_eq!(value, 50);
    }
}
