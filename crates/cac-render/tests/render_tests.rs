use cac_io::{InputFormat, STARTER_MARKDOWN, parse};
use std::fs;

use cac_core::DatePoint;
use cac_render::{
    RenderOptions, Settings, StyleOverrides, ThemeSource, format_date_locale, render_html,
    render_pdf, render_pdf_with_options,
};
use tempfile::tempdir;

/// A settings style sheet from its JSON spelling.
fn sheet(value: serde_json::Value) -> Option<StyleOverrides> {
    Some(serde_json::from_value(value).expect("valid style sheet"))
}

#[test]
fn html_escapes_text_and_preserves_rich_markup() {
    let source = "# A < B\n\na@example.com\n\n## Experience\n\n### C# Engineer, R&D\n2020–Present\n\n- Improved **100%** of `<jobs>`\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();
    let html = render_html(&cv);

    assert!(html.contains("A &lt; B"));
    assert!(html.contains("R&amp;D"));
    assert!(html.contains("<strong>100%</strong>"));
    assert!(html.contains("&lt;jobs&gt;"));
    assert!(!html.contains("<jobs>"));
}

#[test]
fn display_dates_match_classic_resume_style() {
    assert_eq!(format_date_locale("en", &DatePoint::Year(2021)), "2021");
    assert_eq!(
        format_date_locale("en", &DatePoint::YearMonth(2021, 8)),
        "Aug 2021"
    );
    let full = serde_json::from_str("\"2021-08-17\"").unwrap();
    assert_eq!(format_date_locale("en", &full), "Aug 17, 2021");
    assert_eq!(format_date_locale("en", &DatePoint::Present), "Present");
}

#[test]
fn standalone_text_entries_render_as_one_list() {
    let source = "# Ada\n\nada@example.com\n\n## Professional Interests\n\n- Dependable systems\n- Long-distance cycling\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();
    let html = render_html(&cv);

    assert!(html.contains(
        "<ul class=\"text-entries\"><li>Dependable systems</li><li>Long-distance cycling</li></ul>"
    ));
    assert!(!html.contains("<strong>Dependable systems</strong>"));

    let directory = tempdir().unwrap();
    write_theme(
        directory.path(),
        "inspect-text",
        r#"
#import "/.cac/base.typ" as base
#let checked-header(ctx) = {
  let entries = ctx.cv.sections.first().entries
  if entries.len() != 1 { panic("text entries were not grouped") }
  if entries.first().kind != "text" { panic("text entry kind was not preserved") }
  if entries.first().highlights.len() != 1 { panic("grouped text entry lost an item") }
}
#let theme = (layout: (family: "classic", header: checked-header))
"#,
    );
    let rendered = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("inspect-text".into()),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap();
    assert!(rendered.bytes.starts_with(b"%PDF-"));
}

