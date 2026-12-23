//! Responsibilities of tasks: E0301, E0302, E0303.

use crate::diagnostic::{Code, Diagnostic};
use crate::model::{Element, Reference, ResponsibilityModel, Target, Task, Workspace};

pub(super) fn check(workspace: &Workspace, diagnostics: &mut Vec<Diagnostic>) {
    let model = workspace.manifest.responsibility_model;
    for element in workspace.elements.values() {
        if let Element::Task(task) = element {
            check_task(task, model, diagnostics);
        }
    }
}

fn check_task(task: &Task, model: ResponsibilityModel, diagnostics: &mut Vec<Diagnostic>) {
    let id = &task.common.id;
    let r = &task.responsibilities;
    if r.responsible.is_empty() {
        diagnostics.push(
            Diagnostic::new(Code::E0301, format!("task `{id}` has no responsible role"))
                .with_label(
                    task.common.span,
                    "no role in `responsibilities.responsible`",
                )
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
