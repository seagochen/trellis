//! How much room what is pressed takes ([`Density`]): one setting of the look, kept in the
//! context beside it, which every row, tab, button and field reads.

use egui::{Margin, Ui, Vec2};

use super::shell::TITLE_BAR_HEIGHT;
use super::tokens::*;

/// What the interface is pressed with, which decides how tall its rows, tabs, buttons and
/// fields are. Kept in the context ([`Density::install`]); a program laid out for touch installs
/// [`Density::Touch`], and nothing else in it names a size for a finger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Density {
    /// A pointer: the look's own sizes.
    #[default]
    Pointer,
    /// A finger: nothing pressed is under [`TOUCH_SIZE`], and what a pointer only shows while
    /// over a row is always there.
    Touch,
}

impl Density {
    /// Keep this density in `ctx` for [`Density::of`], and give egui's own controls its size in
    /// both of egui's styles; the look installed stays. Doing it again with the same one changes
    /// nothing, so a program may ask for it every frame.
    pub fn install(self, ctx: &egui::Context) {
        if Self::of_ctx(ctx) == self {
            return;
        }
        ctx.data_mut(|data| data.insert_temp(density_id(), self));
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            ctx.style_mut_of(theme, |style| self.apply(&mut style.spacing));
        }
        ctx.request_repaint();
    }

    /// The density of the context `ui` is drawn in; a pointer's before any is installed.
    pub fn of(ui: &Ui) -> Self {
        Self::of_ctx(ui.ctx())
    }

    /// The density installed in `ctx` ([`Density::install`]).
    pub fn of_ctx(ctx: &egui::Context) -> Self {
        ctx.data(|data| data.get_temp(density_id())).unwrap_or_default()
    }

    /// Whether the interface is pressed with a finger.
    pub fn is_touch(self) -> bool {
        self == Self::Touch
    }

    /// The size egui's own controls take.
    pub(super) fn apply(self, spacing: &mut egui::style::Spacing) {
        spacing.interact_size = Vec2::new(ROW_HEIGHT + SPACE_M, self.control_height());
    }

    /// `pointer`, or for a finger at least [`TOUCH_SIZE`].
    fn size(self, pointer: f32) -> f32 {
        if self.is_touch() { pointer.max(TOUCH_SIZE) } else { pointer }
    }

    /// The height of a button, input or tab ([`CONTROL_HEIGHT`]).
    pub fn control_height(self) -> f32 {
        self.size(CONTROL_HEIGHT)
    }

    /// The height of a row of a tree, a list or a menu ([`ROW_HEIGHT`]).
    pub fn row_height(self) -> f32 {
        self.size(ROW_HEIGHT)
    }

    /// The height of a tall row of a side navigation ([`NAV_ROW_HEIGHT`]).
    pub fn nav_row_height(self) -> f32 {
        self.size(NAV_ROW_HEIGHT)
    }

    /// The side of a tool button showing only an icon ([`ACTION_SIZE`]).
    pub fn action_size(self) -> f32 {
        self.size(ACTION_SIZE)
    }

    /// The side of the × of a notice, a tab or a row ([`DISMISS_SIZE`]).
    pub fn dismiss_size(self) -> f32 {
        self.size(DISMISS_SIZE)
    }

    /// The height of a part's title row and of a tab strip ([`TAB_HEIGHT`]), and of a bar of
    /// tool buttons.
    pub fn title_height(self) -> f32 {
        self.size(TITLE_BAR_HEIGHT)
    }

    /// The inner margin of a text field ([`FIELD_MARGIN`]), a line of body text in it as tall
    /// as a control.
    pub fn field_margin(self) -> Margin {
        if self.is_touch() { FIELD_MARGIN_TOUCH } else { FIELD_MARGIN }
    }

    /// The inner margin of a search box ([`SEARCH_MARGIN`]).
    pub fn search_margin(self) -> Margin {
        if self.is_touch() { FIELD_MARGIN_TOUCH } else { SEARCH_MARGIN }
    }
}

/// Where the context keeps the [`Density`] installed.
fn density_id() -> egui::Id {
    egui::Id::new("trellis-density")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Look;

    /// A pointer's sizes are the look's own, and installing the look or the density in either
    /// order, or going back, leaves the same styles.
    #[test]
    fn a_pointer_s_sizes_are_the_look_s_and_a_finger_s_never_under_the_touch_size() {
        let pointer = Density::Pointer;
        assert_eq!(pointer.control_height(), CONTROL_HEIGHT);
        assert_eq!(pointer.row_height(), ROW_HEIGHT);
        assert_eq!(pointer.nav_row_height(), NAV_ROW_HEIGHT);
        assert_eq!(pointer.action_size(), ACTION_SIZE);
        assert_eq!(pointer.dismiss_size(), DISMISS_SIZE);
        assert_eq!(pointer.title_height(), TITLE_BAR_HEIGHT);
        assert_eq!((pointer.field_margin(), pointer.search_margin()), (FIELD_MARGIN, SEARCH_MARGIN));
        let touch = Density::Touch;
        for size in [
            touch.control_height(),
            touch.row_height(),
            touch.nav_row_height(),
            touch.action_size(),
            touch.dismiss_size(),
            touch.title_height(),
        ] {
            assert_eq!(size, TOUCH_SIZE);
        }
        let ctx = egui::Context::default();
        Look::STANDARD.install(&ctx);
        let styles = |ctx: &egui::Context| [egui::Theme::Light, egui::Theme::Dark].map(|theme| ctx.style_of(theme));
        let before = styles(&ctx);
        Density::Touch.install(&ctx);
        assert_eq!(styles(&ctx).map(|style| style.spacing.interact_size.y), [TOUCH_SIZE; 2]);
        Look::STANDARD.install(&ctx);
        assert_eq!(styles(&ctx).map(|style| style.spacing.interact_size.y), [TOUCH_SIZE; 2], "the look keeps it");
        Density::Pointer.install(&ctx);
        assert_eq!(styles(&ctx), before);
    }

    #[test]
    fn a_field_is_as_tall_as_what_a_finger_presses() {
        let ctx = crate::testing::themed(false);
        Density::Touch.install(&ctx);
        crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
            let mut text = String::from("x");
            let heights = [
                ui.add(crate::controls::text_field(&mut text)).rect.height(),
                ui.add(crate::controls::search_field(&mut text, "Find", 200.0)).rect.height(),
                crate::controls::secondary_button(ui, "OK").rect.height(),
                crate::controls::Button::new("OK").compact().show(ui).rect.height(),
                crate::controls::toggle(ui, &mut true, "On").rect.height(),
                crate::nav::tab(ui, "Log", None, false).rect.height(),
            ];
            for height in heights {
                assert!((TOUCH_SIZE..=TOUCH_SIZE + 3.0).contains(&height), "{heights:?}");
            }
        });
    }
}
