use std::fs;
use std::path::Path;
use std::path::PathBuf;

use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt;
use tempfile::tempdir;

const CLEAN_MARKDOWN: &str =
    "# Ada Lovelace\n\nada@example.com\n\n## Skills\n\n- Rust and PostgreSQL\n";
const CLASSIC_SETTINGS: &str =
    "{\n  \"$schema\": \"settings.schema.json\",\n  \"theme\": \"classic\"\n}\n";
const WARNING_MARKDOWN: &str = "# Ada Lovelace\n\nada@example.com\n\n## Experience\n\n### Engineer, Example\n2020–Present\n\n- Helped my team ship software\n";
const VARIANT_MARKDOWN: &str = "# Ada Lovelace\nEmail: ada@example.com\n\n## Platform\nKind: experience\n<!-- tags: backend -->\n\n### Platform Engineer\nPeriod: 2023-01–Present\n\n- Built the Platform API.\n\n## Web\nKind: experience\n<!-- tags: frontend -->\n\n### Frontend Engineer\nPeriod: 2022-01–2022-12\n\n- Built the Design system.\n\n## Skills\nKind: skills\n\n### Languages\n- Rust\n- TypeScript\n";

/// A predicate that compares after folding Windows backslashes to forward
/// slashes, so assertions stay path-separator agnostic.
#[derive(Debug, Clone, Copy)]
struct WindowSlashes(&'static str);

impl std::fmt::Display for WindowSlashes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "output with \\ folded to / equals {:?}", self.0)
    }
}

impl predicates_core::reflection::PredicateReflection for WindowSlashes {}

impl predicates::prelude::Predicate<[u8]> for WindowSlashes {
    fn eval(&self, variable: &[u8]) -> bool {
        let text = String::from_utf8_lossy(variable);
        text.replace('\\', "/") == self.0
    }
}

fn window_slashes(expected: &'static str) -> WindowSlashes {
    WindowSlashes(expected)
}

/// Like [`window_slashes`], for output that contains `expected`.
fn slashes_contain(expected: &'static str) -> impl predicates::Predicate<[u8]> {
    predicates::str::PredicateStrExt::from_utf8(predicates::function::function(
        move |text: &str| text.replace('\\', "/").contains(expected),
    ))
}

#[test]
fn help_screens_match_snapshots() {
    let snapshots = [
        (&[][..], include_str!("snapshots/root-help.txt")),
        (&["new"][..], include_str!("snapshots/new-help.txt")),
        (&["build"][..], include_str!("snapshots/build-help.txt")),
        (&["dev"][..], include_str!("snapshots/dev-help.txt")),
        (&["check"][..], include_str!("snapshots/check-help.txt")),
        (&["doctor"][..], include_str!("snapshots/doctor-help.txt")),
        (&["get"][..], include_str!("snapshots/get-help.txt")),
        (&["set"][..], include_str!("snapshots/set-help.txt")),
        (&["convert"][..], include_str!("snapshots/convert-help.txt")),
        (&["fmt"][..], include_str!("snapshots/fmt-help.txt")),
        (&["schema"][..], include_str!("snapshots/schema-help.txt")),
        (&["split"][..], include_str!("snapshots/split-help.txt")),
        (&["theme"][..], include_str!("snapshots/theme-help.txt")),
        (
            &["variants"][..],
            include_str!("snapshots/variants-help.txt"),
        ),
        (
            &["theme", "init"][..],
            include_str!("snapshots/theme-init-help.txt"),
        ),
        (
            &["theme", "test"][..],
            include_str!("snapshots/theme-test-help.txt"),
        ),
        (
            &["theme", "pack"][..],
            include_str!("snapshots/theme-pack-help.txt"),
        ),
        (
            &["theme", "use"][..],
            include_str!("snapshots/theme-use-help.txt"),
        ),
        (
            &["theme", "info"][..],
            include_str!("snapshots/theme-info-help.txt"),
        ),
        (
            &["theme", "install"][..],
            include_str!("snapshots/theme-install-help.txt"),
        ),
        (
            &["theme", "remove"][..],
            include_str!("snapshots/theme-remove-help.txt"),
        ),
        (
            &["theme", "list"][..],
            include_str!("snapshots/theme-list-help.txt"),
        ),
        (
            &["theme", "search"][..],
            include_str!("snapshots/theme-search-help.txt"),
        ),
    ];

    for (arguments, snapshot) in snapshots {
        let output = Command::cargo_bin("cac")
            .unwrap()
            .args(arguments)
            .arg("--help")
            .output()
            .unwrap();

        assert!(output.status.success());
        // Windows names the binary cac.exe; the snapshot spells cac.
        let stdout = String::from_utf8(output.stdout)
            .unwrap()
            .replace("cac.exe", "cac");
        assert_eq!(stdout, snapshot);
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn theme_init_creates_a_development_project_from_arguments() {
    let directory = tempdir().unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args([
            "theme",
            "init",
            "portfolio",
            "--author",
            "Ada Lovelace",
            "--author-url",
            "https://example.com/ada",
        ])
        .assert()
        .success();

    let settings: serde_json::Value =
        serde_json::from_slice(&fs::read(settings_file(directory.path())).unwrap()).unwrap();
    assert_eq!(settings["theme"], "portfolio");
    assert!(
        settings.get("themeProject").is_none(),
        "the themeProject marker is retired"
    );
    assert!(
        directory
            .path()
            .join(".cac/themes/portfolio/theme.typ")
            .is_file()
    );
    let schema: serde_json::Value = serde_json::from_slice(
        &fs::read(directory.path().join(".cac/settings.schema.json")).unwrap(),
    )
    .unwrap();
    assert!(schema["properties"]["themeProject"].is_object());
}

#[test]
fn a_missing_theme_names_where_it_looked_and_the_next_command() {
    let directory = tempdir().unwrap();
    fs::write(directory.path().join("cv.md"), "# Ada\n").unwrap();
    fs::write(settings_file(directory.path()), r#"{"theme":"nope"}"#).unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--format", "pdf"])
        .assert()
        .code(1)
        .stderr(
            predicates::str::contains("theme `nope` was not found in ")
                // The folder is named with the platform's separator.
                .and(predicates::str::contains(if cfg!(windows) {
                    ".cac\\themes\\nope"
                } else {
                    ".cac/themes/nope"
                }))
                .and(predicates::str::contains("the built-in themes"))
                .and(predicates::str::contains("`cac theme list`"))
                .and(predicates::str::contains("`cac theme install nope`")),
        );

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "remove", "nope", "--local"])
        .assert()
        .code(1)
        .stderr(
            predicates::str::contains("theme `nope` is not installed in ")
                .and(predicates::str::contains("`cac theme list`")),
        );
}

#[test]
fn theme_init_with_no_input_never_prompts() {
    let directory = tempdir().unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "init", "--no-input", "--author", "Ada"])
        .write_stdin("portfolio\n")
        .assert()
        .code(1)
        .stderr("error: theme project error: --no-input needs THEME_NAME on the command line\n");
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 0);

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args([
            "theme",
            "init",
            "portfolio",
            "--author",
            "Ada",
            "--no-input",
        ])
        .assert()
        .success()
        .stderr(predicates::str::contains("Author URL").not());
    let manifest =
        fs::read_to_string(directory.path().join(".cac/themes/portfolio/theme.toml")).unwrap();
    assert!(
        manifest.starts_with("[theme]\nname = \"portfolio\"\n"),
        "{manifest}"
    );
    assert!(manifest.contains("author = \"Ada\"\n"), "{manifest}");
    assert!(
        !directory
            .path()
            .join(".cac/themes/portfolio/theme.json")
            .exists(),
        "theme.json is generated by `cac theme test`"
    );
}

