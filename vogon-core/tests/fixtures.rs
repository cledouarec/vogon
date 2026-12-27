//! Snapshot tests on fixture workspaces: at least one fixture per diagnostic
//! code. Each test checks the exact set of codes reported, then the rendered
//! diagnostics.

use std::path::{Path, PathBuf};

use miette::{GraphicalReportHandler, GraphicalTheme};
use vogon_core::model::{Description, Element, Id, Structure, TailoringOperation, Target};
use vogon_core::{CheckOptions, Code, Level, Loaded, check, diagnostic};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn load(name: &str) -> Loaded {
    check(&fixture(name).join("vogon.yaml"), CheckOptions::default()).expect("fixture is readable")
}

fn render(loaded: &Loaded) -> String {
    let handler = GraphicalReportHandler::new_themed(GraphicalTheme::unicode_nocolor())
        .with_width(80)
        .with_links(false);
    diagnostic::render(&loaded.diagnostics, &loaded.sources, &handler)
}

/// Loads a fixture whose diagnostics include an error, checks the exact codes
/// reported and returns the rendered diagnostics.
fn errors(dir: &str, codes: &[Code]) -> String {
    let loaded = load(dir);
    let found: Vec<Code> = loaded.diagnostics.iter().map(|d| d.code()).collect();
    assert_eq!(found, codes);
    assert!(loaded.workspace.is_none());
    render(&loaded)
}

/// Like [`errors`] for warnings only: the workspace is still usable.
fn warnings(dir: &str, codes: &[Code]) -> String {
    let loaded = load(dir);
    let found: Vec<Code> = loaded.diagnostics.iter().map(|d| d.code()).collect();
    assert_eq!(found, codes);
    assert!(
        loaded
            .diagnostics
            .iter()
            .all(|d| d.level() == Level::Warning)
    );
    assert!(loaded.workspace.is_some());
    render(&loaded)
}

