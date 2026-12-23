//! Containment tree of the workspace: the parent of each task and activity,
//! and the elements placed by tailoring operations.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Element, Id, Kind, Process, Reference, Structure, TailoringOperation, Target};

/// Parents of the tasks and activities of the workspace.
pub(super) struct Tree<'a> {
    elements: &'a BTreeMap<Id, Element>,
    parents: BTreeMap<&'a Id, &'a Id>,
    tailored: BTreeSet<&'a Id>,
    in_process: BTreeSet<&'a Id>,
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
        let mut tree = Self {
            elements,
            parents,
            tailored: BTreeSet::new(),
            in_process: BTreeSet::new(),
        };
        let tailoring_roots = tailoring_roots(elements);
        let process_roots = elements.values().filter_map(|element| match element {
            Element::Process(_) => Some(local_nodes(elements, children(element))),
            _ => None,
        });
        tree.in_process = tree.descendants(
            process_roots
                .flatten()
                .chain(tailoring_roots.iter().copied()),
        );
        tree.tailored = tree.descendants(tailoring_roots);
        tree
    }

    /// Whether `id` belongs to the tree of a process, or is placed into
    /// one by a tailoring operation.
    pub(super) fn is_in_process(&self, id: &Id) -> bool {
        self.in_process.contains(id)
    }

    /// Activity or process listing `id` in its `contains`, if any.
    pub(super) fn parent(&self, id: &Id) -> Option<&'a Id> {
        self.parents.get(id).copied()
    }

    /// Whether `id` is placed into a base process by a tailoring operation,
    /// directly or through one of its ancestors. Its position in the flow
    /// is known once the tailored process is resolved.
    pub(super) fn is_tailored(&self, id: &Id) -> bool {
        self.tailored.contains(id)
    }

    /// `id` and every task and activity below it. Terminates on a
    /// containment cycle, which only exists outside processes.
    pub(super) fn descendants(&self, roots: impl IntoIterator<Item = &'a Id>) -> BTreeSet<&'a Id> {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<&Id> = roots.into_iter().collect();
        while let Some(id) = stack.pop() {
            if seen.insert(id)
                && let Some(element) = self.elements.get(id)
            {
                stack.extend(local_nodes(self.elements, children(element)));
            }
        }
        seen
    }

    /// The tasks of `id`: itself if it is a task, the tasks below it if it
    /// is an activity.
    pub(super) fn tasks_of(&self, id: &'a Id) -> impl Iterator<Item = &'a Id> {
        let elements = self.elements;
        self.descendants([id])
            .into_iter()
            .filter(move |id| matches!(elements.get(*id), Some(Element::Task(_))))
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

/// Local tasks and activities that tailoring operations place into a base
/// process: `add`, `replace ... with`, and `contains` set by `override`.
fn tailoring_roots(elements: &BTreeMap<Id, Element>) -> Vec<&Id> {
    let mut roots = Vec::new();
    for element in elements.values() {
        let Element::Process(Process {
            structure: Structure::Extends { tailoring, .. },
            ..
        }) = element
        else {
            continue;
        };
        for operation in tailoring {
            let placed: &[Reference] = match operation {
                TailoringOperation::Add { element, .. } => std::slice::from_ref(element),
                TailoringOperation::Replace { with, .. } => std::slice::from_ref(with),
                TailoringOperation::Override { set, .. } => set.contains.as_deref().unwrap_or(&[]),
                TailoringOperation::Remove { .. } => &[],
            };
            roots.extend(local_nodes(elements, placed));
        }
    }
    roots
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
