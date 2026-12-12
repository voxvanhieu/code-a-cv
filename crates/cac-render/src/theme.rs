//! `theme.toml`: the one file a theme author writes about a theme.
//!
//! It names the theme, layers style values between the built-in defaults
//! and the user's settings, and declares the components the theme adds.
//! The renderer reads it from the theme's folder; a theme without one
//! (an older theme, or the embedded `classic`) renders as before.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use cac_core::{CvDocument, SectionKind, component_name, is_native_component};

use crate::pdf::{RenderError, RenderOptions, ThemeSource, resolve_theme};
use crate::style::schema::{ComponentSpec, ThemeManifest};

/// The manifest's file name inside a theme folder.
pub const THEME_MANIFEST: &str = "theme.toml";

/// A theme as a build would find it: where it lives and what its
/// `theme.toml` says, if it has one.
#[derive(Clone, Debug)]
pub struct ThemeInfo {
    pub name: String,
    pub source: ThemeSource,
    pub directory: Option<PathBuf>,
    pub manifest: Option<ThemeManifest>,
}

impl ThemeInfo {
    /// The components the theme adds, by name.
    pub fn components(&self) -> BTreeMap<String, ComponentSpec> {
        self.manifest
            .as_ref()
            .map(|manifest| manifest.components.clone())
            .unwrap_or_default()
    }
}

/// Find the theme the settings name, the way a PDF build does.
pub fn find_theme(options: &RenderOptions) -> Result<ThemeInfo, RenderError> {
    let settings = crate::Settings::validate(options.settings.clone())?;
    let name = settings.theme_name().to_owned();
    let resolved = resolve_theme(&name, options)?;
    let manifest = match &resolved.directory {
        Some(directory) => read_theme_manifest(directory, &name)?,
        None => None,
    };
    Ok(ThemeInfo {
        name,
        source: resolved.source,
        directory: resolved.directory,
        manifest,
    })
}

/// Read and check `theme.toml` in a theme folder; `None` when there is none.
pub fn read_theme_manifest(
    directory: &Path,
    name: &str,
) -> Result<Option<ThemeManifest>, RenderError> {
    let path = directory.join(THEME_MANIFEST);
    if !path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|source| RenderError::ThemeFile {
        path: path.display().to_string(),
        source,
    })?;
    let manifest = parse_theme_manifest(&text, &path.display().to_string())?;
    validate_manifest(&manifest, directory, name, &path)?;
    Ok(Some(manifest))
}

/// Parse `theme.toml` text; errors read `path:line:column: message`.
pub fn parse_theme_manifest(text: &str, label: &str) -> Result<ThemeManifest, RenderError> {
    toml::from_str(text).map_err(|error| {
        let place = error
            .span()
            .map(|span| {
                let (line, column) = line_column(text, span.start);
                format!("{label}:{line}:{column}")
            })
            .unwrap_or_else(|| label.to_owned());
        RenderError::ThemeManifest(format!("{place}: {}", error.message().trim()))
    })
}

fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |tail| tail.chars().count())
        + 1;
    (line, column)
}

fn validate_manifest(
    manifest: &ThemeManifest,
    directory: &Path,
    name: &str,
    path: &Path,
) -> Result<(), RenderError> {
    let fail = |message: String| {
        Err(RenderError::ThemeManifest(format!(
            "{}: {message}",
            path.display()
        )))
    };
    if manifest.theme.name != name {
        return fail(format!(
            "[theme] name `{}` does not match the theme folder `{name}`",
            manifest.theme.name
        ));
    }
    if let Some(url) = &manifest.theme.author_url
        && !(url.starts_with("https://") || url.starts_with("http://"))
    {
        return fail(format!(
            "author_url `{url}` must start with https:// or http://"
        ));
    }
    // Each section kind or id, and the `*` catch-all, belongs to one region,
    // so where a section lands never depends on the order regions are read.
    let mut placed = BTreeMap::<&str, &str>::new();
    for (region, items) in &manifest.layout.regions {
        for item in items {
            if let Some(other) = placed.insert(item, region)
                && other != region
            {
                return fail(format!(
                    "[layout.regions] places `{item}` in both `{other}` and `{region}`; list it in one region"
                ));
            }
        }
    }
    for (component, spec) in &manifest.components {
        if !valid_component_name(component) {
            return fail(format!(
                "component `{component}` needs a name of lowercase letters, digits and hyphens"
            ));
        }
        if is_native_component(component) {
            return fail(format!(
                "component `{component}` is native; every theme renders it, so declare only new components"
            ));
        }
        for field in &spec.fields {
            if cac_core::normalize_key(field) != *field {
                return fail(format!(
                    "component `{component}` field `{field}` must be written as `{}`",
                    cac_core::normalize_key(field)
                ));
            }
        }
        if !safe_relative_typ(&spec.render) {
            return fail(format!(
                "component `{component}` render `{}` must be a .typ file inside the theme, like \"components/{component}.typ\"",
                spec.render
            ));
        }
        if !directory.join(&spec.render).is_file() {
            return fail(format!(
                "component `{component}` render file `{}` does not exist",
                spec.render
            ));
        }
    }
    Ok(())
}

