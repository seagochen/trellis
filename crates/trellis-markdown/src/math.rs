//! LaTeX math, the part notes need: letters and numbers, Greek
//! letters and the common operators and relations, superscripts and
//! subscripts, `\frac`, `\sqrt`, `\text` / `\mathrm`, accents (`\hat`,
//! `\bar`, `\vec`, `\tilde`, `\dot`) and spacing. Laid out with egui's
//! own fonts and painted: no TeX engine. A command it does not know is
//! shown as written, so nothing is lost.

use std::sync::Arc;

use egui::{Color32, FontId, Galley, Pos2, Sense, Stroke, Ui, Vec2};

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
    /// A base with a combining accent over it.
    Accent(Box<Node>, char),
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

/// The combining accent a command puts over its argument.
const ACCENTS: &[(&str, char)] =
    &[("hat", '\u{302}'), ("bar", '\u{304}'), ("vec", '\u{20D7}'), ("tilde", '\u{303}'), ("dot", '\u{307}')];

/// Read math source into nodes; what it cannot read stays as text.
struct Parser<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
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
            '{' => {
                let row = self.row();
                self.chars.next();
                row
            }
            '\\' => self.command(),
            c if c.is_whitespace() => return None,
            '\'' => Node::Text("′".into()),
            c => Node::Text(c.to_string()),
        })
    }

    /// A script's or a command's argument: a group or one atom.
    fn argument(&mut self) -> Node {
        while self.chars.peek().is_some_and(|c| c.is_whitespace()) {
            self.chars.next();
        }
        self.atom().unwrap_or(Node::Text(String::new()))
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

/// `source` parsed.
fn parse(source: &str) -> Node {
    let mut parser = Parser { chars: source.chars().peekable() };
    let mut items = Vec::new();
    loop {
        items.push(parser.row());
        // A closing brace with nothing open: kept as text, then go on.
        match parser.chars.next() {
            Some(c) => items.push(Node::Text(c.to_string())),
            None => break,
        }
    }
    if items.len() == 1 { items.pop().unwrap_or(Node::Row(Vec::new())) } else { Node::Row(items) }
}

/// Something to paint, placed relative to its box's left end on the baseline.
enum Mark {
    Text(Vec2, Arc<Galley>),
    Line(Vec2, Vec2),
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
            });
        }
    }
}

/// Lay `node` out at `size` points.
fn lay(ui: &Ui, node: &Node, size: f32, colour: Color32) -> Laid {
    let text = |text: &str, upright: bool| {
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
        Laid {
            width: galley.size().x,
            up: height * 0.78,
            down: height * 0.22,
            marks: vec![Mark::Text(egui::vec2(0.0, -height * 0.78), galley)],
        }
    };
    match node {
        Node::Text(value) => text(value, false),
        Node::Upright(value) => text(value, true),
        Node::Space(ems) => Laid { width: ems * size, ..Laid::empty() },
        Node::Row(items) => {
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
        Node::Scripts(base, sup, sub) => {
            let mut laid = lay(ui, base, size, colour);
            let start = laid.width;
            let mut width = 0.0_f32;
            if let Some(sup) = sup {
                let script = lay(ui, sup, size * 0.7, colour);
                let rise = size * 0.42;
                laid.up = laid.up.max(rise + script.up);
                width = width.max(script.width);
                laid.take(script, egui::vec2(start + 1.0, -rise));
            }
            if let Some(sub) = sub {
                let script = lay(ui, sub, size * 0.7, colour);
                let drop = size * 0.22;
                laid.down = laid.down.max(drop + script.down);
                width = width.max(script.width);
                laid.take(script, egui::vec2(start + 1.0, drop));
            }
            laid.width = start + width + 2.0;
            laid
        }
        Node::Frac(top, bottom) => {
            let (top, bottom) = (lay(ui, top, size * 0.85, colour), lay(ui, bottom, size * 0.85, colour));
            let width = top.width.max(bottom.width) + 4.0;
            // The bar on the maths axis, a little above the baseline.
            let axis = -size * 0.3;
            let gap = size * 0.12;
            let mut frac = Laid {
                width: width + 2.0,
                up: -axis + gap + top.up + top.down,
                down: axis + gap + bottom.up + bottom.down,
                marks: vec![Mark::Line(egui::vec2(1.0, axis), egui::vec2(width + 1.0, axis))],
            };
            let top_at = egui::vec2(1.0 + (width - top.width) / 2.0, axis - gap - top.down);
            let bottom_at = egui::vec2(1.0 + (width - bottom.width) / 2.0, axis + gap + bottom.up);
            frac.take(top, top_at);
            frac.take(bottom, bottom_at);
            frac.down = frac.down.max(0.0);
            frac
        }
        Node::Sqrt(inner) => {
            let inner = lay(ui, inner, size, colour);
            let sign = text("√", true);
            let top = -inner.up - size * 0.1;
            let mut root = Laid {
                width: sign.width + inner.width + 2.0,
                up: inner.up + size * 0.12,
                down: inner.down.max(sign.down),
                marks: vec![Mark::Line(
                    egui::vec2(sign.width - 1.0, top),
                    egui::vec2(sign.width + inner.width + 1.0, top),
                )],
            };
            let sign_width = sign.width;
            root.take(sign, egui::Vec2::ZERO);
            root.take(inner, egui::vec2(sign_width, 0.0));
            root
        }
        Node::Accent(base, accent) => match base.as_ref() {
            Node::Text(value) | Node::Upright(value) if value.chars().count() == 1 => {
                text(&format!("{value}{accent}"), matches!(base.as_ref(), Node::Upright(_)))
            }
            other => {
                let mut laid = lay(ui, other, size, colour);
                let over = -laid.up - size * 0.05;
                laid.marks.push(Mark::Line(egui::vec2(0.0, over), egui::vec2(laid.width, over)));
                laid.up += size * 0.1;
                laid
            }
        },
    }
}

/// Math `source` as a widget at `size` points, in the look's text colour.
pub fn show(ui: &mut Ui, source: &str, size: f32) -> egui::Response {
    let colour = trellis_egui::look::Palette::of(ui).text;
    let laid = lay(ui, &parse(source), size, colour);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(laid.width.max(1.0), laid.up + laid.down + 2.0), Sense::hover());
    let origin = Pos2::new(rect.left(), rect.top() + 1.0 + laid.up);
    let painter = ui.painter_at(rect.expand(2.0));
    for mark in laid.marks {
        match mark {
            Mark::Text(at, galley) => painter.galley(origin + at, galley, colour),
            Mark::Line(from, to) => {
                painter.line_segment([origin + from, origin + to], Stroke::new((size / 16.0).max(1.0), colour));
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
}

#[cfg(test)]
mod drawn {
    #[test]
    fn maths_is_drawn_in_either_theme_taller_for_a_fraction() {
        for dark in [false, true] {
            let ctx = egui::Context::default();
            trellis_egui::look::install(&ctx);
            ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
            let mut heights = Vec::new();
            ctx.run_ui(egui::RawInput::default(), |ui| {
                for source in ["x", r"\frac{a}{b}", r"\sqrt{x^2_i} \hat{y} \bar{xy}"] {
                    heights.push(super::show(ui, source, trellis_egui::look::BODY_SIZE).rect.height());
                }
            })
            .textures_delta
            .clear();
            assert!(heights[1] > heights[0], "{heights:?}");
            assert!(heights.iter().all(|height| *height > 0.0));
        }
    }
}
