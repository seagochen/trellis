//! Every program's icons, one set: line art on a 24 grid, stroked 1.8 with
//! round caps and joins, drawn in white and tinted whole when drawn, so one file serves every
//! theme and state (white tinted = `currentColor`). Large icons get a lighter copy down and
//! right for depth (design-product-icons). The SVGs are in `icons/`, one per [`Icon`], named
//! for what they show or do; a program draws them with [`paint`] or adds them with [`image`]
//! and installs an SVG image loader (`egui_extras::install_image_loaders` with its `svg`
//! feature). A program's logo and illustrations are its own, not icons.
//!
//! Accessibility: an icon is a picture, never a name. A control showing one names itself
//! (the controls take a `label`); an [`image`] is hidden from screen readers unless given a
//! [`IconImage::label`].

use egui::emath::GuiRounding as _;
use egui::load::{SizeHint, TexturePoll};
use egui::{Color32, ImageSource, Painter, Pos2, Rect, Response, Sense, TextureOptions, Ui, Vec2, Widget};

use crate::look::{FOLD_LEAD, ICON_DEPTH_MIN, ICON_DEPTH_SHIFT, ICON_SMALL, Ink, icon_depth};

/// Declares [`Icon`], [`Icon::ALL`], each icon's name and its SVG from one list: each icon
/// once, with its file `icons/<name>.svg`.
macro_rules! icons {
    ($($(#[$doc:meta])* $variant:ident => $name:literal,)*) => {
        /// An icon of the set; its file is `icons/<its name>.svg`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($(#[$doc])* $variant,)*
        }

        /// Each icon's name, image uri and SVG, in the enum's order (no long `match`: an icon
        /// is its row).
        const FILES: &[(&str, &str, &[u8])] = &[
            $(($name, concat!("bytes://trellis-icons/", $name, ".svg"), include_bytes!(concat!("../../icons/", $name, ".svg"))),)*
        ];

        impl Icon {
            /// Every icon, in the set's order (by meaning, not by program).
            pub const ALL: &[Icon] = &[$(Icon::$variant,)*];
        }
    };
}

icons! {
    // Marks the controls draw.
    /// ×: close, dismiss, cancel, a window's close button.
    Close => "close",
    /// +: add, unfold.
    Add => "add",
    /// −: fold, take away, unstage.
    Minus => "minus",
    /// ✓: keep, confirm, the chosen item, something done.
    Check => "check",
    /// ⌄: a list opens below, a group is open.
    ChevronDown => "chevron-down",
    /// ⌃: a list opens above.
    ChevronUp => "chevron-up",
    /// ‹: previous.
    ChevronLeft => "chevron-left",
    /// ›: next, a submenu opens beside, a group is folded.
    ChevronRight => "chevron-right",
    /// ←: back.
    ArrowLeft => "arrow-left",
    /// →: forward.
    ArrowRight => "arrow-right",
    /// ↑: up, earlier, move up, the previous match.
    ArrowUp => "arrow-up",
    /// ↓: down, later, move down, the next match.
    ArrowDown => "arrow-down",
    /// ⋯: more, a menu of a thing's actions.
    More => "more",
    /// ●: changes not saved, a breakpoint.
    Dot => "dot",
    // The window's buttons.
    /// Minimize the window.
    Minimize => "minimize",
    /// Maximize the window.
    Maximize => "maximize",
    /// Restore the maximized window.
    Restore => "restore",
    // Common actions.
    /// A magnifying glass: search, a search that found nothing.
    Search => "search",
    /// A gear: settings.
    Settings => "settings",
    /// A circling arrow: refresh, reload.
    Refresh => "refresh",
    /// An up arrow beside a down arrow: synchronise.
    Sync => "sync",
    /// Undo.
    Undo => "undo",
    /// Redo.
    Redo => "redo",
    /// Two sheets: copy.
    Copy => "copy",
    /// A bin: delete, the deleted items.
    Trash => "trash",
    /// An arrow into a tray: import, bring files in.
    Import => "import",
    /// An arrow out of a tray: export.
    Export => "export",
    /// Two lines merging: merge, a merge in version control.
    Merge => "merge",
    /// A magnifying glass with +: zoom in.
    ZoomIn => "zoom-in",
    /// A magnifying glass with −: zoom out.
    ZoomOut => "zoom-out",
    /// Corners round a box: fit the view to its content.
    FitView => "fit-view",
    /// A pencil: edit, rename.
    Edit => "edit",
    /// A box with −, another behind: fold every group.
    CollapseAll => "collapse-all",
    /// A funnel: filter a list.
    Filter => "filter",
    /// Lines with a ×: clear a list.
    ClearAll => "clear-all",
    /// Two arrows, one each way: transfer files.
    Transfer => "transfer",
    /// A clock with an arrow back: history, earlier sessions.
    History => "history",
    // Finding and replacing.
    /// Aa: match case.
    MatchCase => "match-case",
    /// ab over a bracket: whole words only.
    WholeWord => "whole-word",
    /// A box with an arrow to another: replace one.
    Replace => "replace",
    /// A box with an arrow to stacked boxes: replace all.
    ReplaceAll => "replace-all",
    // Running, debugging and playing.
    /// ▶: run, play.
    Play => "play",
    /// Two bars: pause.
    Pause => "pause",
    /// A square: stop.
    Stop => "stop",
    /// A bar and a triangle back: a step (a frame) back.
    StepBack => "step-back",
    /// A triangle on and a bar: a step (a frame) on.
    StepForward => "step-forward",
    /// A bar, then ▶: continue to the next breakpoint.
    Continue => "continue",
    /// A circling arrow round ▶: restart.
    Restart => "restart",
    /// An arrow arcing over a point: step over a call.
    StepOver => "step-over",
    /// An arrow down to a point: step into a call.
    StepInto => "step-into",
    /// An arrow up from a point: step out of a call.
    StepOut => "step-out",
    /// ▶ and an arrow down: run a cell and go on below.
    RunCell => "run-cell",
    /// A bug: debug, the debugger.
    Debug => "debug",
    /// A window with a prompt: a terminal, a shell.
    Terminal => "terminal",
    /// Prompt chevrons: an interactive language console (Python's).
    Repl => "repl",
    // Version control.
    /// Commits on a line with one merged in: the source control view.
    SourceControl => "source-control",
    /// A line forking: a branch.
    Branch => "branch",
    /// Two sheets, − and +: a comparison of two texts.
    Diff => "diff",
    /// A sheet with an arrow back: discard a change.
    Discard => "discard",
    /// A cloud with an arrow down: fetch from the remotes.
    Fetch => "fetch",
    /// An arrow down onto a line: pull.
    Pull => "pull",
    /// An arrow up to a line: push.
    Push => "push",
    // Connections.
    /// Two angle brackets facing: where the window's folders are, a remote.
    Remote => "remote",
    // States and notices.
    /// An “i” in a circle: information, help on hover.
    Info => "info",
    /// A bell: notifications.
    Bell => "bell",
    /// A padlock: locked, a paid choice.
    Lock => "lock",
    /// A × in a circle: an error.
    Error => "error",
    /// ! in a triangle: a warning.
    Warning => "warning",
    /// A bell with a dot: notifications, some not read yet.
    BellUnread => "bell-unread",
    // Things.
    /// A sheet with a folded corner: a file.
    File => "file",
    /// A folder.
    Folder => "folder",
    /// `</>`: code, the code editor.
    Code => "code",
    /// Four tiles: an overview, a dashboard.
    Dashboard => "dashboard",
    /// Pictures stacked: a set of images, a dataset.
    ImageStack => "image-stack",
    /// Two same pictures: duplicates.
    Duplicates => "duplicates",
    /// A tag: a class, a label.
    Tag => "tag",
    /// Two tags: more than one label.
    Tags => "tags",
    /// A lightning bolt: actions, automation.
    Bolt => "bolt",
    /// A chip: a model.
    Model => "model",
    /// A keyboard: keyboard shortcuts.
    Keyboard => "keyboard",
    /// A laptop taking a file in: this computer, files on it.
    Computer => "computer",
    /// Two server units: a server.
    Server => "server",
    /// A box with a pen: annotate.
    Annotate => "annotate",
    /// A cylinder: a database, SQL.
    Database => "database",
    /// A grid: a table.
    Table => "table",
    /// Ticked lines: a checklist, code quality.
    Checklist => "checklist",
    /// Two speech bubbles: a conversation.
    Chat => "chat",
    // Files.
    /// Two sheets with folded corners: the files of a folder, the explorer.
    Files => "files",
    /// An open folder: open a folder.
    FolderOpen => "folder-open",
    /// A sheet with +: make a file.
    NewFile => "new-file",
    /// A folder with +: make a folder.
    NewFolder => "new-folder",
    /// A sheet with an arrow: open a file.
    OpenFile => "open-file",
    /// A sheet with `<>`: a file of code.
    FileCode => "file-code",
    /// A sheet with lines: a text file.
    FileText => "file-text",
    /// A sheet with braces: a JSON file.
    FileJson => "file-json",
    /// A sheet with a grid: a CSV or TSV file.
    FileTable => "file-table",
    /// A bound book with cells: a notebook.
    Notebook => "notebook",
    // Code symbols.
    /// Boxes in a tree: a class.
    SymbolClass => "symbol-class",
    /// A cube: a function or method.
    SymbolMethod => "symbol-method",
    /// A field: a member, a table's column.
    SymbolField => "symbol-field",
    /// `[x]`: a variable.
    SymbolVariable => "symbol-variable",
    /// Braces: a namespace, imports.
    SymbolNamespace => "symbol-namespace",
    /// A key: a table's key column.
    Key => "key",
    /// A circle struck through: nothing, NULL.
    Null => "null",
    // The workbench's parts.
    /// A window with a bar at its left: show or hide the side bar.
    SideBar => "side-bar",
    /// A window with a bar at its foot: show or hide the panel.
    Panel => "panel",
    /// A window split down its middle: split the editors to the right.
    SplitRight => "split-right",
    // Kinds of annotation task.
    /// A speech bubble with lines: captioning.
    Captioning => "captioning",
    /// A labelled box round an object: detection.
    Detection => "detection",
    /// A region outlined and split in two: segmentation.
    Segmentation => "segmentation",
    /// Layers: depth.
    Depth => "depth",
    /// Lines with a span boxed: text spans.
    TextSpan => "text-span",
    /// Two people: re-identification.
    Reid => "reid",
    /// A figure's joints: pose keypoints.
    Pose => "pose",
    /// A compass: orientation.
    Orientation => "orientation",
    /// A T in corners: text recognition.
    Ocr => "ocr",
    /// Shapes of four kinds: several tasks.
    MultiTask => "multi-task",
    // Tools on a picture.
    /// An arrow pointer: select, move, resize.
    Pointer => "pointer",
    /// A box with handles: draw a rectangle.
    BoundingBox => "bounding-box",
    /// Four corners joined: draw a quadrilateral.
    Quadrilateral => "quadrilateral",
    /// Points joined round: draw a polygon.
    Polygon => "polygon",
    /// A shape and a ×: delete the shapes touched.
    DeleteShape => "delete-shape",
    /// A circling arrow round a square: rotate.
    Rotate => "rotate",
    /// A brush.
    Brush => "brush",
    /// A brush with up and down: raise or lower depth.
    DepthBrush => "depth-brush",
    /// An eraser.
    Eraser => "eraser",
    /// Points joined in turn: place keypoints.
    Keypoint => "keypoint",
    /// A dashed box: select an area.
    Marquee => "marquee",
    /// A line graph over a base: a profile along a line.
    ProfileLine => "profile-line",
    /// A wand with sparks: select an object at a click.
    MagicWand => "magic-wand",
    /// A hand: pan the view.
    Hand => "hand",
}

impl Icon {
    /// The icon's name: its file's name, what it shows or does.
    pub const fn name(self) -> &'static str {
        FILES[self as usize].0
    }

    /// The icon's SVG.
    pub const fn svg(self) -> &'static [u8] {
        FILES[self as usize].2
    }

    /// Where egui keeps the icon's image (the SVG loader reads the `.svg`).
    const fn uri(self) -> &'static str {
        FILES[self as usize].1
    }

    /// The icon as an egui image source (an SVG in white, to tint).
    pub fn source(self) -> ImageSource<'static> {
        ImageSource::Bytes { uri: std::borrow::Cow::Borrowed(self.uri()), bytes: egui::load::Bytes::Static(self.svg()) }
    }
}

