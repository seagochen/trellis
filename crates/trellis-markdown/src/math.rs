//! LaTeX math, the part notes need: letters and numbers, Greek
//! letters and the common operators and relations, superscripts and
//! subscripts, `\frac`, `\sqrt`, `\text` / `\mathrm`, accents (`\hat`,
//! `\bar`, `\vec`, `\tilde`, `\dot`) and spacing. Laid out with egui's
//! own fonts and painted: no TeX engine. A command it does not know is
//! shown as written, so nothing is lost.
//!
//! Bounded where it is read: a formula longer than [`SOURCE_LIMIT`] bytes, or whose groups and
//! arguments nest deeper than [`NESTING_LIMIT`], is shown as its source, as written; and it is
//! set no smaller than [`MARKDOWN_MATH_MIN_SIZE`] and no larger than [`MARKDOWN_MATH_MAX_SIZE`],
//! whatever size it is asked for and however deep its scripts shrink.

use std::sync::Arc;

use egui::{Color32, FontId, Galley, Pos2, Sense, Stroke, Ui, Vec2};
use trellis_egui::look::markdown::{MARKDOWN_MATH_MAX_SIZE, MARKDOWN_MATH_MIN_SIZE};

use crate::NESTING_LIMIT;

/// The longest formula set, in bytes of its source: a longer one is shown as its source.
pub const SOURCE_LIMIT: usize = 4096;

/// A parsed piece of math.
#[derive(Clone, Debug, PartialEq)]
enum Node {
    /// Text set as it is (a run of letters, a symbol, an operator).
    Text(String),
    /// Text in upright letters (`\text`, `\mathrm`, an operator name).
    Upright(String),
    Row(Vec<Node>),
    /// A base with an optional superscript and subscript.
    Scripts(Box<Node>, Option<Box<Node>>, Option<Box<Node>>),
    Frac(Box<Node>, Box<Node>),
    Sqrt(Box<Node>),
    /// A base with an accent over it.
    Accent(Box<Node>, Accent),
    /// Horizontal space, in ems.
    Space(f32),
}

/// The symbols a command stands for.
#[rustfmt::skip] // One command and its symbol a pair: the table reads as one.
const SYMBOLS: &[(&str, &str)] = &[
    ("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ε"), ("varepsilon", "ε"),
    ("zeta", "ζ"), ("eta", "η"), ("theta", "θ"), ("vartheta", "ϑ"), ("iota", "ι"), ("kappa", "κ"),
    ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"), ("pi", "π"), ("rho", "ρ"), ("sigma", "σ"),
    ("tau", "τ"), ("upsilon", "υ"), ("phi", "φ"), ("varphi", "φ"), ("chi", "χ"), ("psi", "ψ"), ("omega", "ω"),
    ("Gamma", "Γ"), ("Delta", "Δ"), ("Theta", "Θ"), ("Lambda", "Λ"), ("Xi", "Ξ"), ("Pi", "Π"), ("Sigma", "Σ"),
    ("Phi", "Φ"), ("Psi", "Ψ"), ("Omega", "Ω"),
    ("sum", "∑"), ("prod", "∏"), ("int", "∫"), ("oint", "∮"), ("partial", "∂"), ("nabla", "∇"), ("infty", "∞"),
    ("cdot", "·"), ("times", "×"), ("div", "÷"), ("pm", "±"), ("mp", "∓"), ("ast", "∗"), ("circ", "∘"),
    ("leq", "≤"), ("le", "≤"), ("geq", "≥"), ("ge", "≥"), ("neq", "≠"), ("ne", "≠"), ("approx", "≈"),
    ("sim", "∼"), ("equiv", "≡"), ("propto", "∝"), ("ll", "≪"), ("gg", "≫"),
    ("in", "∈"), ("notin", "∉"), ("subset", "⊂"), ("subseteq", "⊆"), ("cup", "∪"), ("cap", "∩"),
    ("forall", "∀"), ("exists", "∃"), ("neg", "¬"), ("land", "∧"), ("lor", "∨"), ("emptyset", "∅"),
    ("to", "→"), ("rightarrow", "→"), ("leftarrow", "←"), ("Rightarrow", "⇒"), ("Leftarrow", "⇐"),
    ("leftrightarrow", "↔"), ("iff", "⇔"), ("mapsto", "↦"),
    ("cdots", "⋯"), ("ldots", "…"), ("dots", "…"), ("vdots", "⋮"),
    ("langle", "⟨"), ("rangle", "⟩"), ("lfloor", "⌊"), ("rfloor", "⌋"), ("lceil", "⌈"), ("rceil", "⌉"),
    ("{", "{"), ("}", "}"), ("%", "%"), ("$", "$"), ("_", "_"), ("&", "&"), ("#", "#"), ("|", "‖"),
];

