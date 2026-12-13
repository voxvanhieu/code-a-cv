//! Open fields that look like a misspelled or renamed core field, such as
//! `Company:` or `Organzation:` where `Organization:` was meant. They parse
//! as open fields and print as a plain `Key: value` label, so a CV that
//! reads fine to its author silently loses its employer.

use cac_core::{CORE_FIELDS, CvDocument, FieldDef, FieldMap, FieldScope, SectionKind};

use crate::{Diagnostic, Severity, diagnostic};

/// Core fields written as their own `Key: value` line. The others are the
/// heading, the bullets, or structural keys a near miss would not mean.
const LINE_FIELDS: &[&str] = &[
    "address",
    "date",
    "email",
    "headline",
    "institution",
    "location",
    "note",
    "organization",
    "period",
    "phone",
    "photo",
    "proficiency",
    "publisher",
    "role",
    "score",
    "summary",
    "tags",
    "url",
    "website",
];

/// Common names for a core field, as people write them on a CV. Each maps
/// to the core fields it could mean, tried in order against the scope.
const SYNONYMS: &[(&str, &[&str])] = &[
    ("college", &["institution"]),
    ("company", &["organization"]),
    ("dates", &["period", "date"]),
    ("duration", &["period"]),
    ("e-mail", &["email"]),
    ("employer", &["organization"]),
    ("firm", &["organization"]),
    ("gpa", &["score"]),
    ("grade", &["score"]),
    ("homepage", &["url", "website"]),
    ("level", &["proficiency"]),
    ("link", &["url", "website"]),
    ("mail", &["email"]),
    ("mobile", &["phone"]),
    ("org", &["organization"]),
    ("organisation", &["organization", "institution"]),
    ("school", &["institution"]),
    ("tel", &["phone"]),
    ("telephone", &["phone"]),
    ("university", &["institution"]),
    ("web", &["url", "website"]),
    ("when", &["period", "date"]),
    ("workplace", &["organization"]),
    ("years", &["period"]),
];

/// Warn about open fields that look like a core field the part supports.
/// Sections with a theme's own component are skipped: there every
/// `Key: value` line is a field the theme reads.
pub(crate) fn misspelled_fields(cv: &CvDocument) -> Vec<Diagnostic> {
    let mut output = Vec::new();
    for (key, suggestion) in near_misses(&cv.profile.fields, |field| {
        field.scopes.contains(&FieldScope::Profile)
    }) {
        output.push(diagnostic(
            "CAC102",
            Severity::Warning,
            &message(key, "the profile", suggestion),
            "profile",
        ));
    }
    for (section_index, section) in cv.sections.iter().enumerate() {
        if matches!(section.kind, SectionKind::Named(_)) {
            continue;
        }
        for (entry_index, entry) in section.entries.iter().enumerate() {
            let kind = entry.kind.kind_name();
            for (key, suggestion) in
                near_misses(&entry.fields, |field| field.applies_to_entry_kind(kind))
            {
                output.push(diagnostic(
                    "CAC205",
                    Severity::Warning,
                    &message(key, &format!("{kind} entries"), suggestion),
                    &format!("sections[{section_index}].entries[{entry_index}]"),
                ));
            }
        }
    }
    output
}

fn message(key: &str, part: &str, suggestion: &FieldDef) -> String {
    format!(
        "`{}:` is not a field of {part}, so it prints as a plain label; did you mean `{}:`?",
        display_key(key),
        suggestion.label
    )
}

/// Each open field with the core field it most likely meant.
fn near_misses(
    fields: &FieldMap,
    applies: impl Fn(&FieldDef) -> bool,
) -> Vec<(&str, &'static FieldDef)> {
    let candidates: Vec<&'static FieldDef> = CORE_FIELDS
        .iter()
        .filter(|field| LINE_FIELDS.contains(&field.key) && applies(field))
        .collect();
    fields
        .iter()
        .filter_map(|field| {
            suggestion(&field.key, &candidates).map(|found| (field.key.as_str(), found))
        })
        .collect()
}

fn suggestion(key: &str, candidates: &[&'static FieldDef]) -> Option<&'static FieldDef> {
    if let Some((_, meant)) = SYNONYMS.iter().find(|(synonym, _)| *synonym == key) {
        return meant
            .iter()
            .find_map(|meant| candidates.iter().find(|field| field.key == *meant))
            .copied();
    }
    // Short keys are too easy to confuse (`Data:` is not `Date:`), so a
    // typo needs a key of five letters or more, and one edit per four.
    let allowed = key.chars().count() / 4;
    if allowed == 0 || key.chars().count() < 5 {
        return None;
    }
    candidates
        .iter()
        .map(|field| (distance(key, field.key), *field))
        .filter(|(edits, _)| *edits <= allowed.min(2))
        .min_by_key(|(edits, _)| *edits)
        .map(|(_, field)| field)
}

/// Levenshtein distance by characters.
fn distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (row, left_char) in left.chars().enumerate() {
        let mut current = vec![row + 1; right.len() + 1];
        for (column, right_char) in right.iter().enumerate() {
            let substitute = previous[column] + usize::from(left_char != *right_char);
            current[column + 1] = substitute
                .min(previous[column + 1] + 1)
                .min(current[column] + 1);
        }
        previous = current;
    }
    previous[right.len()]
}

/// `company` → `Company`, `start-date` → `Start date`, the way a CV spells it.
fn display_key(key: &str) -> String {
    let spaced = key.replace('-', " ");
    let mut characters = spaced.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => spaced,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_counts_single_edits() {
        assert_eq!(distance("organzation", "organization"), 1);
        assert_eq!(distance("locaton", "location"), 1);
        assert_eq!(distance("period", "period"), 0);
        assert_eq!(distance("", "url"), 3);
    }

    #[test]
    fn short_or_distant_keys_get_no_suggestion() {
        let candidates: Vec<&'static FieldDef> = CORE_FIELDS
            .iter()
            .filter(|field| LINE_FIELDS.contains(&field.key))
            .collect();
        assert!(suggestion("data", &candidates).is_none());
        assert!(suggestion("team", &candidates).is_none());
        assert!(suggestion("stack", &candidates).is_none());
        assert_eq!(
            suggestion("organzation", &candidates).map(|field| field.key),
            Some("organization")
        );
    }

    #[test]
    fn display_keys_read_like_the_source() {
        assert_eq!(display_key("company"), "Company");
        assert_eq!(display_key("start-date"), "Start date");
    }
}
