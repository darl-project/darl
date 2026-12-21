//! Residuals lowered into the constraint IR. A residual reads only its
//! variables and literals; lowering gives each variable its sort, reads
//! each literal as the value it is, and settles every meaning a residual
//! leaves to context: a quantity literal takes the units of what it is
//! compared with, a value the configuration does not have becomes what it
//! makes the constraint, and an `Int` meeting a `Real` is converted.

use std::collections::HashMap;

use crate::ir;
use crate::schema::{BinaryOp, CallExpr, Expr, ExprKind, Function, UnaryOp};
use crate::value::{BigInt, Quantity, ValueKind};

use super::eval::{Operand, magnitude_operand, operand_of_kind};
use super::number::Number;
use super::residual::{Residual, VariableKind};

// ========================================================================
// Data Structures
// ========================================================================

/// What part of a residual lowers to: a term, or a value that is not one
/// yet and is settled by the operator it meets.
#[derive(Debug, Clone)]
enum Part {
    /// A field the configuration does not have.
    Absent,
    /// A known value only `==` and `!=` apply to, such as a date.
    Other(ValueKind),
    /// A quantity whose meaning comes from what it is compared with.
    Quantity(Quantity),
    Term(ir::Term),
}

struct Lowerer<'r> {
    /// Each variable as a term, by the name the residual gives it.
    variables: &'r HashMap<String, ir::Term>,
}

// ========================================================================
// Lowering
// ========================================================================

/// `residual` as a constraint; the error says why it has no form in the IR.
pub fn lower_residual(residual: &Residual) -> Result<ir::Constraint, String> {
    let mut terms = HashMap::new();
    let mut variables = Vec::new();
    let mut assumptions = Vec::new();
    for variable in &residual.variables {
        let sort = sort_of(variable.kind);
        let term = ir::Term::variable(&variable.name, sort);
        // Durations and sizes are counts of nanoseconds and bytes.
        if matches!(sort, ir::Sort::Duration | ir::Sort::Size) {
            let zero = ir::Term::int(BigInt::ZERO, sort);
            let not_negative =
                ir::Term::binary(ir::BinaryOp::Ge, term.clone(), zero, ir::Sort::Bool);
            assumptions.push(not_negative);
        }
        terms.insert(variable.name.clone(), term);
        variables.push(ir::Variable {
            hole: variable.hole.clone(),
            name: variable.name.clone(),
            sort,
        });
    }
    let lowerer = Lowerer { variables: &terms };
    for variable in &residual.variables {
        for constraint in &variable.constraints {
            assumptions.push(lowerer.condition(constraint)?);
        }
    }
    Ok(ir::Constraint {
        assumptions,
        condition: lowerer.condition(&residual.condition)?,
        variables,
    })
}

fn sort_of(kind: VariableKind) -> ir::Sort {
    match kind {
        VariableKind::Bool => ir::Sort::Bool,
        VariableKind::Decimal => ir::Sort::Real,
        VariableKind::Duration => ir::Sort::Duration,
        VariableKind::Int => ir::Sort::Int,
        VariableKind::Size => ir::Sort::Size,
        VariableKind::String => ir::Sort::String,
    }
}

// ========================================================================
// Lowerer
// ========================================================================

