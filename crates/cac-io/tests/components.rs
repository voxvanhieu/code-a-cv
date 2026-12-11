//! Components: a section names the component it uses with `{.name}`, and
//! nothing is inferred from the language of its title.

use cac_core::{EntryKind, SectionKind};
use cac_io::{InputFormat, MarkdownStyle, parse, to_markdown_with_style};

fn markdown(source: &str) -> cac_core::CvDocument {
    parse(source, InputFormat::Markdown).unwrap()
}

fn error(source: &str) -> String {
    parse(source, InputFormat::Markdown)
        .unwrap_err()
        .to_string()
}

#[test]
fn a_component_works_under_a_title_in_any_language() {
    let cv = markdown(
        "# An\n\n## Kinh nghiệm {.experience}\n\n### Kỹ sư cao cấp, Acme {#acme}\nPeriod: 2021–Present\n\n- Giảm 40% độ trễ API\n",
    );
    let section = &cv.sections[0];
    assert_eq!(section.title, "Kinh nghiệm");
    assert_eq!(section.id, "kinh-nghiệm");
    assert_eq!(section.kind, SectionKind::Experience);
    let entry = &section.entries[0];
    assert_eq!(entry.id.as_deref(), Some("acme"));
    let EntryKind::Experience(experience) = &entry.kind else {
        panic!("an experience component defaults its entries to experience");
    };
    assert_eq!(experience.role.plain(), "Kỹ sư cao cấp");
    assert_eq!(experience.organization.plain(), "Acme");
}

#[test]
fn the_id_not_the_title_picks_the_default_component() {
    let cv = markdown(
        "# Ada\n\n## Experience\n\n## Work Experience\n\n## Kinh nghiệm\n\n## Langues {#languages}\n\n## Career\nId: projects\n",
    );
    let kinds: Vec<_> = cv
        .sections
        .iter()
        .map(|section| (section.id.as_str(), section.kind.clone()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("experience", SectionKind::Experience),
            // English that once meant experience is now just a title.
            ("work-experience", SectionKind::Custom),
            ("kinh-nghiệm", SectionKind::Custom),
            ("languages", SectionKind::Named("language".into())),
            ("projects", SectionKind::Projects),
        ]
    );
}

#[test]
fn theme_components_carry_their_fallbacks_and_round_trip() {
    let source =
        "# Ada\n\n## Numbers {.metrics .custom #numbers-2024}\n\n### Latency\n\n- 40% lower\n";
    let cv = markdown(source);
    let section = &cv.sections[0];
    assert_eq!(section.kind, SectionKind::Named("metrics".into()));
    assert_eq!(section.fallback, [SectionKind::Custom]);
    assert_eq!(section.id, "numbers-2024");

    for style in [MarkdownStyle::Compact, MarkdownStyle::Explicit] {
        let written = to_markdown_with_style(&cv, style);
        assert!(
            written.contains("## Numbers {.metrics .custom #numbers-2024}\n"),
            "{written}"
        );
        assert_eq!(markdown(&written), cv, "{style:?} round trip");
    }
}

#[test]
fn compact_writes_attributes_and_explicit_writes_field_lines() {
    let cv = markdown(
        "# Ada\n\n## Kinh nghiệm {.experience #work}\n\n### Engineer {#acme}\n\n## Skills\n\n- Rust\n",
    );
    let compact = to_markdown_with_style(&cv, MarkdownStyle::Compact);
    assert!(
        compact.contains("## Kinh nghiệm {.experience #work}\n"),
        "{compact}"
    );
    assert!(compact.contains("### Engineer {#acme}\n"), "{compact}");
    // The default needs no markup.
    assert!(compact.contains("## Skills\n\n"), "{compact}");

    let explicit = to_markdown_with_style(&cv, MarkdownStyle::Explicit);
    assert!(
        explicit.contains("## Kinh nghiệm\n\nKind: experience\nId: work\n"),
        "{explicit}"
    );
    assert!(explicit.contains("### Engineer {#acme}\n"), "{explicit}");
    for written in [compact, explicit] {
        assert_eq!(markdown(&written), cv);
    }
}

#[test]
fn heading_attributes_report_mistakes_with_their_line() {
    assert!(
        error("# Ada\n\n## Work {.Experience}\n")
            .contains("line 3: invalid heading attribute `.Experience`"),
    );
    assert!(error("# Ada\n\n## Work {#a #b}\n").contains("a heading takes one #id"));
    assert!(error("# Ada\n\n## Work {.experience}\nKind: custom\n").contains("duplicate `Kind`"));
    assert!(
        error("# Ada\n\n## Work\n\n### Engineer {.experience}\n")
            .contains("an entry heading takes only {#id}")
    );
    // Braces that are not attributes stay in the title.
    let cv = markdown("# Ada\n\n## Notes {draft}\n");
    assert_eq!(cv.sections[0].title, "Notes {draft}");
}

