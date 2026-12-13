//! The component catalog: what a section renders as.
//!
//! A section names its component with `{.name}` (or by its id). Native
//! components are the ones cac knows: every theme renders them, through the
//! base library when it adds nothing of its own. Any other name is a
//! theme's own component, declared in the theme's `theme.toml`.

use crate::SectionKind;

/// One native component: the name a CV writes and what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeComponent {
    pub name: &'static str,
    pub description: &'static str,
}

/// The native components every theme renders, by the name a CV uses for
/// them in `{.component}` or as a section id.
pub const NATIVE_COMPONENTS: [NativeComponent; 8] = [
    NativeComponent {
        name: "experience",
        description: "jobs: role, organization, period, location, highlights",
    },
    NativeComponent {
        name: "education",
        description: "studies: qualification, institution, period, location, highlights",
    },
    NativeComponent {
        name: "projects",
        description: "projects: name, period, url, highlights",
    },
    NativeComponent {
        name: "publications",
        description: "publications: title, publisher, date, url",
    },
    NativeComponent {
        name: "skills",
        description: "skill groups: a label and its skills as bullets",
    },
    NativeComponent {
        name: "languages",
        description: "spoken languages and proficiency",
    },
    NativeComponent {
        name: "references",
        description: "referees: name, role, contact",
    },
    NativeComponent {
        name: "custom",
        description: "anything else: headings, prose, and bullets",
    },
];

/// Whether `name` is a native component name.
pub fn is_native_component(name: &str) -> bool {
    NATIVE_COMPONENTS
        .iter()
        .any(|component| component.name == name)
}

/// The model kind for a component name: a native component, or a theme's
/// own component carried by name.
pub fn component_kind(name: &str) -> SectionKind {
    match name {
        "experience" => SectionKind::Experience,
        "education" => SectionKind::Education,
        "projects" => SectionKind::Projects,
        "publications" => SectionKind::Publications,
        "skills" => SectionKind::Skills,
        "languages" => SectionKind::Named("language".into()),
        "references" => SectionKind::Named("reference".into()),
        "custom" => SectionKind::Custom,
        other => SectionKind::Named(other.into()),
    }
}

/// The component name a kind is written as; the inverse of
/// [`component_kind`].
pub fn component_name(kind: &SectionKind) -> &str {
    match kind {
        SectionKind::Named(value) if value == "language" => "languages",
        SectionKind::Named(value) if value == "reference" => "references",
        other => other.as_str(),
    }
}

/// The native component whose entries take a core field that `custom`
/// entries lack, such as `experience` for `organization`. Messages use it to
/// suggest a section's component from the fields its entries carry, never
/// from the section's title.
pub fn component_for_field(key: &str) -> Option<&'static str> {
    match key {
        "organization" | "location" => Some("experience"),
        "institution" | "score" => Some("education"),
        "url" => Some("projects"),
        "publisher" => Some("publications"),
        "proficiency" => Some("languages"),
        "role" | "email" | "phone" | "note" => Some("references"),
        _ => None,
    }
}

/// Whether a section kind is a native component (rendered by every theme).
pub fn is_native_kind(kind: &SectionKind) -> bool {
    is_native_component(component_name(kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_native_name_round_trips_through_its_kind() {
        for component in NATIVE_COMPONENTS {
            let kind = component_kind(component.name);
            assert_eq!(component_name(&kind), component.name);
            assert!(is_native_kind(&kind));
        }
        assert!(!is_native_kind(&component_kind("metrics")));
    }

    #[test]
    fn a_theme_component_keeps_its_own_name() {
        let kind = component_kind("metrics");
        assert_eq!(kind, SectionKind::Named("metrics".into()));
        assert_eq!(component_name(&kind), "metrics");
        assert!(!is_native_component("metrics"));
        assert!(!is_native_component("Experience"));
    }
}