impl Lowerer<'_> {
    /// `expr` as a `Bool` term.
    fn condition(&self, expr: &Expr) -> Result<ir::Term, String> {
        truth(self.part(expr)?)
    }

    fn part(&self, expr: &Expr) -> Result<Part, String> {
        match &expr.kind {
            ExprKind::Apply(apply) => Err(format!("`{}` is not expanded", apply.name)),
            ExprKind::Binary(binary) => self.binary(binary.op, &binary.lhs, &binary.rhs),
            ExprKind::Call(call) => self.call(call),
            ExprKind::Every(_) | ExprKind::It | ExprKind::Quantified(_) => {
                Err("a residual reads only its variables and literals".to_owned())
            }
            ExprKind::Literal(kind) => operand_part(operand_of_kind(kind)),
            ExprKind::Reference(reference) => {
                let variable = match reference.fields.as_slice() {
                    [name] => self.variables.get(name),
                    _ => None,
                };
                variable
                    .map(|term| Part::Term(term.clone()))
                    .ok_or_else(|| {
                        format!(
                            "`{}` is not a variable of the residual",
                            reference.fields.join(".")
                        )
                    })
            }
            ExprKind::Unary(unary) => {
                let operand = self.part(&unary.operand)?;
                match unary.op {
                    UnaryOp::Neg => negate(operand),
                    UnaryOp::Not => Ok(Part::Term(ir::Term::unary(
                        ir::UnaryOp::Not,
                        truth(operand)?,
                        ir::Sort::Bool,
                    ))),
                }
            }
        }
    }

    // --------------------------------------------------------------
    // Operators
    // --------------------------------------------------------------

    fn binary(&self, op: BinaryOp, lhs: &Expr, rhs: &Expr) -> Result<Part, String> {
        let connective = match op {
            BinaryOp::And => Some(ir::BinaryOp::And),
            BinaryOp::Implies => Some(ir::BinaryOp::Implies),
            BinaryOp::Or => Some(ir::BinaryOp::Or),
            BinaryOp::Add
            | BinaryOp::Div
            | BinaryOp::Eq
            | BinaryOp::Ge
            | BinaryOp::Gt
            | BinaryOp::Le
            | BinaryOp::Lt
            | BinaryOp::Matches
            | BinaryOp::Mul
            | BinaryOp::Ne
            | BinaryOp::Rem
            | BinaryOp::Sub => None,
        };
        if let Some(connective) = connective {
            let lhs = self.condition(lhs)?;
            let rhs = self.condition(rhs)?;
            return Ok(Part::Term(ir::Term::binary(
                connective,
                lhs,
                rhs,
                ir::Sort::Bool,
            )));
        }
        if op == BinaryOp::Matches {
            return Err("a prover cannot decide `=~` yet".to_owned());
        }
        let lhs = self.part(lhs)?;
        let rhs = self.part(rhs)?;
        if matches!(lhs, Part::Absent) || matches!(rhs, Part::Absent) {
            return Ok(absent_result(op, &lhs, &rhs));
        }
        let lhs = resolve_quantity(lhs, &rhs)?;
        let rhs = resolve_quantity(rhs, &lhs)?;
        if is_comparison(op) {
            return compare(op, lhs, rhs).map(Part::Term);
        }
        arithmetic(op, lhs, rhs).map(Part::Term)
    }

    fn call(&self, call: &CallExpr) -> Result<Part, String> {
        match call.function {
            Function::Present => {
                let is_present = !matches!(self.part(&call.args[0])?, Part::Absent);
                Ok(Part::Term(ir::Term::bool(is_present)))
            }
            Function::Max | Function::Min | Function::Sum => Err(format!(
                "a prover cannot decide `{}` over values not known yet",
                call.function
            )),
            Function::Len => match self.part(&call.args[0])? {
                Part::Absent => Ok(Part::Absent),
                Part::Term(term) if term.sort == ir::Sort::String => Ok(Part::Term(
                    ir::Term::unary(ir::UnaryOp::Len, term, ir::Sort::Int),
                )),
                Part::Other(ValueKind::List(items)) => Ok(count_part(items.len())),
                Part::Other(ValueKind::Object(object)) => Ok(count_part(object.iter().count())),
                Part::Other(_) | Part::Quantity(_) | Part::Term(_) => {
                    Err("`len` needs a list, an object, or a string".to_owned())
                }
            },
        }
    }
}

// ========================================================================
// Helpers
// ========================================================================

fn operand_part(operand: Operand) -> Result<Part, String> {
    Ok(match operand {
        Operand::Absent => Part::Absent,
        Operand::Bool(b) => Part::Term(ir::Term::bool(b)),
        Operand::Bytes(bytes) => Part::Term(ir::Term::int(bytes, ir::Sort::Size)),
        Operand::Infinity(_) => {
            return Err("it reads infinity, which a prover has no number for".to_owned());
        }
        Operand::Nanos(nanos) => Part::Term(ir::Term::int(nanos, ir::Sort::Duration)),
        Operand::Number(number) => Part::Term(number_term(&number)),
        Operand::Other(kind) => Part::Other(kind),
        Operand::Quantity(quantity) => Part::Quantity(quantity),
        Operand::String(text) => Part::Term(ir::Term::new(
            ir::TermKind::Literal(ir::Literal::String(text)),
            ir::Sort::String,
        )),
        Operand::Unknown(_) => {
            return Err("a residual's literals hold no holes".to_owned());
        }
    })
}

/// A part as a condition: a missing value is false.
fn truth(part: Part) -> Result<ir::Term, String> {
    match part {
        Part::Absent => Ok(ir::Term::bool(false)),
        Part::Term(term) if term.sort == ir::Sort::Bool => Ok(term),
        Part::Other(_) | Part::Quantity(_) | Part::Term(_) => {
            Err("expected a true or false condition".to_owned())
        }
    }
}

fn number_term(number: &Number) -> ir::Term {
    match number.as_integer() {
        Some(int) => ir::Term::int(int, ir::Sort::Int),
        None => ir::Term::new(
            ir::TermKind::Literal(ir::Literal::Real(number.to_decimal())),
            ir::Sort::Real,
        ),
    }
}

