//! Responsibility matrix of a process: one row per task in display order,
//! one column per role sorted by id, the letter of the role in each cell.

use std::collections::BTreeSet;

use crate::model::ResponsibilityModel;
use crate::resolved::{self, QualifiedId, Responsibilities};

/// The letter held by `role` on a task, if any. A role holds at most one
/// letter on a task (E0302).
fn letter(roles: &Responsibilities, role: &QualifiedId) -> Option<&'static str> {
    if roles.responsible.contains(role) {
        Some("R")
    } else if roles.accountable == *role {
        Some("A")
    } else if roles.support.contains(role) {
        Some("S")
    } else if roles.consulted.contains(role) {
        Some("C")
    } else if roles.informed.contains(role) {
        Some("I")
    } else {
        None
    }
}

/// Explains the letters of the model.
pub(super) fn legend(model: ResponsibilityModel) -> &'static str {
    match model {
        ResponsibilityModel::Rasic => {
            "R: Responsible, A: Accountable, S: Support, C: Consulted, I: Informed."
        }
        ResponsibilityModel::Raci => "R: Responsible, A: Accountable, C: Consulted, I: Informed.",
    }
}

/// The Markdown table of a process, or `None` when it has no task.
/// `role` and `task` render the header of a column and the first cell of a
/// row.
pub(super) fn matrix(
    process: &resolved::Process,
    role: impl Fn(&QualifiedId) -> String,
    task: impl Fn(&QualifiedId, &resolved::Node) -> String,
) -> Option<String> {
    let tasks: Vec<_> = process.tasks().collect();
    if tasks.is_empty() {
        return None;
    }
    let roles: BTreeSet<&QualifiedId> = tasks
        .iter()
        .flat_map(|(_, t)| {
            let r = &t.responsibilities;
            r.responsible
                .iter()
                .chain([&r.accountable])
                .chain(&r.support)
                .chain(&r.consulted)
                .chain(&r.informed)
        })
        .collect();
    let mut header = vec!["Task".to_owned()];
    header.extend(roles.iter().map(|id| role(id)));
    let mut lines = vec![row(&header), row(&vec!["---".to_owned(); header.len()])];
    for (id, t) in &tasks {
        let mut cells = vec![task(id, &process.nodes[*id])];
        cells.extend(
            roles
                .iter()
                .map(|role| letter(&t.responsibilities, role).unwrap_or("").to_owned()),
        );
        lines.push(row(&cells));
    }
    Some(lines.join("\n"))
}

fn row(cells: &[String]) -> String {
    format!("| {} |", cells.join(" | "))
}