/// An icon handed to a component that takes an image, which sizes and tints it: for any
/// lifetime the component's other borrows ask of the image (a row's name), as an icon is built
/// in and borrows nothing.
impl<'a> From<Icon> for ImageSource<'a> {
    fn from(icon: Icon) -> Self {
        icon.source()
    }
}

/// The folding mark of a tree row, a navigation group or a collapsing header, centred on
/// `centre`: the chevron right (›) while `folded`, down (⌄) when open, [`ICON_SMALL`] square,
/// in `ink`; where the mark goes. Every folding control draws its mark here, so they all fold
/// alike.
pub fn paint_fold(painter: &Painter, centre: Pos2, folded: bool, ink: Ink) -> Rect {
    paint_fold_raw(painter, centre, folded, ink.resolve_ctx(painter.ctx()))
}

/// [`paint_fold`] in a colour a part of Trellis works out itself (a widget state's).
fn paint_fold_raw(painter: &Painter, centre: Pos2, folded: bool, ink: Color32) -> Rect {
    let mark = if folded { Icon::ChevronRight } else { Icon::ChevronDown };
    let rect = Rect::from_center_size(centre, Vec2::splat(ICON_SMALL));
    paint_raw(painter, rect, mark, ink);
    rect
}

/// The folding mark before a title ([`paint_fold`]), its left edge at `left`, centred on `y`.
/// Where the title starts: [`FOLD_LEAD`] past `left`, so every folding title keeps one gap.
pub fn paint_fold_before(painter: &Painter, left: f32, y: f32, folded: bool, ink: Ink) -> f32 {
    paint_fold_before_raw(painter, left, y, folded, ink.resolve_ctx(painter.ctx()))
}

