//! Constraints as SMT-LIB 2 queries, for an external solver. Each variable
//! of a constraint is a constant of the SMT-LIB sort holding its sort, its
//! assumptions are assertions, and the query asks for a binding that
//! breaks the constraint: `unsat` means it holds for every binding, and a
//! model of `sat` is a binding that breaks it. A query is built from the
//! constraint alone, without the configuration or the schema.
//!
//! # Architecture
//!
//! - `terms`: SMT-LIB literals and symbols
//! - `encode`: constraint IR terms as SMT-LIB terms

mod encode;
mod terms;

use std::collections::HashMap;

use crate::ir::{Constraint, Sort, verify};

use self::encode::TermEncoder;
use self::terms::symbol;
use super::lower::lower_residual;
use super::residual::Residual;

// ========================================================================
// Data Structures
// ========================================================================

/// A constraint as an SMT-LIB 2 query; see [`SmtQuery::script`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtQuery {
    /// What the declared types of the constants say about them.
    assumptions: Vec<String>,
    constants: Vec<SmtConstant>,
    /// The constraint, which the script asserts does not hold.
    goal: String,
}

/// A parameter or hole a query names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtConstant {
    /// As the configuration writes it: `gpus`, `PORT`, `root.a.b`.
    pub name: String,
    /// The Darl unit its value counts, `ns` or `B`, for a duration or a size.
    pub unit: Option<&'static str>,
    sort: &'static str,
    /// The quoted SMT-LIB symbol, `|PORT|`.
    symbol: String,
}

// ========================================================================
// SmtQuery
// ========================================================================

impl SmtQuery {
    /// The query as an SMT-LIB 2 script: `unsat` means the constraint holds
    /// for every binding the declared types allow, and a model of `sat` is
    /// a binding that breaks it.
    pub fn script(&self) -> String {
        format!("{}{}(check-sat)\n", Self::PREAMBLE, self.assertions())
    }

    /// What a script or a solver session states once, before any query.
    pub const PREAMBLE: &str = "(set-option :produce-models true)\n(set-logic ALL)\n";

    /// The query's declarations and assertions, without the preamble or
    /// `(check-sat)`, for a solver session to ask between `push` and `pop`.
    pub fn assertions(&self) -> String {
        let mut out = String::new();
        for constant in &self.constants {
            out.push_str(&format!(
                "(declare-const {} {})\n",
                constant.symbol, constant.sort
            ));
        }
        for assumption in &self.assumptions {
            out.push_str(&format!("(assert {assumption})\n"));
        }
        out.push_str(&format!("(assert (not {}))\n", self.goal));
        out
    }

    /// The holes the query names, in the order it declares them.
    pub fn constants(&self) -> &[SmtConstant] {
        &self.constants
    }
}

// ========================================================================
// Queries
// ========================================================================

/// `residual` as a query; the error says why it has no SMT-LIB form.
pub fn residual_query(residual: &Residual) -> Result<SmtQuery, String> {
    // A hole no symbol can name is reported before anything the
    // constraint reads.
    for variable in &residual.variables {
        symbol(&variable.hole)?;
    }
    constraint_query(&lower_residual(residual)?)
}

/// `constraint` as a query; the error says why it is not well formed or
/// has no SMT-LIB form.
pub fn constraint_query(constraint: &Constraint) -> Result<SmtQuery, String> {
    verify(constraint).map_err(|error| error.to_string())?;
    let mut symbols = HashMap::new();
    let mut constants = Vec::new();
    for variable in &constraint.variables {
        let symbol = symbol(&variable.hole)?;
        symbols.insert(variable.name.clone(), symbol.clone());
        constants.push(SmtConstant {
            name: variable.hole.clone(),
            unit: variable.sort.unit(),
            sort: smt_sort(variable.sort),
            symbol,
        });
    }
    let encoder = TermEncoder { symbols: &symbols };
    let assumptions = constraint
        .assumptions
        .iter()
        .map(|assumption| encoder.term(assumption))
        .collect::<Result<_, _>>()?;
    Ok(SmtQuery {
        assumptions,
        constants,
        goal: encoder.term(&constraint.condition)?,
    })
}

/// The SMT-LIB sort that holds values of `sort`: durations and sizes are
/// integers.
fn smt_sort(sort: Sort) -> &'static str {
    match sort {
        Sort::Bool => "Bool",
        Sort::Duration | Sort::Int | Sort::Size => "Int",
        Sort::Real => "Real",
        Sort::String => "String",
    }
}
