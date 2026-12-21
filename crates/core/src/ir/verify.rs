//! The rules a well-formed constraint follows: each variable read is one it
//! declares, at the sort declared, and each node's operands and result
//! have the sorts its operator takes. Lowering a residual always gives a
//! well-formed constraint; one a tool builds or rewrites may not be.

use std::collections::HashMap;

use thiserror::Error;

use crate::value::BigInt;

use super::term::{BinaryOp, Constraint, Literal, Sort, Term, TermKind, UnaryOp};

// ========================================================================
// Data Structures
// ========================================================================

/// Why a constraint is not well formed: the term that breaks a rule, as its
/// text form prints it, and the rule.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{term}`: {rule}")]
pub struct VerifyError {
    pub rule: String,
    pub term: String,
}

// ========================================================================
// Verification
// ========================================================================

/// Checks `constraint` against the rules each node's sorts follow; the
/// error names the first term that breaks one.
pub fn verify(constraint: &Constraint) -> Result<(), VerifyError> {
    let mut sorts = HashMap::new();
    for variable in &constraint.variables {
        if sorts
            .insert(variable.name.as_str(), variable.sort)
            .is_some()
        {
            return Err(VerifyError {
                rule: "declared twice".to_owned(),
                term: variable.name.clone(),
            });
        }
    }
    for term in constraint.assumptions.iter().chain([&constraint.condition]) {
        verify_term(term, &sorts)?;
        if term.sort != Sort::Bool {
            return Err(broken(term, "an assumption or a condition is a `Bool`"));
        }
    }
    Ok(())
}

fn verify_term(term: &Term, sorts: &HashMap<&str, Sort>) -> Result<(), VerifyError> {
    let expected = match &term.kind {
        TermKind::Binary(binary) => {
            verify_term(&binary.lhs, sorts)?;
            verify_term(&binary.rhs, sorts)?;
            binary_sort(binary.op, &binary.lhs, &binary.rhs)
                .ok_or_else(|| broken(term, "the operands' sorts do not fit the operator"))?
        }
        TermKind::Literal(literal) => {
            if !literal_fits(literal, term.sort) {
                return Err(broken(term, "the literal does not fit its sort"));
            }
            term.sort
        }
        TermKind::Unary(unary) => {
            verify_term(&unary.operand, sorts)?;
            unary_sort(unary.op, unary.operand.sort)
                .ok_or_else(|| broken(term, "the operand's sort does not fit the operator"))?
        }
        TermKind::Variable(name) => *sorts
            .get(name.as_str())
            .ok_or_else(|| broken(term, "not a variable of the constraint"))?,
    };
    if expected != term.sort {
        return Err(broken(
            term,
            &format!("denotes {expected}, not {}", term.sort),
        ));
    }
    Ok(())
}

/// The sort `lhs op rhs` denotes, if the operands' sorts fit `op`.
fn binary_sort(op: BinaryOp, lhs: &Term, rhs: &Term) -> Option<Sort> {
    let (a, b) = (lhs.sort, rhs.sort);
    match op {
        BinaryOp::And | BinaryOp::Implies | BinaryOp::Or => {
            (a == Sort::Bool && b == Sort::Bool).then_some(Sort::Bool)
        }
        BinaryOp::Eq | BinaryOp::Ne => (a == b).then_some(Sort::Bool),
        BinaryOp::Ge | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Lt => {
            (a == b && (a.is_numeric() || a == Sort::String)).then_some(Sort::Bool)
        }
        BinaryOp::Add | BinaryOp::Sub => (a == b && a.is_numeric()).then_some(a),
        BinaryOp::Mul => match (a, b) {
            (Sort::Int, Sort::Int) | (Sort::Real, Sort::Real) => Some(a),
            (Sort::Duration | Sort::Size, Sort::Int) => Some(a),
            (Sort::Int, Sort::Duration | Sort::Size) => Some(b),
            _ => None,
        },
        BinaryOp::TruncDiv | BinaryOp::TruncRem => {
            (a == Sort::Int && is_nonzero_int_literal(rhs)).then_some(Sort::Int)
        }
    }
}

