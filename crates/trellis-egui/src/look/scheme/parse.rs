//! A colour scheme's text read into its tables: a strict subset of TOML, read line by line.
//!
//! What it takes: `version = 1` before any table, `[colour.<name>]` and `[slot.<name>]`
//! headers, `key = "string"` pairs, `#` comments and blank lines. Anything else (arrays,
//! inline tables, multi-line or literal strings, escapes, dotted keys, numbers past the
//! version, a key or table given twice) is an error naming its line; every error is kept,
//! not only the first.

use egui::Color32;

use super::super::Theme;
use super::{SchemeError, Usage};

/// The longest name a colour may have.
pub(super) const NAME_MAX: usize = 48;

/// What a table declares: a colour of the program's own, or one of the palette's slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// `[colour.<name>]`.
    Colour,
    /// `[slot.<name>]`.
    Slot,
}

/// One table as written: its name, the line of its header, its use (a colour's), its note,
/// and its value in each of [`Theme::ALL`], where given.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Table {
    /// A colour or a slot.
    pub kind: Kind,
    /// Its name after `colour.` or `slot.`.
    pub name: String,
    /// The line of its header, from 1.
    pub line: usize,
    /// Its `use`.
    pub usage: Option<Usage>,
    /// Its `about`.
    pub about: Option<String>,
    /// Its value in each theme of [`Theme::ALL`], in that order.
    pub values: [Option<Color32>; 6],
}

impl Table {
    /// How it is named in errors: `brand`, or `slot.accent` for a slot.
    pub fn label(&self) -> String {
        match self.kind {
            Kind::Colour => self.name.clone(),
            Kind::Slot => format!("slot.{}", self.name),
        }
    }
}

/// What the reader has seen so far.
#[derive(Default)]
struct Reader {
    /// The version's line, once read.
    version: Option<usize>,
    /// The tables, the last one being filled.
    tables: Vec<Table>,
    /// Every key the last table was given, to find one given twice.
    keys: Vec<String>,
    /// Whether the lines now read belong to a table that was not taken (an unknown or
    /// repeated header): its keys are skipped, the header's error already said.
    skipping: bool,
    /// Every error found.
    errors: Vec<SchemeError>,
}

/// The tables of `source` and every error found reading them.
pub(super) fn read(source: &str) -> (Vec<Table>, Vec<SchemeError>) {
    let mut reader = Reader::default();
    for (index, raw) in source.lines().enumerate() {
        let line = index + 1;
        let text = raw.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        if text.starts_with('[') {
            reader.header(line, text);
        } else {
            reader.pair(line, text);
        }
    }
    if reader.version.is_none() {
        reader.errors.push(SchemeError::NoVersion);
    }
    (reader.tables, reader.errors)
}

/// `rest` once past a closing bracket or string: nothing, or a comment.
fn ends_clean(rest: &str) -> bool {
    let rest = rest.trim();
    rest.is_empty() || rest.starts_with('#')
}

/// Whether `name` is a colour's or slot's name: a lowercase letter, then lowercase letters,
/// digits and hyphens, at most [`NAME_MAX`] long.
pub(super) fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && name.len() <= NAME_MAX
}

impl Reader {
    /// A `[kind.name]` header on `line`.
    fn header(&mut self, line: usize, text: &str) {
        self.skipping = true;
        self.keys.clear();
        let Some((inside, rest)) = text.strip_prefix('[').and_then(|text| text.split_once(']')) else {
            return self.errors.push(SchemeError::Syntax { line, what: "a header without its closing ]" });
        };
        if !ends_clean(rest) || inside.starts_with('[') {
            return self
                .errors
                .push(SchemeError::Syntax { line, what: "only [colour.<name>] and [slot.<name>] headers" });
        }
        let kind = match inside.trim().split_once('.') {
            Some(("colour", name)) => (Kind::Colour, name),
            Some(("slot", name)) => (Kind::Slot, name),
            _ => return self.errors.push(SchemeError::UnknownTable { line, table: inside.trim().to_string() }),
        };
        self.open(line, kind);
    }

