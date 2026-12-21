//! Constraint IR terms as SMT-LIB terms, one node at a time: each variable
//! becomes its constant, each literal its value, and each operator the
//! SMT-LIB term that means the same.

use std::collections::HashMap;

use crate::ir::{BinaryOp, Literal, Sort, Term, TermKind, UnaryOp};
use crate::value::BigInt;

use super::terms::{int_literal, real_literal, string_literal};

// ========================================================================
// Data Structures
// ========================================================================

pub(super) struct TermEncoder<'q> {
    /// Each variable's quoted symbol, by the name the constraint gives it.
    pub(super) symbols: &'q HashMap<String, String>,
}

// ========================================================================
// TermEncoder
// ========================================================================

impl TermEncoder<'_> {
    /// `term`, which is well formed, as SMT-LIB text.
    pub(super) fn term(&self, term: &Term) -> Result<String, String> {
        match &term.kind {
            TermKind::Binary(binary) => {
                let lhs = self.term(&binary.lhs)?;
                let rhs = self.term(&binary.rhs)?;
                Ok(binary_text(
                    binary.op,
                    binary.lhs.sort,
                    &lhs,
                    &binary.rhs,
                    &rhs,
                ))
            }
            TermKind::Literal(Literal::Bool(value)) => Ok(value.to_string()),
            TermKind::Literal(Literal::Int(value)) => Ok(int_literal(value)),
            TermKind::Literal(Literal::Real(value)) => Ok(real_literal(value)),
            TermKind::Literal(Literal::String(text)) => string_literal(text),
            TermKind::Unary(unary) => {
                let operand = self.term(&unary.operand)?;
                let head = match unary.op {
                    UnaryOp::Len => "str.len",
                    UnaryOp::Neg => "-",
                    UnaryOp::Not => "not",
                    UnaryOp::ToReal => "to_real",
                };
                Ok(format!("({head} {operand})"))
            }
            TermKind::Variable(name) => self
                .symbols
                .get(name)
                .cloned()
                .ok_or_else(|| format!("`{name}` is not a variable of the constraint")),
        }
    }
}

// ========================================================================
// Helpers
// ========================================================================

/// `lhs op rhs`, where `sort` is the operands' sort and `rhs_term` the
/// right operand, which a division reads the divisor from.
fn binary_text(op: BinaryOp, sort: Sort, lhs: &str, rhs_term: &Term, rhs: &str) -> String {
    let is_string = sort == Sort::String;
    let head = match op {
        BinaryOp::And => "and",
        BinaryOp::Implies => "=>",
        BinaryOp::Or => "or",
        BinaryOp::Eq => return format!("(= {lhs} {rhs})"),
        BinaryOp::Ne => return format!("(not (= {lhs} {rhs}))"),
        // Strings order by `str.<` and `str.<=` alone.
        BinaryOp::Lt if is_string => return format!("(str.< {lhs} {rhs})"),
        BinaryOp::Le if is_string => return format!("(str.<= {lhs} {rhs})"),
        BinaryOp::Gt if is_string => return format!("(str.< {rhs} {lhs})"),
        BinaryOp::Ge if is_string => return format!("(str.<= {rhs} {lhs})"),
        BinaryOp::Add
        | BinaryOp::Ge
        | BinaryOp::Gt
        | BinaryOp::Le
        | BinaryOp::Lt
        | BinaryOp::Mul
        | BinaryOp::Sub => op.text(),
        BinaryOp::TruncDiv | BinaryOp::TruncRem => return truncating(op, lhs, rhs_term, rhs),
    };
    format!("({head} {lhs} {rhs})")
}

/// `/` and `%` truncate toward zero, which SMT-LIB's `div` and `mod` do
/// not, so the quotient is built from the divisor's magnitude.
fn truncating(op: BinaryOp, dividend: &str, divisor: &Term, divisor_text: &str) -> String {
    let divisor = match &divisor.kind {
        TermKind::Literal(Literal::Int(value)) => value,
        TermKind::Binary(_) | TermKind::Literal(_) | TermKind::Unary(_) | TermKind::Variable(_) => {
            unreachable!("a verified division has an integer literal divisor")
        }
    };
    let is_negative = *divisor < BigInt::ZERO;
    let magnitude = int_literal(&if is_negative {
        -divisor
    } else {
        divisor.clone()
    });
    let toward_zero = format!(
        "(ite (>= {dividend} 0) (div {dividend} {magnitude}) (- (div (- {dividend}) {magnitude})))"
    );
    let quotient = if is_negative {
        format!("(- {toward_zero})")
    } else {
        toward_zero
    };
    if op == BinaryOp::TruncDiv {
        quotient
    } else {
        format!("(- {dividend} (* {divisor_text} {quotient}))")
    }
}
