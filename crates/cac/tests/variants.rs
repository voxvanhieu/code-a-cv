//! CV folders: section files, `{{id}}` placeholders, and variants.

use std::fs;
use std::path::Path;

use assert_cmd::Command;
use serde_json::Value;
use tempfile::tempdir;

const SETTINGS: &str = "{\n  \"$schema\": \"settings.schema.json\",\n  \"theme\": \"classic\"\n}\n";

const MAIN: &str = "# Ada Lovelace\nEmail: ada@example.com\n\nEngineer.\n\n{{experience}}\n\n## Education {.education}\n\n### BSc Mathematics, University of London\nPeriod: 2016-09–2020-06\n";

const EXPERIENCE: &str = "## Experience {.experience}\n\n### Engineer, Analytical Engines\nPeriod: 2020-01–Present\n\n- Cut build time by 35%\n";

const SKILLS: &str = "## Skills {.skills}\n\n- Rust, Go\n";

fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let directory = tempdir().unwrap();
    write(directory.path(), ".cac/settings.json", SETTINGS);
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

fn cac(root: &Path) -> Command {
    let mut command = Command::cargo_bin("cac").unwrap();
    command.current_dir(root);
    command
}

/// The parsed CV `cac check --explain` prints for `args`.
fn explain(root: &Path, args: &[&str]) -> Value {
    let output = cac(root)
        .arg("check")
        .args(args)
        .arg("--explain")
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success(),
        "check failed: {stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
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

/// An error's text with Windows separators folded, for comparisons.
fn error(root: &Path, args: &[&str]) -> String {
    let output = cac(root).args(args).output().unwrap();
    assert!(!output.status.success(), "expected a failure");
    String::from_utf8_lossy(&output.stderr).replace('\\', "/")
}

#[test]
fn section_files_join_the_main_cv_where_placed_and_at_the_end() {
    let project = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        ("skills.md", SKILLS),
        ("_notes.md", "scratch, not a section\n"),
        ("other.md", "# Someone Else\n\n## Skills\n\n- Typing\n"),
    ]);
    let cv = explain(project.path(), &[]);
    // experience is placed by {{experience}}; skills, placed nowhere, goes
    // last; _notes.md and other.md (a whole CV) are not sections.
    assert_eq!(section_ids(&cv), ["experience", "education", "skills"]);
    assert_eq!(cv["sections"][0]["kind"], "experience");
    assert_eq!(cv["sections"][2]["title"], "Skills");
}

#[test]
fn a_section_file_takes_its_id_from_the_file_name() {
    let project = project(&[
        ("cv.md", "# Ada\n"),
        (
            "work.md",
            "## Where I Worked {.experience}\n\n### Engineer, Acme\nPeriod: 2020-01–Present\n",
        ),
    ]);
    let cv = explain(project.path(), &[]);
    assert_eq!(section_ids(&cv), ["work"]);
    assert_eq!(cv["sections"][0]["title"], "Where I Worked");
}

#[test]
fn variants_replace_add_and_nest() {
    let project = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        ("skills.md", SKILLS),
        // backend replaces skills and adds talks.
        (
            "backend/skills.md",
            "## Skills {.skills}\n\n- Rust, Postgres, Kafka\n",
        ),
        ("backend/talks.md", "## Talks\n\n- Fast builds\n"),
        // backend/senior replaces the inline education section and the
        // headline, keeping the main body.
        (
            "backend/senior/cv.md",
            "---\nheadline: Staff Engineer\n---\n",
        ),
        (
            "backend/senior/education.md",
            "## Education {.education}\n\n### PhD Computing, University of London\nPeriod: 2020-09–2024-06\n",
        ),
    ]);
    let backend = explain(project.path(), &["backend"]);
    assert_eq!(
        section_ids(&backend),
        ["experience", "education", "skills", "talks"]
    );
    assert_eq!(
        backend["sections"][2]["entries"][0]["name"],
        "Rust, Postgres, Kafka"
    );
    let senior = explain(project.path(), &["backend/senior"]);
    assert_eq!(
        section_ids(&senior),
        ["experience", "education", "skills", "talks"]
    );
    assert_eq!(senior["profile"]["headline"], "Staff Engineer");
    assert_eq!(
        senior["sections"][1]["entries"][0]["qualification"],
        "PhD Computing"
    );
    assert_eq!(
        senior["sections"][2]["entries"][0]["name"],
        "Rust, Postgres, Kafka"
    );
    // The main CV is unchanged by its variants.
    let main = explain(project.path(), &[]);
    assert_eq!(section_ids(&main), ["experience", "education", "skills"]);
}

