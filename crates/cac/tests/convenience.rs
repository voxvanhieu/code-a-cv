//! `cac dev`, `cac doctor`, `cac get` and `cac set`.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use assert_cmd::Command;
use tempfile::tempdir;

const SETTINGS: &str = "{\n  \"$schema\": \"settings.schema.json\",\n  \"theme\": \"classic\"\n}\n";
const CV: &str = "# Ada Lovelace\nEmail: ada@example.com\n\n## Skills\n\n- Rust, Go\n";

fn project() -> tempfile::TempDir {
    let directory = tempdir().unwrap();
    fs::create_dir_all(directory.path().join(".cac")).unwrap();
    fs::write(
        directory.path().join(".cac").join("settings.json"),
        SETTINGS,
    )
    .unwrap();
    fs::write(directory.path().join("cv.md"), CV).unwrap();
    directory
}

fn cac(root: &Path) -> Command {
    let mut command = Command::cargo_bin("cac").unwrap();
    command.current_dir(root);
    command
}

fn settings(root: &Path) -> String {
    fs::read_to_string(root.join(".cac").join("settings.json")).unwrap()
}

#[test]
fn set_and_get_change_settings_by_key_and_check_them() {
    let project = project();
    let root = project.path();
    cac(root)
        .args(["get", "theme"])
        .assert()
        .success()
        .stdout("classic\n");
    cac(root)
        .args(["set", "style.page.paper", "us-letter"])
        .assert()
        .success()
        .stdout(predicates::str::ends_with("settings.json\n"));
    cac(root).args(["set", "naming", "2024"]).assert().success();
    assert_eq!(
        settings(root),
        "{\n  \"$schema\": \"settings.schema.json\",\n  \"naming\": \"2024\",\n  \"theme\": \"classic\",\n  \"style\": {\n    \"page\": {\n      \"paper\": \"us-letter\"\n    }\n  }\n}\n"
    );
    cac(root)
        .args(["get", "style.page"])
        .assert()
        .success()
        .stdout("{\n  \"paper\": \"us-letter\"\n}\n");
    cac(root)
        .args(["set", "style.page.paper", "a5"])
        .assert()
        .failure()
        .stderr(predicates::str::starts_with(
            "error: cannot set `style.page.paper`:",
        ))
        .stderr(predicates::str::contains("a5"));
    cac(root)
        .args(["set", "colour", "red"])
        .assert()
        .failure()
        .stderr(
            "error: `colour` is not a setting; the settings are listed in .cac/settings.schema.json, which `cac schema` writes\n",
        );
    cac(root)
        .args(["get", "style.page.papr"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "`style.page.papr` is not a setting",
        ));
    cac(root)
        .args(["get", "document_date"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "`document_date` is not set in .cac/settings.json; its default applies",
        ));
    cac(root)
        .args(["set", "style.colors.accent", "#123456"])
        .assert()
        .success();
    cac(root)
        .args(["get", "style.colors.accent"])
        .assert()
        .success()
        .stdout("#123456\n");
    cac(root)
        .args(["set", "style.colors", "--unset"])
        .assert()
        .success();
    cac(root)
        .args(["set", "naming", "--unset"])
        .assert()
        .success();
    cac(root)
        .args(["set", "style.page.paper", "--unset"])
        .assert()
        .success();
    assert_eq!(settings(root), SETTINGS);
    cac(root)
        .args(["get", "naming"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("`naming` is not set in"));
}

#[test]
fn doctor_reports_each_part_of_the_project() {
    let project = project();
    let root = project.path();
    fs::create_dir_all(root.join("backend")).unwrap();
    fs::write(
        root.join("backend").join("skills.md"),
        "## Skills\n\n- Rust\n",
    )
    .unwrap();
    let output = cac(root).arg("doctor").output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap().replace('\\', "/");
    assert!(output.status.success(), "{stdout}");
    assert!(
        stdout.contains("ok    settings: .cac/settings.json\n"),
        "{stdout}"
    );
    assert!(stdout.contains("warn  editor schema: .cac/settings.schema.json is missing or out of date; `cac schema` refreshes it\n"));
    assert!(stdout.contains("ok    CV: cv.md, 1 section\n"));
    assert!(stdout.contains("ok    variants: backend\n"));
    assert!(stdout.contains("ok    theme: classic (embedded)\n"));
    assert!(stdout.ends_with("PASS\n"));

    fs::write(root.join("backend").join("skills.md"), "no heading\n").unwrap();
    cac(root)
        .args(["set", "theme", "missing-theme"])
        .assert()
        .success();
    let output = cac(root).arg("doctor").output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap().replace('\\', "/");
    assert!(!output.status.success());
    assert!(stdout.contains("fail  variant backend: backend/skills.md:1: a section file starts with its `## ` heading"), "{stdout}");
    assert!(stdout.contains("fail  theme: "), "{stdout}");
    assert!(stdout.ends_with("FAIL\n"));

    let empty = tempdir().unwrap();
    cac(empty.path())
        .arg("doctor")
        .assert()
        .failure()
        .stdout(predicates::str::contains("fail  project: no `.cac/settings.json` here or in a parent folder; run `cac new` to start a CV project\nFAIL\n"));
}

#[test]
fn dev_rebuilds_when_a_project_file_changes() {
    let project = project();
    let root = project.path();
    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("cac"))
        .args(["dev", "--format", "html", "--max-builds", "2"])
        .current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let html = root.join("dist").join("cv.html");
    let deadline = Instant::now() + Duration::from_secs(60);
    while !html.is_file() {
        assert!(Instant::now() < deadline, "the first build never finished");
        std::thread::sleep(Duration::from_millis(100));
    }
    // Let the watcher take its first look before the change.
    std::thread::sleep(Duration::from_secs(1));
    fs::write(root.join("cv.md"), format!("{CV}- TypeScript\n")).unwrap();
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("dev did not rebuild after the change");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let mut stdout = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut stdout)
        .unwrap();
    let stdout = stdout.replace('\\', "/");
    assert_eq!(
        stdout,
        "CREATED .cac/settings.schema.json\nBUILT dist/cv.html\nWATCHING the project for changes; press Ctrl-C to stop\nCHANGED cv.md\nBUILT dist/cv.html\n"
    );
    assert!(fs::read_to_string(&html).unwrap().contains("TypeScript"));
    cac(root)
        .args(["dev", "-o", "-"])
        .assert()
        .failure()
        .stderr("error: `cac dev` writes files on every change; leave out `-o -`\n");
}
