//! Visiting a constraint's terms: a visitor says what to do at the terms it
//! cares about, and the walk reaches every term inside another.

use super::term::{Term, TermKind};

// ========================================================================
// Traits
// ========================================================================

/// A pass over terms. `visit_term`'s default visits the terms inside; an
/// override that still wants that calls `walk_term`.
pub trait VisitTerm<'a> {
    /// A term; by default, the terms inside it.
    fn visit_term(&mut self, term: &'a Term) {
        walk_term(self, term);
    }
}

// ========================================================================
// Walking
// ========================================================================

/// Visits every term directly inside `term`: the operands of an operator.
pub fn walk_term<'a, V: VisitTerm<'a> + ?Sized>(visitor: &mut V, term: &'a Term) {
    match &term.kind {
        TermKind::Binary(binary) => {
            visitor.visit_term(&binary.lhs);
            visitor.visit_term(&binary.rhs);
        }
        TermKind::Unary(unary) => visitor.visit_term(&unary.operand),
        TermKind::Literal(_) | TermKind::Variable(_) => {}
    }
}
