//! How a part that cannot be used now is drawn. Disabled means not operable, never
//! unreadable: in the standard and glass themes egui fades a disabled `Ui`
//! ([`Palette::disabled_alpha`]); under high contrast nothing fades, and a disabled control
//! takes colours of its own ([`DisabledStyle`]) and marks that are not colour (a dashed edge,
//! italic words, a ⊘ after a menu entry), which Trellis's controls draw. The one entry that
//! disables a part of a page is [`layout::enabled`](crate::layout::enabled).

use egui::epaint::{CornerRadiusF32, tessellator::path::rounded_rectangle};
use egui::text::TextFormat;
use egui::{Color32, FontId, Painter, Pos2, Rect, RichText, Shape, Stroke, Ui, Visuals};

use super::Palette;
use super::colour::opaque;
use super::tokens::*;

/// The colours a disabled control is drawn in under high contrast, where it is not faded: its
/// words and marks at [`TEXT_CONTRAST`] on every ground, apart from the text's colour, the
/// accent and the tones. Only the high-contrast themes have one ([`Palette::disabled_style`]);
/// the others fade a disabled `Ui` instead.
///
/// # A program's own control
///
/// A control a program draws itself (allocating its rect and painting it) is drawn disabled
/// the way Trellis's are, through this style alone, never by asking the theme:
///
/// - read [`DisabledStyle::of`] once. `None` (enabled, or a theme that fades) means drawing as
///   always: egui fades a disabled `Ui` once, so a faint ink of the control's own would fade
///   it twice;
/// - `Some(style)`: draw its words with [`DisabledStyle::words`] or
///   [`DisabledStyle::text_format`], its icons in [`DisabledStyle::icon`], and add the mark
///   that is not colour: [`DisabledStyle::paint_outline`] for an edge or a frame (leaving its
///   solid edge out), [`DisabledStyle::paint_underline`] for a tab,
///   [`DisabledStyle::paint_unavailable`] for an entry of a menu. What is not a control (a
///   note, a value read out) keeps its ink;
/// - answer no pointer: egui gives a disabled `Ui`'s responses no hover, press or click, but
///   a control that reads the pointer itself (`ui.rect_contains_pointer`, `ui.input`) asks
///   [`Ui::is_enabled`] first.
///
/// ```
/// use egui::{FontId, Response, Sense, Ui, Vec2, text::LayoutJob};
/// use trellis_egui::layout;
/// use trellis_egui::look::{BODY_SIZE, DisabledStyle, Palette, RADIUS, SPACE_S, Theme};
///
/// /// A framed word that answers a click, filled under the pointer.
/// fn pill(ui: &mut Ui, label: &str) -> Response {
///     let palette = Palette::of(ui);
///     let disabled = DisabledStyle::of(ui);
///     let font = FontId::proportional(BODY_SIZE);
///     let job = match disabled {
///         Some(style) => LayoutJob::single_section(label.to_owned(), style.text_format(font)),
///         None => LayoutJob::simple_singleline(label.to_owned(), font, palette.text),
///     };
///     let galley = ui.painter().layout_job(job);
///     let size = galley.size() + Vec2::splat(2.0 * SPACE_S);
///     let (rect, response) = ui.allocate_exact_size(size, Sense::click());
///     if response.hovered() {
///         // Never while disabled: egui gives the response no hover.
///         ui.painter().rect_filled(rect, RADIUS, palette.muted);
///     }
///     match disabled {
///         Some(style) => style.paint_outline(ui.painter(), rect, f32::from(RADIUS)),
///         None => {
///             let edge = palette.line(palette.border);
///             ui.painter().rect_stroke(rect, RADIUS, edge, egui::StrokeKind::Inside);
///             rect
///         }
///     };
///     ui.painter().galley(rect.center() - galley.size() / 2.0, galley, palette.text);
///     response
/// }
///
/// let ctx = egui::Context::default();
/// let high = Theme::ALL.into_iter().find(|theme| theme.palette().is_high_contrast()).unwrap();
/// high.install(&ctx);
/// let mut output = ctx.run_ui(Default::default(), |ui| {
///     let response = layout::enabled(ui, false, |ui| {
///         assert!(DisabledStyle::of(ui).is_some());
///         pill(ui, "Export")
///     });
///     assert!(!response.inner.clicked());
/// });
/// output.textures_delta.clear(); // A program's renderer takes them.
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisabledStyle {
    /// Its words: a button's, a menu entry's, a tab's, a field's.
    pub text: Color32,
    /// Its icons and marks: a tool button's icon, a tick, the ⊘ after a menu entry.
    pub icon: Color32,
    /// Its edge, which Trellis's controls draw dashed ([`DISABLED_EDGE_WIDTH`]).
    pub border: Color32,
    /// Its fill: the theme's page, so a primary button drops its accent.
    pub background: Color32,
}