/// Operator names set upright.
const NAMES: &[&str] =
    &["log", "ln", "exp", "sin", "cos", "tan", "max", "min", "arg", "lim", "sup", "inf", "det", "dim", "softmax"];

/// An accent put over its argument, drawn its own way ([`accent_marks`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Accent {
    /// `\hat`: a caret.
    Hat,
    /// `\bar`: a bar.
    Bar,
    /// `\vec`: an arrow pointing right.
    Vec,
    /// `\tilde`: a wave.
    Tilde,
    /// `\dot`: a dot.
    Dot,
}

/// The accent each command puts over its argument.
const ACCENTS: &[(&str, Accent)] =
    &[("hat", Accent::Hat), ("bar", Accent::Bar), ("vec", Accent::Vec), ("tilde", Accent::Tilde), ("dot", Accent::Dot)];

/// Read math source into nodes; what it cannot read stays as text.
struct Parser<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    /// The groups and arguments open around the one being read.
    depth: usize,
    /// Whether they nested deeper than [`NESTING_LIMIT`]: the source is then shown as written.
    too_deep: bool,
}

impl Parser<'_> {
    /// A row up to the end or a closing brace (consumed by the caller).
    fn row(&mut self) -> Node {
        let mut items: Vec<Node> = Vec::new();
        while let Some(&c) = self.chars.peek() {
            if c == '}' {
                break;
            }
            match c {
                '^' | '_' => {
                    self.chars.next();
                    let script = self.argument();
                    let base = items.pop().unwrap_or(Node::Text(String::new()));
                    let (base, mut sup, mut sub) = match base {
                        Node::Scripts(base, sup, sub) => (base, sup, sub),
                        other => (Box::new(other), None, None),
                    };
                    if c == '^' {
                        sup = Some(Box::new(script));
                    } else {
                        sub = Some(Box::new(script));
                    }
                    items.push(Node::Scripts(base, sup, sub));
                }
                _ => {
                    if let Some(atom) = self.atom() {
                        items.push(atom);
                    }
                }
            }
        }
        Node::Row(items)
    }

    /// One atom: a group, a command, or a character.
    fn atom(&mut self) -> Option<Node> {
        let c = self.chars.next()?;
        Some(match c {
            '{' => self.group(),
            '\\' => self.command(),
            c if c.is_whitespace() => return None,
            '\'' => Node::Text("′".into()),
            c => Node::Text(c.to_string()),
        })
    }

    /// A group's row, after its opening brace, and its closing brace.
    fn group(&mut self) -> Node {
        self.nested(|parser| {
            let row = parser.row();
            parser.chars.next();
            row
        })
    }

    /// A script's or a command's argument: a group or one atom.
    fn argument(&mut self) -> Node {
        while self.chars.peek().is_some_and(|c| c.is_whitespace()) {
            self.chars.next();
        }
        if self.chars.next_if_eq(&'{').is_some() {
            return self.group();
        }
        self.nested(|parser| parser.atom().unwrap_or(Node::Text(String::new())))
    }

    /// What `read` reads one level deeper; past [`NESTING_LIMIT`] nothing, the rest of the
    /// source passed over and the formula marked [`Parser::too_deep`].
    fn nested(&mut self, read: impl FnOnce(&mut Self) -> Node) -> Node {
        if self.depth >= NESTING_LIMIT {
            self.too_deep = true;
            self.chars.by_ref().for_each(drop);
            return Node::Row(Vec::new());
        }
        self.depth += 1;
        let node = read(self);
        self.depth -= 1;
        node
    }

    /// The text of a `{…}` argument, read as it is (`\text{…}`).
    fn text_argument(&mut self) -> String {
        while self.chars.peek().is_some_and(|c| c.is_whitespace()) {
            self.chars.next();
        }
        if self.chars.peek() != Some(&'{') {
            return self.chars.next().map(String::from).unwrap_or_default();
        }
        self.chars.next();
        let mut depth = 0;
        let mut text = String::new();
        for c in self.chars.by_ref() {
            match c {
                '{' => depth += 1,
                '}' if depth == 0 => break,
                '}' => depth -= 1,
                _ => {}
            }
            text.push(c);
        }
        text
    }

    /// After a backslash.
    fn command(&mut self) -> Node {
        let mut name = String::new();
        while let Some(&c) = self.chars.peek() {
            if c.is_ascii_alphabetic() {
                name.push(c);
                self.chars.next();
            } else {
                break;
            }
        }
        if name.is_empty() {
            // `\,`, `\;`, `\ `, `\!`, `\{`, …
            let Some(c) = self.chars.next() else { return Node::Text("\\".into()) };
            return escaped(c);
        }
        match name.as_str() {
            "frac" | "dfrac" | "tfrac" => {
                let top = self.argument();
                let bottom = self.argument();
                Node::Frac(Box::new(top), Box::new(bottom))
            }
            "sqrt" => Node::Sqrt(Box::new(self.argument())),
            "text" | "mathrm" | "operatorname" | "textrm" => Node::Upright(self.text_argument()),
            "mathbf" | "mathit" | "boldsymbol" | "mathcal" | "mathbb" => self.argument(),
            "left" | "right" | "big" | "Big" | "bigg" | "Bigg" | "displaystyle" => Node::Row(Vec::new()),
            "quad" => Node::Space(1.0),
            "qquad" => Node::Space(2.0),
            _ => self.named(name),
        }
    }

    /// A command without a layout of its own, `name` after its backslash:
    /// a symbol, an operator name, an accent over its argument, else itself.
    fn named(&mut self, name: String) -> Node {
        if let Some((_, symbol)) = SYMBOLS.iter().find(|(command, _)| *command == name) {
            Node::Text((*symbol).into())
        } else if NAMES.contains(&name.as_str()) {
            Node::Upright(name)
        } else if let Some((_, accent)) = ACCENTS.iter().find(|(command, _)| *command == name) {
            Node::Accent(Box::new(self.argument()), *accent)
        } else {
            Node::Upright(format!("\\{name}"))
        }
    }
}

