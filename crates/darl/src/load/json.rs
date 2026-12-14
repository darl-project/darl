//! Checking a JSON value a program holds, such as arguments a language
//! model wrote for a tool, against a schema loaded once and reused for
//! every value, with no files read.

use darl_core::schema::Schema;
use darl_core::sema::{CheckOutcome, check};
use darl_core::value::{Format, Source, SourceMap};
use darl_json::parse_json;
use serde_json::Value as JsonValue;

// ========================================================================
// Checking
// ========================================================================

/// Checks `json` against `schema`, which should already pass schema
/// validation, as `check-config` checks a JSON file. The value is written
/// as JSON text and added to `sources` as `name`, so diagnostics point
/// into that text; a value beyond the reader's limits, such as nesting too
/// deep, is reported in the outcome with no checked value.
///
/// Load the schema once, with `load_schema_text` and `validate_schema`
/// from `darl::sema`, and check each value with it. Checking each value
/// against a clone of the `SourceMap` the schema was loaded into keeps the
/// labels into the schema renderable, and the map from growing with every
/// value checked.
pub fn check_json(
    sources: &mut SourceMap,
    name: &str,
    json: &JsonValue,
    schema: &Schema,
) -> CheckOutcome {
    let text = json.to_string();
    let id = sources.add(Source::new(name, Format::Json, &*text));
    match parse_json(id, &text) {
        Ok(value) => check(&value, schema),
        Err(diagnostic) => CheckOutcome {
            contracts: Vec::new(),
            diagnostics: vec![diagnostic],
            proved: 0,
            value: None,
        },
    }
}

// ========================================================================
// Tests
// ========================================================================

#[cfg(test)]
mod tests {
    use darl_core::diagnostic::codes::NESTING_TOO_DEEP;
    use darl_core::diagnostic::render_compact;
    use darl_core::sema::{Inline, load_schema_text, validate_schema};
    use darl_core::value::ValueKind;
    use serde_json::json;

    use super::*;

    const SCHEMA: &str = "effort: enum { low, medium, high } = medium\npath: String\n";

    /// The schema and the map it was loaded into.
    fn load(text: &str) -> (Schema, SourceMap) {
        let mut sources = SourceMap::new();
        let inline = Inline {
            origin: "tool.schema.darl",
            text,
        };
        let schema = load_schema_text(&mut sources, inline, None)
            .unwrap()
            .unwrap();
        assert!(validate_schema(&schema).is_empty());
        (schema, sources)
    }

    #[test]
    fn test_check_json_reuses_one_schema_for_every_value() {
        let (schema, sources) = load(SCHEMA);
        let mut first = sources.clone();
        let passed = check_json(&mut first, "call.json", &json!({ "path": "a" }), &schema);
        assert!(passed.diagnostics.is_empty(), "{:?}", passed.diagnostics);
        let ValueKind::Object(object) = passed.value.unwrap().kind else {
            panic!("an object");
        };
        assert_eq!(
            object.get("effort").unwrap().value.kind,
            ValueKind::Symbol("medium".to_owned()),
            "the default is filled in"
        );
        let mut second = sources.clone();
        let call = json!({ "effort": "hgih", "path": "a" });
        let failed = check_json(&mut second, "call.json", &call, &schema);
        let rendered: Vec<String> = failed.diagnostics.iter().map(render_compact).collect();
        assert_eq!(
            rendered,
            [
                "error[DRL2005 not-in-enum]: `effort`: \"hgih\" is not one of low, medium, high; \
                 did you mean `high`?"
            ]
        );
        assert!(failed.value.is_none());
    }

    #[test]
    fn test_check_json_reports_a_value_beyond_the_reader_limits() {
        let (schema, mut sources) = load("data: Any\n");
        let deep = (0..1000).fold(json!(0), |inner, _| json!([inner]));
        let outcome = check_json(&mut sources, "call.json", &json!({ "data": deep }), &schema);
        let codes: Vec<_> = outcome.diagnostics.iter().map(|d| d.code).collect();
        assert_eq!(codes, [NESTING_TOO_DEEP]);
        assert!(outcome.value.is_none());
    }
}
