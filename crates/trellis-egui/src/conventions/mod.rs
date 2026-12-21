//! The look's source conventions: every colour and size comes from [`look`](crate::look), and
//! widgets are drawn through Trellis's components. Two tools keep them, each for what it does
//! best.
//!
//! **Raw egui constructors** (an egui `Button`, `Frame`, `ComboBox` or `CollapsingHeader`
//! made directly, a native selectable, `Ui`'s shortcuts that make a button, checkbox, radio,
//! link or menu button, egui's menu popup, a bare drag value, a part disabled without the look,
//! a colour made from numbers) are
//! refused by clippy's `disallowed-methods`, which resolves the path whatever it is imported
//! as. Trellis's own `clippy.toml` lists them; a program copies the list into its `clippy.toml`:
//!
//! ```toml
//! disallowed-methods = [
//!     { path = "egui::Button::new", reason = "use controls::Button" },
//!     { path = "egui::Button::image", reason = "use controls::Button::icon_only" },
//!     { path = "egui::Button::image_and_text", reason = "use controls::Button with an icon" },
//!     { path = "egui::Button::opt_image_and_text", reason = "use controls::Button" },
//!     { path = "egui::Button::selectable", reason = "use a trellis_egui::nav row or tab" },
//!     { path = "egui::Frame::new", reason = "use a trellis_egui::layout surface or card" },
//!     { path = "egui::ComboBox::from_id_salt", reason = "use controls::combo_box" },
//!     { path = "egui::ComboBox::from_label", reason = "use controls::combo_box" },
//!     { path = "egui::ComboBox::new", reason = "use controls::combo_box" },
//!     { path = "egui::CollapsingHeader::new", reason = "use layout::collapsing" },
//!     { path = "egui::Ui::selectable_value", reason = "use ComboBox::choose, combo_option or nav::MenuItem" },
//!     { path = "egui::Ui::selectable_label", reason = "use ComboBox::choose, combo_option or nav::MenuItem" },
//!     { path = "egui::Ui::button", reason = "use controls::Button" },
//!     { path = "egui::Ui::small_button", reason = "use controls::Button, compact" },
//!     { path = "egui::Ui::checkbox", reason = "use controls::toggle" },
//!     { path = "egui::Ui::link", reason = "use controls::text_link" },
//!     { path = "egui::Popup::menu", reason = "use nav::menu_popup" },
//!     { path = "egui::DragValue::new", reason = "use controls::number_field" },
//!     { path = "egui::Ui::add_enabled_ui", reason = "use layout::enabled" },
//!     # … `Checkbox`, `RadioButton`, `Link` and `Hyperlink`'s constructors, `Ui::toggle_value`,
//!     # `radio`, `radio_value`, `hyperlink`, `hyperlink_to`, `collapsing` and the
//!     # `menu_*button`s, as in Trellis's clippy.toml
//!     { path = "egui::Color32::from_rgb", reason = "take colours from look::Palette, Tone or the colour scheme" },
//!     # … every `Color32::from_*` constructor, `egui::Rgba::from_*` and `egui::ecolor::Hsva::new`,
//!     # as in Trellis's clippy.toml
//! ]
//! ```
//!
//! A place that needs one says why where it is:
//! `#[expect(clippy::disallowed_methods, reason = "…")]` on the item.
//!
//! **Numbers where a look name belongs** (a space, a margin, a radius, a text or font size, a
//! line's width, a veil's or tint's strength, a mix's amount, egui's item spacing or interact
//! size set by hand, a grid's spacing, a painted shape's corner or circle radius), named
//! colours, a value chosen by high contrast with an `if` where
//! [`Palette::by_contrast`](crate::look::Palette::by_contrast) belongs, and a program's own
//! constant named as a look token ([`LOOK_NAMES`], which hides
//! the look's where it is used) are found by reading the sources, rule by rule from a table
//! ([`RULES`]): a rule is a row, so adding one is adding a row. Each program checks itself from a test of its own:
//!
//! ```no_run
//! use trellis_egui::conventions;
//!
//! # fn main() -> std::io::Result<()> {
//! let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
//! let sources = conventions::read(root, &["src"])?;
//! let report = conventions::check(&sources, conventions::RULES);
//! assert!(report.is_clean(), "{report}");
//! # Ok(())
//! # }
//! ```
//!
//! A place allowed to break a rule says so, and why, in a line comment on its line or on its
//! own line right above it: `// conventions: allow <rule>: <reason>` (as
//! `// conventions: allow line-width: the formula's rule follows its glyphs' size`). A report
//! lists such a comment that covers nothing or gives no reason. Where a rule's values are
//! written (the look itself) is named in the rule's row ([`Rule::owned_by`]), one exact file
//! at a time. Reading no source at all is a fault, never a clean report: a wrong folder
//! must not pass.
//!
//! What is not looked at, by rule rather than by list: comments, string and character
//! literals, test code (a `#[cfg(test)] mod … { }`, and files named `tests.rs` or
//! `testing.rs` or under a `tests/` folder), the number zero (`add_space(0.0)`,
//! `Margin::same(0)` say "none", not a size), and a number that multiplies or divides
//! (`(width - used) / 2.0`, `SPACE_S * 2.0`: it scales a size, it gives none).
//! `Color32::TRANSPARENT` (no colour) and `Color32::PLACEHOLDER` (the text's colour, as when
//! text is laid out only to be measured) are not counted either.