#[test]
fn theme_init_prompts_and_retries_without_leaving_partial_files() {
    let directory = tempdir().unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "init"])
        .write_stdin("classic\nmy-theme\n\nGrace Hopper\nmailto:grace@example.com\n\n")
        .assert()
        .success()
        .stderr(
            predicates::str::contains("Invalid Theme name")
                .and(predicates::str::contains("Invalid Author")),
        );
    let manifest =
        fs::read_to_string(directory.path().join(".cac/themes/my-theme/theme.toml")).unwrap();
    assert!(
        manifest.contains("author = \"Grace Hopper\"\n"),
        "{manifest}"
    );
    assert!(!manifest.contains("author_url"), "{manifest}");

    let interrupted = tempdir().unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(interrupted.path())
        .args(["theme", "init"])
        .write_stdin("unfinished\n")
        .assert()
        .failure();
    assert!(!interrupted.path().join("cv.md").exists());
}

#[test]
fn theme_test_and_pack_generate_verified_reproducible_artifacts() {
    let directory = tempdir().unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args([
            "theme",
            "init",
            "portfolio",
            "--author",
            "Ada Lovelace",
            "--author-url",
            "https://example.com/ada",
        ])
        .assert()
        .success();
    let theme_toml = directory.path().join(".cac/themes/portfolio/theme.toml");
    let source = fs::read_to_string(&theme_toml).unwrap();
    fs::write(
        &theme_toml,
        source.replace(
            "description = \"\"",
            "description = \"A representative theme\"",
        ),
    )
    .unwrap();
    let manifest_path = directory.path().join(".cac/themes/portfolio/theme.json");
    fs::create_dir_all(directory.path().join(".cac/themes/portfolio/assets/nested")).unwrap();
    fs::write(
        directory
            .path()
            .join(".cac/themes/portfolio/assets/nested/icon.txt"),
        "asset",
    )
    .unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "test"])
        .assert()
        .success();
    assert!(directory.path().join("dist/portfolio.pdf").is_file());
    assert!(
        directory
            .path()
            .join(".cac/themes/portfolio/preview.jpg")
            .is_file()
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    assert!(
        manifest["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|file| file["path"] == "assets/nested/icon.txt")
    );

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "pack"])
        .assert()
        .success();
    let first = fs::read(directory.path().join("portfolio.zip")).unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "pack"])
        .assert()
        .success();
    assert_eq!(
        first,
        fs::read(directory.path().join("portfolio.zip")).unwrap()
    );
    let reader = std::io::Cursor::new(first);
    let archive = zip::ZipArchive::new(reader).unwrap();
    let names = archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect::<Vec<_>>();
    assert!(names.contains(&"portfolio/theme.json".into()));
    assert!(names.contains(&"portfolio/theme.toml".into()));
    assert!(names.contains(&"portfolio/preview.jpg".into()));
    assert!(!names.iter().any(|name| name.ends_with(".pdf")));
}

#[test]
fn theme_project_restricts_install_and_selected_removal() {
    let directory = tempdir().unwrap();
    // Real `theme init` output: the themeProject marker is retired, so the
    // guards must detect the project from the settings plus the theme
    // directory. (A hand-written marker here would pass while every fresh
    // init project stayed unprotected and `theme remove` could delete the
    // theme under development.)
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "init", "developing", "--author", "Ada"])
        .write_stdin("\n")
        .assert()
        .success();
    assert!(
        directory
            .path()
            .join(".cac/themes/developing/theme.typ")
            .is_file()
    );
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "install", "anything", "--local"])
        .env("CAC_THEME_REGISTRY", "file:///definitely-unavailable")
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "cannot be installed inside a theme project",
        ));
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "remove", "developing", "--local"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("cannot be removed"));
}

#[test]
fn version_uses_the_conventional_short_option() {
    let expected = format!("cac {}\n", env!("CARGO_PKG_VERSION"));

    for option in ["-V", "--version"] {
        Command::cargo_bin("cac")
            .unwrap()
            .arg(option)
            .assert()
            .success()
            .stdout(expected.clone())
            .stderr("");
    }
}

#[test]
fn build_tags_builds_named_variants_from_one_file() {
    let directory = tempdir().unwrap();
    fs::write(directory.path().join("cv.md"), VARIANT_MARKDOWN).unwrap();
    fs::write(
        settings_file(directory.path()),
        r#"{"$schema":".cac/settings.schema.json","root":"cv.md","theme":"classic"}"#,
    )
    .unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .arg("schema")
        .assert()
        .success();

    // Two variants from one source file, each named after its tags, each
    // carrying only its tagged sections.
    for (tags, marker, absent) in [
        ("backend", "Platform API", "Design system"),
        ("frontend", "Design system", "Platform API"),
    ] {
        let dist = directory.path().join("dist");
        let before = fs::read_dir(&dist)
            .map(|entries| entries.count())
            .unwrap_or(0);
        Command::cargo_bin("cac")
            .unwrap()
            .current_dir(directory.path())
            .args(["build", "--tags", tags, "--format", "pdf,html"])
            .assert()
            .success()
            .stdout(predicates::str::contains("VARIANT ").and(predicates::str::contains("BUILT")));
        let pdf = directory.path().join("dist").join(format!("cv-{tags}.pdf"));
        let html = directory
            .path()
            .join("dist")
            .join(format!("cv-{tags}.html"));
        assert!(pdf.is_file(), "variant artifact exists: {}", pdf.display());
        let after = fs::read_dir(&dist).unwrap().count();
        assert_eq!(
            after,
            before + 2,
            "the variant writes only its own artifacts"
        );
        let text = fs::read_to_string(&html).unwrap();
        assert!(text.contains(marker), "variant {tags} contains {marker}");
        assert!(!text.contains(absent), "variant {tags} drops {absent}");
        assert!(
            text.contains("Languages"),
            "untagged sections are shared and survive under --tags"
        );
    }

    // The strict spelling drops the shared section instead.
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args([
            "build",
            "--tags",
            "backend",
            "--only-tagged",
            "--format",
            "html",
        ])
        .assert()
        .success();
    let strict = fs::read_to_string(directory.path().join("dist/cv-backend.html")).unwrap();
    assert!(
        !strict.contains("Languages"),
        "--only-tagged drops untagged sections"
    );

    // A tag that matches nothing fails with a diagnostic, not an empty CV.
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--tags", "nosuchthing"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "no sections or entries are tagged with nosuchthing",
        ));
}

#[test]
fn build_rejects_json_as_an_output_format_with_syntax_status() {
    Command::cargo_bin("cac")
        .unwrap()
        .args(["build", "--format", "json"])
        .assert()
        .code(2)
        .stderr(predicates::str::contains("invalid value 'json'"));
}

#[test]
fn schema_creates_updates_and_validates_project_settings() {
    let directory = tempdir().unwrap();
    let schema = directory.path().join(".cac/settings.schema.json");
    fs::write(
        settings_file(directory.path()),
        r#"{"$schema":".cac/settings.schema.json","root":"cv.md","theme":"classic"}"#,
    )
    .unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .arg("schema")
        .assert()
        .success()
        .stdout(window_slashes(
            "CREATED .cac/settings.schema.json\nVALID .cac/settings.json\n",
        ));
    let generated: serde_json::Value = serde_json::from_slice(&fs::read(&schema).unwrap()).unwrap();
    assert_eq!(generated["type"], "object");
    assert!(generated["properties"]["style"].is_object());
    assert!(generated["properties"]["page"].is_null());
    assert!(generated["properties"]["typography"].is_null());

    fs::write(&schema, "stale").unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .arg("schema")
        .assert()
        .success()
        .stdout(window_slashes(
            "UPDATED .cac/settings.schema.json\nVALID .cac/settings.json\n",
        ));

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .arg("schema")
        .assert()
        .success()
        .stdout("VALID .cac/settings.json\n");

    fs::write(
        settings_file(directory.path()),
        r#"{"style":{"page":{"paper":"a3"}}}"#,
    )
    .unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .arg("schema")
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicates::str::contains("a3"));
}

