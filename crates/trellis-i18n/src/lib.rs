//! The words a program shows, in eight languages: a Fluent file per language, looked
//! up by message id. English is the source and the fallback: a message a language lacks (or
//! cannot format with the arguments given) shows in English, never as its id.
//!
//! One language is in effect for the whole process ([`set_language`], [`language`]): two
//! programs in one window (an editor embedded in another) never show two languages. It is the
//! only copy of that state: a program reads and sets it here. Until the user
//! chooses, a program follows the system's locale ([`system_language`],
//! [`language_or_system`]). Each program, or each crate with words of its own, keeps its
//! messages in a [`Catalog`] and looks them up there. The messages themselves stay in the
//! program; this crate is the mechanism.
//!
//! An interface is laid out for English: [`Catalog::fitted`] shows a language's text,
//! else its `.short` attribute, else English, whichever first fits English's room.
//!
//! [`testing`] has the checks every program runs on its files: each language has exactly
//! English's messages ([`testing::same_messages`]) naming English's variables
//! ([`testing::same_variables`]), and terms a glossary retired stay out
//! ([`testing::no_retired_terms`]).
//!
//! The `test-isolation` feature is for test binaries: every thread keeps a language of its own
//! (so tests switching it in parallel do not meet), starting in the language
//! `TRELLIS_TEST_LANGUAGE` names, which is also what [`system_language`] answers.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::RwLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};

/// The Fluent crate catalogs are made with, so a program formatting with its types has
/// the same version.
pub use fluent_bundle;

/// A language Trellis speaks: one row of [`LANGS`].
struct Language {
    /// Its code, the name of its Fluent file.
    code: &'static str,
    /// Its name in its own words.
    name: &'static str,
    /// The primary subtag of the system locales it serves (`pt` for `pt-PT` too); the first
    /// row with a subtag serves it, but for the region rule of [`language_for`].
    primary: &'static str,
}

/// Every language, in the order a list to choose from shows them, English first: a language
/// is a row here.
const LANGS: &[Language] = &[
    Language { code: "en", name: "English", primary: "en" },
    Language { code: "zh-Hans", name: "简体中文", primary: "zh" },
    Language { code: "zh-Hant-TW", name: "繁體中文", primary: "zh" },
    Language { code: "pt-BR", name: "Português (Brasil)", primary: "pt" },
    Language { code: "es", name: "Español", primary: "es" },
    Language { code: "ja", name: "日本語", primary: "ja" },
    Language { code: "ko", name: "한국어", primary: "ko" },
    Language { code: "fr", name: "Français", primary: "fr" },
];

/// The code of Chinese in traditional characters, which [`language_for`] chooses by region.
const TRADITIONAL_CHINESE: &str = "zh-Hant-TW";

/// The codes of [`LANGS`], in its order.
const CODES: [&str; LANGS.len()] = {
    let mut codes = [""; LANGS.len()];
    let mut at = 0;
    while at < LANGS.len() {
        codes[at] = LANGS[at].code;
        at += 1;
    }
    codes
};

/// The languages, by their code.
pub const LANGUAGES: &[&str] = &CODES;

/// The row of language `code`, if it is one.
fn row(code: &str) -> Option<&'static Language> {
    LANGS.iter().find(|language| language.code == code)
}

/// Each language's name in its own words, for a list to choose from; empty for a code
/// not among [`LANGUAGES`].
pub fn language_name(code: &str) -> &'static str {
    row(code).map_or("", |language| language.name)
}

/// The language of [`LANGUAGES`] for the system's locale (a BCP 47 tag such as `zh-TW`,
/// `pt-PT`, `ja-JP`, `_` separators too): Traditional Chinese for Taiwan, Hong Kong, Macau
/// and `Hant`, English for a language not among them. What a program shows until the user
/// chooses one.
pub fn language_for(locale: &str) -> &'static str {
    let locale = locale.replace('_', "-").to_lowercase();
    let mut parts = locale.split('-');
    let primary = parts.next().unwrap_or_default();
    if primary == "zh" && parts.any(|part| matches!(part, "tw" | "hk" | "mo" | "hant")) {
        return TRADITIONAL_CHINESE;
    }
    LANGS.iter().find(|language| language.primary == primary).map_or("en", |language| language.code)
}

