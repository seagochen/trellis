//! Shared desktop components. Enable each module with its namesake feature.

#[cfg(feature = "egui")]
pub use trellis_egui as egui;
#[cfg(feature = "fonts")]
pub use trellis_fonts as fonts;
#[cfg(feature = "i18n")]
pub use trellis_i18n as i18n;
#[cfg(feature = "winframe")]
pub use trellis_winframe as winframe;
