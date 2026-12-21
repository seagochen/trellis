//! How a part that cannot be used now is drawn. Disabled means not operable, never
//! unreadable: in the standard and glass themes egui fades a disabled `Ui`
//! ([`Palette::disabled_alpha`]); under high contrast nothing fades, and a disabled control
//! takes colours of its own ([`DisabledStyle`]) and marks that are not colour (a dashed edge,
//! italic words, a ⊘ after a menu entry), which Trellis's controls draw. The one entry that
//! disables a part of a page is [`layout::enabled`](crate::layout::enabled).

use egui::epaint::{CornerRadiusF32, tessellator::path::rounded_rectangle};
use egui::{Color32, Painter, Pos2, Rect, RichText, Shape, Stroke, Ui, Visuals};

use super::Palette;
use super::colour::opaque;
use super::tokens::*;

/// The colours a disabled control is drawn in under high contrast, where it is not faded: its
/// words and marks at [`TEXT_CONTRAST`] on every ground, apart from the text's colour, the
/// accent and the tones. Only the high-contrast themes have one ([`Palette::disabled_style`]);
/// the others fade a disabled `Ui` instead.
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

    /// `text` in this style's mark for words: italic.
    pub(crate) fn words(text: RichText) -> RichText {
        text.italics()
    }

    /// Paint a dashed edge just inside `rect`, its corners rounded `radius`: a framed control's
    /// (a button, a field, a combo box, a card) or a frameless tool button's.
    pub(crate) fn paint_outline(&self, painter: &Painter, rect: Rect, radius: f32) {
        let inner = rect.shrink(DISABLED_EDGE_WIDTH / 2.0);
        let mut points = Vec::new();
        rounded_rectangle(&mut points, inner, CornerRadiusF32::same(radius));
        if let Some(first) = points.first().copied() {
            points.push(first);
        }
        painter.extend(Shape::dashed_line(&points, self.edge(), DISABLED_DASH, DISABLED_DASH_GAP));
    }

    /// Paint a dashed line under `rect`, along its bottom: a tab's.
    pub(crate) fn paint_underline(&self, painter: &Painter, rect: Rect) {
        let y = rect.bottom() - DISABLED_EDGE_WIDTH / 2.0;
        let points = [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)];
        painter.extend(Shape::dashed_line(&points, self.edge(), DISABLED_DASH, DISABLED_DASH_GAP));
    }

    /// Paint ⊘ in the icon colour, filling the square `rect`: what ends a disabled menu entry.
    pub(crate) fn paint_unavailable(&self, painter: &Painter, rect: Rect) {
        let stroke = Stroke::new(DISABLED_EDGE_WIDTH, self.icon);
        let radius = rect.width().min(rect.height()) / 2.0 - DISABLED_EDGE_WIDTH;
        painter.circle_stroke(rect.center(), radius, stroke);
        let reach = radius * std::f32::consts::FRAC_1_SQRT_2;
        let across = egui::vec2(reach, -reach);
        painter.line_segment([rect.center() - across, rect.center() + across], stroke);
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