#[test]
fn convert_still_exports_native_json() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("cv.md");
    let output = directory.path().join("cv.json");
    fs::write(&input, CLEAN_MARKDOWN).unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .arg("convert")
        .arg(&input)
        .args(["--format", "json", "--output"])
        .arg(&output)
        .assert()
        .success();

    let exported: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(output).unwrap()).unwrap();
    assert_eq!(exported["profile"]["name"], "Ada Lovelace");
}

#[test]
fn new_creates_a_project_that_builds_from_any_subfolder() {
    let directory = tempdir().unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["new", "my-cv"])
        .assert()
        .success()
        .stdout(window_slashes(
            "CREATED my-cv/cv.md\nCREATED my-cv/.cac/settings.json\nCREATED my-cv/.cac/settings.schema.json\n",
        ))
        .stderr(predicates::str::contains("cd my-cv && cac build"));
    let project = directory.path().join("my-cv");
    assert_eq!(
        fs::read_to_string(project.join(".cac/settings.json")).unwrap(),
        CLASSIC_SETTINGS
    );
    assert_eq!(
        fs::read_to_string(project.join("cv.md")).unwrap(),
        cac_io::COMPACT_STARTER_MARKDOWN
    );

    // From a sub-folder, cac finds the project above and writes to its dist/.
    fs::create_dir(project.join("notes")).unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(project.join("notes"))
        .args(["build", "--format", "html"])
        .assert()
        .success()
        .stdout(window_slashes("BUILT ../dist/cv.html\n"));
    let html = fs::read_to_string(project.join("dist/cv.html")).unwrap();
    assert!(html.contains("Ada Lovelace"));
}

#[test]
fn every_starter_cv_passes_check_with_no_warning() {
    for format in ["markdown", "yaml", "json", "toml"] {
        let directory = tempdir().unwrap();
        Command::cargo_bin("cac")
            .unwrap()
            .current_dir(directory.path())
            .args(["new", "--input-format", format])
            .assert()
            .success();
        Command::cargo_bin("cac")
            .unwrap()
            .current_dir(directory.path())
            .arg("check")
            .assert()
            .success()
            .stdout("PASS\n")
            .stderr("");
    }
}

#[test]
fn new_with_a_format_names_the_cv_in_settings() {
    let directory = tempdir().unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["new", "--input-format", "json"])
        .assert()
        .success()
        .stdout(predicates::str::starts_with("CREATED cv.json\n"))
        .stderr(predicates::str::contains("run `cac build`"));

    let cv: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(directory.path().join("cv.json")).unwrap())
            .unwrap();
    assert_eq!(cv["profile"]["name"], "Ada Lovelace");
    assert_eq!(
        fs::read_to_string(settings_file(directory.path())).unwrap(),
        "{\n  \"$schema\": \"settings.schema.json\",\n  \"root\": \"cv.json\",\n  \"theme\": \"classic\"\n}\n"
    );
}

#[test]
fn new_imports_json_resume_from_stdin() {
    let directory = tempdir().unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["new", "--from", "-"])
        .write_stdin(include_str!(
            "../../../docs/examples/json-resume-import/resume.json"
        ))
        .assert()
        .success();
    assert!(
        fs::read_to_string(directory.path().join("cv.md"))
            .unwrap()
            .starts_with("# Ada Lovelace\n")
    );
}

#[test]
fn new_requires_force_to_replace_an_existing_cv_or_settings() {
    let directory = tempdir().unwrap();
    let cv = directory.path().join("cv.md");
    fs::write(&cv, "keep me").unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .arg("new")
        .assert()
        .code(1)
        .stdout("")
        .stderr("error: cv.md already exists; use --force to replace it\n");
    assert_eq!(fs::read_to_string(&cv).unwrap(), "keep me");
    assert!(!directory.path().join(".cac").exists());

    fs::remove_file(&cv).unwrap();
    let settings = settings_file(directory.path());
    fs::write(&settings, "keep me").unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .arg("new")
        .assert()
        .code(1)
        .stderr(predicates::str::contains(
            ".cac/settings.json already exists",
        ));
    assert!(!cv.exists());

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["new", "--force"])
        .assert()
        .success();
    assert!(cv.is_file());
    assert_eq!(fs::read_to_string(settings).unwrap(), CLASSIC_SETTINGS);
}

#[test]
fn settings_beside_the_cv_are_named_as_from_before_0_5() {
    let directory = tempdir().unwrap();
    fs::write(directory.path().join("cv.md"), CLEAN_MARKDOWN).unwrap();
    fs::write(
        directory.path().join("settings.json"),
        r#"{"theme":"classic"}"#,
    )
    .unwrap();
    for args in [&["build"][..], &["check"][..], &["fmt", "--dry-run"][..]] {
        Command::cargo_bin("cac")
            .unwrap()
            .current_dir(directory.path())
            .args(args)
            .assert()
            .code(1)
            .stderr(predicates::str::contains(
                "`settings.json` is from before 0.4: settings now live in `.cac/settings.json`",
            ));
    }
    assert!(!directory.path().join(".cac").exists());

    // Another tool's settings.json is not mistaken for cac's.
    fs::write(
        directory.path().join("settings.json"),
        r#"{"editor.tabSize":2}"#,
    )
    .unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--format", "html"])
        .assert()
        .success();
}

#[test]
fn build_uses_the_settings_root_when_input_is_omitted() {
    let directory = tempdir().unwrap();
    fs::write(
        directory.path().join("primary.json"),
        include_str!("../../../docs/examples/structured-formats/cv.json"),
    )
    .unwrap();
    fs::write(
        settings_file(directory.path()),
        r#"{"root":"primary.json","theme":"classic"}"#,
    )
    .unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--format", "html"])
        .assert()
        .success()
        .stdout(
            predicates::str::contains("BUILT dist").and(predicates::str::contains("primary.html")),
        );
    assert!(directory.path().join("dist/primary.html").is_file());
}

#[test]
fn build_uses_the_configured_artifact_name() {
    let directory = tempdir().unwrap();
    fs::write(directory.path().join("resume.md"), CLEAN_MARKDOWN).unwrap();
    fs::write(
        settings_file(directory.path()),
        r#"{"root":"resume.md","naming":"Ada_Lovelace_Engineering","theme":"classic"}"#,
    )
    .unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--format", "html"])
        .assert()
        .success()
        .stdout(
            predicates::str::contains("BUILT dist")
                .and(predicates::str::contains("Ada_Lovelace_Engineering.html")),
        );
    assert!(
        directory
            .path()
            .join("dist/Ada_Lovelace_Engineering.html")
            .is_file()
    );
}

#[test]
fn build_resolves_root_relative_to_an_explicit_settings_file() {
    let directory = tempdir().unwrap();
    let project = directory.path().join("project");
    fs::create_dir(&project).unwrap();
    fs::write(
        project.join("primary.json"),
        include_str!("../../../docs/examples/structured-formats/cv.json"),
    )
    .unwrap();
    fs::write(
        settings_file(&project),
        r#"{"root":"primary.json","theme":"classic"}"#,
    )
    .unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args([
            "build",
            "--settings",
            "project/.cac/settings.json",
            "--format",
            "html",
        ])
        .assert()
        .success()
        .stdout(slashes_contain("BUILT project/dist/primary.html"));
}

#[test]
fn build_without_settings_falls_back_to_cv_markdown() {
    let directory = tempdir().unwrap();
    fs::write(directory.path().join("cv.md"), CLEAN_MARKDOWN).unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--format", "html"])
        .assert()
        .success()
        .stdout(predicates::str::contains("BUILT dist").and(predicates::str::contains("cv.html")));
    let generated: serde_json::Value = serde_json::from_slice(
        &fs::read(directory.path().join(".cac/settings.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(generated["type"], "object");
    assert_eq!(generated["additionalProperties"], false);
}

#[test]
fn explicit_build_input_takes_precedence_over_the_settings_root() {
    let directory = tempdir().unwrap();
    fs::write(directory.path().join("selected.md"), CLEAN_MARKDOWN).unwrap();
    fs::write(
        settings_file(directory.path()),
        r#"{"root":"missing.json","theme":"classic"}"#,
    )
    .unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "selected.md", "--format", "html"])
        .assert()
        .success()
        .stdout(
            predicates::str::contains("BUILT dist").and(predicates::str::contains("selected.html")),
        );
}

#[test]
fn build_reads_markdown_from_stdin() {
    let directory = tempdir().unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "-", "--format", "html", "--output"])
        .arg(directory.path())
        .write_stdin(CLEAN_MARKDOWN)
        .assert()
        .success()
        .stdout(predicates::str::contains("BUILT"))
        .stderr("");

    assert!(directory.path().join("cv.html").is_file());
}

