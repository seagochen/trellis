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
    assert_eq!(packages.len(), 5);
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
            "trellis-i18n" => &["fluent-bundle"],
            "trellis-fonts" => &["skrifa"],
            "trellis-winframe" => &["raw-window-handle", "windows-sys"],
            "trellis-egui" => &["egui", "trellis-i18n", "trellis-fonts", "trellis-winframe"],
            "trellis" => &["trellis-i18n", "trellis-fonts", "trellis-winframe", "trellis-egui"],
            _ => panic!("unexpected crate {name}"),
        };
        for dep in pkg["dependencies"].as_array().unwrap() {
            let target = dep["name"].as_str().unwrap();
            if dep["kind"] == "dev"
                && matches!((name, target), ("trellis", "serde_json") | ("trellis-fonts", "trellis-i18n"))
            {
                continue;
            }
            assert!(allowed.contains(&target), "{name} depends on {target}");
        }
        if name == "trellis" {
            assert_eq!(pkg["features"]["default"], serde_json::json!([]));
            for dep in allowed {
                let feature = dep.strip_prefix("trellis-").unwrap();
                assert_eq!(pkg["features"][feature], serde_json::json!([format!("dep:{dep}")]));
            }
        }
    }
}
