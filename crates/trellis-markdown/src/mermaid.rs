//! Mermaid flowcharts, the kind notes draw: `flowchart` or `graph`
//! with a direction (`LR`, `RL`, `TD`, `TB`, `BT`), nodes as `id`,
//! `id[text]`, `id(text)`, `id([text])`, `id((text))` or `id{text}`, and
//! links `-->`, `---`, `-.->`, `==>` (with `|text|` or `-- text -->` on
//! them), chained (`a --> b --> c`) or `;`-separated. Laid out in layers by
//! the longest path to each node and painted with egui: no JavaScript.
//! Another kind of diagram, or a flowchart it cannot read, is `None`, and
//! its source is shown instead.
//!
//! Bounded where it is read: a flowchart of more than [`NODE_LIMIT`] nodes or [`LINK_LIMIT`]
//! links is not drawn either (its source is shown under a note saying it is too large), and
//! reading and laying one out in layers takes time in proportion to its nodes and links, once
//! while its source stays the same.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use trellis_egui::look::markdown::{
    MARKDOWN_FLOW_ARROW, MARKDOWN_FLOW_BEND, MARKDOWN_FLOW_BOX_PAD, MARKDOWN_FLOW_DASH, MARKDOWN_FLOW_DASH_GAP,
    MARKDOWN_FLOW_DIAMOND_PAD, MARKDOWN_FLOW_EDGE, MARKDOWN_FLOW_LANE, MARKDOWN_FLOW_LAYER_GAP,
    MARKDOWN_FLOW_LINE_WIDTH, MARKDOWN_FLOW_LINE_WIDTH_HIGH, MARKDOWN_FLOW_NODE_GAP,
};
use trellis_egui::look::{LABEL_SIZE, Palette, RADIUS_SMALL, SMALL_SIZE, SPACE_XXS};

/// The most nodes a flowchart drawn here has: one with more is shown as its source.
pub const NODE_LIMIT: usize = 500;
/// The most links a flowchart drawn here has: one with more is shown as its source.
pub const LINK_LIMIT: usize = 1000;

/// Why a Mermaid block is not drawn as a flowchart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Undrawn {
    /// It is another kind of diagram, or a flowchart this cannot read.
    Unsupported,
    /// It is a flowchart of more than [`NODE_LIMIT`] nodes or [`LINK_LIMIT`] links.
    TooLarge,
}

/// A node's outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Box,
    Round,
    Circle,
    Diamond,
}

/// What a node's text and outline are, when its statement gives them.
type Given = Option<(String, Shape)>;
/// A link read: whether it has an arrow, whether it is dotted, its text.
type LinkKind = (bool, bool, Option<String>);

/// A node as the chart names it.
#[derive(Clone, Debug, PartialEq)]
struct Node {
    id: String,
    text: String,
    shape: Shape,
}

/// A link: from, to, its text, and whether it has an arrow.
#[derive(Clone, Debug, PartialEq)]
struct Link {
    from: usize,
    to: usize,
    text: Option<String>,
    arrow: bool,
    dotted: bool,
}

/// A parsed flowchart.
#[derive(Debug, Default, PartialEq)]
struct Chart {
    /// Down (`TD`/`TB`) or across (`LR`); `reversed` for `RL` and `BT`.
    down: bool,
    reversed: bool,
    nodes: Vec<Node>,
    links: Vec<Link>,
    /// Each node's index by its id.
    index: HashMap<String, usize>,
}

impl Chart {
    /// The index of node `id`, made with `text` and `shape` when new, or
    /// given them when it is named again with them.
    fn node(&mut self, id: &str, text: Given) -> usize {
        if let Some(&index) = self.index.get(id) {
            if let Some((text, shape)) = text
                && let Some(node) = self.nodes.get_mut(index)
            {
                node.text = text;
                node.shape = shape;
            }
            return index;
        }
        let (text, shape) = text.unwrap_or_else(|| (id.to_string(), Shape::Box));
        self.nodes.push(Node { id: id.to_string(), text, shape });
        self.index.insert(id.to_string(), self.nodes.len() - 1);
        self.nodes.len() - 1
    }

    /// Whether it has more nodes or links than are drawn.
    fn too_large(&self) -> bool {
        self.nodes.len() > NODE_LIMIT || self.links.len() > LINK_LIMIT
    }
}

