//! B7 data ownership: what reads the current value (`of`, `of_ctx`), where colour maps come
//! in, paired verbs that name what they add, and message lookups in an explicit language.

use crate::CRATES;
use crate::common::{self, PublicFn};

/// `file::fn` of a public function, as the allow tables name it.
fn key(found: &PublicFn) -> String {
    let file = found.file.rsplit('/').next().unwrap_or(&found.file);
    format!("{}::{}", file.trim_end_matches(".rs"), found.name)
}

/// `file:line fn (parameters) -> returns`, for a failure's message.
fn shown(found: &PublicFn) -> String {
    format!("{}:{} {} {:?} -> {}", found.file, found.line, found.name, found.parameters, found.returns)
}

/// Each of `found` that `breaks` the rule and `allowed` does not list, shown; and each entry
/// of `allowed` that no longer matches a breach (an allowance outlives its reason otherwise).
fn breaches(found: &[PublicFn], allowed: &[(&str, &str)], breaks: impl Fn(&PublicFn) -> bool) -> Vec<String> {
    let broken: Vec<&PublicFn> = found.iter().filter(|found| breaks(found)).collect();
    let mut out: Vec<String> = broken
        .iter()
        .filter(|found| !allowed.iter().any(|(name, _)| *name == key(found)))
        .map(|found| shown(found))
        .collect();
    for (name, _) in allowed {
        if !broken.iter().any(|found| key(found) == *name) {
            out.push(format!("allowed but no longer a breach: {name}"));
        }
    }
    out
}

/// Whether `ty`, a type's tokens joined by spaces, is a reference to the type named `name`
/// (by its last path segment: `&Ui`, `&mut egui::Ui`).
fn refers_to(ty: &str, name: &str) -> bool {
    ty.starts_with('&') && ty.split(' ').next_back() == Some(name)
}

/// The type of the first parameter after the receiver, `""` for none.
fn first_type(found: &PublicFn) -> &str {
    found.parameters.first().map_or("", |(_, ty)| ty.as_str())
}

/// R5: `X::of(ui)` reads the X in effect from a `Ui`, `X::of_ctx(ctx)` from a `Context`; a
/// value made from data is `new` or `from_*`, never `of`.
fn misused_of(found: &PublicFn) -> bool {
    let ty = first_type(found);
    match found.name.as_str() {
        "of" => !refers_to(ty, "Ui"),
        "of_ctx" => !refers_to(ty, "Context"),
        _ => false,
    }
}

/// Functions named `of` that take no `Ui`, each with its reason.
const OF_ALLOWED: &[(&str, &str)] = &[
    ("semantic::of", "Levels::of and Sizes::of: a crate-private module of the chart crate, no public API"),
    ("paint::of", "Inks::of: a crate-private module of the chart crate, no public API"),
    ("table::of", "ChartTable::of: a crate-private module of the chart crate, no public API"),
    ("recall::of", "Recall::of: a crate-private module of the chart crate, no public API"),
    ("view::of", "Shown::of and AxisView::of: a crate-private module of the chart crate, no public API"),
    ("notices::of", "NoticeSlot::of(slot) is in no batch of the conventions; reported, not renamed here"),
];

#[test]
fn of_reads_what_is_in_effect_from_a_ui_or_a_context() {
    let found = common::public_functions_under(CRATES);
    assert_eq!(breaches(&found, OF_ALLOWED, misused_of), Vec::<String>::new());
}

/// R3, R7: outside the colormap crate a colour map comes in as `impl Into<Shading>` (a
/// `Colormap` alone is that map forwards); no setter takes a bare `Colormap`, and no `bool`
/// reverses a map, which with no map chosen once turned grayscale on unasked.
fn takes_a_bare_colour_map(found: &PublicFn) -> bool {
    !found.file.starts_with("crates/trellis-colormap/")
        && found.parameters.iter().any(|(name, ty)| {
            ty.split(' ').next_back() == Some("Colormap") || (ty == "bool" && name.starts_with("reverse"))
        })
}

