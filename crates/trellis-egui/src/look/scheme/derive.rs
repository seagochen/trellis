//! A scheme's tables made into its palettes and colours: the values left out derived, every
//! theme checked against the contract.

use std::collections::BTreeMap;

use egui::Color32;

use super::super::contract::{self, colour_breaches, palette_breaches, step_until};
use super::super::palette::translucent;
use super::super::{
    MIX_HOVER, MIX_PRESS, Palette, SCHEME_STEPS, TEXT_CONTRAST, Theme, contrast_ratio, ink_on, least_contrast, mix,
    opaque,
};
use super::parse::{Kind, Table};
use super::slots::{Derive, FAMILIES, Slot};
use super::{Colour, Scheme, SchemeError, Usage};

/// The values of a slot or colour in each theme of [`Theme::ALL`], where given.
type Values = [Option<Color32>; 6];

/// `tables` made into a scheme, and every error found: a light or dark value left out, a
/// colour without its use, a theme whose palette or colour falls short of the contract.
pub(super) fn build(tables: &[Table]) -> (Scheme, Vec<SchemeError>) {
    let mut errors = Vec::new();
    for table in tables {
        for theme in &Theme::ALL[..2] {
            if table.values[theme_at(*theme)].is_none() {
                errors.push(SchemeError::Missing { colour: table.label(), theme: *theme });
            }
        }
    }
    let given: BTreeMap<Slot, Values> = tables
        .iter()
        .filter(|table| table.kind == Kind::Slot)
        .filter_map(|table| Some((Slot::named(&table.name)?, table.values)))
        .collect();
    let (palettes, changed) = palettes(&given, &mut errors);
    let colours = tables
        .iter()
        .filter(|table| table.kind == Kind::Colour)
        .filter_map(|table| colour(table, &palettes, &mut errors))
        .collect();
    let slots = changed.into_iter().map(Slot::name).collect();
    (Scheme { colours, slots, palettes }, errors)
}

/// `theme`'s place in [`Theme::ALL`].
fn theme_at(theme: Theme) -> usize {
    super::theme_index(theme)
}

/// Every theme's palette with the slots `given` changes, its family members derived, and the
/// slots changed; each palette's breaches of the contract go to `errors`.
fn palettes(given: &BTreeMap<Slot, Values>, errors: &mut Vec<SchemeError>) -> ([Palette; 6], Vec<Slot>) {
    let mut palettes = Theme::ALL.map(Theme::palette);
    if given.is_empty() {
        return (palettes, Vec::new());
    }
    let mut changed: Vec<Slot> = given.keys().copied().collect();
    for (at, theme) in Theme::ALL.into_iter().enumerate().take(2) {
        let palette = standard(theme, at, given, &mut changed);
        report(theme, &palette, &changed, errors);
        palettes[at] = palette;
    }
    changed.sort();
    changed.dedup();
    for (at, theme) in Theme::ALL.into_iter().enumerate().skip(2) {
        let base = palettes[at % 2];
        let palette = stepped(theme, at, &base, given);
        report(theme, &palette, &changed, errors);
        palettes[at] = palette;
    }
    (palettes, changed)
}

/// The light or dark `theme`'s palette (at `at` in [`Theme::ALL`]): the values given, then
/// each family member whose lead is given and it not, derived; those go into `changed`.
fn standard(theme: Theme, at: usize, given: &BTreeMap<Slot, Values>, changed: &mut Vec<Slot>) -> Palette {
    let mut palette = theme.palette();
    for (slot, values) in given {
        if let Some(colour) = values[at] {
            slot.set(&mut palette, colour);
        }
    }
    changed.extend(families(&mut palette, given));
    palette
}

/// Derive in `palette` each family member whose lead `given` has and it not, from the lead's
/// colour there; the members derived.
fn families(palette: &mut Palette, given: &BTreeMap<Slot, Values>) -> Vec<Slot> {
    let mut derived = Vec::new();
    for (lead, member, how) in FAMILIES {
        let (Some(lead), Some(member)) = (Slot::named(lead), Slot::named(member)) else { continue };
        if given.contains_key(&lead) && !given.contains_key(&member) {
            let colour = derive(how, lead.of(palette), palette);
            member.set(palette, colour);
            derived.push(member);
        }
    }
    derived
}

