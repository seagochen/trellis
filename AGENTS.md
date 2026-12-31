# Trellis development conventions

## Layers and dependencies

- The entry crate only re-exports nine modules, each behind its own feature: i18n, fonts, winframe, egui, markdown, files, colormap, chart and annotate.
  - The chart feature also turns on colormap.
  - The live-wgpu feature passes through to egui's wgpu feature.
  - egui contains live and texture.
- In the base layer, i18n and fonts are independent of each other. fonts uses i18n only in tests.
- winframe wraps the platform interfaces. egui combines three modules.
- **live** (in egui) accepts only decoded frames. It brings in no decoding or streaming dependencies. GPU sources sit behind egui's wgpu feature (live-wgpu in the entry crate), and their only dependency is an optional one on egui-wgpu.
- **texture** (in egui) validates RGBA data and uploads whole frames or parts of frames.
  - live reuses it.
  - Programs that build their own pixel editing (masks, brushes) also build on canvas and texture. The module docs of canvas and texture are the guide for such programs.
- **markdown** builds on egui.
- **colormap** has no dependencies at all.
  - It holds the colour-map tables that charts and programs without a UI share (turbo, viridis, inferno, jet, hot). It also holds the display ranges (Range, ValueHistogram) and places a value within a range (place, position, share_of).
  - Its functions are pure functions of numbers, and it must not bring in egui.
  - The sources and licences of the colour-map data are written in the crate docs.
  - The full licence texts and the notes on changes are in THIRD_PARTY_NOTICES.md. There are two identical copies, one in the repository root and one in the crate directory, and a test checks that they match. The third-party data section of the README is kept in sync.
  - The crate's tools/generate_tables.py generates the tables. Never edit them by hand.
- **chart** depends only on egui and colormap.
  - It writes its own statistics, ticks and drawing, and brings in no plotting library.
  - Chart colours and the CHART_* sizes are in look. Words are in egui's vocabulary.
  - There is only one y axis.
  - RangePicker is the control for picking a range on a histogram or a colour bar.
  - Live data goes through Frame's rolling window (push_row, set_max_rows), Chart::revision and follow_x. Timing statistics are rate-limited.
- **annotate** depends only on egui.
  - Geometry is pure computation: it neither draws nor reads input.
  - Tools are state machines that take events in and give edit results out. The program owns the data and the undo history.
  - Shape colours are inks the program supplies, its data's as `Ink::Data` with egui's look::ClassColour. A data colour is drawn as it is and reaches the painter through look::data_colour.
  - Drawing sizes and marker colours come from look::annotate.
  - Pixel editing is not in annotate.
- **files** depends only on egui and rfd.
- The dependency rules are in crates/trellis/tests/layers.rs. When you change them, update the layer configuration under .shenshi as well.
- examples/gallery is a program, not a library. It calls Trellis only through the entry crate, and no crate depends on it.

## Look

There is only one look: egui's look. Every UI colour and size comes from it.

### Colours in public APIs

- The public parameters of controls (buttons, text fields, navigation and so on) take no colours or corner radii.
- The colour parameters of the basic drawing functions take only `look::Ink`, `Fill` and `Edge`. This covers text, icons, borders, tags and chips, and nav's tint and quick_row icon colour. None of them has an entry point that takes `Color32`.
  - crates/trellis/tests/colour_parameters.rs checks this. It scans the source lexically: public functions, fields, enum variants, type aliases and trait methods, at every level.
  - Ink's compile_fail doc test is further evidence.
- Runtime data colours go through `Ink::Data(ClassColour)`. ClassColour values are made only from the data's numbers (`ClassColour::rgb`, `rgba`), never from a `Color32`, and reach the painter through `look::data_colour`.
- State colours that a component works out for itself (control states, fading, on_*) use crate-private raw versions. They are not in the public enums.

### Program colours