fn count_part(count: usize) -> Part {
    Part::Term(ir::Term::int(BigInt::from(count), ir::Sort::Int))
}

/// Gives a quantity literal the meaning of the other side: a duration, a
/// size, or else its default units. A residual has already written a
/// quantity of a schema's own units as a number.
fn resolve_quantity(part: Part, other: &Part) -> Result<Part, String> {
    let Part::Quantity(quantity) = part else {
        return Ok(part);
    };
    let mismatch = |what: &str| format!("`{quantity}` cannot be read as {what}");
    let sort = match other {
        Part::Term(term) => Some(term.sort),
        Part::Absent | Part::Other(_) | Part::Quantity(_) => None,
    };
    match sort {
        Some(ir::Sort::Duration) => {
            let duration = quantity
                .to_duration()
                .ok_or_else(|| mismatch("a duration"))?;
            let nanos = BigInt::from(duration.as_nanos());
            Ok(Part::Term(ir::Term::int(nanos, ir::Sort::Duration)))
        }
        Some(ir::Sort::Size) => {
            let size = quantity.to_size().ok_or_else(|| mismatch("a size"))?;
            let bytes = BigInt::from(size.as_bytes());
            Ok(Part::Term(ir::Term::int(bytes, ir::Sort::Size)))
        }
        Some(ir::Sort::Bool | ir::Sort::Int | ir::Sort::Real | ir::Sort::String) | None => {
            let kind = ValueKind::Quantity(quantity.clone());
            operand_part(magnitude_operand(quantity.magnitude(), &kind))
        }
    }
}

/// A missing value equals only another missing value, makes every ordering
/// false, and stays missing through arithmetic.
fn absent_result(op: BinaryOp, lhs: &Part, rhs: &Part) -> Part {
    let both_absent = matches!((lhs, rhs), (Part::Absent, Part::Absent));
    let holds = match op {
        BinaryOp::Eq => both_absent,
        BinaryOp::Ne => !both_absent,
        _ if is_comparison(op) => false,
        _ => return Part::Absent,
    };
    Part::Term(ir::Term::bool(holds))
}

fn negate(part: Part) -> Result<Part, String> {
    match part {
        Part::Absent => Ok(Part::Absent),
        Part::Term(term) if term.sort.is_numeric() => {
            let sort = term.sort;
            Ok(Part::Term(ir::Term::unary(ir::UnaryOp::Neg, term, sort)))
        }
        Part::Other(_) | Part::Quantity(_) | Part::Term(_) => {
            Err("`-` needs a number, a duration, or a size".to_owned())
        }
    }
}

fn is_comparison(op: BinaryOp) -> bool {
    matches!(
        op,
        BinaryOp::Eq | BinaryOp::Ge | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Lt | BinaryOp::Ne
    )
}

/// The IR operator for a comparison or an arithmetic operator.
fn ir_op(op: BinaryOp) -> Option<ir::BinaryOp> {
    Some(match op {
        BinaryOp::Add => ir::BinaryOp::Add,
        BinaryOp::Div => ir::BinaryOp::TruncDiv,
        BinaryOp::Eq => ir::BinaryOp::Eq,
        BinaryOp::Ge => ir::BinaryOp::Ge,
        BinaryOp::Gt => ir::BinaryOp::Gt,
        BinaryOp::Le => ir::BinaryOp::Le,
        BinaryOp::Lt => ir::BinaryOp::Lt,
        BinaryOp::Mul => ir::BinaryOp::Mul,
        BinaryOp::Ne => ir::BinaryOp::Ne,
        BinaryOp::Rem => ir::BinaryOp::TruncRem,
        BinaryOp::Sub => ir::BinaryOp::Sub,
        BinaryOp::And | BinaryOp::Implies | BinaryOp::Matches | BinaryOp::Or => return None,
    })
}

