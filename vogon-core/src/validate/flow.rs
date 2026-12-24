//! Flow: forward links (E0201, E0202), backward links (E0203) and work
//! products consumed (W0201).
//!
//! The rules run on the elements of the workspace first, with their local
//! links. An element placed by a tailoring operation has no parent in the
//! workspace: its forward links are checked for cycles only there. Tailored
//! processes are then checked as a whole, on their resolved tree, with the
//! links to their dependencies and the fields set by `override`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::resolve::{Key, ProcessTree, Universe};
use super::tree::Tree;
use crate::diagnostic::{Code, Diagnostic};
use crate::model::{Element, Id, Reference, Target, Task, Workspace};
use crate::source::Span;

/// Forward links by source: the elements it is after, with the reference.
type Edges<'r, N> = BTreeMap<N, Vec<(N, &'r Reference)>>;

pub(super) fn check<'a>(
    workspace: &'a Workspace,
    tree: &Tree<'a>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let before = diagnostics.len();
    let edges = forward_links(workspace, tree, diagnostics);
    report_cycles(&edges, |id| id.to_string(), diagnostics);
    if diagnostics.len() > before {
        // Upstream tasks are only defined on valid forward links.
        return;
    }
    let predecessors = predecessors(&edges, |id| tree.tasks_of(id).collect());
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

/// Checks the flow of the resolved tree of a tailored process. Problems
/// already reported on the elements of the workspace are not repeated.
pub(super) fn check_process<'a>(
    universe: &Universe<'a>,
    key: Key<'a>,
    process: &ProcessTree<'a>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut found = Vec::new();
    let name = |key: Key<'_>| universe.name(key);
    let parents = process.parents();
    let mut edges: Edges<'a, Key<'a>> = Edges::new();
    for (&key, node) in &process.nodes {
        for link in &node.after {
            let parent = parents.get(&key).copied().flatten();
            let target_parent = parents.get(&link.to).copied();
            if target_parent != Some(parent) {
                let parent =
                    parent.map_or_else(|| "the process".to_owned(), |p| format!("`{}`", name(p)));
                found.push(non_sibling(
                    &name(key),
                    &name(link.to),
                    &parent,
                    link.reference.span,
                ));
                continue;
            }
            edges
                .entry(key)
                .or_default()
                .push((link.to, link.reference));
        }
    }
    report_cycles(&edges, name, &mut found);
    if found.is_empty() {
        let predecessors = predecessors(&edges, |key| process.tasks_of(key));
        for (&key, node) in &process.nodes {
            if !node.is_task() {
                continue;
            }
            let upstream = upstream(&predecessors, key);
            let links = [("feedback", &node.feedback), ("rework", &node.rework)];
            for (kind, links) in links {
                for link in links.iter().filter(|l| !upstream.contains(&l.to)) {
                    found.push(not_upstream(
                        kind,
                        &name(key),
                        &name(link.to),
                        link.reference.span,
                    ));
                }
            }
            for input in &node.inputs {
                let produced = upstream.iter().any(|before| {
                    process
                        .nodes
                        .get(before)
                        .is_some_and(|producer| producer.outputs.contains(&input.to))
                });
                if !produced {
                    found.push(not_produced(
                        &name(input.to),
                        &name(key),
                        input.reference.span,
                    ));
                }
            }
        }
    }
    let process_name = universe.name(key);
    for diagnostic in found {
        // The same problem on an element of the workspace is reported once.
        let known = diagnostics.iter().any(|d| {
            d.code() == diagnostic.code()
                && d.message() == diagnostic.message()
                && d.label() == diagnostic.label()
        });
        if !known {
            let help = format!(
                "found in the tailored process `{process_name}`; {}",
                diagnostic.help().unwrap_or_default()
            );
            diagnostics.push(diagnostic.with_help(help));
        }
    }
}