/// The language the process starts in: English, or with the `test-isolation` feature the
/// language `TRELLIS_TEST_LANGUAGE` names (a test binary's expected texts are written in it).
fn start() -> &'static str {
    #[cfg(feature = "test-isolation")]
    if let Some(code) = std::env::var("TRELLIS_TEST_LANGUAGE").ok().as_deref().and_then(known) {
        return code;
    }
    "en"
}

/// The language in effect for the process; none until set, which is [`start`]. Its critical
/// sections only copy a value in or out, so a panic never poisons it; were it poisoned, reads
/// fall back to [`start`] and writes are dropped.
static CURRENT: RwLock<Option<&str>> = RwLock::new(None);

thread_local! {
    /// A language this thread uses instead ([`set_thread_language`]): for tests that run
    /// in parallel threads and each expect one language.
    static THREAD: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// The code of [`LANGUAGES`] that `code` is, if it is one.
fn known(code: &str) -> Option<&'static str> {
    row(code).map(|language| language.code)
}

/// Every language of [`LANGUAGES`] with its own name ([`language_name`]), for a list to
/// choose from.
pub fn languages() -> impl Iterator<Item = (&'static str, &'static str)> {
    LANGS.iter().map(|language| (language.code, language.name))
}

/// The language in effect: this thread's own when one was set, else the process's.
pub fn language() -> &'static str {
    THREAD.with(Cell::get).unwrap_or_else(|| CURRENT.read().ok().and_then(|current| *current).unwrap_or_else(start))
}

/// Use language `code` in the whole process (one of [`LANGUAGES`]; an unknown one keeps
/// the current language). A thread with a language of its own ([`set_thread_language`])
/// changes only its own; with the `test-isolation` feature every thread does, so tests
/// that switch the language in parallel never change the texts another expects.
pub fn set_language(code: &str) {
    let Some(known) = known(code) else { return };
    if cfg!(feature = "test-isolation") || THREAD.with(Cell::get).is_some() {
        THREAD.with(|thread| thread.set(Some(known)));
    } else if let Ok(mut current) = CURRENT.write() {
        *current = Some(known);
    }
}

/// Use language `code` in this thread alone, whatever the process uses; `None` follows the
/// process again. For tests that run in parallel threads: one that switches the language
/// does not change the texts another expects.
pub fn set_thread_language(code: Option<&str>) {
    THREAD.with(|thread| thread.set(code.and_then(known)));
}

/// The language of the system's locale ([`language_for`]): what a program shows until the
/// user chooses one. With the `test-isolation` feature it is the language the process
/// starts in, so tests do not depend on the machine running them.
pub fn system_language() -> &'static str {
    if cfg!(feature = "test-isolation") {
        return start();
    }
    language_for(&sys_locale::get_locale().unwrap_or_default())
}

/// The language a saved setting asks for: `saved` itself when it is one of [`LANGUAGES`],
/// else the system's ([`system_language`]): when nothing was saved, and when what was saved
/// is no language Trellis has (an older version's code, a hand-edited setting).
pub fn language_or_system(saved: &str) -> &'static str {
    known(saved).unwrap_or_else(system_language)
}

/// An argument of a message (`{ $name }`): a text or a number, which Fluent's plural rules
/// read. Anything Fluent converts makes one (`Arg::from(3)`, `"name".into()`).
pub type Arg<'a> = FluentValue<'a>;

/// `args` as Fluent's arguments; none when there are none.
fn fluent_args<'a>(args: &[(&'a str, Arg<'a>)]) -> Option<FluentArgs<'a>> {
    if args.is_empty() {
        return None;
    }
    let mut fluent = FluentArgs::new();
    for (name, value) in args {
        fluent.set(*name, value.clone());
    }
    Some(fluent)
}

/// A text chosen to fit the room English takes: what is shown, and the language's
/// full text, which hover text and the accessibility name carry.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    /// The text to show: the language's full text, its `.short`, or English.
    pub shown: String,
    /// The language's full text.
    pub full: String,
}

