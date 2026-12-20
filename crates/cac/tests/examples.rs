//! Every project in `docs/examples/` builds and passes `cac check`, and the
//! examples README lists each one (release rule F6).

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use tempfile::tempdir;

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/examples")
}

/// Every example folder, sorted by name.
fn examples() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = fs::read_dir(examples_dir())
        .expect("docs/examples exists")
        .map(|entry| entry.expect("readable entry").path())
        .filter(|path| path.is_dir())
        .collect();
    folders.sort();
    folders
}

/// Copy `from` into `to`, leaving out `dist/` so a build writes fresh files.
fn copy_project(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            if entry.file_name() != "dist" {
                copy_project(&entry.path(), &target);
            }
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn every_example_is_a_project_listed_in_the_readme() {
    let readme = fs::read_to_string(examples_dir().join("README.md")).unwrap();
    assert!(
        !readme.contains("To be added"),
        "the examples README lists an example that does not exist yet"
    );
    for example in examples() {
        let name = name(&example);
        assert!(
            example.join(".cac/settings.json").is_file(),
            "{name} has no .cac/settings.json"
        );
        assert!(
            readme.contains(&format!("]({name}/)")),
            "the examples README does not list {name}"
        );
    }
}

#[test]
fn every_example_checks_and_builds() {
    for example in examples() {
        let name = name(&example);
        let directory = tempdir().unwrap();
        let project = directory.path().join(&name);
        copy_project(&example, &project);

        let check = Command::cargo_bin("cac")
            .unwrap()
            .current_dir(&project)
            .arg("check")
            .output()
            .unwrap();
        let output = format!(
            "{}{}",
            String::from_utf8_lossy(&check.stdout),
            String::from_utf8_lossy(&check.stderr)
        );
        assert!(check.status.success(), "{name}: cac check failed\n{output}");
        assert!(
            !output.contains("error"),
            "{name}: cac check reported an error\n{output}"
        );

        let build = Command::cargo_bin("cac")
            .unwrap()
            .current_dir(&project)
            .args(["build", "--format", "pdf,html"])
            .output()
            .unwrap();
        assert!(
            build.status.success(),
            "{name}: cac build failed\n{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let built = fs::read_dir(project.join("dist"))
            .unwrap_or_else(|_| panic!("{name}: cac build wrote no dist/"))
            .count();
        assert!(
            built >= 2,
            "{name}: expected a PDF and an HTML file in dist/"
        );
    }
}
