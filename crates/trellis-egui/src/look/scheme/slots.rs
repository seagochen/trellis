//! The palette's slots by the names a colour scheme writes them in: a [`Palette`] field's name
//! with hyphens (`accent_ink` is `accent-ink`), and the families a slot's members are derived
//! in when only the family's lead is given.

use egui::Color32;

use super::super::Palette;

/// A slot's place in the palette: reads and writes its colour.
type Field = fn(&mut Palette) -> &mut Color32;

/// Every colour slot of a palette, by name, in the palette's order.
const SLOTS: [(&str, Field); 32] = [
    ("page", |p| &mut p.page),
    ("surface", |p| &mut p.surface),
    ("muted", |p| &mut p.muted),
    ("border", |p| &mut p.border),
    ("border-strong", |p| &mut p.border_strong),
    ("text", |p| &mut p.text),
    ("text-muted", |p| &mut p.text_muted),
    ("accent", |p| &mut p.accent),
    ("accent-ink", |p| &mut p.accent_ink),
    ("accent-hover", |p| &mut p.accent_hover),
    ("accent-soft", |p| &mut p.accent_soft),
    ("on-accent", |p| &mut p.on_accent),
    ("accent-solid", |p| &mut p.accent_solid),
    ("on-accent-solid", |p| &mut p.on_accent_solid),
    ("danger", |p| &mut p.danger),
    ("danger-soft", |p| &mut p.danger_soft),
    ("on-danger", |p| &mut p.on_danger),
    ("success", |p| &mut p.success),
    ("success-solid", |p| &mut p.success_solid),
    ("on-success", |p| &mut p.on_success),
    ("success-soft", |p| &mut p.success_soft),
    ("warning", |p| &mut p.warning),
    ("warning-solid", |p| &mut p.warning_solid),
    ("on-warning", |p| &mut p.on_warning),
    ("warning-soft", |p| &mut p.warning_soft),
    ("overlay-neutral", |p| &mut p.overlay_neutral),
    ("on-overlay-neutral", |p| &mut p.on_overlay_neutral),
    ("info-ink", |p| &mut p.info_ink),
    ("canvas", |p| &mut p.canvas),
    ("plot", |p| &mut p.plot),
    ("log", |p| &mut p.log),
    ("log-ink", |p| &mut p.log_ink),
];

/// One of the palette's colour slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Slot(usize);

impl Slot {
    /// The slot named `name` as a scheme writes it; `None` for no slot.
    pub(crate) fn named(name: &str) -> Option<Slot> {
        SLOTS.iter().position(|(slot, _)| *slot == name).map(Slot)
    }

    /// Its name as a scheme writes it.
    pub(crate) fn name(self) -> &'static str {
        SLOTS.get(self.0).map_or("", |(name, _)| name)
    }

    /// Its colour in `palette`.
    pub(crate) fn of(self, palette: &Palette) -> Color32 {
        let mut copy = *palette;
        SLOTS.get(self.0).map_or(Color32::PLACEHOLDER, |(_, field)| *field(&mut copy))
    }

    /// `palette` with this slot in `colour`.
    pub(crate) fn set(self, palette: &mut Palette, colour: Color32) {
        if let Some((_, field)) = SLOTS.get(self.0) {
            *field(palette) = colour;
        }
    }

    /// Whether it is one of the grounds a glass theme makes translucent: the page, the
    /// surface and the muted ground.
    pub(crate) fn is_ground(self) -> bool {
        self.0 < 3
    }
}

/// How a family's member is derived from its lead when the scheme gives the lead and not it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Derive {
    /// The lead's tint on the surface, moved towards the surface until text, quieter text
    /// (and, with `true` or under high contrast, the lead as ink) read on it.
    Soft(bool),
    /// The lead moved towards the text until it reads on every ground and on the soft fill
    /// named.
    Ink(&'static str),
    /// The lead moved away from the text it carries (the slot named) by a hover's mix.
    Hover(&'static str),
    /// The lead moved towards the shade until the text it carries (the slot named) reads on
    /// it at rest, hovered and pressed.
    Solid(&'static str),
}

/// The families, as `(lead, member, how)`, in the order their members are derived: a soft
/// fill before the ink that must read on it.
pub(crate) const FAMILIES: [(&str, &str, Derive); 9] = [
    ("accent", "accent-soft", Derive::Soft(false)),
    ("accent", "accent-ink", Derive::Ink("accent-soft")),
    ("accent", "accent-hover", Derive::Hover("on-accent")),
    ("accent", "accent-solid", Derive::Solid("on-accent-solid")),
    ("danger", "danger-soft", Derive::Soft(true)),
    ("success", "success-soft", Derive::Soft(true)),
    ("success", "success-solid", Derive::Solid("on-success")),
    ("warning", "warning-soft", Derive::Soft(true)),
    ("warning", "warning-solid", Derive::Solid("on-warning")),
];

/// Every slot's name, in the palette's order.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    SLOTS.iter().map(|(name, _)| *name)
}