/// [`paint_fold_before`] in a colour a part of Trellis works out itself (a widget state's).
pub(crate) fn paint_fold_before_raw(painter: &Painter, left: f32, y: f32, folded: bool, ink: Color32) -> f32 {
    paint_fold_raw(painter, Pos2::new(left + ICON_SMALL / 2.0, y), folded, ink);
    left + FOLD_LEAD
}

/// Paint `icon` filling `rect` in `ink` (in the theme of the painter's context), with its
/// depth copy when `rect` is large enough ([`ICON_DEPTH_MIN`]); where the icon was painted,
/// `rect` rounded to physical pixels. Nothing is drawn until the image is loaded
/// ([`Rect::NOTHING`] until then).
pub fn paint<'a>(painter: &Painter, rect: Rect, icon: impl Into<ImageSource<'a>>, ink: Ink) -> Rect {
    painted(painter, rect, icon, ink.resolve_ctx(painter.ctx()))
}

/// [`paint`] in a colour a part of Trellis works out itself (a widget state's, a tag's).
pub(crate) fn paint_raw<'a>(painter: &Painter, rect: Rect, icon: impl Into<ImageSource<'a>>, ink: Color32) {
    painted(painter, rect, icon, ink);
}

/// Paint `icon` as [`paint`] does in a colour worked out already: where it was painted.
fn painted<'a>(painter: &Painter, rect: Rect, icon: impl Into<ImageSource<'a>>, ink: Color32) -> Rect {
    let ctx = painter.ctx();
    let pixels = ctx.pixels_per_point();
    let rect = rect.round_to_pixels(pixels);
    let size = (rect.size() * pixels).round();
    let hint = SizeHint::Size { width: size.x as u32, height: size.y as u32, maintain_aspect_ratio: false };
    let Ok(TexturePoll::Ready { texture }) = icon.into().load(ctx, TextureOptions::LINEAR, hint) else {
        return Rect::NOTHING;
    };
    let uv = crate::texture::WHOLE;
    let side = rect.width().min(rect.height());
    if side >= ICON_DEPTH_MIN {
        let shift = Vec2::splat((side * ICON_DEPTH_SHIFT).round().max(1.0));
        painter.image(texture.id, rect.translate(shift), uv, icon_depth(ink));
    }
    painter.image(texture.id, rect, uv, ink);
    rect
}

