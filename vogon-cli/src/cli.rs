//! Command line of `vogon`: arguments, commands and their output.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use miette::{GraphicalReportHandler, GraphicalTheme};
use vogon_core::{CheckOptions, diagnostic};

/// Process-as-code: check your processes and generate their documentation.
#[derive(Debug, Parser)]
#[command(name = "vogon", version, arg_required_else_help = true)]
struct Cli {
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
    /// Load and validate the workspace of the current directory.
    Check {
        /// Report every warning as an error.
        #[arg(long)]
        deny_warnings: bool,
    },
    /// Print the JSON Schema of element files, for editors.
    Schema,
}

/// The workspace has errors.
const EXIT_ERRORS: u8 = 1;
/// Usage or I/O error.
const EXIT_FAILURE: u8 = 2;

/// Parses the command line and runs the command.
pub fn run() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Init { dir } => init(&dir),
        Command::Check { deny_warnings } => check(deny_warnings),
        Command::Schema => schema(),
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

fn check(deny_warnings: bool) -> ExitCode {
    let root = match std::env::current_dir() {
        Ok(root) => root,
        Err(e) => {
            eprintln!("error: cannot read the current directory: {e}");
            return ExitCode::from(EXIT_FAILURE);
        }
    };
    let loaded = match vogon_core::check(&root, CheckOptions { deny_warnings }) {
        Ok(loaded) => loaded,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(EXIT_FAILURE);
        }
    };
    eprint!(
        "{}",
        diagnostic::render(&loaded.diagnostics, &loaded.sources, &report_handler())
    );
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