impl Fitted {
    /// Whether the shown text is not the full one (hover text should then show it).
    pub fn shortened(&self) -> bool {
        self.shown != self.full
    }
}

/// A message formatted in one language: its text, and whether it formatted cleanly.
#[derive(Clone, Debug, PartialEq)]
pub struct Formatted {
    /// The message's text, with whatever Fluent wrote in place of what was missing.
    pub text: String,
    /// Whether it formatted cleanly: every argument it names given.
    pub clean: bool,
}

impl Formatted {
    /// The text, when it formatted cleanly.
    fn clean_text(self) -> Option<String> {
        self.clean.then_some(self.text)
    }
}

/// One program's (or crate's) messages in every language it has.
pub struct Catalog {
    bundles: HashMap<&'static str, FluentBundle<FluentResource>>,
}

impl Catalog {
    /// Parse each `(code, Fluent source)` of `sources`. A file with a syntax error keeps
    /// the messages it could read ([`testing::same_messages`] fails on it), and a code that
    /// is not a language tag is left out; there are no Unicode isolation marks around
    /// arguments (an immediate-mode interface would show them).
    pub fn parse(sources: &[(&'static str, &'static str)]) -> Catalog {
        let bundles = sources
            .iter()
            .filter_map(|(code, source)| {
                let resource = FluentResource::try_new((*source).to_string()).unwrap_or_else(|(partial, _)| partial);
                let language = code.parse().ok()?;
                let mut bundle = FluentBundle::new_concurrent(vec![language]);
                bundle.set_use_isolating(false);
                let _ = bundle.add_resource(resource);
                Some((*code, bundle))
            })
            .collect();
        Catalog { bundles }
    }

    /// The bundle of language `code`, for a program that formats with Fluent's own types.
    pub fn bundle(&self, code: &str) -> Option<&FluentBundle<FluentResource>> {
        self.bundles.get(code)
    }

    /// Whether language `code` has message `id`.
    pub fn has_in(&self, code: &str, id: &str) -> bool {
        self.bundles.get(code).is_some_and(|bundle| bundle.has_message(id))
    }

    /// Message `id` in language `code` with `args`, and whether it formatted cleanly (every
    /// argument it names given); none when that language lacks it.
    pub fn format_in(&self, code: &str, id: &str, args: Option<&FluentArgs<'_>>) -> Option<Formatted> {
        self.format_part(code, id, None, args)
    }