- A program declares its own UI colours only in a colour schema (look::scheme). It refers to them through the TextColour, FillColour, BorderColour and DataHue handles.
- At load time the schema is checked against look::contract. This is the same implementation that tests the built-in palettes.
- A schema may override any slot. The whole palette after overriding must pass the contract in all six themes.
- The chart plot area is its own slot, plot. Overriding surface does not affect charts.
- The help icon's info_ink is within the contract both at rest (Palette::info_resting) and on hover.

### Sizes for touch

- What is pressed takes its height from `look::Density` (`control_height`, `row_height`, `action_size` and so on), never from the pointer's constant. A program laid out for touch installs `Density::Touch` once. No component has a touch variant of its own.
- With `Density::Pointer`, the default, every size and gesture is what it was before `Density` existed.
- What shows only under the pointer (a row's actions, a tab's close button) always shows with `Density::Touch`.
- Every text edit is shown through `controls::show_text` or a `controls::text_field`, so a finger scrolls, selects and opens the menu the same way everywhere.

### Disabled controls

Disabled means not operable, never unreadable.

- A part of a page is disabled only through `layout::enabled(ui, enabled, |ui| …)`. clippy.toml refuses egui's `Ui::add_enabled_ui`. A single Trellis control in a row that wraps may use `ui.add_enabled`, because Trellis's controls take their disabled look from look themselves.
- The standard and glass themes fade a disabled `Ui` once, as egui does (`Palette::disabled_alpha`). A part disabled inside a disabled part is not faded again.
- High contrast does not fade (`DISABLED_OPACITY_HIGH` is 1.0). look owns the disabled colours: `Palette::disabled_style` gives a `DisabledStyle` (text, icon, border, background) under high contrast only.
  - The contract holds its text and icon at 7:1 on every ground and its border at 3:1.
  - `layout::enabled` writes it into egui's control visuals (resting, hovered, pressed, open), so egui's own controls take its colours and a solid edge, and nothing answers the pointer. What is not a control (a label, a note) keeps its ink.
