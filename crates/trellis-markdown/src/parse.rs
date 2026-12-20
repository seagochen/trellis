//! Markdown read into blocks (CommonMark with GitHub's tables, strikethrough and task lists,
//! and `$…$` / `$$…$$` maths): the tree [`crate::Markdown`] draws. One function a kind of
//! block or event, so each stays small (a single `parse` would have a complexity near 70).
//!
//! The tree is bounded where it is read: at most [`DOCUMENT_LIMIT`] bytes of the source are
//! read, and the text it holds (and drawing it lays out) is no more, links by reference that
//! repeat their address included, whatever the source; quotes and lists nest at most
//! [`NESTING_LIMIT`] deep, so neither drawing the tree nor dropping it recurses deeper than
//! that, whatever the source.

use std::ops::Range;

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::{DOCUMENT_LIMIT, NESTING_LIMIT};

/// The extensions read: tables, strikethrough, task lists and maths.
const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS)
    .union(Options::ENABLE_MATH);

/// How a run of inline text is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    /// `**bold**`.
    pub bold: bool,
    /// `*italic*`.
    pub italic: bool,
    /// `~~struck~~`.
    pub struck: bool,
}

/// One piece of a paragraph, a heading or a table cell.
#[derive(Clone, Debug, PartialEq)]
pub enum Inline {
    /// Text as set.
    Text(String, Style),
    /// `` `code` ``.
    Code(String, Style),
    /// A link or an image (its text, or its address when it has none).
    Link {
        /// What the reader sees.
        text: String,
        /// Where it goes.
        url: String,
        /// How its text is set.
        style: Style,
    },
    /// Maths: `$…$`, or `$$…$$` set on a line of its own (`display`).
    Math {
        /// The LaTeX source between the dollars.
        source: String,
        /// Whether it is display maths.
        display: bool,
    },
    /// Raw HTML, shown as written (nothing is rendered).
    Html(String),
    /// A hard line break.
    LineBreak,
}

/// A table's row: each cell's pieces.
pub type Row = Vec<Vec<Inline>>;

/// One block of a document.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// A heading of `level` 1 to 6.
    Heading {
        /// 1 for `#`, 6 for `######`.
        level: u8,
        /// Its text.
        inline: Vec<Inline>,
    },
    /// A paragraph (an HTML block too).
    Paragraph(Vec<Inline>),
    /// A fenced or indented code block.
    Code {
        /// The fence's first word (`rust`, `mermaid`), empty when none.
        language: String,
        /// The code, without its last line break.
        code: String,
        /// Whether its closing fence has come (a reply still streaming has none yet).
        closed: bool,
    },
    /// A block quote.
    Quote(Vec<Block>),
    /// A list, numbered from `ordered` or bulleted.
    List {
        /// The first number of a numbered list.
        ordered: Option<u64>,
        /// Its items.
        items: Vec<ListItem>,
    },
    /// A table.
    Table {
        /// Each column's alignment.
        alignments: Vec<Alignment>,
        /// The header row.
        header: Row,
        /// The body rows.
        rows: Vec<Row>,
    },
    /// A thematic break.
    Rule,
    /// The end of a document not read: past [`DOCUMENT_LIMIT`] bytes of its source, or past
    /// where the text read from it reached as many. Always the last block.
    Omitted {
        /// How many bytes of the source were left unread.
        bytes: usize,
    },
}

/// One item of a list.
#[derive(Clone, Debug, PartialEq)]
pub struct ListItem {
    /// A task's box: ticked, not ticked, or no box.
    pub checked: Option<bool>,
    /// Its blocks.
    pub blocks: Vec<Block>,
}

/// A block still being read.
enum Container {
    Root(Vec<Block>),
    Heading { level: u8, inline: Vec<Inline> },
    Paragraph(Vec<Inline>),
    Code { language: String, code: String, range: Range<usize> },
    Quote(Vec<Block>),
    List { ordered: Option<u64>, items: Vec<ListItem> },
    Item { checked: Option<bool>, blocks: Vec<Block>, inline: Vec<Inline> },
    Table { alignments: Vec<Alignment>, header: Row, rows: Vec<Row> },
    TableHead(Row),
    TableRow(Row),
    TableCell(Vec<Inline>),
}