mod names;
mod scan;
#[cfg(test)]
mod tests;

pub use names::LOOK_NAMES;

use std::fmt;
use std::io;
use std::path::Path;

/// What a rule looks for in the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Find {
    /// A number in the brackets after any of these names (`add_space(`, `Margin {`).
    Number(&'static [&'static str]),
    /// A constant of a type, written as `Type::`, but not the constants listed
    /// (`Color32::RED`, but not `Color32::TRANSPARENT`).
    Constant {
        /// The type and its `::`.
        of: &'static str,
        /// The constants that are no colour or size of their own.
        except: &'static [&'static str],
    },
    /// A number assigned to any of these fields, or to a part of one (`item_spacing = …`,
    /// `interact_size.y = …`, `+=` and `-=` too; `*=` and `/=` scale, they give no size).
    Assigned(&'static [&'static str]),
    /// A number in one argument of a call (counted from 0): a shape's radius after its
    /// rectangle or centre (`rect_filled(rect, 3.0, …)`), not the rectangle's own numbers.
    Argument {
        /// The calls, as in [`Find::Number`].
        calls: &'static [&'static str],
        /// Which argument.
        index: usize,
    },
    /// A `const` declared with any of these names: a program's own value hiding the look's
    /// of the same name ([`LOOK_NAMES`]).
    Declared(&'static [&'static str]),
    /// An `if` on this call alone (`if palette.is_high_contrast() { a } else { b }`) whose two
    /// arms are one expression each: a choice between two values, which a method of the look
    /// makes ([`Palette::by_contrast`](crate::look::Palette::by_contrast)). A condition with
    /// more in it, an `else if`, or an arm with a statement is a branch of behaviour and passes.
    ValueBranch(&'static str),
}

/// A convention a source can break: a row of a rule table such as [`RULES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    /// Its name in reports and in `// conventions: allow <name>: …` comments.
    pub name: &'static str,
    /// What a report says of a place that breaks it, and what to do instead.
    pub hint: &'static str,
    /// What it looks for.
    pub find: Find,
    /// The files (exact paths, as in [`Source::path`]) where the rule's values are written,
    /// which it does not read.
    pub owners: &'static [&'static str],
}

impl Rule {
    /// A rule against a number in the brackets after any of `calls`.
    pub const fn number(name: &'static str, calls: &'static [&'static str], hint: &'static str) -> Rule {
        Rule { name, hint, find: Find::Number(calls), owners: &[] }
    }

    /// The rule, not reading `owners`: the files where its values are written.
    pub const fn owned_by(self, owners: &'static [&'static str]) -> Rule {
        Rule { owners, ..self }
    }
}

