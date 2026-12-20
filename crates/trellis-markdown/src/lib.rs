//! Markdown drawn with egui in the Trellis look, what notes and assistant replies need
//! (maths and flowcharts, safe links; nested lists, tables with alignment, code blocks with a Copy button,
//! fences still streaming):
//!
//! - headings, paragraphs with bold, italic, struck and inline code, links, nested lists and
//!   task lists, quotes, rules, tables with their columns' alignment, code blocks and raw
//!   HTML shown as written; an image shows its text as a link to it (nothing is fetched);
//! - `$…$` and `$$…$$` set as maths ([`math`]);
//! - a ```` ```mermaid ```` block: first offered to the host ([`Host::diagram`], e.g. a
//!   renderer of its own), else drawn when it is a flowchart ([`mermaid`]), else its source
//!   under a note.
//!
//! The host injects what is its own through [`Host`]: opening a link, colouring code, drawing
//! a diagram. Every colour and size comes from `trellis_egui::look`.
//!
//! The source may come from anyone (a model's reply, a user's file), so what it costs to draw
//! is bounded where it is read, and what goes past a bound is shown as written rather than
//! drawn:
//!
//! - quotes and lists nest at most [`NESTING_LIMIT`] deep ([`parse`]), and maths' groups and
//!   arguments as deep ([`math`]): deeper, the block or the formula is shown as its source;
//! - a formula is at most [`math::SOURCE_LIMIT`] bytes long, and its size is held between the
//!   look's least and greatest maths size;
//! - a document is read up to [`DOCUMENT_LIMIT`] bytes, and the text read from it is no more
//!   (links by reference repeat their address each time they are used), a note saying the
//!   rest is not shown: laying out text takes egui some 170 bytes of memory a byte (a 4 MB
//!   document drawn whole would take some 0.7 GB), so the limit bounds what drawing any
//!   document takes;
//! - a flowchart has at most [`mermaid::NODE_LIMIT`] nodes and [`mermaid::LINK_LIMIT`] links,
//!   more and its source is shown under a note saying it is too large;
//! - a document and a flowchart are read once while their source stays the same, not every frame.

pub mod math;
pub mod mermaid;
mod parse;
mod render;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{FontId, Ui};

pub use parse::{Block, Inline, ListItem, Row, Style, heading_level, parse};
pub use render::{code_frame, code_header, heading_size};

/// How deep quotes and lists may nest in a document, and groups and arguments in a formula
/// (`{…}`, a script, the argument of `\frac`, `\sqrt` or an accent each one level): a quote or
/// a list nested deeper is shown as its source, as written, in a code block ([`parse`]); a
/// formula nested deeper is shown as its source ([`math::show`]). Drawing a document then needs
/// a bounded stack whatever its source, well within a thread's 2 MiB.
pub const NESTING_LIMIT: usize = 32;

/// The longest document read, in bytes of its source, and the most text read from it, in bytes:
/// the rest of a longer one is not shown, a note says so ([`parse`], [`Block::Omitted`]). Text
/// laid out by egui takes some 170 bytes of memory a byte, so a document drawn takes at most
/// some 90 MB whatever its source.
pub const DOCUMENT_LIMIT: usize = 512 * 1024;

/// What the program showing Markdown adds: how links open, code is coloured, diagrams are
/// drawn. Every method but [`Host::open_link`] has a
/// default that does nothing of the program's own.
pub trait Host {
    /// Open the link `url` the reader clicked: only web and mail links ([`opens`]) are
    /// clickable. By default egui's own `open_url` (a new tab).
    fn open_link(&mut self, ctx: &egui::Context, url: &str) {
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }

    /// `code` in `language` (a fence's first word) laid out coloured in `font`, or `None` for
    /// plain text in the look's text colour.
    fn highlight(&mut self, ui: &Ui, language: &str, code: &str, font: &FontId) -> Option<LayoutJob> {
        let _ = (ui, language, code, font);
        None
    }

    /// Draw `diagram` (a Mermaid block) the program's own way; `true` when it did, `false` to
    /// have it drawn here (a flowchart) or shown as its source.
    fn diagram(&mut self, ui: &mut Ui, diagram: &Diagram<'_>) -> bool {
        let _ = (ui, diagram);
        false
    }
}

/// A Mermaid block offered to [`Host::diagram`].
#[derive(Clone, Copy, Debug)]
pub struct Diagram<'s> {
    /// Its source, inside the fences.
    pub source: &'s str,
    /// Whether it is all there: its fence closed, or the document not streaming.
    pub complete: bool,
    /// A key of this block, the same from frame to frame: for what the host keeps about it
    /// (a render, whether its source is shown).
    pub id: egui::Id,
}

/// A Markdown document to draw.
#[derive(Clone, Copy, Debug)]
pub struct Markdown<'s> {
    source: &'s str,
    salt: egui::Id,
    streaming: bool,
}

impl<'s> Markdown<'s> {
    /// `source` to draw.
    pub fn new(source: &'s str) -> Self {
        Self { source, salt: egui::Id::NULL, streaming: false }
    }

    /// Keys this document's scroll areas, tables and diagrams apart from another's in the same
    /// place (a transcript's messages). Salted with the id of the `Ui` it is shown in, as
    /// egui's `id_salt`s are: documents with the same salt under different parents stay apart.
    pub fn id_salt(mut self, id_salt: impl egui::AsIdSalt) -> Self {
        self.salt = egui::Id::new(id_salt);
        self
    }

    /// Whether the document is still coming in (a reply streaming): a diagram whose fence has
    /// not closed yet is shown as its source until it has.
    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    /// Draw the document in `ui`, `host` adding what is its own. The source is read once while
    /// it stays the same from frame to frame ([`parse`] bounds what it reads). The response
    /// is the whole document's.
    pub fn show(self, ui: &mut Ui, host: &mut dyn Host) -> egui::Response {
        let blocks = read(ui.ctx(), self.source);
        let salt = ui.make_persistent_id(("trellis-markdown", self.salt));
        ui.scope(|ui| render::show(ui, &blocks, &mut render::Context::new(host, salt, self.streaming))).response
    }
}

/// Reads a document's source for [`read`].
#[derive(Default)]
struct Reading;

impl egui::cache::ComputerMut<&str, Arc<[Block]>> for Reading {
    fn compute(&mut self, source: &str) -> Arc<[Block]> {
        parse(source).into()
    }
}

/// The blocks of `source`, read the first frame it is drawn and kept in `ctx`'s memory while it
/// is drawn every frame.
fn read(ctx: &egui::Context, source: &str) -> Arc<[Block]> {
    ctx.memory_mut(|memory| memory.caches.cache::<egui::cache::FrameCache<Arc<[Block]>, Reading>>().get(source).clone())
}

/// Whether a link may be opened: a web page or a mail address, not a file, a
/// script or another program's own scheme. Any other link shows its text, its address on
/// hover.
pub fn opens(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"].iter().any(|scheme| lower.starts_with(scheme))
}