    /// Open a table of `kind` named `name`, its header on `line`.
    fn open(&mut self, line: usize, (kind, name): (Kind, &str)) {
        let name = name.trim().to_string();
        if kind == Kind::Slot && super::slots::Slot::named(&name).is_none() {
            return self.errors.push(SchemeError::UnknownSlot { line, slot: name });
        }
        if kind == Kind::Colour && !is_name(&name) {
            return self.errors.push(SchemeError::BadName { line, colour: name });
        }
        let table = Table { kind, name, line, usage: None, about: None, values: [None; 6] };
        if self.tables.iter().any(|other| other.kind == kind && other.name == table.name) {
            return self.errors.push(SchemeError::Duplicate { line, colour: table.label(), key: None });
        }
        self.tables.push(table);
        self.skipping = false;
    }

    /// A `key = value` pair on `line`.
    fn pair(&mut self, line: usize, text: &str) {
        let Some((key, value)) = text.split_once('=') else {
            return self
                .errors
                .push(SchemeError::Syntax { line, what: "a line that is neither a header nor key = value" });
        };
        let key = key.trim();
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return self.errors.push(SchemeError::Syntax { line, what: "a key of letters, digits and hyphens" });
        }
        if self.tables.is_empty() && !self.skipping {
            return self.version(line, key, value);
        }
        if self.skipping {
            return;
        }
        let Some(table) = self.tables.last().map(Table::label) else { return };
        if self.keys.iter().any(|seen| seen == key) {
            return self.errors.push(SchemeError::Duplicate { line, colour: table, key: Some(key.to_string()) });
        }
        self.keys.push(key.to_string());
        match string(value) {
            Ok(value) => self.value(line, key, value),
            Err(what) => self.errors.push(SchemeError::Syntax { line, what }),
        }
    }

    /// The pair `key = value` before any table: only `version = 1`.
    fn version(&mut self, line: usize, key: &str, value: &str) {
        if key != "version" {
            return self.errors.push(SchemeError::UnknownKey { line, table: String::new(), key: key.to_string() });
        }
        if self.version.replace(line).is_some() {
            return self.errors.push(SchemeError::Duplicate {
                line,
                colour: String::new(),
                key: Some(key.to_string()),
            });
        }
        let found = value.split('#').next().unwrap_or_default().trim();
        if found != "1" {
            self.errors.push(SchemeError::Version { line, found: found.to_string() });
        }
    }

    /// The string `value` of `key` in the last table, on `line`.
    fn value(&mut self, line: usize, key: &str, value: &str) {
        let Some(table) = self.tables.last_mut() else { return };
        let theme = Theme::ALL.iter().position(|theme| theme.name() == key);
        let error = match (key, theme, table.kind) {
            (_, Some(index), _) => match hex(value) {
                Some(colour) => {
                    table.values[index] = Some(colour);
                    None
                }
                None => Some(SchemeError::BadValue {
                    line,
                    colour: table.label(),
                    theme: Theme::ALL.get(index).copied(),
                    value: value.to_string(),
                }),
            },
            ("use", None, Kind::Colour) => match Usage::named(value) {
                Some(usage) => {
                    table.usage = Some(usage);
                    None
                }
                None => Some(SchemeError::UnknownUse { line, colour: table.label(), found: value.to_string() }),
            },
            ("about", None, _) => {
                table.about = Some(value.to_string());
                None
            }
            _ => Some(SchemeError::UnknownKey { line, table: table.label(), key: key.to_string() }),
        };
        self.errors.extend(error);
    }
}

/// The text of a basic string written as `value` (its quotes, then nothing or a comment):
/// no escapes, on one line.
fn string(value: &str) -> Result<&str, &'static str> {
    let Some(inside) = value.trim().strip_prefix('"') else {
        return Err("a value in double quotes");
    };
    let Some((text, rest)) = inside.split_once('"') else {
        return Err("a string without its closing quote");
    };
    if text.contains('\\') {
        return Err("a string with an escape: escapes are not read");
    }
    if !ends_clean(rest) {
        return Err("something after the string that is not a comment");
    }
    Ok(text)
}

/// The colour written `#RRGGBB`: opaque, six hexadecimal digits.
fn hex(text: &str) -> Option<Color32> {
    let digits =
        text.strip_prefix('#').filter(|digits| digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()))?;
    let channel = |at: usize| digits.get(at..at + 2).and_then(|pair| u8::from_str_radix(pair, 16).ok());
    Some(Color32::from_rgb(channel(0)?, channel(2)?, channel(4)?))
}
