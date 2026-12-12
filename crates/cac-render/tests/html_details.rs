//! The HTML output prints the typed details the PDF view lists for an
//! entry: a language's level and a reference's contact details.

use cac_render::render_html_for_sheet;

const DETAILS_CV: &str = r#"{
    "profile": { "name": "Ada Lovelace" },
    "sections": [
        {"id": "languages", "title": "Languages", "kind": "languages", "entries": [
            {"type": "language", "name": "French", "proficiency": "B2"}
        ]},
        {"id": "references", "title": "References", "kind": "references", "entries": [
            {"type": "reference", "name": "Charles Babbage", "organization": "Analytical Engines",
             "role": "Inventor", "email": "charles@example.com", "phone": "+44 20 7946 0000",
             "note": "Available <on request>"}
        ]}
    ]
}"#;

#[test]
fn language_levels_and_reference_details_render() {
    let cv: cac_core::CvDocument = serde_json::from_str(DETAILS_CV).unwrap();
    let html = render_html_for_sheet(&cv, &cac_render::defaults());
    assert!(
        html.contains("<div class=\"proficiency\">B2</div>"),
        "{html}"
    );
    assert!(html.contains("<div class=\"reference-role\">Inventor</div>"));
    assert!(html.contains("href=\"mailto:charles@example.com\""));
    assert!(html.contains("+44 20 7946 0000"));
    assert!(
        html.contains("Available &lt;on request&gt;"),
        "the note is escaped"
    );
    assert_eq!(
        html.matches("Analytical Engines").count(),
        1,
        "the organization prints once, beside the name"
    );
}

#[test]
fn the_headline_renders_under_the_name() {
    let cv: cac_core::CvDocument = serde_json::from_str(
        r#"{"profile":{"name":"Ada Lovelace","headline":"Analyst & <engineer>"},"sections":[]}"#,
    )
    .unwrap();
    let html = render_html_for_sheet(&cv, &cac_render::defaults());
    assert!(
        html.contains(
            "</h1><p class=\"headline\" itemprop=\"jobTitle\">Analyst &amp; &lt;engineer&gt;</p>"
        ),
        "{html}"
    );
    let pdf = cac_render::render_pdf(&cv).unwrap();
    assert!(pdf.bytes.starts_with(b"%PDF-"));

    let without: cac_core::CvDocument =
        serde_json::from_str(r#"{"profile":{"name":"Ada"},"sections":[]}"#).unwrap();
    let html = render_html_for_sheet(&without, &cac_render::defaults());
    assert!(!html.contains("class=\"headline\""), "no headline, no row");
}

#[test]
fn the_education_score_renders() {
    let cv: cac_core::CvDocument = serde_json::from_str(
        r#"{"profile":{"name":"Ada"},"sections":[{"id":"education","title":"Education","kind":"education","entries":[{"type":"education","qualification":"BSc Mathematics","institution":"University of London","score":"3.9 GPA"}]}]}"#,
    )
    .unwrap();
    let html = render_html_for_sheet(&cv, &cac_render::defaults());
    assert!(
        html.contains("<div class=\"score\">3.9 GPA</div>"),
        "{html}"
    );
    let view = cac_render::test_render_view(&cv);
    let metadata = &view["sections"][0]["entries"][0]["metadata"];
    assert_eq!(
        metadata[0]["role"], "score",
        "the PDF view carries the score"
    );
    assert_eq!(metadata[0]["body"][0]["text"], "3.9 GPA");
}
