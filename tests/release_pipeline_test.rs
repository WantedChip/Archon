use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn get_repo_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().unwrap().to_path_buf()
}

#[test]
fn test_release_workflow_yaml_syntax_and_schema() {
    let root = get_repo_root();
    let workflow_path = root.join(".github/workflows/release.yml");
    assert!(
        workflow_path.exists(),
        "Workflow file .github/workflows/release.yml must exist"
    );

    let content =
        fs::read_to_string(&workflow_path).expect("Failed to read .github/workflows/release.yml");

    // 1. Validate YAML syntax
    let yaml: serde_yaml::Value =
        serde_yaml::from_str(&content).expect("release.yml must be valid YAML");

    // 2. Validate Triggers
    let on = yaml.get("on").expect("Workflow must have 'on' trigger");
    let push = on.get("push").expect("Workflow must trigger on 'push'");
    let tags = push
        .get("tags")
        .and_then(|t| t.as_sequence())
        .expect("push must configure tags filter");

    let has_version_tag = tags.iter().any(|tag| {
        tag.as_str()
            .map(|s| s.contains("v*.*.*") || s.contains("v*"))
            .unwrap_or(false)
    });
    assert!(
        has_version_tag,
        "release.yml must trigger on version tag pushes (e.g. 'v*.*.*')"
    );

    assert!(
        on.get("workflow_dispatch").is_some(),
        "Workflow must support workflow_dispatch manual trigger"
    );

    // 3. Validate Permissions
    let permissions = yaml
        .get("permissions")
        .expect("Workflow must specify permissions");
    assert_eq!(
        permissions.get("contents").and_then(|c| c.as_str()),
        Some("write"),
        "Workflow requires 'contents: write' permission to create releases and upload assets"
    );

    // 4. Validate Jobs
    let jobs = yaml
        .get("jobs")
        .and_then(|j| j.as_mapping())
        .expect("Workflow must define jobs");

    assert!(
        jobs.contains_key("build-and-package"),
        "Workflow must define 'build-and-package' matrix job"
    );
    assert!(
        jobs.contains_key("publish-release"),
        "Workflow must define 'publish-release' job"
    );

    // 5. Validate Matrix Targets (all 7 major tier-1 targets)
    let build_job = jobs.get("build-and-package").unwrap();

    let strategy = build_job
        .get("strategy")
        .expect("build-and-package must have strategy matrix");
    let matrix = strategy.get("matrix").expect("strategy must define matrix");
    let include = matrix
        .get("include")
        .and_then(|i| i.as_sequence())
        .expect("matrix must use include array for target definitions");

    let expected_targets = [
        "x86_64-unknown-linux-gnu",
        "x86_64-unknown-linux-musl",
        "aarch64-unknown-linux-gnu",
        "aarch64-unknown-linux-musl",
        "x86_64-apple-darwin",
        "aarch64-apple-darwin",
        "x86_64-pc-windows-msvc",
    ];

    let mut configured_targets = Vec::new();
    for entry in include {
        if let Some(target) = entry.get("target").and_then(|t| t.as_str()) {
            configured_targets.push(target);

            // Verify OS runner is specified
            assert!(
                entry.get("os").is_some(),
                "Target {target} must specify 'os' runner"
            );
            // Verify archive format is specified
            let format = entry
                .get("archive_format")
                .and_then(|f| f.as_str())
                .unwrap_or("");
            if target.contains("windows") {
                assert_eq!(
                    format, "zip",
                    "Windows target {target} must use zip archive format"
                );
            } else {
                assert_eq!(
                    format, "tar.gz",
                    "Unix target {target} must use tar.gz archive format"
                );
            }
        }
    }

    for expected in expected_targets {
        assert!(
            configured_targets.contains(&expected),
            "Matrix build missing required tier-1 target: {expected}"
        );
    }
    assert_eq!(
        configured_targets.len(),
        7,
        "Matrix build must have exactly the 7 tier-1 targets configured"
    );

    // 6. Verify Build, Hardening, and Packaging Steps in content
    assert!(
        !content.contains("macos-13"),
        "release.yml must not use retired macos-13 runner"
    );
    assert!(
        !content.contains("Install musl-tools"),
        "release.yml must not include dead musl-tools install step"
    );
    assert!(
        content.contains("cargo install cross --version"),
        "release.yml must pin cross installation to an explicit version"
    );
    assert!(
        !content.contains("run: |\n          if [ -n \"${{ github.event.inputs.tag }}\""),
        "release.yml must pass untrusted tag inputs via env: rather than direct run: interpolation"
    );
    assert!(
        content.contains("TAG_INPUT: ${{ inputs.tag }}"),
        "release.yml must bind inputs.tag via env: TAG_INPUT"
    );
    assert!(
        content.contains("RELEASE_TAG: ${{ steps.vars.outputs.tag }}"),
        "release.yml must bind steps.vars.outputs.tag via env: RELEASE_TAG"
    );
    assert!(
        content.contains("cargo build --release --locked --bin archon"),
        "release.yml must build release locked archon CLI binary"
    );
    assert!(
        content.contains("LICENSE"),
        "release.yml packaging must include LICENSE"
    );
    assert!(
        content.contains("README.md"),
        "release.yml packaging must include README.md"
    );
    assert!(
        content.contains("SHA256SUMS.txt"),
        "release.yml must generate SHA256SUMS.txt"
    );
    assert!(
        content.contains("softprops/action-gh-release"),
        "release.yml must draft GitHub Release with artifacts"
    );
    assert!(
        content.contains("draft: true"),
        "release.yml must draft the release for human review before publishing"
    );
}

