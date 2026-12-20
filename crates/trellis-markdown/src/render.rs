//! The blocks drawn: one function a kind of block, every colour and size from the look.

use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, FontId, Frame, Layout, RichText, Stroke, Ui};
use pulldown_cmark::Alignment;
use trellis_egui::controls;
use trellis_egui::icons::Icon;
use trellis_egui::look::markdown::{
    MARKDOWN_BLOCK_GAP, MARKDOWN_CODE_MARGIN, MARKDOWN_CODE_SHRINK, MARKDOWN_QUOTE_BAR_WIDTH, MARKDOWN_QUOTE_MARGIN,
    MARKDOWN_STRONG_GROWTH, MARKDOWN_TABLE_MARGIN,
};
use trellis_egui::look::{
    BODY_SIZE, CODE_SIZE, HEADLINE_SIZE, Palette, RADIUS, SECTION_SIZE, SMALL_SIZE, SPACE_M, SPACE_XS, SPACE_XXS,
    TABLE_COLUMN_MAX_WIDTH, TABLE_COLUMN_MIN_WIDTH, TITLE_SIZE,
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
    /// The formulas drawn so far: the next one's number. Formulas are keyed apart from the
    /// blocks, so a block's key depends only on the blocks before it, not on which formulas
    /// are wide enough to scroll.
    next_math: usize,
}

impl<'h> Context<'h> {
    /// Drawing for `host`, keys made from `salt`.
    pub(crate) fn new(host: &'h mut dyn Host, salt: egui::Id, streaming: bool) -> Self {
        Self { host, salt, streaming, next: 0, next_math: 0 }
    }

    /// The key of the next block that keeps something (a scroll area, a diagram).
    fn next_id(&mut self) -> egui::Id {
        self.next += 1;
        self.salt.with(self.next)
    }

    /// The key of the next formula, whether it scrolls or not.
    fn next_math_id(&mut self) -> egui::Id {
        self.next_math += 1;
        self.salt.with(("math", self.next_math))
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
        Block::Omitted { .. } => note_ui(ui, "trellis-markdown-too-long"),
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

/// A paragraph: its runs of text, each display maths centred on a line of its own (scrolled
/// sideways, as inline maths is, when wider than the column).
fn paragraph_ui(ui: &mut Ui, inline: &[Inline], cx: &mut Context<'_>) {
    let mut start = 0;
    for (at, piece) in inline.iter().enumerate() {
        if let Inline::Math { source, display: true } = piece {
            inline_ui(ui, &inline[start..at], BODY, cx);
            ui.vertical_centered(|ui| maths_ui(ui, source, Setting { size: TITLE_SIZE, strong: false }, cx));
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
/// drew it (a note says why once it is complete: not a flowchart, or too large), for its source
/// to be shown.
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
        .show(ui, |ui| mermaid::draw(ui, source))
        .inner;
    let key = match drawn {
        Ok(_) => return true,
        Err(mermaid::Undrawn::Unsupported) => "trellis-markdown-diagram-unsupported",
        Err(mermaid::Undrawn::TooLarge) => "trellis-markdown-diagram-too-large",
    };
    note_ui(ui, key);
    false
}

/// A note of the document's own, small and muted: the translation of `key`.
fn note_ui(ui: &mut Ui, key: &str) {
    let note = trellis_egui::words().text(key);
    ui.label(RichText::new(note).small().color(Palette::of(ui).text_muted));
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
            if controls::IconAction::new(Icon::Copy, &copy).tooltip().show(ui).clicked() {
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
    let bar = Stroke::new(MARKDOWN_QUOTE_BAR_WIDTH, Palette::of(ui).border_strong);
    ui.painter().vline(rect.left() + MARKDOWN_QUOTE_BAR_WIDTH / 2.0 + 0.5, rect.y_range(), bar);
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
    let widths: Vec<f32> = (0..columns).map(|column| column_width(ui, header, rows, column)).collect();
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
                        table_row_ui(ui, alignments, header, &widths, true, cx);
                    }
                    for row in rows {
                        table_row_ui(ui, alignments, row, &widths, false, cx);
                    }
                });
        });
    });
}

/// How wide column `column` of a table is: as its widest cell set on one row, between the
/// look's least and greatest column width.
fn column_width(ui: &Ui, header: &Row, rows: &[Row], column: usize) -> f32 {
    let widest = |row: &Row, strong: bool| {
        row.get(column).map_or(0.0, |cell| natural_size(ui, cell, Setting { size: BODY_SIZE, strong }).x)
    };
    let widest = rows.iter().map(|row| widest(row, false)).fold(widest(header, true), f32::max);
    widest.ceil().clamp(TABLE_COLUMN_MIN_WIDTH, TABLE_COLUMN_MAX_WIDTH)
}

