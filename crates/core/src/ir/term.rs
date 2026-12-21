//! Constraints, their variables, and the terms they are built from. A term
//! prints in Darl's predicate syntax, fully parenthesized, with durations
//! and sizes in their base units: `((v1 + 300000000000ns) <= 3600000000000ns)`.

use std::fmt::{self, Display, Formatter};

use crate::syntax::quote_string;
use crate::value::{BigInt, Decimal};

// ========================================================================
// Constants
// ========================================================================

/// The unit a duration counts.
const NANOS_UNIT: &str = "ns";
/// The unit a size counts.
const BYTES_UNIT: &str = "B";

// ========================================================================
// Data Structures
// ========================================================================

/// A deferred constraint over variables, each standing for a value not
/// known yet: it holds for a binding of the variables when every
/// assumption and the condition do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Constraint {
    /// What holds of the variables whatever the condition: what their
    /// declared types say, and that a duration or a size is not negative.
    pub assumptions: Vec<Term>,
    /// The constraint itself, a `Bool` term.
    pub condition: Term,
    /// The variables the terms read, in the order they are first read.
    pub variables: Vec<Variable>,
}

/// A value a constraint waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    /// The parameter or hole as the configuration writes it: `gpus`,
    /// `PORT`, `root.a.b`.
    pub hole: String,
    /// As the terms name it: `v1`.
    pub name: String,
    pub sort: Sort,
}

/// What a term denotes. A duration counts nanoseconds and a size bytes,
/// both integers, kept apart from `Int` and from each other so they never
/// mix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sort {
    Bool,
    Duration,
    Int,
    /// Exact rationals, not floating point.
    Real,
    Size,
    String,
}

/// A term and the sort it denotes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub kind: TermKind,
    pub sort: Sort,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TermKind {
    Binary(BinaryTerm),
    Literal(Literal),
    Unary(UnaryTerm),
    /// A variable of the constraint, by its name.
    Variable(String),
}

/// `lhs op rhs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryTerm {
    pub lhs: Box<Term>,
    pub op: BinaryOp,
    pub rhs: Box<Term>,
}

/// The binary operators. Both operands of an arithmetic operator or a
/// comparison have one sort, except where noted; an `Int` meets a `Real`
/// only through [`UnaryOp::ToReal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinaryOp {
    /// `Int`, `Real`, `Duration`, or `Size`.
    Add,
    And,
    /// Equality, of any sort.
    Eq,
    /// Numeric order; for strings, lexicographic order by code point.
    Ge,
    Gt,
    Implies,
    Le,
    Lt,
    /// `Int` or `Real`; a `Duration` or `Size` scaled by an `Int`, on either
    /// side.
    Mul,
    Ne,
    Or,
    /// `Int`, `Real`, `Duration`, or `Size`.
    Sub,
    /// Integer division rounding toward zero, so `-7 / 2` is `-3`. The
    /// divisor is a nonzero `Int` literal: Darl divides only by a divisor
    /// known before binding.
    TruncDiv,
    /// The remainder [`BinaryOp::TruncDiv`] leaves, with the sign of the
    /// dividend, so `-7 % 2` is `-1`. The divisor is as for `TruncDiv`.
    TruncRem,
}

/// `op operand`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnaryTerm {
    pub op: UnaryOp,
    pub operand: Box<Term>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnaryOp {
    /// The number of characters in a `String`, an `Int`.
    Len,
    /// Negation of an `Int`, `Real`, `Duration`, or `Size`.
    Neg,
    Not,
    /// An `Int` as the `Real` it equals.
    ToReal,
}

/// A literal value. A duration or a size is an [`Literal::Int`] of that
/// sort, counting nanoseconds or bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Literal {
    Bool(bool),
    Int(BigInt),
    Real(Decimal),
    String(String),
}

// ========================================================================
// BinaryOp
// ========================================================================

impl BinaryOp {
    /// The operator as Darl's predicate syntax writes it.
    pub fn text(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::And => "&&",
            Self::Eq => "==",
            Self::Ge => ">=",
            Self::Gt => ">",
            Self::Implies => "==>",
            Self::Le => "<=",
            Self::Lt => "<",
            Self::Mul => "*",
            Self::Ne => "!=",
            Self::Or => "||",
            Self::Sub => "-",
            Self::TruncDiv => "/",
            Self::TruncRem => "%",
        }
    }

    /// Whether the operator compares its operands, giving a `Bool`.
    pub fn is_comparison(self) -> bool {
        matches!(
            self,
            Self::Eq | Self::Ge | Self::Gt | Self::Le | Self::Lt | Self::Ne
        )
    }
}

