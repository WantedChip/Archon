use std::fs;
use std::time::Instant;

use archon_core::config::ArchonConfig;
use archon_core::graph::CodeGraphBuilder;
use archon_core::rules::RuleEngine;
use archon_parser::languages::{
    GoParser, LanguageParser, PythonParser, RustParser, TypeScriptParser,
};
use archon_parser::resolver::{ResolvedTarget, ResolverFactory};
use generator::cli::{GeneratorArgs, SupportedLanguage};
use generator::generator::MonorepoGenerator;

#[test]
fn test_cli_argument_parsing() {
    let default_args = GeneratorArgs {
        loc: 100_000,
        packages: 20,
        languages: "ts,py,go,rs".to_string(),
        output_dir: "fixtures/monorepo_100k".into(),
        seed: 42,
        validate: false,
    };

    let langs = default_args.parse_languages().expect("languages parse");
    assert_eq!(langs.len(), 4);
    assert_eq!(langs[0], SupportedLanguage::TypeScript);
    assert_eq!(langs[1], SupportedLanguage::Python);
    assert_eq!(langs[2], SupportedLanguage::Go);
    assert_eq!(langs[3], SupportedLanguage::Rust);

    // Custom languages
    let custom_args = GeneratorArgs {
        loc: 10_000,
        packages: 4,
        languages: "ts,python".to_string(),
        output_dir: "fixtures/test".into(),
        seed: 123,
        validate: false,
    };
    let custom_langs = custom_args.parse_languages().expect("custom langs parse");
    assert_eq!(custom_langs.len(), 2);
    assert_eq!(custom_langs[0], SupportedLanguage::TypeScript);
    assert_eq!(custom_langs[1], SupportedLanguage::Python);

    // Invalid language
    let invalid_args = GeneratorArgs {
        loc: 10_000,
        packages: 4,
        languages: "ruby,kotlin".to_string(),
        output_dir: "fixtures/test".into(),
        seed: 123,
        validate: false,
    };
    assert!(invalid_args.parse_languages().is_err());
}

#[test]
fn test_deterministic_reproducibility() {
    let temp_dir_a = tempfile::tempdir().expect("temp dir a");
    let temp_dir_b = tempfile::tempdir().expect("temp dir b");

    let args_a = GeneratorArgs {
        loc: 10_000,
        packages: 8,
        languages: "ts,py,go,rs".to_string(),
        output_dir: temp_dir_a.path().to_path_buf(),
        seed: 42,
        validate: false,
    };

    let args_b = GeneratorArgs {
        loc: 10_000,
        packages: 8,
        languages: "ts,py,go,rs".to_string(),
        output_dir: temp_dir_b.path().to_path_buf(),
        seed: 42,
        validate: false,
    };

    let gen_a = MonorepoGenerator::new(args_a);
    let gen_b = MonorepoGenerator::new(args_b);

    let (files_a, report_a) = gen_a.generate_files().expect("generate a");
    let (files_b, report_b) = gen_b.generate_files().expect("generate b");

    assert_eq!(files_a.len(), files_b.len());
    assert_eq!(report_a.total_loc, report_b.total_loc);

    for (fa, fb) in files_a.iter().zip(files_b.iter()) {
        assert_eq!(fa.path, fb.path, "Paths must match in deterministic order");
        assert_eq!(
            fa.content, fb.content,
            "File content must be byte-for-byte identical for {}",
            fa.path
        );
    }
}

#[test]
fn test_loc_scaling_and_distribution() {
    let args = GeneratorArgs {
        loc: 25_000,
        packages: 12,
        languages: "ts,py,go,rs".to_string(),
        output_dir: "fixtures/monorepo_25k".into(),
        seed: 42,
        validate: false,
    };

    let generator = MonorepoGenerator::new(args);
    let (_files, report) = generator.generate_files().expect("generate files");

    assert!(
        report.total_loc >= 25_000,
        "Total LOC {} must meet or exceed target 25,000",
        report.total_loc
    );
    assert_eq!(report.packages_count, 12);

    // Verify all 4 languages have significant LOC representation
    assert!(report.language_loc.get("TypeScript").copied().unwrap_or(0) >= 3_000);
    assert!(report.language_loc.get("Python").copied().unwrap_or(0) >= 3_000);
    assert!(report.language_loc.get("Go").copied().unwrap_or(0) >= 3_000);
    assert!(report.language_loc.get("Rust").copied().unwrap_or(0) >= 3_000);
}

