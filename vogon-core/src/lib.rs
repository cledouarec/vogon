//! Core library of [Vogon](https://github.com/cledouarec/vogon), a
//! process-as-code tool.
//!
//! This crate holds all the logic: loading a workspace, validating it and
//! generating its documentation. User interfaces, such as the `vogon` CLI,
//! are thin layers on top of it.
//!
//! Loading goes through three stages: source files are read and parsed as
//! YAML into internal raw types that keep source locations, then converted
//! into the [`model`], whose references are resolved. Every problem is
//! reported as a [`Diagnostic`] with a stable [`Code`].

pub mod diagnostic;
pub mod docs;
mod init;
mod load;
pub mod model;
mod raw;
pub mod resolved;
mod schema;
pub mod source;
mod validate;

use std::path::Path;

pub use diagnostic::{Code, Diagnostic, Level};
pub use docs::{Documentation, GenerateError, generate};
pub use init::{InitError, init};
pub use load::{FORMAT_VERSION, LoadError, Loaded, MANIFEST, load};
pub use schema::element_schema;

/// Options of [`check`].
#[derive(Debug, Clone, Copy, Default)]
pub struct CheckOptions {
    /// Report every warning as an error.
    pub deny_warnings: bool,
}

/// Loads the workspace of the manifest file `manifest` and applies its lint
/// configuration to the diagnostics.
pub fn check(manifest: &Path, options: CheckOptions) -> Result<Loaded, LoadError> {
    let mut loaded = load(manifest)?;
    loaded.diagnostics = loaded.lints.apply(
        std::mem::take(&mut loaded.diagnostics),
        options.deny_warnings,
    );
    if diagnostic::count(&loaded.diagnostics).0 > 0 {
        loaded.workspace = None;
    }
    Ok(loaded)
}
