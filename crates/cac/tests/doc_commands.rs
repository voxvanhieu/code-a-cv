//! Every `cac` command in a shell block of README.md and docs/authoring/
//! runs as shown (release rule U6). Each page is read like a reader would:
//! its blocks run in order in one sample project, following `cd` lines.

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use tempfile::tempdir;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The pages whose shell blocks are checked.
fn pages() -> Vec<PathBuf> {
    let mut pages = vec![repo().join("README.md")];
    let mut authoring: Vec<PathBuf> = fs::read_dir(repo().join("docs/authoring"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
        .collect();
    authoring.sort();
    pages.extend(authoring);
    pages
}

/// The lines of each ```sh / ```console block that mentions `cac`, with
/// `$ ` prompts and trailing `# comments` removed. Console output lines
/// (no prompt) are dropped.
fn blocks(page: &str) -> Vec<Vec<String>> {
    let mut blocks = Vec::new();
    let mut current: Option<(bool, Vec<String>)> = None;
    for line in page.lines() {
        let trimmed = line.trim();
        match &mut current {
            None => {
                if let Some(info) = trimmed.strip_prefix("```") {
                    let console = info == "console";
                    if matches!(info, "sh" | "bash" | "shell" | "console") {
                        current = Some((console, Vec::new()));
                    }
                }
            }
            Some((console, lines)) => {
                if trimmed == "```" {
                    let (_, lines) = current.take().unwrap();
                    if lines.iter().any(|line| is_cac(line)) {
                        blocks.push(lines);
                    }
                    continue;
                }
                let command = if *console {
                    match trimmed.strip_prefix("$ ") {
                        Some(command) => command,
                        None => continue,
                    }
                } else {
                    trimmed
                };
                let command = command.split(" #").next().unwrap().trim();
                if !command.is_empty() {
                    lines.push(command.to_owned());
                }
            }
        }
    }
    blocks
}

fn is_cac(line: &str) -> bool {
    line.starts_with("cac ") || line.contains("| cac ")
}

/// A project with the files the pages name: the starter `cv.md`, the same
/// CV as `cv.json`, `cv.yaml` and `cv.toml`, a JSON Resume `resume.json`,
/// and the variants `backend` and `backend/senior`.
fn sample_project(root: &Path, home: &Path) {
    cac(root, home).args(["new", "."]).assert().success();
    let examples = repo().join("docs/examples");
    for file in ["cv.json", "cv.yaml", "cv.toml"] {
        fs::copy(
            examples.join("structured-formats").join(file),
            root.join(file),
        )
        .unwrap();
    }
    fs::copy(
        examples.join("json-resume-import/resume.json"),
        root.join("resume.json"),
    )
    .unwrap();
    fs::create_dir_all(root.join("backend/senior")).unwrap();
    fs::write(
        root.join("backend/cv.md"),
        "---\nheadline: Backend engineer\n---\n",
    )
    .unwrap();
    fs::write(
        root.join("backend/senior/cv.md"),
        "---\nheadline: Senior backend engineer\n---\n",
    )
    .unwrap();
}

/// The repository's themes folder as a file URL, the registry the theme
/// commands read instead of the network.
fn registry() -> String {
    let root = repo().join("themes").canonicalize().unwrap();
    let mut root = root.to_string_lossy().replace('\\', "/");
    if let Some(stripped) = root.strip_prefix("//?/") {
        root = stripped.to_string();
    }
    if root.starts_with('/') {
        format!("file://{root}")
    } else {
        format!("file:///{root}")
    }
}

fn cac(cwd: &Path, home: &Path) -> Command {
    let mut command = Command::cargo_bin("cac").unwrap();
    command
        .current_dir(cwd)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("CAC_THEME_REGISTRY", registry());
    command
}

/// Split a command line into words; the pages use no quotes.
fn words(line: &str) -> Vec<String> {
    assert!(
        !line.contains('"') && !line.contains('\''),
        "quoted arguments are not supported: {line}"
    );
    line.split_whitespace().map(str::to_owned).collect()
}

fn run_line(line: &str, cwd: &mut PathBuf, home: &Path, page: &str) {
    if let Some(rest) = line.strip_prefix("mkdir ") {
        let (folder, then) = rest.split_once(" && ").unwrap_or((rest, ""));
        fs::create_dir_all(cwd.join(folder.trim())).unwrap();
        if !then.is_empty() {
            run_line(then.trim(), cwd, home, page);
        }
    } else if let Some(folder) = line.strip_prefix("cd ") {
        let next = cwd.join(folder.trim());
        assert!(next.is_dir(), "{page}: `{line}`: no such folder");
        *cwd = next;
    } else if let Some((input, command)) = line.split_once(" | ") {
        let file = input
            .strip_prefix("cat ")
            .expect("only `cat FILE | cac` pipes");
        let args = words(command);
        assert_eq!(args[0], "cac");
        let stdin = fs::read(cwd.join(file.trim())).unwrap();
        let output = cac(cwd, home)
            .args(&args[1..])
            .write_stdin(stdin)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{page}: `{line}` failed\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    } else {
        let args = words(line);
        assert_eq!(args[0], "cac", "{page}: unsupported line `{line}`");
        // `cac theme init` with no name asks for the theme name, author and
        // author URL; answer the prompts the way the page tells readers to.
        let answers = if args[1..] == ["theme", "init"] {
            "my-theme\nAda Lovelace\n\n"
        } else {
            ""
        };
        let output = cac(cwd, home)
            .args(&args[1..])
            .write_stdin(answers)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{page}: `{line}` failed\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn every_documented_cac_command_runs_as_shown() {
    let mut ran = 0;
    for page in pages() {
        let name = page
            .strip_prefix(repo())
            .unwrap_or(&page)
            .display()
            .to_string();
        let blocks = blocks(&fs::read_to_string(&page).unwrap());
        if blocks.is_empty() {
            continue;
        }
        let directory = tempdir().unwrap();
        let home = directory.path().join("home");
        let root = directory.path().join("project");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&root).unwrap();
        sample_project(&root, &home);
        let mut cwd = root.clone();
        for block in blocks {
            for line in block {
                run_line(&line, &mut cwd, &home, &name);
                ran += 1;
            }
        }
    }
    assert!(ran > 30, "only {ran} documented commands were found");
}
