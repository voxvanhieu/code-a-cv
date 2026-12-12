mod cli;
mod commands;
mod error;
mod folder;
mod project;
mod source;

use std::process::ExitCode;

use clap::Parser;

use cli::Cli;

fn main() -> ExitCode {
    match Cli::parse().run() {
        Ok(()) => ExitCode::SUCCESS,
        // A failed check has already printed its diagnostics and FAIL.
        Err(error::Error::CheckFailed) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
