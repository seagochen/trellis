//! The gallery's colour scheme: its own colours (`colours.toml`), and the brand's palette
//! (`brand.toml`) the look page switches on, the accent and the page made the brand's.

use trellis::egui::look::{self, BorderColour, DataHue, FillColour, Handle, Scheme, SchemeErrors, TextColour};

/// The gallery's own colours.
const COLOURS: &str = include_str!("colours.toml");
/// The slots the brand's palette changes, after the colours.
const BRAND: &str = include_str!("brand.toml");

/// The product's name.
pub const BRAND_INK: TextColour = TextColour::named("brand");
/// Behind the brand's note.
pub const BRAND_FILL: FillColour = FillColour::named("brand-fill");
/// Round the brand's note.
pub const BRAND_EDGE: BorderColour = BorderColour::named("brand-edge");
/// A profiler chart's GPU lane.
pub const LANE_GPU: DataHue = DataHue::named("lane-gpu");
/// Every colour the gallery draws with by name.
pub const ALL: [Handle; 4] =
    [Handle::Text(BRAND_INK), Handle::Fill(BRAND_FILL), Handle::Border(BRAND_EDGE), Handle::Data(LANE_GPU)];

/// The scheme: the gallery's colours, with the brand's palette when `brand`; checked that it
/// declares every colour the gallery draws with.
pub fn scheme(brand: bool) -> Result<Scheme, SchemeErrors> {
    let source = if brand { format!("{COLOURS}\n{BRAND}") } else { COLOURS.to_string() };
    let scheme = Scheme::parse(&source)?;
    scheme.require(&ALL)?;
    Ok(scheme)
}

/// Install the scheme in `ctx`, with the brand's palette when `brand`. A scheme that does not
/// read leaves the one installed and says why on the standard error (the tests read both).
pub fn install(ctx: &egui::Context, brand: bool) {
    match scheme(brand) {
        Ok(scheme) => look::install_scheme(ctx, scheme),
        Err(errors) => eprintln!("trellis-gallery: the colour scheme does not read:\n{errors}"),
    }
}

/// Whether the scheme installed in `ctx` is the brand's palette.
pub fn is_brand(ctx: &egui::Context) -> bool {
    Scheme::of_ctx(ctx).is_some_and(|scheme| !scheme.slots().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use trellis::egui::look::Theme;
    use trellis::egui::look::contract::palette_breaches;

    /// Both schemes read, declare every colour the gallery draws with, and keep the contract in
    /// every theme; only the brand's changes the palette.
    #[test]
    fn the_gallery_s_schemes_read_and_keep_the_contract() {
        for brand in [false, true] {
            let scheme = scheme(brand).unwrap_or_else(|errors| panic!("{errors}"));
            assert_eq!(scheme.slots().is_empty(), !brand);
            for theme in Theme::ALL {
                assert!(palette_breaches(&scheme.palette(theme)).is_empty(), "{}", theme.name());
                if !brand {
                    assert_eq!(scheme.palette(theme), theme.palette(), "{}", theme.name());
                }
            }
        }
    }

    /// Switching the brand on and off changes the scheme installed.
    #[test]
    fn the_brand_switches_on_and_off() {
        let ctx = egui::Context::default();
        install(&ctx, false);
        assert!(Scheme::of_ctx(&ctx).is_some() && !is_brand(&ctx));
        install(&ctx, true);
        assert!(is_brand(&ctx));
        install(&ctx, false);
        assert!(!is_brand(&ctx));
    }
}
