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

pub mod math;
pub mod mermaid;
mod parse;
mod render;
#[cfg(test)]
mod tests;

use std::hash::Hash;

use egui::text::LayoutJob;
use egui::{FontId, Ui};

pub use parse::{Block, Inline, ListItem, Row, Style, heading_level, parse};
pub use render::{code_frame, code_header, heading_size};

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
        Self { source, salt: egui::Id::new("trellis-markdown"), streaming: false }
    }

    /// Keys this document's scroll areas, tables and diagrams apart from another's in the same
    /// place (a transcript's messages).
    pub fn id_salt(mut self, salt: impl Hash + std::fmt::Debug) -> Self {
        self.salt = egui::Id::new(("trellis-markdown", salt));
        self
    }

    /// Whether the document is still coming in (a reply streaming): a diagram whose fence has
    /// not closed yet is shown as its source until it has.
    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    /// Draw the document in `ui`, `host` adding what is its own.
    pub fn show(self, ui: &mut Ui, host: &mut dyn Host) {
        let blocks = parse(self.source);
        render::show(ui, &blocks, &mut render::Context::new(host, self.salt, self.streaming));
    }
}

/// Whether a link may be opened: a web page or a mail address, not a file, a
/// script or another program's own scheme. Any other link shows its text, its address on
/// hover.
pub fn opens(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"].iter().any(|scheme| lower.starts_with(scheme))
}