#[test]
fn settings_reject_unknown_properties_and_invalid_values() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("settings.json");

    fs::write(
        &path,
        r#"{"$schema":".cac/settings.schema.json","root":"cv.md"}"#,
    )
    .unwrap();
    let settings = Settings::from_path(&path).unwrap();
    assert_eq!(settings.root.as_deref(), Some("cv.md"));
    assert_eq!(
        serde_json::to_value(settings).unwrap()["$schema"],
        ".cac/settings.schema.json"
    );

    fs::write(&path, r#"{"colour":"red"}"#).unwrap();
    assert!(
        Settings::from_path(&path)
            .unwrap_err()
            .to_string()
            .contains("unknown field")
    );

    fs::write(&path, r#"{"font_size":"10pt"}"#).unwrap();
    assert!(
        Settings::from_path(&path)
            .unwrap_err()
            .to_string()
            .contains("unknown field")
    );

    fs::write(&path, r#"{"theme":"../escape"}"#).unwrap();
    assert!(
        Settings::from_path(&path)
            .unwrap_err()
            .to_string()
            .contains("invalid theme name")
    );

    for root in ["", ".", "..", "../cv.md", "nested/cv.md", r"nested\cv.md"] {
        fs::write(
            &path,
            serde_json::to_vec(&serde_json::json!({ "root": root })).unwrap(),
        )
        .unwrap();
        assert!(
            Settings::from_path(&path)
                .unwrap_err()
                .to_string()
                .contains("invalid `root`")
        );
    }

    fs::write(&path, r#"{"style":{"text":{"size":"large"}}}"#).unwrap();
    assert!(
        Settings::from_path(&path)
            .unwrap_err()
            .to_string()
            .contains("large")
    );

    for invalid in [
        r##"{"style":{"colors":{"accent":"blue"}}}"##,
        r##"{"style":{"text":{"align":"middle"}}}"##,
        r##"{"style":{"header":{"align":"justified"}}}"##,
        r##"{"style":{"page":{"margin":{"left":"wide"}}}}"##,
        r##"{"typography":{"font_size":"10pt"}}"##,
        r##"{"style":{"accent_color":"#1f4e79"}}"##,
    ] {
        fs::write(&path, invalid).unwrap();
        assert!(Settings::from_path(&path).is_err());
    }

    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let error = render_pdf_with_options(
        &cv,
        &RenderOptions {
            settings: Settings {
                style: Some(
                    serde_json::from_value(serde_json::json!({
                        "text": {"size": "10pt); panic(\"injected\")"}
                    }))
                    .unwrap(),
                ),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap_err();
    assert!(!error.to_string().is_empty());
}

#[test]
fn settings_accept_an_artifact_name_and_reject_paths() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("settings.json");
    fs::write(&path, r#"{"naming":"Ada_Lovelace_CompleteCV"}"#).unwrap();
    assert_eq!(
        Settings::from_path(&path).unwrap().naming.as_deref(),
        Some("Ada_Lovelace_CompleteCV")
    );

    for naming in ["", ".", "..", "../cv", "nested/cv", r"nested\cv"] {
        fs::write(
            &path,
            serde_json::to_vec(&serde_json::json!({ "naming": naming })).unwrap(),
        )
        .unwrap();
        assert!(
            Settings::from_path(&path)
                .unwrap_err()
                .to_string()
                .contains("invalid `naming`")
        );
    }
}

#[test]
fn visual_settings_override_theme_defaults() {
    let directory = tempdir().unwrap();
    write_theme(
        directory.path(),
        "settings",
        r##"
#import "/.cac/base.typ" as base
#let checked-header(ctx) = {
  if ctx.page.margin.top != 10mm { panic("top margin was not overridden") }
  if ctx.page.margin.bottom != 12mm { panic("bottom margin was not overridden") }
  if ctx.page.margin.left != 13mm { panic("left margin was not overridden") }
  if ctx.page.margin.right != 12mm { panic("uniform margin was not retained") }
  if ctx.tokens.fonts.heading != "Noto Sans" { panic("heading font was not overridden") }
  if ctx.tokens.colors.accent != rgb("#1f4e79") { panic("accent color was not overridden") }
  if ctx.styles.body.justify { panic("body alignment was not overridden") }
  if ctx.styles.link.underline { panic("link underline was not overridden") }
  if ctx.styles.header.alignment != right { panic("header alignment was not overridden") }
  if ctx.styles.section.space_after_heading != 0.4em { panic("section heading spacing was not overridden") }
  if ctx.styles.highlight.bullet != "◆" { panic("highlight bullet was not overridden") }
  if not ctx.styles.entry.allow_page_break { panic("entry page breaking was not overridden") }
}
#let theme = (layout: (family: "classic", header: checked-header))
"##,
    );
    write_theme_toml(
        directory.path(),
        "settings",
        "[style.page.margin]\ntop = \"13mm\"\nright = \"13mm\"\nbottom = \"13mm\"\nleft = \"13mm\"\n",
    );
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let rendered = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("settings".into()),
                style: sheet(serde_json::json!({
                    "page": {"margin": {"top": "10mm", "right": "12mm", "bottom": "12mm", "left": "13mm"}},
                    "fonts": {"heading": "Noto Sans"},
                    "colors": {"accent": "#1f4e79"},
                    "text": {"align": "left"},
                    "links": {"underline": false},
                    "header": {"align": "right"},
                    "lists": {"bullet": "◆"},
                    "spacing": {"heading_gap": "0.4em"},
                    "entry": {"keep_together": false}
                })),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap();

    assert!(rendered.bytes.starts_with(b"%PDF-"));
}

#[test]
fn project_theme_wins_and_settings_override_theme_defaults() {
    let directory = tempdir().unwrap();
    let project = directory.path().join("project");
    let user = directory.path().join("user");
    write_theme(
        &project,
        "oxford",
        r#"
#import "/.cac/base.typ" as base
#let checked-header(ctx) = {
  if ctx.styles.entry.space_after != 2em { panic("settings did not override theme") }
  read("assets/label.txt")
}
#let theme = (layout: (family: "classic", header: checked-header))
"#,
    );
    write_theme_toml(&project, "oxford", "[style.spacing]\nentry = \"1em\"\n");
    fs::create_dir_all(project.join("themes/oxford/assets")).unwrap();
    fs::write(
        project.join("themes/oxford/assets/label.txt"),
        "Project theme",
    )
    .unwrap();
    write_theme(&user, "oxford", "#let broken =");
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let rendered = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(project),
            user_dir: Some(user),
            settings: Settings {
                theme: Some("oxford".into()),
                style: sheet(serde_json::json!({"spacing": {"entry": "2em"}})),
                ..Settings::default()
            },
        },
    )
    .unwrap();

    assert_eq!(rendered.theme, "oxford");
    assert_eq!(rendered.theme_source, ThemeSource::Project);
    assert!(rendered.bytes.starts_with(b"%PDF-"));
}

#[test]
fn theme_contract_accepts_partial_overrides_without_a_version() {
    let directory = tempdir().unwrap();
    write_theme(directory.path(), "custom", "#let theme = (layout: (:))");
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let rendered = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("custom".into()),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap();
    assert!(rendered.bytes.starts_with(b"%PDF-"));
}

#[test]
fn user_theme_is_used_when_project_theme_is_absent() {
    let directory = tempdir().unwrap();
    let project = directory.path().join("project");
    let user = directory.path().join("user");
    write_theme(
        &user,
        "oxford",
        "#import \"/.cac/base.typ\" as base\n#let theme = (layout: (family: \"classic\"))",
    );
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let rendered = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(project),
            user_dir: Some(user),
            settings: Settings {
                theme: Some("oxford".into()),
                ..Settings::default()
            },
        },
    )
    .unwrap();

    assert_eq!(rendered.theme_source, ThemeSource::User);
}

