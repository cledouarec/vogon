use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::prelude::*;

fn vogon() -> Command {
    let mut cmd = Command::cargo_bin("vogon").unwrap();
    cmd.env("NO_COLOR", "1").env_remove("RUST_LOG");
    cmd
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../vogon-core/tests/fixtures")
        .join(name)
}

#[test]
fn version_flag_prints_the_crate_version() {
    vogon()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::diff(format!(
            "vogon {}\n",
            env!("CARGO_PKG_VERSION")
        )));
}

#[test]
fn unknown_argument_fails_with_usage_error() {
    vogon()
        .arg("--no-such-flag")
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("unexpected argument"));
}

#[test]
fn no_command_prints_the_usage() {
    vogon()
        .assert()
        .code(2)
        .stderr(predicate::str::contains("Usage: vogon"))
        .stderr(predicate::str::contains("check"));
}

#[test]
fn check_succeeds_on_a_valid_workspace() {
    vogon()
        .current_dir(fixture("valid"))
        .args(["check", "--deny-warnings"])
        .assert()
        .success()
        .stderr(predicate::str::diff(
            "checked `acme-processes`: 13 elements, 0 warnings\n",
        ));
}

#[test]
fn check_reports_errors_with_exit_code_1() {
    vogon()
        .current_dir(fixture("e0101-unresolved-reference"))
        .arg("check")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("vogon::E0101"))
        .stderr(predicate::str::contains("╭─[review.yaml:16:16]"))
        .stderr(predicate::str::ends_with(
            "check failed: 3 errors, 0 warnings\n",
        ));
}

#[test]
fn check_without_manifest_reports_e0001() {
    let dir = tempfile::tempdir().unwrap();
    vogon()
        .current_dir(dir.path())
        .arg("check")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("vogon::E0001"))
        .stderr(predicate::str::contains("run `vogon init`"));
}

#[test]
fn check_reads_the_manifest_given_with_config() {
    for flag in ["-c", "--config"] {
        vogon()
            .args(["check", flag])
            .arg(fixture("valid").join("vogon.yaml"))
            .assert()
            .success()
            .stderr(predicate::str::diff(
                "checked `acme-processes`: 13 elements, 0 warnings\n",
            ));
    }
}

#[test]
fn check_with_a_missing_config_reports_e0001() {
    let dir = tempfile::tempdir().unwrap();
    vogon()
        .args(["check", "--config"])
        .arg(dir.path().join("acme.yaml"))
        .assert()
        .code(1)
        .stderr(predicate::str::contains("vogon::E0001"))
        .stderr(predicate::str::contains("manifest `acme.yaml` not found"));
}

#[test]
fn check_logs_nothing_by_default() {
    vogon()
        .args(["check", "-c"])
        .arg(fixture("valid").join("vogon.yaml"))
        .assert()
        .success()
        .stderr(predicate::str::contains("INFO").not())
        .stderr(predicate::str::contains("DEBUG").not());
}

#[test]
fn verbose_flags_raise_the_log_level() {
    let manifest = fixture("valid").join("vogon.yaml");
    vogon()
        .args(["-v", "check", "-c"])
        .arg(&manifest)
        .assert()
        .success()
        .stderr(predicate::str::contains("INFO loading the workspace of"))
        .stderr(predicate::str::contains(
            "13 element files matched by the sources",
        ))
        .stderr(predicate::str::contains("DEBUG").not());
    vogon()
        .args(["check", "-vv", "-c"])
        .arg(&manifest)
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "DEBUG loading `roles/architect.yaml`",
        ));
}

#[test]
fn rust_log_takes_precedence_over_the_flags() {
    vogon()
        .env("RUST_LOG", "debug")
        .args(["-q", "check", "-c"])
        .arg(fixture("valid").join("vogon.yaml"))
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "DEBUG loading `roles/architect.yaml`",
        ));
}

#[test]
fn quiet_and_verbose_conflict() {
    vogon()
        .args(["-q", "-v", "check"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn init_creates_a_workspace_that_checks() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("processes");
    vogon()
        .arg("init")
        .arg(&workspace)
        .assert()
        .success()
        .stderr(predicate::str::contains("vogon.yaml"));
    vogon()
        .current_dir(&workspace)
        .arg("check")
        .assert()
        .success()
        .stderr(predicate::str::diff(
            "checked `processes`: 0 elements, 0 warnings\n",
        ));
}

#[test]
fn init_defaults_to_the_current_directory() {
    let dir = tempfile::tempdir().unwrap();
    vogon()
        .current_dir(dir.path())
        .arg("init")
        .assert()
        .success();
    assert!(dir.path().join("vogon.yaml").is_file());
}

#[test]
fn init_refuses_to_overwrite_a_manifest() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("vogon.yaml"), "keep me").unwrap();
    vogon()
        .arg("init")
        .arg(dir.path())
        .assert()
        .code(2)
        .stderr(predicate::str::contains("already exists"));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("vogon.yaml")).unwrap(),
        "keep me"
    );
}

