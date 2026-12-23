//! Property tests of the flow rules on generated workspaces.

use std::collections::BTreeSet;
use std::path::Path;

use proptest::prelude::*;
use vogon_core::{CheckOptions, Code, check};

/// `(i, j)`: element `i` is after element `j` (forward links), or task `i`
/// has a feedback link to task `j` (backward links).
type Links = BTreeSet<(usize, usize)>;

fn list(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(", "))
}

/// Targets of the links of `source`, in order.
fn targets(links: &Links, source: usize) -> impl Iterator<Item = usize> + '_ {
    links
        .iter()
        .filter(move |(s, _)| *s == source)
        .map(|(_, t)| *t)
}

fn task_id(i: usize) -> String {
    format!("task-{i}")
}

fn activity_id(i: usize) -> String {
    format!("activity-{i}")
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(format!("{name}.yaml")), text).unwrap();
}

/// A workspace whose process contains `top`. Tasks and activities are
/// numbered; tasks have no inputs nor outputs.
struct Generated {
    top: Vec<String>,
    /// `contains` and `after` of each activity.
    activities: Vec<(Vec<String>, Vec<String>)>,
    /// `after` and `feedback` of each task.
    tasks: Vec<(Vec<String>, Vec<String>)>,
}

impl Generated {
    fn write(&self) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        write(
            path,
            "vogon",
            "vogon: 1\nname: generated\nresponsibility_model: rasic\nsources: [\"*.yaml\"]\n",
        );
        for (id, name) in [
            ("architect", "Architect"),
            ("quality-manager", "Quality Manager"),
        ] {
            write(
                path,
                id,
                &format!(
                    "kind: role\nid: {id}\nname: {name}\nstatus: draft\ndescription: {name}.\n"
                ),
            );
        }
        write(
            path,
            "process",
            &format!(
                "kind: process\nid: process\nname: Process\nstatus: draft\nowner: quality-manager\ndescription: Generated.\ncontains: {}\n",
                list(self.top.iter().cloned())
            ),
        );
        for (i, (contains, after)) in self.activities.iter().enumerate() {
            write(
                path,
                &activity_id(i),
                &format!(
                    "kind: activity\nid: {}\nname: Activity\nstatus: draft\nlevel: activity\ndescription: Generated.\ncontains: {}\nafter: {}\n",
                    activity_id(i),
                    list(contains.iter().cloned()),
                    list(after.iter().cloned())
                ),
            );
        }
        for (i, (after, feedback)) in self.tasks.iter().enumerate() {
            let feedback = feedback
                .iter()
                .map(|to| format!("{{ to: {to}, condition: Generated. }}"));
            write(
                path,
                &task_id(i),
                &format!(
                    "kind: task\nid: {}\nname: Task\nstatus: draft\ndescription: Generated.\ninputs: []\noutputs: []\nentry_criteria: []\nexit_criteria: []\nafter: {}\nfeedback: {}\nrework: []\nresponsibilities:\n  responsible: [architect]\n  accountable: quality-manager\nguidance: []\n",
                    task_id(i),
                    list(after.iter().cloned()),
                    list(feedback)
                ),
            );
        }
        dir
    }
}

/// A process containing `n` tasks.
fn flat(n: usize, after: &Links, feedback: &Links) -> Generated {
    Generated {
        top: (0..n).map(task_id).collect(),
        activities: Vec::new(),
        tasks: (0..n)
            .map(|i| {
                (
                    targets(after, i).map(task_id).collect(),
                    targets(feedback, i).map(task_id).collect(),
                )
            })
            .collect(),
    }
}

fn codes(dir: &Path) -> Vec<Code> {
    let loaded = check(&dir.join("vogon.yaml"), CheckOptions::default()).unwrap();
    loaded.diagnostics.iter().map(|d| d.code()).collect()
}

/// `reach[i]` has bit `j` when `j` is reachable from `i` in one link or more.
fn closure(n: usize, links: &Links) -> Vec<u32> {
    let mut reach = vec![0u32; n];
    for &(i, j) in links {
        reach[i] |= 1 << j;
    }
    for k in 0..n {
        let via = reach[k];
        for row in &mut reach {
            if *row & (1 << k) != 0 {
                *row |= via;
            }
        }
    }
    reach
}

