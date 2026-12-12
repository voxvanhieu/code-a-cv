//! theme.toml: style values, theme components, and fallbacks.

use std::fs;
use std::path::Path;

use cac_io::{InputFormat, parse};
use cac_render::{
    RenderOptions, Settings, find_theme, render_pdf_with_options, resolve_components,
    resolved_style_with_theme,
};
use tempfile::tempdir;

const THEME_TYP: &str =
    "#import \"/.cac/base.typ\" as base\n#let theme = (layout: base.families.classic)\n";

fn write_theme(root: &Path, name: &str, manifest: &str, files: &[(&str, &str)]) {
    let directory = root.join("themes").join(name);
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("theme.typ"), THEME_TYP).unwrap();
    fs::write(directory.join("theme.toml"), manifest).unwrap();
    for (path, source) in files {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
}

fn options(root: &Path, theme: &str) -> RenderOptions {
    RenderOptions {
        project_dir: Some(root.into()),
        settings: Settings {
            theme: Some(theme.into()),
            ..Settings::default()
        },
        ..RenderOptions::default()
    }
}

const METRICS_CV: &str =
    "# Ada\n\n## Numbers {.metrics .custom}\n\n### Latency\nValue: 40%\nLabel: lower p99\n";

#[test]
fn theme_style_sits_between_the_defaults_and_the_settings() {
    let directory = tempdir().unwrap();
    write_theme(
        directory.path(),
        "teal",
        "[theme]\nname = \"teal\"\n\n[style.colors]\naccent = \"#008080\"\n\n[style.fonts]\nbody = \"DejaVu Sans Mono\"\n",
        &[],
    );
    let mut options = options(directory.path(), "teal");
    let sheet = resolved_style_with_theme(&options).unwrap();
    assert_eq!(sheet.colors.accent, "#008080");
    assert_eq!(sheet.fonts.body, "DejaVu Sans Mono");

    options.settings.style =
        Some(serde_json::from_str(r##"{"colors": {"accent": "#ff0000"}}"##).unwrap());
    let sheet = resolved_style_with_theme(&options).unwrap();
    assert_eq!(
        sheet.colors.accent, "#ff0000",
        "settings win over the theme"
    );
    assert_eq!(sheet.fonts.body, "DejaVu Sans Mono");

    let cv = parse(METRICS_CV, InputFormat::Markdown).unwrap();
    assert!(render_pdf_with_options(&cv, &options).is_ok());
}

#[test]
fn a_theme_component_draws_its_sections_with_their_fields() {
    let directory = tempdir().unwrap();
    let manifest = "[theme]\nname = \"numbers\"\n\n[components.metrics]\ndescription = \"Big numbers\"\nfields = [\"value\", \"label\"]\nrender = \"components/metrics.typ\"\n";
    write_theme(
        directory.path(),
        "numbers",
        manifest,
        &[(
            "components/metrics.typ",
            "#let render(ctx, section) = panic(\"metrics drew \" + section.entries.first().fields.value)\n",
        )],
    );
    let cv = parse(METRICS_CV, InputFormat::Markdown).unwrap();
    let error = render_pdf_with_options(&cv, &options(directory.path(), "numbers"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("metrics drew 40%"), "{error}");
    assert!(error.contains("components/metrics.typ:1:"), "{error}");

    write_theme(
        directory.path(),
        "numbers",
        manifest,
        &[(
            "components/metrics.typ",
            "#let render(ctx, section) = for entry in section.entries [#entry.fields.value #entry.fields.label]\n",
        )],
    );
    let rendered = render_pdf_with_options(&cv, &options(directory.path(), "numbers")).unwrap();
    assert!(rendered.bytes.starts_with(b"%PDF-"));
}

#[test]
fn a_missing_component_falls_back_and_says_so() {
    let directory = tempdir().unwrap();
    write_theme(
        directory.path(),
        "plain",
        "[theme]\nname = \"plain\"\n",
        &[],
    );
    let cv = parse(METRICS_CV, InputFormat::Markdown).unwrap();
    let options = options(directory.path(), "plain");
    let theme = find_theme(&options).unwrap();
    let declared = theme.components();
    let (resolved, notes) = resolve_components(&cv, "plain", Some(&declared));
    assert_eq!(resolved.sections[0].kind, cac_core::SectionKind::Custom);
    assert_eq!(
        notes,
        [
            "section `numbers` uses component `metrics`, which theme `plain` does not provide; using `custom` instead"
        ]
    );
    assert!(render_pdf_with_options(&cv, &options).is_ok());

    let notes = cac_render::component_notes(&cv, &theme);
    assert_eq!(notes.len(), 1, "{notes:?}");
}

#[test]
fn check_notes_fields_a_component_does_not_read() {
    let directory = tempdir().unwrap();
    write_theme(
        directory.path(),
        "numbers",
        "[theme]\nname = \"numbers\"\n\n[components.metrics]\nfields = [\"value\"]\nrender = \"metrics.typ\"\n",
        &[("metrics.typ", "#let render(ctx, section) = []\n")],
    );
    let cv = parse(METRICS_CV, InputFormat::Markdown).unwrap();
    let theme = find_theme(&options(directory.path(), "numbers")).unwrap();
    let notes = cac_render::component_notes(&cv, &theme);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].path, "sections[0].entries[0]");
    assert_eq!(
        notes[0].message,
        "entry `Latency` in section `numbers` has field `label`, which component `metrics` does not read"
    );
}

#[test]
fn manifest_mistakes_name_the_file() {
    let directory = tempdir().unwrap();
    let cases = [
        (
            "[theme]\nname = \"other\"\n",
            "does not match the theme folder `bad`",
        ),
        (
            "[theme]\nname = \"bad\"\n[components.skills]\nrender = \"s.typ\"\n",
            "component `skills` is native",
        ),
        (
            "[theme]\nname = \"bad\"\n[components.metrics]\nrender = \"../escape.typ\"\n",
            "must be a .typ file inside the theme",
        ),
        (
            "[theme]\nname = \"bad\"\n[components.metrics]\nrender = \"missing.typ\"\n",
            "render file `missing.typ` does not exist",
        ),
        (
            "[theme]\nname = \"bad\"\n[components.metrics]\nfields = [\"Value\"]\nrender = \"m.typ\"\n",
            "field `Value` must be written as `value`",
        ),
        (
            "[theme]\nname = \"bad\"\nauthor_url = \"ftp://x\"\n",
            "author_url `ftp://x` must start with https://",
        ),
        (
            "[theme]\nname = \"bad\"\n[layout.regions]\nmain = [\"*\", \"skills\"]\nsidebar = [\"skills\"]\n",
            "places `skills` in both `main` and `sidebar`",
        ),
        (
            "[theme]\nname = \"bad\"\n[layout.regions]\nmain = [\"*\"]\nside = [\"*\"]\n",
            "places `*` in both `main` and `side`",
        ),
        (
            "[theme]\nname = \"bad\"\ncolour = \"red\"\n",
            "theme.toml:3:1",
        ),
    ];
    for (manifest, expected) in cases {
        write_theme(directory.path(), "bad", manifest, &[("m.typ", "")]);
        let error = find_theme(&options(directory.path(), "bad"))
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{manifest}: {error}");
        assert!(error.contains("theme.toml"), "{error}");
    }
}