#[test]
fn test_release_packaging_scripts_exist() {
    let root = get_repo_root();

    // 1. scripts/release-package.sh
    let sh_path = root.join("scripts/release-package.sh");
    assert!(
        sh_path.exists(),
        "scripts/release-package.sh must exist on disk"
    );
    let sh_content = fs::read_to_string(&sh_path).unwrap();
    assert!(
        sh_content.contains("#!/usr/bin/env bash"),
        "release-package.sh must have bash shebang"
    );
    assert!(
        sh_content.contains("archon"),
        "release-package.sh must handle archon binary"
    );
    assert!(
        sh_content.contains("LICENSE"),
        "release-package.sh must package LICENSE"
    );
    assert!(
        sh_content.contains("README.md"),
        "release-package.sh must package README.md"
    );
    assert!(
        sh_content.contains("SHA256SUMS.txt"),
        "release-package.sh must update SHA256SUMS.txt"
    );
    assert!(
        sh_content.contains("cargo build --release --locked --bin archon --target"),
        "release-package.sh must always pass --target to cargo build"
    );

    // 2. scripts/release-package.ps1
    let ps1_path = root.join("scripts/release-package.ps1");
    assert!(
        ps1_path.exists(),
        "scripts/release-package.ps1 must exist on disk"
    );
    let ps1_content = fs::read_to_string(&ps1_path).unwrap();
    assert!(
        ps1_content.contains("x86_64-pc-windows-msvc"),
        "release-package.ps1 must support Windows MSVC target"
    );
    assert!(
        ps1_content.contains("Compress-Archive"),
        "release-package.ps1 must compress Windows archive"
    );
    assert!(
        ps1_content.contains("tar -czf"),
        "release-package.ps1 must support .tar.gz for Unix targets"
    );
    assert!(
        ps1_content.contains("cargo build --release --locked --bin archon --target $Target"),
        "release-package.ps1 must pass --target to cargo build"
    );
    assert!(
        ps1_content.contains("Get-FileHash"),
        "release-package.ps1 must compute SHA256 using Get-FileHash"
    );
    assert!(
        ps1_content.contains("SHA256SUMS.txt"),
        "release-package.ps1 must generate SHA256SUMS.txt"
    );

    // 3. scripts/install.sh
    let install_sh = root.join("scripts/install.sh");
    assert!(install_sh.exists(), "scripts/install.sh must exist");
    let install_sh_content = fs::read_to_string(&install_sh).unwrap();
    assert!(
        install_sh_content.contains("WantedChip/archon"),
        "install.sh must download from official repository"
    );
    assert!(
        install_sh_content.contains("SHA256SUMS.txt"),
        "install.sh must verify checksum against SHA256SUMS.txt"
    );
    assert!(
        install_sh_content.contains("awk -v f=\"${ARCHIVE_NAME}\""),
        "install.sh must use exact filename matching for SHA256SUMS.txt"
    );
    assert!(
        install_sh_content.contains("Refusing to install unverified binary"),
        "install.sh must fail closed when SHA256SUMS.txt download or lookup fails"
    );

    // 4. scripts/install.ps1
    let install_ps1 = root.join("scripts/install.ps1");
    assert!(install_ps1.exists(), "scripts/install.ps1 must exist");
    let install_ps1_content = fs::read_to_string(&install_ps1).unwrap();
    assert!(
        install_ps1_content.contains("WantedChip/archon"),
        "install.ps1 must download from official repository"
    );
    assert!(
        install_ps1_content.contains("Get-FileHash"),
        "install.ps1 must verify SHA256 checksum"
    );
    assert!(
        install_ps1_content.contains("aarch64-pc-windows-msvc"),
        "install.ps1 must detect ARM64 Windows target"
    );
    assert!(
        install_ps1_content.contains("Refusing to install unverified binary"),
        "install.ps1 must fail closed when SHA256SUMS.txt download or lookup fails"
    );
    assert!(
        install_ps1_content.contains("$PathEntries -notcontains $NormalizedInstallDir"),
        "install.ps1 must check PATH membership via exact normalized entry comparison"
    );
}

