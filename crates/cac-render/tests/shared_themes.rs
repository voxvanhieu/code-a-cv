use std::{collections::BTreeSet, fs, path::Path};

use cac_io::{InputFormat, parse};
use cac_render::{RenderOptions, Settings, test_pdf_text, test_shared_theme};
use tempfile::tempdir;

#[test]
fn embedded_classic_preserves_shared_corpus_content_and_links() {
    let artifacts = test_shared_theme(&RenderOptions::default()).unwrap();
    assert!(
        artifacts
            .iter()
            .find(|a| a.name == "long")
            .unwrap()
            .pdf
            .pages
            > 1
    );
}

/// The registry's universal themes, from both indexes: 0.3 clients read
/// `index.json`, 0.4 reads `index.v2.json`, and a theme may be listed in
/// either or both.
fn registry_entries(root: &Path, list: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for index in ["themes/index.json", "themes/index.v2.json"] {
        let index: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join(index)).unwrap()).unwrap();
        for theme in index[list].as_array().into_iter().flatten() {
            // Form themes reject sections by design; the shared corpus is
            // the universal-theme acceptance, not theirs.
            if list == "themes" && theme.get("kind").and_then(|kind| kind.as_str()) == Some("form")
            {
                continue;
            }
            names.insert(theme["name"].as_str().unwrap().to_owned());
        }
    }
    names
}

#[test]
fn registry_and_table_themes_preserve_shared_corpus() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let themes = registry_entries(&root, "themes");
    // Guard against the index shape changing under the test: the v2-only
    // themes must be part of the run.
    for name in ["classic-blue", "leaves", "shapes"] {
        assert!(themes.contains(name), "{name} missing from the registry");
    }
    for name in &themes {
        test_shared_theme(&RenderOptions {
            project_dir: Some(root.clone()),
            settings: Settings {
                theme: Some(name.clone()),
                ..Settings::default()
            },
            ..RenderOptions::default()
        })
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    }
    test_shared_theme(&RenderOptions {
        project_dir: Some(root.join("docs/examples/customized-layout/.cac")),
        settings: Settings {
            theme: Some("table-layout".into()),
            ..Settings::default()
        },
        ..RenderOptions::default()
    })
    .unwrap();
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Form themes cannot take the shared corpus, so each renders its own
/// sample CV from `fixtures/forms/NAME.md` in a project of its own (with
/// `fixtures/forms/photo.png` as `photo.png`), and the name and every
/// entry heading in the sample must reach the PDF.
#[test]
fn registry_form_themes_render_their_sample() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let forms = registry_entries(&root, "forms");
    assert!(
        forms.contains("rirekisho"),
        "rirekisho missing from the registry"
    );
    for name in &forms {
        let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/forms")
            .join(format!("{name}.md"));
        let source = fs::read_to_string(&sample)
            .unwrap_or_else(|_| panic!("form theme {name} needs a sample at {}", sample.display()));
        let cv = parse(&source, InputFormat::Markdown).unwrap();
        let project = tempdir().unwrap();
        copy_dir(
            &root.join("themes").join(name),
            &project.path().join(".cac/themes").join(name),
        );
        fs::copy(
            sample.with_file_name("photo.png"),
            project.path().join("photo.png"),
        )
        .unwrap();
        let text = test_pdf_text(
            &cv,
            &RenderOptions {
                project_dir: Some(project.path().join(".cac")),
                settings: Settings {
                    theme: Some(name.clone()),
                    ..Settings::default()
                },
                ..RenderOptions::default()
            },
        )
        .unwrap_or_else(|error| panic!("{name}: {error}"));
        let text: String = text.split_whitespace().collect();
        let mut expected = vec![cv.profile.name.clone()];
        for section in &cv.sections {
            for entry in &section.entries {
                expected.push(entry.kind.heading().0.plain());
            }
        }
        for value in expected {
            let value: String = value.split_whitespace().collect();
            assert!(
                text.contains(&value),
                "{name}: `{value}` missing from the PDF"
            );
        }
    }
}

#[test]
fn shared_gate_rejects_missing_fields_and_changed_order() {
    for component in [
        "header: ctx => [omitted profile]",
        "entry: (ctx, entry) => (ctx.components.heading)(ctx, 3, (ctx.components.rich)(ctx, entry.primary))",
        "section: (ctx, section) => base.section_flow(ctx, (..section, entries: section.entries.rev()))",
    ] {
        let directory = tempdir().unwrap();
        let target = directory.path().join("themes/incomplete");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("theme.typ"), format!("#import \"/.cac/base.typ\" as base\n#let theme = (layout: (family: \"classic\", {component}))")).unwrap();
        let error = test_shared_theme(&RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("incomplete".into()),
                ..Settings::default()
            },
            ..RenderOptions::default()
        })
        .err()
        .expect("incomplete themes fail");
        assert!(
            error.message.contains("marker") || error.message.contains("order"),
            "{error}"
        );
    }
}