/// The look's rules: numbers where a look name belongs, and named colours.
pub const RULES: &[Rule] = &[
    Rule {
        name: "colour",
        hint: "named colour outside the look: take it from look::Palette, Tone or the colour scheme",
        find: Find::Constant { of: "Color32::", except: &["TRANSPARENT", "PLACEHOLDER"] },
        owners: &[],
    },
    Rule::number("space", &["add_space("], "number in add_space: use a look::SPACE_* step"),
    Rule::number(
        "margin",
        &["Margin::", "Margin {", "inner_margin(", "outer_margin("],
        "number in a margin: use a look margin or SPACE_* step",
    ),
    Rule::number(
        "radius",
        &["corner_radius(", "CornerRadius::", "CornerRadius {"],
        "number in a corner radius: use look::RADIUS_SMALL, RADIUS or CARD_RADIUS",
    ),
    Rule::number("text-size", &[".size("], "number as a text size: use a look *_SIZE"),
    Rule::number(
        "font",
        &["FontId::new(", "FontId::proportional(", "FontId::monospace("],
        "number in a FontId: use a look *_SIZE",
    ),
    Rule::number(
        "line-width",
        &["Stroke::new("],
        "number as a line's width: use Palette::line, press_line, emphasis_line or a look *_WIDTH",
    ),
    Rule::number(
        "alpha",
        &["veil(", "gamma_multiply(", "gamma_multiply_u8("],
        "number as a veil's or tint's strength: use a look VEIL_* or *_ALPHA",
    ),
    Rule::number("mix", &["mix("], "number as a mix's amount: use a look MIX_*"),
    Rule {
        name: "spacing",
        hint: "number assigned to egui's item spacing or interact size: use a look SPACE_* step or *_HEIGHT",
        find: Find::Assigned(&["item_spacing", "interact_size"]),
        owners: &[],
    },
    Rule::number("grid-spacing", &[".spacing("], "number as a grid's spacing: use look::GRID_GAP or SPACE_* steps"),
    Rule {
        name: "shape-radius",
        hint: "number as a shape's corner or circle radius: use look::RADIUS_SMALL, RADIUS, CARD_RADIUS or a look size",
        find: Find::Argument { calls: SHAPES, index: 1 },
        owners: &[],
    },
    Rule {
        name: "high-contrast-value",
        hint: "a value chosen by high contrast: use palette.by_contrast(standard, high)",
        find: Find::ValueBranch(".is_high_contrast()"),
        owners: &[],
    },
    Rule {
        name: "shadow",
        hint: "constant named as a look token hides the look's: use the look's, or name it for what it is",
        find: Find::Declared(LOOK_NAMES),
        owners: &[],
    },
];

/// The painter's and the shapes' calls whose second argument is a corner or circle radius.
const SHAPES: &[&str] = &[
    "rect_filled(", "rect_stroke(", ".rect(", "circle_filled(", "circle_stroke(", ".circle(", "RectShape::new(",
    "RectShape::filled(", "RectShape::stroke(", "CircleShape::filled(", "CircleShape::stroke(",
];

/// A source file: its path from the root it was read from (with `/`), and its text.
#[derive(Clone, Debug)]
pub struct Source {
    /// The path from the root, with `/` separators (`src/lib.rs`).
    pub path: String,
    /// The file's text.
    pub text: String,
}

/// A place that breaks a rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// The file, as in [`Source::path`].
    pub path: String,
    /// The line, from 1.
    pub line: usize,
    /// The rule's name.
    pub rule: &'static str,
    /// The rule's hint.
    pub hint: &'static str,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {} ({})", self.path, self.line, self.hint, self.rule)
    }
}

/// A `// conventions: allow …` comment that allows nothing or gives no reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stale {
    /// The file, as in [`Source::path`].
    pub path: String,
    /// The comment's line, from 1.
    pub line: usize,
    /// The rule it names.
    pub rule: String,
    /// Whether it gives a reason (else it is stale for that, whatever it covers).
    pub reasoned: bool,
}

impl fmt::Display for Stale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let why = if self.reasoned { "covers nothing" } else { "gives no reason" };
        write!(f, "{}:{}: allowance for {} {why}", self.path, self.line, self.rule)
    }
}

