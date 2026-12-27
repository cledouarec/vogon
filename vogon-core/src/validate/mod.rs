//! Semantic validation of a loaded workspace.
//!
//! Runs once every reference resolves: a reference designates an element of
//! the expected kind, in the workspace or in one of its dependencies. The
//! rules on the elements of the workspace run first; processes are then
//! resolved, and tailored processes checked as a whole.

mod flow;
mod resolve;
mod responsibilities;
mod status;
mod tree;
mod usage;

use std::collections::BTreeMap;

use crate::diagnostic::Diagnostic;
use crate::model::{Id, Workspace};
use crate::resolved;
use crate::source::Sources;

/// Appends the diagnostics of every semantic rule, and returns the processes
/// of the workspace that resolve.
pub(crate) fn validate(
    workspace: &Workspace,
    sources: &Sources,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeMap<Id, resolved::Process> {
    responsibilities::check(workspace, diagnostics);
    status::check(workspace, diagnostics);
    let tree = tree::Tree::new(&workspace.elements);
    flow::check(workspace, &tree, diagnostics);
    usage::check(workspace, &tree, diagnostics);
    let universe = resolve::Universe::new(workspace);
    let mut processes = BTreeMap::new();
    for (key, tailored, process) in resolve::check(&universe, sources, diagnostics) {
        if tailored {
            flow::check_process(&universe, key, &process, diagnostics);
        }
        if let Some(published) = universe.publish(&process) {
            processes.insert(key.1.clone(), published);
        }
    }
    processes
}