fn valid_component_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn safe_relative_typ(path: &str) -> bool {
    path.ends_with(".typ")
        && !path.contains(['\\', ':', '"'])
        && !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// The component registry of a theme that adds no components; theme
/// projects keep a copy on disk so `typst watch` compiles outside cac.
pub const EMPTY_COMPONENT_REGISTRY: &str =
    "// Generated by cac from theme.toml; do not edit.\n#let sections = (:)\n";

/// The generated Typst module (`/.cac/component-registry.typ`) that maps
/// each theme component to its `render` function. Empty for a theme that
/// adds none.
pub(crate) fn component_registry(components: &BTreeMap<String, ComponentSpec>) -> String {
    if components.is_empty() {
        return EMPTY_COMPONENT_REGISTRY.to_owned();
    }
    let mut source = String::from("// Generated by cac from theme.toml; do not edit.\n");
    for (index, spec) in components.values().enumerate() {
        source.push_str(&format!(
            "#import \"/.cac/{}\" as cac-component-{index}\n",
            spec.render
        ));
    }
    source.push_str("#let sections = (\n");
    for (index, name) in components.keys().enumerate() {
        source.push_str(&format!("  \"{name}\": cac-component-{index}.render,\n"));
    }
    source.push_str(")\n");
    source
}

/// Point every section at a component the theme renders. A section whose
/// component the theme lacks takes its first fallback the theme has; with
/// none, it keeps its name and the base library draws it like `custom`.
/// `components` is `None` for a theme without `theme.toml`, which may still
/// read section kinds in its own hooks, so only fallbacks are noted there.
pub fn resolve_components(
    cv: &CvDocument,
    theme: &str,
    components: Option<&BTreeMap<String, ComponentSpec>>,
) -> (CvDocument, Vec<String>) {
    let (resolved, notes) = resolve_components_at(cv, theme, components);
    (
        resolved,
        notes.into_iter().map(|note| note.message).collect(),
    )
}

/// A note about a section or entry, with its path in the document
/// (`sections[0].entries[1]`), the way `cac check` reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentNote {
    pub path: String,
    pub message: String,
}

fn resolve_components_at(
    cv: &CvDocument,
    theme: &str,
    components: Option<&BTreeMap<String, ComponentSpec>>,
) -> (CvDocument, Vec<ComponentNote>) {
    let mut resolved = cv.clone();
    let mut notes = Vec::new();
    let renders = |kind: &SectionKind| {
        let name = component_name(kind);
        is_native_component(name) || components.is_some_and(|map| map.contains_key(name))
    };
    for (index, section) in resolved.sections.iter_mut().enumerate() {
        if renders(&section.kind) {
            continue;
        }
        let path = format!("sections[{index}]");
        let wanted = component_name(&section.kind).to_owned();
        match section.fallback.iter().find(|kind| renders(kind)).cloned() {
            Some(used) => {
                notes.push(ComponentNote {
                    path,
                    message: format!(
                        "section `{}` uses component `{wanted}`, which theme `{theme}` does not provide; using `{}` instead",
                        section.id,
                        component_name(&used)
                    ),
                });
                section.kind = used;
                section.fallback.clear();
            }
            None if components.is_some() => notes.push(ComponentNote {
                path,
                message: format!(
                    "section `{}` uses component `{wanted}`, which theme `{theme}` does not provide; it renders as plain `custom` content",
                    section.id
                ),
            }),
            None => {}
        }
    }
    (resolved, notes)
}

