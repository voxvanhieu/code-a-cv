//! Every .cac/settings.json in docs/examples resolves to the style sheet it
//! spells out, and unknown keys report their path.

use cac_render::{Settings, StyleOverrides, resolve_layered};

fn resolve_settings(source: &str) -> cac_render::ResolvedStyle {
    let settings = serde_json::from_str::<Settings>(source).expect("settings parse");
    resolve_layered(None, &settings.style_layer()).expect("resolve")
}

#[test]
fn complete_cv_settings_resolve_to_the_full_sheet() {
    let example = std::fs::read_to_string("../../docs/examples/complete-cv/.cac/settings.json")
        .expect("example settings");
    let resolved = resolve_settings(&example);
    let modern = resolve_settings(
        r##"{
            "$schema": ".cac/settings.schema.json",
            "root": "Ada_Lovelace.md",
            "naming": "Ada_Lovelace_CompleteCV",
            "theme": "classic",
            "style": {
                "page": { "paper": "a4", "margin": { "top": "16mm", "right": "16mm", "bottom": "16mm", "left": "16mm" } },
                "fonts": { "body": "Libertinus Serif", "heading": "Libertinus Serif" },
                "colors": { "text": "#000000", "muted": "#aaaaaa", "accent": "#000000" },
                "text": { "size": "9.5pt", "leading": "0.6em", "paragraph_gap": "1.2em", "align": "justified" },
                "header": { "align": "left", "rule": "none" },
                "headings": { "name": {}, "section": { "size": null, "weight": "bold", "color": "text", "transform": "none", "rule": "none", "space_before": "0pt", "space_after": "0.65em" }, "entry": {} },
                "spacing": { "section": "1.1em", "entry": "0.9em", "item": null },
                "lists": { "bullet": "•" },
                "links": { "underline": true },
                "entry": { "date_position": "right", "subtitle_style": "italic", "keep_together": true },
                "locale": "en"
            }
        }"##,
    );
    assert_eq!(resolved, modern);
}

#[test]
fn customized_layout_settings_resolve_to_the_full_sheet() {
    let example =
        std::fs::read_to_string("../../docs/examples/customized-layout/.cac/settings.json")
            .expect("example settings");
    let resolved = resolve_settings(&example);
    let modern = resolve_settings(
        r##"{
            "$schema": ".cac/settings.schema.json",
            "root": "cv.yaml",
            "naming": "Ada_Lovelace_CustomizedLayout",
            "theme": "table-layout",
            "style": {
                "page": { "paper": "a4", "margin": { "top": "16mm", "right": "16mm", "bottom": "16mm", "left": "16mm" } },
                "colors": { "accent": "#1f4e79" },
                "text": { "size": "9.5pt", "align": "left" },
                "header": { "align": "left" },
                "spacing": { "section": "1.2em", "heading_gap": "0.5em" }
            }
        }"##,
    );
    assert_eq!(resolved, modern);
}

#[test]
fn plain_examples_resolve_to_the_defaults() {
    for directory in [
        "basic-markdown",
        "job-specific-cv",
        "json-resume-import",
        "format-conversion",
        "structured-formats",
    ] {
        let source = std::fs::read_to_string(format!(
            "../../docs/examples/{directory}/.cac/settings.json"
        ))
        .expect("example settings");
        let resolved = resolve_settings(&source);
        assert_eq!(
            resolved,
            cac_render::defaults(),
            "{directory} has no style keys"
        );
    }
}

#[test]
fn an_unknown_style_key_reports_its_path() {
    let error = serde_json::from_str::<StyleOverrides>(r##"{"spacing": {"gutter": "1em"}}"##)
        .expect_err("unknown keys are errors")
        .to_string();
    assert!(error.contains("gutter"), "{error}");
}

#[test]
fn theme_toml_layers_over_defaults_and_settings_win() {
    let theme: StyleOverrides =
        toml::from_str("[colors]\naccent = \"#1f4e79\"\n\n[header]\nalign = \"center\"\n").unwrap();
    let settings: StyleOverrides =
        serde_json::from_str(r##"{"header": {"align": "left"}}"##).unwrap();
    let resolved = cac_render::resolve(&theme, &settings).unwrap();
    assert_eq!(resolved.colors.accent, "#1f4e79", "theme over defaults");
    assert_eq!(
        resolved.header.align,
        cac_render::HeaderAlign::Left,
        "settings over theme"
    );
    assert_eq!(
        resolved.text.size,
        cac_render::Length::new(10.0, cac_render::LengthUnit::Pt),
        "defaults fill the rest"
    );
}

#[test]
fn toml_and_json_spellings_merge_alike() {
    let from_toml: StyleOverrides =
        toml::from_str("[colors]\naccent = \"#1f4e79\"\n\n[text]\nalign = \"left\"\n").unwrap();
    let from_json: StyleOverrides =
        serde_json::from_str(r##"{"colors": {"accent": "#1f4e79"}, "text": {"align": "left"}}"##)
            .unwrap();
    assert_eq!(from_toml, from_json, "the style table is format-agnostic");
}
