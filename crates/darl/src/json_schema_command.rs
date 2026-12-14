//! The `json-schema` command: a Darl schema written as JSON Schema 2020-12
//! by `darl::json_schema`, so editors and validators that read JSON Schema
//! check configurations written as JSON or YAML.

use std::process::ExitCode;

use darl::json_schema::to_json_schema;
use darl::value::SourceMap;

use super::check_schema::load_valid;
use super::files::write_output;
use super::{JsonSchemaArgs, Result};

// ========================================================================
// Constants
// ========================================================================

const STDOUT_PATH: &str = "-";

// ========================================================================
// Command
// ========================================================================

/// Fails, writing nothing, when the schema has an error.
pub(crate) fn run(args: &JsonSchemaArgs) -> Result<ExitCode> {
    let mut sources = SourceMap::new();
    let Some(schema) = load_valid(&mut sources, &args.schema)? else {
        return Ok(ExitCode::FAILURE);
    };
    let document = to_json_schema(&schema);
    let text = serde_json::to_string_pretty(&document).expect("a JSON value serializes") + "\n";
    let output = args
        .output
        .as_deref()
        .filter(|path| path.as_os_str() != STDOUT_PATH);
    write_output(output, &text, args.force)?;
    Ok(ExitCode::SUCCESS)
}