    /// Attribute `attribute` of message `id` (`.short` under `id = …`) in language `code`
    /// with `args`, if it has it and it formats cleanly.
    pub fn attribute_in(&self, code: &str, id: &str, attribute: &str, args: &[(&str, Arg<'_>)]) -> Option<String> {
        self.format_part(code, id, Some(attribute), fluent_args(args).as_ref())?.clean_text()
    }

    /// Message `id`'s value, or its `attribute` when one is named, in language `code` with
    /// `args`, and whether it formatted cleanly; none when that language lacks it.
    fn format_part(
        &self,
        code: &str,
        id: &str,
        attribute: Option<&str>,
        args: Option<&FluentArgs<'_>>,
    ) -> Option<Formatted> {
        let bundle = self.bundles.get(code)?;
        let message = bundle.get_message(id)?;
        let pattern = match attribute {
            None => message.value()?,
            Some(attribute) => message.get_attribute(attribute)?.value(),
        };
        let mut errors = Vec::new();
        let text = bundle.format_pattern(pattern, args, &mut errors).into_owned();
        Some(Formatted { text, clean: errors.is_empty() })
    }

    /// Message `id` in language `code` with `args`, if that language has it and it formats
    /// cleanly (every argument it names given).
    pub fn text_in(&self, code: &str, id: &str, args: &[(&str, Arg<'_>)]) -> Option<String> {
        self.format_in(code, id, fluent_args(args).as_ref())?.clean_text()
    }

    /// Message `id` with `args` in the language in effect, else in English; none when
    /// neither has it formatting cleanly (the caller has words of its own then).
    pub fn find(&self, id: &str, args: &[(&str, Arg<'_>)]) -> Option<String> {
        self.text_in(language(), id, args).or_else(|| self.text_in("en", id, args))
    }

    /// Message `id` in the language in effect, else in English, else the id itself.
    pub fn text(&self, id: &str) -> String {
        self.text_with(id, &[])
    }

    /// [`Catalog::text`] with `args` by name.
    pub fn text_with(&self, id: &str, args: &[(&str, Arg<'_>)]) -> String {
        self.find(id, args).unwrap_or_else(|| id.to_string())
    }

    /// Message `id` as it fits the room its English text takes (an interface is laid
    /// out for English): the language's full text when it is no wider than English, else
    /// its `.short` when that is no wider, else the English text. `width` measures a text
    /// in the font it is shown in.
    pub fn fitted(&self, id: &str, args: &[(&str, Arg<'_>)], width: impl Fn(&str) -> f32) -> Fitted {
        let full = self.text_with(id, args);
        let english = self.text_in("en", id, args).unwrap_or_else(|| full.clone());
        let room = width(&english);
        let fits = |text: &str| width(text) <= room + f32::EPSILON * room.max(1.0);
        let shown = if fits(&full) {
            full.clone()
        } else {
            self.attribute_in(language(), id, "short", args).filter(|short| fits(short)).unwrap_or(english)
        };
        Fitted { shown, full }
    }
}

/// Checks a program runs on its own message files.
pub mod testing {
    use fluent_bundle::{FluentError, FluentResource, concurrent::FluentBundle};

    use crate::LANGUAGES;

    /// The message ids of a Fluent file, sorted; an error for a syntax error, or naming each
    /// message or term defined twice (a catalog keeps only the first).
    pub fn message_ids(source: &str) -> Result<Vec<String>, String> {
        let resource = FluentResource::try_new(source.to_string()).map_err(|(_, errors)| format!("{errors:?}"))?;
        let mut bundle: FluentBundle<FluentResource> = FluentBundle::new_concurrent(Vec::new());
        if let Err(errors) = bundle.add_resource(resource) {
            let twice: Vec<String> = errors
                .iter()
                .map(|error| match error {
                    FluentError::Overriding { kind, id } => format!("{kind} {id} is defined twice"),
                    other => other.to_string(),
                })
                .collect();
            return Err(twice.join("; "));
        }
        let mut ids: Vec<String> = messages(source).into_iter().map(|(id, _)| id).collect();
        ids.sort();
        Ok(ids)
    }

    /// Whether `sources` are one file for each of [`LANGUAGES`], in that order, every one
    /// reading without a syntax error and holding exactly English's messages; what is
    /// wrong otherwise.
    pub fn same_messages(sources: &[(&str, &str)]) -> Result<(), String> {
        let codes: Vec<&str> = sources.iter().map(|(code, _)| *code).collect();
        if codes != LANGUAGES {
            return Err(format!("the files are {codes:?}, not {LANGUAGES:?}"));
        }
        let english = message_ids(sources[0].1).map_err(|error| format!("en: {error}"))?;
        if english.is_empty() {
            return Err("English has no messages".into());
        }
        for (code, source) in sources {
            let ids = message_ids(source).map_err(|error| format!("{code}: {error}"))?;
            if ids != english {
                let missing: Vec<_> = english.iter().filter(|id| !ids.contains(id)).collect();
                let extra: Vec<_> = ids.iter().filter(|id| !english.contains(id)).collect();
                return Err(format!("{code}: missing {missing:?}, not in English {extra:?}"));
            }
        }
        Ok(())
    }

    /// Each message of a Fluent file, by id, with its whole text: the `id = …` line and the
    /// indented lines that follow it, blank lines between them included (its variants and
    /// attributes such as `.short`). Terms (`-term = …`) and comments are left out.
    pub fn messages(source: &str) -> Vec<(String, String)> {
        let mut messages: Vec<(String, String)> = Vec::new();
        let mut inside = false;
        for line in source.lines() {
            if line.starts_with(|first: char| first.is_ascii_alphabetic())
                && let Some((id, value)) = line.split_once('=')
            {
                messages.push((id.trim().to_string(), value.to_string()));
                inside = true;
                continue;
            }
            // A message runs to the next entry: a line starting with anything but a space or
            // the `}` that closes a placeable (a message, a term, a comment).
            let continues =
                line.trim().is_empty() || line.starts_with(|first: char| first.is_whitespace() || first == '}');
            inside &= continues;
            if inside
                && !line.trim().is_empty()
                && let Some((_, body)) = messages.last_mut()
            {
                body.push('\n');
                body.push_str(line);
            }
        }
        messages
    }

    /// The variables (`$name`) a message's placeables (`{ … }`) name, sorted and once each.
    /// A `$` in the text itself (`$maths$`) or in a string literal (`{"$"}`) is not one.
    pub fn variables(text: &str) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let mut depth = 0usize;
        let mut quoted = false;
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '"' if depth > 0 => quoted = !quoted,
                '\\' if quoted => {
                    chars.next();
                }
                _ if quoted => {}
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                '$' if depth > 0 => {
                    let mut name = String::new();
                    while let Some(&next) =
                        chars.peek().filter(|n| n.is_ascii_alphanumeric() || **n == '_' || **n == '-')
                    {
                        name.push(next);
                        chars.next();
                    }
                    if !name.is_empty() {
                        names.push(name);
                    }
                }
                _ => {}
            }
        }
        names.sort();
        names.dedup();
        names
    }

    /// Whether every translation of `sources` (English first) names exactly the variables
    /// the English message names: one dropped leaves a number or a name out of the
    /// sentence, one added is never given and the message falls back to English. What
    /// differs otherwise, one line each.
    pub fn same_variables(sources: &[(&str, &str)]) -> Result<(), String> {
        let Some(((_, english), translations)) = sources.split_first() else {
            return Err("no files".into());
        };
        let english: Vec<(String, Vec<String>)> =
            messages(english).into_iter().map(|(id, text)| (id, variables(&text))).collect();
        let mut wrong = Vec::new();
        for (code, source) in translations {
            let theirs = messages(source);
            for (id, names) in &english {
                if let Some((_, text)) = theirs.iter().find(|(their_id, _)| their_id == id) {
                    let their_names = variables(text);
                    if &their_names != names {
                        wrong.push(format!("{code} {id}: {their_names:?}, English {names:?}"));
                    }
                }
            }
        }
        if wrong.is_empty() { Ok(()) } else { Err(wrong.join("\n")) }
    }

    /// A term a program's glossary replaced, in one language, and the messages where the
    /// same letters mean something else and stay.
    pub struct Retired {
        /// The language's code.
        pub code: &'static str,
        /// The retired term, matched without regard to case.
        pub term: &'static str,
        /// The glossary's term in its place, for the failure message.
        pub instead: &'static str,
        /// Messages where the letters are not the retired term.
        pub except: &'static [&'static str],
    }

    /// Whether no message of `sources` uses a term of `retired` (outside its exceptions), its
    /// value or any attribute; each use found otherwise, and each term whose language has no
    /// file in `sources`, one line each.
    pub fn no_retired_terms(sources: &[(&str, &str)], retired: &[Retired]) -> Result<(), String> {
        let mut found = Vec::new();
        for term in retired {
            let Some((_, source)) = sources.iter().find(|(code, _)| *code == term.code) else {
                found.push(format!("{}: no file for the retired term “{}”", term.code, term.term));
                continue;
            };
            let lower = term.term.to_lowercase();
            for (id, text) in messages(source) {
                if !term.except.contains(&id.as_str()) && text.to_lowercase().contains(&lower) {
                    found.push(format!("{} {id}: “{}”, the glossary says “{}”", term.code, term.term, term.instead));
                }
            }
        }
        if found.is_empty() { Ok(()) } else { Err(found.join("\n")) }
    }

    #[cfg(test)]
    mod checks {
        use super::*;

        /// The same file for every language.
        fn everywhere(source: &'static str) -> Vec<(&'static str, &'static str)> {
            LANGUAGES.iter().map(|code| (*code, source)).collect()
        }

        #[test]
        fn an_attribute_after_a_blank_line_stays_with_its_message() {
            let source = "a = A\n\n    .short = BIN\n\n# A comment.\nb = B\n";
            assert_eq!(message_ids(source), Ok(vec!["a".to_string(), "b".to_string()]));
            assert_eq!(messages(source), [("a".into(), " A\n    .short = BIN".into()), ("b".into(), " B".into())]);
            let retired = [Retired { code: "en", term: "bin", instead: "trash", except: &[] }];
            let found = no_retired_terms(&[("en", source)], &retired).unwrap_err();
            assert!(found.starts_with("en a:"), "{found}");
        }

        #[test]
        fn a_retired_term_of_a_language_without_a_file_is_refused() {
            let retired = [Retired { code: "EN", term: "bin", instead: "trash", except: &[] }];
            let found = no_retired_terms(&[("en", "a = Bin\n")], &retired).unwrap_err();
            assert!(found.starts_with("EN: no file"), "{found}");
        }

        #[test]
        fn a_message_defined_twice_is_named_with_its_file() {
            let twice = message_ids("a = one\nb = B\na = two\n").unwrap_err();
            assert_eq!(twice, "message a is defined twice");
            let found = same_messages(&everywhere("a = one\na = two\n")).unwrap_err();
            assert!(found.starts_with("en: message a is defined twice"), "{found}");
            let mut sources = everywhere("a = one\n");
            sources[3].1 = "a = one\na = two\n";
            let found = same_messages(&sources).unwrap_err();
            assert_eq!(found, format!("{}: message a is defined twice", LANGUAGES[3]));
            let term = message_ids("-term = T\n-term = U\na = { -term }\n").unwrap_err();
            assert!(term.starts_with("term ") && term.ends_with("term is defined twice"), "{term}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locales_choose_a_language() {
        let chosen: Vec<&str> = ["zh-CN", "zh_TW", "zh-Hant-HK", "pt-PT", "ja-JP", "ko", "fr-CA", "es-MX", "de-DE", ""]
            .map(language_for)
            .to_vec();
        assert_eq!(chosen, ["zh-Hans", "zh-Hant-TW", "zh-Hant-TW", "pt-BR", "ja", "ko", "fr", "es", "en", "en"]);
        for language in chosen {
            assert!(LANGUAGES.contains(&language), "{language}");
        }
    }

    /// Each language's own code chooses it again, so each row's subtag and the region rule
    /// lead to a language of the table, and no two rows share a code.
    #[test]
    fn every_language_is_chosen_by_its_own_code() {
        for code in LANGUAGES {
            assert_eq!(language_for(code), *code);
        }
        let mut codes = LANGUAGES.to_vec();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), LANGUAGES.len(), "no two alike");
    }

    /// Every language has a name of its own; Chinese is told apart by its script alone.
    #[test]
    fn every_language_has_a_name() {
        let mut names: Vec<&str> = LANGUAGES.iter().map(|code| language_name(code)).collect();
        assert!(names.iter().all(|name| !name.is_empty()), "{names:?}");
        assert_eq!((language_name("zh-Hans"), language_name("zh-Hant-TW")), ("简体中文", "繁體中文"));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), LANGUAGES.len(), "no two alike");
    }

    #[test]
    fn a_catalog_keeps_what_it_could_read_and_skips_bad_codes() {
        let catalog = Catalog::parse(&[("en", "a = One { $n }\n!!! junk\nb = Two"), ("not a tag!", "a = x")]);
        assert!(catalog.has_in("en", "a") && catalog.has_in("en", "b") && !catalog.has_in("not a tag!", "a"));
        set_thread_language(Some("en"));
        assert_eq!(catalog.text_with("a", &[("n", Arg::from(3usize))]), "One 3", "no isolation marks");
        assert_eq!(
            catalog.format_in("en", "a", None).map(|formatted| formatted.clean),
            Some(false),
            "an argument missing"
        );
        let args = fluent_args(&[("n", Arg::from(3usize))]);
        let formatted = Formatted { text: "One 3".into(), clean: true };
        assert_eq!(catalog.format_in("en", "a", args.as_ref()), Some(formatted));
        assert_eq!(catalog.format_in("en", "missing", None), None);
    }

    #[test]
    fn a_missing_message_falls_back_to_english_then_to_its_id() {
        let catalog = Catalog::parse(&[("en", "hello = Hello\nonly = Only English"), ("ja", "hello = こんにちは")]);
        set_thread_language(Some("ja"));
        assert_eq!(catalog.text("hello"), "こんにちは");
        assert_eq!(catalog.text("only"), "Only English");
        assert_eq!(catalog.text("nothing"), "nothing");
    }

    /// Two programs' catalogs in one process follow one language.
    #[test]
    fn two_catalogs_follow_the_one_language_in_effect() {
        let editor = Catalog::parse(&[("en", "save = Save"), ("fr", "save = Enregistrer")]);
        let host = Catalog::parse(&[("en", "open = Open"), ("fr", "open = Ouvrir")]);
        set_thread_language(Some("fr"));
        assert_eq!((editor.text("save"), host.text("open")), ("Enregistrer".into(), "Ouvrir".into()));
        set_thread_language(Some("en"));
        assert_eq!((editor.text("save"), host.text("open")), ("Save".into(), "Open".into()));
        set_thread_language(Some("xx"));
        assert_eq!(THREAD.with(Cell::get), None, "an unknown code follows the process");
    }

    /// A thread with a language of its own changes only its own.
    #[test]
    fn a_thread_of_its_own_keeps_its_switches() {
        set_thread_language(Some("ja"));
        let process = CURRENT.read().ok().and_then(|current| *current);
        set_language("ko");
        assert_eq!(language(), "ko");
        assert_eq!(CURRENT.read().ok().and_then(|current| *current), process);
        set_thread_language(Some("en"));
    }

    #[cfg(not(feature = "test-isolation"))]
    #[test]
    fn the_process_language_is_kept_unless_the_code_is_known() {
        // This thread follows the process; other tests set their own thread's language.
        set_thread_language(None);
        set_language("ko");
        assert_eq!(language(), "ko");
        set_language("klingon");
        assert_eq!(language(), "ko");
        set_language("en");
    }

    #[test]
    fn the_message_check_finds_what_differs() {
        let all = |extra: &'static str| -> Vec<(&'static str, &'static str)> {
            LANGUAGES
                .iter()
                .map(|code| (*code, if *code == "ja" { extra } else { "a = A\nb = B\n    continued" }))
                .collect()
        };
        assert_eq!(testing::same_messages(&all("a = A\nb = B")), Ok(()));
        assert!(testing::same_messages(&all("a = A")).unwrap_err().contains("missing [\"b\"]"));
        assert!(testing::same_messages(&all("a = A\nb = B\nc = C")).unwrap_err().contains("not in English [\"c\"]"));
        assert!(testing::same_messages(&all("a = A\nb = {")).unwrap_err().starts_with("ja:"));
        assert!(testing::same_messages(&[("en", "a = A")]).unwrap_err().contains("not"));
    }

    /// A message that cannot format with the arguments given counts as missing: English,
    /// then the id, never a text with a hole.
    #[test]
    fn an_unclean_message_falls_back() {
        let catalog = Catalog::parse(&[("en", "n = { $count } files"), ("fr", "n = { $nombre } fichiers")]);
        set_thread_language(Some("fr"));
        assert_eq!(catalog.text_with("n", &[("count", Arg::from(2))]), "2 files");
        assert_eq!(catalog.text_in("fr", "n", &[("count", Arg::from(2))]), None);
        assert_eq!(catalog.find("n", &[]), None, "neither language formats without its argument");
        assert_eq!(catalog.text("n"), "n");
        assert_eq!(catalog.text_in("en", "n", &[("count", "two".into())]).as_deref(), Some("two files"));
    }

    /// The full text when it fits English's room, else `.short`, else English.
    #[test]
    fn a_fitted_text_takes_the_first_that_fits_english_s_room() {
        let catalog = Catalog::parse(&[
            ("en", "reset = Reset all\nsave = Save\nname = Name { $n }"),
            (
                "fr",
                "reset = Tout réinitialiser\n    .short = Réinit.\nsave = Enregistrer\n    .short = Enregistrement\nname = Nom { $n }",
            ),
            ("ja", "reset = すべて戻す"),
        ]);
        let width = |text: &str| text.chars().count() as f32;
        set_thread_language(Some("fr"));
        let reset = catalog.fitted("reset", &[], width);
        assert_eq!((reset.shown.as_str(), reset.full.as_str()), ("Réinit.", "Tout réinitialiser"));
        assert!(reset.shortened());
        let save = catalog.fitted("save", &[], width);
        assert_eq!((save.shown.as_str(), save.full.as_str()), ("Save", "Enregistrer"), "the short is too wide too");
        let name = catalog.fitted("name", &[("n", Arg::from(3))], width);
        assert_eq!(name.shown, "Nom 3");
        assert!(!name.shortened());
        set_thread_language(Some("ja"));
        assert_eq!(catalog.fitted("reset", &[], width).shown, "すべて戻す");
        assert_eq!(catalog.attribute_in("fr", "reset", "short", &[]).as_deref(), Some("Réinit."));
        assert_eq!(catalog.attribute_in("fr", "name", "short", &[]), None);
        set_thread_language(Some("en"));
        let english = catalog.fitted("reset", &[], |_| 100.0);
        assert_eq!((english.shown.as_str(), english.shortened()), ("Reset all", false));
    }

    #[test]
    fn languages_come_with_their_names_and_a_saved_one_wins() {
        let all: Vec<_> = languages().collect();
        assert_eq!(all.len(), LANGUAGES.len());
        assert_eq!(all[1], ("zh-Hans", "简体中文"));
        assert_eq!(language_or_system("ja"), "ja");
        assert_eq!(language_or_system(""), system_language());
        assert!(LANGUAGES.contains(&system_language()));
    }

    /// A saved code Trellis has no language for (an older version's) is not kept: the
    /// interface would stay in the language it started in.
    #[test]
    fn a_saved_language_that_is_none_gives_way_to_the_system_s() {
        for saved in ["xx-OLD", "zh", "JA", " ja"] {
            assert_eq!(language_or_system(saved), system_language(), "{saved:?}");
        }
    }

    #[test]
    fn the_variable_check_finds_a_dropped_or_added_variable() {
        let en = "a = { $n } files\nb = Plain\n    .short = { $x }\nc = { $count ->\n    [one] One\n   *[other] { $count }\n}";
        assert_eq!(testing::same_variables(&[("en", en), ("fr", "a = { $n } fichiers\nc = { $count }")]), Ok(()));
        let wrong = testing::same_variables(&[("en", en), ("fr", "a = fichiers\nb = { $y }")]).unwrap_err();
        assert!(
            wrong.contains("fr a: [], English [\"n\"]") && wrong.contains("fr b: [\"y\"], English [\"x\"]"),
            "{wrong}"
        );
        assert!(testing::same_variables(&[]).is_err());
    }

    #[test]
    fn messages_and_variables_are_read_whole() {
        let source = "# comment\na = One { $count ->\n    [one] { $name }\n   *[other] many\n}\n-term = x\nb = { $x } $maths$ {\"{$\"}\n";
        let read = testing::messages(source);
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].0, "a");
        assert_eq!(testing::variables(&read[0].1), ["count", "name"]);
        assert_eq!(testing::variables(&read[1].1), ["x"]);
    }

    #[test]
    fn a_retired_term_is_found_outside_its_exceptions() {
        use testing::Retired;
        let sources = [("en", "a = The bin\nb = Recycle bin kept"), ("ja", "a = ゴミ箱")];
        let retired = [
            Retired { code: "en", term: "BIN", instead: "trash", except: &["b"] },
            Retired { code: "ja", term: "ゴミ箱", instead: "ごみ箱", except: &[] },
        ];
        let found = testing::no_retired_terms(&sources, &retired).unwrap_err();
        assert_eq!(found.lines().count(), 2, "{found}");
        assert!(found.starts_with("en a:"));
        assert_eq!(testing::no_retired_terms(&sources, &retired[..0]), Ok(()));
    }
}
