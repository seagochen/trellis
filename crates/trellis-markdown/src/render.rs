//! The blocks drawn: one function a kind of block, every colour and size from the look.

use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, FontId, Frame, Layout, RichText, Stroke, Ui};
use pulldown_cmark::Alignment;
use trellis_egui::controls;
use trellis_egui::icons::Icon;
use trellis_egui::look::{
    BODY_SIZE, CODE_SIZE, HEADLINE_SIZE, MARKDOWN_BLOCK_GAP, MARKDOWN_CODE_MARGIN, MARKDOWN_CODE_SHRINK,
    MARKDOWN_QUOTE_BAR, MARKDOWN_QUOTE_MARGIN, MARKDOWN_STRONG_GROWTH, MARKDOWN_TABLE_MARGIN, Palette, RADIUS,
    SECTION_SIZE, SMALL_SIZE, SPACE_M, SPACE_XS, SPACE_XXS, TABLE_COLUMN_MAX_WIDTH, TABLE_COLUMN_MIN_WIDTH, TITLE_SIZE,
};

use crate::parse::{Block, Inline, ListItem, Row, Style};
use crate::{Diagram, Host, math, mermaid, opens};

/// What drawing a document carries from block to block.
pub(crate) struct Context<'h> {
    host: &'h mut dyn Host,
    salt: egui::Id,
    streaming: bool,
    /// The blocks keyed so far: the next one's number.
    next: usize,
}

impl<'h> Context<'h> {
    /// Drawing for `host`, keys made from `salt`.
    pub(crate) fn new(host: &'h mut dyn Host, salt: egui::Id, streaming: bool) -> Self {
        Self { host, salt, streaming, next: 0 }
    }

    /// The key of the next block that keeps something (a scroll area, a diagram).
    fn next_id(&mut self) -> egui::Id {
        self.next += 1;
        self.salt.with(self.next)
    }
}

/// How a run of inline pieces is set as a whole: its size, and bold throughout (a heading,
/// a table's header).
#[derive(Clone, Copy)]
struct Setting {
    size: f32,
    strong: bool,
}

/// Body text.
const BODY: Setting = Setting { size: BODY_SIZE, strong: false };

/// `blocks` drawn one under another.
pub(crate) fn show(ui: &mut Ui, blocks: &[Block], cx: &mut Context<'_>) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = MARKDOWN_BLOCK_GAP;
        blocks_ui(ui, blocks, cx);
    });
}

/// `blocks` drawn in order.
fn blocks_ui(ui: &mut Ui, blocks: &[Block], cx: &mut Context<'_>) {
    for block in blocks {
        block_ui(ui, block, cx);
    }
}

/// One block drawn.
fn block_ui(ui: &mut Ui, block: &Block, cx: &mut Context<'_>) {
    match block {
        Block::Heading { level, inline } => heading_ui(ui, *level, inline, cx),
        Block::Paragraph(inline) => paragraph_ui(ui, inline, cx),
        Block::Code { language, code, closed } => code_ui(ui, language, code, *closed, cx),
        Block::Quote(children) => quote_ui(ui, children, cx),
        Block::List { ordered, items } => list_ui(ui, *ordered, items, cx),
        Block::Table { alignments, header, rows } => table_ui(ui, alignments, header, rows, cx),
        Block::Rule => {
            ui.separator();
        }
    }
}

/// The text size of a heading of `level`: a title, a headline, a section, then body text.
pub fn heading_size(level: u8) -> f32 {
    match level {
        1 => TITLE_SIZE,
        2 => HEADLINE_SIZE,
        3 => SECTION_SIZE,
        _ => BODY_SIZE,
    }
}

/// A heading: bold at its level's size, a line under the first two levels.
fn heading_ui(ui: &mut Ui, level: u8, inline: &[Inline], cx: &mut Context<'_>) {
    inline_ui(ui, inline, Setting { size: heading_size(level), strong: true }, cx);
    if level <= 2 {
        let rect = ui.available_rect_before_wrap();
        ui.painter().hline(rect.x_range(), rect.top(), {
            let palette = Palette::of(ui);
            palette.line(palette.border)
        });
        ui.add_space(SPACE_XXS);
    }
}

