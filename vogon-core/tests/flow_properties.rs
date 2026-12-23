//! Property tests of the flow rules on generated workspaces.

use std::collections::BTreeSet;
use std::path::Path;

use proptest::prelude::*;
use vogon_core::{CheckOptions, Code, check};

/// `task i is after task j` for every `(i, j)`.
type Links = BTreeSet<(usize, usize)>;

fn list(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(", "))
}

fn task_id(i: usize) -> String {
    format!("task-{i}")
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).unwrap();
}

/// A workspace whose process contains `n` tasks linked by `after`.
fn flat_workspace(n: usize, after: &Links) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    write(
        path,
        "vogon.yaml",
        "vogon: 1\nname: generated\nresponsibility_model: rasic\nsources: [\"*.yaml\"]\n",
    );
    for (id, name) in [
        ("architect", "Architect"),
        ("quality-manager", "Quality Manager"),
    ] {
        write(
            path,
            &format!("{id}.yaml"),
            &format!("kind: role\nid: {id}\nname: {name}\nstatus: draft\ndescription: {name}.\n"),
        );
    }
    write(
        path,
        "process.yaml",
        &format!(
            "kind: process\nid: process\nname: Process\nstatus: draft\nowner: quality-manager\ndescription: Generated.\ncontains: {}\n",
            list((0..n).map(task_id))
        ),
    );
    for i in 0..n {
        let after = after
            .iter()
            .filter(|(s, _)| *s == i)
            .map(|(_, t)| task_id(*t));
        write(
            path,
            &format!("{}.yaml", task_id(i)),
            &format!(
                "kind: task\nid: {}\nname: Task\nstatus: draft\ndescription: Generated.\ninputs: []\noutputs: []\nentry_criteria: []\nexit_criteria: []\nafter: {}\nfeedback: []\nrework: []\nresponsibilities:\n  responsible: [architect]\n  accountable: quality-manager\nguidance: []\n",
                task_id(i),
                list(after)
            ),
        );
    }
    dir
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

/// Number of strongly connected components holding a cycle.
fn cyclic_components(n: usize, links: &Links) -> usize {
    let reach = closure(n, links);
    let components: BTreeSet<u32> = (0..n)
        .filter(|&i| reach[i] & (1 << i) != 0)
        .map(|i| {
            (0..n)
                .filter(|&j| reach[i] & (1 << j) != 0 && reach[j] & (1 << i) != 0)
                .fold(0, |mask, j| mask | (1 << j))
        })
        .collect();
    components.len()
}

fn graph(max: usize) -> impl Strategy<Value = (usize, Links)> {
    (1..=max).prop_flat_map(|n| {
        (
            Just(n),
            prop::collection::btree_set((0..n, 0..n), 0..=2 * n),
        )
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn one_e0201_per_cyclic_component((n, after) in graph(8)) {
        let dir = flat_workspace(n, &after);
        let codes = codes(dir.path());
        prop_assert!(codes.iter().all(|c| *c == Code::E0201), "{codes:?}");
        prop_assert_eq!(codes.len(), cyclic_components(n, &after));
    }
}