/// `source` read as a flowchart, or why it is not drawn: another diagram, or too large. Read
/// no further than past the limits.
fn parse(source: &str) -> Result<Chart, Undrawn> {
    let mut statements = source
        .lines()
        .flat_map(|line| line.split(';'))
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = statements.next().ok_or(Undrawn::Unsupported)?;
    let mut words = header.split_whitespace();
    if !matches!(words.next(), Some("flowchart" | "graph")) {
        return Err(Undrawn::Unsupported);
    }
    let direction = words.next().unwrap_or("TD");
    let mut chart = Chart {
        down: matches!(direction, "TD" | "TB" | "BT"),
        reversed: matches!(direction, "RL" | "BT"),
        ..Chart::default()
    };
    for statement in statements {
        let first = statement.split_whitespace().next().unwrap_or("");
        if matches!(first, "subgraph" | "end" | "classDef" | "class" | "style" | "linkStyle" | "click" | "direction") {
            continue;
        }
        read_statement(&mut chart, statement)?;
    }
    if chart.nodes.is_empty() {
        return Err(Undrawn::Unsupported);
    }
    Ok(chart)
}

/// One statement: a node, or nodes chained by links. Read no further than past the limits,
/// however long the chain.
fn read_statement(chart: &mut Chart, statement: &str) -> Result<(), Undrawn> {
    let (id, text, mut rest) = read_node(statement).ok_or(Undrawn::Unsupported)?;
    let mut previous = chart.node(&id, text);
    loop {
        if chart.too_large() {
            return Err(Undrawn::TooLarge);
        }
        rest = rest.trim_start();
        if rest.is_empty() {
            return Ok(());
        }
        let ((arrow, dotted, label), after) = read_link(rest).ok_or(Undrawn::Unsupported)?;
        let (id, text, after) = read_node(after).ok_or(Undrawn::Unsupported)?;
        let index = chart.node(&id, text);
        chart.links.push(Link { from: previous, to: index, text: label, arrow, dotted });
        previous = index;
        rest = after;
    }
}

/// A node at the start of `text`: its id, its text and shape when given,
/// and what follows.
fn read_node(text: &str) -> Option<(String, Given, &str)> {
    let text = text.trim_start();
    let end = text.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(text.len());
    if end == 0 {
        return None;
    }
    let (id, rest) = text.split_at(end);
    for (open, close, shape) in [
        ("((", "))", Shape::Circle),
        ("([", "])", Shape::Round),
        ("[", "]", Shape::Box),
        ("(", ")", Shape::Round),
        ("{", "}", Shape::Diamond),
    ] {
        if let Some(inside) = rest.strip_prefix(open) {
            let close_at = inside.find(close)?;
            let label = inside[..close_at].trim().trim_matches('"').to_string();
            return Some((id.to_string(), Some((label, shape)), &inside[close_at + close.len()..]));
        }
    }
    Some((id.to_string(), None, rest))
}

/// A link at the start of `text`: (arrow, dotted, its text), and what follows.
fn read_link(text: &str) -> Option<(LinkKind, &str)> {
    let text = text.trim_start();
    // `-- text -->` / `== text ==>` / `-. text .->`: its text runs to the first closing that
    // comes, the longer of two at one place (`.->` over `.-`).
    for (open, closes) in [("--", ["-->", "---"]), ("==", ["==>", "==="]), ("-.", [".->", ".-"])] {
        if let Some(rest) = text.strip_prefix(open)
            && !rest.starts_with(['-', '>', '=', '.'])
            && let Some((at, close)) = closes
                .iter()
                .filter_map(|close| rest.find(close).map(|at| (at, *close)))
                .min_by_key(|(at, close)| (*at, std::cmp::Reverse(close.len())))
        {
            let label = rest[..at].trim().to_string();
            let arrow = close.ends_with('>');
            return Some(((arrow, open == "-.", Some(label)), &rest[at + close.len()..]));
        }
    }
    let operators = ["-.->", "-.-", "==>", "===", "-->", "---"];
    let operator = operators.iter().find(|operator| text.starts_with(**operator))?;
    let mut rest = &text[operator.len()..];
    let mut label = None;
    if let Some(inside) = rest.trim_start().strip_prefix('|') {
        let close = inside.find('|')?;
        label = Some(inside[..close].trim().to_string());
        rest = &inside[close + 1..];
    }
    Some(((operator.ends_with('>'), operator.starts_with("-."), label), rest))
}

