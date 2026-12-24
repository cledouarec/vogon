//! Responsibilities of tasks: E0301, E0302, E0303. Responsibilities set by
//! an `override` operation follow the same rules, with the responsibility
//! model of the workspace that writes them.

use crate::diagnostic::{Code, Diagnostic};
use crate::model::{
    Element, Process, Reference, Responsibilities, ResponsibilityModel, Structure,
    TailoringOperation, Target, Workspace,
};
use crate::source::Span;

pub(super) fn check(workspace: &Workspace, diagnostics: &mut Vec<Diagnostic>) {
    let model = workspace.manifest.responsibility_model;
    for element in workspace.elements.values() {
        match element {
            Element::Task(task) => check_task(
                &task.common.id.to_string(),
                task.common.span,
                &task.responsibilities,
                model,
                diagnostics,
            ),
            Element::Process(Process {
                structure: Structure::Extends { tailoring, .. },
                ..
            }) => {
                for operation in tailoring {
                    if let TailoringOperation::Override { target, set } = operation
                        && let Some(r) = &set.responsibilities
                    {
                        let id = target.target.to_string();
                        check_task(&id, target.span, r, model, diagnostics);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Checks the responsibilities `r` of the task `id`; `span` locates the task.
fn check_task(
    id: &str,
    span: Span,
    r: &Responsibilities,
    model: ResponsibilityModel,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if r.responsible.is_empty() {
        diagnostics.push(
            Diagnostic::new(Code::E0301, format!("task `{id}` has no responsible role"))
                .with_label(span, "no role in `responsibilities.responsible`")
                .with_help("list at least one role doing the work in `responsible`"),
        );
    }
    if model == ResponsibilityModel::Raci
        && let Some(first) = r.support.first()
    {
        diagnostics.push(
            Diagnostic::new(Code::E0303, "`support` is not a letter of the RACI model")
                .with_label(first.span, "the manifest selects `raci`")
                .with_help(
                    "move these roles to `responsible` or `consulted`, or select `responsibility_model: rasic` in the manifest",
                ),
        );
    }
    let letters: [(&str, &[Reference]); 5] = [
        ("responsible", &r.responsible),
        ("accountable", std::slice::from_ref(&r.accountable)),
        ("support", &r.support),
        ("consulted", &r.consulted),
        ("informed", &r.informed),
    ];
    let mut seen: Vec<(&Target, &str)> = Vec::new();
    for (letter, roles) in letters {
        for role in roles {
            let first = seen.iter().find(|(target, _)| *target == &role.target);
            let Some(&(_, first)) = first else {
                seen.push((&role.target, letter));
                continue;
            };
            let message = if first == letter {
                format!("`{}` is listed twice as {letter} on `{id}`", role.target)
            } else {
                format!("`{}` is both {first} and {letter} on `{id}`", role.target)
            };
            diagnostics.push(
                Diagnostic::new(Code::E0302, message)
                    .with_label(role.span, format!("already {first}"))
                    .with_help(
                        "a role holds at most one letter on a task; keep the one that applies",
                    ),
            );
        }
    }
}
