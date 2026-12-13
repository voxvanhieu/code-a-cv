//! Built file names from the `naming` pattern and `--naming`.

use std::fs;
use std::io::Read as _;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use assert_cmd::Command;
use tempfile::tempdir;

const MAIN: &str = "# Nguyễn Văn Hiếu\nEmail: hieu@example.com\n\nEngineer.\n\n## Experience {.experience}\n\n### Engineer, Backend Co\nPeriod: 2020-01–Present\nTags: backend\n\n- Built services\n\n### Engineer, Frontend Co\nPeriod: 2018-01–2019-12\nTags: frontend\n\n- Built pages\n";

/// 2026-12-13 09:05:07 UTC.
const EPOCH: &str = "1797152707";

fn project(naming: Option<&str>, files: &[(&str, &str)]) -> tempfile::TempDir {
    let directory = tempdir().unwrap();
    let mut settings = serde_json::json!({ "$schema": "settings.schema.json", "theme": "classic" });
    if let Some(naming) = naming {
        settings["naming"] = naming.into();
    }
    write(
        directory.path(),
        ".cac/settings.json",
        &serde_json::to_string_pretty(&settings).unwrap(),
    );
    write(directory.path(), "cv.md", MAIN);
    for (path, text) in files {
        write(directory.path(), path, text);
    }
    directory
}

fn write(root: &Path, path: &str, text: &str) {
    let mut target = root.to_path_buf();
    for part in path.split('/') {
        target.push(part);
    }
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(target, text).unwrap();
}

/// `cac` in `root`, with the build time fixed by SOURCE_DATE_EPOCH.
fn cac(root: &Path) -> Command {
    let mut command = Command::cargo_bin("cac").unwrap();
    command.current_dir(root).env("SOURCE_DATE_EPOCH", EPOCH);
    command
}