#[test]
fn a_variant_body_replaces_the_main_body() {
    let project = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        (
            "short/cv.md",
            "# Ada Lovelace\nEmail: ada@example.com\n\n{{experience}}\n",
        ),
    ]);
    let cv = explain(project.path(), &["short"]);
    assert_eq!(section_ids(&cv), ["experience"]);
}

#[test]
fn variants_drop_order_and_keep_tags() {
    let project = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        ("skills.md", SKILLS),
        (
            "projects.md",
            "## Projects {.projects}\n\n### Compiler\n<!-- tags: backend -->\n- Wrote it\n\n### Website\n<!-- tags: frontend -->\n- Drew it\n",
        ),
        (
            "backend/cv.md",
            "---\ndrop: [education]\norder: [skills, projects]\ntags: [backend]\n---\n",
        ),
        // A nested variant can bring a dropped section back with its file.
        (
            "backend/full/education.md",
            "## Education {.education}\n\n### BSc Mathematics, University of London\nPeriod: 2016-09–2020-06\n",
        ),
    ]);
    let cv = explain(project.path(), &["backend"]);
    assert_eq!(section_ids(&cv), ["skills", "projects", "experience"]);
    let projects = cv["sections"][1]["entries"].as_array().unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0]["name"], "Compiler");
    // Sections the order leaves out go last, and check says so.
    let output = cac(project.path())
        .args(["check", "backend"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).replace('\\', "/").contains(
        "warning[folder] sections: section `experience` is not in the `order` of backend/cv.md, so it goes after the sections listed there"
    ));
    let full = explain(project.path(), &["backend/full"]);
    assert_eq!(
        section_ids(&full),
        ["skills", "projects", "experience", "education"]
    );
}

#[test]
fn folder_mistakes_name_the_file_and_line() {
    let unknown = project(&[("cv.md", "# Ada\n\n{{talks}}\n")]);
    assert!(
        error(unknown.path(), &["check"])
            .contains("cv.md:3: `{{talks}}` names no section file; add `talks.md` beside the CV")
    );

    let twice = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        ("education.md", "## Education\n\n- BSc\n"),
    ]);
    assert!(error(twice.path(), &["check"]).contains(
        "cv.md:8: section `education` is written here and in `education.md`; keep one of them"
    ));

    let headless = project(&[("cv.md", "# Ada\n"), ("todo.md", "write more\n")]);
    assert!(error(headless.path(), &["check"]).contains(
        "todo.md:1: a section file starts with its `## ` heading, like `## Experience {.experience}`; name files that are not sections with a leading `_`"
    ));

    let two = project(&[
        ("cv.md", "# Ada\n"),
        ("skills.md", "## Skills\n\n- Rust\n\n## Talks\n\n- One\n"),
    ]);
    assert!(error(two.path(), &["check"]).contains(
        "skills.md:5: a section file holds one `## ` section; move this heading to its own file"
    ));

    let renamed = project(&[
        ("cv.md", "# Ada\n"),
        ("skills.md", "## Skills {#tools}\n\n- Rust\n"),
    ]);
    assert!(error(renamed.path(), &["check"]).contains(
        "skills.md:1: the heading names its section `#tools`, but the file name makes it `skills`"
    ));

    // A content error in a variant's file points at that file's own line.
    let content = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        (
            "backend/experience.md",
            "## Experience {.experience}\n\n### Lead, Acme\nPeriod: soon\n",
        ),
    ]);
    assert!(
        error(content.path(), &["check", "backend"])
            .contains("backend/experience.md: line 4: Period needs a range")
    );

    let dropped = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        ("backend/cv.md", "---\ndrop: [talks]\n---\n"),
    ]);
    assert!(error(dropped.path(), &["check", "backend"]).contains(
        "backend/cv.md: `drop` names section `talks`, which this CV does not have; its sections are `experience`, `education`"
    ));
}