#[test]
fn missing_theme_and_invalid_contract_have_actionable_errors() {
    let directory = tempdir().unwrap();
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let missing = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("missing".into()),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap_err();
    assert!(missing.to_string().contains("was not found"));

    write_theme(
        directory.path(),
        "invalid",
        "#let theme = (components: (:))",
    );
    let invalid = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("invalid".into()),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap_err();
    assert!(
        invalid
            .to_string()
            .contains("theme.typ must export `theme = (layout:")
    );
}

#[cfg(unix)]
#[test]
fn theme_assets_cannot_escape_through_symlinks() {
    use std::os::unix::fs::symlink;

    let directory = tempdir().unwrap();
    write_theme(
        directory.path(),
        "escape",
        r#"
#import "/.cac/base.typ" as base
#let unsafe-header(ctx) = read("assets/outside.txt")
#let theme = (layout: (family: "classic", header: unsafe-header))
"#,
    );
    fs::write(directory.path().join("outside.txt"), "outside").unwrap();
    fs::create_dir_all(directory.path().join("themes/escape/assets")).unwrap();
    symlink(
        directory.path().join("outside.txt"),
        directory.path().join("themes/escape/assets/outside.txt"),
    )
    .unwrap();
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let error = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("escape".into()),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap_err();

    assert!(error.to_string().contains("access denied"));
}

