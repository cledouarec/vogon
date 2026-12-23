use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn version_flag_prints_the_crate_version() {
    Command::cargo_bin("vogon")
        .unwrap()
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
    Command::cargo_bin("vogon")
        .unwrap()
        .arg("--no-such-flag")
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("unexpected argument"));
}
