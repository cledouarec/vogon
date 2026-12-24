<h1 align="center">Vogon</h1>

<p align="center">
  <a href="https://github.com/cledouarec/vogon/actions/workflows/ci.yml"><img src="https://github.com/cledouarec/vogon/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/cledouarec/vogon/actions/workflows/codeql.yml"><img src="https://github.com/cledouarec/vogon/actions/workflows/codeql.yml/badge.svg" alt="CodeQL"></a>
  <a href="https://opensource.org/license/apache-2-0"><img src="https://img.shields.io/badge/license-Apache%202.0-blue.svg" alt="License: Apache 2.0"></a>
</p>

**Vogon** is a process-as-code tool. You describe your engineering processes
(roles, tasks, work products, guidance) in plain YAML files, Vogon checks that
they are consistent and generates their documentation.

> *"They are one of the most unpleasant races in the Galaxy. Not actually evil,
> but bad-tempered, bureaucratic, officious and callous."*
> Vogon takes care of the bureaucracy, so that you can focus on the content.

> [!NOTE]
> This document is the **specification** of Vogon: the behaviour of the first
> release (0.1.0). The [user guide](docs/guide.md) walks through a first
> workspace, and [`examples`](examples) holds complete ones.

## Table of Contents

<details>
<summary>Expand contents</summary>