/// What [`check`] found.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Whether there was nothing to read: a check of no sources is a fault, not a pass.
    pub empty: bool,
    /// The places breaking a rule that no comment allows.
    pub findings: Vec<Finding>,
    /// Allowances that cover nothing (left behind after a clean-up) or give no reason.
    pub stale: Vec<Stale>,
}

impl Report {
    /// Whether sources were read, nothing breaks a rule and every allowance is used and
    /// explained.
    pub fn is_clean(&self) -> bool {
        !self.empty && self.findings.is_empty() && self.stale.is_empty()
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.empty {
            writeln!(f, "  no Rust sources were read: check the root and folders")?;
        }
        for finding in &self.findings {
            writeln!(f, "  {finding}")?;
        }
        for stale in &self.stale {
            writeln!(f, "  {stale}")?;
        }
        Ok(())
    }
}

/// Every `.rs` file under each of `folders` (paths from `root`), sorted by path; an error
/// when a folder cannot be read.
pub fn read(root: &Path, folders: &[&str]) -> io::Result<Vec<Source>> {
    let mut found = Vec::new();
    let mut pending: Vec<_> = folders.iter().map(|folder| root.join(folder)).collect();
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let name = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                found.push(Source { path: name, text: std::fs::read_to_string(&path)? });
            }
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

/// The places in `sources` breaking one of `rules` that no allowance comment covers, and the
/// comments that cover nothing or give no reason; [`Report::empty`] when `sources` is.
pub fn check(sources: &[Source], rules: &[Rule]) -> Report {
    let mut report = Report { empty: sources.is_empty(), ..Report::default() };
    for source in sources.iter().filter(|source| !is_test_file(&source.path)) {
        let mut allowances = scan::allowances(&source.text);
        for finding in findings(source, rules) {
            match allowances.iter_mut().find(|allowance| allowance.covers(finding.rule, finding.line)) {
                Some(allowance) => allowance.used = true,
                None => report.findings.push(finding),
            }
        }
        report.stale.extend(
            allowances.into_iter().filter(|allowance| !allowance.used || allowance.reason.is_empty()).map(
                |allowance| Stale {
                    path: source.path.clone(),
                    line: allowance.line,
                    reasoned: !allowance.reason.is_empty(),
                    rule: allowance.rule,
                },
            ),
        );
    }
    report
}

/// Every place in `source` breaking one of `rules`, allowed or not; nothing for test code or
/// for a rule's owner.
pub fn findings(source: &Source, rules: &[Rule]) -> Vec<Finding> {
    if is_test_file(&source.path) {
        return Vec::new();
    }
    let code = scan::code_only(&source.text);
    let tests = scan::test_modules(&code);
    let mut found: Vec<Finding> = rules
        .iter()
        .filter(|rule| !rule.owners.contains(&source.path.as_str()))
        .flat_map(|rule| places(&code, rule.find).into_iter().map(move |at| (rule, at)))
        .filter(|(_, at)| !tests.iter().any(|(start, end)| (*start..*end).contains(at)))
        .map(|(rule, at)| Finding {
            path: source.path.clone(),
            line: scan::line_of(&code, at),
            rule: rule.name,
            hint: rule.hint,
        })
        .collect();
    found.sort_by_key(|finding| (finding.line, finding.rule));
    found.dedup();
    found
}

/// Whether `path` is a file of tests only.
fn is_test_file(path: &str) -> bool {
    let mut parts = path.split('/');
    let file = parts.next_back().unwrap_or("");
    file == "tests.rs" || file == "testing.rs" || parts.any(|part| part == "tests")
}

/// Where in `code` `find` matches: the byte at which each place starts.
fn places(code: &str, find: Find) -> Vec<usize> {
    match find {
        Find::Number(calls) => calls.iter().flat_map(|call| numbers_after(code, call)).collect(),
        Find::Constant { of, except } => constants(code, of, except),
        Find::Assigned(fields) => fields.iter().flat_map(|field| assigned(code, field)).collect(),
        Find::Argument { calls, index } => calls.iter().flat_map(|call| numbers_in(code, call, index)).collect(),
        Find::Declared(names) => declared(code, names),
        Find::ValueBranch(call) => value_branches(code, call),
    }
}

