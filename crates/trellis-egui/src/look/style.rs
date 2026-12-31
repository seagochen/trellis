//! egui's styles made from a palette ([`apply`]), installed for both of egui's themes with the
//! look kept in the context ([`Look::install`]), and the shadows under windows, menus and cards.

use egui::{Color32, CornerRadius, FontFamily, FontId, Shadow, Stroke, TextStyle, Ui, Vec2};

use super::colour::opaque;
use super::tokens::*;
use super::{Density, Look, Palette, focus};

impl Look {
    /// Install both themes' styles in this look, and keep it in `ctx` for [`Palette::of`] and
    /// [`Look::of_ctx`]: `Look::STANDARD.install(ctx)` at a program's start. Call it again to
    /// change the look; light or dark stays egui's theme (the system's, until the program picks
    /// one). With a [`Scheme`](super::Scheme) installed
    /// ([`Scheme::install`](super::Scheme::install)), the styles take its palettes.
    pub fn install(self, ctx: &egui::Context) {
        let look = self.effective();
        ctx.data_mut(|data| data.insert_temp(look_id(), look));
        let density = Density::of_ctx(ctx);
        for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
            let palette = Palette::in_ctx(ctx, dark);
            ctx.style_mut_of(theme, |style| {
                apply(style, &palette);
                density.apply(&mut style.spacing);
            });
        }
        ctx.add_plugin(focus::FocusRing::default());
    }

    /// The look installed in the context `ui` is drawn in ([`Look::install`]); the standard
    /// one before any is.
    pub fn of(ui: &Ui) -> Look {
        Look::of_ctx(ui.ctx())
    }

    /// The look installed in `ctx` ([`Look::install`]); the standard one before any is.
    pub fn of_ctx(ctx: &egui::Context) -> Look {
        ctx.data(|data| data.get_temp::<Look>(look_id())).unwrap_or_default()
    }
}

/// Where the context keeps the [`Look`] installed.
pub(super) fn look_id() -> egui::Id {
    egui::Id::new("trellis-look")
}

