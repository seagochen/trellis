//! The look's source conventions, checked by reading the sources: every
//! colour and size comes from [`look`](crate::look), and widgets are drawn through Trellis's
//! components. Trellis checks itself with it; each program calls it from a test of its own,
//! with its own list of allowed places and the reason for each:
//!
//! ```no_run
//! use trellis_egui::conventions::{self, Allowed, Rule};
//!
//! const ALLOWED: &[Allowed] = &[Allowed {
//!     path: "src/theme.rs",
//!     rules: &[Rule::Colour],
//!     reason: "the syntax colours, a palette readers know",
//! }];
//!
//! let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
//! let sources = conventions::read(root, &["src"]).unwrap_or_default();
//! let report = conventions::check(&sources, ALLOWED);
//! assert!(report.is_clean(), "{report}");
//! ```
//!
//! What is not looked at, by rule rather than by list: comments, string and character
//! literals, test code (a `#[cfg(test)] mod … { }`, and files named `tests.rs` or
//! `testing.rs` or under a `tests/` folder), the number zero (`add_space(0.0)`,
//! `Margin::same(0)` say "none", not a size), and a number that multiplies or divides
//! (`(width - used) / 2.0`, `SPACE_S * 2.0`: it scales a size, it gives none).
//! `Color32::TRANSPARENT` (no colour) and `Color32::PLACEHOLDER` (the text's colour, as when
//! text is laid out only to be measured) are not counted either, nor are `Frame::NONE` (no
//! frame) and the frames egui makes from the installed look's style (`Frame::popup`,
//! `Frame::menu`, `Frame::window`, `Frame::group`, `Frame::canvas`).

mod scan;
#[cfg(test)]
mod tests;

use std::fmt;
use std::io;
use std::path::Path;

/// A convention a source can break.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rule {
    /// A colour made from numbers (`Color32::from_*`, `Rgba::from_*`, `Hsva`) or named
    /// (`Color32::RED`) outside the look.
    Colour,
    /// A number given to `add_space`.
    Space,
    /// A number in a `Margin`, an `inner_margin` or an `outer_margin`.
    Margin,
    /// A number given to `corner_radius` or in a `CornerRadius`.
    Radius,
    /// A number given to `.size()` (a text's size).
    TextSize,
    /// A number given to `FontId::new`, `proportional` or `monospace`.
    Font,
    /// An egui `Button` made directly (`Button::new`, `image`, `image_and_text`,
    /// `selectable`) instead of through [`controls`](crate::controls) or [`nav`](crate::nav).
    RawButton,
    /// An egui `Frame` made from nothing (`Frame::new`, `default`) instead of through
    /// [`layout`](crate::layout) or [`feedback`](crate::feedback).
    RawFrame,
    /// An egui `ComboBox` made directly instead of through
    /// [`controls::combo_box`](crate::controls::combo_box), which gives it the look's chevron.
    RawComboBox,
    /// A native `selectable_value` or `selectable_label` in the list of a
    /// [`controls::combo_box`](crate::controls::combo_box): its entries are
    /// [`ComboBox::choose`](crate::controls::ComboBox::choose)'s, a
    /// [`controls::combo_option`](crate::controls::combo_option) or a
    /// [`nav::MenuItem`](crate::nav::MenuItem), ticked as every other list of choices.
    RawComboOption,
    /// An egui `CollapsingHeader` made directly instead of through
    /// [`layout::collapsing`](crate::layout::collapsing), which gives it the look's chevron.
    RawCollapsingHeader,
}

impl Rule {
    /// Every rule, in the order reports list them.
    pub const ALL: [Rule; 11] = [
        Rule::Colour,
        Rule::Space,
        Rule::Margin,
        Rule::Radius,
        Rule::TextSize,
        Rule::Font,
        Rule::RawButton,
        Rule::RawFrame,
        Rule::RawComboBox,
        Rule::RawComboOption,
        Rule::RawCollapsingHeader,
    ];

    /// What a report calls a place that breaks the rule, and what to do instead.
    pub fn hint(self) -> &'static str {
        match self {
            Rule::Colour => "colour outside the look: take it from look::Palette or Tone",
            Rule::Space => "number in add_space: use a look::SPACE_* step",
            Rule::Margin => "number in a margin: use a look margin or SPACE_* step",
            Rule::Radius => "number in a corner radius: use look::RADIUS_SMALL, RADIUS or CARD_RADIUS",
            Rule::TextSize => "number as a text size: use a look *_SIZE",
            Rule::Font => "number in a FontId: use a look *_SIZE",
            Rule::RawButton => "egui Button made directly: use a trellis control, or allow it with a reason",
            Rule::RawFrame => "egui Frame made directly: use a trellis surface or card, or allow it with a reason",
            Rule::RawComboBox => "egui ComboBox made directly: use controls::combo_box",
            Rule::RawCollapsingHeader => "egui CollapsingHeader made directly: use layout::collapsing",
            Rule::RawComboOption => {
                "native selectable in a combo box's list: use ComboBox::choose, combo_option or nav::MenuItem"
            }
        }
    }
}