/// Each node's layer: the longest chain of links into it, the links that
/// close a cycle (back to a node on the way to them) left out.
fn layers(chart: &Chart) -> Vec<usize> {
    let mut outgoing = vec![Vec::new(); chart.nodes.len()];
    for (index, link) in chart.links.iter().enumerate() {
        outgoing[link.from].push(index);
    }
    let (back, finished) = walk(chart, &outgoing);
    // Every link left runs from a node finished later to one finished earlier: taken in the
    // reverse of that order, a node's layer is final before its links are followed.
    let mut layer = vec![0; chart.nodes.len()];
    for &node in finished.iter().rev() {
        for &link in &outgoing[node] {
            let to = chart.links[link].to;
            if !back[link] {
                layer[to] = layer[to].max(layer[node] + 1);
            }
        }
    }
    layer
}

/// The links that close a cycle, found walking depth first from each node in order (each
/// node's `outgoing` links), and the order the walk finished the nodes in.
fn walk(chart: &Chart, outgoing: &[Vec<usize>]) -> (Vec<bool>, Vec<usize>) {
    let count = chart.nodes.len();
    let mut back = vec![false; chart.links.len()];
    let mut state = vec![0u8; count]; // 0 not seen, 1 on the way, 2 done
    let mut finished = Vec::with_capacity(count);
    for start in 0..count {
        if state[start] != 0 {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        state[start] = 1;
        while let Some((node, next)) = stack.pop() {
            let Some(&link) = outgoing[node].get(next) else {
                state[node] = 2;
                finished.push(node);
                continue;
            };
            stack.push((node, next + 1));
            let to = chart.links[link].to;
            match state[to] {
                0 => {
                    state[to] = 1;
                    stack.push((to, 0));
                }
                1 => back[link] = true,
                _ => {}
            }
        }
    }
    (back, finished)
}

/// The layers laid out: each one's nodes in the order they were named,
/// its thickness along the chart and breadth across it, and the room the
/// whole takes.
struct Arrangement {
    members: Vec<Vec<usize>>,
    thickness: Vec<f32>,
    breadth: Vec<f32>,
    /// The broadest layer's breadth.
    widest: f32,
    /// The layers' extent along the chart, gaps included.
    along: f32,
    /// Room beside the layers for the links that bend around nodes.
    margin: f32,
}

/// A flowchart read and laid in layers: what drawing it needs of its source.
struct Flowchart {
    chart: Chart,
    /// Each node's layer ([`layers`]).
    layer: Vec<usize>,
    /// Each link's lane ([`lanes`]).
    lanes: Vec<f32>,
}

/// Reads a flowchart's source for [`read`].
#[derive(Default)]
struct Reading;

impl egui::cache::ComputerMut<&str, Result<Arc<Flowchart>, Undrawn>> for Reading {
    fn compute(&mut self, source: &str) -> Result<Arc<Flowchart>, Undrawn> {
        let chart = parse(source)?;
        Ok(Arc::new(Flowchart { layer: layers(&chart), lanes: lanes(&chart), chart }))
    }
}

/// The flowchart `source` is, or why it is not drawn: read the first frame it is drawn and kept
/// in `ctx`'s memory while it is drawn every frame.
fn read(ctx: &egui::Context, source: &str) -> Result<Arc<Flowchart>, Undrawn> {
    ctx.memory_mut(|memory| {
        memory.caches.cache::<egui::cache::FrameCache<Result<Arc<Flowchart>, Undrawn>, Reading>>().get(source).clone()
    })
}

/// Mermaid `source` drawn as a widget, or `None` when it is not a
/// flowchart this reads or has more than [`NODE_LIMIT`] nodes or [`LINK_LIMIT`] links.
pub fn show(ui: &mut Ui, source: &str) -> Option<egui::Response> {
    draw(ui, source).ok()
}

/// Mermaid `source` drawn as a widget, or why it is not drawn.
pub(crate) fn draw(ui: &mut Ui, source: &str) -> Result<egui::Response, Undrawn> {
    let flowchart = read(ui.ctx(), source)?;
    let Flowchart { chart, layer, lanes } = flowchart.as_ref();
    let palette = &Palette::of(ui);
    let font = FontId::proportional(SMALL_SIZE);
    let galleys: Vec<_> = chart
        .nodes
        .iter()
        .map(|node| ui.fonts_mut(|fonts| fonts.layout_no_wrap(node.text.clone(), font.clone(), palette.text)))
        .collect();
    let sizes: Vec<Vec2> =
        chart.nodes.iter().zip(&galleys).map(|(node, galley)| node_size(node.shape, galley.size())).collect();
    let arrangement = arrange(chart, layer, &sizes, lanes);
    let (rect, response) = ui.allocate_exact_size(extent(chart, &arrangement), Sense::hover());
    let centres = centres(chart, &arrangement, &sizes, rect);
    let painter = ui.painter_at(rect);
    for (link, &lane) in chart.links.iter().zip(lanes) {
        link_ui(ui, &painter, link, &route(chart, link, lane, layer, &centres, &sizes), palette);
    }
    let fill = palette.accent_soft;
    let border = palette.line(palette.accent_ink);
    for (index, node) in chart.nodes.iter().enumerate() {
        node_ui(&painter, node.shape, Rect::from_center_size(centres[index], sizes[index]), fill, border);
        let galley = galleys[index].clone();
        painter.galley(centres[index] - galley.size() / 2.0, galley, palette.text);
    }
    Ok(response)
}

/// The room a node of `shape` takes, its text `text` large: the text and the shape's padding,
/// a circle's as wide as it is tall (as [`node_ui`] paints it).
fn node_size(shape: Shape, text: Vec2) -> Vec2 {
    match shape {
        Shape::Diamond => text + MARKDOWN_FLOW_DIAMOND_PAD,
        Shape::Circle => Vec2::splat((text + MARKDOWN_FLOW_BOX_PAD).max_elem()),
        Shape::Box | Shape::Round => text + MARKDOWN_FLOW_BOX_PAD,
    }
}

/// How large the chart laid out as `arrangement` is drawn: its layers, the room beside them and
/// an edge before the first layer and after the last.
fn extent(chart: &Chart, arrangement: &Arrangement) -> Vec2 {
    let across = arrangement.widest + 2.0 * arrangement.margin;
    let along = arrangement.along + 2.0 * MARKDOWN_FLOW_EDGE;
    if chart.down { egui::vec2(across, along) } else { egui::vec2(along, across) }
}

/// Each link's lane: how far across its way its middle runs from the straight line between its
/// nodes, so links joining the same two nodes (both ways, or twice) run apart, spread evenly
/// about that line. Measured the same way whichever way a link points, so one each way go to
/// opposite sides; a link alone between its nodes runs straight.
fn lanes(chart: &Chart) -> Vec<f32> {
    let pair = |link: &Link| (link.from.min(link.to), link.from.max(link.to));
    let mut joining: HashMap<(usize, usize), usize> = HashMap::new();
    for link in &chart.links {
        *joining.entry(pair(link)).or_default() += 1;
    }
    let mut placed: HashMap<(usize, usize), usize> = HashMap::new();
    chart
        .links
        .iter()
        .map(|link| {
            let place = placed.entry(pair(link)).or_default();
            let at = *place;
            *place += 1;
            let count = joining.get(&pair(link)).copied().unwrap_or(1);
            if link.from == link.to { 0.0 } else { (at as f32 - (count - 1) as f32 / 2.0) * MARKDOWN_FLOW_LANE }
        })
        .collect()
}

/// The layers of `chart` (each node's `layer`, its `sizes`) laid out, room kept beside them for
/// the links' bends and `lanes`.
fn arrange(chart: &Chart, layer: &[usize], sizes: &[Vec2], lanes: &[f32]) -> Arrangement {
    let count = layer.iter().max().map_or(0, |deepest| deepest + 1);
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (index, &at) in layer.iter().enumerate() {
        members[at].push(index);
    }
    let (gap_layers, gap_nodes) = (MARKDOWN_FLOW_LAYER_GAP, MARKDOWN_FLOW_NODE_GAP);
    let thickness: Vec<f32> = members
        .iter()
        .map(|nodes| nodes.iter().map(|&n| if chart.down { sizes[n].y } else { sizes[n].x }).fold(0.0, f32::max))
        .collect();
    let breadth: Vec<f32> = members
        .iter()
        .map(|nodes| {
            nodes.iter().map(|&n| if chart.down { sizes[n].x } else { sizes[n].y }).sum::<f32>()
                + gap_nodes * nodes.len().saturating_sub(1) as f32
        })
        .collect();
    let widest = breadth.iter().copied().fold(0.0, f32::max);
    let along: f32 = thickness.iter().sum::<f32>() + gap_layers * count.saturating_sub(1) as f32;
    let longest = chart.links.iter().map(|link| layer[link.to].abs_diff(layer[link.from])).max().unwrap_or(0);
    let widest_lane = lanes.iter().fold(0.0_f32, |widest, lane| widest.max(lane.abs()));
    let margin = 2.0 * MARKDOWN_FLOW_BEND * longest.saturating_sub(1) as f32 + widest_lane + MARKDOWN_FLOW_EDGE;
    Arrangement { members, thickness, breadth, widest, along, margin }
}

/// Each node's centre, the chart drawn in `rect`: the layers an edge in from either end.
fn centres(chart: &Chart, arrangement: &Arrangement, sizes: &[Vec2], rect: Rect) -> Vec<Pos2> {
    let (gap_layers, gap_nodes) = (MARKDOWN_FLOW_LAYER_GAP, MARKDOWN_FLOW_NODE_GAP);
    let Arrangement { members, thickness, breadth, widest, along, margin } = arrangement;
    let mut centres = vec![Pos2::ZERO; chart.nodes.len()];
    // Along the layers from the first edge; the edge itself is added once, below.
    let mut offset = 0.0;
    for (at, nodes) in members.iter().enumerate() {
        let layer_at = if chart.reversed { along - offset - thickness[at] } else { offset } + thickness[at] / 2.0;
        let mut across = margin + (widest - breadth[at]) / 2.0;
        for &n in nodes {
            let extent = if chart.down { sizes[n].x } else { sizes[n].y };
            let centre_across = across + extent / 2.0;
            centres[n] = if chart.down {
                rect.min + egui::vec2(centre_across, layer_at + MARKDOWN_FLOW_EDGE)
            } else {
                rect.min + egui::vec2(layer_at + MARKDOWN_FLOW_EDGE, centre_across)
            };
            across += extent + gap_nodes;
        }
        offset += thickness[at] + gap_layers;
    }
    centres
}

/// The points a link's line passes through, from the edge of its first node to the edge of the
/// one it points to: straight, or curved out to the side by its bend around the layers it
/// passes over and by its `lane` ([`lanes`]).
fn route(chart: &Chart, link: &Link, lane: f32, layer: &[usize], centres: &[Pos2], sizes: &[Vec2]) -> Vec<Pos2> {
    let (from, to) = (centres[link.from], centres[link.to]);
    let leave = |node: usize, towards: Pos2| edge_point(centres[node], towards, sizes[node], chart.nodes[node].shape);
    let span = layer[link.to].abs_diff(layer[link.from]);
    let bend = if span > 1 { MARKDOWN_FLOW_BEND * (span - 1) as f32 } else { 0.0 };
    // Lanes are measured from the lower-numbered node, so they mean the same side both ways.
    let (low, high) = if link.from <= link.to { (from, to) } else { (to, from) };
    let side = (to - from).normalized().rot90() * bend + (high - low).normalized().rot90() * lane;
    if side == Vec2::ZERO {
        return vec![leave(link.from, to), leave(link.to, from)];
    }
    // A curve leaves and enters its nodes heading for its control point, so lanes start apart.
    let control = from.lerp(to, 0.5) + side * 2.0;
    let (start, end) = (leave(link.from, control), leave(link.to, control));
    (0..=16)
        .map(|step| {
            let t = step as f32 / 16.0;
            let a = start.lerp(control, t);
            a.lerp(control.lerp(end, t), t)
        })
        .collect()
}

/// The middle of a link's `points`: where its text goes.
fn middle(points: &[Pos2]) -> Pos2 {
    match points {
        [start, end] => start.lerp(*end, 0.5),
        _ => points[points.len() / 2],
    }
}

/// One link painted along its `points` ([`route`]): its line, its arrowhead and its text.
fn link_ui(ui: &Ui, painter: &egui::Painter, link: &Link, points: &[Pos2], palette: &Palette) {
    let line =
        Stroke::new(palette.by_contrast(MARKDOWN_FLOW_LINE_WIDTH, MARKDOWN_FLOW_LINE_WIDTH_HIGH), palette.text_muted);
    if link.dotted {
        painter.add(egui::Shape::dashed_line(points, line, MARKDOWN_FLOW_DASH, MARKDOWN_FLOW_DASH_GAP));
    } else {
        painter.add(egui::Shape::line(points.to_vec(), line));
    }
    if link.arrow
        && let [.., before_end, end] = points
    {
        let direction = (*end - *before_end).normalized();
        let side = egui::vec2(-direction.y, direction.x);
        let (length, half) = (MARKDOWN_FLOW_ARROW.x, MARKDOWN_FLOW_ARROW.y);
        let tip = [*end, *end - direction * length + side * half, *end - direction * length - side * half];
        painter.add(egui::Shape::convex_polygon(tip.to_vec(), palette.text_muted, Stroke::NONE));
    }
    if let Some(text) = link.text.as_deref().filter(|text| !text.is_empty()) {
        let galley = ui.fonts_mut(|fonts| {
            fonts.layout_no_wrap(text.to_string(), FontId::proportional(LABEL_SIZE), palette.text_muted)
        });
        let at = middle(points) - galley.size() / 2.0;
        painter.rect_filled(Rect::from_min_size(at, galley.size()).expand(SPACE_XXS), RADIUS_SMALL, palette.page);
        painter.galley(at, galley, palette.text_muted);
    }
}

/// A node's outline of `shape` painted in `rect`.
fn node_ui(painter: &egui::Painter, shape: Shape, rect: Rect, fill: egui::Color32, border: Stroke) {
    match shape {
        Shape::Box => {
            painter.rect(rect, RADIUS_SMALL, fill, border, egui::StrokeKind::Inside);
        }
        Shape::Round => {
            painter.rect(rect, rect.height() / 2.0, fill, border, egui::StrokeKind::Inside);
        }
        Shape::Circle => {
            painter.circle(rect.center(), rect.size().min_elem() / 2.0, fill, border);
        }
        Shape::Diamond => {
            let c = rect.center();
            let points = vec![
                egui::pos2(c.x, rect.top()),
                egui::pos2(rect.right(), c.y),
                egui::pos2(c.x, rect.bottom()),
                egui::pos2(rect.left(), c.y),
            ];
            painter.add(egui::Shape::convex_polygon(points, fill, border));
        }
    }
}

/// Where the line from `centre` towards `other` leaves the outline of a node of `size` and
/// `shape`, as [`node_ui`] paints it.
fn edge_point(centre: Pos2, other: Pos2, size: Vec2, shape: Shape) -> Pos2 {
    let towards = other - centre;
    if towards.length() < 0.001 {
        return centre;
    }
    let half = size / 2.0;
    let (x, y) = (towards.x.abs().max(0.001), towards.y.abs().max(0.001));
    let scale = match shape {
        Shape::Box | Shape::Round => (half.x / x).min(half.y / y),
        Shape::Circle => half.max_elem() / towards.length(),
        // The diamond's sides: |x| / half.x + |y| / half.y = 1.
        Shape::Diamond => 1.0 / (x / half.x + y / half.y),
    };
    centre + towards * scale.min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_links_and_their_texts_are_read() {
        let chart = parse("flowchart LR\n  A[开始] --> B(模型) -->|训练| C{好吗?}\n  C -.-> A\n  C -- 是 --> D((完))")
            .expect("the flowchart is valid mermaid");
        let texts: Vec<&str> = chart.nodes.iter().map(|node| node.text.as_str()).collect();
        assert_eq!(texts, ["开始", "模型", "好吗?", "完"]);
        assert_eq!(chart.nodes[2].shape, Shape::Diamond);
        let links: Vec<(usize, usize, Option<&str>, bool)> =
            chart.links.iter().map(|link| (link.from, link.to, link.text.as_deref(), link.dotted)).collect();
        assert_eq!(
            links,
            [(0, 1, None, false), (1, 2, Some("训练"), false), (2, 0, None, true), (2, 3, Some("是"), false)]
        );
        assert!(!chart.down);
        // The cycle back to A does not push the layers on forever.
        assert_eq!(layers(&chart), [0, 1, 2, 3]);
    }

    /// The nearest two points of polylines `a` and `b` come, sampled along their segments.
    fn nearest(a: &[Pos2], b: &[Pos2]) -> f32 {
        let samples = |line: &[Pos2]| -> Vec<Pos2> {
            line.windows(2).flat_map(|pair| (0..=8).map(move |step| pair[0].lerp(pair[1], step as f32 / 8.0))).collect()
        };
        let (a, b) = (samples(a), samples(b));
        a.iter().flat_map(|p| b.iter().map(move |q| p.distance(*q))).fold(f32::INFINITY, f32::min)
    }

    #[test]
    fn links_both_ways_between_two_nodes_run_apart_each_with_its_arrow_and_text() {
        for source in
            ["graph LR\n A[Label] --> B{Reviewed?}\n B -->|no| A", "graph TD\n A --> B\n B -- no --> A\n A --> B"]
        {
            let chart = parse(source).expect("the flowchart is valid mermaid");
            let layer = layers(&chart);
            let sizes = vec![egui::vec2(80.0, 36.0); chart.nodes.len()];
            let arrangement = arrange(&chart, &layer, &sizes, &lanes(&chart));
            let centres =
                centres(&chart, &arrangement, &sizes, Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0)));
            let routes: Vec<Vec<Pos2>> = chart
                .links
                .iter()
                .zip(lanes(&chart))
                .map(|(link, lane)| route(&chart, link, lane, &layer, &centres, &sizes))
                .collect();
            for (index, link) in chart.links.iter().enumerate() {
                let way = &routes[index];
                let (start, end) = (way[0], way[way.len() - 1]);
                // It leaves its own node and ends on the one it points to, heading into it.
                let into = (end - way[way.len() - 2]).normalized();
                assert!(Rect::from_center_size(centres[link.to], sizes[link.to]).expand(0.5).contains(end), "{source}");
                assert!(Rect::from_center_size(centres[link.from], sizes[link.from]).expand(0.5).contains(start));
                assert!(into.dot(centres[link.to] - end) > 0.0, "{source}: link {index} heads into its node");
                for (other, way_other) in routes.iter().enumerate().skip(index + 1) {
                    let apart = nearest(way, way_other);
                    assert!(
                        apart > 2.0 * MARKDOWN_FLOW_LINE_WIDTH_HIGH,
                        "{source}: links {index} and {other} {apart} apart"
                    );
                    let (tip, tip_other) = (end, way_other[way_other.len() - 1]);
                    assert!(tip.distance(tip_other) > MARKDOWN_FLOW_ARROW.x, "{source}: the arrowheads are told apart");
                }
            }
            // The text goes with its own link: nearer the middle of it than of any other.
            let texted = chart.links.iter().position(|link| link.text.is_some()).expect("a link with text");
            let at = middle(&routes[texted]);
            for (index, way) in routes.iter().enumerate().filter(|(index, _)| *index != texted) {
                assert!(at.distance(middle(&routes[texted])) < at.distance(middle(way)), "{source}: {index}");
            }
        }
    }

    /// Each node's layer is the longest chain of links into it, whatever order they are named in.
    #[test]
    fn layers_are_the_longest_chain_into_each_node() {
        let chart = parse("graph TD\n C --> D\n A --> B\n B --> C\n A --> C").expect("a flowchart");
        assert_eq!(layers(&chart), [2, 3, 0, 1]);
    }

    /// A flowchart of as many nodes and links as are drawn is read; one more of either is too
    /// large.
    #[test]
    fn a_flowchart_past_the_limits_is_too_large() {
        let chain = |nodes: usize| -> String {
            "graph TD\n".to_string()
                + &(1..nodes).map(|node| format!("N{} --> N{node}\n", node - 1)).collect::<String>()
        };
        assert!(parse(&chain(NODE_LIMIT)).is_ok_and(|chart| chart.nodes.len() == NODE_LIMIT));
        assert_eq!(parse(&chain(NODE_LIMIT + 1)), Err(Undrawn::TooLarge));
        assert!(parse(&("graph TD\n".to_string() + &"A --> B\n".repeat(LINK_LIMIT))).is_ok());
        assert_eq!(parse(&("graph TD\n".to_string() + &"A --> B\n".repeat(LINK_LIMIT + 1))), Err(Undrawn::TooLarge));
    }

    /// One statement chaining more nodes or links than are drawn is read no further than one
    /// past the limit.
    #[test]
    fn a_chain_past_the_limits_stops_at_them() {
        let nodes: String = (0..50_000).map(|node| format!("N{node} --> ")).collect::<String>() + "N50000";
        let mut chart = Chart::default();
        let _ = read_statement(&mut chart, &nodes);
        assert_eq!(chart.nodes.len(), NODE_LIMIT + 1);
        let links = "A --> B --> ".repeat(LINK_LIMIT) + "A";
        let mut chart = Chart::default();
        let _ = read_statement(&mut chart, &links);
        assert_eq!(chart.links.len(), LINK_LIMIT + 1);
        for chain in [nodes, links] {
            assert_eq!(parse(&format!("flowchart TD\n{chain}")), Err(Undrawn::TooLarge));
        }
    }

    /// Chained links of every kind, with text or not, each join the next node: none is taken for
    /// the text of another.
    #[test]
    fn mixed_chained_links_keep_every_node() {
        for (source, texts) in [
            ("graph TD\n A --> B -- x --- C --> D", [None, Some("x"), None]),
            ("graph TD\n A -- x --- B --> C -- y --> D", [Some("x"), None, Some("y")]),
            ("graph TD\n A -. x .- B -.-> C -. y .-> D", [Some("x"), None, Some("y")]),
            ("graph TD\n A == x === B ==> C == y ==> D", [Some("x"), None, Some("y")]),
        ] {
            let chart = parse(source).expect("a flowchart");
            let ids: Vec<&str> = chart.nodes.iter().map(|node| node.id.as_str()).collect();
            assert_eq!(ids, ["A", "B", "C", "D"], "{source}");
            let read: Vec<Option<&str>> = chart.links.iter().map(|link| link.text.as_deref()).collect();
            assert_eq!(read, texts, "{source}");
        }
        let chart = parse("graph TD\n A -. x .- B -. y .-> C").expect("a flowchart");
        let arrows: Vec<bool> = chart.links.iter().map(|link| link.arrow).collect();
        assert_eq!(arrows, [false, true]);
    }

    /// In every direction the chart has as much room before its first layer as after its last;
    /// a circle, as wide as its text, is within the chart and clear of the next layer.
    #[test]
    fn every_direction_has_even_edges_and_circles_fit_their_layer() {
        for direction in ["TD", "BT", "LR", "RL"] {
            let chart =
                parse(&format!("graph {direction}\n A((a circle with a long text)) --> B --> C")).expect("a flowchart");
            let text = [egui::vec2(120.0, 16.0), egui::vec2(20.0, 16.0), egui::vec2(20.0, 16.0)];
            let sizes: Vec<Vec2> =
                chart.nodes.iter().zip(text).map(|(node, text)| node_size(node.shape, text)).collect();
            let arrangement = arrange(&chart, &layers(&chart), &sizes, &lanes(&chart));
            let rect = Rect::from_min_size(egui::pos2(10.0, 20.0), extent(&chart, &arrangement));
            let centres = centres(&chart, &arrangement, &sizes, rect);
            let boxes: Vec<Rect> = centres.iter().zip(&sizes).map(|(c, s)| Rect::from_center_size(*c, *s)).collect();
            let along = |r: Rect| if chart.down { r.y_range() } else { r.x_range() };
            let whole = along(rect);
            let before = boxes.iter().map(|r| along(*r).min).fold(f32::INFINITY, f32::min) - whole.min;
            let after = whole.max - boxes.iter().map(|r| along(*r).max).fold(f32::NEG_INFINITY, f32::max);
            assert!((before - after).abs() < 0.01 && (before - MARKDOWN_FLOW_EDGE).abs() < 0.01, "{direction}");
            let circle = Rect::from_center_size(centres[0], Vec2::splat(sizes[0].max_elem()));
            assert!(rect.contains_rect(circle), "{direction}: {circle:?} in {rect:?}");
            assert!(!circle.intersects(boxes[1]), "{direction}: {circle:?} and {:?}", boxes[1]);
        }
    }

    #[test]
    fn other_diagrams_and_nonsense_are_not_drawn() {
        assert_eq!(parse("sequenceDiagram\nA->>B: hi"), Err(Undrawn::Unsupported));
        assert_eq!(parse(""), Err(Undrawn::Unsupported));
        assert_eq!(parse("graph TD\n  A --> "), Err(Undrawn::Unsupported));
        assert!(parse("graph TD; a;b").is_ok_and(|chart| chart.down && chart.nodes.len() == 2));
    }
}