/// What `cac check` says about components for the theme the settings
/// name: fallbacks a build will take, and entry fields a theme component
/// does not read.
pub fn component_notes(cv: &CvDocument, theme: &ThemeInfo) -> Vec<ComponentNote> {
    let components = theme.components();
    let declared = theme.manifest.as_ref().map(|_| &components);
    let (resolved, mut notes) = resolve_components_at(cv, &theme.name, declared);
    for (section_index, section) in resolved.sections.iter().enumerate() {
        let Some(spec) = components.get(component_name(&section.kind)) else {
            continue;
        };
        for (entry_index, entry) in section.entries.iter().enumerate() {
            for key in entry.fields.iter().map(|field| &field.key) {
                if !spec.fields.iter().any(|field| field == key) {
                    let heading = entry.kind.heading().0.plain();
                    notes.push(ComponentNote {
                        path: format!("sections[{section_index}].entries[{entry_index}]"),
                        message: format!(
                            "entry `{heading}` in section `{}` has field `{key}`, which component `{}` does not read",
                            section.id,
                            component_name(&section.kind)
                        ),
                    });
                }
            }
        }
    }
    notes
}

/// The resolved style sheet for a build: defaults, the theme's family and
/// its `theme.toml` `[style]`, then the settings. A theme that cannot be
/// found adds nothing, since an HTML build does not need it.
pub fn resolved_style_with_theme(
    options: &RenderOptions,
) -> Result<crate::ResolvedStyle, RenderError> {
    let settings = crate::Settings::validate(options.settings.clone())?;
    let name = settings.theme_name().to_owned();
    let manifest = match resolve_theme(&name, options) {
        Ok(resolved) => match &resolved.directory {
            Some(directory) => read_theme_manifest(directory, &name)?,
            None => None,
        },
        Err(RenderError::ThemeNotFound { .. }) => None,
        Err(error) => return Err(error),
    };
    let shimmed = crate::style::legacy::shim(&settings);
    let family = (name == "classic").then(crate::style::legacy::classic_family);
    let layer = match (family, manifest) {
        (family, Some(manifest)) => Some(crate::style::resolve::overlay(
            &family.unwrap_or_default(),
            &manifest.style,
        )),
        (family, None) => family,
    };
    crate::style::resolve::resolve_layered(layer.as_ref(), &shimmed)
        .map(|(sheet, _)| sheet)
        .map_err(|error| RenderError::Settings(crate::SettingsError::Style(error.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_maps_components_to_their_render_files() {
        let mut components = BTreeMap::new();
        components.insert(
            "metrics".to_owned(),
            ComponentSpec {
                render: "components/metrics.typ".into(),
                ..ComponentSpec::default()
            },
        );
        let source = component_registry(&components);
        assert!(source.contains("#import \"/.cac/components/metrics.typ\" as cac-component-0\n"));
        assert!(source.contains("\"metrics\": cac-component-0.render,"));
        assert!(component_registry(&BTreeMap::new()).contains("#let sections = (:)"));
    }

    #[test]
    fn manifest_errors_point_at_the_line() {
        let error = parse_theme_manifest("[theme]\nname = \"a\"\ncolour = 1\n", "theme.toml")
            .unwrap_err()
            .to_string();
        assert!(error.contains("theme.toml:3:1"), "{error}");
    }

    #[test]
    fn component_names_are_lowercase_words_joined_by_hyphens() {
        for name in ["metrics", "key-numbers", "top3"] {
            assert!(valid_component_name(name), "{name}");
        }
        for name in [
            "",
            "Metrics",
            "-metrics",
            "metrics-",
            "key_numbers",
            "kỹ-năng",
        ] {
            assert!(!valid_component_name(name), "{name}");
        }
    }

    #[test]
    fn render_files_stay_inside_the_theme() {
        assert!(safe_relative_typ("components/metrics.typ"));
        assert!(safe_relative_typ("metrics.typ"));
        for path in [
            "../metrics.typ",
            "components/../../x.typ",
            "/etc/metrics.typ",
            "./metrics.typ",
            "components//metrics.typ",
            "components\\metrics.typ",
            "C:metrics.typ",
            "metrics.typst",
            "metrics.typ\n",
        ] {
            assert!(!safe_relative_typ(path), "{path}");
        }
    }

    #[test]
    fn a_manifest_mistake_names_its_line_and_column() {
        let error = parse_theme_manifest("[theme]\nname = \"x\"\nfields = 3\n", "theme.toml")
            .unwrap_err()
            .to_string();
        assert!(error.contains("theme.toml:3:1"), "{error}");
    }
}
