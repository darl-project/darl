//! Darl schemas: types are schemas. A schema describes both the shape of a
//! configuration and the constraints on its values.
//!
//! # Architecture
//!
//! - `types`: schemas, records, fields, and type expressions
//! - `imports`: schemas linked from several files
//! - `expr`: the predicate language used by `where` clauses
//! - `defs`: definitions, and expanding the calls of them
//! - `prelude`: standard types every schema can use
//! - `visit`: passes over every type nested in a schema

// Schema model
mod defs;
mod expr;
mod imports;
mod prelude;
mod types;
mod visit;

// Re-exports for consumers
pub use defs::{ExpandError, ExpandErrorKind, WrongArity};
pub use expr::{
    ApplyExpr, BinaryExpr, BinaryOp, CallExpr, EveryExpr, EveryStep, Expr, ExprKind, Function,
    QuantifiedExpr, Quantifier, Reference, ReferenceBase, UnaryExpr, UnaryOp,
};
pub use imports::{Import, SpanOrigin};
pub use prelude::{prelude_names, prelude_type};
pub use types::{
    AnnotatedType, BuiltinType, DefDecl, EnvName, Field, MapType, MeasureType, Metadata,
    RecordType, RefinedType, Schema, SchemaVersion, TypeDecl, TypeExpr, TypeKind,
};
pub use visit::{VisitExpr, VisitType, walk_expr, walk_record, walk_type};