/// A source file: its path from the root it was read from (with `/`), and its text.
#[derive(Clone, Debug)]
pub struct Source {
    /// The path from the root, with `/` separators (`src/lib.rs`).
    pub path: String,
    /// The file's text.
    pub text: String,
}

/// A place allowed to break some rules, and why.
#[derive(Clone, Copy, Debug)]
pub struct Allowed {
    /// A file (`src/theme.rs`), or every file of a folder when it ends with `/`.
    pub path: &'static str,
    /// The rules it may break.
    pub rules: &'static [Rule],
    /// Why: a report lists an allowance without one as a fault.
    pub reason: &'static str,
}

impl Allowed {
    fn covers(&self, finding: &Finding) -> bool {
        let path_matches =
            if self.path.ends_with('/') { finding.path.starts_with(self.path) } else { finding.path == self.path };
        path_matches && self.rules.contains(&finding.rule)
    }
}

/// A place that breaks a rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// The file, as in [`Source::path`].
    pub path: String,
    /// The line, from 1.
    pub line: usize,
    /// The rule it breaks.
    pub rule: Rule,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.path, self.line, self.rule.hint())
    }
}

/// What [`check`] found.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// The places breaking a rule that no allowance covers.
    pub findings: Vec<Finding>,
    /// Allowances that cover nothing (left behind after a clean-up) or give no reason.
    pub stale: Vec<Allowed>,
}

impl Report {
    /// Whether nothing breaks a rule and every allowance is used and explained.
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty() && self.stale.is_empty()
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for finding in &self.findings {
            writeln!(f, "  {finding}")?;
        }
        for allowed in &self.stale {
            let why = if allowed.reason.trim().is_empty() { "gives no reason" } else { "covers nothing" };
            writeln!(f, "  allowance for {} {why}", allowed.path)?;
        }
        Ok(())
    }
}

/// Every `.rs` file under each of `folders` (paths from `root`), sorted by path.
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

/// The places in `sources` breaking a rule that `allowed` does not cover, and the allowances
/// that cover nothing or give no reason.
pub fn check(sources: &[Source], allowed: &[Allowed]) -> Report {
    let mut used = vec![false; allowed.len()];
    let mut report = Report::default();
    for finding in sources.iter().flat_map(findings) {
        match allowed.iter().position(|allowance| allowance.covers(&finding)) {
            Some(index) => used[index] = true,
            None => report.findings.push(finding),
        }
    }
    report.stale = allowed
        .iter()
        .zip(used)
        .filter(|(allowance, used)| !used || allowance.reason.trim().is_empty())
        .map(|(allowance, _)| *allowance)
        .collect();
    report
}

/// Every place in `source` breaking a rule, allowed or not; nothing for test code.
pub fn findings(source: &Source) -> Vec<Finding> {
    if is_test_file(&source.path) {
        return Vec::new();
    }
    let code = scan::code_only(&source.text);
    let tests = scan::test_modules(&code);
    let mut found: Vec<Finding> = Rule::ALL
        .iter()
        .flat_map(|rule| places(&code, *rule).into_iter().map(move |at| (*rule, at)))
        .filter(|(_, at)| !tests.iter().any(|(start, end)| (*start..*end).contains(at)))
        .map(|(rule, at)| Finding { path: source.path.clone(), line: scan::line_of(&code, at), rule })
        .collect();
    found.sort_by_key(|finding| (finding.line, finding.rule as u8));
    found.dedup();
    found
}

/// Whether `path` is a file of tests only.
fn is_test_file(path: &str) -> bool {
    let mut parts = path.split('/');
    let file = parts.next_back().unwrap_or("");
    file == "tests.rs" || file == "testing.rs" || parts.any(|part| part == "tests")
}

/// What a rule looks for: a name, and whether only a number in its brackets breaks it.
struct Pattern {
    name: &'static str,
    needs_number: bool,
}

const fn any(name: &'static str) -> Pattern {
    Pattern { name, needs_number: false }
}

const fn number(name: &'static str) -> Pattern {
    Pattern { name, needs_number: true }
}

const COLOUR: [Pattern; 4] = [any("Color32::from_"), any("Rgba::from_"), any("Hsva::new"), any("Hsva {")];
const SPACE: [Pattern; 1] = [number("add_space(")];
const MARGIN: [Pattern; 4] = [number("Margin::"), number("Margin {"), number("inner_margin("), number("outer_margin(")];
const RADIUS: [Pattern; 3] = [number("corner_radius("), number("CornerRadius::"), number("CornerRadius {")];
const TEXT_SIZE: [Pattern; 1] = [number(".size(")];
const FONT: [Pattern; 3] = [number("FontId::new("), number("FontId::proportional("), number("FontId::monospace(")];
const RAW_BUTTON: [Pattern; 5] = [
    any("Button::new("),
    any("Button::image("),
    any("Button::image_and_text("),
    any("Button::opt_image_and_text("),
    any("Button::selectable("),
];
const RAW_FRAME: [Pattern; 3] = [any("Frame::new("), any("Frame::default("), any("Frame::none(")];
const RAW_COLLAPSING_HEADER: [Pattern; 1] = [any("CollapsingHeader::new(")];
const RAW_COMBO_BOX: [Pattern; 3] =
    [any("ComboBox::from_id_salt("), any("ComboBox::from_label("), any("ComboBox::new(")];

