//! Flow: forward links (E0201, E0202).
//!
//! `after` links of the current workspace only; links to dependencies are
//! checked with the resolution of tailored processes. An element placed by
//! a tailoring operation has no parent in the workspace yet: its links are
//! checked for cycles only.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::tree::Tree;
use crate::diagnostic::{Code, Diagnostic};
use crate::model::{Element, Id, Reference, Target, Workspace};

/// Forward links by source: the elements it is after, with the reference.
type Edges<'a> = BTreeMap<&'a Id, Vec<(&'a Id, &'a Reference)>>;

pub(super) fn check(workspace: &Workspace, tree: &Tree<'_>, diagnostics: &mut Vec<Diagnostic>) {
    let edges = forward_links(workspace, tree, diagnostics);
    report_cycles(&edges, diagnostics);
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
