//! Direct production and test dependencies across all targets.
use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn components_follow_the_dependency_table() {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--locked", "--no-deps", "--format-version", "1"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let meta: Value = serde_json::from_slice(&output.stdout).unwrap();
    let packages = meta["packages"].as_array().unwrap();
    assert_eq!(packages.len(), 10);
    for pkg in packages {
        let name = pkg["name"].as_str().unwrap();
        let manifest = fs::read_to_string(pkg["manifest_path"].as_str().unwrap()).unwrap().replace("\r\n", "\n");
        if name == "trellis-winframe" {
            assert!(manifest.contains("[lints.rust]\nunsafe_code = \"deny\""));
            let source = include_str!("../../trellis-winframe/src/lib.rs").replace("\r\n", "\n");
            assert_eq!(source.matches("allow(unsafe_code)").count(), 1);
            assert!(source.contains("#[allow(unsafe_code)]\nmod ffi {"));
        } else {
            assert!(manifest.contains("[lints]\nworkspace = true"), "{name}");
        }
        let allowed: &[&str] = match name {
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
            // Statistics, ticks and drawing of its own: no numeric or plotting crates.
            "trellis-chart" => &["egui", "trellis-egui"],
            // Geometry, masks and tools of its own over the canvas: no geometry or imaging crates.
            "trellis-annotate" => &["egui", "trellis-egui"],
            // A program, not a library: the gallery and its PNGs, never depended on.
            "trellis-gallery" => &["trellis", "egui", "eframe", "egui_extras", "egui_kittest", "image"],
            "trellis" => &[
                "trellis-i18n", "trellis-fonts", "trellis-winframe", "trellis-egui", "trellis-markdown",
                "trellis-files", "trellis-chart", "trellis-annotate",
            ],
            _ => panic!("unexpected crate {name}"),
        };
        for dep in pkg["dependencies"].as_array().unwrap() {
            let target = dep["name"].as_str().unwrap();
            if dep["kind"] == "dev"
                && matches!(
                    (name, target),
                    ("trellis", "serde_json")
                        | ("trellis-fonts", "trellis-i18n")
                        | ("trellis-egui", "egui_kittest")
                        | ("trellis-chart", "egui_kittest")
                        | ("trellis-annotate", "egui_kittest")
                )
            {
                continue;
            }
            assert!(allowed.contains(&target), "{name} depends on {target}");
        }
        if name == "trellis" {
            assert_eq!(pkg["features"]["default"], serde_json::json!([]));
            assert_eq!(pkg["features"]["live-wgpu"], serde_json::json!(["egui", "trellis-egui/wgpu"]));
            for dep in allowed {
                let feature = dep.strip_prefix("trellis-").unwrap();
                assert_eq!(pkg["features"][feature], serde_json::json!([format!("dep:{dep}")]));
            }
        }
    }
}