/// A paragraph: its runs of text, each display maths centred on a line of its own.
fn paragraph_ui(ui: &mut Ui, inline: &[Inline], cx: &mut Context<'_>) {
    let mut start = 0;
    for (at, piece) in inline.iter().enumerate() {
        if let Inline::Math { source, display: true } = piece {
            inline_ui(ui, &inline[start..at], BODY, cx);
            ui.vertical_centered(|ui| math::show(ui, source, TITLE_SIZE));
            start = at + 1;
        }
    }
    inline_ui(ui, &inline[start..], BODY, cx);
}

/// A code block: a Mermaid block as a diagram when one is drawn, else the code.
fn code_ui(ui: &mut Ui, language: &str, code: &str, closed: bool, cx: &mut Context<'_>) {
    let id = cx.next_id();
    if language.eq_ignore_ascii_case("mermaid") && diagram_ui(ui, code, closed, id, cx) {
        return;
    }
    code_block_ui(ui, language, code, id, cx);
}

/// A Mermaid block: the host's drawing, else a flowchart drawn here; `false` when neither
/// drew it (a note says so once it is complete), for its source to be shown.
fn diagram_ui(ui: &mut Ui, source: &str, closed: bool, id: egui::Id, cx: &mut Context<'_>) -> bool {
    let complete = closed || !cx.streaming;
    if cx.host.diagram(ui, &Diagram { source, complete, id }) {
        return true;
    }
    if !complete {
        return false;
    }
    let drawn = egui::ScrollArea::horizontal()
        .id_salt(id.with("diagram"))
        .auto_shrink([false, true])
        .show(ui, |ui| mermaid::show(ui, source))
        .inner;
    if drawn.is_some() {
        return true;
    }
    let note = trellis_egui::words().text("trellis-markdown-diagram-unsupported");
    ui.label(RichText::new(note).small().color(Palette::of(ui).text_muted));
    false
}

/// The frame of a code block or a diagram: a surface with a border.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
pub fn code_frame(ui: &Ui) -> Frame {
    let palette = Palette::of(ui);
    Frame::new()
        .fill(palette.surface)
        .stroke(palette.line(palette.border))
        .corner_radius(RADIUS)
        .inner_margin(MARKDOWN_CODE_MARGIN)
}

/// The line over a code block or a diagram: `label` (its language) small and muted, at the
/// right a Copy button (Trellis's copy icon) copying `code`, then `actions` of the host's own
/// leftwards of it.
pub fn code_header(ui: &mut Ui, label: &str, code: &str, actions: impl FnOnce(&mut Ui)) {
    let muted = Palette::of(ui).text_muted;
    ui.horizontal(|ui| {
        if !label.is_empty() {
            ui.label(RichText::new(label).small().color(muted));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let copy = trellis_egui::words().text("trellis-copy");
            if controls::tool_button(ui, true, Icon::Copy, &copy).clicked() {
                ui.ctx().copy_text(code.to_string());
            }
            actions(ui);
        });
    });
}

/// A code block: its language and Copy button over the code, coloured by the host when it
/// can, scrolled sideways rather than wrapped.
fn code_block_ui(ui: &mut Ui, language: &str, code: &str, id: egui::Id, cx: &mut Context<'_>) {
    code_frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        code_header(ui, language, code, |_| {});
        let font = FontId::monospace(CODE_SIZE);
        let job = cx.host.highlight(ui, language, code, &font).unwrap_or_else(|| {
            LayoutJob::single_section(code.to_string(), TextFormat::simple(font, Palette::of(ui).text))
        });
        egui::ScrollArea::horizontal().id_salt(id).show(ui, |ui| {
            ui.add(egui::Label::new(job).selectable(true));
        });
    });
}

/// A quote: its blocks indented, a bar down their left.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
fn quote_ui(ui: &mut Ui, children: &[Block], cx: &mut Context<'_>) {
    let rect =
        Frame::new().inner_margin(MARKDOWN_QUOTE_MARGIN).show(ui, |ui| blocks_ui(ui, children, cx)).response.rect;
    let bar = Stroke::new(MARKDOWN_QUOTE_BAR, Palette::of(ui).border_strong);
    ui.painter().vline(rect.left() + MARKDOWN_QUOTE_BAR / 2.0 + 0.5, rect.y_range(), bar);
}

