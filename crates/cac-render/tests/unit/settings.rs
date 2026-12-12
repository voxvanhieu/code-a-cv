use super::*;

#[test]
fn theme_project_must_match_selected_theme() {
    let settings = Settings {
        theme: Some("one".into()),
        theme_project: Some("two".into()),
        ..Settings::default()
    };
    assert!(matches!(
        Settings::validate(settings),
        Err(SettingsError::ThemeProjectMismatch)
    ));
}

#[test]
fn schema_includes_theme_project() {
    assert_eq!(
        settings_schema()["properties"]["themeProject"]["pattern"],
        "^[a-z0-9_-]+$"
    );
}

#[test]
fn schema_lists_every_setting_cac_reads() {
    // serde names every field it accepts when it rejects an unknown one.
    let error = serde_json::from_value::<Settings>(serde_json::json!({"unknown-key": 1}))
        .unwrap_err()
        .to_string();
    let accepted: Vec<&str> = error
        .split_once("expected one of ")
        .unwrap()
        .1
        .split(", ")
        .map(|name| name.trim_matches(|c: char| c == '`' || c.is_whitespace()))
        .collect();
    let schema = settings_schema();
    let mut listed: Vec<&str> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let mut accepted_sorted = accepted.clone();
    accepted_sorted.sort_unstable();
    listed.sort_unstable();
    assert_eq!(listed, accepted_sorted);
}

#[test]
fn schema_points_style_at_the_published_style_schema() {
    let schema = settings_schema();
    let reference = schema["properties"]["style"]["allOf"][0]["$ref"]
        .as_str()
        .unwrap();
    assert_eq!(
        reference,
        crate::style::style_schema_document()["$id"]
            .as_str()
            .unwrap()
    );
}
