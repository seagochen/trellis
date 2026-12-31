# Trellis

**English** | [简体中文](README.zh-CN.md)

Trellis is a desktop application framework for [egui](https://github.com/emilk/egui): one look, one set of components, one icon set and one application shell, shared by every program built on it. Their colours, sizes, type, button icons and window shell all come from here; each program supplies only its pages, data, wording, logo and illustrations, and the entries of its menus and commands. Connection management and host-key trust decisions are left to the program.

A program depends only on the entry crate `trellis`. Every feature is off by default; turn on the ones named in the table (the live view's GPU source is the extra feature `live-wgpu`).

| Module | What it gives |
|---|---|
| i18n | Fluent messages in eight languages with fallback, one language state per process, the system locale, wording chosen to fit the English text's width, language-pack checks |
| fonts | System font lookup, CJK font ordering and baselines; files are read through the source the program passes (`LocalFiles` reads this computer's disk, each file once per process) |
| winframe | The window's ties to the system: the native Windows frame around a drawn title bar and its hit testing (one window per process, the first one installed), the system material behind a window (Mica, Acrylic, vibrancy) and the system's settings about a window's look (high contrast, reduce transparency) |
| egui | The single look `look` (light and dark palettes in solid or glass material and standard or high contrast; spacing, radius, height and type scales), components (controls, feedback, dialog, text, nav, layout, data, canvas, shortcuts, history), the one icon set `icons`, the application shell `shell` (title bar, menu bar, command centre, workbench, split panes, welcome page, preferences window), the host-key dialog, and `conventions`, a source check each repository's tests call |
| egui · live | A live picture in one view with its status: CPU frames that any thread puts into a slot keeping the newest, or (feature `live-wgpu`) a wgpu target texture the program's own renderer draws into, shown without a copy; 2D mode pans and zooms it on a canvas, 3D mode hands the pointer, wheel and keys to the program's camera. Decoding and streaming stay the program's |
| markdown | Markdown rendering: tables, code blocks, formulas, Mermaid flowcharts; the host supplies link opening and code colouring |
| files | The system's file dialogs, opened without blocking the window |
| chart | Statistical charts after seaborn's statistics and declarative mapping, drawn with egui's painter: a columnar `Frame`; eleven kinds (scatter, line, hist, kde, ecdf, bar, count, box, violin, heatmap, reg) with hue, size and style semantics, legend, hover tips, zoom and pan, a table view; live data (rows pushed into a rolling frame with `Frame::push_row` and `Frame::set_max_rows`, `Chart::revision`, `Chart::follow_x`); numeric images: the `RangePicker` control over the `colormap` module's display ranges and colour maps. One y axis. Turns `colormap` on |
| colormap | The display ranges (auto, percentile and manual, with value histograms) and colour maps of charts and numeric images (grayscale, viridis, inferno, turbo, jet, ironbow, hot): sampled, reversed, as colour bars, with under, over and invalid colours and where a value falls on a range. Pure functions of numbers without egui or any other dependency, so a program without a user interface (an imaging library, a renderer) colours its pictures exactly as a chart does |
| annotate | Shapes edited over a canvas: polygons, quadrilaterals, upright and turned boxes, points, their hit tests and handles; tools that place and edit them. The program keeps the data and the undo history. Pixel editing (masks, brushes) is the program's own, built on `canvas` and `texture`: their module docs show where the canvas is, how to read the pointer, and how to draw and upload pixels |

A look's colours and sizes come only from `look`. Controls (buttons, fields, navigation and the like) take no colours or radii. The drawing functions (text, icons, borders, tags and chips, a tree row's or tab's tint) take no `Color32` either, but what a colour is drawn as: `look::Ink` (text, an icon, a chip's hue), `look::Fill` (a ground under text) or `look::Edge` (a frame's edge), each a palette slot, a tone, a colour the program declares in its colour scheme, or data. A program's own interface colours (a brand's) are declared once in a scheme, a small TOML file embedded with `include_str!`, each with its use (`text`, `fill`, `border` or `data`) and its light and dark values (glass and high contrast derived where left out); `Scheme::parse` checks it at start against the same contrast contract as the built-in palettes and returns every error with its colour and theme, `Scheme::require` checks that every colour the program draws with is declared, and `Scheme::install` installs it, so its colours change with the theme. A scheme may also change any palette slot (the accent made the brand's), as long as every theme's palette keeps the contract. A chart's plot is a slot of its own, `plot`, opaque in every theme: changing the surface leaves charts as they are, and a plot changed must keep the series' hues, the "Other" grey, the axes and the grid readable on it. A colour the program's data gives at run time (one a colour map computes, an annotation's or a chip's class colour) comes as `look::ClassColour` and enters through `look::data_colour`, as `Ink::Data` where it is drawn as ink. egui's own `Painter` and `RichText::color` still take any colour: there the `clippy.toml` list that `conventions` recommends refuses colours made from numbers, the conventions refuse named colours, and review does the rest; a program hands them a colour from `Ink::resolve`. Shared wording is in `crates/trellis-egui/locales/`, its message ids prefixed `trellis-`.

## Themes

A theme has three dimensions:

- **Light or dark**: egui's own theme, following the system unless the program chooses;
- **Material**: solid, or glass (`Material::Glass`): translucent page, surface and muted grounds over the system's window material. Canvases, code, chart plots, logs, inputs, menus and dialogs stay opaque;
- **Contrast**: standard (body text at least 7:1, quieter text and every ink drawn as text, such as a tone's, the accent's or a chip's, at least 4.5:1 on the ground it actually sits on, glass over any desktop; control edges at least 3:1), or high (`Contrast::High`): all text at least 7:1 on its ground, borders at least 3:1, thicker borders and focus rings, states marked by more than colour (a tone's icon and edge on banners, callouts and toasts, a chosen row's bar, a chart's markers and dashes in the plot and its legend). Disabled means not operable, never unreadable. In the standard and glass themes a disabled control fades once, as WCAG exempts inactive components from these floors; under high contrast nothing fades: a disabled control takes a colour of its own, at least 7:1 on its ground, and marks beyond colour (a dashed edge or underline, italic words, a trailing ⊘ on a menu entry), while text that is not a control keeps its ink. High contrast ignores glass.

A program installs one with `Look { material, contrast }.install(ctx)`; `Look::STANDARD.install(ctx)` is the solid, standard look. `Look::with_system` merges what the system asks for (read with `trellis::winframe::system_look`) and falls back to solid when the window got no material. `Scheme::install` adds a program's colour scheme to every theme: its declared colours, and the palette slots it changes, checked in all six; the gallery's look page shows one and switches a brand's palette on and off.

A program laid out for a tablet installs `Density::Touch.install(ctx)` beside its look: rows, tabs, buttons and fields are then at least 44 points high, what shows only under the pointer is always there, a bar in a narrow window covers the text instead of squeezing it, and text is scrolled, selected, copied and pasted with a finger. Without it (`Density::Pointer`) everything keeps its size.

| Platform | Glass material | System high contrast | System reduce transparency |
|---|---|---|---|
| Windows | Mica on Windows 11, else Acrylic (Windows 10 1809 and later) | Read | Read (transparency effects) |
| macOS | Vibrancy | Read ("increase contrast") | Read |
| Linux | None: glass falls back to solid | Not read | Not read |

The macOS paths are verified in a macOS virtual machine, not yet on Mac hardware.

## Using it

```toml
[dependencies]
trellis = { git = "https://github.com/seagochen/trellis", tag = "v0.0.3", features = ["egui", "i18n"] }
```

A program's own colours, declared in `colours.toml` beside its code and drawn by name:

```rust
use trellis::egui::look::{self, Handle, Ink, Scheme, TextColour};

const BRAND: TextColour = TextColour::named("brand");

fn start(ctx: &egui::Context) -> Result<(), look::SchemeErrors> {
    let scheme = Scheme::parse(include_str!("colours.toml"))?;
    scheme.require(&[Handle::from(BRAND)])?;
    scheme.install(ctx);
    Ok(())
}
// Where it draws: trellis::egui::icons::paint(painter, rect, icon, Ink::Custom(BRAND)).
```

## Gallery

`examples/gallery` (package `trellis-gallery`) shows every component, the shell and all 131 icons, page by page; its title bar switches between the light and dark themes, the material, the contrast and the eight languages:

```sh
cargo run -p trellis-gallery
```

Without opening a window, write each page in both themes as a PNG (rendered through egui_kittest's wgpu renderer; a software adapter works too):

```sh
cargo run -p trellis-gallery -- --shots <folder> [--only <page>] [--themes all|<theme>,…]
```

By default it writes the light and dark themes; `--themes all` adds `glass-light`, `glass-dark`, `contrast-light` and `contrast-dark`.

The screenshots below were made this way and are kept in [`docs/screenshots/`](docs/screenshots/); click one for the full image. After regenerating them, compress them to a 256-colour palette before committing: the text looks the same at about a quarter of the size.

| Page | Light | Dark |
|---|---|---|
| `look`<br>Both palettes, following the system, tones, the colour scheme, type, spacing and radius scales, heights | <a href="docs/screenshots/01-look-light.png"><img src="docs/screenshots/01-look-light.png" width="360" alt="look, light"></a> | <a href="docs/screenshots/01-look-dark.png"><img src="docs/screenshots/01-look-dark.png" width="360" alt="look, dark"></a> |
| `controls`<br>Buttons, tool buttons, fields, chips, toggles, sliders, choices | <a href="docs/screenshots/02-controls-light.png"><img src="docs/screenshots/02-controls-light.png" width="360" alt="controls, light"></a> | <a href="docs/screenshots/02-controls-dark.png"><img src="docs/screenshots/02-controls-dark.png" width="360" alt="controls, dark"></a> |
| `feedback`<br>Banners, callouts, toasts, notifications | <a href="docs/screenshots/03-feedback-light.png"><img src="docs/screenshots/03-feedback-light.png" width="360" alt="feedback, light"></a> | <a href="docs/screenshots/03-feedback-dark.png"><img src="docs/screenshots/03-feedback-dark.png" width="360" alt="feedback, dark"></a> |
| `dialog`<br>The dialog builder, its widths and kinds, confirm | <a href="docs/screenshots/04-dialog-light.png"><img src="docs/screenshots/04-dialog-light.png" width="360" alt="dialog, light"></a> | <a href="docs/screenshots/04-dialog-dark.png"><img src="docs/screenshots/04-dialog-dark.png" width="360" alt="dialog, dark"></a> |
| `text`<br>CJK line-breaking rules, names cut to fit, labels fitted to English width | <a href="docs/screenshots/05-text-light.png"><img src="docs/screenshots/05-text-light.png" width="360" alt="text, light"></a> | <a href="docs/screenshots/05-text-dark.png"><img src="docs/screenshots/05-text-dark.png" width="360" alt="text, dark"></a> |
| `nav`<br>Tabs, segments, steps, navigation and tree rows, menus, activity and status bars | <a href="docs/screenshots/06-nav-light.png"><img src="docs/screenshots/06-nav-light.png" width="360" alt="nav, light"></a> | <a href="docs/screenshots/06-nav-dark.png"><img src="docs/screenshots/06-nav-dark.png" width="360" alt="nav, dark"></a> |
| `layout`<br>Headings, cards, grids, boards, overlays, splitters, empty views | <a href="docs/screenshots/07-layout-light.png"><img src="docs/screenshots/07-layout-light.png" width="360" alt="layout, light"></a> | <a href="docs/screenshots/07-layout-dark.png"><img src="docs/screenshots/07-layout-dark.png" width="360" alt="layout, dark"></a> |
| `history`<br>Bounded undo and redo | <a href="docs/screenshots/08-history-light.png"><img src="docs/screenshots/08-history-light.png" width="360" alt="history, light"></a> | <a href="docs/screenshots/08-history-dark.png"><img src="docs/screenshots/08-history-dark.png" width="360" alt="history, dark"></a> |
| `data`<br>Rows drawn only in view, the data table, quick pick | <a href="docs/screenshots/09-data-light.png"><img src="docs/screenshots/09-data-light.png" width="360" alt="data, light"></a> | <a href="docs/screenshots/09-data-dark.png"><img src="docs/screenshots/09-data-dark.png" width="360" alt="data, dark"></a> |
| `canvas`<br>Natural and fill fitting, zoom buttons | <a href="docs/screenshots/10-canvas-light.png"><img src="docs/screenshots/10-canvas-light.png" width="360" alt="canvas, light"></a> | <a href="docs/screenshots/10-canvas-dark.png"><img src="docs/screenshots/10-canvas-dark.png" width="360" alt="canvas, dark"></a> |
| `shortcuts`<br>Chords, key caps, the bindings table, the shortcut sheet | <a href="docs/screenshots/11-shortcuts-light.png"><img src="docs/screenshots/11-shortcuts-light.png" width="360" alt="shortcuts, light"></a> | <a href="docs/screenshots/11-shortcuts-dark.png"><img src="docs/screenshots/11-shortcuts-dark.png" width="360" alt="shortcuts, dark"></a> |
| `shell`<br>Title bar, menu bar, command centre, workbench, welcome page, preferences | <a href="docs/screenshots/12-shell-light.png"><img src="docs/screenshots/12-shell-light.png" width="360" alt="shell, light"></a> | <a href="docs/screenshots/12-shell-dark.png"><img src="docs/screenshots/12-shell-dark.png" width="360" alt="shell, dark"></a> |
| `markdown`<br>Blocks, tables, code, formulas, Mermaid flowcharts | <a href="docs/screenshots/13-markdown-light.png"><img src="docs/screenshots/13-markdown-light.png" width="360" alt="markdown, light"></a> | <a href="docs/screenshots/13-markdown-dark.png"><img src="docs/screenshots/13-markdown-dark.png" width="360" alt="markdown, dark"></a> |
| `files`<br>The system's file dialogs, without blocking the window | <a href="docs/screenshots/14-files-light.png"><img src="docs/screenshots/14-files-light.png" width="360" alt="files, light"></a> | <a href="docs/screenshots/14-files-dark.png"><img src="docs/screenshots/14-files-dark.png" width="360" alt="files, dark"></a> |
| `icons`<br>131 icons at four sizes and three states | <a href="docs/screenshots/15-icons-light.png"><img src="docs/screenshots/15-icons-light.png" width="360" alt="icons, light"></a> | <a href="docs/screenshots/15-icons-dark.png"><img src="docs/screenshots/15-icons-dark.png" width="360" alt="icons, dark"></a> |
| `chart`<br>Every chart kind, colour maps, the range picker, a live curve | <a href="docs/screenshots/16-chart-light.png"><img src="docs/screenshots/16-chart-light.png" width="360" alt="chart, light"></a> | <a href="docs/screenshots/16-chart-dark.png"><img src="docs/screenshots/16-chart-dark.png" width="360" alt="chart, dark"></a> |
| `live`<br>CPU frames on a canvas, a wgpu scene, status and frame rate | <a href="docs/screenshots/17-live-light.png"><img src="docs/screenshots/17-live-light.png" width="360" alt="live, light"></a> | <a href="docs/screenshots/17-live-dark.png"><img src="docs/screenshots/17-live-dark.png" width="360" alt="live, dark"></a> |
| `annotate`<br>Polygons, boxes and handles over a canvas, a pixel brush on canvas and texture | <a href="docs/screenshots/18-annotate-light.png"><img src="docs/screenshots/18-annotate-light.png" width="360" alt="annotate, light"></a> | <a href="docs/screenshots/18-annotate-dark.png"><img src="docs/screenshots/18-annotate-dark.png" width="360" alt="annotate, dark"></a> |

The `controls` page in all six themes:

| | Light | Dark |
|---|---|---|
| Solid | <a href="docs/screenshots/02-controls-light.png"><img src="docs/screenshots/02-controls-light.png" width="360" alt="controls, light"></a> | <a href="docs/screenshots/02-controls-dark.png"><img src="docs/screenshots/02-controls-dark.png" width="360" alt="controls, dark"></a> |
| Glass | <a href="docs/screenshots/02-controls-glass-light.png"><img src="docs/screenshots/02-controls-glass-light.png" width="360" alt="controls, glass light"></a> | <a href="docs/screenshots/02-controls-glass-dark.png"><img src="docs/screenshots/02-controls-glass-dark.png" width="360" alt="controls, glass dark"></a> |
| High contrast | <a href="docs/screenshots/02-controls-contrast-light.png"><img src="docs/screenshots/02-controls-contrast-light.png" width="360" alt="controls, high contrast light"></a> | <a href="docs/screenshots/02-controls-contrast-dark.png"><img src="docs/screenshots/02-controls-contrast-dark.png" width="360" alt="controls, high contrast dark"></a> |

The glass screenshots are drawn over a soft backdrop the gallery paints in place of a desktop.

## Development

The conventions and the checks to run before committing are in [AGENTS.md](AGENTS.md) (in Chinese).

## Third-party data

The colour maps in `crates/trellis-colormap/src/tables.rs` are data from:

- turbo: Copyright 2019 Google LLC, Apache License 2.0;
- viridis and inferno: by Nathaniel J. Smith, Stéfan van der Walt and Eric Firing, CC0;
- jet and hot: matplotlib's segment data, Copyright (c) 2012- Matplotlib Development Team,
  under the matplotlib License.

The full licence texts and the changes made to the data are in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md);
`crates/trellis-colormap/tools/generate_tables.py` regenerates the tables.

## License

Trellis is licensed under the [PolyForm Small Business License 1.0.0](LICENSE.md). In short: a company with fewer than 100 employees and contractors and less than USD 1,000,000 (2019, inflation-adjusted) revenue in the prior tax year may use, change and distribute it for its own benefit; use by larger companies is not covered and needs a separate license from the author. The license text is authoritative.