/// `source` read into blocks.
///
/// At most [`DOCUMENT_LIMIT`] bytes are read, up to the end of the last line within them (or
/// within a character of the limit, when it has no line break), and the text read from them is
/// at most [`DOCUMENT_LIMIT`] bytes too (links by reference repeat their address each time
/// they are used): reading stops before the piece that would take it past, and the blocks open
/// there are closed. A source read in part ends in [`Block::Omitted`] with how many bytes were
/// left. Quotes and lists nest at most
/// [`NESTING_LIMIT`] deep: a quote or a list that would nest deeper is read as its source, as
/// written, in a code block without a language, in the quote or list item around it.
pub fn parse(source: &str) -> Vec<Block> {
    let (source, past_limit) = within_limit(source);
    let mut reader = Reader {
        source,
        stack: vec![Container::Root(Vec::new())],
        spans: Spans::default(),
        links: Vec::new(),
        verbatim: None,
        budget: DOCUMENT_LIMIT,
        at: 0,
        stopped: None,
    };
    for (event, range) in Parser::new_ext(source, OPTIONS).into_offset_iter() {
        reader.event(event, range);
        if reader.stopped.is_some() {
            break;
        }
    }
    let (mut blocks, stopped) = reader.finish();
    let omitted = past_limit + stopped.map_or(0, |at| source.len().saturating_sub(at));
    if omitted > 0 {
        blocks.push(Block::Omitted { bytes: omitted });
    }
    blocks
}

/// The part of `source` read, at most [`DOCUMENT_LIMIT`] bytes ending with a line, and how
/// many bytes are left.
fn within_limit(source: &str) -> (&str, usize) {
    if source.len() <= DOCUMENT_LIMIT {
        return (source, 0);
    }
    let (head, _) = source.split_at(source.floor_char_boundary(DOCUMENT_LIMIT));
    let head = head.rfind('\n').map_or(head, |end| head.split_at(end + 1).0);
    (head, source.len() - head.len())
}

/// A heading's level as a number, 1 to 6.
pub fn heading_level(level: HeadingLevel) -> u8 {
    level as u8
}

/// Where the reading of a source stands.
struct Reader<'s> {
    source: &'s str,
    /// The blocks open, the document's root first.
    stack: Vec<Container>,
    /// The spans of emphasis open around the text read now.
    spans: Spans,
    /// The links and images open around the text read now, the outermost first (an image in a
    /// link, a badge, is part of the link's text).
    links: Vec<OpenLink>,
    /// The block nested too deep being passed over, kept as its source once it closes.
    verbatim: Option<Verbatim>,
    /// How many more bytes of text may be read before the text read reaches
    /// [`DOCUMENT_LIMIT`]: everything put in the tree is taken from it ([`Reader::spend`]).
    budget: usize,
    /// Where the event being read starts in the source.
    at: usize,
    /// Where the event starts at which the text read reached its limit, and reading stopped.
    stopped: Option<usize>,
}

/// How many spans of each kind of emphasis are open: the same kind may nest in itself
/// (`*a *b* c*`), and the text stays so set until the outermost closes.
#[derive(Default)]
struct Spans {
    strong: usize,
    emphasis: usize,
    struck: usize,
}

impl Spans {
    /// How text inside the spans open is set.
    fn style(&self) -> Style {
        Style { bold: self.strong > 0, italic: self.emphasis > 0, struck: self.struck > 0 }
    }
}

/// A link or an image being read.
struct OpenLink {
    /// Where it goes.
    url: String,
    /// Its text so far.
    text: String,
}

/// A quote or a list nested deeper than [`NESTING_LIMIT`], being passed over.
struct Verbatim {
    /// Where its source starts.
    start: usize,
    /// Its tags still open, itself included.
    open: usize,
}