fn write_theme(root: &std::path::Path, name: &str, source: &str) {
    let directory = root.join("themes").join(name);
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("theme.typ"), source).unwrap();
}

/// Writes the theme's theme.toml: a `[theme]` table plus `style`.
fn write_theme_toml(root: &std::path::Path, name: &str, style: &str) {
    let directory = root.join("themes").join(name);
    fs::create_dir_all(&directory).unwrap();
    fs::write(
        directory.join("theme.toml"),
        format!("[theme]\nname = \"{name}\"\n\n{style}"),
    )
    .unwrap();
}

#[test]
fn pdf_is_valid_and_reproducible() {
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let first = render_pdf(&cv).unwrap();
    let second = render_pdf(&cv).unwrap();

    assert!(first.bytes.starts_with(b"%PDF-"));
    assert_eq!(first.pages, 1);
    assert_eq!(first.theme, "classic");
    assert_eq!(first.theme_source, ThemeSource::Embedded);
    assert_eq!(first.bytes, second.bytes);
}

#[test]
fn classic_typography_accepts_equivalent_settings_overrides() {
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let inherited = render_pdf(&cv).unwrap();
    let explicit = render_pdf_with_options(
        &cv,
        &RenderOptions {
            settings: Settings {
                root: Some("cv.md".into()),
                style: sheet(serde_json::json!({
                    "page": {
                        "paper": "us-letter",
                        "margin": {"top": "12.7mm", "right": "12.7mm", "bottom": "12.7mm", "left": "12.7mm"}
                    },
                    "fonts": {"body": "New Computer Modern"},
                    "text": {"size": "10pt", "leading": "0.65em"},
                    "spacing": {"section": "1.2em", "entry": "1.2em"}
                })),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap();

    assert_eq!(inherited.bytes, explicit.bytes);
}

#[test]
fn classic_left_can_be_rendered_as_an_installed_theme() {
    let directory = tempdir().unwrap();
    write_theme(
        directory.path(),
        "classic-left",
        include_str!("../../../themes/classic-left/theme.typ"),
    );
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let rendered = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("classic-left".into()),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap();

    assert_eq!(rendered.theme, "classic-left");
    assert_eq!(rendered.theme_source, ThemeSource::Project);
    assert_eq!(rendered.pages, 1);
    assert!(rendered.bytes.starts_with(b"%PDF-"));
}

#[test]
fn heading_levels_resolve_independent_typography() {
    let directory = tempdir().unwrap();
    write_theme(
        directory.path(),
        "headings",
        r#"
#import "/.cac/base.typ" as base
#let checked-header(ctx) = {
  if ctx.styles.heading_1.paragraph_spacing != 0.7em { panic("paragraph spacing was not inherited") }
  if ctx.styles.heading_1.space_before != 0.2em { panic("heading space before was not overridden") }
  if ctx.styles.heading_1.space_after != 0.3em { panic("heading space after was not overridden") }
  if ctx.styles.heading_5.weight != "bold" { panic("shared heading style was not inherited") }
  if ctx.styles.section.space_after_heading != 0.4em { panic("section heading gap was not overridden") }
  (ctx.components.heading)(ctx, 1, [Heading one])
  (ctx.components.heading)(ctx, 5, [Heading five])
}

#let theme = (layout: (family: "classic", header: checked-header))
"#,
    );
    write_theme_toml(
        directory.path(),
        "headings",
        "[style.text]\nparagraph_gap = \"0.7em\"\n\n[style.headings.name]\nspace_before = \"0.2em\"\nspace_after = \"0.3em\"\n\n[style.spacing]\nheading_gap = \"0.4em\"\n",
    );
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let rendered = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("headings".into()),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap();

    assert!(rendered.bytes.starts_with(b"%PDF-"));
}

#[test]
fn base_spacing_properties_resolve_independently() {
    let directory = tempdir().unwrap();
    write_theme(
        directory.path(),
        "bare",
        r#"
#import "/.cac/base.typ" as base
#let checked-header(ctx) = {
  if ctx.styles.body.line_spacing != 0.9em { panic("body leading was not overridden") }
  if ctx.styles.body.paragraph_spacing != 1.2em { panic("paragraph spacing changed") }
  for level in range(1, 6) {
    let style = ctx.styles.at("heading_" + str(level))
    if style.font_size != ctx.styles.body.font_size { panic("heading font size differs from base") }
    if style.line_spacing != 0.9em { panic("heading leading differs from body") }
    if style.space_before != 0pt { panic("heading space before changed") }
    let expected_after = if level == 1 { 1.2em } else { 0.65em }
    if style.space_after != expected_after { panic("heading space after changed") }
  }
  if ctx.styles.list.item_spacing != auto { panic("list spacing is not automatic") }
  if ctx.styles.section.space_before != 1.2em { panic("section space before changed") }
  if ctx.styles.section.space_after_heading != 0.65em { panic("section heading gap changed") }
  if ctx.styles.entry.space_after != 1.2em { panic("entry space after changed") }
  [Bare theme]
}
#let theme = (layout: (family: "classic", header: checked-header))
"#,
    );
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let rendered = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("bare".into()),
                style: sheet(serde_json::json!({"text": {"leading": "0.9em"}})),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap();

    assert!(rendered.bytes.starts_with(b"%PDF-"));
}

#[test]
fn preview_is_a_decodable_jpeg_with_intrinsic_dimensions_and_white_background() {
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    for (paper, dimensions) in [("us-letter", (612, 792)), ("a4", (595, 842))] {
        let options = RenderOptions {
            settings: Settings {
                style: sheet(serde_json::json!({"page": {"paper": paper}})),
                ..Default::default()
            },
            ..Default::default()
        };
        let (pdf, jpeg, width, height) =
            cac_render::render_pdf_and_preview_with_options(&cv, &options).unwrap();
        assert_eq!((width, height), dimensions);
        assert!(pdf.bytes.starts_with(b"%PDF-"));
        let decoded = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg)
            .unwrap()
            .to_rgb8();
        assert_eq!(decoded.dimensions(), dimensions);
        assert!(
            decoded
                .get_pixel(0, 0)
                .0
                .iter()
                .all(|channel| *channel >= 250)
        );
        assert!(
            decoded
                .pixels()
                .any(|pixel| pixel.0.iter().any(|channel| *channel < 128))
        );
    }
}