#[test]
fn test_clean_architecture_configs_and_structure() {
    let args = GeneratorArgs {
        loc: 5_000,
        packages: 4,
        languages: "ts,py,go,rs".to_string(),
        output_dir: "fixtures/monorepo_5k".into(),
        seed: 42,
        validate: false,
    };

    let generator = MonorepoGenerator::new(args);
    let (files, _report) = generator.generate_files().expect("generate files");

    // Verify root archon.config.json
    let config_file = files
        .iter()
        .find(|f| f.path == "archon.config.json")
        .expect("archon.config.json present");
    let archon_config: ArchonConfig =
        serde_json::from_str(&config_file.content).expect("Valid ArchonConfig JSON");
    assert_eq!(archon_config.layers.len(), 4);
    assert_eq!(archon_config.rules.len(), 4);
    assert!(archon_config.cycles.enabled);

    // Verify root Cargo.toml
    assert!(files.iter().any(|f| f.path == "Cargo.toml"));

    // Verify package configs across languages
    assert!(files
        .iter()
        .any(|f| f.path == "packages/pkg_00_ts/package.json"));
    assert!(files
        .iter()
        .any(|f| f.path == "packages/pkg_00_ts/tsconfig.json"));
    assert!(files
        .iter()
        .any(|f| f.path == "packages/pkg_01_py/pyproject.toml"));
    assert!(files.iter().any(|f| f.path == "packages/pkg_02_go/go.mod"));
    assert!(files
        .iter()
        .any(|f| f.path == "packages/pkg_03_rs/Cargo.toml"));
}

#[test]
fn test_tree_sitter_parser_validation() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let args = GeneratorArgs {
        loc: 8_000,
        packages: 4,
        languages: "ts,py,go,rs".to_string(),
        output_dir: temp_dir.path().to_path_buf(),
        seed: 42,
        validate: true,
    };

    let generator = MonorepoGenerator::new(args);
    let report = generator
        .generate()
        .expect("generation and validation succeeded");

    assert!(report.total_loc >= 8_000);
    assert_eq!(report.packages_count, 4);

    let ts_parser = TypeScriptParser::new();
    let py_parser = PythonParser::new();
    let go_parser = GoParser::new();
    let rs_parser = RustParser::new();

    // Verify individual files parse cleanly without syntax errors
    let (files, _) = generator.generate_files().expect("files");
    for file in &files {
        let full_path = temp_dir.path().join(&file.path);
        if file.path.ends_with(".ts") || file.path.ends_with(".tsx") {
            let res = ts_parser
                .parse(&full_path.to_string_lossy(), &file.content)
                .expect("TS parses");
            assert!(!res.has_errors(), "TS file {} had syntax errors", file.path);
        } else if file.path.ends_with(".py") {
            let res = py_parser
                .parse(&full_path.to_string_lossy(), &file.content)
                .expect("Py parses");
            assert!(!res.has_errors(), "Py file {} had syntax errors", file.path);
        } else if file.path.ends_with(".go") {
            let res = go_parser
                .parse(&full_path.to_string_lossy(), &file.content)
                .expect("Go parses");
            assert!(!res.has_errors(), "Go file {} had syntax errors", file.path);
        } else if file.path.ends_with(".rs") {
            let res = rs_parser
                .parse(&full_path.to_string_lossy(), &file.content)
                .expect("Rust parses");
            assert!(
                !res.has_errors(),
                "Rust file {} had syntax errors",
                file.path
            );
        }
    }
}

#[test]
fn test_injected_violations_and_cycles() {
    let args = GeneratorArgs {
        loc: 15_000,
        packages: 20,
        languages: "ts,py,go,rs".to_string(),
        output_dir: "fixtures/monorepo_violations".into(),
        seed: 42,
        validate: false,
    };

    let generator = MonorepoGenerator::new(args);
    let (_files, report) = generator.generate_files().expect("generate");

    // Must inject exactly 5 intentional domain leaks
    assert_eq!(
        report.domain_leaks.len(),
        5,
        "Expected exactly 5 domain leaks"
    );
    assert!(report
        .domain_leaks
        .iter()
        .any(|p| p.contains("pkg_00_ts/src/domain/leak.ts")));
    assert!(report
        .domain_leaks
        .iter()
        .any(|p| p.contains("pkg_01_py/domain/leak.py")));
    assert!(report
        .domain_leaks
        .iter()
        .any(|p| p.contains("pkg_02_go/domain/leak.go")));
    assert!(report
        .domain_leaks
        .iter()
        .any(|p| p.contains("pkg_03_rs/src/domain/leak.rs")));
    assert!(report
        .domain_leaks
        .iter()
        .any(|p| p.contains("pkg_04_ts/src/domain/leak.ts")));

    // Must inject exactly 2 circular dependency loops (4 cycle step files)
    assert_eq!(
        report.cycle_traps.len(),
        4,
        "Expected exactly 2 cycles (4 participant files)"
    );
    assert!(report
        .cycle_traps
        .iter()
        .any(|p| p.contains("pkg_00_ts/src/application/cycle_a.ts")));
    assert!(report
        .cycle_traps
        .iter()
        .any(|p| p.contains("pkg_00_ts/src/application/cycle_b.ts")));
    assert!(report
        .cycle_traps
        .iter()
        .any(|p| p.contains("pkg_01_py/application/cycle_a.py")));
    assert!(report
        .cycle_traps
        .iter()
        .any(|p| p.contains("pkg_01_py/application/cycle_b.py")));
}