impl Reader<'_> {
    /// One event read.
    fn event(&mut self, event: Event<'_>, range: Range<usize>) {
        self.at = range.start;
        if self.passed_over(&event, &range) {
            return;
        }
        match event {
            Event::Start(tag) => self.start(tag, range),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text),
            Event::Code(text) => self.put(&text, |style| Inline::Code(text.to_string(), style)),
            Event::Html(text) | Event::InlineHtml(text) => self.put(&text, |_| Inline::Html(text.to_string())),
            Event::InlineMath(source) => self.math(&source, false),
            Event::DisplayMath(source) => self.math(&source, true),
            Event::SoftBreak => self.put(" ", |style| Inline::Text(" ".into(), style)),
            Event::HardBreak => self.put(" ", |_| Inline::LineBreak),
            Event::Rule => {
                self.flush_item();
                self.push_block(Block::Rule);
            }
            Event::TaskListMarker(done) => self.mark_task(done),
            _ => {}
        }
    }

    /// A task's box, ticked when `done`, given to the list item it is in: the nearest one open
    /// (its paragraph is open in it when the list is loose).
    fn mark_task(&mut self, done: bool) {
        let item = self.stack.iter_mut().rev().find_map(|open| match open {
            Container::Item { checked, .. } => Some(checked),
            _ => None,
        });
        if let Some(checked) = item {
            *checked = Some(done);
        }
    }

    /// Whether `event` belongs to a quote or a list nested deeper than [`NESTING_LIMIT`]: the
    /// one that would open past it, and everything in it. Once it closes, its source is put
    /// where it stands, as written.
    fn passed_over(&mut self, event: &Event<'_>, range: &Range<usize>) -> bool {
        if let Some(verbatim) = &mut self.verbatim {
            match event {
                Event::Start(_) => verbatim.open += 1,
                Event::End(_) => verbatim.open -= 1,
                _ => {}
            }
            if verbatim.open == 0 {
                let start = verbatim.start;
                self.verbatim = None;
                self.put_verbatim(start..range.end);
            }
            return true;
        }
        let deepens = matches!(event, Event::Start(Tag::BlockQuote(_) | Tag::List(_)));
        if deepens && self.nesting() >= NESTING_LIMIT {
            self.verbatim = Some(Verbatim { start: range.start, open: 1 });
            return true;
        }
        false
    }

    /// How many quotes and lists are open.
    fn nesting(&self) -> usize {
        self.stack.iter().filter(|open| matches!(open, Container::Quote(_) | Container::List { .. })).count()
    }

    /// The source in `range` put where it stands as a code block, as written.
    fn put_verbatim(&mut self, range: Range<usize>) {
        let code = self.source.get(range).unwrap_or_default().trim_end_matches('\n').to_string();
        if !self.spend(code.len()) {
            return;
        }
        self.flush_item();
        self.push_block(Block::Code { language: String::new(), code, closed: true });
    }

    /// A tag opened: a block, or a part of a table or of inline text.
    fn start(&mut self, tag: Tag<'_>, range: Range<usize>) {
        let opened = match tag {
            Tag::Heading { level, .. } => Container::Heading { level: heading_level(level), inline: Vec::new() },
            Tag::Paragraph | Tag::HtmlBlock => Container::Paragraph(Vec::new()),
            Tag::CodeBlock(kind) => {
                let language = fence_language(&kind);
                let language = if self.spend(language.len()) { language } else { String::new() };
                Container::Code { language, code: String::new(), range }
            }
            Tag::BlockQuote(_) => Container::Quote(Vec::new()),
            Tag::List(ordered) => Container::List { ordered, items: Vec::new() },
            Tag::Table(alignments) => Container::Table { alignments, header: Vec::new(), rows: Vec::new() },
            other => return self.start_part(other),
        };
        self.flush_item();
        self.stack.push(opened);
    }

    /// A list item, a part of a table or a span of inline text opened.
    fn start_part(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Item => self.stack.push(Container::Item { checked: None, blocks: Vec::new(), inline: Vec::new() }),
            Tag::TableHead => self.stack.push(Container::TableHead(Vec::new())),
            Tag::TableRow => self.stack.push(Container::TableRow(Vec::new())),
            Tag::TableCell => self.stack.push(Container::TableCell(Vec::new())),
            Tag::Strong => self.spans.strong += 1,
            Tag::Emphasis => self.spans.emphasis += 1,
            Tag::Strikethrough => self.spans.struck += 1,
            Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } => {
                self.links.push(OpenLink { url: dest_url.into_string(), text: String::new() });
            }
            _ => {}
        }
    }

    /// A tag closed.
    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Heading(_)
            | TagEnd::Paragraph
            | TagEnd::HtmlBlock
            | TagEnd::CodeBlock
            | TagEnd::BlockQuote(_)
            | TagEnd::List(_)
            | TagEnd::Table => self.close_block(),
            TagEnd::Item => self.close_item(),
            TagEnd::TableHead | TagEnd::TableRow => self.close_row(),
            TagEnd::TableCell => self.close_cell(),
            TagEnd::Strong => self.spans.strong = self.spans.strong.saturating_sub(1),
            TagEnd::Emphasis => self.spans.emphasis = self.spans.emphasis.saturating_sub(1),
            TagEnd::Strikethrough => self.spans.struck = self.spans.struck.saturating_sub(1),
            TagEnd::Link | TagEnd::Image => self.close_link(),
            _ => {}
        }
    }

    /// The innermost block finished and put in the one around it.
    fn close_block(&mut self) {
        if self.stack.len() < 2 {
            return;
        }
        let quotes = self.stack.iter().filter(|open| matches!(open, Container::Quote(_))).count();
        if let Some(block) = self.stack.pop().and_then(|open| finished(self.source, open, quotes)) {
            self.push_block(block);
        }
    }

    /// A list item finished: its loose text a paragraph, the item put in its list.
    fn close_item(&mut self) {
        let Some(Container::Item { checked, mut blocks, inline }) = self.stack.pop() else { return };
        if !inline.is_empty() {
            blocks.push(Block::Paragraph(inline));
        }
        if let Some(Container::List { items, .. }) = self.stack.last_mut() {
            items.push(ListItem { checked, blocks });
        }
    }

    /// A table's header or row finished and put in its table.
    fn close_row(&mut self) {
        let row = self.stack.pop();
        let Some(Container::Table { header, rows, .. }) = self.stack.last_mut() else { return };
        match row {
            Some(Container::TableHead(cells)) => *header = cells,
            Some(Container::TableRow(cells)) => rows.push(cells),
            _ => {}
        }
    }

    /// A table cell finished and put in its row.
    fn close_cell(&mut self) {
        if let Some(Container::TableCell(inline)) = self.stack.pop()
            && let Some(Container::TableHead(cells) | Container::TableRow(cells)) = self.stack.last_mut()
        {
            cells.push(inline);
        }
    }

    /// A link or an image finished: its text (or its address, when it has none) added to the
    /// text of the link it is in, else put in the text as a link of its own.
    fn close_link(&mut self) {
        let Some(OpenLink { url, text }) = self.links.pop() else { return };
        // Its text is taken already; its address is new text, as is the address standing in
        // for its text.
        let stands_in = if text.is_empty() { url.len() } else { 0 };
        let own = if self.links.is_empty() { url.len() } else { 0 };
        if !self.spend(stands_in + own) {
            return;
        }
        let text = if text.is_empty() { url.clone() } else { text };
        match self.links.last_mut() {
            Some(outer) => outer.text.push_str(&text),
            None => self.push_inline(Inline::Link { text, url, style: self.spans.style() }),
        }
    }

    /// Text: in a code block, a link's text, or a run of its own.
    fn text(&mut self, text: &str) {
        if matches!(self.stack.last(), Some(Container::Code { .. })) {
            if self.spend(text.len())
                && let Some(Container::Code { code, .. }) = self.stack.last_mut()
            {
                code.push_str(text);
            }
            return;
        }
        self.put(text, |style| Inline::Text(text.to_string(), style));
    }

    /// Maths, inline or `display`; in a link, its source as the link's text.
    fn math(&mut self, source: &str, display: bool) {
        self.put(source, |_| Inline::Math { source: source.to_string(), display });
    }

    /// `piece` set as the text is now, or `in_link` added to the text of the innermost link
    /// being read; neither once the text read would pass its limit (`in_link` is as long as
    /// the text `piece` holds, or longer).
    fn put(&mut self, in_link: &str, piece: impl FnOnce(Style) -> Inline) {
        if !self.spend(in_link.len()) {
            return;
        }
        match self.links.last_mut() {
            Some(link) => link.text.push_str(in_link),
            None => {
                let piece = piece(self.spans.style());
                self.push_inline(piece);
            }
        }
    }

    /// Whether `bytes` more of text may be read: if so they are taken from the budget, else
    /// reading stops where the event being read starts.
    fn spend(&mut self, bytes: usize) -> bool {
        if self.stopped.is_some() {
            return false;
        }
        match self.budget.checked_sub(bytes) {
            Some(left) => {
                self.budget = left;
                true
            }
            None => {
                self.stopped = Some(self.at);
                false
            }
        }
    }

    /// The blocks read, every block still open closed (reading stopped in them): a code block
    /// cut short is not closed; a link cut short is left out. With them, where reading stopped,
    /// if it did before the end.
    fn finish(mut self) -> (Vec<Block>, Option<usize>) {
        self.links.clear();
        while self.stack.len() > 1 {
            match self.stack.last_mut() {
                Some(Container::Item { .. }) => self.close_item(),
                Some(Container::TableCell(_)) => self.close_cell(),
                Some(Container::TableHead(_) | Container::TableRow(_)) => self.close_row(),
                Some(Container::Code { range, .. }) => {
                    range.end = range.start;
                    self.close_block();
                }
                _ => self.close_block(),
            }
        }
        let blocks = match self.stack.pop() {
            Some(Container::Root(blocks)) => blocks,
            _ => Vec::new(),
        };
        (blocks, self.stopped)
    }

    /// The loose text of a tight list item made a paragraph before a block opens in it.
    fn flush_item(&mut self) {
        if let Some(Container::Item { blocks, inline, .. }) = self.stack.last_mut()
            && !inline.is_empty()
        {
            blocks.push(Block::Paragraph(std::mem::take(inline)));
        }
    }

    /// `block` put in the innermost container of blocks.
    fn push_block(&mut self, block: Block) {
        if let Some(Container::Root(blocks) | Container::Quote(blocks) | Container::Item { blocks, .. }) =
            self.stack.last_mut()
        {
            blocks.push(block);
        }
    }

    /// `piece` put in the innermost container of inline pieces.
    fn push_inline(&mut self, piece: Inline) {
        if let Some(
            Container::Heading { inline, .. }
            | Container::Paragraph(inline)
            | Container::Item { inline, .. }
            | Container::TableCell(inline),
        ) = self.stack.last_mut()
        {
            inline.push(piece);
        }
    }
}

