//! Command line of `vogon`: arguments, commands and their output.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use miette::{GraphicalReportHandler, GraphicalTheme};
use vogon_core::{CheckOptions, Loaded, MANIFEST, diagnostic};

use crate::logging::{self, Verbosity};

/// Process-as-code: check your processes and generate their documentation.
#[derive(Debug, Parser)]
#[command(name = "vogon", version, arg_required_else_help = true)]
struct Cli {
    /// Log errors only.
    #[arg(short, long, global = true, conflicts_with = "verbose")]
    quiet: bool,
    /// Log more (-v info, -vv debug, -vvv trace). `RUST_LOG` takes precedence.
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    verbose: u8,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Create a workspace with a manifest.
    Init {
        /// Directory of the workspace, created if needed.
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Load and validate a workspace.
    Check {
        /// Manifest of the workspace.
        #[arg(short, long, value_name = "FILE", default_value = MANIFEST)]
        config: PathBuf,
        /// Report every warning as an error.
        #[arg(long)]
        deny_warnings: bool,
    },
    /// Print the JSON Schema of element files, for editors.
    Schema,
    /// Check a workspace, then generate its Markdown documentation.
    Build {
        /// Manifest of the workspace.
        #[arg(short, long, value_name = "FILE", default_value = MANIFEST)]
        config: PathBuf,
        /// Directory of the documentation, created if needed. Generated
        /// pages replace existing files; other files are left untouched.
        #[arg(short, long, value_name = "DIR", default_value = "docs")]
        output: PathBuf,
    },
}

/// The workspace has errors.
const EXIT_ERRORS: u8 = 1;
/// Usage or I/O error.
const EXIT_FAILURE: u8 = 2;

/// Parses the command line and runs the command.
pub fn run() -> ExitCode {
    let cli = Cli::parse();
    if let Err(e) = logging::init(Verbosity::from_flags(cli.quiet, cli.verbose)) {
        eprintln!("error: cannot set up logging: {e}");
        return ExitCode::from(EXIT_FAILURE);
    }
    match cli.command {
        Command::Init { dir } => init(&dir),
        Command::Check {
            config,
            deny_warnings,
        } => check(&config, deny_warnings),
        Command::Schema => schema(),
        Command::Build { config, output } => build(&config, &output),
    }
}

fn init(dir: &Path) -> ExitCode {
    match vogon_core::init(dir) {
        Ok(path) => {
            eprintln!("created `{}`", path.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(EXIT_FAILURE)
        }
    }
}

/// Checks the workspace and renders its diagnostics on standard error.
/// Returns the exit code when the workspace cannot be read.
fn load(config: &Path, options: CheckOptions) -> Result<Loaded, ExitCode> {
    let loaded = vogon_core::check(config, options).map_err(|e| {
        eprintln!("error: {e}");
        ExitCode::from(EXIT_FAILURE)
    })?;
    eprint!(
        "{}",
        diagnostic::render(&loaded.diagnostics, &loaded.sources, &report_handler())
    );
    Ok(loaded)
}

fn check(config: &Path, deny_warnings: bool) -> ExitCode {
    let loaded = match load(config, CheckOptions { deny_warnings }) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    let (errors, warnings) = diagnostic::count(&loaded.diagnostics);
    match &loaded.workspace {
        Some(workspace) => eprintln!(
            "checked `{}`: {}, {}",
            workspace.manifest.name,
            plural(workspace.elements.len(), "element"),
            plural(warnings, "warning")
        ),
        None => eprintln!(
            "check failed: {}, {}",
            plural(errors, "error"),
            plural(warnings, "warning")
        ),
    }
    if errors > 0 {
        ExitCode::from(EXIT_ERRORS)
    } else {
        ExitCode::SUCCESS
    }
}

fn build(config: &Path, output: &Path) -> ExitCode {
    let loaded = match load(config, CheckOptions::default()) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    let (errors, warnings) = diagnostic::count(&loaded.diagnostics);
    let Some(workspace) = &loaded.workspace else {
        eprintln!(
            "build failed: {}, {}; nothing generated",
            plural(errors, "error"),
            plural(warnings, "warning")
        );
        return ExitCode::from(EXIT_ERRORS);
    };
    let documentation = match vogon_core::generate(workspace) {
        Ok(documentation) => documentation,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(EXIT_FAILURE);
        }
    };
    if let Err((path, e)) = documentation.write(output) {
        eprintln!("error: cannot write `{}`: {e}", path.display());
        return ExitCode::from(EXIT_FAILURE);
    }
    eprintln!(
        "built `{}`: {} in `{}`, {}",
        workspace.manifest.name,
        plural(documentation.pages().count(), "page"),
        output.display(),
        plural(warnings, "warning")
    );
    ExitCode::SUCCESS
}

fn schema() -> ExitCode {
    match serde_json::to_string_pretty(&vogon_core::element_schema()) {
        Ok(schema) => {
            println!("{schema}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(EXIT_FAILURE)
        }
    }
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

/// Colors only on a terminal, and never when `NO_COLOR` is set.
fn report_handler() -> GraphicalReportHandler {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    let theme = if std::io::stderr().is_terminal() && !no_color {
        GraphicalTheme::unicode()
    } else {
        GraphicalTheme::unicode_nocolor()
    };
    GraphicalReportHandler::new_themed(theme).with_links(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn plural_agrees_with_the_count() {
        assert_eq!(plural(0, "error"), "0 errors");
        assert_eq!(plural(1, "error"), "1 error");
        assert_eq!(plural(2, "warning"), "2 warnings");
    }
}