#[test]
fn test_rule_engine_boundary_and_cycle_detection() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let args = GeneratorArgs {
        loc: 10_000,
        packages: 8,
        languages: "ts,py,go,rs".to_string(),
        output_dir: temp_dir.path().to_path_buf(),
        seed: 42,
        validate: false,
    };

    let generator = MonorepoGenerator::new(args);
    let _report = generator.generate().expect("generate to disk");

    // Load archon.config.json
    let config_content =
        fs::read_to_string(temp_dir.path().join("archon.config.json")).expect("read config");
    let config: ArchonConfig = serde_json::from_str(&config_content).expect("parse config");

    let engine = RuleEngine::new(config).expect("init rule engine");
    let mut builder = CodeGraphBuilder::new();

    let ts_parser = TypeScriptParser::new();
    let py_parser = PythonParser::new();
    let go_parser = GoParser::new();
    let rs_parser = RustParser::new();

    let (files, _) = generator.generate_files().expect("files");

    for file in &files {
        let abs_path = temp_dir.path().join(&file.path);
        let parse_result = if file.path.ends_with(".ts") || file.path.ends_with(".tsx") {
            ts_parser
                .parse(&abs_path.to_string_lossy(), &file.content)
                .ok()
        } else if file.path.ends_with(".py") {
            py_parser
                .parse(&abs_path.to_string_lossy(), &file.content)
                .ok()
        } else if file.path.ends_with(".go") {
            go_parser
                .parse(&abs_path.to_string_lossy(), &file.content)
                .ok()
        } else if file.path.ends_with(".rs") {
            rs_parser
                .parse(&abs_path.to_string_lossy(), &file.content)
                .ok()
        } else {
            None
        };

        if let Some(pr) = parse_result {
            let resolver = ResolverFactory::for_file(&abs_path, temp_dir.path()).ok();
            let mut deps = Vec::with_capacity(pr.dependencies.len());

            for dep in &pr.dependencies {
                let resolved = if let Some(ref res) = resolver {
                    match res.resolve(&abs_path, &dep.target) {
                        Ok(r) => match r.target {
                            ResolvedTarget::File(p) => {
                                if let Ok(rel) = p.strip_prefix(temp_dir.path()) {
                                    rel.to_string_lossy().replace('\\', "/")
                                } else {
                                    p.to_string_lossy().replace('\\', "/")
                                }
                            }
                            ResolvedTarget::Directory(p) => {
                                let rel = if let Ok(rel) = p.strip_prefix(temp_dir.path()) {
                                    rel.to_string_lossy().replace('\\', "/")
                                } else {
                                    p.to_string_lossy().replace('\\', "/")
                                };
                                builder.add_file(&rel, None);
                                rel
                            }
                            ResolvedTarget::External(e) => e,
                        },
                        Err(_) => dep.target.clone(),
                    }
                } else {
                    dep.target.clone()
                };
                deps.push((resolved, dep.kind, Some(dep.span)));
            }

            builder
                .ingest_file(&file.path, &pr.entities, &deps, None)
                .expect("ingest file");
        }
    }

    let mut graph = builder.build();
    engine.assign_layers(&mut graph);

    // Evaluate architectural boundary violations
    let boundary_violations = engine.check_boundaries(&graph);

    // Every domain leak must trigger a domain-isolation violation
    let domain_isolation_violations: Vec<_> = boundary_violations
        .iter()
        .filter(|v| v.rule_name.as_deref() == Some("domain-isolation"))
        .collect();
    assert_eq!(
        domain_isolation_violations.len(),
        5,
        "Expected exactly 5 domain isolation violations, found: {:?}",
        domain_isolation_violations
    );

    // Evaluate circular dependency cycles
    let cycle_violations = engine.check_cycles(&graph);
    assert_eq!(
        cycle_violations.len(),
        2,
        "Expected exactly 2 circular dependency violations, found: {:?}",
        cycle_violations
    );
}

#[test]
fn test_100k_loc_performance_under_3_seconds() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let args = GeneratorArgs {
        loc: 100_000,
        packages: 20,
        languages: "ts,py,go,rs".to_string(),
        output_dir: temp_dir.path().to_path_buf(),
        seed: 42,
        validate: false,
    };

    let start = Instant::now();
    let generator = MonorepoGenerator::new(args);
    let report = generator.generate().expect("100k LOC generation");
    let elapsed = start.elapsed();

    assert!(
        report.total_loc >= 100_000,
        "Generated LOC {} must be at least 100,000",
        report.total_loc
    );
    assert_eq!(report.packages_count, 20);
    assert!(
        elapsed.as_millis() < 3000,
        "100k LOC generation took {} ms, must be under 3000 ms (3 seconds)",
        elapsed.as_millis()
    );

    println!(
        "Successfully generated {} LOC across {} files in {} ms (< 3000 ms)",
        report.total_loc,
        report.files_count,
        elapsed.as_millis()
    );
}
