//! Rendering a CV: PDF through Typst and HTML, with themes, style sheets and
//! project settings.

mod diagnostics;
mod html;
mod pdf;
mod settings;
mod shared;
mod style;
mod theme;
mod view;

pub use html::{render_html, render_html_for_sheet, render_html_with, render_html_with_options};
pub use pdf::{
    BASE_TYP_SOURCE, LAYOUT_TYP_SOURCE, MAIN_TYP_SOURCE, STYLE_TYP_SOURCE, settings_style_json,
    style_sheet_json, view_json,
};
pub use pdf::{
    EMBEDDED_THEME_NAMES, RenderError, RenderOptions, RenderedPdf, ThemeSource,
    embedded_theme_source, render_pdf, render_pdf_and_preview_with_options,
    render_pdf_with_options, test_pdf_text,
};
pub use settings::{
    DEFAULT_THEME, PageMargins, PageSettings, PaginationSettings, Settings, SettingsError,
    SpacingSettings, TypographySettings, settings_schema, validate_theme_name,
};

pub use theme::{
    ComponentNote, EMPTY_COMPONENT_REGISTRY, THEME_MANIFEST, ThemeInfo, component_notes,
    find_theme, parse_theme_manifest, read_theme_manifest, resolve_components,
    resolved_style_with_theme,
};

pub use shared::{SharedThemeArtifact, SharedThemeError, test_shared_theme};
pub use style::schema::{ComponentSpec, ThemeManifest, ThemeMeta};
pub use style::{
    ColorSpec, HeaderAlign, HeadingTransform, Length, LengthUnit, ResolvedStyle, RuleStyle,
    ShimmedSettings, StyleContractError, StyleOverrides, TextAlign, Weight, classic_family,
    defaults, resolve_layered, resolved_style_for, shim, style_schema_document,
    theme_schema_document,
};
// The two-layer fold; the module and the function share a name, so the
// function takes its own path.
pub use style::resolve::resolve;
pub use view::dates::{format_date_locale, format_event_locale, format_period_locale};
#[doc(hidden)]
pub use view::test_render_view;
pub use view::types::{
    InlineView, RichSlot, ViewContact, ViewDocument, ViewEntry, ViewProfile, ViewSection,
};

// The English-only `format_date` is gone: `view::dates` is the one
// formatter, and both renderers print its strings.