// ========================================================================
// Sort
// ========================================================================

impl Sort {
    /// The unit an integer of this sort counts, `ns` or `B`, as Darl writes
    /// a value of it: `120000000000ns`.
    pub fn unit(self) -> Option<&'static str> {
        match self {
            Self::Duration => Some(NANOS_UNIT),
            Self::Size => Some(BYTES_UNIT),
            Self::Bool | Self::Int | Self::Real | Self::String => None,
        }
    }

    /// Whether arithmetic and order apply: `Int`, `Real`, `Duration`, `Size`.
    pub fn is_numeric(self) -> bool {
        match self {
            Self::Duration | Self::Int | Self::Real | Self::Size => true,
            Self::Bool | Self::String => false,
        }
    }
}

impl Display for Sort {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Bool => "Bool",
            Self::Duration => "Duration",
            Self::Int => "Int",
            Self::Real => "Real",
            Self::Size => "Size",
            Self::String => "String",
        })
    }
}

// ========================================================================
// Term
// ========================================================================

impl Term {
    /// A term of `kind` denoting `sort`. Nothing checks that the two agree
    /// until [`verify`](super::verify) does.
    pub fn new(kind: TermKind, sort: Sort) -> Self {
        Self { kind, sort }
    }

    /// `lhs op rhs`, denoting `sort`.
    pub fn binary(op: BinaryOp, lhs: Term, rhs: Term, sort: Sort) -> Self {
        let lhs = Box::new(lhs);
        let rhs = Box::new(rhs);
        Self::new(TermKind::Binary(BinaryTerm { lhs, op, rhs }), sort)
    }

    /// `op operand`, denoting `sort`.
    pub fn unary(op: UnaryOp, operand: Term, sort: Sort) -> Self {
        let operand = Box::new(operand);
        Self::new(TermKind::Unary(UnaryTerm { op, operand }), sort)
    }

    /// The constant `true` or `false`.
    pub fn bool(value: bool) -> Self {
        Self::new(TermKind::Literal(Literal::Bool(value)), Sort::Bool)
    }

    /// An integer literal of `sort`: `Int`, or a count of a duration's
    /// nanoseconds or a size's bytes.
    pub fn int(value: BigInt, sort: Sort) -> Self {
        Self::new(TermKind::Literal(Literal::Int(value)), sort)
    }

    /// The variable `name`, of `sort`.
    pub fn variable(name: impl Into<String>, sort: Sort) -> Self {
        Self::new(TermKind::Variable(name.into()), sort)
    }
}

impl Display for Term {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.kind {
            TermKind::Binary(binary) => {
                write!(f, "({} {} {})", binary.lhs, binary.op.text(), binary.rhs)
            }
            TermKind::Literal(Literal::Bool(value)) => write!(f, "{value}"),
            TermKind::Literal(Literal::Int(value)) => {
                write!(f, "{value}{}", self.sort.unit().unwrap_or_default())
            }
            TermKind::Literal(Literal::Real(value)) => write!(f, "{value}"),
            TermKind::Literal(Literal::String(text)) => f.write_str(&quote_string(text)),
            TermKind::Unary(unary) => match unary.op {
                UnaryOp::Len => write!(f, "len({})", unary.operand),
                UnaryOp::Neg => write!(f, "-{}", unary.operand),
                UnaryOp::Not => write!(f, "!{}", unary.operand),
                UnaryOp::ToReal => write!(f, "to_real({})", unary.operand),
            },
            TermKind::Variable(name) => f.write_str(name),
        }
    }
}

// ========================================================================
// Tests
// ========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_term_prints_durations_in_nanoseconds_and_nests_in_parentheses() {
        let timeout = Term::variable("v1", Sort::Duration);
        let five_minutes = Term::int(BigInt::from(300_000_000_000_u64), Sort::Duration);
        let sum = Term::binary(BinaryOp::Add, timeout, five_minutes, Sort::Duration);
        let hour = Term::int(BigInt::from(3_600_000_000_000_u64), Sort::Duration);
        let condition = Term::binary(BinaryOp::Le, sum, hour, Sort::Bool);
        assert_eq!(
            condition.to_string(),
            "((v1 + 300000000000ns) <= 3600000000000ns)"
        );
    }
}
