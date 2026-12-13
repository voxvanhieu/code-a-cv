use cac_check::{Severity, check_content};
use cac_io::{InputFormat, parse};

#[test]
fn content_rules_report_stable_codes() {
    let source = "# Ada\n\nLondon\n\n## Experience\n\n### Engineer, Example\n2020–Present\n\n- Helped my team ship software\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();
    let diagnostics = check_content(&cv);
    let codes: Vec<_> = diagnostics.iter().map(|value| value.code).collect();

    assert!(codes.contains(&"CAC101"));
    assert!(codes.contains(&"CAC201"));
    assert!(codes.contains(&"CAC202"));
    assert!(codes.contains(&"CAC301"));
    assert!(
        diagnostics
            .iter()
            .all(|value| value.severity == Severity::Warning)
    );
}

#[test]
fn skill_names_do_not_trigger_result_measurement_rules() {
    let source = "# Ada\n\nada@example.com\n\n## Skills\n\n- Rust and PostgreSQL\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();

    assert!(check_content(&cv).is_empty());
}

#[test]
fn contact_omission_is_advisory_and_labeled_links_count_as_contact_methods() {
    let minimal = parse("# Anonymous", InputFormat::Markdown).unwrap();
    let diagnostics = check_content(&minimal);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].severity, Severity::Warning);
    for source in [
        "# A\nWebsite: https://example.com",
        "# A\nContact: [Work](mailto:a@example.com)",
    ] {
        assert!(check_content(&parse(source, InputFormat::Markdown).unwrap()).is_empty());
    }
}

#[test]
fn misspelled_and_renamed_entry_fields_suggest_the_core_field() {
    let source = "# Ada\n\nada@example.com\n\n## Experience\n\n### Engineer\nCompany: FinPay Asia\nPeriod: 2020 - 2022\n\n- Cut build time by 40%\n\n### Analyst\nOrganzation: Example Ltd\nLocaton: Hanoi\nPeriod: 2018 - 2020\n\n- Shipped 3 reports a week\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();
    let diagnostics: Vec<_> = check_content(&cv)
        .into_iter()
        .filter(|value| value.code == "CAC205")
        .collect();
    let messages: Vec<_> = diagnostics
        .iter()
        .map(|value| (value.path.as_str(), value.message.as_str()))
        .collect();
    assert_eq!(
        messages,
        [
            (
                "sections[0].entries[0]",
                "`Company:` is not a field of experience entries, so it prints as a plain label; did you mean `Organization:`?"
            ),
            (
                "sections[0].entries[1]",
                "`Organzation:` is not a field of experience entries, so it prints as a plain label; did you mean `Organization:`?"
            ),
            (
                "sections[0].entries[1]",
                "`Locaton:` is not a field of experience entries, so it prints as a plain label; did you mean `Location:`?"
            ),
        ]
    );
    assert!(
        diagnostics
            .iter()
            .all(|value| value.severity == Severity::Warning)
    );
}

#[test]
fn suggestions_follow_the_entry_kind() {
    let source = "# Ada\n\nada@example.com\n\n## Education\n\n### BSc\nUniversity: Example University\nPeriod: 2014 - 2018\n\n- Graduated top 5%\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();
    let messages: Vec<_> = check_content(&cv)
        .into_iter()
        .filter(|value| value.code == "CAC205")
        .map(|value| value.message)
        .collect();
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("`University:` is not a field of education entries"));
    assert!(messages[0].ends_with("did you mean `Institution:`?"));
}

#[test]
fn deliberate_open_fields_and_theme_components_stay_quiet() {
    let source = "# Ada\n\nada@example.com\nNationality: British\n\n## Experience\n\n### Engineer\nOrganization: Example\nTeam: Platform\nPeriod: 2020 - 2022\n\n- Cut build time by 40%\n\n## Results {.metrics .custom}\n\n### Latency\nCompany: Example\nValue: 40%\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();
    let codes: Vec<_> = check_content(&cv)
        .into_iter()
        .map(|value| value.code)
        .collect();
    assert!(!codes.contains(&"CAC205"), "{codes:?}");
    assert!(!codes.contains(&"CAC102"), "{codes:?}");
}

#[test]
fn profile_field_synonyms_suggest_the_profile_field() {
    let source =
        "# Ada\nEmail: ada@example.com\nWebsit: https://example.com\nTel: +44 20 7946 0000\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();
    let diagnostics: Vec<_> = check_content(&cv)
        .into_iter()
        .filter(|value| value.code == "CAC102")
        .collect();
    assert_eq!(diagnostics.len(), 2);
    assert!(diagnostics.iter().all(|value| value.path == "profile"));
    assert!(diagnostics[0].message.ends_with("did you mean `Website:`?"));
    assert!(diagnostics[1].message.ends_with("did you mean `Phone:`?"));
}

#[test]
fn a_lone_misspelled_field_line_kept_as_text_is_reported() {
    // With no known key beside it, the line is the entry's text, not a field.
    let source = "# Ada\n\nada@example.com\n\n## Experience\n\n### Engineer\nOrganzation: Acme\n\n- Cut build time by 40%\n\n## Languages {.languages}\n\n### English\nProficiency: Native\nLevl: C2\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();
    let messages: Vec<_> = check_content(&cv)
        .into_iter()
        .filter(|value| value.code == "CAC205")
        .map(|value| (value.path, value.message))
        .collect();
    assert_eq!(
        messages,
        [
            (
                "sections[0].entries[0]".to_owned(),
                "`Organzation:` is not a field of experience entries, so it prints as text; did you mean `Organization:`?".to_owned()
            ),
        ],
        "a language entry's short `Levl:` is too short to guess"
    );
}

#[test]
fn language_sections_are_native_and_checked() {
    let source = "# Ada\n\nada@example.com\n\n## Languages {.languages}\n\n### English\nProficiency: Native\nProficency: C2\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();
    let messages: Vec<_> = check_content(&cv)
        .into_iter()
        .filter(|value| value.code == "CAC205")
        .map(|value| value.message)
        .collect();
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].ends_with("did you mean `Proficiency:`?"));
}

#[test]
fn a_field_line_a_custom_section_printed_as_text_suggests_a_component() {
    let source = "# Ada\n\nada@example.com\n\n## Work Experience\n\n### Engineer\nOrganization: FinPay Asia\n\n- Cut build time by 40%\n\n## Certifications\n\n### AWS Solutions Architect\nIssued: 2022\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();
    let diagnostics: Vec<_> = check_content(&cv)
        .into_iter()
        .filter(|value| value.code == "CAC105")
        .collect();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].path, "sections[0].entries[0]");
    assert_eq!(
        diagnostics[0].message,
        "`Organization:` prints as text, because section `Work Experience` uses `custom` entries, which have no such field; name the component on the heading, like `## Work Experience {.experience}`"
    );
}

#[test]
fn sections_with_a_component_get_no_custom_hint() {
    let source = "# Ada\n\nada@example.com\n\n## Work Experience {.experience}\n\n### Engineer\nOrganization: FinPay Asia\n\n- Cut build time by 40%\n";
    let cv = parse(source, InputFormat::Markdown).unwrap();
    assert!(
        check_content(&cv)
            .iter()
            .all(|value| value.code != "CAC105")
    );
}