#[cfg(test)]
mod drawn {
    use std::sync::Arc;

    use trellis_egui::look::Theme;
    use trellis_egui::testing;

    /// A flowchart is read the first frame it is drawn and not again while its source stays the
    /// same.
    #[test]
    fn a_flowchart_is_read_once_while_its_source_stays_the_same() {
        let ctx = testing::themed(false);
        let mut read_in = Vec::new();
        for _ in 0..3 {
            testing::frame_ctx(&ctx, Vec::new(), |ui| {
                assert!(super::show(ui, "graph TD\n A --> B").is_some());
                read_in.push(super::read(ui.ctx(), "graph TD\n A --> B").expect("a flowchart"));
            });
        }
        assert!(Arc::ptr_eq(&read_in[0], &read_in[1]) && Arc::ptr_eq(&read_in[1], &read_in[2]));
    }

    #[test]
    fn a_flowchart_is_drawn_in_every_theme_and_another_diagram_is_not() {
        for theme in Theme::ALL {
            let ctx = testing::in_theme(theme);
            let mut drawn = Vec::new();
            testing::frame_ctx(&ctx, Vec::new(), |ui| {
                drawn.push(super::show(ui, "graph TD\n A[a] --> B((b)) --> C{c}\n A -.-> C\n C -- no --> A"));
                drawn.push(super::show(ui, "flowchart RL\n x(x) ==> y([y])"));
                drawn.push(super::show(ui, "pie\n \"a\": 1"));
            });
            let down = drawn[0].as_ref().map(|response| response.rect.size());
            assert!(down.is_some_and(|size| size.y > size.x), "{down:?}");
            assert!(drawn[1].is_some());
            assert!(drawn[2].is_none());
        }
    }
}
