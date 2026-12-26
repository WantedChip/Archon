//! OASIS SARIF v2.1.0 diagnostic formatter for GitHub Code Scanning integration.
//!
//! Generates compliant Static Analysis Results Interchange Format (SARIF) v2.1.0 JSON payloads
//! according to the OASIS standard specification.

use std::collections::BTreeMap;

use archon_core::config::RuleSeverity;
use serde_json::{json, Value};

use super::{ReportContext, ReportFormatter};

/// OASIS SARIF v2.1.0 JSON formatter.
#[derive(Debug, Clone, Default)]
pub struct SarifFormatter;

impl SarifFormatter {
    /// Creates a new `SarifFormatter`.
    pub fn new() -> Self {
        Self
    }
}

impl ReportFormatter for SarifFormatter {
    fn format_report(&self, context: &ReportContext<'_>) -> anyhow::Result<String> {
        let mut rules_map: BTreeMap<String, Value> = BTreeMap::new();

        // 1. Ingest configured architectural rules
        for r in &context.config.rules {
            let id = r.name.clone().unwrap_or_else(|| {
                if !r.deny.is_empty() {
                    format!("{}-to-{}", r.from, r.deny.join("-"))
                } else if !r.allow.is_empty() {
                    format!("{}-allow-{}", r.from, r.allow.join("-"))
                } else if let Some(ref to) = r.to {
                    let mode = r
                        .mode
                        .map(|m| m.to_string())
                        .unwrap_or_else(|| "deny".to_string());
                    format!("{}-{mode}-{to}", r.from)
                } else {
                    format!("{}-rule", r.from)
                }
            });
            let name = r.name.clone().unwrap_or_else(|| id.clone());
            let level = match r.severity {
                RuleSeverity::Error => "error",
                RuleSeverity::Warn => "warning",
                RuleSeverity::Info => "note",
                RuleSeverity::Off => "none",
            };
            let desc = format!("Archon architectural boundary rule '{name}'");
            rules_map.insert(
                id.clone(),
                json!({
                    "id": id,
                    "name": name,
                    "shortDescription": { "text": desc },
                    "helpUri": "https://github.com/WantedChip/archon#rules",
                    "defaultConfiguration": {
                        "level": level
                    }
                }),
            );
        }

        // 2. Ingest built-in cycle rule if enabled
        if context.config.cycles.enabled {
            let level = match context.config.cycles.severity {
                RuleSeverity::Error => "error",
                RuleSeverity::Warn => "warning",
                RuleSeverity::Info => "note",
                RuleSeverity::Off => "none",
            };
            rules_map.insert(
                "cycles".to_string(),
                json!({
                    "id": "cycles",
                    "name": "CircularDependencies",
                    "shortDescription": { "text": "Disallows circular dependency loops between modules" },
                    "helpUri": "https://github.com/WantedChip/archon#cycles",
                    "defaultConfiguration": {
                        "level": level
                    }
                }),
            );
        }

        // 3. Ingest public API rule if enabled (including facade enforcement)
        let public_api_active = context.config.public_api.severity != RuleSeverity::Off
            && (context.config.public_api.enabled
                || context.config.public_api.enforce_layer_facades
                || context.config.layers.iter().any(|l| l.facade.is_some()));
        if public_api_active {
            let level = match context.config.public_api.severity {
                RuleSeverity::Error => "error",
                RuleSeverity::Warn => "warning",
                RuleSeverity::Info => "note",
                RuleSeverity::Off => "none",
            };
            rules_map.insert(
                "public-api".to_string(),
                json!({
                    "id": "public-api",
                    "name": "PublicApiEncapsulation",
                    "shortDescription": { "text": "Enforces public API facade encapsulation boundaries" },
                    "helpUri": "https://github.com/WantedChip/archon#public-api",
                    "defaultConfiguration": {
                        "level": level
                    }
                }),
            );
        }

        // 4. Ingest suppression rule
        rules_map.insert(
            "suppression".to_string(),
            json!({
                "id": "suppression",
                "name": "SuppressionDirectiveValidation",
                "shortDescription": { "text": "Enforces valid suppression comment directives with mandatory reasons" },
                "helpUri": "https://github.com/WantedChip/archon#suppression",
                "defaultConfiguration": {
                    "level": "error"
                }
            }),
        );

        // 5. Ingest any remaining rule IDs from violations
        let mut results = Vec::new();

        for v in context.violations {
            let rule_id = v.rule_name().unwrap_or("boundary-rule").to_string();
            let level = match v.severity() {
                RuleSeverity::Error => "error",
                RuleSeverity::Warn => "warning",
                RuleSeverity::Info => "note",
                RuleSeverity::Off => "none",
            };

            if !rules_map.contains_key(&rule_id) {
                rules_map.insert(
                    rule_id.clone(),
                    json!({
                        "id": rule_id,
                        "name": rule_id,
                        "shortDescription": { "text": format!("Archon rule '{rule_id}'") },
                        "helpUri": "https://github.com/WantedChip/archon#rules",
                        "defaultConfiguration": {
                            "level": level
                        }
                    }),
                );
            }

            let file_uri = normalize_sarif_uri(v.file_path());
            let line = v.line().unwrap_or(1);
            let col = v.column().unwrap_or(1);

            let (end_line, end_col) = if let Some(span) = v.span() {
                let el = span.end.line.max(line);
                let ec = if el == line {
                    span.end.column.max(col + 1)
                } else {
                    span.end.column.max(1)
                };
                (el, ec)
            } else {
                (line, col + 4)
            };

            let mut region_map = serde_json::Map::new();
            region_map.insert("startLine".to_string(), json!(line));
            region_map.insert("startColumn".to_string(), json!(col));
            region_map.insert("endLine".to_string(), json!(end_line));
            region_map.insert("endColumn".to_string(), json!(end_col));

            results.push(json!({
                "ruleId": rule_id,
                "level": level,
                "message": {
                    "text": v.message()
                },
                "locations": [
                    {
                        "physicalLocation": {
                            "artifactLocation": {
                                "uri": file_uri
                            },
                            "region": region_map
                        }
                    }
                ]
            }));
        }

        let sarif_rules: Vec<Value> = rules_map.into_values().collect();

        let sarif_payload = json!({
            "$schema": "https://raw.githubusercontent.com/oasis-tcs/sarif-spec/master/Schemata/sarif-schema-2.1.0.json",
            "version": "2.1.0",
            "runs": [
                {
                    "tool": {
                        "driver": {
                            "name": "Archon",
                            "version": env!("CARGO_PKG_VERSION"),
                            "informationUri": "https://github.com/WantedChip/archon",
                            "rules": sarif_rules
                        }
                    },
                    "results": results
                }
            ]
        });

        let serialized = serde_json::to_string_pretty(&sarif_payload)?;
        Ok(serialized)
    }
}

/// Normalizes file paths for SARIF artifact locations (using forward slashes).
fn normalize_sarif_uri(path: &str) -> String {
    let p = path.replace('\\', "/");
    if let Some(stripped) = p.strip_prefix("./") {
        stripped.to_string()
    } else {
        p
    }
}
