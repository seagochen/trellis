//! The crates' layering: where `unsafe` code may be, each crate's direct production and test
//! dependencies across all targets, every feature each crate has, what a crate re-exports from
//! another, and the architecture map's list of egui's modules.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::{fs, process::Command};

/// Every package of the workspace, as `cargo metadata` describes it, or why it could not be read.
fn packages() -> Result<Vec<Value>, String> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--locked", "--no-deps", "--format-version", "1"])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let meta: Value = serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())?;
    meta["packages"].as_array().cloned().ok_or_else(|| "no packages".to_string())
}

/// A package's name, empty when it has none.
fn name(pkg: &Value) -> &str {
    pkg["name"].as_str().unwrap_or_default()
}

/// Whether winframe's sources, `(path from its `src`, text)`, allow unsafe code only where
/// its ffi module is declared: the lint is named once in all of them (an `allow`, `expect`
/// or `warn`, outer or inner, anywhere would compile under the crate's `deny`), on the item
/// `mod ffi {` of `lib.rs`. What is wrong otherwise.
fn unsafe_only_in_ffi(sources: &[(String, String)]) -> Result<(), String> {
    let named: Vec<&str> =
        sources.iter().flat_map(|(path, text)| text.matches("unsafe_code").map(move |_| path.as_str())).collect();
    if named != ["lib.rs"] {
        return Err(format!("unsafe_code is named in {named:?}, not once in lib.rs"));
    }
    let lib = sources.iter().find(|(path, _)| path == "lib.rs").map_or("", |(_, text)| text.as_str());
    let item = lib
        .split_once("#[allow(unsafe_code, reason = ")
        .and_then(|(_, allowed)| allowed.split_once(")]\n"))
        .map_or("", |(_, item)| item);
    if item.starts_with("mod ffi {") { Ok(()) } else { Err("lib.rs allows unsafe code, but not on `mod ffi {`".into()) }
}

#[test]
fn only_winframe_s_ffi_module_allows_unsafe_code() {
    for pkg in packages().expect("cargo metadata describes the workspace") {
        let name = name(&pkg);
        let manifest_path = Path::new(pkg["manifest_path"].as_str().expect("a package has its manifest path"));
        let manifest = fs::read_to_string(manifest_path).expect("the manifest is readable").replace("\r\n", "\n");
        if name == "trellis-winframe" {
            assert!(manifest.contains("[lints.rust]\nunsafe_code = \"deny\""));
            let src = manifest_path.parent().expect("a manifest is in its crate's folder").join("src");
            let sources: Vec<(String, String)> = rust_files(&src)
                .expect("winframe's sources are readable")
                .into_iter()
                .map(|file| {
                    let path = file.strip_prefix(&src).unwrap_or(&file).to_string_lossy().replace('\\', "/");
                    let text = fs::read_to_string(&file).expect("a source file is readable").replace("\r\n", "\n");
                    (path, text)
                })
                .collect();
            assert!(sources.len() > 1, "winframe's sources were not found under {}", src.display());
            assert_eq!(unsafe_only_in_ffi(&sources), Ok(()));
        } else {
            assert!(manifest.contains("[lints]\nworkspace = true"), "{name}");
        }
    }
}

#[test]
fn the_unsafe_check_finds_an_allowance_outside_the_ffi_module() {
    let lib = "//! Docs.\n#[allow(unsafe_code, reason = \"the calls\")]\nmod ffi {\n}\n".to_string();
    let file = |path: &str, text: &str| (path.to_string(), text.to_string());
    assert_eq!(unsafe_only_in_ffi(&[file("lib.rs", &lib), file("hit.rs", "fn f() {}\n")]), Ok(()));
    for (path, text) in [
        ("hit.rs", "#[allow(unsafe_code)]\nfn f() {}\n"),
        ("hit.rs", "#[expect(unsafe_code)]\nfn f() {}\n"),
        ("material.rs", "#![allow(unsafe_code)]\n"),
        ("deep/inner.rs", "#[cfg_attr(windows, allow(unsafe_code))]\nfn f() {}\n"),
        ("lib.rs", "#[allow(unsafe_code, reason = \"more\")]\nmod more {\n}\n"),
    ] {
        let lib = if path == "lib.rs" { lib.clone() + text } else { lib.clone() };
        let others = if path == "lib.rs" { Vec::new() } else { vec![file(path, text)] };
        let sources: Vec<(String, String)> = std::iter::once(file("lib.rs", &lib)).chain(others).collect();
        assert!(unsafe_only_in_ffi(&sources).is_err(), "{path}: {text}");
    }
    let elsewhere = "#[allow(unsafe_code, reason = \"the calls\")]\nmod hit {\n}\n";
    assert!(unsafe_only_in_ffi(&[file("lib.rs", elsewhere)]).is_err());
}

