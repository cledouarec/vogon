//! Status consistency: E0401, W0401.

use crate::diagnostic::{Code, Diagnostic};
use crate::load::visit_references;
use crate::model::{Status, Target, Workspace};

pub(super) fn check(workspace: &Workspace, diagnostics: &mut Vec<Diagnostic>) {
    for element in workspace.elements.values() {
        let source = element.id();
        let status = element.common().status;
        visit_references(element, &mut |reference, _| {
            let Target::Local(id) = &reference.target else {
                return;
            };
            let Some(target) = workspace.elements.get(id) else {
                return;
            };
            let state = match target.common().status {
                Status::Deprecated => {
                    diagnostics.push(
                        Diagnostic::new(
                            Code::W0401,
                            format!("`{source}` references deprecated `{id}`"),
                        )
                        .with_label(reference.span, "deprecated")
                        .with_help(
                            "reference the element that replaces it, or remove the reference",
                        ),
                    );
                    return;
                }
                Status::Draft => "a draft",
                Status::Review => "in review",
                Status::Approved => return,
            };
            if status == Status::Approved {
                diagnostics.push(
                    Diagnostic::new(
                        Code::E0401,
                        format!("approved `{source}` references `{id}`, which is {state}"),
                    )
                    .with_label(reference.span, format!("`{id}` is not approved"))
                    .with_help(format!(
                        "approve `{id}` first, or move `{source}` back to `review`"
                    )),
                );
            }
        });
    }
}