impl Palette {
    /// How a disabled control is drawn in this theme: under high contrast its own colours,
    /// else `None`, egui's fade of the disabled `Ui` being the way
    /// ([`Palette::disabled_alpha`]).
    pub fn disabled_style(&self) -> Option<DisabledStyle> {
        let ink = self.by_contrast(None, Some(if self.dark { DISABLED_INK_HIGH_DARK } else { DISABLED_INK_HIGH }))?;
        Some(DisabledStyle { text: ink, icon: ink, border: ink, background: opaque(self.page) })
    }
}

impl DisabledStyle {
    /// The style a control drawn in `ui` takes now: `None` while `ui` is enabled or the theme
    /// fades a disabled `Ui` ([`Palette::disabled_style`]).
    pub fn of(ui: &Ui) -> Option<DisabledStyle> {
        if ui.is_enabled() { None } else { Palette::of(ui).disabled_style() }
    }

    /// egui's controls in `visuals` drawn in this style: every state a control can be in
    /// (resting, hovered, pressed, open) filled with the background, edged in the border (as
    /// wide as before, so nothing moves) and written in the text, so nothing answers the
    /// pointer; what is not a control (labels, notes) keeps its ink.
    pub(crate) fn apply(&self, visuals: &mut Visuals) {
        let widgets = &mut visuals.widgets;
        for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
            state.bg_fill = self.background;
            state.weak_bg_fill = self.background;
            state.bg_stroke = Stroke::new(state.bg_stroke.width, self.border);
            state.fg_stroke = Stroke::new(state.fg_stroke.width, self.text);
            state.expansion = 0.0;
        }
        visuals.text_edit_bg_color = Some(self.background);
        visuals.hyperlink_color = self.text;
        visuals.slider_trailing_fill = false;
    }

    /// [`DisabledStyle::apply`] for a Trellis control that dashes its own edge
    /// ([`DisabledStyle::paint_outline`]): egui's resting edge as wide as ever but unseen.
    pub(crate) fn apply_edgeless(&self, visuals: &mut Visuals) {
        self.apply(visuals);
        visuals.widgets.inactive.bg_stroke.color = Color32::TRANSPARENT;
    }

    /// The dashed edge's stroke.
    fn edge(&self) -> Stroke {
        Stroke::new(DISABLED_EDGE_WIDTH, self.border)
    }

    /// `text` as a disabled control's words in this style: italic, in its text colour. The
    /// words of a control a program draws itself (a button's, a row's, an entry's), never
    /// struck through.
    pub fn words(&self, text: impl Into<RichText>) -> RichText {
        text.into().italics().color(self.text)
    }

    /// The format of a disabled control's words set in `font_id`, for text a program lays
    /// out itself (`LayoutJob`, `Painter::layout_job`): italic, in this style's text colour,
    /// as [`DisabledStyle::words`].
    pub fn text_format(&self, font_id: FontId) -> TextFormat {
        TextFormat { font_id, color: self.text, italics: true, ..Default::default() }
    }

    /// Paint a dashed edge just inside `rect`, its corners rounded `radius`: the edge of a
    /// framed control (a button, a field, a combo box, a card), the frame of a frameless one
    /// (a tool button, a bar's item) and the border of a view (a canvas, a plot). A control
    /// that draws a solid edge of its own leaves it out while disabled, so the dashes are its
    /// only edge. Where it painted: `rect`.
    pub fn paint_outline(&self, painter: &Painter, rect: Rect, radius: f32) -> Rect {
        let inner = rect.shrink(DISABLED_EDGE_WIDTH / 2.0);
        let mut points = Vec::new();
        rounded_rectangle(&mut points, inner, CornerRadiusF32::same(radius));
        if let Some(first) = points.first().copied() {
            points.push(first);
        }
        painter.extend(Shape::dashed_line(&points, self.edge(), DISABLED_DASH, DISABLED_DASH_GAP));
        rect
    }

    /// Paint a dashed line along the bottom of `rect`: a tab's, in place of the line that
    /// marks the tab chosen. Where it painted: the line's strip at `rect`'s bottom.
    pub fn paint_underline(&self, painter: &Painter, rect: Rect) -> Rect {
        let y = rect.bottom() - DISABLED_EDGE_WIDTH / 2.0;
        let points = [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)];
        painter.extend(Shape::dashed_line(&points, self.edge(), DISABLED_DASH, DISABLED_DASH_GAP));
        Rect::from_x_y_ranges(rect.x_range(), rect.bottom() - DISABLED_EDGE_WIDTH..=rect.bottom())
    }

    /// Paint ⊘ in the icon colour, filling the square `rect`: what ends a disabled entry of a
    /// list or a menu. Where it painted: `rect`.
    pub fn paint_unavailable(&self, painter: &Painter, rect: Rect) -> Rect {
        let stroke = Stroke::new(DISABLED_EDGE_WIDTH, self.icon);
        let radius = rect.width().min(rect.height()) / 2.0 - DISABLED_EDGE_WIDTH;
        painter.circle_stroke(rect.center(), radius, stroke);
        let reach = radius * std::f32::consts::FRAC_1_SQRT_2;
        let across = egui::vec2(reach, -reach);
        painter.line_segment([rect.center() - across, rect.center() + across], stroke);
        rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{EDGE_CONTRAST, TEXT_CONTRAST, Theme, contract, contrast_ratio};

    /// Only the two high-contrast themes have a disabled style; the standard and glass ones
    /// fade a disabled `Ui` as egui does, and high contrast does not fade at all.
    #[test]
    fn only_high_contrast_has_a_disabled_style() {
        for theme in Theme::ALL {
            let palette = theme.palette();
            assert_eq!(palette.disabled_style().is_some(), palette.is_high_contrast(), "{}", theme.label());
            let alpha = palette.disabled_alpha();
            assert_eq!(alpha, if palette.is_high_contrast() { 1.0 } else { DISABLED_OPACITY }, "{}", theme.label());
        }
    }

    /// The disabled colours of both high-contrast themes: words and icons at
    /// [`TEXT_CONTRAST`] on the page, the surface and the muted ground, the edge at
    /// [`EDGE_CONTRAST`]; and told from the text and the quieter text by a step of lightness of
    /// at least 1.2:1, apart from the colour itself.
    #[test]
    fn the_disabled_colours_read_and_stand_apart_under_high_contrast() {
        for theme in Theme::ALL.into_iter().filter(|theme| theme.palette().is_high_contrast()) {
            let palette = theme.palette();
            let style = palette.disabled_style().expect("a high-contrast theme has a disabled style");
            for (ground, colour) in contract::grounds(&palette) {
                for (ink, least) in
                    [(style.text, TEXT_CONTRAST), (style.icon, TEXT_CONTRAST), (style.border, EDGE_CONTRAST)]
                {
                    let ratio = contrast_ratio(ink, colour);
                    assert!(ratio >= least, "{} on {ground}: {ratio:.2}", theme.label());
                }
            }
            for other in [palette.text, palette.text_muted] {
                let ratio = contrast_ratio(style.text, other);
                assert!(ratio >= 1.2, "{}: {other:?} {ratio:.2}", theme.label());
            }
            assert_eq!(style.background, palette.page, "{}", theme.label());
        }
    }

    /// The high-contrast light theme's disabled style.
    fn high() -> DisabledStyle {
        Theme::ALL
            .into_iter()
            .find_map(|theme| theme.palette().disabled_style())
            .expect("a high-contrast theme has a disabled style")
    }

    /// What `paint` paints with a painter of a fresh context, as plain shapes.
    fn painted(paint: impl Fn(&Painter) -> Rect) -> (Rect, Vec<Shape>) {
        let ctx = egui::Context::default();
        let mut at = Rect::NOTHING;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| at = paint(ui.painter()));
        output.textures_delta.clear();
        let shapes = crate::testing::shapes(&output.shapes).into_iter().cloned().collect();
        (at, shapes)
    }

    /// A control's words in the style: italic, in its text colour, whatever they were.
    #[test]
    fn words_and_their_format_are_italic_in_the_text_colour() {
        let style = high();
        let mut job = egui::text::LayoutJob::default();
        let words = style.words(RichText::new("Export").strong());
        words.append_to(&mut job, &egui::Style::default(), egui::FontSelection::Default, egui::Align::Min);
        let section = &job.sections[0].format;
        assert!(section.italics);
        assert_eq!(section.color, style.text);
        let format = style.text_format(FontId::proportional(BODY_SIZE));
        assert!(format.italics);
        assert_eq!((format.color, format.font_id.size), (style.text, BODY_SIZE));
    }

    /// The outline is dashes in the border colour and the edge's width, every one inside the
    /// rect, round its whole edge; it says it painted the rect.
    #[test]
    fn the_outline_dashes_the_whole_edge_inside_the_rect() {
        let style = high();
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(80.0, 24.0));
        let (at, shapes) = painted(|painter| style.paint_outline(painter, rect, 4.0));
        assert_eq!(at, rect);
        let mut reach = Rect::NOTHING;
        for shape in &shapes {
            let Shape::LineSegment { points, stroke } = shape else { panic!("not a dash: {shape:?}") };
            assert_eq!(*stroke, Stroke::new(DISABLED_EDGE_WIDTH, style.border));
            for point in points {
                assert!(rect.contains(*point), "{point:?} outside {rect:?}");
                reach = reach.union(Rect::from_min_max(*point, *point));
            }
        }
        // Round 208 points of edge, a dash and a gap every 7: some thirty dashes.
        assert!(shapes.len() > 20, "{} dashes", shapes.len());
        assert!(reach.width() > rect.width() - 2.0 && reach.height() > rect.height() - 2.0, "{reach:?}");
    }

    /// The underline dashes the bottom of the rect alone; ⊘ is a ring and a stroke in the icon
    /// colour inside its square. Each says where it painted.
    #[test]
    fn the_underline_and_the_unavailable_mark_stay_where_they_say() {
        let style = high();
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(60.0, 20.0));
        let (at, shapes) = painted(|painter| style.paint_underline(painter, rect));
        assert!(rect.contains_rect(at) && at.top() >= rect.bottom() - DISABLED_EDGE_WIDTH, "{at:?}");
        assert!(shapes.len() > 4);
        for shape in &shapes {
            let Shape::LineSegment { points, stroke } = shape else { panic!("not a dash: {shape:?}") };
            assert_eq!(stroke.color, style.border);
            assert!(points.iter().all(|point| at.expand(0.01).contains(*point)), "{points:?}");
        }
        let square = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::Vec2::splat(12.0));
        let (at, shapes) = painted(|painter| style.paint_unavailable(painter, square));
        assert_eq!(at, square);
        let ring = shapes.iter().any(|shape| {
            matches!(shape, Shape::Circle(circle) if circle.stroke.color == style.icon && square.contains(circle.center))
        });
        let stroke =
            shapes.iter().any(|shape| matches!(shape, Shape::LineSegment { stroke, .. } if stroke.color == style.icon));
        assert!(ring && stroke, "{shapes:?}");
    }

    /// The contract holds the disabled colours: a palette whose disabled words fall short on a
    /// ground breaks it.
    #[test]
    fn the_contract_holds_the_disabled_colours() {
        let mut palette = Theme::ALL.into_iter().find(|theme| theme.palette().is_high_contrast()).map(Theme::palette);
        let palette = palette.as_mut().expect("a high-contrast theme");
        assert!(contract::palette_breaches(palette).is_empty());
        palette.muted = palette.disabled_style().expect("high contrast").text;
        let breaches = contract::palette_breaches(palette);
        assert!(
            breaches.iter().any(|breach| breach.ink == "disabled text" && breach.ground == "muted"),
            "{breaches:#?}"
        );
    }
}