/// The block an open container makes once closed (none for the root, an item or a table's
/// part, which close on their own), in as many `quotes` as are open around it.
fn finished(source: &str, open: Container, quotes: usize) -> Option<Block> {
    Some(match open {
        Container::Heading { level, inline } => Block::Heading { level, inline },
        Container::Paragraph(mut inline) => {
            trim_html_end(&mut inline);
            Block::Paragraph(inline)
        }
        Container::Code { language, mut code, range } => {
            if code.ends_with('\n') {
                code.pop();
            }
            Block::Code { language, code, closed: fence_is_closed(source, &range, quotes) }
        }
        Container::Quote(blocks) => Block::Quote(blocks),
        Container::List { ordered, items } => Block::List { ordered, items },
        Container::Table { alignments, header, rows } => Block::Table { alignments, header, rows },
        _ => return None,
    })
}

/// An HTML block's last line break dropped.
fn trim_html_end(inline: &mut [Inline]) {
    if let Some(Inline::Html(text)) = inline.last_mut() {
        let kept = text.trim_end_matches('\n').len();
        text.truncate(kept);
    }
}

/// A code block's language: a fence's first word, none for an indented block.
fn fence_language(kind: &CodeBlockKind<'_>) -> String {
    match kind {
        CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or_default().to_string(),
        CodeBlockKind::Indented => String::new(),
    }
}