#[test]
fn an_unknown_variant_lists_the_variants() {
    let project = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        ("backend/skills.md", SKILLS),
        ("backend/senior/skills.md", SKILLS),
        // Not variants: no Markdown, reserved, or hidden.
        ("images/photo.txt", "x"),
        ("assets/skills.md", SKILLS),
        ("_drafts/skills.md", SKILLS),
    ]);
    assert!(
        error(project.path(), &["build", "frontend"])
            .contains("there is no variant `frontend`; this CV has `backend`, `backend/senior`")
    );
    cac(project.path())
        .arg("variants")
        .assert()
        .success()
        .stdout("(main)          cv.md\nbackend         skills.md\nbackend/senior  skills.md\n");
}

#[test]
fn build_all_writes_the_cv_and_each_variant() {
    let project = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        ("backend/skills.md", SKILLS),
        ("backend/senior/skills.md", SKILLS),
    ]);
    let output = cac(project.path())
        .args(["build", "--all", "--format", "html"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().replace('\\', "/"),
        "CREATED .cac/settings.schema.json\nBUILT dist/cv.html\nVARIANT backend\nBUILT dist/cv-backend.html\nVARIANT backend/senior\nBUILT dist/cv-backend-senior.html\n"
    );
    let html = fs::read_to_string(project.path().join("dist").join("cv-backend.html")).unwrap();
    assert!(html.contains("Rust, Go"));
    // A variant folder given as a path builds that variant.
    cac(&project.path().join("backend"))
        .args(["build", "senior", "--format", "html"])
        .assert()
        .success();
    assert!(
        project
            .path()
            .join("dist")
            .join("cv-backend-senior.html")
            .is_file()
    );
    cac(project.path())
        .args(["build", "--all", "-o", "-", "--format", "html"])
        .assert()
        .failure();
}

const INLINE: &str = "# Ada Lovelace\nEmail: ada@example.com\n\nEngineer.\n\n## Experience {.experience}\n\n### Engineer, Analytical Engines\nPeriod: 2020-01–Present\n\n- Cut build time by 35%\n\n## Skills\n\n- Rust, Go\n";

#[test]
fn split_moves_sections_into_files_without_changing_the_cv() {
    let project = project(&[("cv.md", INLINE)]);
    let before = explain(project.path(), &[]);
    cac(project.path())
        .args(["split", "--dry-run"])
        .assert()
        .success()
        .stdout("WOULD CREATE experience.md\nWOULD CREATE skills.md\nWOULD UPDATE cv.md\n");
    assert!(!project.path().join("skills.md").exists());
    cac(project.path())
        .args(["split", "skills"])
        .assert()
        .success()
        .stdout("CREATED skills.md\nUPDATED cv.md\n");
    assert_eq!(
        fs::read_to_string(project.path().join("skills.md")).unwrap(),
        "## Skills\n\n- Rust, Go\n"
    );
    cac(project.path()).arg("split").assert().success();
    assert_eq!(
        fs::read_to_string(project.path().join("cv.md")).unwrap(),
        "# Ada Lovelace\nEmail: ada@example.com\n\nEngineer.\n\n{{experience}}\n\n{{skills}}\n"
    );
    assert_eq!(explain(project.path(), &[]), before);
    cac(project.path())
        .arg("split")
        .assert()
        .success()
        .stdout("NOTHING TO SPLIT\n");
}

#[test]
fn split_refuses_unknown_sections_and_existing_files() {
    let project = project(&[("cv.md", INLINE), ("_skills.md", "kept\n")]);
    assert!(error(project.path(), &["split", "talks"]).contains(
        "`cv.md` has no section `talks` written in it; the sections it holds are `experience`, `skills`"
    ));
    write(project.path(), "skills.md", "# Another CV\n");
    assert!(
        error(project.path(), &["split"])
            .contains("`skills.md` already exists; move or rename it, then run `cac split` again")
    );
    assert_eq!(
        fs::read_to_string(project.path().join("cv.md")).unwrap(),
        INLINE
    );
    assert!(!project.path().join("experience.md").exists());
}