#[test]
fn test_local_packaging_execution_and_checksum() {
    let root = get_repo_root();
    let temp_dir = tempfile::tempdir().expect("Failed to create tempdir");
    let out_dir = temp_dir.path().join("dist");

    // Create a mock archon executable for packaging verification test
    let mock_bin_dir = temp_dir.path().join("mock_target/release");
    fs::create_dir_all(&mock_bin_dir).unwrap();

    let is_windows = cfg!(target_os = "windows");
    let bin_name = if is_windows { "archon.exe" } else { "archon" };
    let mock_bin = mock_bin_dir.join(bin_name);

    fs::write(
        &mock_bin,
        b"MZ_MOCK_ARCHON_BINARY_BYTES_FOR_PACKAGING_VERIFICATION_TEST",
    )
    .unwrap();

    let target = if is_windows {
        "x86_64-pc-windows-msvc"
    } else if cfg!(target_os = "macos") {
        "x86_64-apple-darwin"
    } else {
        "x86_64-unknown-linux-gnu"
    };

    let version = "1.0.0";

    if is_windows {
        // Execute scripts/release-package.ps1
        let ps1_script = root.join("scripts/release-package.ps1");
        let output = Command::new("powershell")
            .arg("-NoProfile")
            .arg("-ExecutionPolicy")
            .arg("Bypass")
            .arg("-File")
            .arg(&ps1_script)
            .arg("-Target")
            .arg(target)
            .arg("-Version")
            .arg(version)
            .arg("-BinaryPath")
            .arg(&mock_bin)
            .arg("-OutDir")
            .arg(&out_dir)
            .arg("-SkipBuild")
            .output()
            .expect("Failed to execute release-package.ps1");

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "release-package.ps1 failed!\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}"
        );

        // Verify output files
        let archive_name = format!("archon-v{version}-{target}.zip");
        let archive_path = out_dir.join(&archive_name);
        assert!(
            archive_path.exists(),
            "Archive {archive_name} must be created in {out_dir:?}"
        );

        let sha_path = out_dir.join(format!("{archive_name}.sha256"));
        assert!(
            sha_path.exists(),
            "Checksum file {sha_path:?} must be created"
        );
        let sha_content = fs::read_to_string(&sha_path).unwrap();
        let tokens: Vec<&str> = sha_content.split_whitespace().collect();
        assert_eq!(tokens.len(), 2);
        let hash = tokens[0];
        assert_eq!(
            hash.len(),
            64,
            "SHA256 must be a 64-character hexadecimal string"
        );
        assert_eq!(tokens[1], archive_name);

        let unified_path = out_dir.join("SHA256SUMS.txt");
        assert!(
            unified_path.exists(),
            "Unified SHA256SUMS.txt must be created"
        );
        let unified_content = fs::read_to_string(&unified_path).unwrap();
        assert!(
            unified_content.contains(&archive_name),
            "SHA256SUMS.txt must contain the archive"
        );
        assert!(
            unified_content.contains(hash),
            "SHA256SUMS.txt must contain the computed hash"
        );
    } else {
        // Execute scripts/release-package.sh
        let sh_script = root.join("scripts/release-package.sh");
        let output = Command::new("bash")
            .arg(&sh_script)
            .arg("--target")
            .arg(target)
            .arg("--version")
            .arg(version)
            .arg("--binary")
            .arg(&mock_bin)
            .arg("--out-dir")
            .arg(&out_dir)
            .arg("--skip-build")
            .output()
            .expect("Failed to execute release-package.sh");

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "release-package.sh failed!\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}"
        );

        // Verify output files
        let archive_name = format!("archon-v{version}-{target}.tar.gz");
        let archive_path = out_dir.join(&archive_name);
        assert!(
            archive_path.exists(),
            "Archive {archive_name} must be created in {out_dir:?}"
        );

        let sha_path = out_dir.join(format!("{archive_name}.sha256"));
        assert!(sha_path.exists(), "Checksum file must be created");
        let sha_content = fs::read_to_string(&sha_path).unwrap();
        let tokens: Vec<&str> = sha_content.split_whitespace().collect();
        assert_eq!(tokens.len(), 2);
        let hash = tokens[0];
        assert_eq!(hash.len(), 64);
        assert_eq!(tokens[1], archive_name);

        let unified_path = out_dir.join("SHA256SUMS.txt");
        assert!(unified_path.exists(), "Unified SHA256SUMS.txt must exist");
    }
}

