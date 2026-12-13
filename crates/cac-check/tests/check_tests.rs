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
