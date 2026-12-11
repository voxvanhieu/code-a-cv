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