#[test]
fn colour_maps_come_in_as_a_shading() {
    let found = common::public_functions_under(CRATES);
    assert_eq!(breaches(&found, &[], takes_a_bare_colour_map), Vec::<String>::new());
}

/// The verbs whose bare form must not stand beside a form that names what it adds.
const PAIRED_VERBS: &[&str] = &["push", "with"];

/// R7: in a file with `push_row` there is no bare `push` (it adds a column: `push_column`), and
/// likewise for `with`. Each of `found` so named.
fn unpaired_verbs(found: &[PublicFn]) -> Vec<String> {
    let mut out = Vec::new();
    for bare in found.iter().filter(|found| PAIRED_VERBS.contains(&found.name.as_str())) {
        let prefix = format!("{}_", bare.name);
        let named = found.iter().filter(|other| other.file == bare.file).any(|other| other.name.starts_with(&prefix));
        if named {
            out.push(shown(bare));
        }
    }
    out
}

#[test]
fn paired_verbs_name_what_they_add() {
    assert_eq!(unpaired_verbs(&common::public_functions_under(CRATES)), Vec::<String>::new());
}

/// R5, R4: a message lookup in an explicit language (`code` and `id` both given) ends in
/// `_in`, and returns no tuple: what it reports is a named struct.
fn unnamed_lookup(found: &PublicFn) -> bool {
    let names: Vec<&str> = found.parameters.iter().map(|(name, _)| name.as_str()).collect();
    names.starts_with(&["code", "id"]) && (!found.name.ends_with("_in") || found.returns.contains("( "))
}

#[test]
fn lookups_in_a_language_end_in_in() {
    let found = common::public_functions_under(&["crates/trellis-i18n/src"]);
    assert!(found.iter().any(|found| found.name == "text_in"), "the catalog's lookups were not found");
    assert_eq!(breaches(&found, &[], unnamed_lookup), Vec::<String>::new());
}

/// Each rule above catches a breach written as the old API had it.
#[test]
fn the_ownership_rules_catch_the_old_forms() {
    let source = "\
impl ValueHistogram {\n    pub fn of(values: &[f64]) -> ValueHistogram {}\n}\n\
impl Palette {\n    pub fn of(ui: &Ui) -> Palette {}\n    pub fn of_ctx(ctx: &egui::Context) -> Palette {}\n}\n\
impl Seen {\n    pub fn of(ctx: &egui::Context) -> Self {}\n}\n\
impl Chart {\n    pub fn colormap(self, colormap: Colormap) -> Self {}\n    \
pub fn reverse_colormap(self, reverse_colormap: bool) -> Self {}\n    \
pub fn shading(self, shading: impl Into<Shading>) -> Self {}\n}\n\
impl Frame {\n    pub fn push(&mut self, name: &str) {}\n    pub fn push_row(&mut self) {}\n    \
pub fn with_numeric(self) -> Self {}\n}\n\
impl Catalog {\n    pub fn format(&self, code: &str, id: &str) -> Option<(String, bool)> {}\n    \
pub fn format_in(&self, code: &str, id: &str) -> Option<Formatted> {}\n    \
pub fn text_in(&self, code: &str, id: &str) -> Option<String> {}\n}\n";
    let found = common::public_functions("crates/trellis-chart/src/old.rs", source);
    let names = |breaks: &dyn Fn(&PublicFn) -> bool| -> Vec<String> {
        found.iter().filter(|found| breaks(found)).map(|found| found.name.clone()).collect()
    };
    assert_eq!(names(&misused_of), ["of", "of"]);
    assert_eq!(names(&takes_a_bare_colour_map), ["colormap", "reverse_colormap"]);
    assert_eq!(unpaired_verbs(&found).len(), 1);
    assert_eq!(names(&unnamed_lookup), ["format"]);
    let allowed = [("old::of", "a reason"), ("old::gone", "a reason")];
    let reported = breaches(&found, &allowed, misused_of);
    assert_eq!(reported, ["allowed but no longer a breach: old::gone"], "both of's allowed by name");
}
