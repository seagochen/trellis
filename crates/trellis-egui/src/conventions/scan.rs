//! Reading a Rust source as code: string and character literals blanked, comments removed,
//! test modules skipped, and the argument of a call taken whole across lines.

/// `text` with the contents of string literals, character literals and comments replaced by
/// spaces; line breaks stay where they were, so a byte's line is the same in both.
pub fn code_only(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let end = literal_or_comment_end(bytes, at);
        if end > at {
            blank(&bytes[at..end], &mut out);
            at = end;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Spaces for `piece`, keeping its line breaks; the quotes of a string stay, so `"…"` reads
/// as an (empty) expression.
fn blank(piece: &[u8], out: &mut Vec<u8>) {
    let quoted = piece.first() == Some(&b'"') || piece.first() == Some(&b'r');
    for (index, byte) in piece.iter().enumerate() {
        let edge = index == 0 || index + 1 == piece.len();
        out.push(match byte {
            b'\n' => b'\n',
            b'"' if quoted && edge => b'"',
            _ => b' ',
        });
    }
}

/// Where the literal or comment starting at `at` ends (one past it), or `at` when none starts
/// there.
fn literal_or_comment_end(bytes: &[u8], at: usize) -> usize {
    let next = bytes.get(at + 1).copied();
    match (bytes[at], next) {
        (b'/', Some(b'/')) => line_end(bytes, at),
        (b'/', Some(b'*')) => block_comment_end(bytes, at),
        (b'"', _) => string_end(bytes, at + 1),
        (b'r', Some(b'"' | b'#')) if !ident_before(bytes, at) => raw_string_end(bytes, at),
        (b'b', Some(b'"')) if !ident_before(bytes, at) => string_end(bytes, at + 2),
        (b'\'', _) => char_end(bytes, at),
        _ => at,
    }
}

/// Whether the byte before `at` is part of an identifier (or a number).
fn ident_before(bytes: &[u8], at: usize) -> bool {
    at > 0 && is_ident(bytes[at - 1])
}

/// Whether `byte` can be part of an identifier.
pub fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn line_end(bytes: &[u8], at: usize) -> usize {
    bytes[at..].iter().position(|byte| *byte == b'\n').map_or(bytes.len(), |offset| at + offset)
}

fn block_comment_end(bytes: &[u8], at: usize) -> usize {
    let mut depth = 0usize;
    let mut index = at;
    while index + 1 < bytes.len() {
        match (bytes[index], bytes[index + 1]) {
            (b'/', b'*') => {
                depth += 1;
                index += 2;
            }
            (b'*', b'/') => {
                depth = depth.saturating_sub(1);
                index += 2;
                if depth == 0 {
                    return index;
                }
            }
            _ => index += 1,
        }
    }
    bytes.len()
}

/// One past the closing quote of a string whose contents start at `from`.
fn string_end(bytes: &[u8], from: usize) -> usize {
    let mut index = from;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'"' => return index + 1,
            _ => index += 1,
        }
    }
    bytes.len()
}

/// One past a raw string `r#"…"#` starting at `at` (the `r`), or `at` when the `r` starts no
/// raw string (`r#ident`).
fn raw_string_end(bytes: &[u8], at: usize) -> usize {
    let hashes = bytes[at + 1..].iter().take_while(|byte| **byte == b'#').count();
    let open = at + 1 + hashes;
    if bytes.get(open) != Some(&b'"') {
        return at;
    }
    let mut index = open + 1;
    while index < bytes.len() {
        if bytes[index] == b'"'
            && bytes[index + 1..].iter().take(hashes).filter(|byte| **byte == b'#').count() == hashes
        {
            return index + 1 + hashes;
        }
        index += 1;
    }
    bytes.len()
}

/// One past a character literal starting at `at`, or `at` for a lifetime or label (`'a`).
fn char_end(bytes: &[u8], at: usize) -> usize {
    if bytes.get(at + 1) == Some(&b'\\') {
        return bytes[at + 2..].iter().position(|byte| *byte == b'\'').map_or(at, |offset| at + 3 + offset);
    }
    let width = bytes.get(at + 1).map_or(1, |byte| utf8_width(*byte));
    if bytes.get(at + 1 + width) == Some(&b'\'') { at + 2 + width } else { at }
}