#[test]
fn e0001_missing_manifest() {
    let rendered = errors("e0001-missing-manifest", &[Code::E0001]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0001

      × manifest `vogon.yaml` not found
      help: run `vogon init` to create a workspace
    "#);
}
#[test]
fn e0001_invalid_manifest() {
    let rendered = errors("e0001-invalid-manifest", &[Code::E0001]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0001

      × unknown field `source`, expected one of `vogon`, `name`,
      │ `responsibility_model`, `sources`, `dependencies`, `lints`, `build`
       ╭─[vogon.yaml:4:1]
     3 │ responsibility_model: rasic
     4 │ source: ["**/*.yaml"]
       · ──────
       ╰────
    "#);
}
#[test]
fn e0001_manifest_content() {
    let rendered = errors(
        "e0001-manifest-content",
        &[Code::E0001, Code::E0001, Code::E0001, Code::E0001],
    );
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0001

      × invalid glob pattern `roles/[a-z.yaml`
       ╭─[vogon.yaml:5:5]
     4 │ sources:
     5 │   - "roles/[a-z.yaml"
       ·     ────────┬────────
       ·             ╰── invalid range pattern
     6 │ dependencies:
       ╰────
    vogon::E0001

      × invalid dependency alias `Corp`
       ╭─[vogon.yaml:7:3]
     6 │ dependencies:
     7 │   Corp:
       ·   ──┬─
       ·     ╰── ids use lowercase letters, digits and `-`
     8 │     path: ../corp
       ╰────
    vogon::E0001

      × `E0101` is an error and cannot be configured
        ╭─[vogon.yaml:10:3]
      9 │ lints:
     10 │   E0101: allow
        ·   ──┬──
        ·     ╰── not a warning
     11 │   W9999: deny
        ╰────
      help: only warnings (`W` codes) can be configured
    vogon::E0001

      × unknown diagnostic code `W9999`
        ╭─[vogon.yaml:11:3]
     10 │   E0101: allow
     11 │   W9999: deny
        ·   ──┬──
        ·     ╰── unknown code
        ╰────
    "#);
}
#[test]
fn e0002_version() {
    let rendered = errors("e0002-version", &[Code::E0002]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0002

      × unsupported format version `2`
       ╭─[vogon.yaml:1:8]
     1 │ vogon: 2
       ·        ┬
       ·        ╰── this version of Vogon reads format 1
     2 │ name: fixture
       ╰────
      help: upgrade Vogon, or fix the version
    "#);
}
#[test]
fn e0003_yaml_syntax() {
    let rendered = errors(
        "e0003-yaml-syntax",
        &[Code::E0003, Code::E0003, Code::E0003, Code::E0003],
    );
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0003

      × mapping values are not allowed in this context
       ╭─[bad-indent.yaml:3:7]
     2 │ id: architect
     3 │   name: : Architect
       ·       ─
       ╰────
    vogon::E0003

      × duplicate mapping key `name` is not allowed here
       ╭─[duplicate-key.yaml:4:1]
     3 │ name: Analyst
     4 │ name: Business analyst
       · ────
     5 │ status: draft
       ╰────
    vogon::E0003

      × merge key not allowed here
       ╭─[merge-key.yaml:6:1]
     5 │ name: Reviewer
     6 │ <<: *base
       · ──
     7 │ description: Merge keys are rejected.
       ╰────
    vogon::E0003

      × only single YAML document expected but multiple found
       ╭─[two-documents.yaml:7:1]
     6 │ ---
     7 │ kind: role
       · ▲
     8 │ id: other
       ╰────
    "#);
}
#[test]
fn e0004_shape() {
    let rendered = errors(
        "e0004-shape",
        &[
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
            Code::E0004,
        ],
    );
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0004

      × `empty.yaml` is empty
      help: an element file holds exactly one element
    vogon::E0004

      × missing field `name`
       ╭─[missing-field.yaml:1:1]
     1 │ kind: role
       · ▲
     2 │ id: developer
       ╰────
    vogon::E0004

      × a process cannot both contain its tree and extend another process
       ╭─[process-both.yaml:8:10]
     7 │ contains: []
     8 │ extends: base
       ·          ────
     9 │ tailoring: []
       ╰────
      help: remove `extends` and `tailoring`, or `contains`
    vogon::E0004

      × a process needs either `contains` or `extends`
       ╭─[process-neither.yaml:2:5]
     1 │ kind: process
     2 │ id: neither
       ·     ───────
     3 │ name: Neither
       ╰────
      help: list the children of the process in `contains`, or tailor another
            process with `extends` and `tailoring`
    vogon::E0004

      × `extends` requires `tailoring`
       ╭─[process-no-tailoring.yaml:7:10]
     6 │ description: Extends without tailoring.
     7 │ extends: base
       ·          ────
       ╰────
      help: write `tailoring: []` to inherit the base process unchanged
    vogon::E0004

      × a tailoring operation cannot also be a `replace` operation
        ╭─[tailoring-operations.yaml:10:14]
      9 │   - remove: a
     10 │     replace: b
        ·              ─
     11 │   - add: c
        ╰────
      help: write one operation per list item
    vogon::E0004

      × missing `position` in an `add` operation
        ╭─[tailoring-operations.yaml:11:10]
     10 │     replace: b
     11 │   - add: c
        ·          ─
     12 │     to: d
        ╰────
      help: add `position` to this operation
    vogon::E0004

      × `set` is not allowed in a `replace` operation
        ╭─[tailoring-operations.yaml:15:10]
     14 │     with: f
     15 │     set: { name: x }
        ·          ─
     16 │   - to: g
        ╰────
      help: remove `set`
    vogon::E0004

      × a tailoring operation needs one of `add`, `remove`, `replace` or
      │ `override`
        ╭─[tailoring-operations.yaml:16:5]
     15 │     set: { name: x }
     16 │   - to: g
        ·     ▲
        ╰────
      help: write one operation per list item
    vogon::E0004

      × `contains` cannot be overridden
        ╭─[tailoring-override-contains.yaml:11:17]
     10 │     set:
     11 │       contains: [q]
        ·                 ─
        ╰────
      help: change the children of an inherited activity with `add`, `remove` and
            `replace`
    vogon::E0004

      × unknown field `identifier`, expected one of `name`, `status`,
      │ `description`, `tags`, `inputs`, `outputs`, `entry_criteria`,
      │ `exit_criteria`, `after`, `feedback`, `rework`, `responsibilities`,
      │ `guidance`, `level`, `contains`
        ╭─[tailoring-override.yaml:10:12]
      9 │   - override: n
     10 │     set: { identifier: o }
        ·            ──────────
        ╰────
    vogon::E0004

      × invalid value: string "middle", expected `first`, `last`, `{ before:
      │ <id> }` or `{ following: <id> }`
        ╭─[tailoring-position.yaml:11:5]
     10 │     to: i
     11 │     position: middle
        ·     ────────
        ╰────
    vogon::E0004

      × a position needs exactly one of `before` and `following`
        ╭─[tailoring-relative-position.yaml:11:15]
     10 │     to: k
     11 │     position: { before: l, following: m }
        ·               ─
        ╰────
    vogon::E0004

      × unknown field `descriptoin`, expected one of `kind`, `id`, `name`,
      │ `status`, `description`, `tags`
       ╭─[unknown-field.yaml:5:1]
     4 │ status: approved
     5 │ descriptoin: Owns the design.
       · ───────────
       ╰────
    vogon::E0004

      × unknown element kind `milestone`
       ╭─[unknown-kind.yaml:1:7]
     1 │ kind: milestone
       ·       ────┬────
       ·           ╰── unknown kind
     2 │ id: release
       ╰────
      help: expected one of `role`, `work_product`, `guidance`, `task`,
            `activity`, `process`
    vogon::E0004

      × unknown variant `done`, expected one of `draft`, `review`, `approved`,
      │ `deprecated`
       ╭─[unknown-status.yaml:4:9]
     3 │ name: Tester
     4 │ status: done
       ·         ────
     5 │ description: Tests.
       ╰────
    vogon::E0004

      × expected string scalar
       ╭─[wrong-type.yaml:5:8]
     4 │ status: approved
     5 │ owner: [architect, developer]
       ·        ─
     6 │ description: The design.
       ╰────
    "#);
}
#[test]
fn e0005_description_file() {
    let rendered = errors("e0005-description-file", &[Code::E0005]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0005

      × description file `./architect.md` not found
       ╭─[architect.yaml:5:22]
     4 │ status: approved
     5 │ description: { file: ./architect.md }
       ·                      ───────┬──────
       ·                             ╰── path relative to the element file
       ╰────
    "#);
}
#[test]
fn e0006_invalid_id() {
    let rendered = errors(
        "e0006-invalid-id",
        &[
            Code::E0006,
            Code::E0006,
            Code::E0006,
            Code::E0006,
            Code::E0006,
            Code::E0006,
            Code::E0006,
        ],
    );
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0006

      × invalid reference `corp:write-design`
       ╭─[activity.yaml:7:12]
     6 │ description: Contains an element of a dependency.
     7 │ contains: [corp:write-design]
       ·            ────────┬────────
       ·                    ╰── an element of this workspace, without alias
     8 │ after: []
       ╰────
      help: the tree of a process is built from elements of its own workspace;
            reuse the tree of a dependency with `extends`
    vogon::E0006

      × invalid id `Design_Document`
       ╭─[design.yaml:2:5]
     1 │ kind: work_product
     2 │ id: Design_Document
       ·     ───────┬───────
       ·            ╰── ids use lowercase letters, digits and `-`
     3 │ name: Design Document
       ╰────
      help: rename the element, for example `design-review`
    vogon::E0006

      × invalid reference `Lead Architect`
       ╭─[design.yaml:5:8]
     4 │ status: approved
     5 │ owner: Lead Architect
       ·        ───────┬──────
       ·               ╰── ids use lowercase letters, digits and `-`
     6 │ description: The design.
       ╰────
      help: write `id`, or `alias:id` for an element of a dependency
    vogon::E0006

      × invalid reference `corp:`
       ╭─[design.yaml:7:12]
     6 │ description: The design.
     7 │ guidance: ["corp:", "a:b:c"]
       ·            ───┬───
       ·               ╰── ids use lowercase letters, digits and `-`
       ╰────
      help: write `id`, or `alias:id` for an element of a dependency
    vogon::E0006

      × invalid reference `a:b:c`
       ╭─[design.yaml:7:21]
     6 │ description: The design.
     7 │ guidance: ["corp:", "a:b:c"]
       ·                     ───┬───
       ·                        ╰── ids use lowercase letters, digits and `-`
       ╰────
      help: write `id`, or `alias:id` for an element of a dependency
    vogon::E0006

      × invalid reference `corp:write-design`
        ╭─[process.yaml:9:10]
      8 │ tailoring:
      9 │   - add: corp:write-design
        ·          ────────┬────────
        ·                  ╰── an element of this workspace, without alias
     10 │     to: corp:design-phase
        ╰────
      help: the tree of a process is built from elements of its own workspace;
            reuse the tree of a dependency with `extends`
    vogon::E0006

      × invalid reference `corp:audit`
        ╭─[process.yaml:13:11]
     12 │   - replace: corp:review-design
     13 │     with: corp:audit
        ·           ─────┬────
        ·                ╰── an element of this workspace, without alias
        ╰────
      help: the tree of a process is built from elements of its own workspace;
            reuse the tree of a dependency with `extends`
    "#);
}
#[test]
fn e0101_unresolved_reference() {
    let rendered = errors(
        "e0101-unresolved-reference",
        &[Code::E0101, Code::E0101, Code::E0101],
    );
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0101

      × unresolved reference `write-plan`
        ╭─[review.yaml:12:52]
     11 │ after: []
     12 │ feedback: [{ condition: "Données incomplètes", to: write-plan }]
        ·                                                    ─────┬────
        ·                                                         ╰── no element `write-plan` in this workspace
     13 │ rework: []
        ╰────
      help: declare a task with this id, or fix the reference
    vogon::E0101

      × unresolved reference `reviewer`
        ╭─[review.yaml:15:28]
     14 │ responsibilities:
     15 │   responsible: [architect, reviewer]
        ·                            ────┬───
        ·                                ╰── no element `reviewer` in this workspace
     16 │   accountable: quality-manager
        ╰────
      help: declare a role with this id, or fix the reference
    vogon::E0101

      × unresolved reference `quality-manager`
        ╭─[review.yaml:16:16]
     15 │   responsible: [architect, reviewer]
     16 │   accountable: quality-manager
        ·                ───────┬───────
        ·                       ╰── no element `quality-manager` in this workspace
     17 │ guidance: []
        ╰────
      help: declare a role with this id, or fix the reference
    "#);
}
#[test]
fn e0102_duplicate_id() {
    let rendered = errors("e0102-duplicate-id", &[Code::E0102]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0102

      × duplicate id `architect`
       ╭─[lead.yaml:2:5]
     1 │ kind: role
     2 │ id: architect
       ·     ────┬────
       ·         ╰── already used by another element
     3 │ name: Lead Architect
       ╰────
      help: `architect` is first defined at architect.yaml:2:5; ids are unique in
            a workspace
    "#);
}
#[test]
fn e0103_wrong_kind() {
    let rendered = errors("e0103-wrong-kind", &[Code::E0103, Code::E0103]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0103

      × `design` is a work product, expected a role
       ╭─[design.yaml:5:8]
     4 │ status: approved
     5 │ owner: design
       ·        ───┬──
       ·           ╰── expected a role
     6 │ description: The design.
       ╰────
      help: `design` is defined at design.yaml:2:5
    vogon::E0103

      × `architect` is a role, expected a guidance
       ╭─[design.yaml:7:12]
     6 │ description: The design.
     7 │ guidance: [architect]
       ·            ────┬────
       ·                ╰── expected a guidance
       ╰────
      help: `architect` is defined at architect.yaml:2:5
    "#);
}
#[test]
fn e0104_several_parents() {
    let rendered = errors("e0104-several-parents", &[Code::E0104, Code::E0104]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0104

      × `write` is listed twice in `phase`
       ╭─[phase.yaml:7:19]
     6 │ description: A phase.
     7 │ contains: [write, write]
       ·                   ──┬──
       ·                     ╰── listed again
     8 │ after: []
       ╰────
      help: a task or an activity belongs to exactly one parent; remove one of the
            entries
    vogon::E0104

      × `write` is contained by both `phase` and `process`
       ╭─[process.yaml:7:19]
     6 │ description: A process.
     7 │ contains: [phase, write]
       ·                   ──┬──
       ·                     ╰── second parent
       ╰────
      help: a task or an activity belongs to exactly one parent; remove one of the
            entries
    "#);
}
#[test]
fn e0105_unknown_alias() {
    let rendered = errors("e0105-unknown-alias", &[Code::E0105, Code::E0105]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0105

      × unknown dependency alias `corp`
       ╭─[process.yaml:7:10]
     6 │ description: Extends a process of an undeclared dependency.
     7 │ extends: corp:software-development
       ·          ────────────┬────────────
       ·                      ╰── not declared in the manifest
     8 │ tailoring:
       ╰────
      help: declare `corp` under `dependencies` in `vogon.yaml`, or fix the
            reference
    vogon::E0105

      × unknown dependency alias `corp`
       ╭─[process.yaml:9:13]
     8 │ tailoring:
     9 │   - remove: corp:security-audit
       ·             ─────────┬─────────
       ·                      ╰── not declared in the manifest
       ╰────
      help: declare `corp` under `dependencies` in `vogon.yaml`, or fix the
            reference
    "#);
}
#[test]
fn e0001_missing_dependency() {
    let rendered = errors("e0001-missing-dependency", &[Code::E0001]);
    insta::assert_snapshot!(rendered, @"
    vogon::E0001

      × manifest `../nowhere/vogon.yaml` of dependency `corp` not found
       ╭─[vogon.yaml:7:11]
     6 │   corp:
     7 │     path: ../nowhere
       ·           ─────┬────
       ·                ╰── no `vogon.yaml` in this directory
       ╰────
      help: fix the path, relative to the directory of the manifest
    ");
}
#[test]
fn e0106_dependency_cycle() {
    let rendered = errors("e0106-dependency-cycle", &[Code::E0106]);
    insta::assert_snapshot!(rendered, @"
    vogon::E0106

      × cycle in dependencies: `project` depends on `corporate`, which depends on
      │ `project`
       ╭─[corp/vogon.yaml:7:11]
     6 │   project:
     7 │     path: ..
       ·           ─┬
       ·            ╰── leads back to `project`
       ╰────
      help: a workspace cannot depend on itself, even through other workspaces;
            remove one of the dependencies of the cycle
    ");
}
#[test]
fn references_to_a_dependency_are_resolved() {
    // The roles of `corp` are never referenced in `corp` itself: its
    // warnings are not reported.
    let rendered = errors("dependency-references", &[Code::E0101, Code::E0103]);
    insta::assert_snapshot!(rendered, @"
    vogon::E0101

      × unresolved reference `corp:missing`
       ╭─[task.yaml:6:10]
     5 │ description: References elements of the dependency.
     6 │ inputs: [corp:missing, corp:architect]
       ·          ──────┬─────
       ·                ╰── no element `missing` in dependency `corp`
     7 │ outputs: []
       ╰────
      help: declare a work product with this id, or fix the reference
    vogon::E0103

      × `corp:architect` is a role, expected a work product
       ╭─[task.yaml:6:24]
     5 │ description: References elements of the dependency.
     6 │ inputs: [corp:missing, corp:architect]
       ·                        ───────┬──────
       ·                               ╰── expected a work product
     7 │ outputs: []
       ╰────
      help: `corp:architect` is defined at corp/architect.yaml:2:5
    ");
}
#[test]
fn errors_of_a_dependency_are_reported() {
    let rendered = errors("dependency-errors", &[Code::E0101]);
    insta::assert_snapshot!(rendered, @"
    vogon::E0101

      × unresolved reference `architect`
       ╭─[corp/product.yaml:5:8]
     4 │ status: draft
     5 │ owner: architect
       ·        ────┬────
       ·            ╰── no element `architect` in this workspace
     6 │ description: Owned by an undeclared role.
       ╰────
      help: declare a role with this id, or fix the reference
    ");
}
#[test]
fn status_rules_apply_to_references_to_a_dependency() {
    // `corp:old-task` is deprecated, but removing it does not use it.
    let rendered = errors("dependency-status", &[Code::E0401]);
    insta::assert_snapshot!(rendered, @"
    vogon::E0401

      × approved `write-code` references `corp:writer`, which is a draft
        ╭─[task.yaml:15:16]
     14 │   responsible: [corp:architect]
     15 │   accountable: corp:writer
        ·                ─────┬─────
        ·                     ╰── `corp:writer` is not approved
     16 │ guidance: []
        ╰────
      help: approve `corp:writer` first, or move `write-code` back to `review`
    ");
}
#[test]
fn e0301_no_responsible() {
    let rendered = errors("e0301-no-responsible", &[Code::E0301]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0301

      × task `write-design` has no responsible role
       ╭─[write-design.yaml:2:5]
     1 │ kind: task
     2 │ id: write-design
       ·     ──────┬─────
       ·           ╰── no role in `responsibilities.responsible`
     3 │ name: Write the design
       ╰────
      help: list at least one role doing the work in `responsible`
    "#);
}
#[test]
fn e0302_several_letters() {
    let rendered = errors("e0302-several-letters", &[Code::E0302, Code::E0302]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0302

      × `architect` is both responsible and accountable on `write-design`
        ╭─[write-design.yaml:15:16]
     14 │   responsible: [architect]
     15 │   accountable: architect
        ·                ────┬────
        ·                    ╰── already responsible
     16 │   consulted: [developer, developer]
        ╰────
      help: a role holds at most one letter on a task; keep the one that applies
    vogon::E0302

      × `developer` is listed twice as consulted on `write-design`
        ╭─[write-design.yaml:16:26]
     15 │   accountable: architect
     16 │   consulted: [developer, developer]
        ·                          ────┬────
        ·                              ╰── already consulted
     17 │ guidance: []
        ╰────
      help: a role holds at most one letter on a task; keep the one that applies
    "#);
}
#[test]
fn e0303_support_with_raci() {
    let rendered = errors("e0303-support-with-raci", &[Code::E0303]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0303

      × `support` is not a letter of the RACI model
        ╭─[write-code.yaml:16:13]
     15 │   accountable: architect
     16 │   support: [tester]
        ·             ───┬──
        ·                ╰── the manifest selects `raci`
     17 │ guidance: []
        ╰────
      help: move these roles to `responsible` or `consulted`, or select
            `responsibility_model: rasic` in the manifest
    "#);
}
#[test]
fn e0401_approved_references_draft() {
    let rendered = errors(
        "e0401-approved-references-draft",
        &[Code::E0401, Code::E0401],
    );
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0401

      × approved `write-design` references `architect`, which is a draft
        ╭─[write-design.yaml:14:17]
     13 │ responsibilities:
     14 │   responsible: [architect]
        ·                 ────┬────
        ·                     ╰── `architect` is not approved
     15 │   accountable: quality-manager
        ╰────
      help: approve `architect` first, or move `write-design` back to `review`
    vogon::E0401

      × approved `write-design` references `quality-manager`, which is in review
        ╭─[write-design.yaml:15:16]
     14 │   responsible: [architect]
     15 │   accountable: quality-manager
        ·                ───────┬───────
        ·                       ╰── `quality-manager` is not approved
     16 │ guidance: []
        ╰────
      help: approve `quality-manager` first, or move `write-design` back to
            `review`
    "#);
}
#[test]
fn w0401_deprecated_reference() {
    let rendered = warnings("w0401-deprecated-reference", &[Code::W0401]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::W0401

      ⚠ `write-design` references deprecated `design-authority`
        ╭─[write-design.yaml:15:16]
     14 │   responsible: [architect]
     15 │   accountable: design-authority
        ·                ────────┬───────
        ·                        ╰── deprecated
     16 │ guidance: []
        ╰────
      help: reference the element that replaces it, or remove the reference
    "#);
}
#[test]
fn e0201_cycle() {
    let rendered = errors("e0201-cycle", &[Code::E0201, Code::E0201]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0201

      × cycle in forward links: `approve-plan` is after `review-plan`, which is
      │ after `draft-plan`, which is after `approve-plan`
        ╭─[approve-plan.yaml:10:9]
      9 │ exit_criteria: []
     10 │ after: [review-plan]
        ·         ─────┬─────
        ·              ╰── first link of the cycle
     11 │ feedback: []
        ╰────
      help: forward links must be acyclic; remove one of the `after` links of the
            cycle
    vogon::E0201

      × cycle in forward links: `self-check` is after itself
        ╭─[self-check.yaml:10:9]
      9 │ exit_criteria: []
     10 │ after: [self-check]
        ·         ─────┬────
        ·              ╰── first link of the cycle
     11 │ feedback: []
        ╰────
      help: forward links must be acyclic; remove one of the `after` links of the
            cycle
    "#);
}
#[test]
fn e0202_non_sibling() {
    let rendered = errors("e0202-non-sibling", &[Code::E0202, Code::E0202]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0202

      × `build-phase` and `write-design` are not siblings
       ╭─[build-phase.yaml:8:9]
     7 │ contains: [write-code]
     8 │ after: [write-design]
       ·         ──────┬─────
       ·               ╰── not contained by `delivery`
       ╰────
      help: `after` only links elements contained by the same parent; order their
            ancestors instead
    vogon::E0202

      × `write-code` and `write-design` are not siblings
        ╭─[write-code.yaml:10:9]
      9 │ exit_criteria: []
     10 │ after: [write-design]
        ·         ──────┬─────
        ·               ╰── not contained by `build-phase`
     11 │ feedback: []
        ╰────
      help: `after` only links elements contained by the same parent; order their
            ancestors instead
    "#);
}
#[test]
fn e0203_not_upstream() {
    let rendered = errors("e0203-not-upstream", &[Code::E0203, Code::E0203]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::E0203

      × rework link from `review-design` to `review-design`, which is not upstream
        ╭─[review-design.yaml:12:16]
     11 │ feedback: [{ to: write-design, condition: The design is unclear. }]
     12 │ rework: [{ to: review-design, condition: The review is incomplete. }]
        ·                ──────┬──────
        ·                      ╰── `review-design` does not precede `review-design`
     13 │ responsibilities:
        ╰────
      help: a backward link goes to a task that comes earlier in the forward
            links; add the missing `after` links, or fix the target
    vogon::E0203

      × rework link from `write-design` to `review-design`, which is not upstream
        ╭─[write-design.yaml:12:16]
     11 │ feedback: []
     12 │ rework: [{ to: review-design, condition: The review is late. }]
        ·                ──────┬──────
        ·                      ╰── `review-design` does not precede `write-design`
     13 │ responsibilities:
        ╰────
      help: a backward link goes to a task that comes earlier in the forward
            links; add the missing `after` links, or fix the target
    "#);
}
#[test]
fn w0201_not_produced() {
    let rendered = warnings("w0201-not-produced", &[Code::W0201]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::W0201

      ⚠ no upstream task produces `design-document`
       ╭─[review-design.yaml:6:10]
     5 │ description: Perform review-design.
     6 │ inputs: [design-document]
       ·          ───────┬───────
       ·                 ╰── consumed by `review-design`
     7 │ outputs: []
       ╰────
      help: produce it in a task that `review-design` comes after, or remove it
            from the inputs
    "#);
}
#[test]
fn w0101_never_referenced() {
    let rendered = warnings("w0101-never-referenced", &[Code::W0101, Code::W0101]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::W0101

      ⚠ guidance `review-checklist` is never referenced
       ╭─[review-checklist.yaml:2:5]
     1 │ kind: guidance
     2 │ id: review-checklist
       ·     ────────┬───────
       ·             ╰── no element refers to this guidance
     3 │ name: Review checklist
       ╰────
      help: reference it, or remove it
    vogon::W0101

      ⚠ role `tester` is never referenced
       ╭─[tester.yaml:2:5]
     1 │ kind: role
     2 │ id: tester
       ·     ───┬──
       ·        ╰── no element refers to this role
     3 │ name: Tester
       ╰────
      help: reference it, or remove it
    "#);
}
#[test]
fn w0102_not_contained() {
    let rendered = warnings(
        "w0102-not-contained",
        &[
            Code::W0102,
            Code::W0102,
            Code::W0102,
            Code::W0102,
            Code::W0102,
        ],
    );
    insta::assert_snapshot!(rendered, @r#"
    vogon::W0102

      ⚠ task `draft-notes` is not contained by any process
       ╭─[draft-notes.yaml:2:5]
     1 │ kind: task
     2 │ id: draft-notes
       ·     ─────┬─────
       ·          ╰── not in the tree of a process
     3 │ name: draft-notes
       ╰────
      help: add it to the `contains` list of a process or of one of its
            activities, or remove it
    vogon::W0102

      ⚠ activity `loose-phase` is not contained by any process
       ╭─[loose-phase.yaml:2:5]
     1 │ kind: activity
     2 │ id: loose-phase
       ·     ─────┬─────
       ·          ╰── not in the tree of a process
     3 │ name: loose-phase
       ╰────
      help: add it to the `contains` list of a process or of one of its
            activities, or remove it
    vogon::W0102

      ⚠ task `loose-task` is not contained by any process
       ╭─[loose-task.yaml:2:5]
     1 │ kind: task
     2 │ id: loose-task
       ·     ─────┬────
       ·          ╰── not in the tree of a process
     3 │ name: loose-task
       ╰────
      help: add it to the `contains` list of a process or of one of its
            activities, or remove it
    vogon::W0102

      ⚠ activity `nested-a` is not contained by any process
       ╭─[nested-a.yaml:2:5]
     1 │ kind: activity
     2 │ id: nested-a
       ·     ────┬───
       ·         ╰── not in the tree of a process
     3 │ name: nested-a
       ╰────
      help: add it to the `contains` list of a process or of one of its
            activities, or remove it
    vogon::W0102

      ⚠ activity `nested-b` is not contained by any process
       ╭─[nested-b.yaml:2:5]
     1 │ kind: activity
     2 │ id: nested-b
       ·     ────┬───
       ·         ╰── not in the tree of a process
     3 │ name: nested-b
       ╰────
      help: add it to the `contains` list of a process or of one of its
            activities, or remove it
    "#);
}
#[test]
fn w0202_never_consumed() {
    let rendered = warnings("w0202-never-consumed", &[Code::W0202]);
    insta::assert_snapshot!(rendered, @r#"
    vogon::W0202

      ⚠ work product `design-document` is produced but never consumed
       ╭─[design-document.yaml:2:5]
     1 │ kind: work_product
     2 │ id: design-document
       ·     ───────┬───────
       ·            ╰── in the `outputs` of a task only
     3 │ name: Design document
       ╰────
      help: add it to the `inputs` of a task, or remove it from the outputs
    "#);
}

#[test]
fn e0501_not_inherited() {
    let rendered = errors(
        "e0501-not-inherited",
        &[Code::E0501, Code::E0501, Code::E0501],
    );
    insta::assert_snapshot!(rendered, @"
    vogon::E0501

      × `local-task` is not in the base process `corp:software-development`
        ╭─[tailored.yaml:9:15]
      8 │ tailoring:
      9 │   - override: local-task
        ·               ─────┬────
        ·                    ╰── not inherited
     10 │     set:
        ╰────
      help: tailoring operations change the elements of the base process; place a
            new element with `add`
    vogon::E0501

      × `corp:unit-testing` is removed with `corp:verification-phase` by an
      │ earlier operation
        ╭─[tailored.yaml:13:15]
     12 │   - remove: corp:verification-phase
     13 │   - override: corp:unit-testing
        ·               ────────┬────────
        ·                       ╰── no longer in the process
     14 │     set:
        ╰────
      help: remove this operation, or the earlier one
    vogon::E0501

      × `corp:unit-testing` is not a child of `corp:design-phase`
        ╭─[tailored.yaml:18:25]
     17 │     to: corp:design-phase
     18 │     position: { before: corp:unit-testing }
        ·                         ────────┬────────
        ·                                 ╰── not in `corp:design-phase`
        ╰────
      help: a position is relative to a child of the activity receiving the
            element
    ");
}
#[test]
fn e0502_still_linked() {
    let rendered = errors("e0502-still-linked", &[Code::E0502, Code::E0502]);
    insta::assert_snapshot!(rendered, @"
    vogon::E0502

      × `corp:design-phase` is replaced but still linked
        ╭─[local-phases.yaml:9:14]
      8 │ tailoring:
      9 │   - replace: corp:design-phase
        ·              ────────┬────────
        ·                      ╰── 1 link to rewire
     10 │     with: local-design
        ╰────
      help: rewire with `override`: `corp:verification-phase` (`after:
            corp:design-phase` at ../dependency/verification-phase.yaml:8:9);
            Vogon never rewires a flow on its own
    vogon::E0502

      × `corp:write-design` is removed but still linked
       ╭─[without-design.yaml:9:13]
     8 │ tailoring:
     9 │   - remove: corp:write-design
       ·             ────────┬────────
       ·                     ╰── 2 links to rewire
       ╰────
      help: rewire with `override`: `corp:review-design` (`after: corp:write-
            design` at ../dependency/review-design.yaml:10:9), `corp:review-
            design` (`rework: corp:write-design` at ../dependency/review-
            design.yaml:13:9); Vogon never rewires a flow on its own
    ");
}
#[test]
fn e0503_extends_cycle() {
    let rendered = errors("e0503-extends-cycle", &[Code::E0503, Code::E0503]);
    insta::assert_snapshot!(rendered, @"
    vogon::E0503

      × cycle in `extends`: `b` extends `a`, which extends `b`
       ╭─[b.yaml:7:10]
     6 │ description: Part of a cycle.
     7 │ extends: a
       ·          ┬
       ·          ╰── closes the cycle
     8 │ tailoring: []
       ╰────
      help: a process cannot extend itself, even through other processes; extend
            another process, or write its tree with `contains`
    vogon::E0503

      × cycle in `extends`: `c` extends itself
       ╭─[c.yaml:7:10]
     6 │ description: Part of a cycle.
     7 │ extends: c
       ·          ┬
       ·          ╰── closes the cycle
     8 │ tailoring: []
       ╰────
      help: a process cannot extend itself, even through other processes; extend
            another process, or write its tree with `contains`
    ");
}
#[test]
fn e0504_several_operations() {
    let rendered = errors("e0504-several-operations", &[Code::E0504, Code::E0504]);
    insta::assert_snapshot!(rendered, @"
    vogon::E0504

      × `corp:review-design` is the target of several operations
        ╭─[tailored.yaml:12:13]
     11 │       after: [corp:write-design]
     12 │   - remove: corp:review-design
        ·             ─────────┬────────
        ·                      ╰── targeted again
     13 │   - add: new-task
        ╰────
      help: an element is targeted by one operation; merge this operation with the
            first one, at tailored.yaml:9:15
    vogon::E0504

      × `new-task` is the target of several operations
        ╭─[tailored.yaml:16:10]
     15 │     position: last
     16 │   - add: new-task
        ·          ────┬───
        ·              ╰── targeted again
     17 │     to: corp:verification-phase
        ╰────
      help: an element is targeted by one operation; merge this operation with the
            first one, at tailored.yaml:13:10
    ");
}
#[test]
fn e0104_placed_twice_by_tailoring() {
    let rendered = errors("e0104-placed-twice", &[Code::E0104]);
    insta::assert_snapshot!(rendered, @"
    vogon::E0104

      × `checklist` would be twice in the tree of the process
        ╭─[tailored.yaml:13:11]
     12 │   - replace: corp:verification-phase
     13 │     with: review-phase
        ·           ──────┬─────
        ·                 ╰── places `checklist` again
        ╰────
      help: a task or an activity belongs to exactly one parent; remove one of the
            places
    ");
}
#[test]
fn override_fields_follow_the_rules_of_the_target() {
    let rendered = errors("override-fields", &[Code::E0103, Code::E0103, Code::E0301]);
    insta::assert_snapshot!(rendered, @"
    vogon::E0103

      × `inputs` cannot be set on activity `corp:design-phase`
        ╭─[tailored.yaml:9:15]
      8 │ tailoring:
      9 │   - override: corp:design-phase
        ·               ────────┬────────
        ·                       ╰── an activity
     10 │     set:
        ╰────
      help: `inputs` only applies to tasks
    vogon::E0103

      × `level` cannot be set on task `corp:write-design`
        ╭─[tailored.yaml:12:15]
     11 │       inputs: [corp:design-document]
     12 │   - override: corp:write-design
        ·               ────────┬────────
        ·                       ╰── a task
     13 │     set:
        ╰────
      help: `level` only applies to activities
    vogon::E0301

      × task `corp:review-design` has no responsible role
        ╭─[tailored.yaml:15:15]
     14 │       level: activity
     15 │   - override: corp:review-design
        ·               ─────────┬────────
        ·                        ╰── no role in `responsibilities.responsible`
     16 │     set:
        ╰────
      help: list at least one role doing the work in `responsible`
    ");
}
#[test]
fn flow_rules_apply_to_tailored_processes() {
    let rendered = errors(
        "tailored-flow",
        &[
            Code::W0201,
            Code::E0201,
            Code::W0201,
            Code::W0201,
            Code::E0203,
            Code::E0202,
        ],
    );
    insta::assert_snapshot!(rendered, @"
    vogon::W0201

      ⚠ no upstream task produces `corp:design-document`
       ╭─[../dependency/review-design.yaml:6:10]
     5 │ description: Review the design.
     6 │ inputs: [design-document]
       ·          ───────┬───────
       ·                 ╰── consumed by `corp:review-design`
     7 │ outputs: []
       ╰────
      help: found in the tailored process `backward`; produce it in a task that
            `corp:review-design` comes after, or remove it from the inputs
    vogon::E0201

      × cycle in forward links: `corp:review-design` is after `corp:write-design`,
      │ which is after `corp:review-design`
        ╭─[../dependency/review-design.yaml:10:9]
      9 │ exit_criteria: []
     10 │ after: [write-design]
        ·         ──────┬─────
        ·               ╰── first link of the cycle
     11 │ feedback: []
        ╰────
      help: found in the tailored process `forward`; forward links must be
            acyclic; remove one of the `after` links of the cycle
    vogon::W0201

      ⚠ no upstream task produces `corp:design-document`
       ╭─[../dependency/security-audit.yaml:6:10]
     5 │ description: Audit the security.
     6 │ inputs: [design-document]
       ·          ───────┬───────
       ·                 ╰── consumed by `corp:security-audit`
     7 │ outputs: []
       ╰────
      help: found in the tailored process `backward`; produce it in a task that
            `corp:security-audit` comes after, or remove it from the inputs
    vogon::W0201

      ⚠ no upstream task produces `corp:design-document`
       ╭─[../dependency/unit-testing.yaml:6:10]
     5 │ description: Unit testing.
     6 │ inputs: [design-document]
       ·          ───────┬───────
       ·                 ╰── consumed by `corp:unit-testing`
     7 │ outputs: []
       ╰────
      help: found in the tailored process `backward`; produce it in a task that
            `corp:unit-testing` comes after, or remove it from the inputs
    vogon::E0203

      × feedback link from `corp:write-design` to `corp:review-design`, which is
      │ not upstream
        ╭─[backward.yaml:13:15]
     12 │       feedback:
     13 │         - to: corp:review-design
        ·               ─────────┬────────
        ·                        ╰── `corp:review-design` does not precede `corp:write-design`
     14 │           condition: The review finds a gap.
        ╰────
      help: found in the tailored process `backward`; a backward link goes to a
            task that comes earlier in the forward links; add the missing `after`
            links, or fix the target
    vogon::E0202

      × `new-task` and `corp:write-design` are not siblings
        ╭─[new-task.yaml:10:9]
      9 │ exit_criteria: []
     10 │ after: [corp:write-design]
        ·         ────────┬────────
        ·                 ╰── not contained by `corp:verification-phase`
     11 │ feedback: []
        ╰────
      help: found in the tailored process `forward`; `after` only links elements
            contained by the same parent; order their ancestors instead
    ");
}
#[test]
fn problem_of_a_local_base_process_is_reported_once() {
    let rendered = warnings("tailored-local-base", &[Code::W0201]);
    insta::assert_snapshot!(rendered, @"
    vogon::W0201

      ⚠ no upstream task produces `plan`
       ╭─[execute.yaml:6:10]
     5 │ description: Consumes a plan that no task produces.
     6 │ inputs: [plan]
       ·          ──┬─
       ·            ╰── consumed by `execute`
     7 │ outputs: []
       ╰────
      help: produce it in a task that `execute` comes after, or remove it from the
            inputs
    ");
}

#[test]
fn activity_order_makes_their_tasks_upstream() {
    let loaded = load("upstream-across-activities");
    assert_eq!(render(&loaded), "");
    assert!(loaded.workspace.is_some());
}

#[test]
fn tailored_process_can_be_extended() {
    let loaded = load("tailoring-chain");
    assert_eq!(render(&loaded), "");
    assert!(loaded.workspace.is_some());
}

#[test]
fn valid_workspace_loads_without_diagnostics() {
    let loaded = load("valid");
    assert_eq!(render(&loaded), "");
    let workspace = loaded.workspace.expect("no error");
    assert_eq!(workspace.manifest.name, "acme-processes");
    assert_eq!(workspace.elements.len(), 13);
}

#[test]
fn valid_workspace_reads_description_files() {
    let workspace = load("valid").workspace.unwrap();
    let template = workspace
        .elements
        .values()
        .find(|e| e.id().as_str() == "design-template");
    let Some(Element::Guidance(template)) = template else {
        panic!("design-template is a guidance");
    };
    let Description::File { content, .. } = &template.common.description else {
        panic!("description is a file");
    };
    assert!(content.starts_with("# Design document\n"));
}

#[test]
fn valid_workspace_keeps_tailoring_operations_in_order() {
    let workspace = load("valid").workspace.unwrap();
    let process = workspace
        .elements
        .values()
        .find(|e| e.id().as_str() == "project-x-development");
    let Some(Element::Process(process)) = process else {
        panic!("project-x-development is a process");
    };
    let Structure::Extends { base, tailoring } = &process.structure else {
        panic!("the process extends another one");
    };
    assert_eq!(base.target.to_string(), "corp:software-development");
    assert!(matches!(base.target, Target::External { .. }));
    let operations: Vec<&str> = tailoring
        .iter()
        .map(|op| match op {
            TailoringOperation::Add { .. } => "add",
            TailoringOperation::Remove { .. } => "remove",
            TailoringOperation::Replace { .. } => "replace",
            TailoringOperation::Override { .. } => "override",
        })
        .collect();
    assert_eq!(operations, ["remove", "add", "override", "replace"]);
}

#[test]
fn locations_are_in_characters_after_non_ascii_text() {
    let loaded = load("e0101-unresolved-reference");
    let label = loaded.diagnostics[0].label().expect("located");
    let file = loaded.sources.get(label.span.source);
    assert_eq!(
        &file.text()[label.span.offset..][..label.span.len],
        "write-plan"
    );
    assert_eq!(loaded.sources.position(label.span), "review.yaml:12:52");
}

#[test]
fn deny_warnings_leaves_a_valid_workspace_valid() {
    let loaded = check(
        &fixture("valid").join("vogon.yaml"),
        CheckOptions {
            deny_warnings: true,
        },
    )
    .unwrap();
    assert!(loaded.diagnostics.is_empty());
    assert!(loaded.workspace.is_some());
}

fn workspace(files: &[(&str, &[u8])]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, content) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    dir
}

const MANIFEST: &[u8] = b"vogon: 1
name: tmp
responsibility_model: raci
sources: [\"**/*.yaml\", \"roles/*.yaml\", \"roles/*.yaml\"]
lints:
  W0101: allow
";

#[test]
fn files_matched_by_several_patterns_are_loaded_once() {
    let dir = workspace(&[
        ("vogon.yaml", MANIFEST),
        (
            "roles/architect.yaml",
            b"kind: role\nid: architect\nname: A\nstatus: draft\ndescription: A.\n",
        ),
    ]);
    let loaded = check(&dir.path().join("vogon.yaml"), CheckOptions::default()).unwrap();
    assert_eq!(loaded.diagnostics, []);
    assert_eq!(loaded.workspace.unwrap().elements.len(), 1);
}

#[test]
fn non_utf8_element_file_is_a_syntax_error() {
    let dir = workspace(&[
        ("vogon.yaml", MANIFEST),
        ("roles/bad.yaml", b"kind: \xff\n"),
    ]);
    let loaded = check(&dir.path().join("vogon.yaml"), CheckOptions::default()).unwrap();
    let codes: Vec<Code> = loaded.diagnostics.iter().map(|d| d.code()).collect();
    assert_eq!(codes, [Code::E0003]);
    assert_eq!(
        loaded.diagnostics[0].message(),
        "`roles/bad.yaml` is not valid UTF-8"
    );
}

#[test]
fn sources_matching_nothing_give_an_empty_workspace() {
    let dir = workspace(&[("vogon.yaml", MANIFEST)]);
    let loaded = check(&dir.path().join("vogon.yaml"), CheckOptions::default()).unwrap();
    assert_eq!(loaded.diagnostics, []);
    assert!(loaded.workspace.unwrap().elements.is_empty());
}

#[test]
fn manifest_can_have_any_name_and_sources_are_relative_to_it() {
    let dir = workspace(&[
        (
            "processes/acme.yaml",
            b"vogon: 1\nname: acme\nresponsibility_model: raci\nsources: [\"roles/*.yaml\"]\nlints:\n  W0101: allow\n",
        ),
        (
            "processes/roles/architect.yaml",
            b"kind: role\nid: architect\nname: A\nstatus: draft\ndescription: A.\n",
        ),
        (
            "roles/ignored.yaml",
            b"kind: role\nid: ignored\nname: I\nstatus: draft\ndescription: I.\n",
        ),
    ]);
    let loaded = check(
        &dir.path().join("processes/acme.yaml"),
        CheckOptions::default(),
    )
    .unwrap();
    assert_eq!(loaded.diagnostics, []);
    let workspace = loaded.workspace.unwrap();
    assert_eq!(workspace.manifest.name, "acme");
    assert_eq!(workspace.elements.len(), 1);
}

#[test]
fn missing_manifest_is_reported_by_its_name() {
    let dir = workspace(&[]);
    let loaded = check(&dir.path().join("acme.yaml"), CheckOptions::default()).unwrap();
    let codes: Vec<Code> = loaded.diagnostics.iter().map(|d| d.code()).collect();
    assert_eq!(codes, [Code::E0001]);
    assert_eq!(
        loaded.diagnostics[0].message(),
        "manifest `acme.yaml` not found"
    );
}

fn manifest_with_dependencies(name: &str, dependencies: &[(&str, &str)]) -> Vec<u8> {
    let entries: Vec<String> = dependencies
        .iter()
        .map(|(alias, path)| format!("{alias}: {{ path: \"{path}\" }}"))
        .collect();
    format!(
        "vogon: 1\nname: {name}\nresponsibility_model: rasic\nsources: [\"*.yaml\"]\ndependencies: {{ {} }}\n",
        entries.join(", ")
    )
    .into_bytes()
}

#[test]
fn workspace_depending_on_itself_is_a_cycle() {
    let dir = workspace(&[(
        "vogon.yaml",
        &manifest_with_dependencies("tmp", &[("me", ".")]),
    )]);
    let loaded = check(&dir.path().join("vogon.yaml"), CheckOptions::default()).unwrap();
    let codes: Vec<Code> = loaded.diagnostics.iter().map(|d| d.code()).collect();
    assert_eq!(codes, [Code::E0106]);
    assert_eq!(
        loaded.diagnostics[0].message(),
        "cycle in dependencies: `tmp` depends on itself"
    );
}

#[test]
fn dependency_reached_through_several_paths_is_loaded_once() {
    let dir = workspace(&[
        (
            "vogon.yaml",
            &manifest_with_dependencies("root", &[("a", "a"), ("b", "b")]),
        ),
        ("a/vogon.yaml", &manifest_with_dependencies("a", &[("c", "../c")])),
        ("b/vogon.yaml", &manifest_with_dependencies("b", &[("c", "../a/../c")])),
        ("c/vogon.yaml", &manifest_with_dependencies("c", &[])),
        (
            "c/bad.yaml",
            b"kind: work_product\nid: bad\nname: B\nstatus: draft\nowner: nobody\ndescription: B.\n",
        ),
    ]);
    let loaded = check(&dir.path().join("vogon.yaml"), CheckOptions::default()).unwrap();
    let codes: Vec<Code> = loaded.diagnostics.iter().map(|d| d.code()).collect();
    assert_eq!(codes, [Code::E0101]);
    let label = loaded.diagnostics[0].label().unwrap();
    assert_eq!(loaded.sources.position(label.span), "c/bad.yaml:5:8");
}

#[test]
fn valid_workspace_holds_its_dependencies() {
    let workspace = load("valid").workspace.unwrap();
    let corp = &workspace.dependencies[&Id::new("corp").unwrap()];
    assert_eq!(corp.manifest.name, "corporate-processes");
    let target = Target::External {
        alias: Id::new("corp").unwrap(),
        id: Id::new("software-development").unwrap(),
    };
    assert!(matches!(workspace.get(&target), Some(Element::Process(_))));
}
