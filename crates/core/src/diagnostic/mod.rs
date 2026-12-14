//! Diagnostics shared by every Darl front-end and check: stable codes,
//! severities, source-located labels, and renderers for people and for
//! programs.
//!
//! # Architecture
//!
//! - `model`: the diagnostic data model
//! - `read`: a value read past the problems found in it
//! - `codes`: codes the language and the format readers both report
//! - `render`: human-readable output in the style of `rustc`, and one line
//!   per diagnostic for programs

// Data model
pub mod codes;
mod model;
mod read;

// Output
mod render;

// Re-exports for consumers
pub use model::{Code, Diagnostic, Label, Severity};
pub use read::Read;
pub use render::{render_compact, render_human};
