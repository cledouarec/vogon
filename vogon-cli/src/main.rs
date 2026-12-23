//! `vogon`: command-line interface of Vogon, a process-as-code tool.

use clap::Parser;

/// Process-as-code: check your processes and generate their documentation.
#[derive(Debug, Parser)]
#[command(name = "vogon", version)]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
