# User Guide

This guide walks through a first workspace: describe a small process, check
it, read a diagnostic, generate the documentation, then reuse a process
written by another team. The [specification](../README.md) describes every
field and every rule; the [examples](../examples) hold complete workspaces.

## Install

Vogon is a single binary, `vogon`. Until the first release is published on
crates.io, install it from the repository with a Rust toolchain:

```sh
cargo install --git https://github.com/cledouarec/vogon vogon-cli
```

## Create a Workspace

```sh
vogon init my-processes
cd my-processes
```

`vogon init` writes the manifest, `vogon.yaml`. It names the workspace,
selects the responsibility model (RASIC or RACI) and lists the files that hold
elements. The directories are a convention: only the `sources` patterns
matter.

```yaml
vogon: 1
name: "my-processes"
responsibility_model: rasic
sources:
  - "roles/**/*.yaml"
  - "work-products/**/*.yaml"
  - "guidance/**/*.yaml"
  - "processes/**/*.yaml"
```

## Describe a Process

Each file holds one element, which declares its `kind` and its `id`. Start
with the roles and the work product of a monthly report:

```yaml
# roles/author.yaml
kind: role
id: author
name: Author
status: draft
description: Writes the monthly report.
```

```yaml
# roles/reviewer.yaml
kind: role
id: reviewer
name: Reviewer
status: draft
description: Checks the report before it is sent.
```

```yaml
# work-products/report.yaml
kind: work_product
id: report
name: Monthly Report
status: draft
owner: author
description: The activity of the month, in one page.
guidance: []
```

Then the process and its two tasks. The process lists its children in
`contains`; the review comes `after` the writing, and sends the report back
when a figure is wrong:

```yaml
# processes/reporting/process.yaml
kind: process
id: monthly-reporting
name: Monthly Reporting
status: draft
owner: reviewer
description: How the monthly report is written and reviewed.
contains: [write-report, review-report]
```

```yaml
# processes/reporting/write-report.yaml
kind: task
id: write-report
name: Write the report
status: draft
description: Summarize the activity of the month.
inputs: []
outputs: [report]
entry_criteria: []
exit_criteria:
  - Every project of the month is covered.
after: []
feedback: []
rework: []
responsibilities:
  responsible: [author]
  accountable: reviewer
guidance: []
```

```yaml
# processes/reporting/review-report.yaml
kind: task
id: review-report
name: Review the report
status: draft
description: Check the figures and the wording.
inputs: [report]
outputs: []
entry_criteria: []
exit_criteria:
  - The report is ready to be sent.
after: [write-report]
feedback: []
rework:
  - to: write-report
    condition: A figure is wrong.
responsibilities:
  responsible: [reviewer]
  accountable: manager
guidance: []
```

Lists such as `inputs` or `after` are required, even when empty: writing `[]`
states that the author considered them.

## Check It

```sh
vogon check
```

The review names an accountable role that does not exist. Vogon reports it
like a compiler, with a stable code, the location and a hint:

```text
vogon::E0101

  × unresolved reference `manager`
    ╭─[processes/reporting/review-report.yaml:18:16]
 17 │   responsible: [reviewer]
 18 │   accountable: manager
    ·                ───┬───
    ·                   ╰── no element `manager` in this workspace
 19 │ guidance: []
    ╰────
  help: declare a role with this id, or fix the reference
check failed: 1 error, 0 warnings
```

Every code has a page with an example and its fix in
[`docs/diagnostics`](diagnostics/README.md). Make the author accountable for
the review, and check again:

```text
checked `my-processes`: 6 elements, 0 warnings
```

`vogon check` exits with `1` when the workspace has errors, so it can guard a
CI pipeline. `--deny-warnings` turns the remaining warnings into errors; the
`lints` of the manifest allow or deny each warning code.

## Generate the Documentation

```sh
vogon build
```

```text
built `my-processes`: 7 pages in `docs`, 0 warnings
```

`docs/index.md` lists every element. The page of the process holds its tree,
a Mermaid flow diagram and the responsibility matrix; the page of a role
lists its tasks per letter, the page of a work product its producers and
consumers. `--output` writes elsewhere. The output only depends on the
workspace, so it can be committed and diffed.

The documentation is written in Markdown, the only format for now. The
format can be chosen with `--format markdown`, or once for the workspace in
the manifest; the command line wins:

```yaml
build:
  format: markdown
```

## Get Completion in Your Editor

`vogon schema` prints the JSON Schema of element files. Save it and point
your YAML editor to it, for example with the YAML language server:

```sh
vogon schema > vogon.schema.json
```

```yaml
# yaml-language-server: $schema=./vogon.schema.json
kind: role
```

## Reuse a Process

A workspace can depend on another one by path, for example a Git submodule
holding the reference processes of the company:

```yaml
# vogon.yaml
dependencies:
  corp:
    path: ../corporate-processes
```

Its elements are referenced with the alias as a prefix, `corp:architect`. A
process can extend one of its processes and tailor it with explicit
operations (`add`, `remove`, `replace`, `override`); everything else is
inherited unchanged:

```yaml
kind: process
id: project-x-development
name: Project X Development Process
status: draft
owner: corp:quality-manager
description: The corporate process, tailored for project X.
extends: corp:software-development
tailoring:
  - remove: corp:security-audit
  - override: corp:approve-release
    set:
      after: [corp:test]
```

Vogon never rewires a flow on its own: removing an element that others link
to is an error until each link is rewired with `override`, and the
diagnostic lists them. The generated page of a tailored process shows the
final process. [`examples/project-x`](../examples/project-x) uses every
operation.
