//! Flow: forward links (E0201, E0202), backward links (E0203) and work
//! products consumed (W0201).
//!
//! Links of the current workspace only; links to dependencies are checked
//! with the resolution of tailored processes. An element placed by a
//! tailoring operation has no parent in the workspace yet: its forward
//! links are checked for cycles only, and its upstream tasks are not known.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::tree::Tree;
use crate::diagnostic::{Code, Diagnostic};
use crate::model::{Element, Id, Reference, Target, Task, Workspace};

/// Forward links by source: the elements it is after, with the reference.
type Edges<'a> = BTreeMap<&'a Id, Vec<(&'a Id, &'a Reference)>>;

pub(super) fn check<'a>(
    workspace: &'a Workspace,
    tree: &Tree<'a>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let before = diagnostics.len();
    let edges = forward_links(workspace, tree, diagnostics);
    report_cycles(&edges, diagnostics);
    if diagnostics.len() > before {
        // Upstream tasks are only defined on valid forward links.
        return;
    }
    let predecessors = predecessors(&edges, tree);
    for element in workspace.elements.values() {
        let Element::Task(task) = element else {
            continue;
        };
        if tree.is_tailored(&task.common.id) {
            continue;
        }
        let upstream = upstream(&predecessors, &task.common.id);
        backward_links(task, &upstream, diagnostics);
        inputs(workspace, task, &upstream, diagnostics);
    }
}

/// Direct predecessors of each task in the flattened forward graph: when
/// `x` is after `y`, every task of `y` precedes every task of `x`.
fn predecessors<'a>(edges: &Edges<'a>, tree: &Tree<'a>) -> BTreeMap<&'a Id, BTreeSet<&'a Id>> {
    let mut predecessors: BTreeMap<&Id, BTreeSet<&Id>> = BTreeMap::new();
    for (&later, links) in edges {
        let later: Vec<&Id> = tree.tasks_of(later).collect();
        for &(earlier, _) in links {
            let earlier: Vec<&Id> = tree.tasks_of(earlier).collect();
            for &task in &later {
                predecessors
                    .entry(task)
                    .or_default()
                    .extend(earlier.iter().copied());
            }
        }
    }
    predecessors
}

/// Tasks preceding `task` in the flattened forward graph.
fn upstream<'a>(
    predecessors: &BTreeMap<&'a Id, BTreeSet<&'a Id>>,
    task: &'a Id,
) -> BTreeSet<&'a Id> {
    let mut seen = BTreeSet::new();
    let mut stack = vec![task];
    while let Some(node) = stack.pop() {
        for &before in predecessors.get(node).into_iter().flatten() {
            if seen.insert(before) {
                stack.push(before);
            }
        }
    }
    seen
}

/// E0203: feedback and rework links go back to an upstream task.
fn backward_links(task: &Task, upstream: &BTreeSet<&Id>, diagnostics: &mut Vec<Diagnostic>) {
    let id = &task.common.id;
    for (kind, links) in [("feedback", &task.feedback), ("rework", &task.rework)] {
        for link in links {
            let Target::Local(target) = &link.to.target else {
                continue;
            };
            if upstream.contains(target) {
                continue;
            }
            diagnostics.push(
                Diagnostic::new(
                    Code::E0203,
                    format!("{kind} link from `{id}` to `{target}`, which is not upstream"),
                )
                .with_label(link.to.span, format!("`{target}` does not precede `{id}`"))
                .with_help(
                    "a backward link goes to a task that comes earlier in the forward links; add the missing `after` links, or fix the target",
                ),
            );
        }
    }
}