#[test]
fn check_reads_markdown_from_stdin() {
    Command::cargo_bin("cac")
        .unwrap()
        .args(["check", "-"])
        .write_stdin(CLEAN_MARKDOWN)
        .assert()
        .success()
        .stdout("PASS\n")
        .stderr("");
}

#[test]
fn check_validates_open_fields_against_a_pack_file() {
    let directory = tempdir().unwrap();
    let cv = directory.path().join("cv.md");
    let pack = directory.path().join("fields.toml");
    fs::write(
        &pack,
        "name = \"jp-rirekisho\"\n\n[fields.entry.commute]\nlabel = \"Commute\"\ntype = \"text\"\nrequired = true\n\n[fields.entry.dependents]\nlabel = \"Dependents\"\ntype = \"integer\"\n",
    )
    .unwrap();
    // Markdown stores every open field as text; the pack says integer, so
    // `Dependents: 2` passes. Diagnostics name the declared pack name, not
    // the file stem.
    fs::write(
        &cv,
        "# Ada\nEmail: ada@example.com\n\n## Facts\nKind: custom\n\n### Personal\nKind: custom\nDependents: 2\nCommute: 40 minutes\n",
    )
    .unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["check", "cv.md", "--pack", "fields.toml"])
        .assert()
        .success()
        .stdout("PASS\n")
        .stderr("");

    fs::write(
        &cv,
        "# Ada\nEmail: ada@example.com\n\n## Facts\nKind: custom\n\n### Personal\nKind: custom\nDependents: two\nCommute: 40 minutes\n",
    )
    .unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["check", "cv.md", "--pack", "fields.toml"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "pack `jp-rirekisho` field `dependents`",
        ))
        .stdout("FAIL\n");

    // An unknown key in the pack is a load error naming the file, and a
    // missing pack file is one too.
    fs::write(&pack, "name = \"jp\"\nrequird = true\n").unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["check", "cv.md", "--pack", "fields.toml"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "invalid field pack at fields.toml",
        ));
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["check", "cv.md", "--pack", "missing.toml"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "invalid field pack at missing.toml",
        ));
}

#[test]
fn convert_reads_structured_data_from_stdin() {
    Command::cargo_bin("cac")
        .unwrap()
        .args([
            "convert",
            "-",
            "--input-format",
            "json",
            "--format",
            "markdown",
        ])
        .write_stdin(include_str!(
            "../../../docs/examples/structured-formats/cv.json"
        ))
        .assert()
        .success()
        .stdout(predicates::str::starts_with("# Ada Lovelace\n"))
        .stderr("");
}

#[test]
fn convert_writes_only_document_content_to_stdout() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("cv.md");
    fs::write(&input, CLEAN_MARKDOWN).unwrap();

    for output_arguments in [&[][..], &["--output", "-"][..]] {
        Command::cargo_bin("cac")
            .unwrap()
            .arg("convert")
            .arg(&input)
            .args(["--format", "json"])
            .args(output_arguments)
            .assert()
            .success()
            .stdout(predicates::str::starts_with("{\n"))
            .stdout(predicates::str::contains("CREATED").not())
            .stderr("");
    }
}

#[test]
fn check_prints_a_final_result_and_uses_runtime_failure_status() {
    Command::cargo_bin("cac")
        .unwrap()
        .args(["check", "-"])
        .write_stdin(WARNING_MARKDOWN)
        .assert()
        .success()
        .stdout("PASS\n")
        .stderr(predicates::str::contains("warning[CAC301] "));

    Command::cargo_bin("cac")
        .unwrap()
        .args(["check", "-", "--strict"])
        .write_stdin(WARNING_MARKDOWN)
        .assert()
        .code(1)
        .stdout("FAIL\n")
        .stderr(
            predicates::str::contains("warning[CAC301] ")
                .and(predicates::str::contains("CV checks failed").not()),
        );
}

#[test]
fn build_replaces_an_existing_artifact() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("cv.md");
    let output = directory.path().join("dist");
    fs::create_dir(&output).unwrap();
    fs::write(&input, CLEAN_MARKDOWN).unwrap();
    fs::write(output.join("cv.html"), "old").unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .arg("build")
        .arg(&input)
        .args(["--format", "html", "--output"])
        .arg(&output)
        .assert()
        .success();

    assert_ne!(fs::read_to_string(output.join("cv.html")).unwrap(), "old");
}

#[test]
fn build_reads_settings_beside_the_cv_and_reports_the_theme() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("cv.md");
    let output = directory.path().join("dist");
    let theme = directory.path().join(".cac/themes/compact");
    fs::create_dir_all(&theme).unwrap();
    fs::write(&input, CLEAN_MARKDOWN).unwrap();
    fs::write(
        settings_file(directory.path()),
        r#"{"theme":"compact","style":{"page":{"margin":{"top":"12mm"}}}}"#,
    )
    .unwrap();
    fs::write(
        theme.join("theme.typ"),
        "#let theme = (layout: (family: \"classic\"))\n",
    )
    .unwrap();
    fs::write(
        theme.join("theme.toml"),
        "[theme]\nname = \"compact\"\n\n[style.page.margin]\ntop = \"20mm\"\nright = \"20mm\"\nbottom = \"20mm\"\nleft = \"20mm\"\n",
    )
    .unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .arg("build")
        .arg(&input)
        .args(["--output"])
        .arg(&output)
        .assert()
        .success()
        .stdout(predicates::str::contains("THEME compact (project)"))
        .stdout(predicates::str::contains("BUILT"));

    assert!(output.join("cv.pdf").is_file());
}

#[test]
fn themes_install_rejects_system_theme_names() {
    let directory = tempdir().unwrap();

    for theme in ["classic", "base", "main"] {
        Command::cargo_bin("cac")
            .unwrap()
            .current_dir(directory.path())
            .args(["theme", "install", theme, "--local"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(format!(
                "error: theme name `{theme}` is reserved by cac and cannot be installed\n"
            ));
        assert!(!directory.path().join(".cac/themes").join(theme).exists());
    }

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "list"])
        .assert()
        .success()
        .stdout(predicates::str::contains("classic (embedded)"))
        .stdout(predicates::str::contains("classic-left").not());
}

#[test]
fn themes_list_and_remove_a_local_theme() {
    let directory = tempdir().unwrap();
    let theme = directory.path().join(".cac/themes/custom");
    fs::create_dir_all(&theme).unwrap();
    fs::write(theme.join("theme.typ"), "#let theme = (:)").unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "list"])
        .assert()
        .success()
        .stdout(predicates::str::contains("custom (project)"));
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "remove", "custom", "--local"])
        .assert()
        .success()
        .stdout("REMOVED custom (project)\n");

    assert!(!theme.exists());
}