/// A backslash and the one character `c` after it that is not a letter:
/// a space (`\,`, `\;`, `\ `, `\!`) or the character itself (`\{`).
fn escaped(c: char) -> Node {
    match c {
        ',' => Node::Space(0.17),
        ':' | '>' => Node::Space(0.22),
        ';' => Node::Space(0.28),
        ' ' => Node::Space(0.33),
        '!' => Node::Space(0.0),
        other => SYMBOLS
            .iter()
            .find(|(command, _)| command.chars().eq(std::iter::once(other)))
            .map_or_else(|| Node::Text(other.to_string()), |(_, symbol)| Node::Text((*symbol).into())),
    }
}

/// `source` parsed; longer than [`SOURCE_LIMIT`] or nested deeper than [`NESTING_LIMIT`], the
/// source as written.
fn parse(source: &str) -> Node {
    let as_written = || Node::Upright(source.to_string());
    if source.len() > SOURCE_LIMIT {
        return as_written();
    }
    let mut parser = Parser { chars: source.chars().peekable(), depth: 0, too_deep: false };
    let mut items = Vec::new();
    loop {
        items.push(parser.row());
        // A closing brace with nothing open: kept as text, then go on.
        match parser.chars.next() {
            Some(c) => items.push(Node::Text(c.to_string())),
            None => break,
        }
    }
    if parser.too_deep {
        return as_written();
    }
    if items.len() == 1 { items.pop().unwrap_or(Node::Row(Vec::new())) } else { Node::Row(items) }
}

