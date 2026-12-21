//! Loading and checking configurations: each file read by its extension,
//! files, environment variables, and assignments layered into one
//! configuration, and that configuration checked against its schemas; or
//! a JSON value a program holds checked against a schema loaded once.

// Reading
mod error;
mod files;

// Layering
mod env;
mod layers;

// Checking
mod codes;
mod evaluate;
mod json;
mod report;

pub use codes::{CODES_PAGE, code_meaning, code_section};
pub use env::ENV_CODES;
pub use error::{LoadError, Result};
pub use evaluate::{
    CheckedConfig, Evaluation, Origins, Reading, Request, SchemaSource, SchemaText, evaluate,
    has_errors,
};
pub use files::{Config, ConfigSource, ConfigText, ReadOptions, load_config, load_documents};
pub use json::check_json;
pub use report::{SarifTool, diagnostic_json, sarif_log};