/// Numbers compare across Int and Real; durations, sizes, strings, and
/// booleans only with their own kind.
fn compare(op: BinaryOp, lhs: Part, rhs: Part) -> Result<ir::Term, String> {
    let is_equality = matches!(op, BinaryOp::Eq | BinaryOp::Ne);
    let (Part::Term(a), Part::Term(b)) = (&lhs, &rhs) else {
        if let (Part::Other(a), Part::Other(b)) = (&lhs, &rhs)
            && is_equality
        {
            return Ok(ir::Term::bool(a.same_data(b) == (op == BinaryOp::Eq)));
        }
        // A variable is a value, so it is never `null`.
        if let (Part::Other(ValueKind::Null), Part::Term(_))
        | (Part::Term(_), Part::Other(ValueKind::Null)) = (&lhs, &rhs)
            && is_equality
        {
            return Ok(ir::Term::bool(op == BinaryOp::Ne));
        }
        return Err(format!("`{}` cannot compare these values", op.text()));
    };
    let (a, b) = coerce(a.clone(), b.clone());
    let is_ordered = match (a.sort, b.sort) {
        (ir::Sort::Int | ir::Sort::Real, ir::Sort::Int | ir::Sort::Real)
        | (ir::Sort::Duration, ir::Sort::Duration)
        | (ir::Sort::Size, ir::Sort::Size)
        | (ir::Sort::String, ir::Sort::String) => true,
        (ir::Sort::Bool, ir::Sort::Bool) => false,
        _ => return Err(format!("`{}` cannot compare these values", op.text())),
    };
    if !is_equality && !is_ordered {
        return Err(format!("`{}` cannot order booleans", op.text()));
    }
    let op = ir_op(op).expect("a comparison has an IR operator");
    Ok(ir::Term::binary(op, a, b, ir::Sort::Bool))
}

/// Both sides as Reals when one is.
fn coerce(a: ir::Term, b: ir::Term) -> (ir::Term, ir::Term) {
    let to_real = |term: ir::Term| ir::Term::unary(ir::UnaryOp::ToReal, term, ir::Sort::Real);
    match (a.sort, b.sort) {
        (ir::Sort::Int, ir::Sort::Real) => (to_real(a), b),
        (ir::Sort::Real, ir::Sort::Int) => (a, to_real(b)),
        _ => (a, b),
    }
}

/// `+`, `-`, and `*` on numbers; `+` and `-` on durations and sizes, which
/// `*` scales by an integer; `/` and `%` on integers, by a known divisor.
fn arithmetic(op: BinaryOp, lhs: Part, rhs: Part) -> Result<ir::Term, String> {
    let unsupported = || format!("`{}` does not apply to these values", op.text());
    let (Part::Term(a), Part::Term(b)) = (lhs, rhs) else {
        return Err(unsupported());
    };
    if matches!(op, BinaryOp::Div | BinaryOp::Rem) {
        return truncating(op, a, b);
    }
    let ir_op = match op {
        BinaryOp::Add | BinaryOp::Mul | BinaryOp::Sub => ir_op(op).expect("arithmetic"),
        _ => return Err(unsupported()),
    };
    let sort = match (a.sort, b.sort) {
        (ir::Sort::Int, ir::Sort::Int) => ir::Sort::Int,
        (ir::Sort::Int | ir::Sort::Real, ir::Sort::Int | ir::Sort::Real) => ir::Sort::Real,
        (ir::Sort::Duration, ir::Sort::Duration) | (ir::Sort::Size, ir::Sort::Size)
            if op != BinaryOp::Mul =>
        {
            a.sort
        }
        (ir::Sort::Duration | ir::Sort::Size, ir::Sort::Int) if op == BinaryOp::Mul => a.sort,
        (ir::Sort::Int, ir::Sort::Duration | ir::Sort::Size) if op == BinaryOp::Mul => b.sort,
        _ => return Err(unsupported()),
    };
    let (a, b) = coerce(a, b);
    Ok(ir::Term::binary(ir_op, a, b, sort))
}

/// `/` and `%` on integers, by a divisor known before binding: a literal,
/// or the negation of one.
fn truncating(op: BinaryOp, a: ir::Term, b: ir::Term) -> Result<ir::Term, String> {
    if (a.sort, b.sort) != (ir::Sort::Int, ir::Sort::Int) {
        return Err(format!("`{}` needs integer operands", op.text()));
    }
    let divisor = int_literal_value(&b)
        .ok_or_else(|| format!("`{}` needs a divisor known before binding", op.text()))?;
    if divisor == BigInt::ZERO {
        return Err("division by zero".to_owned());
    }
    let op = ir_op(op).expect("division has an IR operator");
    let divisor = ir::Term::int(divisor, ir::Sort::Int);
    Ok(ir::Term::binary(op, a, divisor, ir::Sort::Int))
}

/// The value of an integer literal, or of a negated one, as `-3` is.
fn int_literal_value(term: &ir::Term) -> Option<BigInt> {
    match &term.kind {
        ir::TermKind::Literal(ir::Literal::Int(value)) => Some(value.clone()),
        ir::TermKind::Unary(ir::UnaryTerm {
            op: ir::UnaryOp::Neg,
            operand,
        }) => match &operand.kind {
            ir::TermKind::Literal(ir::Literal::Int(value)) => Some(-value),
            _ => None,
        },
        _ => None,
    }
}