/// Something to paint, placed relative to its box's left end on the baseline.
enum Mark {
    Text(Vec2, Arc<Galley>),
    Line(Vec2, Vec2),
    /// A filled dot: its centre and radius.
    Dot(Vec2, f32),
}

/// A laid-out piece: how wide, how far above and below the baseline.
struct Laid {
    width: f32,
    up: f32,
    down: f32,
    marks: Vec<Mark>,
}

impl Laid {
    /// Nothing, of no size.
    fn empty() -> Self {
        Laid { width: 0.0, up: 0.0, down: 0.0, marks: Vec::new() }
    }

    /// `other`'s marks, moved by `by`.
    fn take(&mut self, other: Laid, by: Vec2) {
        for mark in other.marks {
            self.marks.push(match mark {
                Mark::Text(at, galley) => Mark::Text(at + by, galley),
                Mark::Line(from, to) => Mark::Line(from + by, to + by),
                Mark::Dot(at, radius) => Mark::Dot(at + by, radius),
            });
        }
    }
}

// How math is set, after TeX: sizes in ems (shares of the size the part is set at) and small
// offsets in points.

/// A script's size, as a share of its base's.
const SCRIPT_SCALE: f32 = 0.7;
/// How far a superscript's baseline rises, in ems.
const SUPERSCRIPT_RISE: f32 = 0.42;
/// How far a subscript's baseline drops, in ems.
const SUBSCRIPT_DROP: f32 = 0.22;
/// The points between a base and its scripts.
const SCRIPT_KERN: f32 = 1.0;
/// The points scripts add beside their own width: the kern before them and as much after.
const SCRIPT_ROOM: f32 = 2.0;
/// A fraction's numerator and denominator size, as a share of the fraction's.
const FRACTION_SCALE: f32 = 0.85;
/// The maths axis a fraction's bar sits on, in ems above the baseline.
const AXIS: f32 = 0.3;
/// The room between a fraction's bar and its numerator or denominator, in ems.
const FRACTION_GAP: f32 = 0.12;
/// The points a fraction's bar reaches past the wider of its parts.
const FRACTION_OVERHANG: f32 = 4.0;
/// The points beside a fraction's bar on either side.
const FRACTION_SIDE: f32 = 1.0;
/// The room between a radical's bar and what is under it, in ems.
const RADICAL_GAP: f32 = 0.1;
/// The room a radical adds above what is under it, in ems.
const RADICAL_ROOM: f32 = 0.12;
/// The points a radical's bar reaches past the sign and past what is under it.
const RADICAL_OVERHANG: f32 = 1.0;
/// The room between an accent and its base, in ems.
const ACCENT_GAP: f32 = 0.05;
/// How tall an accent is drawn (a caret, a wave, an arrow's head), in ems.
const ACCENT_HEIGHT: f32 = 0.16;
/// The widest a caret, a wave or a dot is drawn, in ems: over a wider base it is centred.
const ACCENT_WIDTH: f32 = 0.5;
/// An accent's dot's radius, in ems.
const ACCENT_DOT: f32 = 0.06;
/// The segments an accent's wave is drawn in.
const WAVE_STEPS: usize = 8;

/// `size` held between [`MARKDOWN_MATH_MIN_SIZE`] and [`MARKDOWN_MATH_MAX_SIZE`]; a size that
/// is not a number the least.
fn bounded(size: f32) -> f32 {
    if size.is_nan() { MARKDOWN_MATH_MIN_SIZE } else { size.clamp(MARKDOWN_MATH_MIN_SIZE, MARKDOWN_MATH_MAX_SIZE) }
}

/// Lay `node` out at `size` points ([`bounded`]).
fn lay(ui: &Ui, node: &Node, size: f32, colour: Color32) -> Laid {
    let size = bounded(size);
    match node {
        Node::Text(value) => lay_text(ui, value, false, size, colour),
        Node::Upright(value) => lay_text(ui, value, true, size, colour),
        Node::Space(ems) => Laid { width: ems * size, ..Laid::empty() },
        Node::Row(items) => lay_row(ui, items, size, colour),
        Node::Scripts(base, sup, sub) => lay_scripts(ui, base, sup.as_deref(), sub.as_deref(), size, colour),
        Node::Frac(top, bottom) => lay_frac(ui, top, bottom, size, colour),
        Node::Sqrt(inner) => lay_sqrt(ui, inner, size, colour),
        Node::Accent(base, accent) => lay_accent(ui, base, *accent, size, colour),
    }
}

