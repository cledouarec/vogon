# Contributing to Vogon

Contributions are welcome! Please feel free to submit a Pull Request.

## Table of Contents

<details>
<summary>Expand contents</summary>

- [Development](#development)
  - [Prerequisites](#prerequisites)
  - [Building](#building)
  - [Project Structure](#project-structure)
- [How to Contribute](#how-to-contribute)
  - [Commit Convention](#commit-convention)
  - [Tests](#tests)
- [Code of Conduct](#code-of-conduct)

</details>

## Development

### Prerequisites

- Rust 1.100.1+ (2024 edition), with `rustfmt` and `clippy`

Alternatively, [mise](https://mise.jdx.dev/) installs the pinned toolchain
declared in `mise.toml`:

```bash
mise install
```

### Building

```bash
# Debug build
cargo build

# Release build
cargo build --release

# Run tests
cargo test --workspace

# Run clippy
cargo clippy --workspace --all-targets -- -D warnings

# Check formatting
cargo fmt --all -- --check
```

### Project Structure

```
vogon-core/      # Library crate (all the logic)
├── src/
└── tests/       # Fixture workspaces and inline snapshot tests of the diagnostics

vogon-cli/       # Binary crate (`vogon` command-line interface only)
├── src/
└── tests/       # End-to-end tests of the binary
```

## How to Contribute

1. Fork the repository
2. Create your feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes using [Conventional Commits](https://www.conventionalcommits.org/) format
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

### Commit Convention

We use [Conventional Commits](https://www.conventionalcommits.org/) format:

| Prefix | Description |
|--------|-------------|
| `feat:` | New features |
| `fix:` | Bug fixes |
| `docs:` | Documentation changes |
| `refactor:` | Code refactoring |
| `test:` | Test additions |
| `build:` | Build system and dependencies |
| `style:` | Code style and formatting |
| `ci:` | CI/CD configuration changes |

The changelog and the releases are generated from these prefixes by
[release-plz](https://release-plz.dev/).

### Tests

- Every bug fix comes with a test that fails without the fix.
- Every diagnostic code is covered by at least one test that triggers it.
- Do not weaken a test or silence a warning to make the CI pass.

Diagnostics are tested with inline [insta](https://insta.rs/) snapshots in
`vogon-core/tests/fixtures.rs`, on fixture workspaces in
`vogon-core/tests/fixtures/`, one fixture per diagnostic code at least. The
expected output is written in the test itself; no snapshot file is stored.
After a change to a diagnostic, review the new output before accepting it:

```bash
cargo install cargo-insta
cargo insta test --review
```

## Code of Conduct

Please read our [Code of Conduct](CODE_OF_CONDUCT.md) before participating in this project.