/// A list's marker for its item at `offset`: a task's box, a number or a bullet.
fn marker(item: &ListItem, ordered: Option<u64>, offset: usize) -> String {
    match (item.checked, ordered) {
        (Some(true), _) => "\u{2611}".to_string(),
        (Some(false), _) => "\u{2610}".to_string(),
        (None, Some(start)) => format!("{}.", start.saturating_add(offset as u64)),
        (None, None) => "\u{2022}".to_string(),
    }
}

/// A list: each item's marker beside its blocks.
fn list_ui(ui: &mut Ui, ordered: Option<u64>, items: &[ListItem], cx: &mut Context<'_>) {
    let muted = Palette::of(ui).text_muted;
    for (offset, item) in items.iter().enumerate() {
        ui.horizontal_top(|ui| {
            ui.add_space(SPACE_XS);
            ui.label(RichText::new(marker(item, ordered, offset)).size(BODY_SIZE).color(muted));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = SPACE_XS;
                blocks_ui(ui, &item.blocks, cx);
            });
        });
    }
}

/// A table in a frame, scrolled sideways when wide, its header row bold.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
fn table_ui(ui: &mut Ui, alignments: &[Alignment], header: &Row, rows: &[Row], cx: &mut Context<'_>) {
    let columns = header.len().max(rows.iter().map(Vec::len).max().unwrap_or_default());
    if columns == 0 {
        return;
    }
    let id = cx.next_id();
    let palette = Palette::of(ui);
    let frame = Frame::new()
        .fill(palette.page)
        .stroke(palette.line(palette.border))
        .corner_radius(RADIUS)
        .inner_margin(MARKDOWN_TABLE_MARGIN);
    frame.show(ui, |ui| {
        egui::ScrollArea::horizontal().id_salt(id).show(ui, |ui| {
            egui::Grid::new(id.with("grid"))
                .striped(true)
                .min_col_width(TABLE_COLUMN_MIN_WIDTH)
                .max_col_width(TABLE_COLUMN_MAX_WIDTH)
                .spacing([SPACE_M, MARKDOWN_BLOCK_GAP])
                .show(ui, |ui| {
                    if !header.is_empty() {
                        table_row_ui(ui, alignments, header, columns, true, cx);
                    }
                    for row in rows {
                        table_row_ui(ui, alignments, row, columns, false, cx);
                    }
                });
        });
    });
}

/// One row of `columns` cells (a missing cell left empty), bold when it is the `header`.
fn table_row_ui(ui: &mut Ui, alignments: &[Alignment], row: &Row, columns: usize, header: bool, cx: &mut Context<'_>) {
    for column in 0..columns {
        let alignment = alignments.get(column).copied().unwrap_or(Alignment::None);
        let layout = match alignment {
            Alignment::Right => Layout::right_to_left(Align::Center),
            Alignment::Center => Layout::centered_and_justified(egui::Direction::LeftToRight),
            Alignment::Left | Alignment::None => Layout::left_to_right(Align::Center),
        };
        let cell = row.get(column).map(Vec::as_slice).unwrap_or(&[]);
        ui.with_layout(layout, |ui| inline_ui(ui, cell, Setting { size: BODY_SIZE, strong: header }, cx));
    }
    ui.end_row();
}

/// Whether `piece` is drawn as a widget of its own (a link to click, maths) rather than as
/// text in a run.
fn is_widget(piece: &Inline) -> bool {
    matches!(piece, Inline::Link { .. } | Inline::Math { .. })
}

