//! Automated supply chain dependency audit and cargo-deny policy validation suite.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

#[test]
fn test_deny_toml_syntax_and_required_sections() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let workspace_root = Path::new(manifest_dir).parent().expect("workspace root");
    let deny_path = workspace_root.join("deny.toml");

    assert!(
        deny_path.exists(),
        "deny.toml must be present at workspace root: {:?}",
        deny_path
    );

    let content = fs::read_to_string(&deny_path).expect("read deny.toml");
    let parsed: toml::Value = toml::from_str(&content).expect("deny.toml must be valid TOML");

    // 1. Verify [graph] section
    let graph = parsed.get("graph").expect("missing [graph] section");
    assert!(
        graph.get("targets").is_some(),
        "[graph] must configure targets"
    );

    // 2. Verify [advisories] section
    let advisories = parsed
        .get("advisories")
        .expect("missing [advisories] section");
    assert_eq!(
        advisories.get("vulnerability").and_then(|v| v.as_str()),
        Some("deny"),
        "[advisories].vulnerability must be set to 'deny'"
    );
    assert_eq!(
        advisories.get("unsound").and_then(|v| v.as_str()),
        Some("deny"),
        "[advisories].unsound must be set to 'deny'"
    );

    // 3. Verify [licenses] section
    let licenses = parsed.get("licenses").expect("missing [licenses] section");
    assert_eq!(
        licenses.get("unlicensed").and_then(|v| v.as_str()),
        Some("deny"),
        "[licenses].unlicensed must be set to 'deny'"
    );

    let allowed_licenses: Vec<String> = licenses
        .get("allow")
        .and_then(|v| v.as_array())
        .expect("[licenses].allow must be an array")
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect();

    assert!(
        allowed_licenses.contains(&"MIT".to_string()),
        "MIT license must be permitted in deny.toml"
    );
    assert!(
        allowed_licenses.contains(&"Apache-2.0".to_string()),
        "Apache-2.0 license must be permitted in deny.toml"
    );
    assert!(
        allowed_licenses.contains(&"BSD-3-Clause".to_string()),
        "BSD-3-Clause license must be permitted in deny.toml"
    );
    assert!(
        allowed_licenses.contains(&"ISC".to_string()),
        "ISC license must be permitted in deny.toml"
    );

    // 4. Verify [bans] section
    let bans = parsed.get("bans").expect("missing [bans] section");
    assert_eq!(
        bans.get("wildcards").and_then(|v| v.as_str()),
        Some("deny"),
        "[bans].wildcards must be set to 'deny'"
    );
    assert!(
        bans.get("multiple-versions").is_some(),
        "[bans].multiple-versions must be configured"
    );
    assert!(
        bans.get("deny").is_some(),
        "[bans].deny list must be configured"
    );

    // 5. Verify [sources] section
    let sources = parsed.get("sources").expect("missing [sources] section");
    assert_eq!(
        sources.get("unknown-registry").and_then(|v| v.as_str()),
        Some("deny"),
        "[sources].unknown-registry must be set to 'deny'"
    );
    assert_eq!(
        sources.get("unknown-git").and_then(|v| v.as_str()),
        Some("deny"),
        "[sources].unknown-git must be set to 'deny'"
    );
}

#[test]
fn test_workspace_crates_dual_licensing_compliance() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let workspace_root = Path::new(manifest_dir).parent().expect("workspace root");

    let root_cargo =
        fs::read_to_string(workspace_root.join("Cargo.toml")).expect("read root Cargo.toml");
    let root_parsed: toml::Value = toml::from_str(&root_cargo).expect("parse root Cargo.toml");

    let workspace_license = root_parsed
        .get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("license"))
        .and_then(|l| l.as_str())
        .expect("root [workspace.package].license must be declared");

    assert_eq!(
        workspace_license, "MIT OR Apache-2.0",
        "Archon workspace must be dual-licensed under MIT OR Apache-2.0"
    );

    // Verify all member crate Cargo.tomls declare dual licensing or inherit workspace license
    let member_manifests = [
        "crates/archon-core/Cargo.toml",
        "crates/archon-parser/Cargo.toml",
        "crates/archon-cli/Cargo.toml",
        "crates/archon-lsp/Cargo.toml",
        "crates/archon-wasm/Cargo.toml",
        "benches/Cargo.toml",
        "benches/generator/Cargo.toml",
        "tests/Cargo.toml",
        "fuzz/Cargo.toml",
    ];

    for rel_path in &member_manifests {
        let path = workspace_root.join(rel_path);
        let content = fs::read_to_string(&path).unwrap_or_else(|_| panic!("read {:?}", path));
        let parsed: toml::Value =
            toml::from_str(&content).unwrap_or_else(|_| panic!("parse {:?}", path));

        let pkg = parsed.get("package").expect("manifest missing [package]");
        let license_explicit = pkg.get("license").and_then(|l| l.as_str());
        let license_workspace = pkg
            .get("license")
            .and_then(|l| l.get("workspace"))
            .and_then(|w| w.as_bool());

        let compliant =
            license_explicit == Some("MIT OR Apache-2.0") || license_workspace == Some(true);
        assert!(
            compliant,
            "Crate {:?} must have license = \"MIT OR Apache-2.0\" or license.workspace = true",
            rel_path
        );
    }
}

