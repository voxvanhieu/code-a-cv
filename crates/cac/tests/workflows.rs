//! End to end: run `cac` on a fresh project the way a person would, from
//! `cac new` to the files in dist/.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use assert_cmd::Command;
use serde_json::Value;
use tempfile::tempdir;

fn cac(root: &Path) -> Command {
    let mut command = Command::cargo_bin("cac").unwrap();
    command.current_dir(root);
    command
}

/// Run `cac args` in `root`, expect success, and give back its stdout with
/// `/` for path separators.
fn run(root: &Path, args: &[&str]) -> String {
    let output = cac(root).args(args).output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap().replace('\\', "/");
    assert!(
        output.status.success(),
        "cac {args:?} failed:\n{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout
}

fn write(root: &Path, path: &str, text: &str) {
    let mut target = root.to_path_buf();
    for part in path.split('/') {
        target.push(part);
    }
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(target, text).unwrap();
}

fn read(root: &Path, path: &str) -> String {
    let mut target = root.to_path_buf();
    for part in path.split('/') {
        target.push(part);
    }
    fs::read_to_string(target).unwrap()
}

fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A project made by `cac new`.
fn new_project() -> tempfile::TempDir {
    let directory = tempdir().unwrap();
    run(directory.path(), &["new"]);
    directory
}

/// The parsed CV that `cac check --explain` prints for `args`.
fn explain(root: &Path, args: &[&str]) -> Value {
    let mut all = vec!["check"];
    all.extend_from_slice(args);
    all.push("--explain");
    let stdout = run(root, &all);
    let json = stdout.trim_end().rsplit_once('\n').unwrap().0;
    serde_json::from_str(json).unwrap()
}

fn section_ids(cv: &Value) -> Vec<String> {
    cv["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|section| section["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_new_project_passes_doctor_and_builds_a_pdf_and_a_page() {
    let project = new_project();
    let root = project.path();
    assert!(root.join("cv.md").is_file());
    assert!(root.join(".cac").join("settings.json").is_file());
    assert!(root.join(".cac").join("settings.schema.json").is_file());

    let doctor = run(root, &["doctor"]);
    assert!(
        doctor.contains("ok    settings: .cac/settings.json"),
        "{doctor}"
    );
    assert!(
        doctor.contains("ok    theme: classic (embedded)"),
        "{doctor}"
    );
    assert!(doctor.ends_with("PASS\n"), "{doctor}");
    assert!(run(root, &["check"]).ends_with("PASS\n"));

    let built = run(root, &["build", "--format", "pdf,html"]);
    assert_eq!(
        built,
        "THEME classic (embedded)\nBUILT dist/cv.pdf\nBUILT dist/cv.html\n"
    );
    let pdf = fs::read(root.join("dist").join("cv.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    let name = read(root, "cv.md").lines().next().unwrap()[2..].to_owned();
    assert!(read(root, "dist/cv.html").contains(&name), "{name}");
}

#[test]
fn splitting_a_new_project_keeps_what_it_builds() {
    let project = new_project();
    let root = project.path();
    run(root, &["build", "--format", "pdf,html", "-o", "before"]);

    let split = run(root, &["split"]);
    assert!(split.contains("CREATED experience.md"), "{split}");
    assert!(split.contains("UPDATED cv.md"), "{split}");
    assert!(read(root, "cv.md").contains("{{experience}}"));
    assert!(read(root, "experience.md").starts_with("## "));

    run(root, &["build", "--format", "pdf,html", "-o", "after"]);
    for file in ["cv.pdf", "cv.html"] {
        assert_eq!(
            fs::read(root.join("before").join(file)).unwrap(),
            fs::read(root.join("after").join(file)).unwrap(),
            "{file} changed after the split"
        );
    }
}

#[test]
fn variants_of_a_split_project_build_together() {
    let project = new_project();
    let root = project.path();
    run(root, &["split"]);
    write(
        root,
        "backend/cv.md",
        "---\nheadline: Backend engineer\n---\n",
    );
    write(
        root,
        "backend/skills.md",
        "## Skills {.skills}\n\n- Rust, Go, Erlang\n",
    );
    write(
        root,
        "backend/senior/cv.md",
        "---\ndrop: [education]\n---\n",
    );

    let listed = run(root, &["variants"]);
    assert!(listed.contains("backend/senior"), "{listed}");

    let main = explain(root, &[]);
    let backend = explain(root, &["backend"]);
    let senior = explain(root, &["backend/senior"]);
    assert_eq!(backend["profile"]["headline"], "Backend engineer");
    assert_eq!(senior["profile"]["headline"], "Backend engineer");
    assert_eq!(backend["profile"]["name"], main["profile"]["name"]);
    assert!(section_ids(&main).contains(&"education".to_owned()));
    assert!(section_ids(&backend).contains(&"education".to_owned()));
    assert!(!section_ids(&senior).contains(&"education".to_owned()));
    assert!(backend.to_string().contains("Erlang"));
    assert!(!main.to_string().contains("Erlang"));

    let built = run(root, &["build", "--all", "--format", "html"]);
    assert_eq!(
        built,
        "BUILT dist/cv.html\nVARIANT backend\nBUILT dist/cv-backend.html\nVARIANT backend/senior\nBUILT dist/cv-backend-senior.html\n"
    );
    assert!(read(root, "dist/cv-backend.html").contains("Erlang"));
    assert!(read(root, "dist/cv-backend-senior.html").contains("Erlang"));
    assert!(!read(root, "dist/cv.html").contains("Erlang"));
}

#[test]
fn a_theme_in_the_project_is_listed_used_and_built_with() {
    let project = new_project();
    let root = project.path();
    let themes = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("themes");
    copy_folder(
        &themes.join("classic-blue"),
        &root.join(".cac").join("themes").join("classic-blue"),
    );

    let listed = run(root, &["theme", "list"]);
    assert!(listed.contains("classic-blue (project)"), "{listed}");

    let used = run(root, &["theme", "use", "classic-blue"]);
    assert!(used.contains("THEME classic-blue (project)"), "{used}");
    let settings: Value = serde_json::from_str(&read(root, ".cac/settings.json")).unwrap();
    assert_eq!(settings["theme"], "classic-blue");

    let built = run(root, &["build", "--format", "pdf"]);
    assert!(built.contains("THEME classic-blue (project)"), "{built}");
    assert!(built.contains("BUILT dist/cv.pdf"), "{built}");
    let doctor = run(root, &["doctor"]);
    assert!(
        doctor.contains("ok    theme: classic-blue (project)"),
        "{doctor}"
    );

    cac(root)
        .args(["theme", "use", "no-such-theme"])
        .assert()
        .failure();
    let settings: Value = serde_json::from_str(&read(root, ".cac/settings.json")).unwrap();
    assert_eq!(settings["theme"], "classic-blue");
}

#[test]
fn dev_rebuilds_every_variant_when_a_variant_file_changes() {
    let project = new_project();
    let root = project.path();
    run(root, &["split"]);
    write(
        root,
        "backend/skills.md",
        "## Skills {.skills}\n\n- Rust, Go\n",
    );
    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("cac"))
        .args(["dev", "--all", "--format", "html", "--max-builds", "2"])
        .current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let page = root.join("dist").join("cv-backend.html");
    let deadline = Instant::now() + Duration::from_secs(60);
    while !page.is_file() {
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("the first build never finished");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Let the watcher take its first look before the change.
    std::thread::sleep(Duration::from_secs(1));
    write(
        root,
        "backend/skills.md",
        "## Skills {.skills}\n\n- Rust, Go, Erlang\n",
    );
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
    assert!(stdout.contains("CHANGED backend/skills.md\n"), "{stdout}");
    assert_eq!(
        stdout.matches("BUILT dist/cv-backend.html").count(),
        2,
        "{stdout}"
    );
    assert!(fs::read_to_string(&page).unwrap().contains("Erlang"));
    assert!(!read(root, "dist/cv.html").contains("Erlang"));
}

#[test]
fn formatting_a_new_project_keeps_what_it_builds() {
    let project = new_project();
    let root = project.path();
    run(root, &["build", "--format", "pdf,html", "-o", "before"]);
    assert!(run(root, &["fmt", "cv.md"]).contains("cv.md"));
    run(root, &["fmt", "cv.md", "--dry-run"]);
    run(root, &["build", "--format", "pdf,html", "-o", "after"]);
    for file in ["cv.pdf", "cv.html"] {
        assert_eq!(
            fs::read(root.join("before").join(file)).unwrap(),
            fs::read(root.join("after").join(file)).unwrap(),
            "{file} changed after cac fmt"
        );
    }
}

#[test]
fn a_variant_locale_sets_how_its_dates_read() {
    let project = new_project();
    let root = project.path();
    write(root, "vi/cv.md", "---\nlocale: vi\n---\n");
    write(
        root,
        "vi/backend/cv.md",
        "---\nheadline: Kỹ sư backend\n---\n",
    );
    write(root, "en/cv.md", "---\nlocale: en\n---\n");
    run(root, &["set", "style.locale", "de"]);

    run(root, &["build", "--all", "--format", "html"]);
    for (page, lang, present) in [
        ("dist/cv.html", "de", "Heute"),
        ("dist/cv-vi.html", "vi", "Nay"),
        ("dist/cv-vi-backend.html", "vi", "Nay"),
        ("dist/cv-en.html", "en", "Present"),
    ] {
        let html = read(root, page);
        assert!(html.contains(&format!("lang=\"{lang}\"")), "{page}");
        assert!(html.contains(&format!("– {present}")), "{page}");
    }
}

#[test]
fn a_cv_outside_the_project_is_checked_without_it() {
    let directory = tempdir().unwrap();
    let project = directory.path().join("project");
    fs::create_dir_all(&project).unwrap();
    run(&project, &["new"]);
    write(directory.path(), "elsewhere/cv.md", "# Ada Lovelace\n");

    let cv = explain(&project, &["../elsewhere/cv.md"]);
    assert_eq!(cv["profile"]["name"], "Ada Lovelace");
}

#[test]
fn the_page_carries_the_photo_and_headline_the_pdf_has() {
    let project = new_project();
    let root = project.path();
    // A 1x1 PNG; the page embeds it, so dist/ needs no copy of it.
    let png: [u8; 69] = [
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8,
        0xFF, 0xFF, 0x3F, 0x00, 0x05, 0xFE, 0x02, 0xFE, 0x0D, 0xEF, 0x46, 0xB8, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    fs::create_dir_all(root.join("img")).unwrap();
    fs::write(root.join("img").join("ada.png"), png).unwrap();
    let cv = read(root, "cv.md").replacen(
        "Email:",
        "Headline: Toolsmith\nPhoto: img/ada.png\nEmail:",
        1,
    );
    write(root, "cv.md", &cv);
    run(root, &["build", "--format", "pdf,html"]);
    let page = read(root, "dist/cv.html");
    assert!(
        page.contains("<p class=\"headline\" itemprop=\"jobTitle\">Toolsmith</p>"),
        "{page}"
    );
    assert!(
        page.contains("src=\"data:image/png;base64,iVBORw0KGgo"),
        "{page}"
    );
    let stdout = run(root, &["build", "--format", "html", "-o", "-"]);
    assert!(stdout.contains("data:image/png;base64,"), "--stdout too");
}
