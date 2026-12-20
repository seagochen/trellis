//! A desktop framework for egui programs: one look, one set of components and
//! icons, one program shell. Enable each module with its namesake feature:
//!
//! - `i18n`: words in eight languages, the one interface language, labels fitted to English;
//! - `i18n-test-isolation`: `i18n` with each test thread's language its own, for a program's
//!   test binaries (a dev-dependency);
//! - `fonts`: the system's fonts, CJK ones on the Latin baseline;
//! - `winframe`: the Windows title bar a program draws itself, the system's material behind a
//!   window (Mica, Acrylic, vibrancy) and its settings about a window's look (high contrast,
//!   less transparency);
//! - `egui`: the look, the components, the icons and the shell (title bar, menu bar, command
//!   centre, workbench), and the live view (`egui::live`) of frames from any thread;
//! - `egui-testing`: `egui` with what its components' tests share (`egui::testing`): a context
//!   in each theme, frames with pointer and key events, the shapes painted; for a program's
//!   test binaries (a dev-dependency);
//! - `live-wgpu`: `egui` with the live view's GPU source, a target texture a program's wgpu
//!   renderer draws into (`egui::live::gpu`);
//! - `markdown`: Markdown drawn in the look;
//! - `files`: the system's file dialogs, without blocking the window;
//! - `colormap`: the display ranges and colour maps of charts and numeric images (grayscale,
//!   viridis, inferno, turbo, jet, ironbow, hot) as pure functions of numbers, without egui:
//!   a program with no user interface ranges and colours its pictures exactly as a chart does;
//! - `chart`: statistical charts drawn in the look: columnar data, their statistics, axis
//!   ticks, eleven kinds of chart, live data in a rolling frame, and the range picker over a
//!   histogram and a colour bar; turns `colormap` on;
//! - `annotate`: shapes drawn and edited over a canvas: polygons, boxes upright and turned,
//!   points, their hit tests and handles, the tools that place and edit them. A program's own
//!   pixel editing builds on `egui::canvas` and `egui::texture`, whose documents show how.
//!
//! The gallery (`examples/gallery`, `cargo run -p trellis-gallery`) shows every part in both
//! themes and every language, and writes each page as a PNG with `--shots <folder>`.

#[cfg(feature = "annotate")]
pub use trellis_annotate as annotate;
#[cfg(feature = "chart")]
pub use trellis_chart as chart;
#[cfg(feature = "colormap")]
pub use trellis_colormap as colormap;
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