/// Whether the fenced code block in `source[range]`, in as many `quotes` as are open around it,
/// ends with its closing fence: a Mermaid block still streaming is not drawn (nor sent to a
/// host's renderer) until it has. Its lines are read without their quotes' markers.
pub(crate) fn fence_is_closed(source: &str, range: &Range<usize>, quotes: usize) -> bool {
    let Some(slice) = source.get(range.clone()) else { return false };
    let mut lines = slice.lines().map(|line| unquoted(line, quotes));
    let Some(opening) = lines.next() else { return false };
    let opening = opening.trim_start();
    let fence = match opening.chars().next() {
        Some(c @ ('`' | '~')) if opening.starts_with(&c.to_string().repeat(3)) => c,
        _ => return true,
    };
    let length = opening.chars().take_while(|&c| c == fence).count();
    let Some(last) = lines.next_back() else { return false };
    let last = last.trim();
    last.len() >= length && last.chars().all(|c| c == fence)
}

/// `line` without the markers of the `quotes` it is in (each `>` after any spaces), as far as
/// it has them.
fn unquoted(mut line: &str, quotes: usize) -> &str {
    for _ in 0..quotes {
        match line.trim_start().strip_prefix('>') {
            Some(rest) => line = rest,
            None => break,
        }
    }
    line
}
