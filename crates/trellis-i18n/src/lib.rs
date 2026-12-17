//! The words a program shows, in eight languages (homology#67): a Fluent file per language, looked
//! up by message id. English is the source and the fallback: a message a language lacks
//! shows in English, never as its id.
//!
//! One language is in effect for the whole process ([`set_language`], [`language`]): two
//! programs in one window (an editor embedded in another) never show two languages. Each
//! program, or each crate with words of its own, keeps its messages in a [`Catalog`] and
//! looks them up there. The messages themselves stay in the program; this crate is the
//! mechanism, moved here from Crescent's `i18n` (homology#29).
//!
//! [`testing::same_messages`] is the check every program runs on its files: each language
//! has exactly English's messages.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::RwLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};

/// The Fluent crate catalogs are made with, so a program formatting with its types has
/// the same version.
pub use fluent_bundle;

/// The languages, by their code.
pub const LANGUAGES: &[&str] = &["en", "zh-Hans", "zh-Hant-TW", "pt-BR", "es", "ja", "ko", "fr"];

/// Each language's name in its own words, for a list to choose from; empty for a code
/// not among [`LANGUAGES`].
pub fn language_name(code: &str) -> &'static str {
    match code {
        "en" => "English",
        "zh-Hans" => "简体中文",
        "zh-Hant-TW" => "繁體中文",
        "pt-BR" => "Português (Brasil)",
        "es" => "Español",
        "ja" => "日本語",
        "ko" => "한국어",
        "fr" => "Français",
        _ => "",
    }
}

/// The language of [`LANGUAGES`] for the system's locale (a BCP 47 tag such as `zh-TW`,
/// `pt-PT`, `ja-JP`, `_` separators too): Traditional Chinese for Taiwan, Hong Kong, Macau
/// and `Hant`, English for a language not among them. What a program shows until the user
/// chooses one.
pub fn language_for(locale: &str) -> &'static str {
    let locale = locale.replace('_', "-").to_lowercase();
    let mut parts = locale.split('-');
    let primary = parts.next().unwrap_or_default();
    let traditional = parts.any(|part| matches!(part, "tw" | "hk" | "mo" | "hant"));
    match primary {
        "zh" if traditional => "zh-Hant-TW",
        "zh" => "zh-Hans",
        "pt" => "pt-BR",
        "es" => "es",
        "ja" => "ja",
        "ko" => "ko",
        "fr" => "fr",
        _ => "en",
    }
}

/// The language in effect for the process.
static CURRENT: RwLock<&str> = RwLock::new("en");

thread_local! {
    /// A language this thread uses instead ([`set_thread_language`]): for tests that run
    /// in parallel threads and each expect one language.
    static THREAD: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// The code of [`LANGUAGES`] that `code` is, if it is one.
fn known(code: &str) -> Option<&'static str> {
    LANGUAGES.iter().find(|known| **known == code).copied()
}

/// The language in effect: this thread's own when one was set, else the process's.
pub fn language() -> &'static str {
    THREAD.with(Cell::get).unwrap_or_else(|| CURRENT.read().map(|current| *current).unwrap_or("en"))
}

/// Use language `code` in the whole process (one of [`LANGUAGES`]; an unknown one keeps
/// the current language).
pub fn set_language(code: &str) {
    if let Some(known) = known(code)
        && let Ok(mut current) = CURRENT.write()
    {
        *current = known;
    }
}

/// Use language `code` in this thread alone, whatever the process uses; `None` follows the
/// process again. For tests that run in parallel threads: one that switches the language
/// does not change the texts another expects.
pub fn set_thread_language(code: Option<&str>) {
    THREAD.with(|thread| thread.set(code.and_then(known)));
}

/// An argument of a message.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    /// A text.
    Text(String),
    /// A number, which Fluent's plural rules read.
    Number(f64),
}

impl From<&str> for Arg {
    fn from(text: &str) -> Self {
        Arg::Text(text.to_string())
    }
}

impl From<String> for Arg {
    fn from(text: String) -> Self {
        Arg::Text(text)
    }
}

impl From<usize> for Arg {
    fn from(number: usize) -> Self {
        Arg::Number(number as f64)
    }
}

impl From<f64> for Arg {
    fn from(number: f64) -> Self {
        Arg::Number(number)
    }
}

/// `args` as Fluent's arguments; none when there are none.
fn fluent_args<'a>(args: &'a [(&'a str, Arg)]) -> Option<FluentArgs<'a>> {
    if args.is_empty() {
        return None;
    }
    let mut fluent = FluentArgs::new();
    for (name, value) in args {
        match value {
            Arg::Text(text) => fluent.set(*name, FluentValue::from(text.as_str())),
            Arg::Number(number) => fluent.set(*name, FluentValue::from(*number)),
        }
    }
    Some(fluent)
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
    pub fn has(&self, code: &str, id: &str) -> bool {
        self.bundles.get(code).is_some_and(|bundle| bundle.has_message(id))
    }

    /// Message `id` in language `code` with `args`, and whether it formatted cleanly (every
    /// argument it names given); none when that language lacks it.
    pub fn format(&self, code: &str, id: &str, args: Option<&FluentArgs<'_>>) -> Option<(String, bool)> {
        let bundle = self.bundles.get(code)?;
        let pattern = bundle.get_message(id)?.value()?;
        let mut errors = Vec::new();
        let text = bundle.format_pattern(pattern, args, &mut errors).into_owned();
        Some((text, errors.is_empty()))
    }

    /// Message `id` in the language in effect, else in English, else the id itself.
    pub fn text(&self, id: &str) -> String {
        self.text_with(id, &[])
    }

    /// [`Catalog::text`] with `args` by name.
    pub fn text_with(&self, id: &str, args: &[(&str, Arg)]) -> String {
        let fluent = fluent_args(args);
        let lookup = |code: &str| self.format(code, id, fluent.as_ref()).map(|(text, _)| text);
        lookup(language()).or_else(|| lookup("en")).unwrap_or_else(|| id.to_string())
    }
}

/// Checks a program runs on its own message files.
pub mod testing {
    use fluent_bundle::FluentResource;

    use crate::LANGUAGES;

    /// The message ids of a Fluent file, sorted; an error for a syntax error.
    pub fn message_ids(source: &str) -> Result<Vec<String>, String> {
        if let Err((_, errors)) = FluentResource::try_new(source.to_string()) {
            return Err(format!("{errors:?}"));
        }
        // A message starts its line with its id; continuation lines are indented.
        let mut ids: Vec<String> = source
            .lines()
            .filter(|line| line.starts_with(|first: char| first.is_ascii_alphabetic()))
            .filter_map(|line| line.split_once('=').map(|(id, _)| id.trim().to_string()))
            .collect();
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
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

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
        assert!(catalog.has("en", "a") && catalog.has("en", "b") && !catalog.has("not a tag!", "a"));
        set_thread_language(Some("en"));
        assert_eq!(catalog.text_with("a", &[("n", Arg::from(3usize))]), "One 3", "no isolation marks");
        assert_eq!(catalog.format("en", "a", None).map(|(_, clean)| clean), Some(false), "an argument missing");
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
}