/// `text` as one run at `size` points: leaning when it is a variable unless `upright`.
fn lay_text(ui: &Ui, text: &str, upright: bool, size: f32, colour: Color32) -> Laid {
    let font = FontId::proportional(size);
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, colour);
    if !upright {
        // Variables lean, as TeX sets them; digits and symbols do not.
        if let Some(section) = job.sections.first_mut() {
            section.format.italics = text.chars().all(char::is_alphabetic);
        }
    }
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let height = galley.size().y;
    // The font's own baseline: where its first glyph sits in its one row.
    let baseline = galley.rows.first().and_then(|row| row.glyphs.first()).map_or(height, |glyph| glyph.pos.y);
    Laid {
        width: galley.size().x,
        up: baseline,
        down: height - baseline,
        marks: vec![Mark::Text(egui::vec2(0.0, -baseline), galley)],
    }
}

/// `items` one after another on the baseline.
fn lay_row(ui: &Ui, items: &[Node], size: f32, colour: Color32) -> Laid {
    let mut row = Laid::empty();
    for item in items {
        let laid = lay(ui, item, size, colour);
        let at = egui::vec2(row.width, 0.0);
        row.width += laid.width;
        row.up = row.up.max(laid.up);
        row.down = row.down.max(laid.down);
        row.take(laid, at);
    }
    row
}

/// `base` with its superscript `sup` and subscript `sub`, smaller, after it.
fn lay_scripts(ui: &Ui, base: &Node, sup: Option<&Node>, sub: Option<&Node>, size: f32, colour: Color32) -> Laid {
    let mut laid = lay(ui, base, size, colour);
    let start = laid.width;
    let mut width = 0.0_f32;
    if let Some(sup) = sup {
        let script = lay(ui, sup, size * SCRIPT_SCALE, colour);
        let rise = size * SUPERSCRIPT_RISE;
        laid.up = laid.up.max(rise + script.up);
        width = width.max(script.width);
        laid.take(script, egui::vec2(start + SCRIPT_KERN, -rise));
    }
    if let Some(sub) = sub {
        let script = lay(ui, sub, size * SCRIPT_SCALE, colour);
        let drop = size * SUBSCRIPT_DROP;
        laid.down = laid.down.max(drop + script.down);
        width = width.max(script.width);
        laid.take(script, egui::vec2(start + SCRIPT_KERN, drop));
    }
    laid.width = start + width + SCRIPT_ROOM;
    laid
}

/// `top` over `bottom`, smaller, either side of a bar on the maths axis.
fn lay_frac(ui: &Ui, top: &Node, bottom: &Node, size: f32, colour: Color32) -> Laid {
    let (top, bottom) = (lay(ui, top, size * FRACTION_SCALE, colour), lay(ui, bottom, size * FRACTION_SCALE, colour));
    let width = top.width.max(bottom.width) + FRACTION_OVERHANG;
    // The bar on the maths axis, a little above the baseline.
    let axis = -size * AXIS;
    let gap = size * FRACTION_GAP;
    let mut frac = Laid {
        width: width + 2.0 * FRACTION_SIDE,
        up: -axis + gap + top.up + top.down,
        down: axis + gap + bottom.up + bottom.down,
        marks: vec![Mark::Line(egui::vec2(FRACTION_SIDE, axis), egui::vec2(width + FRACTION_SIDE, axis))],
    };
    let top_at = egui::vec2(FRACTION_SIDE + (width - top.width) / 2.0, axis - gap - top.down);
    let bottom_at = egui::vec2(FRACTION_SIDE + (width - bottom.width) / 2.0, axis + gap + bottom.up);
    frac.take(top, top_at);
    frac.take(bottom, bottom_at);
    frac.down = frac.down.max(0.0);
    frac
}

