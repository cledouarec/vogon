//! Semantic validation of a loaded workspace.
//!
//! Runs once every reference resolves: a local reference designates an
//! element of the expected kind. References to dependencies (`alias:id`) and
//! tailoring operations are left to the resolution of tailored processes.

mod flow;
mod responsibilities;
mod status;
mod tree;
mod usage;

use crate::diagnostic::Diagnostic;
use crate::model::Workspace;

/// Appends the diagnostics of every semantic rule.
pub(crate) fn validate(workspace: &Workspace, diagnostics: &mut Vec<Diagnostic>) {
    responsibilities::check(workspace, diagnostics);
    status::check(workspace, diagnostics);
    let tree = tree::Tree::new(&workspace.elements);
    flow::check(workspace, &tree, diagnostics);
    usage::check(workspace, &tree, diagnostics);
}