#[test]
fn a_theme_component_reads_every_key_as_a_field() {
    let cv = markdown(
        "# Ada\n\n## Numbers {.metrics .custom}\n\n### Latency\nValue: 40%\nLabel: lower p99\n\n- measured in 2024\n\n## Notes\n\n### Aside\nValue: stays prose\n",
    );
    let entry = &cv.sections[0].entries[0];
    assert_eq!(
        entry.fields.get("value"),
        Some(&cac_core::FieldValue::Text("40%".into()))
    );
    assert_eq!(
        entry.fields.get("label"),
        Some(&cac_core::FieldValue::Text("lower p99".into()))
    );
    // A native custom section keeps unknown keys as prose, as before.
    let aside = &cv.sections[1].entries[0];
    assert!(aside.fields.is_empty(), "{aside:?}");
    assert_eq!(markdown(&cac_io::to_markdown(&cv)), cv);
}

#[test]
fn a_heading_takes_the_id_its_file_gives_it() {
    use cac_io::heading_with_id;
    assert_eq!(
        heading_with_id("Experience", "experience").unwrap(),
        "Experience {#experience}"
    );
    assert_eq!(
        heading_with_id("Kinh nghiệm {.experience}", "experience").unwrap(),
        "Kinh nghiệm {.experience #experience}"
    );
    assert_eq!(
        heading_with_id("Results {.metrics .custom #results}", "results").unwrap(),
        "Results {.metrics .custom #results}"
    );
    assert!(
        heading_with_id("Talks {#speaking}", "talks")
            .unwrap_err()
            .contains("names its section `#speaking`, but the file name makes it `talks`")
    );
}

#[test]
fn a_heading_section_id_is_its_own_or_its_title_slug() {
    use cac_io::heading_section_id;
    assert_eq!(
        heading_section_id("Work History {.experience}").as_deref(),
        Some("work-history")
    );
    assert_eq!(
        heading_section_id("Kỹ năng {#skills}").as_deref(),
        Some("skills")
    );
    assert_eq!(heading_section_id("Skills").as_deref(), Some("skills"));
}

#[test]
fn replacing_a_profile_field_swaps_or_removes_its_value() {
    let mut cv = markdown(
        "# Ada Lovelace\nEmail: ada@example.com\nContact: [GitHub](https://github.com/ada)\nPronouns: she/her\n\n## Skills\n\n- Rust\n",
    );
    cac_io::replace_profile_field(&mut cv, "EMAIL", "lovelace@example.com", 2).unwrap();
    assert_eq!(cv.profile.email.as_deref(), Some("lovelace@example.com"));
    cac_io::replace_profile_field(&mut cv, "email", "", 2).unwrap();
    assert_eq!(cv.profile.email, None);
    cac_io::replace_profile_field(&mut cv, "contact", "[Site](https://ada.dev)", 2).unwrap();
    assert_eq!(cv.profile.contacts.len(), 1);
    assert_eq!(cv.profile.contacts[0].label, "Site");
    cac_io::replace_profile_field(&mut cv, "pronouns", "they/them", 2).unwrap();
    assert_eq!(
        cv.profile.fields.get("pronouns"),
        Some(&cac_core::FieldValue::Text("they/them".into()))
    );
    cac_io::replace_profile_field(&mut cv, "headline", "Engineer", 2).unwrap();
    assert_eq!(cv.profile.headline.as_deref(), Some("Engineer"));
    let error = cac_io::replace_profile_field(&mut cv, "website", "not a url", 7).unwrap_err();
    assert!(error.to_string().contains("line 7"), "{error}");
}

#[test]
fn the_writer_leaves_out_a_kind_the_section_implies() {
    let source = "# Ada\n\n## Experience\n\n### Engineer\nOrganization: Acme\nPeriod: 2020–2021\n\n### Talk {#talk}\nKind: custom\nVenue: RustConf\n\n### Side project\nKind: project\nPeriod: 2019–2020\n\n## Awards\n\n### Prize\nJury: Royal Society\n";
    let cv = markdown(source);
    for style in [MarkdownStyle::Explicit, MarkdownStyle::Compact] {
        let written = to_markdown_with_style(&cv, style);
        assert_eq!(markdown(&written), cv, "{written}");
        assert!(!written.contains("Kind: experience"), "{written}");
        assert!(!written.contains("Id: experience"), "{written}");
        assert!(written.contains("Kind: project"), "{written}");
        // Only open fields: the Kind line is what makes them fields.
        assert!(
            written.contains("Kind: custom\nVenue: RustConf"),
            "{written}"
        );
    }
}
