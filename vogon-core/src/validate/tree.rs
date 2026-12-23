//! Containment tree of the workspace: the parent of each task and activity.

use std::collections::BTreeMap;

use crate::model::{Element, Id, Kind, Process, Reference, Structure, Target};

/// Parents of the tasks and activities of the workspace.
pub(super) struct Tree<'a> {
    parents: BTreeMap<&'a Id, &'a Id>,
}

impl<'a> Tree<'a> {
    pub(super) fn new(elements: &'a BTreeMap<Id, Element>) -> Self {
        let mut parents = BTreeMap::new();
        for element in elements.values() {
            for child in local_nodes(elements, children(element)) {
                // E0104 guarantees a single parent.
                parents.entry(child).or_insert(element.id());
            }
        }
        Self { parents }
    }

    /// Activity or process listing `id` in its `contains`, if any.
    pub(super) fn parent(&self, id: &Id) -> Option<&'a Id> {
        self.parents.get(id).copied()
    }
}

/// The `contains` list of an activity or of a process that does not extend
/// another one.
fn children(element: &Element) -> &[Reference] {
    match element {
        Element::Activity(a) => &a.contains,
        Element::Process(Process {
            structure: Structure::Contains(children),
            ..
        }) => children,
        _ => &[],
    }
}

/// Local references designating a task or an activity.
fn local_nodes<'a>(
    elements: &'a BTreeMap<Id, Element>,
    references: &'a [Reference],
) -> impl Iterator<Item = &'a Id> {
    references.iter().filter_map(move |r| match &r.target {
        Target::Local(id)
            if elements
                .get(id)
                .is_some_and(|e| matches!(e.kind(), Kind::Task | Kind::Activity)) =>
        {
            Some(id)
        }
        _ => None,
    })
}