/// The colour of a family's member derived `how` from its lead's `lead` in `palette`.
fn derive(how: Derive, lead: Color32, palette: &Palette) -> Color32 {
    let named = |name: &str| Slot::named(name).map_or(palette.text, |slot| slot.of(palette));
    let floor = palette.ink_floor();
    match how {
        Derive::Soft(lead_reads) => {
            let surface = opaque(palette.surface);
            let reads = |fill: Color32| {
                contrast_ratio(palette.text, fill) >= TEXT_CONTRAST
                    && contrast_ratio(palette.text_muted, fill) >= floor
                    && (!(lead_reads || palette.is_high_contrast()) || contrast_ratio(lead, fill) >= floor)
            };
            step_until(palette.tint(lead), surface, SCHEME_STEPS, reads).unwrap_or(surface)
        }
        Derive::Ink(soft) => {
            let soft = named(soft);
            let grounds = contract::grounds(palette).map(|(_, ground)| ground);
            let reads =
                |ink: Color32| grounds.iter().chain([&soft]).all(|ground| least_contrast(ink, *ground) >= floor);
            step_until(lead, palette.text, SCHEME_STEPS, reads).unwrap_or(palette.text)
        }
        Derive::Hover(on) => mix(lead, ink_on(named(on)), MIX_HOVER),
        Derive::Solid(on) => {
            let (on, shade) = (named(on), palette.shade());
            let reads = |fill: Color32| {
                [fill, mix(fill, shade, MIX_HOVER), mix(fill, shade, MIX_PRESS)]
                    .iter()
                    .all(|shown| contrast_ratio(*shown, on) >= floor)
            };
            step_until(lead, shade, SCHEME_STEPS, reads).unwrap_or(shade)
        }
    }
}

/// A glass or high-contrast `theme`'s palette (at `at` in [`Theme::ALL`]): the values given
/// for it, every other slot given moved from `base` (its light or dark palette) towards the
/// theme's built-in value, all by the same step, and the family members derived from their
/// leads there; the first step whose palette keeps the contract. When none does, the slots
/// not given for the theme are its built-in ones.
fn stepped(theme: Theme, at: usize, base: &Palette, given: &BTreeMap<Slot, Values>) -> Palette {
    let built_in = theme.palette();
    let at_step = |step: u8, members: bool| {
        let mut palette = built_in;
        let amount = f32::from(step) / f32::from(SCHEME_STEPS);
        for (slot, values) in given {
            let colour = values[at].unwrap_or_else(|| mix(opaque(slot.of(base)), opaque(slot.of(&built_in)), amount));
            let ground = slot.is_ground() && palette.is_glass();
            slot.set(&mut palette, if ground { translucent(colour) } else { colour });
        }
        if members {
            families(&mut palette, given);
        }
        palette
    };
    (0..=SCHEME_STEPS)
        .map(|step| at_step(step, true))
        .find(|palette| palette_breaches(palette).is_empty())
        .unwrap_or_else(|| at_step(SCHEME_STEPS, false))
}

/// Each breach of `palette`'s contract as an error of the slot it is about: the changed slot
/// among its ink and ground, the ink's when both or neither.
fn report(theme: Theme, palette: &Palette, changed: &[Slot], errors: &mut Vec<SchemeError>) {
    for breach in palette_breaches(palette) {
        let slot = |name: &str| name.split(' ').next().and_then(Slot::named);
        let is_changed = |slot: &Option<Slot>| slot.is_some_and(|slot| changed.contains(&slot));
        let (ink, ground) = (slot(&breach.ink), slot(&breach.ground));
        let named = if !is_changed(&ink) && is_changed(&ground) { ground } else { ink };
        let colour = format!("slot.{}", named.map_or_else(|| breach.ink.clone(), |slot| slot.name().to_string()));
        errors.push(SchemeError::Contrast { colour, theme, breach });
    }
}

/// The colour `table` declares in every theme of `palettes`: its light and dark values, the
/// others given or derived; `None`, with the error, when it has no use or no light or dark
/// value. Each value's breaches of its use's contract go to `errors`.
fn colour(table: &Table, palettes: &[Palette; 6], errors: &mut Vec<SchemeError>) -> Option<Colour> {
    let Some(usage) = table.usage else {
        errors.push(SchemeError::MissingUse { colour: table.label() });
        return None;
    };
    let (light, dark) = (table.values[0]?, table.values[1]?);
    let mut values = [Color32::PLACEHOLDER; 6];
    for (at, theme) in Theme::ALL.into_iter().enumerate() {
        let palette = &palettes[at];
        let base = if at % 2 == 0 { light } else { dark };
        let value = table.values[at].unwrap_or_else(|| derived(usage, &table.name, base, palette));
        for breach in colour_breaches(usage, &table.name, value, palette) {
            errors.push(SchemeError::Contrast { colour: table.label(), theme, breach });
        }
        values[at] = value;
    }
    let given = table.values.map(|value| value.is_some());
    Some(Colour { name: table.name.clone(), usage, about: table.about.clone(), values, given })
}

/// A colour of `usage` named `name` left out of a theme: `base` (its light or dark value)
/// moved towards the theme's text (a fill: its opaque surface) until it keeps its use's
/// contract in `palette`.
pub(super) fn derived(usage: Usage, name: &str, base: Color32, palette: &Palette) -> Color32 {
    let toward = if usage == Usage::Fill { opaque(palette.surface) } else { palette.text };
    let keeps = |colour: Color32| colour_breaches(usage, name, colour, palette).is_empty();
    step_until(base, toward, SCHEME_STEPS, keeps).unwrap_or(toward)
}