/// One row, a cell a column of `widths` (a missing cell left empty), bold when it is the
/// `header`.
fn table_row_ui(ui: &mut Ui, alignments: &[Alignment], row: &Row, widths: &[f32], header: bool, cx: &mut Context<'_>) {
    for (column, &width) in widths.iter().enumerate() {
        let alignment = alignments.get(column).copied().unwrap_or(Alignment::None);
        let cell = row.get(column).map(Vec::as_slice).unwrap_or(&[]);
        table_cell_ui(ui, cell, width, alignment, Setting { size: BODY_SIZE, strong: header }, cx);
    }
    ui.end_row();
}

/// A cell exactly its column's `width`, centred on its row: its pieces measured, then set as
/// wide as they are, moved along by as much of the room they leave as `alignment` says (none,
/// half or all of it).
/// A cell never takes more than its column, so every cell stays under its header.
fn table_cell_ui(
    ui: &mut Ui,
    cell: &[Inline],
    width: f32,
    alignment: Alignment,
    setting: Setting,
    cx: &mut Context<'_>,
) {
    let natural = natural_size(ui, cell, setting);
    let content = natural.x.ceil().min(width);
    let share = match alignment {
        Alignment::Right => 1.0,
        Alignment::Center => 0.5,
        Alignment::Left | Alignment::None => 0.0,
    };
    // As tall as its content: the grid centres it on its row.
    ui.allocate_ui_with_layout(egui::vec2(width, natural.y), Layout::left_to_right(Align::Min), |ui| {
        ui.set_width(width);
        ui.add_space((width - content) * share);
        ui.allocate_ui_with_layout(egui::vec2(content, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_max_width(content);
            inline_ui(ui, cell, setting, cx);
        });
    });
}

/// Whether `piece` is drawn as a widget of its own (a link to click, maths) rather than as
/// text in a run.
fn is_widget(piece: &Inline) -> bool {
    matches!(piece, Inline::Link { .. } | Inline::Math { .. })
}

/// A run of inline pieces: one selectable label when it is all text, else set in rows.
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
    let parts = parts(pieces, setting, &palette, strong);
    let line = parts.iter().map(|part| part_size(ui, part, setting).y).fold(0.0, f32::max);
    let rows = Layout::left_to_right(Align::Center).with_main_wrap(true);
    ui.allocate_ui_with_layout(egui::vec2(ui.available_size_before_wrap().x, line), rows, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        // Each widget one row tall: the run, not the widget, breaks the rows.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        for part in &parts {
            match part {
                Part::Text(job) => text_ui(ui, job, line),
                Part::Piece(piece) => widget_ui(ui, piece, setting, line, cx),
            }
        }
    });
}

/// A part of a run set in rows: text gathered into one job, or a piece of its own (a link,
/// maths, a line break).
///
/// The rule every part keeps: it is set as boxes one row tall, each centred on a row as tall as
/// the run's tallest part, so the text, the links and the maths of a run share one baseline
/// on every row, however the run wraps.
enum Part<'p> {
    Text(LayoutJob),
    Piece(&'p Inline),
}

/// `pieces` as the parts they are set in: each stretch of text one job.
fn parts<'p>(pieces: &'p [Inline], setting: Setting, palette: &Palette, strong: Color32) -> Vec<Part<'p>> {
    let mut parts = Vec::new();
    for piece in pieces {
        if is_widget(piece) || matches!(piece, Inline::LineBreak) {
            parts.push(Part::Piece(piece));
            continue;
        }
        if !matches!(parts.last(), Some(Part::Text(_))) {
            parts.push(Part::Text(LayoutJob::default()));
        }
        if let Some(Part::Text(job)) = parts.last_mut() {
            append(job, piece, setting, palette, strong);
        }
    }
    parts
}

/// How large `part` is set on one row: a row as tall as it holds it.
fn part_size(ui: &Ui, part: &Part<'_>, setting: Setting) -> egui::Vec2 {
    match part {
        Part::Text(job) => ui.fonts_mut(|fonts| fonts.layout_job(job.clone())).size(),
        Part::Piece(Inline::Link { text, style, .. }) => {
            ui.fonts_mut(|fonts| fonts.layout_job(link_job(ui, text, *style, setting))).size()
        }
        Part::Piece(Inline::Math { source, .. }) => math::size(ui, source, setting.size),
        Part::Piece(_) => egui::Vec2::ZERO,
    }
}

/// How large `pieces` are set as [`parts`] with no row broken but at their line breaks: as
/// wide as the widest of their rows, as tall as all of them.
fn natural_size(ui: &Ui, pieces: &[Inline], setting: Setting) -> egui::Vec2 {
    let (palette, strong) = (Palette::of(ui), ui.visuals().strong_text_color());
    let (mut whole, mut row) = (egui::Vec2::ZERO, egui::Vec2::ZERO);
    for part in &parts(pieces, setting, &palette, strong) {
        if matches!(part, Part::Piece(Inline::LineBreak)) {
            whole = egui::vec2(whole.x.max(row.x), whole.y + row.y);
            row = egui::Vec2::ZERO;
        } else {
            let size = part_size(ui, part, setting);
            row = egui::vec2(row.x + size.x, row.y.max(size.y));
        }
    }
    egui::vec2(whole.x.max(row.x), whole.y + row.y)
}