#[test]
fn test_no_banned_crates_in_dependency_tree() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let workspace_root = Path::new(manifest_dir).parent().expect("workspace root");

    let deny_path = workspace_root.join("deny.toml");
    let deny_content = fs::read_to_string(&deny_path).expect("read deny.toml");
    let deny_parsed: toml::Value = toml::from_str(&deny_content).expect("parse deny.toml");

    let banned_crates: HashSet<String> = deny_parsed
        .get("bans")
        .and_then(|b| b.get("deny"))
        .and_then(|d| d.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|entry| {
                    entry
                        .get("name")
                        .and_then(|n| n.as_str())
                        .map(|s| s.to_string())
                })
                .collect()
        })
        .unwrap_or_default();

    assert!(
        !banned_crates.is_empty(),
        "deny.toml must define banned crates in [bans].deny"
    );

    let lock_path = workspace_root.join("Cargo.lock");
    let lock_content = fs::read_to_string(&lock_path).expect("read Cargo.lock");
    let lock_parsed: toml::Value = toml::from_str(&lock_content).expect("parse Cargo.lock");

    let packages = lock_parsed
        .get("package")
        .and_then(|p| p.as_array())
        .expect("Cargo.lock [[package]] array");

    for pkg in packages {
        let name = pkg
            .get("name")
            .and_then(|n| n.as_str())
            .expect("package name");
        assert!(
            !banned_crates.contains(name),
            "Banned crate '{}' found in Cargo.lock dependency tree!",
            name
        );
    }
}

#[test]
fn test_duplicate_crates_accounted_for_in_deny_toml() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let workspace_root = Path::new(manifest_dir).parent().expect("workspace root");

    let lock_path = workspace_root.join("Cargo.lock");
    let lock_content = fs::read_to_string(&lock_path).expect("read Cargo.lock");
    let lock_parsed: toml::Value = toml::from_str(&lock_content).expect("parse Cargo.lock");

    let packages = lock_parsed
        .get("package")
        .and_then(|p| p.as_array())
        .expect("Cargo.lock [[package]] array");

    // Group packages by name to detect duplicate versions
    let mut crate_versions: HashMap<String, HashSet<String>> = HashMap::new();
    for pkg in packages {
        let name = pkg
            .get("name")
            .and_then(|n| n.as_str())
            .expect("package name");
        let version = pkg
            .get("version")
            .and_then(|v| v.as_str())
            .expect("package version");
        crate_versions
            .entry(name.to_string())
            .or_default()
            .insert(version.to_string());
    }

    let duplicate_crates: HashMap<String, HashSet<String>> = crate_versions
        .into_iter()
        .filter(|(_, versions)| versions.len() > 1)
        .collect();

    // Read deny.toml skip list
    let deny_path = workspace_root.join("deny.toml");
    let deny_content = fs::read_to_string(&deny_path).expect("read deny.toml");
    let deny_parsed: toml::Value = toml::from_str(&deny_content).expect("parse deny.toml");

    let skipped_names: HashSet<String> = deny_parsed
        .get("bans")
        .and_then(|b| b.get("skip"))
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|entry| {
                    entry
                        .get("name")
                        .and_then(|n| n.as_str())
                        .map(|s| s.to_string())
                })
                .collect()
        })
        .unwrap_or_default();

    for (name, versions) in &duplicate_crates {
        assert!(
            skipped_names.contains(name),
            "Duplicate crate '{}' with versions {:?} is not accounted for in deny.toml [bans].skip",
            name,
            versions
        );
    }
}