- [Why Vogon?](#why-vogon)
- [Design Principles](#design-principles)
- [Concepts](#concepts)
- [Workspace](#workspace)
  - [Manifest](#manifest)
  - [Element Files](#element-files)
  - [Common Fields](#common-fields)
- [Element Kinds](#element-kinds)
  - [Role](#role)
  - [Work Product](#work-product)
  - [Guidance](#guidance)
  - [Task](#task)
  - [Activity](#activity)
  - [Process](#process)
- [Flow](#flow)
  - [Forward Links](#forward-links)
  - [Feedback and Rework Links](#feedback-and-rework-links)
- [Responsibilities](#responsibilities)
- [Status](#status)
- [Reuse and Tailoring](#reuse-and-tailoring)
  - [Dependencies](#dependencies)
  - [Extending a Process](#extending-a-process)
  - [Tailoring Operations](#tailoring-operations)
  - [Overriding Fields](#overriding-fields)
- [Diagnostics](#diagnostics)
  - [Lint Configuration](#lint-configuration)
  - [Diagnostic Codes](#diagnostic-codes)
- [Generated Documentation](#generated-documentation)
- [Commands](#commands)
- [Out of Scope for 0.1](#out-of-scope-for-01)
- [Contributing](#contributing)
- [Security](#security)
- [License](#license)

</details>

## Why Vogon?

Writing a process usually means spending more time on the form than on the
content: formatting documents, keeping diagrams in sync with the text,
updating responsibility matrices by hand, checking that every referenced role
still exists.

Vogon treats a process as source code:

- **Text files in Git**: reviews, history and branches come for free.
- **Validation**: dangling references, tasks without an accountable role,
  work products nobody produces, approved processes that rely on drafts are
  reported with the file, line and column, like a compiler does.
- **Generation**: Markdown pages, responsibility matrices and flow diagrams are
  generated, never written by hand. Markdown is the pivot format: other formats
  (HTML, PDF, DOCX) can be derived from it with standard tools.
- **Reuse**: a reference process is written once and tailored per project with
  explicit operations.

Vogon borrows its vocabulary from
[SPEM 2.0](https://www.omg.org/spec/SPEM/2.0/) (roles, tasks, work products,
guidance) without aiming at compliance with the standard.

Processes are written by people who are not necessarily developers, so the
format is declarative YAML backed by a JSON Schema that editors use for
completion and validation.

## Design Principles

1. **Nothing implicit.** Identifiers, kinds, links, responsibilities and
   tailoring operations are always written explicitly. File names and paths
   carry no meaning. Vogon never infers a link or rewires a flow on its own.
2. **Impossible states cannot be written.** When a rule can be enforced by the
   format itself (for example a single accountable role), it is.
3. **Precise diagnostics.** Every diagnostic has a stable code, points to the
   exact location in the source and explains how to fix it.
4. **Deterministic output.** The same input always produces byte-identical
   output, so generated documentation can be committed and diffed.
5. **Ready for automation.** Inputs, outputs, entry and exit criteria are
   explicit and typed, so that processes can later be executed by agents
   without changing the format.

## Concepts

| Kind | Purpose |
|------|---------|
| `role` | A set of responsibilities held by a person or a team. |
| `work_product` | Something a task consumes or produces (document, artefact, deliverable). |
| `guidance` | Supporting material: template, checklist, example or guideline. |
| `task` | A unit of work, performed by roles, consuming and producing work products. |
| `activity` | A group of tasks and activities. A phase is an activity marked as such. |
| `process` | The top-level element: a tree of activities and tasks, owned by a role. |

Roles, work products and guidance form a **library** shared by every process of
the workspace (and of the workspaces that depend on it).

## Workspace

A workspace is a directory containing a manifest, `vogon.yaml` by default, and
element files.

```text
my-processes/
├── vogon.yaml
├── roles/
│   ├── architect.yaml
│   └── quality-manager.yaml
├── work-products/
│   └── design-document.yaml
├── guidance/
│   ├── design-template.yaml
│   └── design-template.md
└── processes/
    └── software-development/
        ├── process.yaml
        ├── design-phase.yaml
        ├── write-design.yaml
        └── review-design.yaml
```

The layout above is a convention, not a requirement: Vogon only reads the files
matched by the `sources` of the manifest.

### Manifest

```yaml
# vogon.yaml
vogon: 1                       # format version, required
name: acme-processes           # workspace name, required
responsibility_model: rasic    # rasic | raci, required
sources:                       # glob patterns, relative to this file, required
  - "roles/**/*.yaml"
  - "work-products/**/*.yaml"
  - "guidance/**/*.yaml"
  - "processes/**/*.yaml"
dependencies:                  # optional, see Reuse and Tailoring
  corp:
    path: ../corporate-processes
lints:                         # optional, see Diagnostics
  W0202: allow
  W0101: deny
build:                         # optional, see Generated Documentation
  format: markdown             # output format of `vogon build`
```

### Element Files

Each file holds **exactly one element**. The element declares its own `kind`
and `id`; the file name is irrelevant.

### Common Fields

| Field | Required | Description |
|-------|----------|-------------|
| `kind` | yes | One of the element kinds. |
| `id` | yes | Unique in the workspace. Lowercase letters, digits and `-`. |
| `name` | yes | Human-readable name. |
| `status` | yes | `draft`, `review`, `approved` or `deprecated`. |
| `description` | yes | Inline text, or `{ file: <path> }` pointing to a Markdown file relative to the element file. |
| `tags` | no | Free list of strings, reserved for future traceability. |

Content (`name`, `description`, criteria) can be written in any language.
Keywords are in English.

## Element Kinds

### Role

```yaml
kind: role
id: architect
name: Software Architect
status: approved
description: Owns the technical design of the product.
```

### Work Product

```yaml
kind: work_product
id: design-document
name: Design Document
status: approved
owner: architect               # role, required
description: Describes the architecture and the detailed design.
guidance: [design-template]    # optional, guidance ids
```

### Guidance

```yaml
kind: guidance
id: design-template
name: Design Document Template
status: approved
guidance_type: template        # template | checklist | example | guideline
description: { file: ./design-template.md }
```

### Task

```yaml
kind: task
id: review-design
name: Design Review
status: review
description: |
  Check that the design covers every requirement
  and complies with the architecture rules.
inputs: [design-document]               # work products consumed
outputs: [design-review-report]         # work products produced
entry_criteria:
  - The design document is complete.
exit_criteria:
  - The review report is approved by the accountable role.
after: [write-design]                   # sibling tasks, see Flow
rework:                                 # see Flow
  - to: write-design
    condition: The review rejects the design.
responsibilities:                       # see Responsibilities
  responsible: [architect]
  accountable: quality-manager
  support: [developer]
  consulted: [security-officer]
  informed: [project-manager]
guidance: [design-review-checklist]
```

`inputs`, `outputs`, `entry_criteria`, `exit_criteria`, `after`, `feedback`,
`rework` and `guidance` are required lists; an empty list is written `[]`.
Writing it explicitly states that the author considered it.

### Activity

```yaml
kind: activity
id: design-phase
name: Design
status: approved
level: phase                   # phase | activity, informative only
description: From requirements to an approved design.
contains: [write-design, review-design]
after: [requirements-phase]    # sibling activities
```

### Process

```yaml
kind: process
id: software-development
name: Software Development Process
status: draft
owner: quality-manager         # role, required
description: { file: ./software-development.md }
contains: [requirements-phase, design-phase, implementation-phase]
```

A process either **contains** its tree directly, or **extends** another
process (see [Reuse and Tailoring](#reuse-and-tailoring)).

Activities nest freely. Tasks are leaves. Every task and activity belongs to
exactly one parent.

The structure is owned by the parents: a process or an activity lists its
children in `contains`, and children never refer to their parent. This keeps a
single mechanism for building and tailoring the tree (an `add` operation
inserts into a `contains` list), and the order of `contains` is the display
order of the children in the generated documentation.

Children are elements of the same workspace: `contains`, and the elements that
`add` and `replace` place into a tree, take ids without alias prefix. The tree
of a dependency is reused by extending one of its processes.

## Flow

### Forward Links

`after` declares that an element starts once the listed elements are done.

- `after` only links **siblings**: elements contained by the same parent.
- When activity B is `after` activity A, every task of B comes after every
  task of A.
- Forward links must form an **acyclic** graph.

### Feedback and Rework Links

Loops are explicit and typed. A backward link always targets an **upstream**
task, that is a task that precedes the source in the forward graph, possibly in
another activity or phase.

| Link | Meaning |
|------|---------|
| `feedback` | Information flows back; the upstream task *may* adjust its outputs. |
| `rework` | A defect was found; the upstream task *must* be performed again. |

Each backward link carries a required `condition` stating when it is taken.

```yaml
feedback:
  - to: write-requirements
    condition: The design reveals an ambiguous requirement.
rework:
  - to: write-design
    condition: The review rejects the design.
```

## Responsibilities

Two models are supported. The manifest must select one explicitly with
`responsibility_model`; there is no default:

- **RASIC**: Responsible, Accountable, Support, Informed, Consulted.
- **RACI**: Responsible, Accountable, Consulted, Informed. `support` is an error.

Rules:

- At least one `responsible` role.
- Exactly one `accountable` role. The field holds a single role, so writing two
  is a format error, not a validation rule.
- A role holds at most one letter on a given task: the accountable role is not
  also responsible, and a role is not listed twice under the same letter.

## Status

Every element has a status: `draft`, `review`, `approved` or `deprecated`.
Vogon does not store versions: Git does.

- An `approved` element referencing a `draft` or `review` element is an error.
  Every reference counts, including the children listed in `contains`.
- Referencing a `deprecated` element is a warning, whatever the status of the
  referencing element.

## Reuse and Tailoring

### Dependencies

A workspace can depend on other workspaces by local path. Git submodules (or
any equivalent) bring a remote repository into a local path.

```yaml
dependencies:
  corp:
    path: ../corporate-processes
```

Elements of a dependency are referenced with the alias as a prefix:
`corp:architect`. Elements of the current workspace are referenced without a
prefix.

- `path` is the directory of the dependency, relative to the directory of the
  manifest. It holds the manifest of the dependency, named `vogon.yaml`.
- Dependencies are loaded recursively. A workspace reached through several
  paths is loaded once. A cycle of dependencies is an error.
- A workspace sees the elements of its own dependencies only: to reference an
  element of a dependency of a dependency, declare that workspace with an
  alias too.
- Errors in a dependency are reported, its warnings are not: they belong to
  the authors of the dependency, who check it on its own.

### Extending a Process

```yaml
kind: process
id: project-x-development
name: Project X Development Process
status: draft
owner: project-manager
description: The corporate process, tailored for project X.
extends: corp:software-development
tailoring:
  - remove: corp:security-audit
  - add: write-threat-model
    to: corp:design-phase
    position: { before: corp:review-design }
  - override: corp:review-design
    set:
      after: [corp:write-design, write-threat-model]
  - replace: corp:unit-testing
    with: tdd-cycle
```

- A process extends **at most one** process; chains (A → B → C) are allowed,
  cycles are errors.
- Everything that is not the target of an operation is inherited unchanged.

### Tailoring Operations

| Operation | Effect |
|-----------|--------|
| `add` | Adds an element of the current workspace into the `contains` list of an inherited activity (`to`), at a required `position`: `first`, `last`, `{ before: <id> }` or `{ following: <id> }`. |
| `remove` | Removes an inherited task or activity, with its whole subtree. |
| `replace` | Substitutes an inherited element with another one, at the same place. |
| `override` | Changes fields of an inherited task or activity, in this process only. See [Overriding Fields](#overriding-fields). |

Removing or replacing an element that other elements link to (`after`,
`feedback`, `rework`) is an **error** until every affected link is rewired
explicitly with `override`. The diagnostic lists the links to rewire. Vogon
never rewires a flow on its own.

Rules:

- The base process is resolved first, with its own tailoring when it extends
  another process. The operations then apply in order, each one to the result
  of the previous ones.
- `remove`, `replace` and `override` target an element of the base process
  that is still in the tree; `add` inserts into an activity of the base
  process, and its `before` or `following` position designates a child of
  that activity.
- An element is the target of one operation at most: the element of
  `remove`, `replace` and `override`, and the elements placed by `add` and
  `with`. Changes to one element are written in a single operation.
- An element appears at most once in the tree of a process, like everywhere
  else.
- The fields set by `override` follow the same rules as the fields of an
  element. Responsibilities set by `override` follow the responsibility model
  of the workspace that writes them.
- The flow rules apply to the tree of the tailored process, with the links of
  the inherited elements, the fields set by `override` and the elements
  placed by `add` and `replace`.

### Overriding Fields

`override` keeps an inherited element in place and changes some of its fields
for the tailored process. The element itself, in the base workspace, is left
untouched.

Take the inherited task `corp:review-design`:

```yaml
# corporate-processes/design/review-design.yaml
kind: task
id: review-design
after: [write-design]
exit_criteria:
  - The review report is approved by the accountable role.
# other fields omitted
```

Project X adds a threat model before the review, and wants the review to wait
for it and to check it:

```yaml
# in the tailoring of project-x-development
- override: corp:review-design
  set:
    after: [corp:write-design, write-threat-model]
    exit_criteria:
      - The review report is approved by the accountable role.
      - Every threat of the threat model is addressed by the design.
```

In project X, `review-design` therefore behaves as if it were written:

```yaml
kind: task
id: review-design
after: [write-design, write-threat-model]
exit_criteria:
  - The review report is approved by the accountable role.
  - Every threat of the threat model is addressed by the design.
# other fields inherited unchanged
```

Rules:

- `set` lists the fields to change, with their **complete new value**. Fields
  that are not listed are inherited unchanged.
- A value is replaced, never merged: `after: [write-threat-model]` alone would
  drop the link to `write-design`. To keep an inherited entry, write it again.
  This also holds for maps such as `responsibilities`.
- References in `set` follow the usual rules: inherited elements take the
  alias prefix (`corp:write-design`), elements of the current workspace do
  not.
- `id` and `kind` cannot be overridden. To put a different element in the same
  place, use `replace`.
- `contains` cannot be overridden: the children of an inherited activity
  change only through `add`, `remove` and `replace`, so that there is a single
  way to change the tree.

## Diagnostics

Diagnostics have three levels: `error`, `warning` and `note`. Each one has a
stable code, a source location and a documentation page.

```text
vogon::E0101

  × unresolved reference `quality-manager`
    ╭─[processes/review.yaml:13:16]
 12 │   responsible: [architect, reviewer]
 13 │   accountable: quality-manager
    ·                ───────┬───────
    ·                       ╰── no element `quality-manager` in this workspace
    ╰────
  help: declare a role with this id, or fix the reference
```

### Lint Configuration

Warnings can be configured per code in the manifest: `allow`, `warn` (default)
or `deny`. **Errors can never be downgraded.** `vogon check --deny-warnings`
turns every remaining warning into an error, for CI.

### Diagnostic Codes

Initial list, to be refined during implementation. Every code is covered by at
least one test that triggers it, and documented with an example and its fix
in [`docs/diagnostics`](docs/diagnostics/README.md).

| Code | Description |
|------|-------------|
| E0001 | Manifest missing or invalid. |
| E0002 | Unsupported format version. |
| E0003 | YAML syntax error. |
| E0004 | Unknown field, missing field or wrong type. |
| E0005 | Description file not found. |
| E0006 | Invalid id format. |
| E0101 | Unresolved reference. |
| E0102 | Duplicate id. |
| E0103 | Reference to an element of the wrong kind. |
| E0104 | Task or activity contained by more than one parent. |
| E0105 | Unknown dependency alias. |
| E0106 | Cycle in dependencies. |
| E0201 | Cycle in forward links. |
| E0202 | Forward link between non-sibling elements. |
| E0203 | Feedback or rework link to an element that is not upstream. |
| E0301 | Task without a responsible role. |
| E0302 | Role holding more than one letter on a task. |
| E0303 | `support` used with the RACI model. |
| E0401 | Approved element referencing a draft or review element. |
| E0501 | Tailoring operation targeting an element absent from the base process. |
| E0502 | Removed or replaced element still linked; lists the links to rewire. |
| E0503 | Cycle in `extends`. |
| E0504 | Several operations targeting the same element. |
| W0101 | Library element (role, work product, guidance) never referenced. |
| W0102 | Task or activity not contained by any process. |
| W0201 | Task consuming a work product that no upstream task produces. |
| W0202 | Work product produced but never consumed. |
| W0401 | Reference to a deprecated element. |

## Generated Documentation

`vogon build` checks the workspace first and generates nothing when it has
errors. It then writes the documentation into the output directory, `docs`
in the current directory unless `--output` says otherwise.

The output format is taken, in this order, from `--format` on the command
line, from `build.format` in the manifest, and is `markdown` otherwise.
Markdown (GitHub-Flavored) is the only format today; other formats (HTML,
PDF, DOCX) are meant to be derived from it. In Markdown, the output is:

```text
docs/
├── index.md
├── processes/<id>.md      # tree, flow diagram, responsibility matrix
├── activities/<id>.md
├── tasks/<id>.md
├── roles/<id>.md          # tasks per letter, across every process
├── work-products/<id>.md  # producers and consumers
└── guidance/<id>.md
```

- Every element of the workspace has a page. Elements of dependencies have
  none: a reference to one of them gives its name and its alias-prefixed id.
- Pages link to each other with relative links.
- Flow diagrams are Mermaid code blocks. Activities are drawn as groups of
  their children; forward links are solid arrows, feedback links dotted
  arrows and rework links thick arrows, labelled with their condition.
  Rendering them to images (needed for PDF or DOCX conversion) is left to
  external tools.
- The responsibility matrix is a Markdown table: one row per task, in the
  order of the tree, one column per role, sorted by id.
- Tailored processes are documented **resolved**: the page shows the final
  process, not the operations. The tasks and activities that have no page
  of their own (inherited from a dependency) or whose fields an `override`
  changes in this process are detailed in the page of the process, as they
  apply in it.
- Headings of description files are moved below the heading of the page
  that includes them.
- Generated pages replace existing files; other files of the output
  directory are left untouched, including the pages of elements that no
  longer exist.
- Output is deterministic: elements are sorted by id, children keep the
  order of `contains`, line endings are `\n`, no timestamps.

## Commands

| Command | Description |
|---------|-------------|
| `vogon init [<dir>]` | Create a workspace with a manifest. |
| `vogon check [-c <file>] [--deny-warnings]` | Load, validate and report diagnostics. |
| `vogon build [-c <file>] [-o <dir>] [-f <format>]` | Check, then generate the documentation (`-o`, `--output`, defaults to `docs`; `-f`, `--format`, see [Generated Documentation](#generated-documentation)). |
| `vogon schema` | Print the JSON Schema of element files, for editors. |

Global options: `-q`, `--quiet` logs errors only; `-v`, `--verbose` logs more
(`-v` info, `-vv` debug, `-vvv` trace). Logs go to standard error; the
`RUST_LOG` environment variable, when set, takes precedence over these options.
Diagnostics are not logs: they are always reported.

`-c`, `--config <file>` selects the manifest of the workspace; it defaults to
`vogon.yaml` in the current directory. The `sources` patterns are relative to
the directory of the manifest.

Exit codes: `0` success, `1` the workspace has errors, `2` usage or I/O error.

## Out of Scope for 0.1

- Execution of processes, by humans or agents.
- HTML, PDF and DOCX output (derive them from the Markdown).
- Git dependencies with a lock file (use submodules and path dependencies).
- Traceability to standards (ASPICE, ISO 9001, ISO 26262…); `tags` are
  reserved for it.
- Multilingual content.
- Configurable statuses, guidance types and link types.
- A formatter (`vogon fmt`).
- Reusing one task in several places (method content vs. process usage).

## Contributing

Contributions are welcome! Please read the [Contributing Guide](CONTRIBUTING.md)
for details on how to submit pull requests, coding standards, and development
setup.

## Security

Please do not report security vulnerabilities through public issues. Read the
[Security Policy](SECURITY.md) to report them privately and to learn which
versions receive fixes.

## License

This project is licensed under the Apache 2.0 License - see the
[LICENSE](LICENSE) file for details.
