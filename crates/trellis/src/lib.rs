//! A desktop framework for egui programs: one look, one set of components and
//! icons, one program shell. Enable each module with its namesake feature:
//!
//! - `i18n`: words in eight languages, the one interface language, labels fitted to English;
//! - `fonts`: the system's fonts, CJK ones on the Latin baseline;
//! - `winframe`: the Windows title bar a program draws itself;
//! - `egui`: the look, the components, the icons and the shell (title bar, menu bar, command
//!   centre, workbench), and the live view (`egui::live`) of frames from any thread;
//! - `live-wgpu`: `egui` with the live view's GPU source, a target texture a program's wgpu
//!   renderer draws into (`egui::live::gpu`);
//! - `markdown`: Markdown drawn in the look;
//! - `files`: the system's file dialogs, without blocking the window;
//! - `chart`: statistical charts: columnar data, their statistics, axis ticks;
//! - `annotate`: shapes and pixel layers drawn and edited over a canvas: polygons, boxes
//!   upright and turned, their hit tests and handles, the tools that place and edit them, a
//!   layer painted with a brush, mask clean-up and outlines, pixel selections.
//!
//! The gallery (`examples/gallery`, `cargo run -p trellis-gallery`) shows every part in both
//! themes and every language, and writes each page as a PNG with `--shots <folder>`.

#[cfg(feature = "annotate")]
pub use trellis_annotate as annotate;
#[cfg(feature = "chart")]
pub use trellis_chart as chart;
#[cfg(feature = "egui")]
pub use trellis_egui as egui;
#[cfg(feature = "files")]
pub use trellis_files as files;
#[cfg(feature = "fonts")]
pub use trellis_fonts as fonts;
#[cfg(feature = "i18n")]
pub use trellis_i18n as i18n;
#[cfg(feature = "markdown")]
pub use trellis_markdown as markdown;
#[cfg(feature = "winframe")]
pub use trellis_winframe as winframe;