#[test]
fn themes_search_info_install_and_build_from_a_registry() {
    let directory = tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("themes")
        .canonicalize()
        .unwrap();
    // Windows canonicalizes to the verbatim form \\?\C:\...; build a
    // standard file URL with forward slashes on every platform.
    let mut root = root.to_string_lossy().replace('\\', "/");
    if let Some(stripped) = root.strip_prefix("//?/") {
        root = stripped.to_string();
    }
    let registry = if root.starts_with('/') {
        format!("file://{root}")
    } else {
        format!("file:///{root}")
    };

    Command::cargo_bin("cac")
        .unwrap()
        .env("CAC_THEME_REGISTRY", &registry)
        .args(["theme", "search", "blue"])
        .assert()
        .success()
        .stdout("classic-blue: The classic centered CV with blue headings\n");

    Command::cargo_bin("cac")
        .unwrap()
        .env("CAC_THEME_REGISTRY", &registry)
        .args(["theme", "info", "classic-blue"])
        .assert()
        .success()
        .stdout(predicates::str::contains("NAME classic-blue\n"))
        .stdout(predicates::str::contains(
            "AUTHOR URL https://github.com/voxvanhieu/code-a-cv/graphs/contributors\n",
        ));

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .env("CAC_THEME_REGISTRY", &registry)
        .args(["theme", "install", "classic-blue", "--local"])
        .assert()
        .success()
        .stdout("INSTALLED classic-blue (project)\n");
    assert!(
        directory
            .path()
            .join(".cac/themes/classic-blue/theme.typ")
            .is_file()
    );

    fs::write(directory.path().join("cv.md"), CLEAN_MARKDOWN).unwrap();
    fs::write(
        settings_file(directory.path()),
        r#"{"root":"cv.md","theme":"classic-blue"}"#,
    )
    .unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build"])
        .assert()
        .success()
        .stdout(predicates::str::contains("THEME classic-blue (project)"));
    assert!(directory.path().join("dist/cv.pdf").is_file());

    // From a sub-folder, --local still installs into the project root.
    let notes = directory.path().join("notes");
    fs::create_dir(&notes).unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(&notes)
        .env("CAC_THEME_REGISTRY", &registry)
        .args(["theme", "install", "classic-left", "--local"])
        .assert()
        .success()
        .stdout("INSTALLED classic-left (project)\n");
    assert!(
        directory
            .path()
            .join(".cac/themes/classic-left/theme.typ")
            .is_file()
    );
    assert!(!notes.join(".cac").exists());
    fs::write(
        settings_file(directory.path()),
        r#"{"root":"cv.md","theme":"classic-left"}"#,
    )
    .unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build"])
        .assert()
        .success()
        .stdout(predicates::str::contains("THEME classic-left (project)"));
}

#[test]
fn themes_reject_non_web_author_urls() {
    let registry = tempdir().unwrap();
    let theme = registry.path().join("classic-blue");
    fs::create_dir(&theme).unwrap();
    fs::write(
        registry.path().join("index.json"),
        include_str!("../../../themes/index.json"),
    )
    .unwrap();
    let manifest = include_str!("../../../themes/classic-blue/theme.json").replace(
        "https://github.com/voxvanhieu/code-a-cv/graphs/contributors",
        "mailto:themes@example.com",
    );
    fs::write(theme.join("theme.json"), manifest).unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .env(
            "CAC_THEME_REGISTRY",
            format!("file://{}", registry.path().display()),
        )
        .args(["theme", "info", "classic-blue"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicates::str::contains("invalid author URL"));
}

#[test]
fn themes_install_rejects_a_download_with_the_wrong_checksum() {
    let directory = tempdir().unwrap();
    let registry = tempdir().unwrap();
    let theme = registry.path().join("classic-blue");
    fs::create_dir(&theme).unwrap();
    fs::write(
        registry.path().join("index.json"),
        include_str!("../../../themes/index.json"),
    )
    .unwrap();
    let mut manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../../themes/classic-blue/theme.json")).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/classic-blue");
    for file in manifest["files"].as_array().unwrap() {
        let path = file["path"].as_str().unwrap();
        fs::copy(source.join(path), theme.join(path)).unwrap();
    }
    manifest["files"][0]["sha256"] = "0".repeat(64).into();
    fs::write(
        theme.join("theme.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .env(
            "CAC_THEME_REGISTRY",
            format!("file://{}", registry.path().display()),
        )
        .args(["theme", "install", "classic-blue", "--local"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicates::str::contains("failed checksum verification"));
    assert!(!directory.path().join(".cac/themes/classic-blue").exists());
}

#[test]
fn convert_replaces_an_existing_output_file() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("cv.md");
    let output = directory.path().join("cv.json");
    fs::write(&input, CLEAN_MARKDOWN).unwrap();
    fs::write(&output, "old").unwrap();

    Command::cargo_bin("cac")
        .unwrap()
        .arg("convert")
        .arg(&input)
        .args(["--format", "json", "--output"])
        .arg(&output)
        .assert()
        .success();

    assert_ne!(fs::read_to_string(output).unwrap(), "old");
}

#[test]
fn check_explains_fields_and_accepts_contact_free_drafts() {
    Command::cargo_bin("cac")
        .unwrap()
        .args(["check", "-", "--explain"])
        .write_stdin("# Anonymous\n\n## Experience\n\n### Director, Data\nOrganization: Acme\n")
        .assert()
        .success()
        .stdout(
            predicates::str::contains("\"role\": \"Director, Data\"")
                .and(predicates::str::ends_with("PASS\n")),
        )
        .stderr(predicates::str::contains("warning[CAC101] "));
    Command::cargo_bin("cac")
        .unwrap()
        .args(["check", "-", "--strict"])
        .write_stdin("# Anonymous")
        .assert()
        .failure();
}

#[test]
fn formatting_is_idempotent_and_checks_before_replacing_files() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("cv.md");
    fs::write(
        &path,
        format!(
            "{}\n\n",
            include_str!("../../cac-io/tests/fixtures/flexible.md")
        ),
    )
    .unwrap();
    let original = fs::read_to_string(&path).unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .arg("fmt")
        .arg(&path)
        .arg("--dry-run")
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    Command::cargo_bin("cac")
        .unwrap()
        .arg("fmt")
        .arg(&path)
        .assert()
        .success();
    Command::cargo_bin("cac")
        .unwrap()
        .arg("fmt")
        .arg(&path)
        .arg("--dry-run")
        .assert()
        .success();
    let formatted = fs::read_to_string(&path).unwrap();
    assert!(formatted.contains("Organization: Acme"));
    assert!(formatted.contains("Kind: project"));
    fs::write(
        &path,
        "# A\n\n## E\n\n### X\nKind: skill-group\nPeriod: 2020–2024",
    )
    .unwrap();
    let invalid = fs::read_to_string(&path).unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .arg("fmt")
        .arg(&path)
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
}

#[test]
fn conversion_failure_preserves_the_existing_destination() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("resume.json");
    fs::write(&path, "existing content").unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .args(["convert", "-", "--format", "jsonresume", "-o"])
        .arg(&path)
        .write_stdin("# A\n\n## Projects\n\n### Tool\n")
        .assert()
        .failure()
        .stderr(predicates::str::contains("cannot preserve"));
    assert_eq!(fs::read_to_string(&path).unwrap(), "existing content");
}

#[test]
fn formatter_canonicalizes_markdown_and_uses_project_source_format() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("cv.md");
    fs::write(&path, format!("{CLEAN_MARKDOWN}\n\n")).unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .arg("fmt")
        .arg(&path)
        .assert()
        .success();
    // The canonical explicit spelling: fields spelled, a blank line after
    // every heading, trailing blank lines gone, and no `Kind:` or `Id:`
    // the heading already implies. The data is unchanged.
    let formatted = fs::read_to_string(&path).unwrap();
    let reparsed = Command::cargo_bin("cac")
        .unwrap()
        .arg("check")
        .arg(&path)
        .assert()
        .success();
    let _ = reparsed;
    assert!(formatted.contains("## Skills\n\n"));
    assert!(!formatted.contains("Kind: skills"), "{formatted}");
    assert!(!formatted.contains("Id: skills"), "{formatted}");
    assert!(!formatted.ends_with("\n\n"));
    for (filename, source) in [
        ("cv.json", "{\"profile\":{\"name\":\"Анна\"}}"),
        ("cv.yaml", "profile: {name: Анна}"),
        ("cv.toml", "[profile]\nname=\"Анна\""),
    ] {
        fs::write(directory.path().join(filename), source).unwrap();
        fs::write(
            settings_file(directory.path()),
            format!("{{\"root\":\"{filename}\"}}"),
        )
        .unwrap();
        Command::cargo_bin("cac")
            .unwrap()
            .current_dir(directory.path())
            .args(["fmt"])
            .assert()
            .success();
        Command::cargo_bin("cac")
            .unwrap()
            .current_dir(directory.path())
            .args(["fmt", "--dry-run"])
            .assert()
            .success();
        let result = fs::read_to_string(directory.path().join(filename)).unwrap();
        assert!(result.contains("Анна"));
        assert!(!result.contains("Kind:"));
        assert!(!result.contains("sections"));
    }
    Command::cargo_bin("cac")
        .unwrap()
        .args(["fmt", "-", "--input-format", "json"])
        .write_stdin("{\"profile\":{\"name\":\"A\"}}")
        .assert()
        .success()
        .stdout(predicates::str::contains("\n  \"profile\":"));
}

