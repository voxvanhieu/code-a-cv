use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The theme used when the settings name none.
pub const DEFAULT_THEME: &str = "classic";

/// Project settings from `.cac/settings.json`: the CV root, the theme, and
/// layout overrides.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    #[serde(rename = "$schema", skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub naming: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(rename = "themeProject", skip_serializing_if = "Option::is_none")]
    pub theme_project: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<crate::style::StyleOverrides>,
    /// Explicit document date (YYYY-MM-DD) for deterministic builds that
    /// reference today(); never the wall clock.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_date: Option<String>,
}

/// Why settings could not be read or are not valid.
#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("could not read settings `{path}`: {source}")]
    Read {
        path: String,
        source: std::io::Error,
    },
    #[error("invalid settings in `{path}`: {source}")]
    Json {
        path: String,
        source: serde_json::Error,
    },
    #[error(
        "invalid theme name `{0}`; use lowercase ASCII letters, numbers, hyphens, or underscores"
    )]
    ThemeName(String),
    #[error("invalid style: {0}")]
    Style(String),
    #[error("invalid `document_date` value `{0}`; expected YYYY-MM-DD")]
    DocumentDate(String),
    #[error("invalid `root` value `{0}`; expected a CV file name without directory components")]
    Root(String),
    #[error("invalid `naming` value `{value}`: {source}")]
    Naming {
        value: String,
        source: cac_core::NamePatternError,
    },
    #[error("`theme` and `themeProject` must contain the same theme name")]
    ThemeProjectMismatch,
    #[error("in `{path}`: {source}")]
    Invalid {
        path: String,
        source: Box<SettingsError>,
    },
}

impl Settings {
    /// Read and validate settings from a JSON file.
    pub fn from_path(path: &Path) -> Result<Self, SettingsError> {
        let bytes = fs::read(path).map_err(|source| SettingsError::Read {
            path: path.display().to_string(),
            source,
        })?;
        let settings = serde_json::from_slice(&bytes).map_err(|source| SettingsError::Json {
            path: path.display().to_string(),
            source,
        })?;
        Self::validate(settings).map_err(|source| SettingsError::Invalid {
            path: path.display().to_string(),
            source: Box::new(source),
        })
    }

    /// Check settings and return them unchanged when they are valid.
    pub fn validate(settings: Self) -> Result<Self, SettingsError> {
        if let Some(root) = &settings.root
            && !valid_root(root)
        {
            return Err(SettingsError::Root(root.clone()));
        }
        if let Some(naming) = &settings.naming {
            parse_naming(naming)?;
        }
        if let Some(theme) = &settings.theme {
            validate_theme_name(theme)?;
        }
        if let Some(theme_project) = &settings.theme_project {
            validate_theme_name(theme_project)?;
            if settings.theme.as_deref() != Some(theme_project) {
                return Err(SettingsError::ThemeProjectMismatch);
            }
        }
        if let Some(date) = &settings.document_date {
            let valid = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok();
            if !valid {
                return Err(SettingsError::DocumentDate(date.clone()));
            }
        }
        if let Some(sheet) = &settings.style {
            crate::style::resolve::resolve_layered(None, sheet)
                .map_err(|error| SettingsError::Style(error.to_string()))?;
        }
        Ok(settings)
    }

    /// The settings' `style` sheet, the top layer over the theme.
    pub fn style_layer(&self) -> crate::style::StyleOverrides {
        self.style.clone().unwrap_or_default()
    }

    /// The file name pattern built CVs take: the settings' `naming`, or
    /// the CV's own file name.
    pub fn naming_pattern(&self) -> Result<cac_core::NamePattern, SettingsError> {
        match &self.naming {
            Some(naming) => parse_naming(naming),
            None => Ok(cac_core::NamePattern::default_pattern()),
        }
    }

    /// The theme the settings name, or [`DEFAULT_THEME`].
    pub fn theme_name(&self) -> &str {
        self.theme.as_deref().unwrap_or(DEFAULT_THEME)
    }
}

/// Read a `naming` pattern (the setting or `--naming`), naming the value
/// in the error.
pub fn parse_naming(naming: &str) -> Result<cac_core::NamePattern, SettingsError> {
    cac_core::NamePattern::parse(naming).map_err(|source| SettingsError::Naming {
        value: naming.to_owned(),
        source,
    })
}

fn valid_root(root: &str) -> bool {
    !root.is_empty() && !matches!(root, "." | "..") && !root.contains(['/', '\\'])
}

/// Check that a theme name uses only lowercase letters, digits, `-` and
/// `_`.
pub fn validate_theme_name(name: &str) -> Result<(), SettingsError> {
    let valid = !name.is_empty()
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        });
    if valid {
        Ok(())
    } else {
        Err(SettingsError::ThemeName(name.into()))
    }
}

/// The JSON Schema for `.cac/settings.json`.
pub fn settings_schema() -> serde_json::Value {
    serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://raw.githubusercontent.com/voxvanhieu/code-a-cv/main/settings.schema.json",
        "title": "Code a CV settings",
        "description": "Rendering and project settings for the cac command-line application.",
        "type": "object",
        "additionalProperties": false,
        "dependentRequired": { "themeProject": ["theme"] },
        "properties": {
            "$schema": {
                "type": "string",
                "format": "uri-reference",
                "description": "Location of this JSON Schema for editor validation and completion."
            },
            "root": {
                "type": "string",
                "pattern": "^(?!\\.{1,2}$)[^/\\\\]+$",
                "description": "CV source filename in the project folder (the one holding .cac/)."
            },
            "naming": {
                "type": "string",
                "minLength": 1,
                "description": "File name pattern for built CVs, without the extension. Text plus {token} or {token|filter} placeholders: tokens name, first, last, initials, file, variant, variant_leaf, tags, theme, locale, date or date:FORMAT (strftime); filters lower, upper, title, ascii, kebab, snake, pascal, slug. Example: {name|slug}_{variant}_{date:%Y%m%d}. The variant and --tags are appended when the pattern leaves them out."
            },
            "theme": {
                "type": "string",
                "pattern": "^[a-z0-9_-]+$",
                "description": "Embedded, project-local, or user-installed theme name."
            },
            "themeProject": {
                "type": "string",
                "pattern": "^[a-z0-9_-]+$",
                "description": "Theme under development; must equal theme."
            },
            "style": {
                "description": "The style sheet groups (page, fonts, colors, text, header, headings, spacing, lists, links, entry, locale) shared with theme.toml.",
                "allOf": [{ "$ref": "https://raw.githubusercontent.com/voxvanhieu/code-a-cv/main/crates/cac-render/schema/style.schema.json" }]
            },
            "document_date": {
                "type": "string",
                "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}$",
                "description": "The date Typst's today() returns, as YYYY-MM-DD, for reproducible builds."
            }
        }
    })
}

#[cfg(test)]
#[path = "../tests/unit/settings.rs"]
mod tests;
