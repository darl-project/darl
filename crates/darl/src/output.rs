//! Printing diagnostics: rustc-style text for people, JSON lines for tools,
//! and a SARIF log for code scanning;
//! and deferred contracts as JSON for loaders and as SMT-LIB 2 scripts for
//! external solvers.

use std::fs;
use std::path::Path as FilePath;

use color_eyre::eyre::WrapErr;
use darl::diagnostic::{Diagnostic, Severity, render_human};
use darl::load::{SarifTool, diagnostic_json, sarif_log};
use darl::protocol::residual_json;
use darl::sema::{Condition, Contract, residual_query};
use darl::syntax::print_expr;
use darl::value::{SourceMap, path_text};
use darl_json::to_json;
use serde_json::{Map, Value as JsonValue, json};

use super::{OutputFormat, Result};

// ========================================================================
// Constants
// ========================================================================

const TOOL_NAME: &str = "darl";

// ========================================================================
// Reporting
// ========================================================================

/// Prints every diagnostic and returns how many are errors.
pub(crate) fn report(
    diagnostics: &[Diagnostic],
    sources: &SourceMap,
    format: OutputFormat,
) -> usize {
    match format {
        OutputFormat::Human => {
            for diagnostic in diagnostics {
                eprintln!("{}", render_human(diagnostic, sources));
            }
        }
        OutputFormat::Json => {
            for diagnostic in diagnostics {
                println!("{}", diagnostic_json(diagnostic, sources));
            }
        }
        OutputFormat::Sarif => {
            let tool = SarifTool {
                information_uri: Some(env!("CARGO_PKG_REPOSITORY")),
                name: TOOL_NAME,
                version: env!("CARGO_PKG_VERSION"),
            };
            let log = sarif_log(diagnostics, sources, &tool);
            println!(
                "{}",
                serde_json::to_string_pretty(&log).expect("a JSON value serializes")
            );
        }
    }
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Error)
        .count()
}

// ========================================================================
// Contracts
// ========================================================================

/// The deferred contracts as a JSON array: each one's path, condition, the
/// parameters and holes it needs, and the known values it reads.
pub(crate) fn contracts_json(contracts: &[Contract]) -> JsonValue {
    contracts.iter().map(contract_json).collect()
}

fn contract_json(contract: &Contract) -> JsonValue {
    let path = path_text(&contract.path);
    let condition = match &contract.condition {
        Condition::Predicate(predicate) => json!({ "where": print_expr(predicate) }),
        Condition::Type(hole_type) => json!({ "type": hole_type.name }),
    };
    let values: Map<String, JsonValue> = contract
        .values
        .iter()
        .map(|(name, value)| (name.clone(), to_json(value)))
        .collect();
    let mut json = json!({
        "path": path,
        "condition": condition,
        "needs": contract.needs,
        "values": values,
    });
    match &contract.residual {
        Some(Ok(residual)) => json["residual"] = residual_json(residual),
        Some(Err(reason)) => json["no_residual"] = JsonValue::from(reason.as_str()),
        None => {}
    }
    json
}

/// Each deferred `where` clause with an SMT-LIB form as
/// `contract-<n>.smt2` in `dir`, numbered as in the contracts JSON; the
/// others are named with the reason.
pub(crate) fn write_smt_scripts(
    dir: &FilePath,
    contracts: &[Contract],
    sources: &SourceMap,
) -> Result<()> {
    fs::create_dir_all(dir).wrap_err_with(|| format!("cannot create {}", dir.display()))?;
    for (index, contract) in contracts.iter().enumerate() {
        let number = index + 1;
        let path = path_text(&contract.path).unwrap_or_default();
        let query = contract.residual.as_ref().map(|residual| match residual {
            Ok(residual) => residual_query(residual),
            Err(reason) => Err(reason.clone()),
        });
        match query {
            Some(Ok(query)) => {
                let source = sources.get(contract.location.source);
                let at = source.locate(contract.location.span.start);
                let header = format!(
                    "; Darl contract {number}: `{path}` at {}:{}:{}, waiting for {}\n\
                     ; unsat: it holds for every binding; sat: a model is a binding that breaks it\n",
                    source.name(),
                    at.line,
                    at.column,
                    contract.needs.join(", ")
                );
                let file = dir.join(format!("contract-{number}.smt2"));
                fs::write(&file, header + &query.script())
                    .wrap_err_with(|| format!("cannot write {}", file.display()))?;
            }
            Some(Err(reason)) => {
                eprintln!("warning: contract {number} (`{path}`) has no SMT-LIB form: {reason}");
            }
            None => {}
        }
    }
    Ok(())
}