/// The crates package `name` may depend on in production; none for a crate not in the table.
fn allowed(name: &str) -> Option<&'static [&'static str]> {
    Some(match name {
        "trellis-i18n" => &["fluent-bundle", "sys-locale"],
        "trellis-fonts" => &["skrifa"],
        // window-vibrancy only on Windows and macOS, objc2-app-kit only on macOS.
        "trellis-winframe" => &["raw-window-handle", "windows-sys", "window-vibrancy", "objc2-app-kit"],
        // egui-wgpu only with its `wgpu` feature: the live view's GPU target.
        "trellis-egui" => {
            &["egui", "unicode-segmentation", "trellis-i18n", "trellis-fonts", "trellis-winframe", "egui-wgpu"]
        }
        "trellis-markdown" => &["egui", "pulldown-cmark", "trellis-egui"],
        "trellis-files" => &["egui", "rfd"],
        // Pure functions of numbers (colour maps and display ranges): no dependency at all, so a
        // program without egui can use it.
        "trellis-colormap" => &[],
        // Statistics, ticks and drawing of its own: no numeric or plotting crates.
        "trellis-chart" => &["egui", "trellis-colormap", "trellis-egui"],
        // Geometry and tools of its own over the canvas: no geometry or imaging crates.
        "trellis-annotate" => &["egui", "trellis-egui"],
        // A program, not a library: the gallery and its PNGs, never depended on.
        "trellis-gallery" => &["trellis", "egui", "eframe", "egui_extras", "egui_kittest", "image"],
        "trellis" => MODULES,
        _ => return None,
    })
}

/// The modules the entry crate re-exports, each behind its feature.
const MODULES: &[&str] = &[
    "trellis-i18n", "trellis-fonts", "trellis-winframe", "trellis-egui", "trellis-markdown", "trellis-files",
    "trellis-colormap", "trellis-chart", "trellis-annotate",
];

/// The dependencies only a crate's tests have, beyond its production ones.
const TEST_ONLY: &[(&str, &str)] = &[
    ("trellis", "serde_json"),
    ("trellis-fonts", "trellis-i18n"),
    // A font to parse whatever fonts the computer has: bytes only, egui ships them.
    ("trellis-fonts", "epaint_default_fonts"),
    ("trellis-egui", "egui_kittest"),
    ("trellis-chart", "egui_kittest"),
    ("trellis-annotate", "egui_kittest"),
];

#[test]
fn components_follow_the_dependency_table() {
    let packages = packages().expect("cargo metadata describes the workspace");
    assert_eq!(packages.len(), 11);
    for pkg in packages {
        let name = name(&pkg);
        let allowed = allowed(name).unwrap_or_else(|| panic!("unexpected crate {name}"));
        for dep in pkg["dependencies"].as_array().expect("a package lists its dependencies") {
            let target = dep["name"].as_str().expect("a dependency has its name");
            if dep["kind"] == "dev" && TEST_ONLY.contains(&(name, target)) {
                continue;
            }
            assert!(allowed.contains(&target), "{name} depends on {target}");
        }
    }
}

/// Every feature package `name` has; one not listed is refused.
fn features(name: &str) -> &'static [&'static str] {
    match name {
        "trellis" => &[
            "default", "i18n",
            // For a program's test binaries (a dev-dependency): trellis-i18n's `test-isolation`.
            "i18n-test-isolation", "fonts", "winframe", "egui",
            // For a program's test binaries (a dev-dependency): trellis-egui's `testing`.
            "egui-testing", "live-wgpu", "markdown", "files", "colormap", "chart", "annotate",
        ],
        // Each test thread's language its own.
        "trellis-i18n" => &["test-isolation"],
        // The live view's GPU source; what components' tests share.
        "trellis-egui" => &["default", "wgpu", "testing"],
        _ => &[],
    }
}

#[test]
fn every_feature_is_registered() {
    for pkg in packages().expect("cargo metadata describes the workspace") {
        let name = name(&pkg);
        let mut have: Vec<&str> =
            pkg["features"].as_object().expect("a package lists its features").keys().map(String::as_str).collect();
        let mut registered = features(name).to_vec();
        have.sort_unstable();
        registered.sort_unstable();
        assert_eq!(have, registered, "{name}'s features");
    }
}

