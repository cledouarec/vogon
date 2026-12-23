//! Usage: W0101, W0102, W0202.

use std::collections::BTreeSet;

use super::tree::Tree;
use crate::diagnostic::{Code, Diagnostic};
use crate::load::visit_references;
use crate::model::{
    Element, Id, Process, Reference, Structure, TailoringOperation, Target, Workspace,
};

pub(super) fn check(workspace: &Workspace, tree: &Tree<'_>, diagnostics: &mut Vec<Diagnostic>) {
    let elements = &workspace.elements;
    let mut referenced: BTreeSet<Id> = BTreeSet::new();
    let mut consumed: BTreeSet<&Id> = BTreeSet::new();
    let mut produced: BTreeSet<&Id> = BTreeSet::new();
    for element in elements.values() {
        visit_references(element, &mut |reference, _| {
            if let Target::Local(id) = &reference.target {
                referenced.insert(id.clone());
            }
        });
        match element {
            Element::Task(task) => {
                consumed.extend(local(&task.inputs));
                produced.extend(local(&task.outputs));
            }
            Element::Process(Process {
                structure: Structure::Extends { tailoring, .. },
                ..
            }) => {
                for operation in tailoring {
                    if let TailoringOperation::Override { set, .. } = operation {
                        consumed.extend(local(set.inputs.as_deref().unwrap_or(&[])));
                        produced.extend(local(set.outputs.as_deref().unwrap_or(&[])));
                    }
                }
            }
            _ => {}
        }
    }

    for element in elements.values() {
        let common = element.common();
        let id = &common.id;
        match element {
            Element::Role(_) | Element::WorkProduct(_) | Element::Guidance(_)
                if !referenced.contains(id) =>
            {
                let kind = element.kind().as_str().replace('_', " ");
                diagnostics.push(
                    Diagnostic::new(Code::W0101, format!("{kind} `{id}` is never referenced"))
                        .with_label(common.span, format!("no element refers to this {kind}"))
                        .with_help("reference it, or remove it"),
                );
            }
            Element::Task(_) | Element::Activity(_) if !tree.is_in_process(id) => {
                let kind = element.kind();
                diagnostics.push(
                    Diagnostic::new(
                        Code::W0102,
                        format!("{kind} `{id}` is not contained by any process"),
                    )
                    .with_label(common.span, "not in the tree of a process")
                    .with_help(
                        "add it to the `contains` list of a process or of one of its activities, or remove it",
                    ),
                );
            }
            _ => {}
        }
        if let Element::WorkProduct(_) = element
            && produced.contains(id)
            && !consumed.contains(id)
        {
            diagnostics.push(
                Diagnostic::new(
                    Code::W0202,
                    format!("work product `{id}` is produced but never consumed"),
                )
                .with_label(common.span, "in the `outputs` of a task only")
                .with_help("add it to the `inputs` of a task, or remove it from the outputs"),
            );
        }
    }
}

fn local(references: &[Reference]) -> impl Iterator<Item = &Id> {
    references.iter().filter_map(|r| match &r.target {
        Target::Local(id) => Some(id),
        Target::External { .. } => None,
    })
}