#[test]
fn fmt_preserve_keeps_the_explicit_spelling_when_entries_carry_bullets() {
    // The old line scanner misread this file as compact because bullets
    // followed the first entry heading; the parser-derived spelling does
    // not.
    let directory = tempdir().unwrap();
    let path = directory.path().join("cv.md");
    let source = "# Ada\n\n## Experience\n\n### Engineer\n\nKind: experience\nOrganization: Acme\nPeriod: 2020–2021\n\n- Built a thing\n";
    fs::write(&path, source).unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .arg("fmt")
        .arg(&path)
        .assert()
        .success();
    let formatted = fs::read_to_string(&path).unwrap();
    // Entry fields stay spelled; no comma sugar, no bare period line.
    assert!(formatted.contains("Period: 2020–2021"), "{formatted}");
    assert!(formatted.contains("Organization: Acme"), "{formatted}");
    assert!(formatted.contains("### Engineer\n"), "{formatted}");
    assert!(!formatted.contains("### Engineer, "), "{formatted}");
    assert!(!formatted.lines().any(|line| line.trim() == "2020–2021"));
}

#[test]
fn fmt_refuses_to_drop_plain_comments() {
    // The model has no slot for a plain comment; formatting would delete
    // it, so fmt refuses and leaves the source unchanged.
    let directory = tempdir().unwrap();
    let path = directory.path().join("cv.md");
    let source = "# Ada\n\n<!-- keep this note -->\n\nada@example.com\n";
    fs::write(&path, source).unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .arg("fmt")
        .arg(&path)
        .assert()
        .failure()
        .stderr(predicates::str::contains("would drop 1 HTML comment"));
    assert_eq!(fs::read_to_string(&path).unwrap(), source);
}

#[test]
fn build_tags_names_come_from_the_normalized_sorted_set() {
    // The variant name comes from the normalized set: order does not
    // matter, and a tag that could smuggle a path component is an error.
    let directory = tempdir().unwrap();
    fs::write(directory.path().join("cv.md"), VARIANT_MARKDOWN).unwrap();
    fs::write(
        settings_file(directory.path()),
        r#"{"$schema":".cac/settings.schema.json","root":"cv.md","theme":"classic"}"#,
    )
    .unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .arg("schema")
        .assert()
        .success();
    for tags in ["frontend,backend", "backend,frontend", "Backend, FRONTEND"] {
        let dist = directory.path().join("dist");
        let pdf = dist.join("cv-backend_frontend.pdf");
        Command::cargo_bin("cac")
            .unwrap()
            .current_dir(directory.path())
            .args(["build", "--tags", tags, "--format", "pdf"])
            .assert()
            .success()
            .stdout(predicates::str::contains("VARIANT backend_frontend"));
        // Every spelling lands on the same artifact name.
        assert!(pdf.is_file(), "{tags}: {pdf:?} exists");
    }
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--tags", "../evil"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("must be lowercase letters"));
}

#[test]
fn theme_init_writes_watchable_inputs_and_the_hint_names_the_root() {
    let directory = tempdir().unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "init", "portfolio", "--author", "Ada"])
        .write_stdin("\n")
        .assert()
        .success()
        .stderr(predicates::str::contains(
            "typst watch --root . .cac/main.typ",
        ));
    // The data inputs the bridge reads exist, so the watch command
    // compiles without running cac first.
    let view = fs::read_to_string(directory.path().join(".cac/cv.json")).unwrap();
    assert!(view.contains("Ada Lovelace"), "cv.json carries the CV");
    let sheet = fs::read_to_string(directory.path().join(".cac/style.json")).unwrap();
    assert!(
        sheet.contains("\"fonts\""),
        "style.json is the resolved sheet"
    );
    assert!(directory.path().join(".cac/settings-style.json").is_file());
}

#[test]
fn build_honours_the_on_disk_bridge_files() {
    // A theme project's `.cac/main.typ` is the file `cac build` runs: an
    // edit there is visible in the artifact instead of silently ignored.
    let directory = tempdir().unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "init", "portfolio", "--author", "Ada"])
        .write_stdin("\n")
        .assert()
        .success();
    fs::write(directory.path().join("cv.md"), CLEAN_MARKDOWN).unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--format", "pdf"])
        .assert()
        .success();
    let built = directory.path().join("dist/cv.pdf");
    let plain = fs::read(&built).unwrap();
    // Mark the bridge and rebuild: the on-disk main.typ is what runs, so
    // the artifact changes instead of silently ignoring the edit.
    let main = directory.path().join(".cac/main.typ");
    let source = fs::read_to_string(&main).unwrap();
    fs::write(&main, format!("#text[BRIDGE-MARKER] {source}")).unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--format", "pdf"])
        .assert()
        .success();
    let marked = fs::read(&built).unwrap();
    assert_ne!(plain, marked, "the on-disk bridge ran");
}