/// W0201: every work product consumed is produced by an upstream task.
fn inputs(
    workspace: &Workspace,
    task: &Task,
    upstream: &BTreeSet<&Id>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let id = &task.common.id;
    for input in &task.inputs {
        let Target::Local(product) = &input.target else {
            continue;
        };
        let produced = upstream.iter().any(|before| {
            matches!(
                workspace.elements.get(*before),
                Some(Element::Task(producer))
                    if producer.outputs.iter().any(|output| output.target == input.target)
            )
        });
        if produced {
            continue;
        }
        diagnostics.push(
            Diagnostic::new(
                Code::W0201,
                format!("no upstream task produces `{product}`"),
            )
            .with_label(input.span, format!("consumed by `{id}`"))
            .with_help(format!(
                "produce it in a task that `{id}` comes after, or remove it from the inputs"
            )),
        );
    }
}

/// Reports E0202 and returns the other forward links.
fn forward_links<'a>(
    workspace: &'a Workspace,
    tree: &Tree<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Edges<'a> {
    let mut edges = Edges::new();
    for element in workspace.elements.values() {
        let after = match element {
            Element::Task(task) => &task.after,
            Element::Activity(activity) => &activity.after,
            _ => continue,
        };
        let id = element.id();
        for reference in after {
            let Target::Local(target) = &reference.target else {
                continue;
            };
            if let Some(parent) = tree.parent(id)
                && tree.parent(target) != Some(parent)
            {
                diagnostics.push(
                    Diagnostic::new(
                        Code::E0202,
                        format!("`{id}` and `{target}` are not siblings"),
                    )
                    .with_label(reference.span, format!("not contained by `{parent}`"))
                    .with_help(
                        "`after` only links elements contained by the same parent; order their ancestors instead",
                    ),
                );
                continue;
            }
            edges.entry(id).or_default().push((target, reference));
        }
    }
    edges
}

/// Reports E0201 once per strongly connected component, with the shortest
/// cycle through its smallest id.
fn report_cycles(edges: &Edges<'_>, diagnostics: &mut Vec<Diagnostic>) {
    let mut reported: BTreeSet<&Id> = BTreeSet::new();
    for &start in edges.keys() {
        if reported.contains(start) {
            continue;
        }
        let Some(cycle) = shortest_cycle(edges, start) else {
            continue;
        };
        reported.extend(
            reachable(edges, start)
                .into_iter()
                .filter(|&node| reachable(edges, node).contains(start)),
        );
        let message = match cycle.as_slice() {
            [_] => format!("`{start}` is after itself"),
            [(next, _), rest @ ..] => {
                let mut message = format!("`{start}` is after `{next}`");
                for (node, _) in rest {
                    message.push_str(&format!(", which is after `{node}`"));
                }
                message
            }
            [] => unreachable!("a cycle has at least one link"),
        };
        diagnostics.push(
            Diagnostic::new(Code::E0201, format!("cycle in forward links: {message}"))
                .with_label(cycle[0].1.span, "first link of the cycle")
                .with_help(
                    "forward links must be acyclic; remove one of the `after` links of the cycle",
                ),
        );
    }
}

/// Links of the shortest cycle from `start` back to itself, in order.
fn shortest_cycle<'a>(edges: &Edges<'a>, start: &'a Id) -> Option<Vec<(&'a Id, &'a Reference)>> {
    let mut previous: BTreeMap<&Id, (&Id, &Reference)> = BTreeMap::new();
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(node) = queue.pop_front() {
        for &(next, reference) in edges.get(node).into_iter().flatten() {
            if next == start {
                let mut path = vec![(next, reference)];
                let mut current = node;
                while current != start {
                    let (before, link) = previous[current];
                    path.push((current, link));
                    current = before;
                }
                path.reverse();
                return Some(path);
            }
            if seen.insert(next) {
                previous.insert(next, (node, reference));
                queue.push_back(next);
            }
        }
    }
    None
}

/// Nodes reachable from `from`, including itself.
fn reachable<'a>(edges: &Edges<'a>, from: &'a Id) -> BTreeSet<&'a Id> {
    let mut seen = BTreeSet::from([from]);
    let mut stack = vec![from];
    while let Some(node) = stack.pop() {
        for &(next, _) in edges.get(node).into_iter().flatten() {
            if seen.insert(next) {
                stack.push(next);
            }
        }
    }
    seen
}