/// A run of inline pieces: one selectable label when it is all text, else wrapped widgets.
fn inline_ui(ui: &mut Ui, pieces: &[Inline], setting: Setting, cx: &mut Context<'_>) {
    if pieces.is_empty() {
        return;
    }
    let palette = Palette::of(ui);
    let strong = ui.visuals().strong_text_color();
    if !pieces.iter().any(is_widget) {
        let mut job = LayoutJob::default();
        for piece in pieces {
            append(&mut job, piece, setting, &palette, strong);
        }
        ui.add(egui::Label::new(job).wrap().selectable(true));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let mut pending = LayoutJob::default();
        for piece in pieces {
            if is_widget(piece) || matches!(piece, Inline::LineBreak) {
                flush(ui, &mut pending);
                widget_ui(ui, piece, setting, cx);
            } else {
                append(&mut pending, piece, setting, &palette, strong);
            }
        }
        flush(ui, &mut pending);
    });
}

/// The text gathered so far added as one selectable label, and the gathering emptied.
fn flush(ui: &mut Ui, pending: &mut LayoutJob) {
    if !pending.is_empty() {
        ui.add(egui::Label::new(std::mem::take(pending)).wrap().selectable(true));
    }
}

/// A piece drawn as a widget: a link, maths, or a line break in a wrapped row.
fn widget_ui(ui: &mut Ui, piece: &Inline, setting: Setting, cx: &mut Context<'_>) {
    match piece {
        Inline::Link { text, url, style } => link_ui(ui, text, url, *style, setting, cx),
        Inline::Math { source, .. } => {
            math::show(ui, source, setting.size);
        }
        _ => ui.end_row(),
    }
}

/// `rich` set as `style` and `setting` say.
fn styled(mut rich: RichText, style: Style, setting: Setting) -> RichText {
    if style.bold || setting.strong {
        rich = rich.strong();
    }
    if style.italic {
        rich = rich.italics();
    }
    if style.struck {
        rich = rich.strikethrough();
    }
    rich
}

/// A link: in the accent and underlined, opened by the host when clicked, if it may open
/// ([`opens`]); else its text, its address on hover.
fn link_ui(ui: &mut Ui, text: &str, url: &str, style: Style, setting: Setting, cx: &mut Context<'_>) {
    let palette = Palette::of(ui);
    let rich = styled(RichText::new(text).size(setting.size), style, setting);
    if opens(url) {
        let link = ui.add(egui::Link::new(rich.color(palette.accent_ink).underline())).on_hover_text(url);
        if link.clicked() {
            cx.host.open_link(ui.ctx(), url.trim());
        }
        return;
    }
    let label = ui.add(egui::Label::new(rich.color(palette.text)).wrap().selectable(true));
    if !url.is_empty() {
        label.on_hover_text(url);
    }
}

/// A piece of text added to `job`: bold text a little larger in the strong ink, code in
/// monospace on the muted fill, HTML muted.
fn append(job: &mut LayoutJob, piece: &Inline, setting: Setting, palette: &Palette, strong: Color32) {
    let (text, style, mut format) = match piece {
        Inline::Text(text, style) if style.bold || setting.strong => (
            text.as_str(),
            *style,
            TextFormat::simple(FontId::proportional(setting.size + MARKDOWN_STRONG_GROWTH), strong),
        ),
        Inline::Text(text, style) => {
            (text.as_str(), *style, TextFormat::simple(FontId::proportional(setting.size), palette.text))
        }
        Inline::Code(text, style) => {
            let mut format = TextFormat::simple(
                FontId::monospace((setting.size - MARKDOWN_CODE_SHRINK).max(SMALL_SIZE)),
                palette.text,
            );
            format.background = palette.muted;
            (text.as_str(), *style, format)
        }
        Inline::Html(text) => (
            text.as_str(),
            Style::default(),
            TextFormat::simple(FontId::proportional(setting.size), palette.text_muted),
        ),
        Inline::LineBreak => {
            ("\n", Style::default(), TextFormat::simple(FontId::proportional(setting.size), palette.text))
        }
        Inline::Link { text, .. } | Inline::Math { source: text, .. } => {
            (text.as_str(), Style::default(), TextFormat::simple(FontId::proportional(setting.size), palette.text))
        }
    };
    format.italics = style.italic;
    if style.struck {
        format.strikethrough = palette.line(palette.text_muted);
    }
    job.append(text, 0.0, format);
}
