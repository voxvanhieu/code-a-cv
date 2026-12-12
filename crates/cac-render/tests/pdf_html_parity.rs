//! PDF and HTML show the same CV: every display string a built-in PDF
//! family prints also appears in the HTML page, and the profile fields
//! that used to be missing from one side or the other show in both.
//!
//! A new field the view hands the PDF themes fails this test until the
//! HTML renderer prints it too.

use std::fs;
use std::path::Path;

use cac_core::CvDocument;
use cac_render::{RenderOptions, Settings, render_html_with_options, test_pdf_text};
use serde_json::Value;
use tempfile::tempdir;

/// One of every typed field the model carries.
const FULL_CV: &str = r#"{
  "profile": {
    "name": "Ada Lovelace",
    "headline": "Analyst of engines",
    "photo": "ada.png",
    "email": "ada@example.com",
    "phone": "+44 20 7946 0000",
    "location": "London",
    "website": "https://ada.example/",
    "contacts": [{"label": "github.com/ada", "href": "https://github.com/ada"}],
    "summary": "Writes the first programs.",
    "fields": {"nationality": "British", "work-permit": true}
  },
  "sections": [
    {"id": "work", "title": "Experience", "kind": "experience", "entries": [
      {"type": "experience", "role": "Engineer", "organization": "Analytical Engines",
       "location": "Remote", "period": {"start": "2020-01", "end": "Present"},
       "highlights": ["Shipped the engine"], "content": "Led the build.",
       "fields": {"team": "Platform"}}
    ]},
    {"id": "education", "title": "Education", "kind": "education", "entries": [
      {"type": "education", "qualification": "BSc Mathematics", "institution": "University of London",
       "score": "First class", "period": {"start": "2016", "end": "2019"}}
    ]},
    {"id": "projects", "title": "Projects", "kind": "projects", "entries": [
      {"type": "project", "name": "Note G", "url": "https://noteg.example/", "date": "2021"}
    ]},
    {"id": "publications", "title": "Publications", "kind": "publications", "entries": [
      {"type": "publication", "title": "Sketch of the Engine", "publisher": "Scientific Memoirs",
       "date": "2023-05", "url": "https://memoirs.example/"}
    ]},
    {"id": "skills", "title": "Skills", "kind": "skills", "entries": [
      {"type": "skill-group", "name": "Languages", "skills": ["Rust", "SQL"]}
    ]},
    {"id": "languages", "title": "Languages", "kind": "languages", "entries": [
      {"type": "language", "name": "French", "proficiency": "B2"}
    ]},
    {"id": "references", "title": "References", "kind": "references", "entries": [
      {"type": "reference", "name": "Charles Babbage", "organization": "Royal Society",
       "role": "Inventor", "email": "charles@example.com", "phone": "+44 20 7946 0001",
       "note": "On request"}
    ]},
    {"id": "misc", "title": "Misc", "entries": [
      {"type": "custom", "heading": "Chess club", "date": "2022"},
      {"type": "text", "body": "Plays the harp"},
      {"type": "prose", "body": "Closing words."}
    ]}
  ]
}"#;

/// The fields one side or the other used to drop; both must print them.
const ONCE_MISSING: &[&str] = &[
    "Analyst of engines",
    "Writes the first programs.",
    "Nationality: British",
    "Work Permit: yes",
    "First class",
    "B2",
    "Inventor",
    "charles@example.com",
    "+44 20 7946 0001",
    "On request",
];

const FAMILIES: &[&str] = &["classic", "table", "compact", "sidebar"];

const MINIMAL_PNG: [u8; 69] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xFF, 0xFF, 0x3F,
    0x00, 0x05, 0xFE, 0x02, 0xFE, 0x0D, 0xEF, 0x46, 0xB8, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// A project with the photo and a theme for `family`.
