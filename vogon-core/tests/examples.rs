//! The example workspaces of the repository stay valid: no diagnostic, even
//! with every warning denied, and their documentation builds.

use std::path::Path;

use vogon_core::model::Format;
use vogon_core::{CheckOptions, check, generate};

fn check_example(name: &str) -> vogon_core::model::Workspace {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples")
        .join(name)
        .join("vogon.yaml");
    let options = CheckOptions {
        deny_warnings: true,
    };
    let loaded = check(&manifest, options).expect("example is readable");
    let codes: Vec<_> = loaded.diagnostics.iter().map(|d| d.code()).collect();
    assert!(codes.is_empty(), "{name}: {codes:?}");
    loaded.workspace.expect("no error")
}

#[test]
fn corporate_example_is_valid() {
    let workspace = check_example("corporate");
    let docs = generate(&workspace, Format::Markdown).unwrap();
    assert!(docs.page("processes/software-development.md").is_some());
}

#[test]
fn project_example_tailors_the_corporate_process() {
    let workspace = check_example("project-x");
    let process =
        &workspace.processes[&vogon_core::model::Id::new("project-x-development").unwrap()];
    let tasks: Vec<String> = process.tasks().map(|(id, _)| id.to_string()).collect();
    assert_eq!(
        tasks,
        [
            "corp:write-requirements",
            "corp:review-requirements",
            "corp:write-design",
            "write-threat-model",
            "corp:review-design",
            "tdd-cycle",
            "corp:test",
            "corp:approve-release",
        ]
    );
    let docs = generate(&workspace, Format::Markdown).unwrap();
    assert!(docs.page("processes/project-x-development.md").is_some());
}