#[test]
fn theme_project_schema_requires_a_selected_theme_and_runtime_checks_equality() {
    let schema = cac_render::settings_schema();
    assert_eq!(
        schema["dependentRequired"]["themeProject"],
        serde_json::json!(["theme"])
    );
    for value in [
        serde_json::json!({"themeProject": "sample"}),
        serde_json::json!({"themeProject": "sample", "theme": "other"}),
        serde_json::json!({"themeProject": "../sample", "theme": "../sample"}),
    ] {
        let settings = serde_json::from_value(value).unwrap();
        assert!(Settings::validate(settings).is_err());
    }
    let settings = Settings::validate(
        serde_json::from_value(serde_json::json!({"themeProject": "sample", "theme": "sample"}))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(settings).unwrap()["themeProject"],
        "sample"
    );
}

#[test]
fn html_preserves_complete_metadata_and_prose_list_structure() {
    let cv = parse(
        include_str!("../../cac-io/tests/fixtures/flexible.md"),
        InputFormat::Markdown,
    )
    .unwrap();
    let html = render_html(&cv);
    for visible in [
        "Director, Data and AI",
        "Acme, Inc.",
        "Remote",
        "Example Press",
        "May 2023",
        "2022",
        "May 2023",
        "2021",
        "A paragraph after the list.",
        "Second line.",
    ] {
        assert!(html.contains(visible), "missing {visible}");
    }
    assert!(html.contains("<ol start=\"3\">"));
    assert!(html.contains("href=\"mailto:work@example.com\""));
    assert!(html.contains("href=\"https://example.com/paper\""));
    assert!(html.contains("<div class=\"prose\">An introduction before the jobs.</div>"));
    assert!(html.contains("&lt;tags&gt;"));
    assert!(html.contains("<br>"));
    let pdf = render_pdf(&cv).unwrap();
    assert!(pdf.bytes.starts_with(b"%PDF-"));
}