/// The sort `op operand` denotes, if the operand's sort fits `op`.
fn unary_sort(op: UnaryOp, operand: Sort) -> Option<Sort> {
    match op {
        UnaryOp::Len => (operand == Sort::String).then_some(Sort::Int),
        UnaryOp::Neg => operand.is_numeric().then_some(operand),
        UnaryOp::Not => (operand == Sort::Bool).then_some(Sort::Bool),
        UnaryOp::ToReal => (operand == Sort::Int).then_some(Sort::Real),
    }
}

fn literal_fits(literal: &Literal, sort: Sort) -> bool {
    match literal {
        Literal::Bool(_) => sort == Sort::Bool,
        Literal::Int(_) => matches!(sort, Sort::Duration | Sort::Int | Sort::Size),
        Literal::Real(_) => sort == Sort::Real,
        Literal::String(_) => sort == Sort::String,
    }
}

fn is_nonzero_int_literal(term: &Term) -> bool {
    matches!(&term.kind, TermKind::Literal(Literal::Int(value)) if *value != BigInt::ZERO)
        && term.sort == Sort::Int
}

fn broken(term: &Term, rule: &str) -> VerifyError {
    VerifyError {
        rule: rule.to_owned(),
        term: term.to_string(),
    }
}

// ========================================================================
// Tests
// ========================================================================

#[cfg(test)]
mod tests {
    use super::super::term::Variable;
    use super::*;

    fn constraint(variables: &[(&str, Sort)], condition: Term) -> Constraint {
        Constraint {
            assumptions: Vec::new(),
            condition,
            variables: variables
                .iter()
                .map(|(name, sort)| Variable {
                    hole: name.to_uppercase(),
                    name: (*name).to_owned(),
                    sort: *sort,
                })
                .collect(),
        }
    }

    fn int(value: i64) -> Term {
        Term::int(BigInt::from(value), Sort::Int)
    }

    #[test]
    fn test_verify_accepts_a_duration_scaled_by_an_int() {
        let scaled = Term::binary(
            BinaryOp::Mul,
            int(2),
            Term::variable("v1", Sort::Duration),
            Sort::Duration,
        );
        let hour = Term::int(BigInt::from(3_600_000_000_000_u64), Sort::Duration);
        let condition = Term::binary(BinaryOp::Le, scaled, hour, Sort::Bool);
        assert_eq!(
            verify(&constraint(&[("v1", Sort::Duration)], condition)),
            Ok(())
        );
    }

    #[test]
    fn test_verify_rejects_an_int_meeting_a_real_without_to_real() {
        let sum = Term::binary(
            BinaryOp::Add,
            Term::variable("v1", Sort::Int),
            Term::variable("v2", Sort::Real),
            Sort::Real,
        );
        let condition = Term::binary(
            BinaryOp::Gt,
            sum,
            Term::variable("v2", Sort::Real),
            Sort::Bool,
        );
        let error = verify(&constraint(
            &[("v1", Sort::Int), ("v2", Sort::Real)],
            condition,
        ))
        .expect_err("an Int and a Real do not add");
        assert_eq!(error.term, "(v1 + v2)");
    }

    #[test]
    fn test_verify_rejects_a_division_by_a_variable() {
        let quotient = Term::binary(
            BinaryOp::TruncDiv,
            int(7),
            Term::variable("v1", Sort::Int),
            Sort::Int,
        );
        let condition = Term::binary(BinaryOp::Eq, quotient, int(3), Sort::Bool);
        assert!(verify(&constraint(&[("v1", Sort::Int)], condition)).is_err());
    }

    #[test]
    fn test_verify_rejects_a_variable_read_at_another_sort() {
        let condition = Term::binary(
            BinaryOp::Eq,
            Term::variable("v1", Sort::Int),
            int(1),
            Sort::Bool,
        );
        let error =
            verify(&constraint(&[("v1", Sort::Real)], condition)).expect_err("v1 is a Real");
        assert_eq!(error.rule, "denotes Real, not Int");
    }
}
