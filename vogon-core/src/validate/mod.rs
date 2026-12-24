//! Semantic validation of a loaded workspace.
//!
//! Runs once every reference resolves: a reference designates an element of
//! the expected kind, in the workspace or in one of its dependencies. The
//! rules on the elements of the workspace run first; tailored processes are
//! then resolved and checked as a whole.

mod flow;
mod resolve;
mod responsibilities;
mod status;
mod tree;
mod usage;

use crate::diagnostic::Diagnostic;
use crate::model::Workspace;
use crate::source::Sources;

/// Appends the diagnostics of every semantic rule.
pub(crate) fn validate(
    workspace: &Workspace,
    sources: &Sources,
    diagnostics: &mut Vec<Diagnostic>,
) {
    responsibilities::check(workspace, diagnostics);
    status::check(workspace, diagnostics);
    let tree = tree::Tree::new(&workspace.elements);
    flow::check(workspace, &tree, diagnostics);
    usage::check(workspace, &tree, diagnostics);
    let universe = resolve::Universe::new(workspace);
    for (key, process) in resolve::check(&universe, sources, diagnostics) {
        flow::check_process(&universe, key, &process, diagnostics);
    }
}