#[test]
fn registry_schema_two_lists_forms_and_gates_versions() {
    // Schema 2 lives at its own path. The frozen schema-1 index keeps
    // released clients working; v2 carries forms and `min_cac`.
    let directory = tempdir().unwrap();
    let registry = directory.path();
    let theme = registry.join("meet-form");
    fs::create_dir_all(&theme).unwrap();
    // The downloadable payload: a minimal form theme with a checksummed
    // file list, exactly what `cac theme pack` generates.
    let source = "#let theme = (layout: (family: \"form\"))\n";
    let files = serde_json::json!({
        "name": "meet-form",
        "description": "A test form",
        "author": "Ada",
        "license": "MIT",
        "preview": "preview.jpg",
        "files": [
            {"path": "theme.typ", "sha256": sha256_of(source.as_bytes())},
            {"path": "README.md", "sha256": sha256_of(b"# meet-form\n")},
            {"path": "preview.jpg", "sha256": sha256_of(b"jpeg-bytes")},
        ],
    });
    fs::write(
        theme.join("theme.json"),
        serde_json::to_vec_pretty(&files).unwrap(),
    )
    .unwrap();
    fs::write(theme.join("theme.typ"), source).unwrap();
    fs::write(theme.join("README.md"), "# meet-form\n").unwrap();
    fs::write(theme.join("preview.jpg"), "jpeg-bytes").unwrap();
    let index = serde_json::json!({
        "schema_version": 2,
        "themes": [],
        "forms": [{
            "name": "meet-form",
            "description": "A test form",
            "min_cac": "99.0.0",
        }],
    });
    fs::write(
        registry.join("index.v2.json"),
        serde_json::to_vec_pretty(&index).unwrap(),
    )
    .unwrap();

    let env_registry = format!(
        "file://{}",
        registry
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/")
    );
    // Search surfaces the form with its kind, and marks a theme this cac
    // is too old for, so a newcomer knows before trying to install it.
    Command::cargo_bin("cac")
        .unwrap()
        .env("CAC_THEME_REGISTRY", &env_registry)
        .args(["theme", "search", "form"])
        .assert()
        .success()
        .stdout("meet-form (form, needs cac 99.0.0): A test form\n")
        .stderr(predicates::str::contains(
            "themes marked `needs cac` won't install on cac",
        ));
    // Info resolves through the forms list and states the requirement.
    Command::cargo_bin("cac")
        .unwrap()
        .env("CAC_THEME_REGISTRY", &env_registry)
        .args(["theme", "info", "meet-form"])
        .assert()
        .success()
        .stdout(predicates::str::contains(format!(
            "REQUIRES cac 99.0.0 or newer (you are running {})",
            env!("CARGO_PKG_VERSION")
        )));
    // Install is gated on `min_cac` before anything downloads.
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .env("CAC_THEME_REGISTRY", &env_registry)
        .args(["theme", "install", "meet-form", "--local"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("requires cac 99.0.0 or newer"))
        .stderr(predicates::str::contains("Update cac"));
}

#[test]
fn registry_search_leaves_themes_this_cac_renders_unmarked() {
    let directory = tempdir().unwrap();
    let index = serde_json::json!({
        "schema_version": 2,
        "themes": [
            {"name": "plain", "description": "No requirement"},
            {"name": "met", "description": "Met requirement", "min_cac": "0.1"},
        ],
    });
    fs::write(
        directory.path().join("index.v2.json"),
        serde_json::to_vec_pretty(&index).unwrap(),
    )
    .unwrap();
    let env_registry = format!(
        "file://{}",
        directory
            .path()
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/")
    );
    Command::cargo_bin("cac")
        .unwrap()
        .env("CAC_THEME_REGISTRY", &env_registry)
        .args(["theme", "search"])
        .assert()
        .success()
        .stdout("plain: No requirement\nmet: Met requirement\n")
        .stderr("");
}

fn sha256_of(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex_encode(&hasher.finalize())
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn a_theme_without_a_layout_fails_with_the_export_it_needs() {
    let directory = tempdir().unwrap();
    fs::write(directory.path().join("cv.md"), CLEAN_MARKDOWN).unwrap();
    let theme = directory.path().join(".cac/themes/probe");
    fs::create_dir_all(&theme).unwrap();
    fs::write(
        settings_file(directory.path()),
        r#"{"root":"cv.md","theme":"probe"}"#,
    )
    .unwrap();
    // A 0.3 component dictionary has no layout and is not rendered.
    fs::write(theme.join("theme.typ"), "#let theme = (components: (:))\n").unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--format", "pdf"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("theme = (layout:"));
    // A theme with a layout builds, and no deprecation note remains.
    fs::write(
        theme.join("theme.typ"),
        "#let theme = (layout: (family: \"classic\"))\n",
    )
    .unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--format", "pdf"])
        .assert()
        .success()
        .stderr(predicates::str::contains("deprecated").not());
}

#[test]
fn a_missing_cv_names_the_file_and_suggests_new_without_side_effects() {
    let directory = tempdir().unwrap();
    for args in [vec!["check"], vec!["build"], vec!["fmt", "missing.md"]] {
        Command::cargo_bin("cac")
            .unwrap()
            .current_dir(directory.path())
            .args(&args)
            .assert()
            .failure()
            .stderr(predicates::str::contains("was not found"))
            .stderr(predicates::str::contains("`cac new`"))
            .stderr(predicates::str::contains("os error").not());
    }
    assert!(
        fs::read_dir(directory.path()).unwrap().next().is_none(),
        "a failed command leaves the folder empty"
    );
}

#[test]
fn build_dash_output_writes_one_format_to_stdout() {
    let directory = tempdir().unwrap();
    fs::write(directory.path().join("cv.md"), CLEAN_MARKDOWN).unwrap();
    fs::write(settings_file(directory.path()), CLASSIC_SETTINGS).unwrap();
    let output = Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--format", "html", "-o", "-"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(
        String::from_utf8(output)
            .unwrap()
            .starts_with("<!doctype html>")
    );
    let output = Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "-o", "-"])
        .assert()
        .success()
        .stderr(predicates::str::contains("THEME classic"))
        .get_output()
        .stdout
        .clone();
    assert!(output.starts_with(b"%PDF-"));
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["build", "--format", "pdf,html", "-o", "-"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("one format"));
    assert!(!directory.path().join("-").exists());
}

/// The project settings file under `root`, with `.cac/` created so a test
/// can write it directly.
fn settings_file(root: &std::path::Path) -> std::path::PathBuf {
    fs::create_dir_all(root.join(".cac")).unwrap();
    root.join(".cac/settings.json")
}

#[test]
fn theme_use_switches_the_project_theme_and_check_notes_components() {
    let directory = tempdir().unwrap();
    let cac = |folder: &std::path::Path, args: &[&str]| {
        let mut command = Command::cargo_bin("cac").unwrap();
        command.current_dir(folder).args(args);
        command
    };
    cac(directory.path(), &["new", "proj"]).assert().success();
    let project = directory.path().join("proj");

    cac(&project, &["theme", "use", "nope"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("cac theme install nope"));
    assert_eq!(
        fs::read_to_string(settings_file(&project)).unwrap(),
        CLASSIC_SETTINGS
    );

    let theme = project.join(".cac/themes/numbers");
    fs::create_dir_all(&theme).unwrap();
    fs::write(
        theme.join("theme.typ"),
        "#import \"/.cac/base.typ\" as base\n#let theme = (layout: base.families.classic)\n",
    )
    .unwrap();
    fs::write(
        theme.join("theme.toml"),
        "[theme]\nname = \"numbers\"\n\n[components.metrics]\nfields = [\"value\"]\nrender = \"metrics.typ\"\n",
    )
    .unwrap();
    fs::write(
        theme.join("metrics.typ"),
        "#let render(ctx, section) = for entry in section.entries [#entry.fields.value]\n",
    )
    .unwrap();
    fs::create_dir(project.join("notes")).unwrap();
    cac(&project.join("notes"), &["theme", "use", "numbers"])
        .assert()
        .success()
        .stdout(window_slashes(
            "THEME numbers (project)\nUPDATED ../.cac/settings.json\n",
        ));
    let settings = fs::read_to_string(settings_file(&project)).unwrap();
    assert!(settings.contains("\"theme\": \"numbers\""), "{settings}");

    fs::write(
        project.join("cv.md"),
        "# Ada\n\n## Numbers {.metrics .custom}\n\n### Latency\nValue: 40%\nUnit: ms\n",
    )
    .unwrap();
    cac(&project, &["check"]).assert().success().stderr(
        predicates::str::contains(
            "warning[component] cv.md:5: entry `Latency` in section `numbers` has field `unit`, which component `metrics` does not read",
        ),
    );
    cac(&project, &["build", "--format", "pdf"])
        .assert()
        .success();

    cac(&project, &["theme", "use", "classic"])
        .assert()
        .success()
        .stdout(predicates::str::contains("THEME classic (embedded)"));
    cac(&project, &["check"]).assert().success().stderr(
        predicates::str::contains(
            "section `numbers` uses component `metrics`, which theme `classic` does not provide; using `custom` instead",
        ),
    );
}

#[test]
fn check_names_the_file_and_line_each_warning_is_about() {
    let directory = tempdir().unwrap();
    let cac = |args: &[&str]| {
        let mut command = Command::cargo_bin("cac").unwrap();
        command.current_dir(directory.path()).args(args);
        command
    };
    fs::write(settings_file(directory.path()), CLASSIC_SETTINGS).unwrap();
    fs::write(
        directory.path().join("cv.md"),
        "# Ada\nEmail: ada@example.com\n\n## Experience\n\n### Engineer, Example\nPeriod: 2020–2022\n\n## Notes {#notes}\n",
    )
    .unwrap();
    // A variant's section file is named with its own line.
    fs::create_dir(directory.path().join("backend")).unwrap();
    fs::write(
        directory.path().join("backend/talks.md"),
        "## Talks {.projects}\n\n### Compiler talk\nDate: 2021\n",
    )
    .unwrap();
    cac(&["check"]).assert().success().stderr(window_slashes(
        "warning[CAC204] cv.md:6: add at least one concise highlight\nwarning[CAC103] cv.md:9: remove the empty section or add an entry\n",
    ));
    cac(&["check", "backend"])
        .assert()
        .success()
        .stderr(slashes_contain(
            "warning[CAC204] backend/talks.md:3: add at least one concise highlight\n",
        ));

    // A file with no lines to point at names the part inside it instead.
    cac(&["convert", "cv.md", "--format", "json", "-o", "cv.json"])
        .assert()
        .success();
    cac(&["check", "cv.json"]).assert().success().stderr(
        "warning[CAC204] cv.json sections[0].entries[0]: add at least one concise highlight\nwarning[CAC103] cv.json sections[1]: remove the empty section or add an entry\n",
    );
}

#[test]
fn theme_test_reads_cv_md_when_the_settings_name_no_root() {
    let directory = tempdir().unwrap();
    let cac = |args: &[&str]| {
        let mut command = Command::cargo_bin("cac").unwrap();
        command.current_dir(directory.path()).args(args);
        command
    };
    cac(&["new"]).assert().success();
    let theme = directory.path().join(".cac/themes/mine");
    fs::create_dir_all(&theme).unwrap();
    fs::write(
        theme.join("theme.toml"),
        "[theme]\nname = \"mine\"\ndescription = \"A test theme\"\nauthor = \"Ada\"\nlicense = \"MIT\"\n",
    )
    .unwrap();
    fs::write(
        theme.join("theme.typ"),
        "#let theme = (layout: (family: \"classic\"))\n",
    )
    .unwrap();
    cac(&["theme", "use", "mine"]).assert().success();
    cac(&["theme", "test"])
        .assert()
        .success()
        .stdout(slashes_contain("TESTED dist/mine.pdf"));
}

#[test]
fn theme_test_outside_a_theme_project_says_how_to_start_one() {
    let directory = tempdir().unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .arg("new")
        .assert()
        .success();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["theme", "test"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "the settings name theme `classic`, which is not in .cac/themes; run `cac theme init NAME` to start one",
        ));
}

