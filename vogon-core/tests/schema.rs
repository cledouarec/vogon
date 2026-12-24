//! The JSON Schema of element files agrees with the loader: element files of
//! the fixture workspaces that load are valid against it, and element files
//! with a wrong shape (E0004) are not.

use std::path::{Path, PathBuf};

use vogon_core::element_schema;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

/// Element files of a fixture workspace, as JSON, with their path.
fn element_files(dir: &Path) -> Vec<(PathBuf, serde_json::Value)> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "yaml")
                && path.file_name().is_some_and(|n| n != "vogon.yaml")
            {
                let text = std::fs::read_to_string(&path).unwrap();
                let value = serde_saphyr::from_str(&text).unwrap_or(serde_json::Value::Null);
                files.push((path, value));
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(!files.is_empty(), "no element file in {}", dir.display());
    files
}

fn validator() -> jsonschema::Validator {
    jsonschema::validator_for(&element_schema()).expect("the schema is a valid JSON Schema")
}

#[test]
fn element_files_that_load_are_valid() {
    let validator = validator();
    let files = ["valid", "dependency"]
        .into_iter()
        .flat_map(|name| element_files(&fixture(name)));
    for (path, value) in files {
        let errors: Vec<String> = validator
            .iter_errors(&value)
            .map(|e| e.to_string())
            .collect();
        assert!(errors.is_empty(), "{}: {errors:#?}", path.display());
    }
}

#[test]
fn element_files_with_a_wrong_shape_are_invalid() {
    let validator = validator();
    for (path, value) in element_files(&fixture("e0004-shape")) {
        assert!(
            !validator.is_valid(&value),
            "{} is accepted",
            path.display()
        );
    }
}