fn utf8_width(first: u8) -> usize {
    match first {
        0xF0.. => 4,
        0xE0.. => 3,
        0xC0.. => 2,
        _ => 1,
    }
}

/// The byte ranges of `code` (as from [`code_only`]) that are test modules: a
/// `#[cfg(test)]` followed by `mod name { … }`, to the closing brace.
pub fn test_modules(code: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut from = 0;
    while let Some(offset) = code[from..].find("#[cfg(test)]") {
        let start = from + offset;
        let after = start + "#[cfg(test)]".len();
        let rest = code[after..].trim_start();
        let item = code.len() - rest.len();
        let is_mod = rest.strip_prefix("mod ").is_some_and(|tail| {
            let name_end = tail.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(tail.len());
            tail[name_end..].trim_start().starts_with('{')
        });
        if is_mod && let Some(open) = code[item..].find('{') {
            let end = matching(code.as_bytes(), item + open, b'{', b'}');
            ranges.push((start, end));
            from = end;
        } else {
            from = after;
        }
    }
    ranges
}

/// One past the bracket that closes the one at `open`, or the end of `bytes`.
pub fn matching(bytes: &[u8], open: usize, left: u8, right: u8) -> usize {
    let mut depth = 0usize;
    for (index, byte) in bytes.iter().enumerate().skip(open) {
        if *byte == left {
            depth += 1;
        } else if *byte == right {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return index + 1;
            }
        }
    }
    bytes.len()
}

/// Whether `body`, the inside of a block's braces, is one expression: something, with no `;`
/// or `let` at its own level (a statement), whatever is in its brackets.
pub fn one_expression(body: &str) -> bool {
    let body = body.trim();
    let mut depth = 0usize;
    for byte in body.bytes() {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b';' if depth == 0 => return false,
            _ => {}
        }
    }
    !body.is_empty() && !body.starts_with("let ")
}

/// Whether `piece` holds a number literal that is a size: not zero (`0`, `0.0`, `0_f32`…),
/// and not a factor of a product or quotient (`width / 2.0`, `SPACE_S * 2.0`), which scales
/// a size rather than giving one. A digit after an identifier or a `.` (`v2`, `pair.0`) is no
/// literal.
pub fn has_number(piece: &str) -> bool {
    let bytes = piece.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let starts =
            bytes[index].is_ascii_digit() && (index == 0 || !(is_ident(bytes[index - 1]) || bytes[index - 1] == b'.'));
        if !starts {
            index += 1;
            continue;
        }
        let end = bytes[index..]
            .iter()
            .position(|byte| !(is_ident(*byte) || *byte == b'.'))
            .map_or(bytes.len(), |offset| index + offset);
        if !is_zero(&piece[index..end]) && !is_factor(bytes, index, end) {
            return true;
        }
        index = end;
    }
    false
}

/// Whether the literal at `start..end` is multiplied or divided (or divides).
fn is_factor(bytes: &[u8], start: usize, end: usize) -> bool {
    let before = bytes[..start].iter().rev().find(|byte| !byte.is_ascii_whitespace());
    let after = bytes[end..].iter().find(|byte| !byte.is_ascii_whitespace());
    matches!(before, Some(b'*' | b'/')) || matches!(after, Some(b'*' | b'/'))
}

/// Whether a number literal is zero, whatever its spelling or suffix.
fn is_zero(literal: &str) -> bool {
    let digits = literal.split(['f', 'u', 'i']).next().unwrap_or(literal);
    digits.chars().all(|c| c == '0' || c == '.' || c == '_')
}

/// The line (from 1) of byte `at` in `text`.
pub fn line_of(text: &str, at: usize) -> usize {
    text.as_bytes()[..at].iter().filter(|byte| **byte == b'\n').count() + 1
}

