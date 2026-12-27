//! The resolved tree of the processes of fixture workspaces: tailoring
//! applied, fields set by `override` in place.

use std::path::Path;

use vogon_core::model::{ActivityLevel, Description, Id, Status, Workspace};
use vogon_core::resolved::{Node, Process};
use vogon_core::{CheckOptions, check};

fn workspace(name: &str) -> Workspace {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
        .join("vogon.yaml");
    let loaded = check(&manifest, CheckOptions::default()).expect("fixture is readable");
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    loaded.workspace.expect("no error")
}

fn process<'w>(workspace: &'w Workspace, id: &str) -> &'w Process {
    &workspace.processes[&Id::new(id).unwrap()]
}

/// Each node of the tree as `<indent><id>`, in display order.
fn outline(process: &Process) -> Vec<String> {
    process
        .walk()
        .into_iter()
        .map(|(id, _, depth)| format!("{}{id}", "  ".repeat(depth)))
        .collect()
}

fn node<'p>(process: &'p Process, id: &str) -> &'p Node {
    process
        .nodes
        .iter()
        .find(|(key, _)| key.to_string() == id)
        .map(|(_, node)| node)
        .unwrap_or_else(|| panic!("`{id}` is in the tree"))
}

fn names<T: ToString>(ids: &[T]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

#[test]
fn every_process_of_the_workspace_is_resolved() {
    let workspace = workspace("valid");
    let ids: Vec<&str> = workspace.processes.keys().map(Id::as_str).collect();
    assert_eq!(ids, ["project-x-development", "software-development"]);
}

#[test]
fn process_with_contains_keeps_its_tree() {
    let workspace = workspace("valid");
    let process = process(&workspace, "software-development");
    assert_eq!(
        outline(process),
        ["design-phase", "  write-design", "  review-design"]
    );
    assert!(process.nodes.keys().all(|id| id.is_local()));
}

#[test]
fn tailored_process_applies_its_operations_in_order() {
    let workspace = workspace("valid");
    let process = process(&workspace, "project-x-development");
    assert_eq!(
        outline(process),
        [
            "corp:design-phase",
            "  corp:write-design",
            "  write-threat-model",
            "  corp:review-design",
            "corp:verification-phase",
            "  tdd-cycle",
        ]
    );
    let Node::Task(review) = node(process, "corp:review-design") else {
        panic!("a task");
    };
    assert_eq!(
        names(&review.after),
        ["corp:write-design", "write-threat-model"]
    );
    assert!(review.common.overridden);
    assert!(!node(process, "corp:write-design").common().overridden);
}

#[test]
fn tasks_are_listed_in_display_order() {
    let workspace = workspace("valid");
    let process = process(&workspace, "project-x-development");
    let tasks: Vec<String> = process.tasks().map(|(id, _)| id.to_string()).collect();
    assert_eq!(
        tasks,
        [
            "corp:write-design",
            "write-threat-model",
            "corp:review-design",
            "tdd-cycle"
        ]
    );
}

#[test]
fn override_sets_every_field_of_an_activity() {
    let workspace = workspace("resolved-overrides");
    let process = process(&workspace, "tailored");
    let Node::Activity(phase) = node(process, "corp:design-phase") else {
        panic!("an activity");
    };
    assert_eq!(phase.common.name, "Conception");
    assert_eq!(phase.common.status, Status::Review);
    assert_eq!(
        phase.common.description,
        Description::Inline("Overridden description.".into())
    );
    assert_eq!(phase.common.tags, ["overridden"]);
    assert_eq!(phase.level, ActivityLevel::Activity);
    assert_eq!(
        names(&phase.children),
        [
            "corp:write-design",
            "corp:review-design",
            "corp:security-audit"
        ]
    );
}

#[test]
fn override_sets_every_field_of_a_task() {
    let workspace = workspace("resolved-overrides");
    let process = process(&workspace, "tailored");
    let Node::Task(review) = node(process, "corp:review-design") else {
        panic!("a task");
    };
    assert_eq!(review.common.name, "Review the design");
    assert!(review.inputs.is_empty());
    assert_eq!(names(&review.outputs), ["corp:design-document"]);
    assert_eq!(review.entry_criteria, ["The design is written."]);
    assert_eq!(review.exit_criteria, ["The design is reviewed."]);
    assert_eq!(names(&review.after), ["corp:write-design"]);
    assert_eq!(review.feedback.len(), 1);
    assert_eq!(review.feedback[0].to.to_string(), "corp:write-design");
    assert_eq!(review.feedback[0].condition, "The design is unclear.");
    assert!(review.rework.is_empty());
    let roles = &review.responsibilities;
    assert_eq!(names(&roles.responsible), ["corp:developer"]);
    assert_eq!(roles.accountable.to_string(), "corp:architect");
    assert!(roles.support.is_empty());
    assert!(roles.consulted.is_empty());
    assert_eq!(names(&roles.informed), ["corp:quality-manager"]);
    assert!(review.guidance.is_empty());
}

#[test]
fn inherited_fields_are_kept_as_written() {
    let workspace = workspace("resolved-overrides");
    let process = process(&workspace, "tailored");
    let Node::Task(write) = node(process, "corp:write-design") else {
        panic!("a task");
    };
    assert_eq!(write.common.name, "Write the design");
    assert_eq!(write.common.status, Status::Approved);
    assert_eq!(names(&write.outputs), ["corp:design-document"]);
    assert_eq!(
        names(&write.responsibilities.responsible),
        ["corp:architect"]
    );
    assert_eq!(
        write.responsibilities.accountable.to_string(),
        "corp:quality-manager"
    );
}

#[test]
fn chained_tailoring_keeps_the_aliases_of_inherited_elements() {
    let workspace = workspace("tailoring-chain");
    let process = process(&workspace, "project-x");
    assert_eq!(
        outline(process),
        [
            "corp:design-phase",
            "  corp:write-design",
            "  write-threat-model",
            "  corp:review-design",
            "corp:verification-phase",
            "  corp:unit-testing",
        ]
    );
}
