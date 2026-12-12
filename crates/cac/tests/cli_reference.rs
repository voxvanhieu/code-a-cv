//! docs/reference/cli.md is every command's `--help`, so the reference
//! can never drift from the binary. Regenerate it deliberately:
//!
//! ```sh
//! CAC_WRITE_CLI_REFERENCE=1 cargo test -p cac --test cli_reference
//! ```

use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;

/// The help text `cac ARGS --help` prints.
fn help(args: &[&str]) -> String {
    let output = Command::cargo_bin("cac")
        .unwrap()
        .args(args)
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success(), "cac {args:?} --help failed");
    // Windows names the binary cac.exe; the reference spells cac.
    String::from_utf8(output.stdout)
        .unwrap()
        .replace("cac.exe", "cac")
}

/// The subcommands a help screen lists under `Commands:`, without `help`.
fn subcommands(help: &str) -> Vec<String> {
    help.lines()
        .skip_while(|line| *line != "Commands:")
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| *name != "help")
        .map(str::to_owned)
        .collect()
}

/// Every command, depth first, with its help.
fn walk(path: Vec<String>, out: &mut Vec<(Vec<String>, String)>) {
    let args: Vec<&str> = path.iter().map(String::as_str).collect();
    let text = help(&args);
    let children = subcommands(&text);
    out.push((path.clone(), text));
    for child in children {
        let mut next = path.clone();
        next.push(child);
        walk(next, out);
    }
}

fn reference() -> String {
    let mut commands = Vec::new();
    walk(Vec::new(), &mut commands);
    let mut markdown = String::from(
        "# Command-line reference\n\n\
         Every `cac` command and option, as `cac COMMAND --help` prints it. \
         Generated from the binary by `crates/cac/tests/cli_reference.rs`; do not \
         edit by hand.\n\n\
         ```sh\n\
         CAC_WRITE_CLI_REFERENCE=1 cargo test -p cac --test cli_reference\n\
         ```\n\n\
         regenerates it.\n\n\
         Commands print results on standard output and notes, warnings and errors \
         on standard error. A command that fails exits with status 1; a usage \
         mistake exits with status 2.\n",
    );
    for (path, text) in commands {
        let name = if path.is_empty() {
            "cac".to_owned()
        } else {
            format!("cac {}", path.join(" "))
        };
        markdown.push_str(&format!(
            "\n## `{name}`\n\n```text\n{}\n```\n",
            text.trim_end()
        ));
    }
    markdown
}

#[test]
fn the_cli_reference_is_every_commands_help() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/cli.md");
    let generated = reference();
    if std::env::var("CAC_WRITE_CLI_REFERENCE").as_deref() == Ok("1") {
        fs::write(&path, &generated).unwrap();
        return;
    }
    let committed = fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        committed == generated,
        "docs/reference/cli.md does not match `cac --help`; regenerate it with \
         CAC_WRITE_CLI_REFERENCE=1 cargo test -p cac --test cli_reference"
    );
}

#[test]
fn the_reference_covers_every_command_the_help_lists() {
    let mut commands = Vec::new();
    walk(Vec::new(), &mut commands);
    let names: Vec<String> = commands.iter().map(|(path, _)| path.join(" ")).collect();
    for expected in [
        "new",
        "build",
        "check",
        "convert",
        "theme init",
        "theme test",
    ] {
        assert!(
            names.iter().any(|name| name == expected),
            "the walk found `cac {expected}`: {names:?}"
        );
    }
}