fn patterns(rule: Rule) -> &'static [Pattern] {
    match rule {
        Rule::Colour => &COLOUR,
        Rule::Space => &SPACE,
        Rule::Margin => &MARGIN,
        Rule::Radius => &RADIUS,
        Rule::TextSize => &TEXT_SIZE,
        Rule::Font => &FONT,
        Rule::RawButton => &RAW_BUTTON,
        Rule::RawFrame => &RAW_FRAME,
        Rule::RawComboBox => &RAW_COMBO_BOX,
        Rule::RawComboOption => &[],
        Rule::RawCollapsingHeader => &RAW_COLLAPSING_HEADER,
    }
}

/// Where in `code` the rule is broken: the byte at which each place starts.
fn places(code: &str, rule: Rule) -> Vec<usize> {
    let mut found: Vec<usize> = patterns(rule).iter().flat_map(|pattern| matches(code, pattern)).collect();
    match rule {
        Rule::Colour => found.extend(named_colours(code)),
        Rule::RawComboOption => found.extend(combo_selectables(code)),
        _ => {}
    }
    found
}

const SELECTABLES: [Pattern; 2] = [any("selectable_value("), any("selectable_label(")];

/// The starts of native selectables ([`SELECTABLES`]) inside the list of a
/// `combo_box(…)`: the closure given to the `show_ui` its call chain ends in.
fn combo_selectables(code: &str) -> Vec<usize> {
    let call = any("combo_box(");
    matches(code, &call)
        .into_iter()
        .filter_map(|at| show_ui_closure(code, at + call.name.len()))
        .flat_map(|(start, end)| {
            SELECTABLES.iter().flat_map(move |pattern| {
                matches(&code[start..end], pattern).into_iter().map(move |offset| start + offset)
            })
        })
        .collect()
}

/// The byte range of the arguments of the `show_ui` that a call chain ends in, the chain
/// starting with the call whose arguments open right before `from`; none when it ends without
/// one.
fn show_ui_closure(code: &str, from: usize) -> Option<(usize, usize)> {
    let bytes = code.as_bytes();
    let mut at = from - 1 + arguments(code, from).len();
    loop {
        let rest = &code[at..];
        let dot = at + rest.len() - rest.trim_start().len();
        if bytes.get(dot) != Some(&b'.') {
            return None;
        }
        let name_end =
            bytes[dot + 1..].iter().position(|byte| !scan::is_ident(*byte)).map_or(bytes.len(), |n| dot + 1 + n);
        let args = arguments(code, name_end);
        if args.is_empty() {
            return None;
        }
        let open = name_end + (code[name_end..].len() - code[name_end..].trim_start().len());
        if &code[dot + 1..name_end] == "show_ui" {
            return Some((open, open + args.len()));
        }
        at = open + args.len();
    }
}

/// The starts of `pattern`'s name in `code` as a whole word, with a number in the brackets
/// after it when the pattern needs one.
fn matches(code: &str, pattern: &Pattern) -> Vec<usize> {
    let bytes = code.as_bytes();
    let word_start = pattern.name.as_bytes().first().is_some_and(|byte| scan::is_ident(*byte));
    code.match_indices(pattern.name)
        .map(|(at, _)| at)
        .filter(|at| !(word_start && *at > 0 && scan::is_ident(bytes[at - 1])))
        .filter(|at| !pattern.needs_number || scan::has_number(arguments(code, at + pattern.name.len())))
        .collect()
}

/// The text of the brackets that open at or right after `from` (a call's arguments, or a
/// struct's fields), up to their closing bracket; empty when none opens there.
fn arguments(code: &str, from: usize) -> &str {
    let bytes = code.as_bytes();
    let is_open = |at: &usize| matches!(bytes[*at], b'(' | b'{');
    let open = if from > 0 && is_open(&(from - 1)) {
        Some(from - 1)
    } else {
        bytes[from..]
            .iter()
            .position(|byte| !(scan::is_ident(*byte) || byte.is_ascii_whitespace()))
            .map(|offset| from + offset)
            .filter(is_open)
    };
    let Some(open) = open else { return "" };
    let (left, right) = if bytes[open] == b'(' { (b'(', b')') } else { (b'{', b'}') };
    &code[open..scan::matching(bytes, open, left, right)]
}

/// The starts of named colours (`Color32::RED`), `TRANSPARENT` and `PLACEHOLDER` aside.
fn named_colours(code: &str) -> Vec<usize> {
    code.match_indices("Color32::")
        .filter(|(at, name)| {
            let rest = &code[at + name.len()..];
            let constant: String = rest.chars().take_while(|c| c.is_ascii_uppercase() || *c == '_').collect();
            let whole = rest[constant.len()..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
            !constant.is_empty() && whole && !matches!(constant.as_str(), "TRANSPARENT" | "PLACEHOLDER")
        })
        .map(|(at, _)| at)
        .collect()
}
