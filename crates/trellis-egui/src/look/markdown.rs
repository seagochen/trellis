//! The sizes of Markdown documents (`trellis-markdown`): the gaps between blocks, the margins
//! of code, tables and quotes, how bold and inline code are sized, and a flowchart's layout
//! and lines.

use egui::{Margin, Vec2};

use super::tokens::{LINE_WIDTH, LINE_WIDTH_HIGH, SPACE_S, SPACE_XL, SPACE_XS};

/// The gap between a Markdown document's blocks (`trellis-markdown`).
pub const MARKDOWN_BLOCK_GAP: f32 = 6.0;
/// The inner margin of a Markdown code block or diagram.
pub const MARKDOWN_CODE_MARGIN: Margin = Margin::same(8);
/// The inner margin of a Markdown table.
pub const MARKDOWN_TABLE_MARGIN: Margin = Margin::same(6);
/// The inner margin of a Markdown quote, room on the left for its bar.
pub const MARKDOWN_QUOTE_MARGIN: Margin = Margin { left: 10, right: 4, top: 2, bottom: 2 };
/// The width of a Markdown quote's bar.
pub const MARKDOWN_QUOTE_BAR_WIDTH: f32 = 3.0;
/// How much larger bold Markdown text is than the text around it.
pub const MARKDOWN_STRONG_GROWTH: f32 = 0.5;
/// How much smaller inline code is than the text around it (never below
/// [`SMALL_SIZE`](super::SMALL_SIZE)).
pub const MARKDOWN_CODE_SHRINK: f32 = 1.0;
/// The least size Markdown maths is set at, however small it is asked for or its scripts
/// shrink: a glyph still drawn.
pub const MARKDOWN_MATH_MIN_SIZE: f32 = 4.0;
/// The greatest size Markdown maths is set at, however large it is asked for: a glyph still
/// fits the font atlas.
pub const MARKDOWN_MATH_MAX_SIZE: f32 = 128.0;
/// The gap between a Markdown flowchart's layers, and between the nodes of a layer.
pub const MARKDOWN_FLOW_LAYER_GAP: f32 = 48.0;
/// See [`MARKDOWN_FLOW_LAYER_GAP`].
pub const MARKDOWN_FLOW_NODE_GAP: f32 = 16.0;
/// How far a flowchart's link bends out for each layer it passes over.
pub const MARKDOWN_FLOW_BEND: f32 = 26.0;
/// How far apart the middles of flowchart links joining the same two nodes run (one each
/// way, or the same way twice): room for a link's text between them.
pub const MARKDOWN_FLOW_LANE: f32 = SPACE_XL;
/// The room round a flowchart node's text, across and down: a box's, and a diamond's.
pub const MARKDOWN_FLOW_BOX_PAD: Vec2 = Vec2::new(20.0, 12.0);
/// See [`MARKDOWN_FLOW_BOX_PAD`].
pub const MARKDOWN_FLOW_DIAMOND_PAD: Vec2 = Vec2::new(28.0, 18.0);
/// The room round a flowchart, past its nodes and bent links.
pub const MARKDOWN_FLOW_EDGE: f32 = SPACE_XS;
/// The width of a flowchart's links; under high contrast, as much bolder as a line is.
pub const MARKDOWN_FLOW_LINE_WIDTH: f32 = 1.3;
/// See [`MARKDOWN_FLOW_LINE_WIDTH`].
pub const MARKDOWN_FLOW_LINE_WIDTH_HIGH: f32 = MARKDOWN_FLOW_LINE_WIDTH * LINE_WIDTH_HIGH / LINE_WIDTH;
/// A dotted flowchart link's dash, and the gap between dashes.
pub const MARKDOWN_FLOW_DASH: f32 = 5.0;
/// See [`MARKDOWN_FLOW_DASH`].
pub const MARKDOWN_FLOW_DASH_GAP: f32 = SPACE_XS;
/// A flowchart arrowhead's length, and its half-width.
pub const MARKDOWN_FLOW_ARROW: Vec2 = Vec2::new(SPACE_S, SPACE_XS);