/// `inner` under a radical sign and its bar.
fn lay_sqrt(ui: &Ui, inner: &Node, size: f32, colour: Color32) -> Laid {
    let inner = lay(ui, inner, size, colour);
    let sign = lay_text(ui, "√", true, size, colour);
    let top = -inner.up - size * RADICAL_GAP;
    let mut root = Laid {
        width: sign.width + inner.width + 2.0 * RADICAL_OVERHANG,
        up: inner.up + size * RADICAL_ROOM,
        down: inner.down.max(sign.down),
        marks: vec![Mark::Line(
            egui::vec2(sign.width - RADICAL_OVERHANG, top),
            egui::vec2(sign.width + inner.width + RADICAL_OVERHANG, top),
        )],
    };
    let sign_width = sign.width;
    root.take(sign, egui::Vec2::ZERO);
    root.take(inner, egui::vec2(sign_width, 0.0));
    root
}

/// `base` with `accent` over it: the base set as it is anywhere (a letter leaning, braced or
/// not), the accent drawn over it its own way.
fn lay_accent(ui: &Ui, base: &Node, accent: Accent, size: f32, colour: Color32) -> Laid {
    let mut laid = lay(ui, sole(base), size, colour);
    let over = -laid.up - size * ACCENT_GAP;
    laid.marks.extend(accent_marks(accent, laid.width, over, size));
    laid.up += size * (ACCENT_GAP + ACCENT_HEIGHT);
    laid
}

/// `node`, or the one node a row holds when it holds only one (`{x}` read as `x`).
fn sole(mut node: &Node) -> &Node {
    while let Node::Row(items) = node
        && let [only] = items.as_slice()
    {
        node = only;
    }
    node
}

/// What `accent` paints over a base `width` wide at `size` points, its lowest point at `over`
/// (up is negative): a bar or an arrow as wide as the base, a caret, a wave or a dot centred
/// over it.
fn accent_marks(accent: Accent, width: f32, over: f32, size: f32) -> Vec<Mark> {
    let (height, middle) = (size * ACCENT_HEIGHT, width / 2.0);
    let half = width.min(size * ACCENT_WIDTH) / 2.0;
    let at = |x: f32, rise: f32| egui::vec2(x, over - rise);
    match accent {
        Accent::Bar => vec![Mark::Line(at(0.0, 0.0), at(width, 0.0))],
        Accent::Vec => {
            let head = height / 2.0;
            vec![
                Mark::Line(at(0.0, head), at(width, head)),
                Mark::Line(at(width - head, height), at(width, head)),
                Mark::Line(at(width - head, 0.0), at(width, head)),
            ]
        }
        Accent::Hat => vec![
            Mark::Line(at(middle - half, 0.0), at(middle, height)),
            Mark::Line(at(middle, height), at(middle + half, 0.0)),
        ],
        Accent::Tilde => {
            let point = |step: usize| {
                let t = step as f32 / WAVE_STEPS as f32;
                at(middle - half + 2.0 * half * t, height / 2.0 * (1.0 + (t * std::f32::consts::TAU).sin()))
            };
            (0..WAVE_STEPS).map(|step| Mark::Line(point(step), point(step + 1))).collect()
        }
        Accent::Dot => vec![Mark::Dot(at(middle, height / 2.0), size * ACCENT_DOT)],
    }
}

/// How far the box of `laid` reaches above and below its baseline: at least as far as a line
/// of text (`line`) does, and further on one side so the box's middle sits as far above the
/// baseline as the line's middle does. Centred in a row as text is, it then shares the
/// text's baseline however tall it is.
fn extent(laid: &Laid, line: &Laid) -> (f32, f32) {
    let skew = line.up - line.down;
    let (above, below) = (laid.up.max(line.up), laid.down.max(line.down));
    if above - below < skew { (below + skew, below) } else { (above, above - skew) }
}

/// Math `source` laid out at `size` points in `colour`, and how far its box reaches above and
/// below its baseline ([`extent`]).
fn boxed(ui: &Ui, source: &str, size: f32, colour: Color32) -> (Laid, f32, f32) {
    let laid = lay(ui, &parse(source), size, colour);
    let (above, below) = extent(&laid, &lay_text(ui, "x", true, size, colour));
    (laid, above, below)
}

