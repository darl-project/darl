//! Checking the `@metadata` of fields and type declarations against the
//! built-in schema `metadata.schema.darl`: its keys have the types it
//! gives, and any other key is allowed, with a warning when it is a near
//! miss of one of them.

use std::sync::OnceLock;

use crate::diagnostic::{Diagnostic, Label, Severity};
use crate::schema::{Metadata, Schema};
use crate::syntax::parse_schema;
use crate::value::{Format, Source, SourceMap, ValueKind};

use super::check::check;
use super::codes::{METADATA_KEY_MISSPELLED, METADATA_MISMATCH};
use super::suggest::closest;

// ========================================================================
// Constants
// ========================================================================

const METADATA_SCHEMA: &str = include_str!("metadata.schema.darl");
const METADATA_SCHEMA_NAME: &str = "metadata.schema.darl";

// ========================================================================
// Entry Points
// ========================================================================

/// The schema every `@metadata` object is checked against: the keys tools
/// read, such as `description`, and a rest clause allowing any other.
pub fn metadata_schema() -> &'static Schema {
    static SCHEMA: OnceLock<Schema> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        let mut sources = SourceMap::new();
        let id = sources.add(Source::new(
            METADATA_SCHEMA_NAME,
            Format::Darl,
            METADATA_SCHEMA,
        ));
        parse_schema(id, METADATA_SCHEMA).expect("the metadata schema parses")
    })
}

/// The keys the metadata schema names, in its order.
pub fn metadata_keys() -> impl Iterator<Item = &'static str> {
    metadata_schema().root.fields.keys().map(String::as_str)
}

/// Problems in `metadata`, which belongs to `owner`, such as `` the field
/// `goal` ``: a key of the metadata schema holding a value of another
/// type, and, as a warning, a key that is a near miss of one.
pub(crate) fn check_metadata(owner: &str, metadata: &Metadata) -> Vec<Diagnostic> {
    // Only the first label points into the schema being validated; the
    // others point into the metadata schema, which no source map holds.
    let mut diagnostics: Vec<Diagnostic> = check(&metadata.value, metadata_schema())
        .diagnostics
        .into_iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Error)
        .map(|problem| {
            let message = format!("{}, in the metadata of {owner}", problem.message);
            let mut diagnostic = Diagnostic::error(METADATA_MISMATCH, message);
            diagnostic.labels.extend(problem.labels.into_iter().take(1));
            diagnostic.notes = problem.notes;
            diagnostic
        })
        .collect();
    let ValueKind::Object(object) = &metadata.value.kind else {
        return diagnostics;
    };
    for (key, member) in object.iter() {
        if metadata_keys().any(|known| known == key) {
            continue;
        }
        if let Some(suggestion) = closest(key, metadata_keys()) {
            let message = format!("`{key}` in the metadata of {owner} is not a key tools read");
            let diagnostic = Diagnostic::warning(METADATA_KEY_MISSPELLED, message)
                .with_label(Label::at(member.key_provenance))
                .with_suggestion(suggestion);
            diagnostics.push(diagnostic);
        }
    }
    diagnostics
}

// ========================================================================
// Tests
// ========================================================================

#[cfg(test)]
mod tests {
    use crate::diagnostic::Code;

    use super::super::validate::validate_schema;
    use super::*;

    fn validate(text: &str) -> Vec<Diagnostic> {
        let mut sources = SourceMap::new();
        let id = sources.add(Source::new("t.schema.darl", Format::Darl, text));
        validate_schema(&parse_schema(id, text).unwrap())
    }

    fn codes(diagnostics: &[Diagnostic]) -> Vec<Code> {
        diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect()
    }

    #[test]
    fn test_check_metadata_accepts_known_and_other_keys() {
        let text = "goal: String @metadata {\n\
            title = \"Goal\", description = \"What to do.\", examples = [\"a\", 1]\n\
            deprecated = false, readOnly = true, writeOnly = false, owner = \"ops\"\n}\n";
        assert_eq!(validate(text), []);
    }

    #[test]
    fn test_check_metadata_rejects_a_known_key_of_another_type() {
        let diagnostics = validate("type T = Int @metadata { deprecated = \"yes\" }\n");
        assert_eq!(codes(&diagnostics), [METADATA_MISMATCH]);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(
            diagnostics[0].message.contains("the type `T`"),
            "{}",
            diagnostics[0].message
        );
        assert_eq!(
            diagnostics[0].labels.len(),
            1,
            "no label into the metadata schema"
        );
    }

    #[test]
    fn test_check_metadata_warns_about_a_near_miss_in_a_nested_field() {
        let diagnostics = validate("server {\n  port: Int @metadata { descripton = \"x\" }\n}\n");
        assert_eq!(codes(&diagnostics), [METADATA_KEY_MISSPELLED]);
        assert_eq!(diagnostics[0].severity, Severity::Warning);
        assert_eq!(diagnostics[0].suggestion.as_deref(), Some("description"));
    }
}