fn project(root: &Path, family: &str) -> RenderOptions {
    fs::write(root.join("ada.png"), MINIMAL_PNG).unwrap();
    let theme = root.join(".cac/themes").join(family);
    fs::create_dir_all(&theme).unwrap();
    fs::write(
        theme.join("theme.typ"),
        format!("#let theme = (layout: (family: \"{family}\"))\n"),
    )
    .unwrap();
    RenderOptions {
        project_dir: Some(root.join(".cac")),
        user_dir: None,
        settings: serde_json::from_str::<Settings>(&format!(r#"{{"theme":"{family}"}}"#)).unwrap(),
    }
}

/// Text with every whitespace run removed: a PDF breaks lines and runs
/// where it likes, so only the characters are compared.
fn squeeze(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The text a reader sees on the HTML page: no style sheet, no tags, the
/// entities HTML escaping writes turned back into characters.
fn html_text(html: &str) -> String {
    let body = html.split("</style>").nth(1).unwrap_or(html);
    let mut text = String::new();
    let mut in_tag = false;
    for character in body.chars() {
        match character {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                text.push(' ');
            }
            _ if !in_tag => text.push(character),
            _ => {}
        }
    }
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}

/// Every display string in the view the PDF themes read.
fn view_strings(view: &Value, out: &mut Vec<String>) {
    match view {
        Value::String(text) if !text.trim().is_empty() => out.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| view_strings(item, out)),
        Value::Object(map) => {
            for (key, value) in map {
                // Identifiers, kinds, roles, and links' targets are not
                // display text; structured dates print as `period`.
                if matches!(
                    key.as_str(),
                    "kind"
                        | "role"
                        | "id"
                        | "href"
                        | "tags"
                        | "structured_period"
                        | "date"
                        | "photo"
                ) {
                    continue;
                }
                view_strings(value, out);
            }
        }
        _ => {}
    }
}

#[test]
fn html_shows_everything_each_pdf_family_shows() {
    let cv: CvDocument = serde_json::from_str(FULL_CV).unwrap();
    let mut strings = Vec::new();
    view_strings(&cac_render::test_render_view(&cv), &mut strings);
    assert!(strings.len() > 30, "the walk found the view's text");

    for family in FAMILIES {
        let directory = tempdir().unwrap();
        let options = project(directory.path(), family);
        let pdf = squeeze(&test_pdf_text(&cv, &options).unwrap());
        let style = cac_render::resolved_style_with_theme(&options).unwrap();
        let html_page = render_html_with_options(&cv, &style, &options);
        let html = squeeze(&html_text(&html_page));
        for text in &strings {
            if pdf.contains(&squeeze(text)) {
                assert!(
                    html.contains(&squeeze(text)),
                    "the {family} PDF prints `{text}` but the HTML does not"
                );
            }
        }
        for text in ONCE_MISSING {
            assert!(
                pdf.contains(&squeeze(text)),
                "the {family} PDF prints `{text}`"
            );
            assert!(html.contains(&squeeze(text)), "the HTML prints `{text}`");
        }
        assert!(
            html_page.contains("<img class=\"photo\""),
            "the HTML embeds the photo"
        );
    }
}

/// How many times `needle` appears in `haystack`, whitespace ignored.
fn count(haystack: &str, needle: &str) -> usize {
    squeeze(haystack).matches(&squeeze(needle)).count()
}

#[test]
fn each_family_prints_a_referees_organization_once() {
    let cv: CvDocument = serde_json::from_str(FULL_CV).unwrap();
    for family in FAMILIES {
        let directory = tempdir().unwrap();
        let options = project(directory.path(), family);
        let pdf = test_pdf_text(&cv, &options).unwrap();
        assert_eq!(
            count(&pdf, "Royal Society"),
            1,
            "the {family} PDF prints the referee's organization once: {pdf}"
        );
    }
}

/// The full CV without the sections a form cannot place.
fn form_cv() -> CvDocument {
    let mut cv: Value = serde_json::from_str(FULL_CV).unwrap();
    cv["sections"]
        .as_array_mut()
        .unwrap()
        .retain(|section| section["kind"] != "references" && section["id"] != "misc");
    serde_json::from_value(cv).unwrap()
}

#[test]
fn the_form_family_prints_organizations_and_profile_fields() {
    let directory = tempdir().unwrap();
    let pdf = test_pdf_text(&form_cv(), &project(directory.path(), "form")).unwrap();
    assert_eq!(count(&pdf, "Analytical Engines"), 1, "{pdf}");
    assert_eq!(count(&pdf, "University of London"), 1, "{pdf}");
    assert!(squeeze(&pdf).contains("Nationality:British"), "{pdf}");
}

#[test]
fn the_pdf_text_helper_reads_what_the_page_prints() {
    let cv: CvDocument =
        serde_json::from_str(r#"{"profile":{"name":"Ada Lovelace"},"sections":[]}"#).unwrap();
    let text = test_pdf_text(&cv, &RenderOptions::default()).unwrap();
    assert!(squeeze(&text).contains("AdaLovelace"), "{text}");
}