/// How wide and tall [`show`] draws math `source` at `size` points.
pub(crate) fn size(ui: &Ui, source: &str, size: f32) -> Vec2 {
    let size = bounded(size);
    let (laid, above, below) = boxed(ui, source, size, trellis_egui::look::Palette::of(ui).text);
    egui::vec2(laid.width.max(1.0), above + below)
}

/// Math `source` as a widget at `size` points, in the look's text colour. Its box is at least
/// a line of text tall and its middle sits as far above its baseline as a line's does, so
/// centred in a row beside text at `size` it shares the text's baseline.
///
/// `size` is held between [`MARKDOWN_MATH_MIN_SIZE`] and [`MARKDOWN_MATH_MAX_SIZE`] (a size not
/// a number is the least); a formula longer than [`SOURCE_LIMIT`] bytes or nested deeper than
/// [`NESTING_LIMIT`] is shown as its source, as written.
pub fn show(ui: &mut Ui, source: &str, size: f32) -> egui::Response {
    let size = bounded(size);
    let colour = trellis_egui::look::Palette::of(ui).text;
    let (laid, above, below) = boxed(ui, source, size, colour);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(laid.width.max(1.0), above + below), Sense::hover());
    let origin = Pos2::new(rect.left(), rect.top() + above);
    let painter = ui.painter_at(rect.expand(2.0));
    for mark in laid.marks {
        match mark {
            Mark::Text(at, galley) => painter.galley(origin + at, galley, colour),
            Mark::Line(from, to) => {
                // conventions: allow line-width: a rule scales with its glyphs, a hairline at least
                painter.line_segment([origin + from, origin + to], Stroke::new((size / 16.0).max(1.0), colour));
            }
            Mark::Dot(at, radius) => {
                painter.circle_filled(origin + at, radius, colour);
            }
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(source: &str) -> Node {
        parse(source)
    }

    #[test]
    fn scripts_fractions_and_commands_are_read() {
        let text = |value: &str| Node::Text(value.into());
        assert_eq!(
            parsed("x^2_i"),
            Node::Row(vec![Node::Scripts(Box::new(text("x")), Some(Box::new(text("2"))), Some(Box::new(text("i"))))])
        );
        assert_eq!(
            parsed(r"\frac{a}{\beta}"),
            Node::Row(vec![Node::Frac(Box::new(Node::Row(vec![text("a")])), Box::new(Node::Row(vec![text("β")])))])
        );
        assert_eq!(
            parsed(r"\log \unknown"),
            Node::Row(vec![Node::Upright("log".into()), Node::Upright(r"\unknown".into())])
        );
        assert_eq!(parsed(r"\text{loss}"), Node::Row(vec![Node::Upright("loss".into())]));
    }

    #[test]
    fn what_cannot_be_read_is_kept() {
        assert_eq!(
            parsed("a}b"),
            Node::Row(vec![
                Node::Row(vec![Node::Text("a".into())]),
                Node::Text("}".into()),
                Node::Row(vec![Node::Text("b".into())])
            ])
        );
        // An open group or a script with nothing after it: no panic.
        let _ = parsed(r"\frac{a");
        let _ = parsed("x^");
        let _ = parsed("\\");
    }

    /// Groups and arguments nest as deep as the limit; one deeper, or a source longer than its
    /// limit, is the source as written.
    #[test]
    fn nesting_or_length_past_the_limit_is_kept_as_written() {
        let groups = |depth: usize| format!("{}x{}", "{".repeat(depth), "}".repeat(depth));
        assert!(matches!(parsed(&groups(NESTING_LIMIT)), Node::Row(_)));
        assert!(matches!(parsed(&(r"\sqrt ".repeat(NESTING_LIMIT) + "x")), Node::Row(_)));
        for past in [
            groups(NESTING_LIMIT + 1),
            r"\sqrt ".repeat(NESTING_LIMIT + 1) + "x",
            "x^{".repeat(NESTING_LIMIT + 1) + "x",
            r"\hat ".repeat(NESTING_LIMIT + 1) + "x",
            "x+".repeat(SOURCE_LIMIT / 2 + 1),
        ] {
            assert_eq!(parsed(&past), Node::Upright(past.clone()));
        }
    }
}

#[cfg(test)]
mod drawn {
    use egui::Color32;
    use trellis_egui::look::Theme;
    use trellis_egui::testing;

    use super::{Mark, lay, parse};

    /// What `source` paints, laid out at 16 points: each text with whether it leans, each line
    /// and dot with where it is, to a tenth of a point.
    fn painted(ui: &egui::Ui, source: &str) -> Vec<String> {
        let at = |v: egui::Vec2| format!("({:.1}, {:.1})", v.x, v.y);
        lay(ui, &parse(source), 16.0, Color32::WHITE)
            .marks
            .iter()
            .map(|mark| match mark {
                Mark::Text(_, galley) => {
                    let leans = galley.job.sections.iter().all(|section| section.format.italics);
                    format!("text {:?} leaning {leans}", galley.job.text)
                }
                Mark::Line(from, to) => format!("line {} {}", at(*from), at(*to)),
                Mark::Dot(centre, radius) => format!("dot {} {radius:.1}", at(*centre)),
            })
            .collect()
    }

    /// Each accent is drawn its own way over its argument, the same whether the argument is
    /// braced or not, and a letter under it still leans as a variable does.
    #[test]
    fn accents_are_drawn_by_kind_braced_or_not() {
        let ctx = testing::themed(false);
        testing::frame_ctx(&ctx, Vec::new(), |ui| {
            let mut kinds: Vec<Vec<String>> = Vec::new();
            for accent in ["hat", "bar", "vec", "tilde", "dot"] {
                let braced = painted(ui, &format!(r"\{accent}{{x}}"));
                assert_eq!(braced, painted(ui, &format!(r"\{accent} x")), "{accent}");
                assert!(braced.contains(&r#"text "x" leaning true"#.to_string()), "{accent}: {braced:?}");
                assert!(braced.len() > 1, "{accent}: something over the letter: {braced:?}");
                assert!(!kinds.contains(&braced), "{accent} is drawn as another accent is: {braced:?}");
                kinds.push(braced);
                // Over a word too, each its own way.
                let word = painted(ui, &format!(r"\{accent}{{xy}}"));
                if accent != "bar" {
                    assert_ne!(word, painted(ui, r"\bar{xy}"), "{accent}");
                }
            }
        });
    }

    #[test]
    fn maths_is_drawn_in_every_theme_taller_for_a_fraction() {
        for theme in Theme::ALL {
            let ctx = testing::in_theme(theme);
            let mut heights = Vec::new();
            testing::frame_ctx(&ctx, Vec::new(), |ui| {
                for source in ["x", r"\frac{a}{b}", r"\sqrt{x^2_i} \hat{y} \bar{xy}"] {
                    heights.push(super::show(ui, source, trellis_egui::look::BODY_SIZE).rect.height());
                }
            });
            assert!(heights[1] > heights[0], "{heights:?}");
            assert!(heights.iter().all(|height| *height > 0.0));
        }
    }
}

#[cfg(test)]
mod extremes {
    use trellis_egui::testing;

    /// Maths at any size the caller passes, zero, negative, tiny, huge, infinite or not a
    /// number, and nested deeply enough to shrink its scripts to nothing, is drawn without a
    /// panic, at a finite positive size.
    #[test]
    fn any_size_and_deep_shrinking_draw_without_a_panic() {
        let sizes =
            [0.0, -0.0, -14.0, 1e-45, 1e-10, 1e4, 1e6, 1e30, f32::MAX, f32::INFINITY, f32::NEG_INFINITY, f32::NAN];
        let deep = format!("{}x", "\\frac{1}".repeat(600));
        let ctx = testing::themed(false);
        testing::frame_ctx(&ctx, Vec::new(), |ui| {
            for size in sizes {
                for source in ["x", r"\frac{a}{b}", "x^{2^{2^{2^{2}}}}"] {
                    let drawn = super::show(ui, source, size).rect;
                    assert!(drawn.is_finite() && drawn.height() > 0.0, "{size}: {drawn:?}");
                }
            }
            let drawn = super::show(ui, &deep, trellis_egui::look::BODY_SIZE).rect;
            assert!(drawn.is_finite() && drawn.height() > 0.0, "{drawn:?}");
        });
    }
}