/// Direct predecessors of each task in the flattened forward graph: when
/// `x` is after `y`, every task of `y` precedes every task of `x`.
fn predecessors<N: Ord + Copy>(
    edges: &Edges<'_, N>,
    tasks_of: impl Fn(N) -> Vec<N>,
) -> BTreeMap<N, BTreeSet<N>> {
    let mut predecessors: BTreeMap<N, BTreeSet<N>> = BTreeMap::new();
    for (&later, links) in edges {
        let later = tasks_of(later);
        for &(earlier, _) in links {
            let earlier = tasks_of(earlier);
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
fn upstream<N: Ord + Copy>(predecessors: &BTreeMap<N, BTreeSet<N>>, task: N) -> BTreeSet<N> {
    let mut seen = BTreeSet::new();
    let mut stack = vec![task];
    while let Some(node) = stack.pop() {
        for &before in predecessors.get(&node).into_iter().flatten() {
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
            diagnostics.push(not_upstream(
                kind,
                id.as_str(),
                target.as_str(),
                link.to.span,
            ));
        }
    }
}

fn not_upstream(kind: &str, id: &str, target: &str, span: Span) -> Diagnostic {
    Diagnostic::new(
        Code::E0203,
        format!("{kind} link from `{id}` to `{target}`, which is not upstream"),
    )
    .with_label(span, format!("`{target}` does not precede `{id}`"))
    .with_help(
        "a backward link goes to a task that comes earlier in the forward links; add the missing `after` links, or fix the target",
    )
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
        diagnostics.push(not_produced(product.as_str(), id.as_str(), input.span));
    }
}

fn not_produced(product: &str, id: &str, span: Span) -> Diagnostic {
    Diagnostic::new(
        Code::W0201,
        format!("no upstream task produces `{product}`"),
    )
    .with_label(span, format!("consumed by `{id}`"))
    .with_help(format!(
        "produce it in a task that `{id}` comes after, or remove it from the inputs"
    ))
}

/// Reports E0202 and returns the other forward links.
fn forward_links<'a>(
    workspace: &'a Workspace,
    tree: &Tree<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Edges<'a, &'a Id> {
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
                diagnostics.push(non_sibling(
                    id.as_str(),
                    target.as_str(),
                    &format!("`{parent}`"),
                    reference.span,
                ));
                continue;
            }
            edges.entry(id).or_default().push((target, reference));
        }
    }
    edges
}

/// E0202; `parent` is the parent of `id`, as written in the label.
fn non_sibling(id: &str, target: &str, parent: &str, span: Span) -> Diagnostic {
    Diagnostic::new(
        Code::E0202,
        format!("`{id}` and `{target}` are not siblings"),
    )
    .with_label(span, format!("not contained by {parent}"))
    .with_help(
        "`after` only links elements contained by the same parent; order their ancestors instead",
    )
}

/// Reports E0201 once per strongly connected component, with the shortest
/// cycle through its smallest node.
fn report_cycles<N: Ord + Copy>(
    edges: &Edges<'_, N>,
    name: impl Fn(N) -> String,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut reported: BTreeSet<N> = BTreeSet::new();
    for &start in edges.keys() {
        if reported.contains(&start) {
            continue;
        }
        let Some(cycle) = shortest_cycle(edges, start) else {
            continue;
        };
        reported.extend(
            reachable(edges, start)
                .into_iter()
                .filter(|&node| reachable(edges, node).contains(&start)),
        );
        let message = match cycle.as_slice() {
            [_] => format!("`{}` is after itself", name(start)),
            [(next, _), rest @ ..] => {
                let mut message = format!("`{}` is after `{}`", name(start), name(*next));
                for (node, _) in rest {
                    message.push_str(&format!(", which is after `{}`", name(*node)));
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
fn shortest_cycle<'r, N: Ord + Copy>(
    edges: &Edges<'r, N>,
    start: N,
) -> Option<Vec<(N, &'r Reference)>> {
    let mut previous: BTreeMap<N, (N, &Reference)> = BTreeMap::new();
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(node) = queue.pop_front() {
        for &(next, reference) in edges.get(&node).into_iter().flatten() {
            if next == start {
                let mut path = vec![(next, reference)];
                let mut current = node;
                while current != start {
                    let (before, link) = previous[&current];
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
fn reachable<N: Ord + Copy>(edges: &Edges<'_, N>, from: N) -> BTreeSet<N> {
    let mut seen = BTreeSet::from([from]);
    let mut stack = vec![from];
    while let Some(node) = stack.pop() {
        for &(next, _) in edges.get(&node).into_iter().flatten() {
            if seen.insert(next) {
                stack.push(next);
            }
        }
    }
    seen
}
