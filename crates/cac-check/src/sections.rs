//! Field lines that a section's `custom` component turned into text. A
//! section whose heading names no component uses `custom` unless its id is
//! a native one, so `## Work Experience` with an `Organization:` line prints
//! that line as prose. The suggested component comes from the field, never
//! from the section's title.

use cac_core::{CvDocument, SectionKind, component_for_field, normalize_key};

use crate::{Diagnostic, Severity, diagnostic};

/// Warn about `Key: value` text in `custom` entries whose key is a core
/// field another native component takes.
pub(crate) fn fields_custom_entries_lack(cv: &CvDocument) -> Vec<Diagnostic> {
    let mut output = Vec::new();
    for (section_index, section) in cv.sections.iter().enumerate() {
        if section.kind != SectionKind::Custom {
            continue;
        }
        for (entry_index, entry) in section.entries.iter().enumerate() {
            let Some(content) = &entry.content else {
                continue;
            };
            let plain = content.plain();
            let Some((key, component)) = plain.lines().find_map(|line| {
                let key = field_line_key(line)?;
                Some((key, component_for_field(&normalize_key(key))?))
            }) else {
                continue;
            };
            output.push(diagnostic(
                "CAC105",
                Severity::Warning,
                &format!(
                    "`{key}:` prints as text, because section `{title}` uses `custom` entries, which have no such field; \
                     name the component on the heading, like `## {title} {{.{component}}}`",
                    title = section.title,
                ),
                &format!("sections[{section_index}].entries[{entry_index}]"),
            ));
        }
    }
    output
}

/// The key of a line written like a field, `Organization: Acme`.
fn field_line_key(line: &str) -> Option<&str> {
    let (key, value) = line.split_once(':')?;
    let key = key.trim();
    let valid = key.chars().next().is_some_and(char::is_alphabetic)
        && key
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-'));
    (valid && !value.starts_with("//")).then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_lines_need_a_plain_key() {
        assert_eq!(field_line_key("Organization: Acme"), Some("Organization"));
        assert_eq!(field_line_key("See https://example.com"), None);
        assert_eq!(field_line_key("https://example.com"), None);
        assert_eq!(field_line_key("- Organization: Acme"), None);
        assert_eq!(field_line_key("No colon here"), None);
    }
}