#[test]
fn a_variant_front_matter_key_replaces_the_main_cv_field() {
    let project = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        (
            "backend/cv.md",
            "---\nEmail: backend@example.com\nheadline: Backend engineer\n---\n",
        ),
        ("backend/quiet/cv.md", "---\nemail:\n---\n"),
    ]);
    let root = explain(project.path(), &[]);
    assert_eq!(root["profile"]["email"], "ada@example.com");
    let backend = explain(project.path(), &["backend"]);
    assert_eq!(backend["profile"]["email"], "backend@example.com");
    assert_eq!(backend["profile"]["headline"], "Backend engineer");
    let quiet = explain(project.path(), &["backend/quiet"]);
    assert!(quiet["profile"].get("email").is_none(), "{quiet}");
    assert_eq!(quiet["profile"]["headline"], "Backend engineer");
}

#[test]
fn order_skips_sections_that_tags_leave_out() {
    let project = project(&[
        (
            "cv.md",
            "# Ada Lovelace\n\n## Experience {.experience}\n\n### Engineer, Analytical Engines\nPeriod: 2020-01–Present\n\n## Skills {.skills}\nTags: frontend\n\n- CSS\n\n## Education {.education}\nTags: backend\n\n### BSc Mathematics, University of London\nPeriod: 2016-09–2020-06\n",
        ),
        (
            "backend/cv.md",
            "---\ntags: [backend]\norder: [skills, education, experience]\n---\n",
        ),
    ]);
    let cv = explain(project.path(), &["backend"]);
    assert_eq!(section_ids(&cv), ["education", "experience"]);
}

#[test]
fn a_drop_beside_the_file_it_drops_is_an_error() {
    let project = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        ("backend/cv.md", "---\ndrop: [skills]\n---\n"),
        ("backend/skills.md", SKILLS),
    ]);
    let message = error(project.path(), &["check", "backend"]);
    assert!(
        message.contains("backend/cv.md: `drop` names section `skills`, and `backend/skills.md` sits in the same folder; keep one of them"),
        "{message}"
    );
}

#[test]
fn split_refuses_two_sections_with_one_id() {
    let cv = "# Ada Lovelace\n\n## Projects\n\n- One\n\n## Projects\n\n- Two\n";
    let project = project(&[("cv.md", cv)]);
    assert!(error(project.path(), &["split"]).contains(
        "`cv.md` has two sections with the id `projects`; give one its own id with {#id} first"
    ));
    assert_eq!(
        fs::read_to_string(project.path().join("cv.md")).unwrap(),
        cv
    );
    assert!(!project.path().join("projects.md").exists());
}

#[test]
fn split_keeps_windows_line_endings() {
    let cv = "# Ada Lovelace\r\n\r\nEngineer.\r\n\r\n## Skills {.skills}\r\n\r\n- Rust, Go\r\n";
    let project = project(&[("cv.md", cv)]);
    cac(project.path()).arg("split").assert().success();
    assert_eq!(
        fs::read_to_string(project.path().join("cv.md")).unwrap(),
        "# Ada Lovelace\r\n\r\nEngineer.\r\n\r\n{{skills}}\r\n"
    );
    assert_eq!(
        fs::read_to_string(project.path().join("skills.md")).unwrap(),
        "## Skills {.skills}\r\n\r\n- Rust, Go\r\n"
    );
}

#[test]
fn build_all_refuses_two_variants_with_one_artifact_name() {
    let project = project(&[
        ("cv.md", MAIN),
        ("experience.md", EXPERIENCE),
        ("backend-senior/skills.md", SKILLS),
        ("backend/senior/skills.md", SKILLS),
    ]);
    let message = error(project.path(), &["build", "--all", "--format", "html"]);
    assert!(
        message.contains("variants `backend/senior` and `backend-senior` would both write `cv-backend-senior`; rename one of the variant folders"),
        "{message}"
    );
    assert!(!project.path().join("dist").exists());
}