#[test]
fn future_render_view_kinds_use_complete_generic_fallback() {
    let directory = tempdir().unwrap();
    let target = directory.path().join("themes/future");
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("theme.typ"), r#"
#import "/.cac/base.typ" as base
#let section(ctx, section) = base.section_table(ctx, (
  ..section,
  entries: section.entries.map(entry => if entry.kind == "text" { entry } else { (..entry, kind: "future") }),
))
#let theme = (layout: (family: "classic", section: section))
"#).unwrap();
    test_shared_theme(&RenderOptions {
        project_dir: Some(directory.path().into()),
        settings: Settings {
            theme: Some("future".into()),
            ..Settings::default()
        },
        ..RenderOptions::default()
    })
    .unwrap();
}

#[test]
fn table_selection_checks_every_row_and_preserves_child_style_overrides() {
    let directory = tempdir().unwrap();
    let target = directory.path().join("themes/checked");
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("theme.typ"), r#"
#import "/.cac/base.typ" as base
#let skill = (kind: "skill-group", primary: (), secondary: none, period: none, metadata: (), highlights: ())
#let custom = (..skill, kind: "custom", period: "2020")
#assert(base.table_kind((entries: ())) == none)
#assert(base.table_kind((entries: (skill, custom))) == none)
#assert(base.table_kind((entries: (custom, skill))) == none)
#assert(base.table_kind((entries: (skill,))) == "skill-group")
#assert(base.table_kind((entries: ((..skill, secondary: ()),))) == none)
#assert(base.table_kind((entries: ((..skill, kind: "future"),))) == none)
#let section(ctx, section) = {
  assert(ctx.styles.entry.space_after == 17pt)
  assert(ctx.styles.entry.allow_page_break)
  assert(ctx.styles.section.space_after_heading == 9pt)
  assert(ctx.styles.highlight.bullet == "+")
  assert(ctx.styles.header.alignment == right)
  assert(not ctx.styles.link.underline)
  if base.table_kind(section) == "skill-group" { base.section_labels(ctx, section) }
  else { base.section_table(ctx, section) }
}
#let styled(ctx, style, body) = {
  assert(ctx.tokens.fonts.body == "Libertinus Serif")
  base.styled-text(ctx, style, body)
}
#let theme = (layout: (family: "classic", section: section, styled_text: styled))
"#).unwrap();
    let cv = serde_json::from_str(include_str!("../fixtures/shared/complete.json")).unwrap();
    let settings = serde_json::from_value(serde_json::json!({
        "theme": "checked",
        "style": {
            "fonts": {"body": "Libertinus Serif"},
            "spacing": {"entry": "17pt", "heading_gap": "9pt"},
            "entry": {"keep_together": false},
            "lists": {"bullet": "+"},
            "header": {"align": "right"},
            "links": {"underline": false}
        }
    }))
    .unwrap();
    cac_render::render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings,
            ..RenderOptions::default()
        },
    )
    .unwrap();
}

#[test]
fn shared_gate_reports_a_broken_theme_manifest() {
    let directory = tempdir().unwrap();
    let target = directory.path().join("themes/broken");
    fs::create_dir_all(&target).unwrap();
    fs::write(
        target.join("theme.typ"),
        "#import \"/.cac/base.typ\" as base\n#let theme = (layout: (family: \"classic\"))",
    )
    .unwrap();
    fs::write(
        target.join("theme.toml"),
        "[theme]\nname = \"broken\"\n[layout.regions]\nmain = [\"*\"]\nside = [\"*\"]\n",
    )
    .unwrap();
    let error = test_shared_theme(&RenderOptions {
        project_dir: Some(directory.path().into()),
        settings: Settings {
            theme: Some("broken".into()),
            ..Settings::default()
        },
        ..RenderOptions::default()
    })
    .err()
    .expect("a broken theme.toml fails");
    assert!(error.message.contains("theme.toml"), "{error}");
    assert!(error.message.contains("places `*` in both"), "{error}");
}

/// A theme that draws its skills sidebar before the main column.
const SIDEBAR_FIRST: &str = r#"
#import "/.cac/base.typ" as base
#let document(ctx) = {
  let sidebar = ctx.cv.sections.filter(section => section.kind == "skills")
  let main = ctx.cv.sections.filter(section => section.kind != "skills")
  (base.components.document)((..ctx, cv: (..ctx.cv, sections: sidebar + main)))
}
#let theme = (layout: (family: "classic", document: document))
"#;

#[test]
fn shared_gate_checks_order_within_declared_regions() {
    let directory = tempdir().unwrap();
    let target = directory.path().join("themes/sidebar");
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("theme.typ"), SIDEBAR_FIRST).unwrap();
    let options = RenderOptions {
        project_dir: Some(directory.path().into()),
        settings: Settings {
            theme: Some("sidebar".into()),
            ..Settings::default()
        },
        ..RenderOptions::default()
    };
    // Read across the page, the sidebar breaks source order.
    let error = test_shared_theme(&options)
        .err()
        .expect("undeclared sidebar fails");
    assert!(error.message.contains("section order changed"), "{error}");
    assert!(!error.message.contains("in region"), "{error}");

    fs::write(
        target.join("theme.toml"),
        "[theme]\nname = \"sidebar\"\n\n[layout.regions]\nsidebar = [\"skills\"]\nmain = [\"*\"]\n",
    )
    .unwrap();
    test_shared_theme(&options).unwrap();
}