#[test]
fn the_entry_crate_turns_each_module_on_by_its_namesake_feature() {
    let packages = packages().expect("cargo metadata describes the workspace");
    let entry = packages.iter().find(|pkg| name(pkg) == "trellis").expect("the workspace has the trellis crate");
    let features = &entry["features"];
    assert_eq!(features["default"], serde_json::json!([]));
    assert_eq!(features["live-wgpu"], serde_json::json!(["egui", "trellis-egui/wgpu"]));
    assert_eq!(features["i18n-test-isolation"], serde_json::json!(["i18n", "trellis-i18n/test-isolation"]));
    assert_eq!(features["egui-testing"], serde_json::json!(["egui", "trellis-egui/testing"]));
    // A chart's colour maps are the colormap module's.
    assert_eq!(features["chart"], serde_json::json!(["dep:trellis-chart", "colormap"]));
    for module in MODULES.iter().filter(|module| **module != "trellis-chart") {
        let feature = module.strip_prefix("trellis-").expect("every module is named trellis-*");
        assert_eq!(features[feature], serde_json::json!([format!("dep:{module}")]));
    }
}

/// Whether a feature is a test helper, for test binaries only: its name says so (`testing`,
/// `egui-testing`, `test-isolation`, `i18n-test-isolation`). A `dep/feature` names the
/// dependency's feature.
fn is_test_feature(feature: &str) -> bool {
    feature.rsplit('/').next().unwrap_or(feature).contains("test")
}

/// Each place in package `pkg` that turns a test helper on outside its tests: a production or
/// build dependency with a test feature, or a feature of its own, not a test helper itself,
/// that turns one on.
fn test_helpers_outside_tests(pkg: &Value) -> Vec<String> {
    let name = name(pkg);
    let mut found = Vec::new();
    for dep in pkg["dependencies"].as_array().into_iter().flatten() {
        let target = dep["name"].as_str().unwrap_or_default();
        let features = dep["features"].as_array().into_iter().flatten().filter_map(Value::as_str);
        for feature in features.filter(|feature| is_test_feature(feature)) {
            if dep["kind"] != "dev" {
                found.push(format!("{name} turns on {target}'s {feature} outside its tests"));
            }
        }
    }
    for (feature, enables) in pkg["features"].as_object().into_iter().flatten() {
        let enables = enables.as_array().into_iter().flatten().filter_map(Value::as_str);
        for enabled in enables.filter(|enabled| is_test_feature(enabled) && !is_test_feature(feature)) {
            found.push(format!("{name}'s feature {feature} turns on {enabled}"));
        }
    }
    found
}

#[test]
fn test_helpers_are_turned_on_only_for_tests() {
    for feature in ["testing", "egui-testing", "test-isolation", "i18n-test-isolation", "trellis-egui/testing"] {
        assert!(is_test_feature(feature), "{feature}");
    }
    for pkg in packages().expect("cargo metadata describes the workspace") {
        assert_eq!(test_helpers_outside_tests(&pkg), Vec::<String>::new());
    }
}

#[test]
fn the_test_helper_check_finds_one_turned_on_outside_tests() {
    let package = |kind: Value, features: &[&str], own: Value| {
        serde_json::json!({
            "name": "app",
            "dependencies": [{ "name": "trellis", "kind": kind, "features": features }],
            "features": own,
        })
    };
    let none = serde_json::json!({});
    for feature in ["testing", "egui-testing", "test-isolation", "i18n-test-isolation"] {
        assert_eq!(test_helpers_outside_tests(&package(Value::Null, &[feature], none.clone())).len(), 1, "{feature}");
        assert_eq!(test_helpers_outside_tests(&package("build".into(), &[feature], none.clone())).len(), 1);
        assert!(test_helpers_outside_tests(&package("dev".into(), &[feature], none.clone())).is_empty());
    }
    let own = serde_json::json!({ "default": ["trellis/i18n-test-isolation"] });
    assert_eq!(test_helpers_outside_tests(&package("dev".into(), &[], own)).len(), 1);
    let own = serde_json::json!({ "i18n-test-isolation": ["trellis/i18n-test-isolation"] });
    assert!(test_helpers_outside_tests(&package("dev".into(), &[], own)).is_empty());
}

/// The modules `trellis-egui` declares public (`pub mod`), in the order of its `lib.rs`.
fn egui_modules() -> Vec<&'static str> {
    include_str!("../../trellis-egui/src/lib.rs")
        .lines()
        .filter_map(|line| line.strip_prefix("pub mod ")?.strip_suffix(';'))
        .collect()
}

/// The architecture's map lists `trellis-egui`'s public modules as its `lib.rs` declares them,
/// no more and no fewer: the list after `公开模块：` in the egui component's summary, up to `。`.
#[test]
fn the_architecture_lists_egui_s_modules_as_they_are() {
    let architecture = include_str!("../../../.shenshi/analysis/architecture.yaml");
    let (_, egui) = architecture.split_once("- id: egui").expect("the architecture has the egui component");
    let (summary, _) = egui.split_once("- id: ").expect("another component follows egui");
    let (_, listed) = summary.split_once("公开模块：").expect("egui's summary lists its public modules");
    let (listed, _) = listed.split_once('。').expect("the list ends with 。");
    let mut listed: Vec<&str> = listed.split('、').collect();
    let mut modules = egui_modules();
    listed.sort_unstable();
    modules.sort_unstable();
    assert_eq!(listed, modules, "egui's modules in .shenshi/analysis/architecture.yaml");
}