#[test]
fn themes_receive_open_section_kinds_and_ids_and_can_choose_layouts() {
    let cv = parse(
        "# An Nguyễn\n\n## Credentials\nKind: certifications\nId: credentials\n\n### Cloud Engineer\nDate: 2024\n\n- Passed the exam.\n\n## Community\nKind: community-awards\nId: local\n\n### Volunteer recognition\n",
        InputFormat::Markdown,
    ).unwrap();
    let directory = tempdir().unwrap();
    write_theme(
        directory.path(),
        "open-kinds",
        r#"
#import "/.cac/base.typ" as base
#let section(ctx, section) = {
  if section.id == "credentials" {
    assert.eq(section.kind, "certifications")
    assert.eq(section.entries.first().kind, "custom")
    base.section_table(ctx, section)
  } else {
    assert.eq(section.kind, "community-awards")
    base.section_flow(ctx, section)
  }
}
#let theme = (layout: (family: "classic", section: section))
"#,
    );
    render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("open-kinds".into()),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap();
    render_pdf(&cv).unwrap();
    let html = render_html(&cv);
    assert!(html.contains("Cloud Engineer"));
    assert!(html.contains("Volunteer recognition"));
}

#[test]
fn a_hex_heading_color_in_settings_renders_with_every_embedded_theme() {
    // The sparse settings layer carries no palette, so a concrete heading
    // color must register on its own instead of being looked up in one.
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    for slot in ["name", "section", "entry"] {
        let settings: Settings = serde_json::from_value(serde_json::json!({
            "style": { "headings": { slot: { "color": "#336699" } } }
        }))
        .unwrap();
        let rendered = render_pdf_with_options(
            &cv,
            &RenderOptions {
                settings,
                ..RenderOptions::default()
            },
        )
        .unwrap_or_else(|error| panic!("{slot} heading color: {error}"));
        assert!(rendered.bytes.starts_with(b"%PDF-"));
    }
}

#[test]
fn theme_errors_name_the_theme_file_and_line() {
    let directory = tempdir().unwrap();
    let theme = directory.path().join("themes").join("broken");
    fs::create_dir_all(&theme).unwrap();
    fs::write(
        theme.join("theme.typ"),
        "// a broken header hook\n#let theme = (layout: (family: \"classic\", header: (ctx) => missing-value))\n",
    )
    .unwrap();
    let cv = parse(STARTER_MARKDOWN, InputFormat::Markdown).unwrap();
    let error = render_pdf_with_options(
        &cv,
        &RenderOptions {
            project_dir: Some(directory.path().into()),
            settings: Settings {
                theme: Some("broken".into()),
                ..Settings::default()
            },
            ..RenderOptions::default()
        },
    )
    .unwrap_err()
    .to_string();
    let expected = format!("{}:2:", theme.join("theme.typ").display());
    assert!(error.contains(&expected), "{error}");
    assert!(
        error.contains("error: unknown variable: missing-value"),
        "{error}"
    );
    assert!(!error.contains("SourceDiagnostic"), "{error}");
    assert!(!error.contains("--root"), "{error}");
}
