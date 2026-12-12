//! The command line's shape: how arguments parse, and that every command
//! explains itself the same way.

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser};

use super::{Cli, Command};

fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("cac").chain(args.iter().copied()))
}

fn error_kind(args: &[&str]) -> ErrorKind {
    match parse(args) {
        Ok(_) => panic!("`cac {}` parsed", args.join(" ")),
        Err(error) => error.kind(),
    }
}

/// Every command below `command`, with its full name.
fn commands(command: &clap::Command, prefix: &str, out: &mut Vec<(String, clap::Command)>) {
    for sub in command.get_subcommands() {
        let name = format!("{prefix} {}", sub.get_name()).trim().to_owned();
        out.push((name.clone(), sub.clone()));
        commands(sub, &name, out);
    }
}

fn all_commands() -> Vec<(String, clap::Command)> {
    let mut out = Vec::new();
    commands(&Cli::command(), "", &mut out);
    out
}

#[test]
fn the_definition_is_consistent() {
    Cli::command().debug_assert();
}

#[test]
fn every_command_has_a_summary_and_examples() {
    for (name, command) in all_commands() {
        assert!(
            command
                .get_about()
                .is_some_and(|about| !about.to_string().is_empty()),
            "`cac {name}` has no summary"
        );
        if command.get_subcommands().next().is_none() {
            let after = command
                .get_after_help()
                .map(ToString::to_string)
                .unwrap_or_default();
            assert!(
                after.contains("Examples:\n  cac "),
                "`cac {name}` has no examples"
            );
        }
    }
}

#[test]
fn every_argument_says_what_it_takes() {
    for (name, command) in all_commands() {
        for argument in command.get_arguments() {
            if argument.is_hide_set() || matches!(argument.get_id().as_str(), "help" | "version") {
                continue;
            }
            assert!(
                argument
                    .get_help()
                    .is_some_and(|help| !help.to_string().is_empty()),
                "`cac {name}` argument `{}` has no help",
                argument.get_id()
            );
        }
    }
}

#[test]
fn examples_name_real_commands() {
    let names: Vec<String> = all_commands().into_iter().map(|(name, _)| name).collect();
    for (name, command) in all_commands() {
        let after = command
            .get_after_help()
            .map(ToString::to_string)
            .unwrap_or_default();
        for example in after
            .lines()
            .filter_map(|line| line.trim().strip_prefix("cac "))
        {
            let words: Vec<&str> = example.split_whitespace().collect();
            let known = names.iter().any(|candidate| {
                let parts: Vec<&str> = candidate.split(' ').collect();
                words.starts_with(&parts)
            });
            assert!(
                known,
                "`cac {name}` shows `cac {example}`, which is not a command"
            );
        }
    }
}

#[test]
fn version_flags_and_the_init_alias_parse() {
    assert_eq!(error_kind(&["-V"]), ErrorKind::DisplayVersion);
    assert_eq!(error_kind(&["--version"]), ErrorKind::DisplayVersion);
    assert_eq!(error_kind(&["-v"]), ErrorKind::DisplayVersion);
    assert!(matches!(parse(&["init"]).unwrap().command, Command::New(_)));
    assert!(matches!(
        parse(&["new", "cv"]).unwrap().command,
        Command::New(_)
    ));
}

#[test]
fn a_mistyped_command_is_rejected_with_a_suggestion() {
    let error = parse(&["bild"]).err().expect("`cac bild` parsed");
    assert_eq!(error.kind(), ErrorKind::InvalidSubcommand);
    assert!(error.to_string().contains("build"), "{error}");
    assert_eq!(
        error_kind(&[]),
        ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    );
}

#[test]
fn build_parses_its_cv_and_conflicting_choices() {
    let Command::Build(args) = parse(&["build", "backend/senior", "-o", "out"])
        .unwrap()
        .command
    else {
        panic!("not build");
    };
    assert_eq!(
        args.input.as_deref(),
        Some(std::path::Path::new("backend/senior"))
    );
    assert_eq!(args.output.as_deref(), Some(std::path::Path::new("out")));
    assert!(parse(&["build", "--all", "--format", "pdf,html", "--tags", "a,b"]).is_ok());
    assert_eq!(
        error_kind(&["build", "--all", "backend"]),
        ErrorKind::ArgumentConflict
    );
    assert_eq!(
        error_kind(&["build", "--format", "docx"]),
        ErrorKind::InvalidValue
    );
}

#[test]
fn dev_takes_the_build_options() {
    assert!(matches!(parse(&["dev"]).unwrap().command, Command::Dev(_)));
    assert!(matches!(
        parse(&["dev", "backend", "--format", "pdf,html", "--tags", "go"])
            .unwrap()
            .command,
        Command::Dev(_)
    ));
    assert_eq!(
        error_kind(&["dev", "--all", "backend"]),
        ErrorKind::ArgumentConflict
    );
}

#[test]
fn set_needs_a_value_or_unset_but_not_both() {
    assert!(matches!(
        parse(&["set", "theme", "classic"]).unwrap().command,
        Command::Set(_)
    ));
    assert!(matches!(
        parse(&["set", "theme", "--unset"]).unwrap().command,
        Command::Set(_)
    ));
    assert_eq!(
        error_kind(&["set", "theme"]),
        ErrorKind::MissingRequiredArgument
    );
    assert_eq!(
        error_kind(&["set", "theme", "classic", "--unset"]),
        ErrorKind::ArgumentConflict
    );
    assert_eq!(error_kind(&["set"]), ErrorKind::MissingRequiredArgument);
    assert!(matches!(parse(&["get"]).unwrap().command, Command::Get(_)));
}

#[test]
fn split_and_variants_parse() {
    assert!(matches!(
        parse(&["split", "experience", "projects", "--dry-run"])
            .unwrap()
            .command,
        Command::Split(_)
    ));
    assert!(matches!(
        parse(&["variants"]).unwrap().command,
        Command::Variants(_)
    ));
    assert_eq!(
        error_kind(&["variants", "extra"]),
        ErrorKind::UnknownArgument
    );
    assert_eq!(error_kind(&["doctor", "--fix"]), ErrorKind::UnknownArgument);
}

#[test]
fn theme_commands_need_a_theme_name() {
    assert!(matches!(
        parse(&["theme", "use", "classic-blue"]).unwrap().command,
        Command::Theme(_)
    ));
    assert_eq!(
        error_kind(&["theme", "use"]),
        ErrorKind::MissingRequiredArgument
    );
    assert_eq!(
        error_kind(&["theme", "install"]),
        ErrorKind::MissingRequiredArgument
    );
    assert_eq!(
        error_kind(&["theme", "frobnicate"]),
        ErrorKind::InvalidSubcommand
    );
}