#[test]
fn schema_prints_the_element_schema_as_json() {
    let output = vogon()
        .arg("schema")
        .assert()
        .success()
        .get_output()
        .clone();
    let schema: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(schema["title"], "Vogon element");
    assert_eq!(schema["oneOf"].as_array().map(Vec::len), Some(6));
}

/// Every file below `dir`, by relative path, with its content.
fn tree(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut files = std::collections::BTreeMap::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(current) = stack.pop() {
        for entry in std::fs::read_dir(&current).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let content = std::fs::read(&path).unwrap();
                files.insert(path.strip_prefix(dir).unwrap().to_owned(), content);
            }
        }
    }
    files
}

#[test]
fn build_generates_the_documentation() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("site");
    vogon()
        .current_dir(fixture("valid"))
        .arg("build")
        .arg("--output")
        .arg(&output)
        .assert()
        .success()
        .stderr(predicate::str::diff(format!(
            "built `acme-processes`: 14 pages in `{}`, 0 warnings\n",
            output.display()
        )));
    let index = std::fs::read_to_string(output.join("index.md")).unwrap();
    assert!(index.starts_with("# acme-processes\n"));
    assert!(output.join("tasks").join("review-design.md").is_file());
}

#[test]
fn two_builds_produce_byte_identical_trees() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("first");
    let second = dir.path().join("second");
    for output in [&first, &second] {
        vogon()
            .args(["build", "-c"])
            .arg(fixture("valid").join("vogon.yaml"))
            .arg("-o")
            .arg(output)
            .assert()
            .success();
    }
    let first = tree(&first);
    assert_eq!(first.len(), 14);
    assert_eq!(first, tree(&second));
}

/// A workspace with one role, whose manifest ends with `extra`.
fn workspace_with_manifest(extra: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("vogon.yaml"),
        format!(
            "vogon: 1\nname: tmp\nresponsibility_model: raci\nsources: [\"*.yaml\"]\nlints:\n  W0101: allow\n{extra}"
        ),
    )
    .unwrap();
    std::fs::write(
        dir.path().join("role.yaml"),
        "kind: role\nid: architect\nname: Architect\nstatus: draft\ndescription: A.\n",
    )
    .unwrap();
    dir
}

#[test]
fn build_accepts_the_markdown_format_on_the_command_line() {
    let dir = workspace_with_manifest("");
    for flag in ["-f", "--format"] {
        vogon()
            .current_dir(dir.path())
            .args(["build", flag, "markdown"])
            .assert()
            .success();
        assert!(
            dir.path()
                .join("docs")
                .join("roles")
                .join("architect.md")
                .is_file()
        );
    }
}

#[test]
fn build_rejects_an_unknown_format_on_the_command_line() {
    let dir = workspace_with_manifest("");
    vogon()
        .current_dir(dir.path())
        .args(["build", "--format", "html"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("invalid value 'html'"))
        .stderr(predicate::str::contains("[possible values: markdown]"));
    assert!(!dir.path().join("docs").exists());
}

#[test]
fn build_reads_the_format_of_the_manifest() {
    let dir = workspace_with_manifest("build:\n  format: markdown\n");
    vogon()
        .current_dir(dir.path())
        .arg("-v")
        .arg("build")
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "generating the markdown documentation",
        ));
    assert!(dir.path().join("docs").join("index.md").is_file());
}

#[test]
fn build_reports_an_unknown_format_in_the_manifest() {
    let dir = workspace_with_manifest("build:\n  format: html\n");
    vogon()
        .current_dir(dir.path())
        .arg("build")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("vogon::E0001"))
        .stderr(predicate::str::contains("html"));
    assert!(!dir.path().join("docs").exists());
}

#[test]
fn build_writes_into_docs_by_default() {
    let dir = tempfile::tempdir().unwrap();
    vogon().arg("init").arg(dir.path()).assert().success();
    vogon()
        .current_dir(dir.path())
        .arg("build")
        .assert()
        .success();
    assert!(dir.path().join("docs").join("index.md").is_file());
}

#[test]
fn build_refuses_a_workspace_with_errors() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("docs");
    vogon()
        .current_dir(fixture("e0101-unresolved-reference"))
        .arg("build")
        .arg("--output")
        .arg(&output)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("vogon::E0101"))
        .stderr(predicate::str::contains(
            "build failed: 3 errors, 0 warnings; nothing generated\n",
        ));
    assert!(!output.exists());
}

#[test]
fn build_keeps_files_it_does_not_generate() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("README.md"), "keep me").unwrap();
    vogon()
        .current_dir(fixture("valid"))
        .arg("build")
        .arg("--output")
        .arg(dir.path())
        .assert()
        .success();
    assert_eq!(
        std::fs::read_to_string(dir.path().join("README.md")).unwrap(),
        "keep me"
    );
}

#[test]
fn build_reports_an_output_it_cannot_write() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("file");
    std::fs::write(&output, "not a directory").unwrap();
    vogon()
        .current_dir(fixture("valid"))
        .arg("build")
        .arg("--output")
        .arg(&output)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("error: cannot write"));
}