/// What a library crate re-exports from another crate, each for a reason; anything else is
/// used from the crate it is in. The entry crate re-exports whole crates: that is its job.
const CROSS_CRATE: &[(&str, &str)] = &[
    // `Look::with_system` takes it: a program with the egui feature alone can name it.
    ("trellis-egui", "pub use trellis_winframe::SystemLook;"),
    // The program's renderer builds on the same wgpu as the live view's target.
    ("trellis-egui", "pub use egui_wgpu;"),
    // A program formats with the same Fluent types the catalogs are made with.
    ("trellis-i18n", "pub use fluent_bundle;"),
];

/// Every Rust file under `dir`, at any depth, or why a folder could not be read.
fn rust_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            files.extend(rust_files(&path)?);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(files)
}

#[test]
fn library_crates_re_export_from_other_crates_only_what_is_listed() {
    for pkg in packages().expect("cargo metadata describes the workspace") {
        let name = name(&pkg);
        if name == "trellis" || name == "trellis-gallery" {
            continue;
        }
        let dependencies: Vec<String> = pkg["dependencies"]
            .as_array()
            .expect("a package lists its dependencies")
            .iter()
            .filter_map(|dep| dep["name"].as_str())
            .map(|dep| dep.replace('-', "_"))
            .collect();
        let manifest = Path::new(pkg["manifest_path"].as_str().expect("a package has its manifest path"));
        let sources = manifest.parent().expect("a manifest is in its crate's folder").join("src");
        for file in rust_files(&sources).expect("a crate's sources are readable") {
            let text = fs::read_to_string(&file).expect("a source file is readable");
            for line in text.lines().map(str::trim) {
                let Some(path) = line.strip_prefix("pub use ") else { continue };
                let first = path.trim_start_matches("::").split([':', ';', ' ', '{']).next().unwrap_or_default();
                if dependencies.iter().any(|dep| dep == first) {
                    assert!(CROSS_CRATE.contains(&(name, line)), "{name} re-exports another crate's item: {line}");
                }
            }
        }
    }
}

/// The display ranges, pure functions of numbers, a crate with egui must not declare: they are
/// trellis-colormap's, so a program without a user interface needs no egui to range a picture.
const DISPLAY_RANGES: &[&str] = &["pub mod scale", "pub enum Range", "pub struct ValueHistogram"];

/// Each of [`DISPLAY_RANGES`] declared in `sources`, `(path, text)`, as `path: declaration`.
fn display_ranges_declared(sources: &[(String, String)]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, text) in sources {
        for line in text.lines().map(str::trim) {
            let declared = DISPLAY_RANGES.iter().find(|item| {
                line.strip_prefix(**item).is_some_and(|rest| rest.starts_with([' ', ';', '{', '<']) || rest.is_empty())
            });
            if let Some(item) = declared {
                found.push(format!("{path}: {item}"));
            }
        }
    }
    found
}

/// `(path, text)` of each Rust file of a crate folder under `crates/`, or why one could not be
/// read.
fn crate_sources(folder: &str) -> std::io::Result<Vec<(String, String)>> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(folder).join("src");
    rust_files(&src)?
        .into_iter()
        .map(|file| {
            let text = fs::read_to_string(&file)?;
            Ok((file.strip_prefix(&src).unwrap_or(&file).to_string_lossy().replace('\\', "/"), text))
        })
        .collect()
}

#[test]
fn display_ranges_are_the_colormap_crate_s() {
    assert_eq!(
        display_ranges_declared(&crate_sources("trellis-chart").expect("chart's sources are readable")),
        Vec::<String>::new()
    );
    let colormap =
        display_ranges_declared(&crate_sources("trellis-colormap").expect("colormap's sources are readable"));
    assert_eq!(colormap.len(), 2, "colormap declares Range and ValueHistogram: {colormap:?}");
}

#[test]
fn the_display_range_check_finds_one_in_chart() {
    let file = |text: &str| vec![("lib.rs".to_string(), text.to_string())];
    assert_eq!(display_ranges_declared(&file("pub mod scale;\n")), ["lib.rs: pub mod scale"]);
    assert_eq!(display_ranges_declared(&file("    pub enum Range {\n")), ["lib.rs: pub enum Range"]);
    assert_eq!(display_ranges_declared(&file("pub struct ValueHistogram {\n")), ["lib.rs: pub struct ValueHistogram"]);
    assert!(display_ranges_declared(&file("pub enum RangeKind {\nmod scale;\npub struct Scale;\n")).is_empty());
}