/// Set `style` from `palette`: the type scale, spacing, and every widget state's colours.
pub fn apply(style: &mut egui::Style, palette: &Palette) {
    style.text_styles = [
        (TextStyle::Small, FontId::new(SMALL_SIZE, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(BODY_SIZE, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(BODY_SIZE, FontFamily::Proportional)),
        (TextStyle::Heading, FontId::new(SECTION_SIZE, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(CODE_SIZE, FontFamily::Monospace)),
    ]
    .into();
    apply_spacing(&mut style.spacing);
    style.interaction.tooltip_delay = 0.5;
    style.visuals = visuals(palette);
}

/// The spacing egui's own widgets take.
fn apply_spacing(spacing: &mut egui::style::Spacing) {
    spacing.item_spacing = Vec2::new(SPACE_S, SPACE_S - SPACE_XXS);
    spacing.button_padding = Vec2::new(SPACE_M, SPACE_XS);
    Density::Pointer.apply(spacing);
    spacing.window_margin = WINDOW_MARGIN;
    spacing.menu_margin = POPUP_MARGIN;
    spacing.indent = FOLD_LEAD;
    spacing.combo_width = 120.0;
    spacing.slider_rail_height = SPACE_XS;
    spacing.icon_width = ICON_SIZE;
    spacing.icon_width_inner = 9.0;
    spacing.icon_spacing = SPACE_S - SPACE_XXS;
    spacing.scroll = egui::style::ScrollStyle::floating();
    spacing.scroll.bar_width = 10.0;
    spacing.scroll.floating_width = SPACE_XS;
    spacing.scroll.handle_min_length = 20.0;
}

/// egui's visuals in `palette`.
fn visuals(palette: &Palette) -> egui::Visuals {
    let mut visuals = if palette.is_dark() { egui::Visuals::dark() } else { egui::Visuals::light() };
    visuals.panel_fill = palette.page;
    // Windows, menus and inputs float over content of any colour: opaque in glass too.
    visuals.window_fill = opaque(palette.surface);
    visuals.window_stroke = palette.line(palette.by_contrast(palette.border, palette.border_strong));
    visuals.window_corner_radius = CornerRadius::same(CARD_RADIUS);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS);
    visuals.window_shadow = palette.window_shadow();
    visuals.popup_shadow = palette.popup_shadow();
    visuals.window_highlight_topmost = false;
    visuals.handle_shape = egui::style::HandleShape::Circle;
    visuals.slider_trailing_fill = false;
    visuals.faint_bg_color = palette.muted;
    visuals.extreme_bg_color = opaque(palette.surface);
    visuals.text_edit_bg_color = Some(opaque(palette.surface));
    visuals.code_bg_color = palette.muted;
    visuals.hyperlink_color = palette.accent_ink;
    visuals.error_fg_color = palette.danger;
    visuals.warn_fg_color = palette.warning;
    visuals.weak_text_color = Some(palette.text_muted);
    visuals.override_text_color = None;
    visuals.selection.bg_fill = palette.accent_soft;
    // A focused text field's border: its resting one, the look's ring drawn over it.
    visuals.selection.stroke = palette.line(palette.border_strong);
    visuals.text_cursor.stroke = Stroke::new(2.0, palette.text);
    visuals.collapsing_header_frame = false;
    visuals.striped = false;
    visuals.indent_has_left_vline = false;
    visuals.disabled_alpha = palette.disabled_alpha();
    widget_visuals(&mut visuals.widgets, palette);
    visuals
}

/// Every widget state's colours: inputs and checkboxes take the stronger border so they
/// read as controls; cards keep the soft one.
fn widget_visuals(widgets: &mut egui::style::Widgets, palette: &Palette) {
    let radius = CornerRadius::same(RADIUS);
    widgets.noninteractive.bg_fill = palette.surface;
    widgets.noninteractive.weak_bg_fill = palette.surface;
    widgets.noninteractive.bg_stroke = palette.line(palette.border);
    widgets.noninteractive.fg_stroke = palette.line(palette.text);
    widgets.noninteractive.corner_radius = radius;
    // egui draws a control with the keyboard, one pressed and a drop zone under a dragged
    // thing in the active state: a pressed border in the accent's ink, never the focus ring,
    // which the look adds itself ([`focus_ring_for`]).
    for (state, fill, border) in [
        (&mut widgets.inactive, palette.surface, palette.line(palette.border_strong)),
        (&mut widgets.hovered, palette.muted, palette.line(palette.text_muted)),
        (&mut widgets.active, palette.accent_soft, palette.press_line(palette.accent_ink)),
        (&mut widgets.open, palette.surface, palette.line(palette.accent_ink)),
    ] {
        state.bg_fill = palette.surface;
        state.weak_bg_fill = fill;
        state.bg_stroke = border;
        state.fg_stroke = palette.line(palette.text);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    // Checkbox and radio marks, slider rails.
    widgets.inactive.bg_fill = palette.muted;
    widgets.hovered.bg_fill = palette.muted;
    widgets.active.bg_fill = palette.accent_soft;
}

/// The shadow under a window or dialog.
fn window_shadow(dark: bool) -> Shadow {
    Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(if dark { 140 } else { 22 }) }
}

/// The shadow under a menu or popup.
fn popup_shadow(dark: bool) -> Shadow {
    Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(if dark { 140 } else { 22 }) }
}

/// The shadow under a card the pointer is over.
fn card_shadow(dark: bool) -> Shadow {
    Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if dark { 90 } else { 22 }) }
}

impl Palette {
    /// The shadow under a window or dialog in this theme.
    pub fn window_shadow(&self) -> Shadow {
        window_shadow(self.dark)
    }

    /// The shadow under a menu or popup in this theme.
    pub fn popup_shadow(&self) -> Shadow {
        popup_shadow(self.dark)
    }

    /// The shadow under a card the pointer is over in this theme.
    pub fn card_shadow(&self) -> Shadow {
        card_shadow(self.dark)
    }
}
