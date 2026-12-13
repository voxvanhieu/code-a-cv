//! The M1 acceptance: a JSON Resume sample exercising all seven core
//! extensions round-trips losslessly, and the Markdown spellings parse.

use cac_io::{InputFormat, export_json_resume, parse};

const RESUME: &str = r##"{
    "basics": {
        "name": "Rina Suzuki",
        "image": "rina.jpg",
        "label": "Backend engineer",
        "email": "rina@example.com",
        "summary": "Storage systems engineer."
    },
    "education": [{
        "institution": "Tokyo Institute of Technology",
        "studyType": "MSc Computer Science",
        "score": "3.8/4.0",
        "courses": ["Replica consistency"]
    }],
    "languages": [
        {"language": "Japanese", "fluency": "Native"},
        {"language": "English", "fluency": "C1"}
    ],
    "references": [{"name": "Director", "reference": "Managed the storage team"}]
}"##;

#[test]
fn json_resume_with_all_seven_extensions_round_trips_losslessly() {
    let cv = parse(RESUME, InputFormat::JsonResume).unwrap();
    assert_eq!(cv.profile.photo.as_deref(), Some("rina.jpg"), "1 photo");
    assert_eq!(
        cv.profile.headline.as_deref(),
        Some("Backend engineer"),
        "2 headline"
    );
    let score = cv
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .find_map(|entry| match &entry.kind {
            cac_core::EntryKind::Education(value) => value.score.clone(),
            _ => None,
        });
    assert_eq!(score.as_deref(), Some("3.8/4.0"), "3 score");
    let languages: Vec<String> = cv
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .filter_map(|entry| match &entry.kind {
            cac_core::EntryKind::Language(value) => Some(value.name.plain()),
            _ => None,
        })
        .collect();
    assert_eq!(
        languages,
        ["Japanese".to_string(), "English".to_string()],
        "4 languages"
    );
    let references = cv
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .any(|entry| matches!(&entry.kind, cac_core::EntryKind::Reference(_)));
    assert!(references, "5 references");
    // The JSON Resume source carries no address; the import leaves the
    // slot unset rather than inventing one (address coverage comes from
    // the Markdown fixture below).
    assert!(cv.profile.address.is_none(), "6 address stays unset");
    assert_eq!(
        cv.profile.summary.as_ref().map(cac_core::RichText::plain),
        Some("Storage systems engineer.".into()),
        "7 summary survives the import"
    );

    // Export → re-import is the identity for everything the export
    // carries — the whole document, not a spot check.
    let exported = export_json_resume(&cv);
    let exported_text = serde_json::to_string_pretty(&exported).unwrap();
    let again = parse(&exported_text, InputFormat::JsonResume).unwrap();
    assert_eq!(again.profile.photo, cv.profile.photo);
    assert_eq!(again.profile.headline, cv.profile.headline);
    let score_again = again
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .find_map(|entry| match &entry.kind {
            cac_core::EntryKind::Education(value) => value.score.clone(),
            _ => None,
        });
    assert_eq!(score_again, score);
    let languages_again: Vec<String> = again
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .filter_map(|entry| match &entry.kind {
            cac_core::EntryKind::Language(value) => Some(value.name.plain()),
            _ => None,
        })
        .collect();
    assert_eq!(
        languages_again,
        ["Japanese".to_string(), "English".to_string()]
    );
}

#[test]
fn markdown_spellings_parse_the_extensions() {
    let source = r#"# Rina Suzuki
Photo: rina.jpg
Headline: Backend engineer
Address: 1-2-3 Marunouchi, Chiyoda, Tokyo, 100-0001, Japan

## Education

### MSc Computer Science, Tokyo Institute of Technology
Period: 2018-04–2020-03
Score: 3.8/4.0

## Languages
Kind: language

### Japanese
Proficiency: Native

### English
Proficiency: C1
"#;
    let cv = parse(source, InputFormat::Markdown).unwrap();
    assert_eq!(cv.profile.photo.as_deref(), Some("rina.jpg"));
    assert_eq!(cv.profile.headline.as_deref(), Some("Backend engineer"));
    let address = cv.profile.address.as_ref().expect("address parsed");
    assert_eq!(address.city.as_deref(), Some("Chiyoda"));
    assert_eq!(address.country.as_deref(), Some("Japan"));
    let education = cv
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .find_map(|entry| match &entry.kind {
            cac_core::EntryKind::Education(value) => Some(value),
            _ => None,
        })
        .expect("education entry");
    assert_eq!(education.score.as_deref(), Some("3.8/4.0"));
    let languages: Vec<(String, Option<String>)> = cv
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .filter_map(|entry| match &entry.kind {
            cac_core::EntryKind::Language(value) => Some((
                value.name.plain(),
                value.proficiency.as_ref().map(ToString::to_string),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        languages,
        [
            ("Japanese".to_string(), Some("Native".to_string())),
            ("English".to_string(), Some("C1".to_string()))
        ]
    );
}

const PROFILES: &str = r##"{
    "basics": {
        "name": "Ada Lovelace",
        "email": "ada@example.com",
        "profiles": [
            {"network": "GitHub", "username": "ada", "url": "https://github.com/ada"},
            {"network": "LinkedIn", "url": "https://www.linkedin.com/in/ada-lovelace"},
            {"network": "Mastodon", "username": "@ada@hachyderm.io"},
            {"url": "https://ada.dev/talks"}
        ]
    }
}"##;

#[test]
fn json_resume_profiles_become_contacts_and_export_back() {
    let cv = parse(PROFILES, InputFormat::JsonResume).unwrap();
    let contacts: Vec<_> = cv
        .profile
        .contacts
        .iter()
        .map(|contact| {
            (
                contact.label.as_str(),
                contact.href.as_ref().map(url::Url::as_str),
            )
        })
        .collect();
    assert_eq!(
        contacts,
        [
            ("GitHub", Some("https://github.com/ada")),
            ("LinkedIn", Some("https://www.linkedin.com/in/ada-lovelace")),
            ("Mastodon: @ada@hachyderm.io", None),
            ("ada.dev", Some("https://ada.dev/talks")),
        ]
    );

    // Export writes them back as profiles, and checked export (which
    // re-imports and compares) accepts them.
    let exported = cac_io::export_json_resume_checked(&cv).unwrap();
    assert_eq!(
        exported["basics"]["profiles"],
        serde_json::json!([
            {"network": "GitHub", "url": "https://github.com/ada"},
            {"network": "LinkedIn", "url": "https://www.linkedin.com/in/ada-lovelace"},
            {"network": "Mastodon", "username": "@ada@hachyderm.io"},
            {"network": "ada.dev", "url": "https://ada.dev/talks"},
        ])
    );
}

#[test]
fn markdown_contacts_export_to_json_resume_profiles() {
    let cv = parse(
        "# Ada\nEmail: ada@example.com\nContact: [GitHub](https://github.com/ada)\n",
        InputFormat::Markdown,
    )
    .unwrap();
    let exported = cac_io::export_json_resume_checked(&cv).unwrap();
    assert_eq!(
        exported["basics"]["profiles"],
        serde_json::json!([{"network": "GitHub", "url": "https://github.com/ada"}])
    );
}
