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

/// The responsibility matrix of a process: the roles of its columns and, for
/// each task, the letter of each role (empty when it holds none).
pub(super) struct Matrix<'p> {
    pub(super) roles: Vec<&'p QualifiedId>,
    pub(super) rows: Vec<(&'p QualifiedId, Vec<&'static str>)>,
}

/// The matrix of a process, or `None` when it has no task.
pub(super) fn matrix(process: &resolved::Process) -> Option<Matrix<'_>> {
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
    let rows = tasks
        .iter()
        .map(|(id, t)| {
            let letters = roles
                .iter()
                .map(|role| letter(&t.responsibilities, role).unwrap_or(""))
                .collect();
            (*id, letters)
        })
        .collect();
    Some(Matrix {
        roles: roles.into_iter().collect(),
        rows,
    })
}
