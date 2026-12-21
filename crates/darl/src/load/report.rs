//! Diagnostics as JSON, for tools: the shape `darl check-config --format
//! json` prints, one object per diagnostic, and bindings return; and a
//! SARIF log for code scanning, the one `--format sarif` prints.

use std::collections::BTreeSet;

use darl_core::diagnostic::{Code, Diagnostic, Label, Severity};
use darl_core::value::SourceMap;
use serde_json::{Value as JsonValue, json};

use super::codes::code_meaning;

// ========================================================================
// Constants
// ========================================================================

const SARIF_SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";
const SARIF_VERSION: &str = "2.1.0";
const SARIF_COLUMN_KIND: &str = "unicodeCodePoints";
/// Where each code's section is, from the repository's root, as a link.
const CODES_PAGE_PATH: &str = "blob/main/crates/darl/docs/codes.md";

// ========================================================================
// Data Structures
// ========================================================================

/// The program a SARIF log names as reporting its results: `darl`, or a
/// tool that checks configurations with this library.
pub struct SarifTool<'a> {
    /// A page about the tool, if it has one.
    pub information_uri: Option<&'a str>,
    pub name: &'a str,
    pub version: &'a str,
}

// ========================================================================
// JSON
// ========================================================================

/// `diagnostic` with its code, message, notes, and each label's file,
/// line, and column, counted from 1 in Unicode characters.
pub fn diagnostic_json(diagnostic: &Diagnostic, sources: &SourceMap) -> JsonValue {
    let labels: Vec<JsonValue> = diagnostic
        .labels
        .iter()
        .map(|label| label_json(label, sources))
        .collect();
    json!({
        "severity": diagnostic.severity.to_string(),
        "code": diagnostic.code.to_string(),
        "name": diagnostic.code.name(),
        "message": diagnostic.message,
        "labels": labels,
        "notes": diagnostic.notes,
    })
}

fn label_json(label: &Label, sources: &SourceMap) -> JsonValue {
    let source = sources.get(label.source);
    let start = source.locate(label.span.start);
    let end = source.locate(label.span.end);
    json!({
        "file": source.name(),
        "line": start.line,
        "column": start.column,
        "end_line": end.line,
        "end_column": end.column,
        "message": label.message,
    })
}

// ========================================================================
// SARIF
// ========================================================================

/// One SARIF 2.1.0 run by `tool`: a rule for each code reported, with its
/// meaning and a link to its section of `docs/codes.md`, and a result for
/// each diagnostic. Columns count Unicode characters, as diagnostics do.
pub fn sarif_log(diagnostics: &[Diagnostic], sources: &SourceMap, tool: &SarifTool) -> JsonValue {
    let codes: BTreeSet<Code> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect();
    let rules: Vec<JsonValue> = codes.iter().map(|code| sarif_rule(*code)).collect();
    let results: Vec<JsonValue> = diagnostics
        .iter()
        .map(|diagnostic| sarif_result(diagnostic, sources))
        .collect();
    let mut driver = json!({
        "name": tool.name,
        "version": tool.version,
        "rules": rules,
    });
    if let Some(uri) = tool.information_uri {
        driver["informationUri"] = json!(uri);
    }
    json!({
        "$schema": SARIF_SCHEMA,
        "version": SARIF_VERSION,
        "runs": [{
            "tool": { "driver": driver },
            "columnKind": SARIF_COLUMN_KIND,
            "results": results,
        }],
    })
}

fn sarif_rule(code: Code) -> JsonValue {
    let anchor = format!("{code}-{}", code.name()).to_lowercase();
    json!({
        "id": code.to_string(),
        "name": code.name(),
        "shortDescription": { "text": code_meaning(code).unwrap_or(code.name()) },
        "helpUri": format!("{}/{CODES_PAGE_PATH}#{anchor}", env!("CARGO_PKG_REPOSITORY")),
    })
}

fn sarif_result(diagnostic: &Diagnostic, sources: &SourceMap) -> JsonValue {
    let level = match diagnostic.severity {
        Severity::Error => "error",
        Severity::Info => "note",
        Severity::Warning => "warning",
    };
    let text = [diagnostic.message.as_str()]
        .into_iter()
        .chain(diagnostic.notes.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join("\n");
    let mut locations = diagnostic
        .labels
        .iter()
        .map(|label| sarif_location(label, sources));
    let primary: Vec<JsonValue> = locations.next().into_iter().collect();
    let related: Vec<JsonValue> = locations.collect();
    json!({
        "ruleId": diagnostic.code.to_string(),
        "level": level,
        "message": { "text": text },
        "locations": primary,
        "relatedLocations": related,
    })
}

fn sarif_location(label: &Label, sources: &SourceMap) -> JsonValue {
    let source = sources.get(label.source);
    let start = source.locate(label.span.start);
    let end = source.locate(label.span.end);
    let mut location = json!({
        "physicalLocation": {
            "artifactLocation": { "uri": source.name() },
            "region": {
                "startLine": start.line,
                "startColumn": start.column,
                "endLine": end.line,
                "endColumn": end.column,
            },
        },
    });
    if let Some(message) = &label.message {
        location["message"] = json!({ "text": message });
    }
    location
}