#[test]
fn the_0_3_spellings_are_gone() {
    let directory = tempdir().unwrap();
    let cac = |args: &[&str]| {
        let mut command = Command::cargo_bin("cac").unwrap();
        command.current_dir(directory.path()).args(args);
        command
    };
    cac(&["new", "--input-format", "yaml"]).assert().success();
    for args in [
        &["init"][..],
        &["-v"],
        &["new", "--format", "yaml"],
        &["convert", "cv.yaml", "--to", "json"],
    ] {
        cac(args).assert().failure().code(2);
    }
    cac(&["convert", "cv.yaml", "-f", "toml"])
        .assert()
        .success()
        .stdout(predicates::str::contains("name = \"Ada Lovelace\""))
        .stderr("");
}

#[test]
fn check_suggests_the_field_a_misspelled_entry_field_meant() {
    let directory = tempdir().unwrap();
    let cac = |args: &[&str]| {
        let mut command = Command::cargo_bin("cac").unwrap();
        command.current_dir(directory.path()).args(args);
        command
    };
    fs::write(settings_file(directory.path()), CLASSIC_SETTINGS).unwrap();
    fs::write(
        directory.path().join("cv.md"),
        "# Ada\nEmail: ada@example.com\n\n## Experience\n\n### Engineer\nCompany: FinPay Asia\nPeriod: 2020 - 2022\n\n- Cut build time by 40%\n",
    )
    .unwrap();
    let expected = "warning[CAC205] cv.md:6: `Company:` is not a field of experience entries, so it prints as a plain label; did you mean `Organization:`?\n";
    cac(&["check"])
        .assert()
        .success()
        .stdout("PASS\n")
        .stderr(expected);
    // Under --strict the suggestion fails the check, like any diagnostic.
    cac(&["check", "--strict"])
        .assert()
        .failure()
        .stdout("FAIL\n")
        .stderr(expected);
}

#[test]
fn a_heading_without_a_component_is_named_when_its_fields_need_one() {
    let directory = tempdir().unwrap();
    let cac = |args: &[&str]| {
        let mut command = Command::cargo_bin("cac").unwrap();
        command.current_dir(directory.path()).args(args);
        command
    };
    fs::write(settings_file(directory.path()), CLASSIC_SETTINGS).unwrap();
    // A field block the custom entry can't hold stops the check, naming the
    // section and the component to add.
    fs::write(
        directory.path().join("cv.md"),
        "# Ada\nEmail: ada@example.com\n\n## Work Experience\n\n### Engineer\nOrganization: FinPay Asia\nPeriod: 2020 - 2022\n\n- Cut build time by 40%\n",
    )
    .unwrap();
    cac(&["check"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "cv.md: line 7: `organization` is not supported by `custom` entries, which section `Work Experience` uses; name the component its entries need on the heading, like `## Work Experience {.experience}`",
        ));
    // A lone field line becomes text; check says why, on the entry's line.
    fs::write(
        directory.path().join("cv.md"),
        "# Ada\nEmail: ada@example.com\n\n## Work Experience\n\n### Engineer\nOrganization: FinPay Asia\n\n- Cut build time by 40%\n",
    )
    .unwrap();
    cac(&["check"]).assert().success().stderr(
        "warning[CAC105] cv.md:6: `Organization:` prints as text, because section `Work Experience` uses `custom` entries, which have no such field; name the component on the heading, like `## Work Experience {.experience}`\n",
    );
}

#[test]
fn convert_reads_a_split_cv_and_its_variants_whole() {
    let directory = tempdir().unwrap();
    let project = directory.path().join("cv");
    let cac = |args: &[&str]| {
        let mut command = Command::cargo_bin("cac").unwrap();
        command.current_dir(&project).args(args);
        command
    };
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["new", "cv"])
        .assert()
        .success();
    let before = cac(&["convert", "cv.md", "--format", "json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    cac(&["split"]).assert().success();
    assert!(
        fs::read_to_string(project.join("cv.md"))
            .unwrap()
            .contains("{{experience}}")
    );
    // The split CV converts to the same document it was before the split.
    cac(&["convert", "cv.md", "--format", "json"])
        .assert()
        .success()
        .stdout(String::from_utf8(before).unwrap());
    let markdown = cac(&["convert", "cv.md", "-f", "markdown"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let markdown = String::from_utf8(markdown).unwrap();
    assert!(!markdown.contains("{{"), "{markdown}");
    assert!(markdown.contains("## Experience"), "{markdown}");

    // A variant folder converts with its own changes applied.
    fs::create_dir(project.join("backend")).unwrap();
    fs::write(
        project.join("backend/cv.md"),
        "---\ndrop: [education]\n---\n",
    )
    .unwrap();
    let json = cac(&["convert", "backend", "-f", "json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let document: serde_json::Value = serde_json::from_slice(&json).unwrap();
    let ids: Vec<_> = document["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|section| section["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids, ["experience", "skills"]);
}

#[test]
fn new_from_a_json_resume_with_profiles_keeps_them_as_contacts() {
    let directory = tempdir().unwrap();
    fs::write(
        directory.path().join("resume.json"),
        r#"{"basics": {"name": "Ada Lovelace", "email": "ada@example.com",
            "profiles": [{"network": "GitHub", "username": "ada", "url": "https://github.com/ada"}]}}"#,
    )
    .unwrap();
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path())
        .args(["new", "imported", "--from", "resume.json"])
        .assert()
        .success();
    let cv = fs::read_to_string(directory.path().join("imported/cv.md")).unwrap();
    assert!(
        cv.contains("Contact: [GitHub](https://github.com/ada)"),
        "{cv}"
    );
    // And the CV exports back to JSON Resume with the profile.
    Command::cargo_bin("cac")
        .unwrap()
        .current_dir(directory.path().join("imported"))
        .args(["convert", "cv.md", "-f", "jsonresume"])
        .assert()
        .success()
        .stdout(predicates::str::contains(r#""network": "GitHub""#));
}