#[test]
fn test_installation_documentation_completeness() {
    let root = get_repo_root();

    // 1. apps/web/src/docs/installation.md
    let install_md_path = root.join("apps/web/src/docs/installation.md");
    assert!(
        install_md_path.exists(),
        "apps/web/src/docs/installation.md must exist"
    );

    let install_md = fs::read_to_string(&install_md_path)
        .expect("Failed to read apps/web/src/docs/installation.md");

    // Verify GitHub raw installer scripts (no requirement for unreleased archon.dev/Homebrew/npm URLs)
    assert!(
        install_md.contains("scripts/install.sh"),
        "installation.md must document scripts/install.sh"
    );
    assert!(
        install_md.contains("scripts/install.ps1"),
        "installation.md must document scripts/install.ps1"
    );

    // Verify Cargo / building from source
    assert!(
        install_md.contains("cargo install archon-cli --locked"),
        "installation.md must document Cargo install"
    );
    assert!(
        install_md.contains("cargo build --release --locked --bin archon"),
        "installation.md must document building from source"
    );

    // Verify direct pre-compiled binary download and verification
    assert!(
        install_md.contains("SHA256SUMS.txt"),
        "installation.md must document SHA256SUMS.txt verification"
    );
    assert!(
        install_md.contains("sha256sum --check"),
        "installation.md must document Linux sha256sum verification"
    );
    assert!(
        install_md.contains("shasum -a 256"),
        "installation.md must document macOS shasum verification"
    );
    assert!(
        install_md.contains("Get-FileHash"),
        "installation.md must document Windows Get-FileHash verification"
    );

    // Verify all 7 tier-1 targets are documented in the target matrix
    let expected_targets = [
        "x86_64-unknown-linux-gnu",
        "x86_64-unknown-linux-musl",
        "aarch64-unknown-linux-gnu",
        "aarch64-unknown-linux-musl",
        "x86_64-apple-darwin",
        "aarch64-apple-darwin",
        "x86_64-pc-windows-msvc",
    ];

    for target in expected_targets {
        assert!(
            install_md.contains(target),
            "installation.md must document target triple: {target}"
        );
    }

    // 2. apps/web/src/docs/getting-started.md
    let getting_started_path = root.join("apps/web/src/docs/getting-started.md");
    let getting_started_md = fs::read_to_string(&getting_started_path).unwrap();

    assert!(
        getting_started_md.contains("cargo build --release --locked --bin archon")
            || getting_started_md.contains("cargo install archon-cli --locked"),
        "getting-started.md must document building/installing with Cargo"
    );
    assert!(
        getting_started_md.contains("SHA256SUMS.txt"),
        "getting-started.md must document SHA256 checksums"
    );
}
