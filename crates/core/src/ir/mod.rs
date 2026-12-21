//! The constraint IR: a deferred constraint as a typed term over its
//! variables, with every meaning settled, for tools to build on.
//!
//! A residual is a constraint as a schema writes it, with the known values
//! written in; a [`Constraint`] is that residual lowered, by
//! `sema::lower_residual`, into terms whose meaning needs nothing else.
//! Every term carries its [`Sort`]; every quantity literal is a count of
//! nanoseconds or bytes; a value a configuration does not have is already
//! resolved to what it makes the constraint; conversions are explicit
//! ([`UnaryOp::ToReal`]), and so are operators easy to read two ways, such
//! as [`BinaryOp::TruncDiv`]. A tool translating a constraint therefore maps
//! one node at a time and cannot disagree with Darl about what it means.
//!
//! [`verify`] checks that a constraint is well formed, which a constraint
//! a tool builds by hand may not be; [`VisitTerm`] walks its terms.
//!
//! # Architecture
//!
//! - `term`: constraints, variables, sorts, and terms, and their text form
//! - `verify`: the rules each node's sorts follow
//! - `visit`: a pass over every term inside another

mod term;
mod verify;
mod visit;

pub use term::{
    BinaryOp, BinaryTerm, Constraint, Literal, Sort, Term, TermKind, UnaryOp, UnaryTerm, Variable,
};
pub use verify::{VerifyError, verify};
pub use visit::{VisitTerm, walk_term};