- Colour is never the only mark. Under high contrast Trellis's controls add marks of their own:
  - framed controls (buttons, number fields, combo boxes, checkbox boxes, segmented controls, choice cards, the command centre, an overlay's action pill, a board's draggable cards and its columns) have a 1.5px dashed edge, and a disabled primary button drops its accent fill;
  - a menu entry ends in ⊘;
  - a tab and an editor tab have a dashed underline;
  - a frameless button (a tool button, an activity bar or status bar item, a menu bar name, a window button) has a dashed frame;
  - a view (a canvas, its navigator, a live picture, a table, a chart's plot, a range picker's histogram) is edged in dashes and its content reads as ever; a canvas's or a live picture's view sits inside the edge, so what a program draws in it never covers the edge;
  - the words of a control (a button's, a menu entry's, a tab's, a row's, a header's, a bar item's, a card's title, a link, a legend entry) are italic. Never struck through.
- A disabled control answers no pointer. egui gives its responses no hover, press or click; a control that reads the pointer itself (`ui.rect_contains_pointer`, `ui.input`, a drop zone) asks `ui.is_enabled()` first.
- A control reads `DisabledStyle::of(ui)` and draws what it says. It never branches on the theme itself, and never fades itself: in the standard and glass themes it draws its usual colours and egui fades it once.
- The marks are `DisabledStyle`'s public methods, the one owner of the rule. Trellis's controls and a program's own drawn controls use the same ones:
  - `words(text)` and `text_format(font_id)`: a control's words, italic in the disabled colour;
  - `paint_outline(painter, rect, radius)`: a dashed edge, frame or view border (leave the solid edge out);
  - `paint_underline(painter, rect)`: a tab's dashed underline;
  - `paint_unavailable(painter, rect)`: the ⊘ after a menu entry;
  - the `icon` colour for icons and marks. What is not a control (a note, a value read out, a program's data) keeps its ink.

### Enforcement

- egui's own Painter and RichText::color can still take any colour.
  - clippy.toml blocks building colours from numbers. Programs copy this list.
  - conventions blocks named colours.
  - Review catches the rest.
- Button icons live only in trellis-egui's icons module. The rules are in .claude/skills/project-notes/design-product-icons.md.
- Source conventions are checked in two places:
  - clippy.toml's disallowed-methods blocks constructing egui's native widgets directly and building colours from numbers. Where one of these is really needed, write `#[expect(clippy::disallowed_methods, reason = "…")]`.
  - conventions scans a rule table for spacing, margins, corner radii, font sizes, line widths, opacity, blend ratios, named colours and values chosen by high contrast. A value that differs only under high contrast is `palette.by_contrast(standard, high)`; an `if` on `is_high_contrast()` is for a branch of behaviour (an extra icon, another layout). Trellis's self-check scans crates and examples, and look is the owner of each rule. Exceptions go in a `// conventions: allow <rule>: <reason>` comment at the call site.

## Tests and screenshots

- When you add or change a component, add unit tests for:
  - light and dark themes;
  - high contrast;
  - glass, where it applies;
  - the disabled state;
  - the key interactions;
  - sizes taken from look.
- Also add an entry to the matching section of the gallery.
- `cargo run -p trellis-gallery -- --shots <dir>` writes light and dark screenshots for review. `--themes all` writes all six themes.

## Public text

The repository is public. Code, comments and docs must not contain local paths, user names, email addresses, local plan files or issue numbers from other repositories. crates/trellis/tests/public_text.rs checks this.

## Public paths

- Within one crate, a parent module may re-export common items of its child modules, for example `Frame` and the `frame` module at the chart root.
- Do not re-export another crate's items across crates. Re-exporting whole modules is the entry crate's job.
  - The only exceptions are those listed in CROSS_CRATE in crates/trellis/tests/layers.rs, each with its reason.
  - `look::SystemLook` lets a program that enables only the egui feature still call `Look::with_system`.
  - `egui_wgpu` and `fluent_bundle` let programs use the same versions.
- Keep no compatibility forwarding or aliases.

## Process-wide state

- These are shared across the whole process and are not separated by egui `Context`:
  - i18n's UI language;
  - shortcuts' user bindings (`use_overrides`) and cheat sheet (`set_sheet_open`);
  - the window winframe takes over and its title-bar regions;
  - the files that fonts' `LocalFiles` has read.
- One process serves one program, and winframe takes over one window at a time. After that window is destroyed, it can take over a new one. The rustdoc says so.
- Key recording (`recording`) follows the drawing of the key-binding table and is stored per egui `Context`.

## Lock poisoning

- Shared state whose critical section can panic partway through is used as usual after poisoning (`PoisonError::into_inner`).
- State whose critical section is a single assignment or copy cannot be poisoned: i18n's language and winframe's regions. A failed read falls back to the default, and a failed write is ignored.

## Single owners

- **Input:** keyboard, pointer and Esc/Enter reads go through `trellis_egui::input`. It decides:
  - whether a text field holds the keyboard;
  - which layer is topmost where the press happened;
  - whether modal and popup layers are open;
  - that the innermost layer takes Esc/Enter.

  A layer's own owner reads its keys through the same module: a menu, a submenu or a quick pick through `keys_reach_popup` and `take_popup_key`, a modal through `take_modal_key`. Shortcuts do not fire while typing, under a modal or while a popup is open.
- **Annotate gestures:** annotate's tools share the press rules and minimum-size rules in tools/gesture.rs.
- **Chart arithmetic:** chart's arithmetic on extreme values (sums, means, variances, steps, interval interpolation) goes through `stats::arithmetic`.
- **Markdown output:** the text markdown produces, link addresses included, is bounded by the Reader's byte budget (`DOCUMENT_LIMIT`).

## Prohibitions

- Do not depend on host applications, SSH implementations or remote-execution libraries.
- The host-key dialog takes only HostKeyFacts.
- Translation keys start with trellis-. After changing them, check all eight languages.
- Only winframe's ffi module may use unsafe.
- Production code must not panic or leave unwraps unhandled.
- Code comments are in English.

## Checks

Run these checks before committing.

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-features --no-fail-fast
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --workspace --all-features
```