/// Where `job` breaks set on from where the row has got to, as a label would break it there:
/// the bytes of its text on each row, a row it breaks after without its trailing spaces. A
/// word too long for a whole row breaks within itself.
fn rows(ui: &Ui, job: &LayoutJob) -> Vec<std::ops::Range<usize>> {
    let width = ui.available_width();
    let mut wrapped = job.clone();
    wrapped.wrap.max_width = width;
    if let Some(first) = wrapped.sections.first_mut() {
        first.leading_space = width - ui.available_size_before_wrap().x;
    }
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(wrapped));
    // Where each character starts, and the text's end: a row's characters counted to bytes.
    let bytes: Vec<usize> = job.text.char_indices().map(|(at, _)| at).chain(std::iter::once(job.text.len())).collect();
    let (mut start, mut char_end) = (0, 0);
    let mut rows = Vec::new();
    for (index, row) in galley.rows.iter().enumerate() {
        char_end += usize::from(row.char_count_including_newline());
        let end = bytes.get(char_end).copied().unwrap_or(job.text.len());
        let kept = if index + 1 < galley.rows.len() { job.text[start..end].trim_end().len() } else { end - start };
        rows.push(start..start + kept);
        start = end;
    }
    rows
}

/// `job` set on from where the row has got to, each of its [`rows`] a label of its own and a
/// new row begun at each break.
fn text_ui(ui: &mut Ui, job: &LayoutJob, line: f32) {
    for (index, row) in rows(ui, job).into_iter().enumerate() {
        if index > 0 {
            new_row(ui, line);
        }
        if !row.is_empty() {
            ui.add(egui::Label::new(slice(job, row)).extend().selectable(true));
        }
    }
}

/// The part of `job` in `range` (bytes of its text), its formats kept.
fn slice(job: &LayoutJob, range: std::ops::Range<usize>) -> LayoutJob {
    let mut part = LayoutJob::default();
    for section in &job.sections {
        let (start, end) = (usize::from(section.byte_range.start), usize::from(section.byte_range.end));
        let (from, to) = (start.max(range.start), end.min(range.end));
        if from < to {
            part.append(&job.text[from..to], 0.0, section.format.clone());
        }
    }
    part
}

/// A new row begun, as tall as `line`.
fn new_row(ui: &mut Ui, line: f32) {
    ui.end_row();
    ui.allocate_exact_size(egui::vec2(0.0, line), egui::Sense::hover());
}

/// A piece drawn as a widget in a row `line` tall: a link, maths, or a line break.
fn widget_ui(ui: &mut Ui, piece: &Inline, setting: Setting, line: f32, cx: &mut Context<'_>) {
    match piece {
        Inline::Link { text, url, style } => {
            let job = link_job(ui, text, *style, setting);
            for (index, row) in rows(ui, &job).into_iter().enumerate() {
                if index > 0 {
                    new_row(ui, line);
                }
                if !row.is_empty() {
                    link_ui(ui, &text[row], url, *style, setting, cx);
                }
            }
        }
        Inline::Math { source, .. } => maths_ui(ui, source, setting, cx),
        _ => new_row(ui, line),
    }
}

/// The text of a link as it is set, for measuring and breaking it.
fn link_job(ui: &Ui, text: &str, style: Style, setting: Setting) -> LayoutJob {
    let rich = styled(RichText::new(text).size(setting.size), style, setting);
    let job = egui::WidgetText::from(rich).into_layout_job(ui.style(), egui::FontSelection::Default, ui.text_valign());
    std::sync::Arc::unwrap_or_clone(job)
}

/// Inline maths: in the row, or, wider than a whole row, on a row of its own scrolled sideways
/// as a code block is.
fn maths_ui(ui: &mut Ui, source: &str, setting: Setting, cx: &mut Context<'_>) {
    let id = cx.next_math_id();
    let width = ui.available_width();
    if math::size(ui, source, setting.size).x <= width {
        math::show(ui, source, setting.size);
        return;
    }
    egui::ScrollArea::horizontal().id_salt(id).max_width(width).show(ui, |ui| {
        math::show(ui, source, setting.size);
    });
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

/// A link: Trellis's ([`controls::text_link`]), opened by the host when clicked, if it may
/// open ([`opens`]); else its text, its address on hover. Either is one row of the run, as
/// tall as its text ([`link_job`] measures it).
fn link_ui(ui: &mut Ui, text: &str, url: &str, style: Style, setting: Setting, cx: &mut Context<'_>) {
    let palette = Palette::of(ui);
    let rich = styled(RichText::new(text).size(setting.size), style, setting);
    if opens(url) {
        let link = controls::text_link(ui, rich).on_hover_text(url);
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