fn bit(mask: u32, i: usize) -> bool {
    mask & (1 << i) != 0
}

/// Number of strongly connected components holding a cycle.
fn cyclic_components(n: usize, links: &Links) -> usize {
    let reach = closure(n, links);
    let components: BTreeSet<u32> = (0..n)
        .filter(|&i| bit(reach[i], i))
        .map(|i| {
            (0..n)
                .filter(|&j| bit(reach[i], j) && bit(reach[j], i))
                .fold(0, |mask, j| mask | (1 << j))
        })
        .collect();
    components.len()
}

fn links(n: usize) -> impl Strategy<Value = Links> {
    prop::collection::btree_set((0..n, 0..n), 0..=2 * n)
}

/// Links from a higher index to a lower one only: always acyclic.
fn acyclic_links(n: usize) -> impl Strategy<Value = Links> {
    links(n).prop_map(|links| {
        links
            .into_iter()
            .filter(|(i, j)| i != j)
            .map(|(i, j)| (i.max(j), i.min(j)))
            .collect()
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn one_e0201_per_cyclic_component(
        (n, after) in (1..=8usize).prop_flat_map(|n| (Just(n), links(n)))
    ) {
        let dir = flat(n, &after, &Links::new()).write();
        let codes = codes(dir.path());
        prop_assert!(codes.iter().all(|c| *c == Code::E0201), "{codes:?}");
        prop_assert_eq!(codes.len(), cyclic_components(n, &after));
    }

    #[test]
    fn e0203_unless_the_target_precedes_the_source(
        (n, after, feedback) in (1..=8usize)
            .prop_flat_map(|n| (Just(n), acyclic_links(n), links(n)))
    ) {
        let dir = flat(n, &after, &feedback).write();
        let codes = codes(dir.path());
        let reach = closure(n, &after);
        let expected = feedback.iter().filter(|&&(s, t)| !bit(reach[s], t)).count();
        prop_assert!(codes.iter().all(|c| *c == Code::E0203), "{codes:?}");
        prop_assert_eq!(codes.len(), expected);
    }

    /// Activities ordered by `after` order every task they contain, and
    /// tasks are ordered within their activity.
    #[test]
    fn activity_order_applies_to_their_tasks(
        (m, k, outer, inner, feedback) in (1..=3usize, 1..=3usize)
            .prop_flat_map(|(m, k)| (
                Just(m),
                Just(k),
                acyclic_links(m),
                prop::collection::vec(acyclic_links(k), m),
                links(m * k),
            ))
    ) {
        // Task `t` is the task `t % k` of activity `t / k`.
        let generated = Generated {
            top: (0..m).map(activity_id).collect(),
            activities: (0..m)
                .map(|a| (
                    (0..k).map(|p| task_id(a * k + p)).collect(),
                    targets(&outer, a).map(activity_id).collect(),
                ))
                .collect(),
            tasks: (0..m * k)
                .map(|t| {
                    let a = t / k;
                    (
                        targets(&inner[a], t % k).map(|q| task_id(a * k + q)).collect(),
                        targets(&feedback, t).map(task_id).collect(),
                    )
                })
                .collect(),
        };
        let dir = generated.write();
        let codes = codes(dir.path());
        let outer_reach = closure(m, &outer);
        let inner_reach: Vec<Vec<u32>> = inner.iter().map(|links| closure(k, links)).collect();
        // Within an activity, the order of its tasks; across activities,
        // the order of the activities.
        let precedes = |earlier: usize, later: usize| {
            let (a, b) = (later / k, earlier / k);
            if a == b {
                bit(inner_reach[a][later % k], earlier % k)
            } else {
                bit(outer_reach[a], b)
            }
        };
        let expected = feedback.iter().filter(|&&(s, t)| !precedes(t, s)).count();
        prop_assert!(codes.iter().all(|c| *c == Code::E0203), "{codes:?}");
        prop_assert_eq!(codes.len(), expected);
    }
}