/// The starts of `name` in `code` where it begins a call: as a whole word, unless it begins
/// with no identifier (`.rect(`).
fn calls_of<'a>(code: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    let bytes = code.as_bytes();
    let word_start = name.as_bytes().first().is_some_and(|byte| scan::is_ident(*byte));
    code.match_indices(name)
        .map(|(at, _)| at)
        .filter(move |at| !(word_start && *at > 0 && scan::is_ident(bytes[at - 1])))
}

/// The starts of `call` in `code` with a number in its argument `index`.
fn numbers_in(code: &str, call: &str, index: usize) -> Vec<usize> {
    calls_of(code, call)
        .filter(|at| scan::has_number(scan::argument(scan::arguments(code, at + call.len()), index)))
        .collect()
}

/// The starts of `field` in `code` (a whole word, or a part of it after a `.`) given a number
/// by `=`, `+=` or `-=`.
fn assigned(code: &str, field: &str) -> Vec<usize> {
    let bytes = code.as_bytes();
    code.match_indices(field)
        .map(|(at, _)| at)
        .filter(|at| *at == 0 || !scan::is_ident(bytes[at - 1]))
        .filter(|at| scan::assigned_value(code, at + field.len()).is_some_and(scan::has_number))
        .collect()
}

/// The starts of `const` items in `code` named as any of `names`.
fn declared(code: &str, names: &[&str]) -> Vec<usize> {
    let bytes = code.as_bytes();
    code.match_indices("const ")
        .map(|(at, _)| at)
        .filter(|at| *at == 0 || !scan::is_ident(bytes[at - 1]))
        .filter(|at| {
            let rest = code[at + "const ".len()..].trim_start();
            let name_end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
            names.contains(&&rest[..name_end])
        })
        .collect()
}

/// The starts of the `if`s in `code` that choose between two values on `call` alone.
fn value_branches(code: &str, call: &str) -> Vec<usize> {
    let bytes = code.as_bytes();
    code.match_indices("if ")
        .map(|(at, _)| at)
        .filter(|at| *at == 0 || !scan::is_ident(bytes[at - 1]))
        .filter(|at| value_branch(code, at + "if ".len(), call))
        .collect()
}

/// Whether the `if` whose condition starts at `from` is on `call` alone (a path or a chain of
/// calls ending in it, as `self.palette().is_high_contrast()`) and has an `else` with no `if`,
/// each arm one expression.
fn value_branch(code: &str, from: usize, call: &str) -> bool {
    let Some(open) = code[from..].find('{').map(|at| from + at) else { return false };
    let alone = code[from..open].trim().strip_suffix(call).is_some_and(|receiver| {
        !receiver.is_empty() && receiver.bytes().all(|byte| scan::is_ident(byte) || b".:()".contains(&byte))
    });
    let close = scan::matching(code.as_bytes(), open, b'{', b'}');
    let Some(other) = code[close..].trim_start().strip_prefix("else").map(str::trim_start) else { return false };
    if !alone || !other.starts_with('{') {
        return false;
    }
    let open_else = code.len() - other.len();
    let close_else = scan::matching(code.as_bytes(), open_else, b'{', b'}');
    let inside = |open: usize, close: usize| code.get(open + 1..close.saturating_sub(1)).unwrap_or("");
    scan::one_expression(inside(open, close)) && scan::one_expression(inside(open_else, close_else))
}

/// The starts of `name` in `code` as a whole word with a number in the brackets after it.
fn numbers_after(code: &str, name: &str) -> Vec<usize> {
    calls_of(code, name).filter(|at| scan::has_number(scan::arguments(code, at + name.len()))).collect()
}

/// The starts of `of`'s constants (`Color32::RED`), those in `except` aside.
fn constants(code: &str, of: &str, except: &[&str]) -> Vec<usize> {
    code.match_indices(of)
        .filter(|(at, name)| {
            let rest = &code[at + name.len()..];
            let constant: String = rest.chars().take_while(|c| c.is_ascii_uppercase() || *c == '_').collect();
            let whole = rest[constant.len()..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
            !constant.is_empty() && whole && !except.contains(&constant.as_str())
        })
        .map(|(at, _)| at)
        .collect()
}
