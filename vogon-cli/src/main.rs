//! `vogon`: command-line interface of Vogon, a process-as-code tool.

mod cli;

use std::process::ExitCode;

fn main() -> ExitCode {
    cli::run()
}