/// The text of the brackets that open at or right after `from` (a call's arguments, or a
/// struct's fields), up to their closing bracket; empty when none opens there.
pub fn arguments(code: &str, from: usize) -> &str {
    let bytes = code.as_bytes();
    let is_open = |at: &usize| matches!(bytes[*at], b'(' | b'{');
    let open = if from > 0 && is_open(&(from - 1)) {
        Some(from - 1)
    } else {
        bytes[from..]
            .iter()
            .position(|byte| !(is_ident(*byte) || byte.is_ascii_whitespace()))
            .map(|offset| from + offset)
            .filter(is_open)
    };
    let Some(open) = open else { return "" };
    let (left, right) = if bytes[open] == b'(' { (b'(', b')') } else { (b'{', b'}') };
    &code[open..matching(bytes, open, left, right)]
}

/// Argument `index` (from 0) of `brackets`, a call's arguments with their brackets (as from
/// [`arguments`]), split at the commas between them; empty when there are fewer.
pub fn argument(brackets: &str, index: usize) -> &str {
    let inner = brackets.get(1..brackets.len().saturating_sub(1)).unwrap_or("");
    let mut depth = 0usize;
    let mut start = 0;
    let mut found = 0;
    for (at, byte) in inner.bytes().enumerate() {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                if found == index {
                    return &inner[start..at];
                }
                found += 1;
                start = at + 1;
            }
            _ => {}
        }
    }
    if found == index { &inner[start..] } else { "" }
}

/// The value assigned right after a field's name ending at `from` (past a part of it, `.x`):
/// what follows `=`, `+=` or `-=`, up to the end of the statement or of the brackets it is in;
/// none when the field is not assigned there (read, compared, or scaled with `*=` or `/=`).
pub fn assigned_value(code: &str, from: usize) -> Option<&str> {
    let mut rest = &code[from..];
    if let Some(part) = rest.strip_prefix('.') {
        rest = part.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
    }
    let rest = rest.trim_start();
    let value =
        ["=", "+=", "-="].iter().find_map(|op| rest.strip_prefix(op)).filter(|value| !value.starts_with('='))?;
    let bytes = value.as_bytes();
    let mut depth = 0usize;
    for (at, byte) in bytes.iter().enumerate() {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' if depth == 0 => return Some(&value[..at]),
            b')' | b']' | b'}' => depth -= 1,
            b';' | b',' if depth == 0 => return Some(&value[..at]),
            _ => {}
        }
    }
    Some(value)
}

/// What starts an allowance comment.
const ALLOW: &str = "// conventions: allow ";

/// A `// conventions: allow <rule>: <reason>` comment: its line, the line it covers (its own
/// when it follows code, else the next line with code), its rule and reason, and whether a
/// finding used it.
#[derive(Debug)]
pub struct Allowance {
    pub line: usize,
    pub covers: usize,
    pub rule: String,
    pub reason: String,
    pub used: bool,
}

impl Allowance {
    /// Whether it allows `rule` broken on `line`.
    pub fn covers(&self, rule: &str, line: usize) -> bool {
        self.covers == line && self.rule == rule
    }
}

/// The allowance comments of `text`: line comments only, not doc comments, text quoting one
/// after another comment, or a string holding one.
pub fn allowances(text: &str) -> Vec<Allowance> {
    let lines: Vec<&str> = text.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let at = line
                .find(ALLOW)
                .filter(|at| !line[..*at].contains("//") && line[..*at].matches('"').count() % 2 == 0)?;
            let (rule, reason) = line[at + ALLOW.len()..].split_once(':').unwrap_or((&line[at + ALLOW.len()..], ""));
            let own_line = line[..at].trim().is_empty();
            let covers = if own_line { next_code_line(&lines, index + 1) } else { index + 1 };
            Some(Allowance {
                line: index + 1,
                covers,
                rule: rule.trim().to_owned(),
                reason: reason.trim().to_owned(),
                used: false,
            })
        })
        .collect()
}

/// The line (from 1) of the first line from `from` (an index) that is neither blank nor only
/// a comment or attribute.
fn next_code_line(lines: &[&str], from: usize) -> usize {
    lines[from.min(lines.len())..]
        .iter()
        .position(|line| {
            let line = line.trim();
            !(line.is_empty() || line.starts_with("//") || line.starts_with("#["))
        })
        .map_or(lines.len(), |offset| from + offset + 1)
}