/// The files in `root/dir`, sorted.
fn listing(root: &Path, dir: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(root.join(dir)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

const VARIANTS: &[(&str, &str)] = &[
    ("backend/cv.md", "---\ntags: [backend]\n---\n"),
    ("vi/cv.md", "---\nlocale: vi\n---\n"),
    ("vi/backend/cv.md", "---\ntags: [backend]\n---\n"),
];

#[test]
fn without_a_pattern_the_names_stay_as_they_were() {
    let project = project(None, VARIANTS);
    let root = project.path();
    cac(root)
        .args(["build", "--all", "--format", "html"])
        .assert()
        .success();
    assert_eq!(
        listing(root, "dist"),
        [
            "cv-backend.html",
            "cv-vi-backend.html",
            "cv-vi.html",
            "cv.html"
        ]
    );
}

#[test]
fn the_settings_pattern_names_every_variant_and_format() {
    let project = project(
        Some("{name|slug}_{variant}_{locale}_{date:%Y%m%d}"),
        VARIANTS,
    );
    let root = project.path();
    let output = cac(root)
        .args(["build", "--all", "--format", "pdf,html"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap().replace('\\', "/");
    assert!(
        stdout.contains("BUILT dist/nguyen-van-hieu_en_20261213.pdf\n"),
        "{stdout}"
    );
    // The main CV has no variant: its separator goes with it.
    assert_eq!(
        listing(root, "dist"),
        [
            "nguyen-van-hieu_backend_en_20261213.html",
            "nguyen-van-hieu_backend_en_20261213.pdf",
            "nguyen-van-hieu_en_20261213.html",
            "nguyen-van-hieu_en_20261213.pdf",
            "nguyen-van-hieu_vi-backend_vi_20261213.html",
            "nguyen-van-hieu_vi-backend_vi_20261213.pdf",
            "nguyen-van-hieu_vi_vi_20261213.html",
            "nguyen-van-hieu_vi_vi_20261213.pdf",
        ]
    );
}

#[test]
fn the_naming_flag_replaces_the_setting_for_one_build() {
    let project = project(Some("{file}_kept"), VARIANTS);
    let root = project.path();
    cac(root)
        .args([
            "build",
            "vi/backend",
            "--format",
            "html",
            "--naming",
            "CV_{name|ascii|pascal}_{variant_leaf}_{theme}_{initials}",
        ])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "CV_NguyenVanHieu_backend_classic_NVH.html",
        ));
    cac(root)
        .args(["build", "--format", "html"])
        .assert()
        .success();
    assert_eq!(
        listing(root, "dist"),
        ["CV_NguyenVanHieu_backend_classic_NVH.html", "cv_kept.html"]
    );
}

#[test]
fn a_pattern_without_the_variant_gets_it_appended() {
    let project = project(Some("{last} {first}"), VARIANTS);
    let root = project.path();
    cac(root)
        .args(["build", "--all", "--format", "html"])
        .assert()
        .success();
    assert_eq!(
        listing(root, "dist"),
        [
            "Hiếu Nguyễn-backend.html",
            "Hiếu Nguyễn-vi-backend.html",
            "Hiếu Nguyễn-vi.html",
            "Hiếu Nguyễn.html",
        ]
    );
}

#[test]
fn tags_go_where_the_pattern_puts_them_or_at_the_end() {
    let project = project(Some("{tags}-{first|ascii}"), &[]);
    let root = project.path();
    cac(root)
        .args(["build", "--format", "html", "--tags", "frontend,backend"])
        .assert()
        .success();
    cac(root)
        .args(["build", "--format", "html", "--tags", "backend"])
        .args(["--naming", "{first|ascii|upper}"])
        .assert()
        .success();
    assert_eq!(
        listing(root, "dist"),
        ["NGUYEN-backend.html", "backend_frontend-Nguyen.html"]
    );
}

#[test]
fn the_document_date_outranks_source_date_epoch_and_the_clock() {
    let project = project(Some("cv_{date:%d-%m-%Y_%H%M}"), &[]);
    let root = project.path();
    cac(root)
        .args(["build", "--format", "html"])
        .assert()
        .success();
    cac(root)
        .args(["set", "document_date", "2025-07-04"])
        .assert()
        .success();
    cac(root)
        .args(["build", "--format", "html"])
        .assert()
        .success();
    assert_eq!(
        listing(root, "dist"),
        ["cv_04-07-2025_0000.html", "cv_13-12-2026_0905.html"]
    );
}

#[test]
fn the_local_clock_names_the_file_without_source_date_epoch() {
    let project = project(Some("cv_{date:%Y}"), &[]);
    let root = project.path();
    let before = chrono_year();
    cac(root)
        .env_remove("SOURCE_DATE_EPOCH")
        .args(["build", "--format", "html"])
        .assert()
        .success();
    let names = listing(root, "dist");
    let after = chrono_year();
    assert!(
        names == [format!("cv_{before}.html")] || names == [format!("cv_{after}.html")],
        "{names:?}"
    );
}

/// The current year, from the system clock, without a date library.
fn chrono_year() -> i64 {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    // Days to civil date (Howard Hinnant's algorithm), year only.
    let days = seconds.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month = (5 * day_of_year + 2) / 153;
    year_of_era + era * 400 + i64::from(month >= 10)
}

#[test]
fn names_that_would_clash_stop_the_build_before_anything_is_written() {
    let project = project(
        Some("{name}_{variant_leaf}"),
        &[
            ("a/x/cv.md", "---\nlocale: en\n---\n"),
            ("b/x/cv.md", "---\nlocale: en\n---\n"),
        ],
    );
    let root = project.path();
    cac(root)
        .args(["build", "--all", "--format", "html"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "variants `a/x` and `b/x` would both write `Nguyễn Văn Hiếu_x`; rename one of the variant folders (the name comes from `naming` in `.cac/settings.json`)",
        ));
    assert!(listing(root, "dist").is_empty());
}

#[test]
fn unsafe_characters_in_values_become_dashes_and_device_names_stay_usable() {
    let project = project(Some("{name}"), &[]);
    let root = project.path();
    write(root, "cv.md", "# AC/DC: Live?\n\nBand.\n");
    cac(root)
        .args(["build", "--format", "html"])
        .assert()
        .success();
    write(root, "cv.md", "# Con\n\nBand.\n");
    cac(root)
        .args(["build", "--format", "html"])
        .assert()
        .success();
    assert_eq!(listing(root, "dist"), ["AC-DC- Live-.html", "Con_.html"]);
}

#[test]
fn an_empty_name_is_an_error_that_says_what_to_add() {
    let project = project(Some("{variant}"), &[]);
    cac(project.path())
        .args(["build", "--format", "html"])
        .assert()
        .failure()
        .stderr(
            "error: cannot name the main CV with `naming` in `.cac/settings.json`: the file name pattern gives an empty name for this CV; add text or a token that is never empty, like {file}\n",
        );
}

#[test]
fn a_bad_pattern_is_reported_by_check_set_doctor_and_build() {
    let project = project(Some("{name|loud}"), &[]);
    let root = project.path();
    let expected = "in `.cac/settings.json`: invalid `naming` value `{name|loud}`: unknown filter `loud`; use one of: lower, upper, title, ascii, kebab, snake, pascal, slug";
    cac(root)
        .arg("check")
        .assert()
        .failure()
        .stderr(format!("error: {expected}\n"));
    cac(root)
        .arg("doctor")
        .assert()
        .failure()
        .stdout(predicates::str::contains(format!(
            "fail  project: {expected}"
        )));
    // From a sub-folder the path still leads to the file.
    fs::create_dir_all(root.join("notes")).unwrap();
    let output = cac(&root.join("notes"))
        .args(["build", "--format", "html"])
        .assert()
        .failure()
        .get_output()
        .stderr
        .clone();
    // Windows joins `..` and the settings path with a backslash.
    let stderr = String::from_utf8(output).unwrap().replace('\\', "/");
    assert!(
        stderr.contains("in `../.cac/settings.json`: invalid `naming`"),
        "{stderr}"
    );

    let fresh = self::project(None, &[]);
    let root = fresh.path();
    cac(root)
        .args(["set", "naming", "{{name}}"])
        .assert()
        .failure()
        .stderr(
            "error: cannot set `naming`: invalid `naming` value `{{name}}`: `{{name}}` uses double braces; file name tokens take single braces: `{name}`\n",
        );
    // What a shell passes on when `{name|slug}` goes in unquoted.
    cac(root)
        .args(["set", "naming", "{name"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "never closed; end the token with `}` (in a shell, quote a pattern that has `|`: '{name|slug}')",
        ));
    cac(root)
        .args(["set", "naming", "{date:%Q}"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("invalid date format `%Q`"));
    cac(root)
        .args(["set", "naming", "dist/{name}"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "`/` cannot appear in a file name; the pattern names a file, not a folder",
        ));
    cac(root)
        .args(["build", "--naming", "{nam}"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "error: invalid `--naming` value `{nam}`: unknown token `{nam}`; use one of: name, first, last, initials, file, variant, variant_leaf, tags, theme, locale, date",
        ));
    assert!(listing(root, "dist").is_empty());
    // A good pattern goes in as text, braces and all.
    cac(root)
        .args(["set", "naming", "{name|slug}_{date:%Y}"])
        .assert()
        .success();
    cac(root)
        .args(["get", "naming"])
        .assert()
        .success()
        .stdout("{name|slug}_{date:%Y}\n");
    cac(root).arg("check").assert().success();
}

#[test]
fn a_broken_source_date_epoch_matters_only_to_a_pattern_with_a_date() {
    let project = project(Some("{name|slug}"), &[]);
    let root = project.path();
    cac(root)
        .env("SOURCE_DATE_EPOCH", "soon")
        .args(["build", "--format", "html"])
        .assert()
        .success();
    cac(root)
        .env("SOURCE_DATE_EPOCH", "soon")
        .args(["build", "--format", "html", "--naming", "{date}"])
        .assert()
        .failure()
        .stderr(
            "error: SOURCE_DATE_EPOCH is `soon`; set it to a whole number of seconds since 1970, or unset it\n",
        );
}

#[test]
fn standard_output_ignores_the_pattern_and_an_output_folder_keeps_it() {
    let project = project(Some("{name|slug}_{date}"), &[]);
    let root = project.path();
    cac(root)
        .env("SOURCE_DATE_EPOCH", "soon")
        .args(["build", "--format", "html", "-o", "-"])
        .assert()
        .success()
        .stdout(predicates::str::contains("<html"));
    cac(root)
        .args(["build", "--format", "html", "-o", "out"])
        .assert()
        .success();
    assert_eq!(listing(root, "out"), ["nguyen-van-hieu_2026-12-13.html"]);
    assert!(listing(root, "dist").is_empty());
}

#[test]
fn dev_keeps_one_name_across_rebuilds() {
    let project = project(None, &[]);
    let root = project.path();
    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("cac"))
        .args(["dev", "--format", "html", "--max-builds", "2"])
        .args(["--naming", "cv_{date:%H%M%S%9f}"])
        .env_remove("SOURCE_DATE_EPOCH")
        .current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while listing(root, "dist").is_empty() {
        assert!(Instant::now() < deadline, "the first build never finished");
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_secs(1));
    write(root, "cv.md", &format!("{MAIN}- Kotlin\n"));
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
    let names = listing(root, "dist");
    assert_eq!(names.len(), 1, "{names:?}\n{stdout}");
    assert_eq!(
        stdout.matches(&format!("BUILT dist/{}", names[0])).count()
            + stdout.matches(&format!("BUILT dist\\{}", names[0])).count(),
        2,
        "{stdout}"
    );
    let html = fs::read_to_string(root.join("dist").join(&names[0])).unwrap();
    assert!(html.contains("Kotlin"));
}