/// `icon` as a widget `size` points square in `ink`; decorative (hidden from screen readers)
/// unless given a [`IconImage::label`].
pub fn image<'a>(icon: impl Into<ImageSource<'a>>, size: f32, ink: Ink) -> IconImage<'a> {
    IconImage { source: icon.into(), size, ink: Tint::Look(ink), label: None }
}

/// [`image`] in a colour a part of Trellis works out itself (a help icon's).
pub(crate) fn image_raw<'a>(icon: impl Into<ImageSource<'a>>, size: f32, ink: Color32) -> IconImage<'a> {
    IconImage { source: icon.into(), size, ink: Tint::Raw(ink), label: None }
}

/// An icon widget's tint: an ink resolved when drawn, or a colour worked out already.
#[derive(Clone, Copy)]
enum Tint {
    /// Resolved in the theme the icon is drawn in.
    Look(Ink),
    /// As it is.
    Raw(Color32),
}

/// An icon added as a widget: see [`image`].
#[must_use = "add it with `ui.add`"]
pub struct IconImage<'a> {
    /// The icon.
    source: ImageSource<'a>,
    /// Its side in points.
    size: f32,
    /// Its tint.
    ink: Tint,
    /// What it says to a screen reader; none when decorative.
    label: Option<String>,
}

impl IconImage<'_> {
    /// Say `text` to screen readers: an icon that carries meaning no text beside it gives.
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }
}

impl Widget for IconImage<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(self.size), Sense::hover());
        if let Some(label) = &self.label {
            let enabled = ui.is_enabled();
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, enabled, label));
        }
        if ui.is_rect_visible(rect) {
            let ink = match self.ink {
                Tint::Look(ink) => ink.resolve(ui),
                Tint::Raw(colour) => colour,
            };
            paint_raw(ui.painter(), rect, self.source, ink);
        }
        response
    }
}

#[cfg(test)]
mod tests;
