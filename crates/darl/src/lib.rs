//! The Darl language: the value model, diagnostics, schemas, surface
//! syntax, and semantic checking of configurations against schemas.
//!
//! This crate is both the library and the `darl` command. The library is
//! [`darl-core`](https://docs.rs/darl-core), re-exported whole, so its
//! modules are reached as `darl::value`, `darl::schema`, and so on.
//!
//! The command needs the dependencies of the default `cli` feature. A
//! program that uses only the library leaves them out, adding the `load`
//! feature to read Darl, JSON, TOML, YAML, and KDL files as the command
//! does:
//!
//! ```sh
//! cargo add darl --no-default-features --features load
//! ```
//!
//! `load` is `load-core`, which reads Darl and JSON, with the `kdl`,
//! `toml`, and `yaml` features, each adding one format. A program that
//! reads only some formats names them, and leaves the other formats'
//! parsers out of its build:
//!
//! ```sh
//! cargo add darl --no-default-features --features load-core,toml
//! ```
//!
//! Reading a file in a format the build leaves out is a
//! `LoadError::FormatNotBuilt`, naming the feature that adds it.
//!
//! The `json-schema` feature adds `json_schema`, a schema written as JSON
//! Schema, as `darl json-schema` writes it. The `protocol` and `serde`
//! features turn on the modules of the same names in `darl-core`.

#[doc(inline)]
pub use darl_core::*;

#[cfg(feature = "json-schema")]
pub mod json_schema;
#[cfg(feature = "load-core")]
pub mod load;
