use std::fmt::{self, Write as _};
use std::fs;
use std::path::{Path, PathBuf};

use cac_core::CvDocument;
use image::ImageEncoder as _;
use thiserror::Error;
use typst::diag::{FileError, FileResult, Severity, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration, Label, Selector, Smart, Value};
use typst::introspection::{Introspector as _, MetadataElem};
use typst::syntax::{DiagSpan, FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::utils::PicoStr;
use typst::{Library, LibraryExt, World, WorldExt as _};
use typst_kit::fonts::{FontStore, embedded};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};

use crate::{Settings, SettingsError, validate_theme_name};

/// The Typst entry point that loads the theme and renders the CV.
pub const MAIN_TYP_SOURCE: &str = include_str!("typst/main.typ");
/// Shared Typst helpers that themes reach through `ctx.helpers`.
pub const BASE_TYP_SOURCE: &str = include_str!("typst/base.typ");
/// The Typst code that turns a resolved style sheet into page settings.
pub const STYLE_TYP_SOURCE: &str = include_str!("typst/style.typ");
/// The Typst layout families: classic, table, compact, sidebar and form.
pub const LAYOUT_TYP_SOURCE: &str = include_str!("typst/layout.typ");

const MAIN_TYP: &str = MAIN_TYP_SOURCE;
const BASE_TYP: &str = BASE_TYP_SOURCE;
const STYLE_TYP: &str = STYLE_TYP_SOURCE;
const LAYOUT_TYP: &str = LAYOUT_TYP_SOURCE;
/// Evaluates only the theme module and records whether it is a 0.3
/// component theme, for [`theme_exports_components`].
const PROBE_TYP: &str = "#import \"/.cac/theme.typ\": theme\n#metadata(type(theme) == dictionary and \"components\" in theme and \"layout\" not in theme) <cac-legacy-components>\n";
const CLASSIC_TYP: &str = include_str!("typst/themes/classic.typ");

/// The themes built into `cac`, available without installing anything.
pub const EMBEDDED_THEME_NAMES: &[&str] = &["classic"];

/// The Typst source of a built-in theme, or `None` for any other name.
pub fn embedded_theme_source(name: &str) -> Option<&'static str> {
    match name {
        "classic" => Some(CLASSIC_TYP),
        _ => None,
    }
}

/// Why a PDF could not be rendered.
#[derive(Debug, Error)]
pub enum RenderError {
    #[error("could not serialize renderer data: {0}")]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(
        "theme `{name}` was not found{searched}; run `cac theme list` to see the themes you have, or `cac theme install {name}` to download it",
        searched = searched_list(searched)
    )]
    ThemeNotFound {
        name: String,
        searched: Vec<PathBuf>,
    },
    #[error("could not read theme file `{path}`: {source}")]
    ThemeFile {
        path: String,
        source: std::io::Error,
    },
    #[error("could not load theme font `{path}`")]
    ThemeFont { path: String },
    /// A `theme.toml` that does not parse or names something wrong; the
    /// message starts with the file and line.
    #[error("{0}")]
    ThemeManifest(String),
    #[error("Typst compilation failed: {0}")]
    Compile(String),
    #[error("PDF export failed: {0}")]
    Pdf(String),
    #[error("preview image export failed: {0}")]
    Image(String),
}

/// Where the theme for a render was found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThemeSource {
    Project,
    User,
    Embedded,
}

impl fmt::Display for ThemeSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Project => "project",
            Self::User => "user",
            Self::Embedded => "embedded",
        })
    }
}

/// Where to look for themes and which settings to render with.
#[derive(Clone, Debug, Default)]
pub struct RenderOptions {
    /// The project's `.cac` directory
    pub project_dir: Option<PathBuf>,
    /// The user's `~/.cac` directory
    pub user_dir: Option<PathBuf>,
    pub settings: Settings,
}

/// A rendered PDF with its page count, pages that overflow, and the theme
/// that produced it.
#[derive(Debug)]
pub struct RenderedPdf {
    pub bytes: Vec<u8>,
    pub pages: usize,
    /// 1-based pages whose content extends beyond the page edge.
    pub overflow_pages: Vec<usize>,
    pub theme: String,
    pub theme_source: ThemeSource,
}

/// Render a CV to PDF with the default theme and settings.
pub fn render_pdf(cv: &CvDocument) -> Result<RenderedPdf, RenderError> {
    render_pdf_with_options(cv, &RenderOptions::default())
}

/// Render a CV to PDF with the given theme folders and settings.
pub fn render_pdf_with_options(
    cv: &CvDocument,
    options: &RenderOptions,
) -> Result<RenderedPdf, RenderError> {
    render_pdf_document(cv, options).map(|(pdf, _)| pdf)
}

/// Everything a PDF render needs before Typst runs: the theme, its
/// manifest, the resolved style, and the world serving it all.
struct Prepared {
    world: CacWorld,
    theme_name: String,
    source: ThemeSource,
    profile_name: String,
}

fn prepare(cv: &CvDocument, options: &RenderOptions) -> Result<Prepared, RenderError> {
    let settings = Settings::validate(options.settings.clone())?;
    let theme_name = settings.theme_name().to_owned();
    let resolved = resolve_theme(&theme_name, options)?;
    let manifest = match &resolved.directory {
        Some(directory) => crate::theme::read_theme_manifest(directory, &theme_name)?,
        None => None,
    };
    let components = manifest
        .as_ref()
        .map(|manifest| manifest.components.clone())
        .unwrap_or_default();
    let declared = manifest.as_ref().map(|_| &components);
    let (cv, notes) = crate::theme::resolve_components(cv, &theme_name, declared);
    for note in &notes {
        eprintln!("NOTE {note}");
    }
    let mut render_settings = settings;
    render_settings.root = None;
    render_settings.naming = None;
    render_settings.theme = None;
    render_settings.theme_project = None;
    let shimmed = crate::style::legacy::shim(&render_settings);
    let theme_uses_components = theme_exports_components(&resolved, &render_settings, options)?;
    if theme_uses_components {
        eprintln!(
            "NOTE legacy component themes are deprecated; migrate to layout hooks or theme.toml"
        );
    }
    let family = (theme_name == "classic" && !theme_uses_components)
        .then(crate::style::legacy::classic_family);
    // The theme layer: the family's values, then the theme's own
    // `[style]`; the user's settings still win over both.
    let theme_layer = match (family, manifest.as_ref()) {
        (family, Some(manifest)) => Some(crate::style::resolve::overlay(
            &family.unwrap_or_default(),
            &manifest.style,
        )),
        (family, None) => family,
    };
    let (style_sheet, advisories) =
        crate::style::resolve::resolve_layered(theme_layer.as_ref(), &shimmed).map_err(
            |error| RenderError::Settings(crate::settings::SettingsError::Style(error.to_string())),
        )?;
    for advisory in &advisories {
        eprintln!("NOTE {}", advisory.message);
    }
    let assets = collect_assets(
        cv.profile.photo.as_deref(),
        project_root(options).as_deref(),
    )?;
    // The view carries display strings, so it needs the sheet's locale.
    let view = crate::view::render_view_with_locale(&cv, &style_sheet.locale)?;
    let world = CacWorld::new(
        WorldInputs {
            json: view,
            settings: serde_json::to_vec(&render_settings)?,
            style: serde_json::to_vec_pretty(&style_sheet)?,
            // Sparse: only the keys settings set, with lengths already in
            // the (value, unit) form the bridge reads. Unset keys must not
            // clobber the family values beneath them.
            settings_style: serde_json::to_vec(&renderer_style_json(&shimmed.style))?,
            document_date: document_date_json(&render_settings),
            components: crate::theme::component_registry(&components),
        },
        &render_settings,
        &resolved,
        assets,
        options.project_dir.clone(),
    )?;
    Ok(Prepared {
        world,
        theme_name,
        source: resolved.source,
        profile_name: cv.profile.name.clone(),
    })
}

pub(crate) fn render_pdf_document(
    cv: &CvDocument,
    options: &RenderOptions,
) -> Result<(RenderedPdf, PagedDocument), RenderError> {
    let Prepared {
        world,
        theme_name,
        source,
        profile_name,
    } = prepare(cv, options)?;
    let warned = typst::compile::<PagedDocument>(&world);
    let document = warned
        .output
        .map_err(|errors| RenderError::Compile(format_diagnostics(&world, &errors)))?;
    let pages = document.pages().len();
    let overflow = crate::diagnostics::overflow_pages(document.pages());
    for page in &overflow {
        eprintln!("NOTE page {page} has content outside the page area");
    }
    let standards = PdfStandards::new(&[PdfStandard::A_2b])
        .map_err(|error| RenderError::Pdf(format!("{error:?}")))?;
    let pdf_options = PdfOptions {
        ident: Smart::Custom(format!("cac:{profile_name}")),
        creator: Smart::Custom(Some(format!("cac {}", env!("CARGO_PKG_VERSION")))),
        timestamp: Some(Timestamp::new_utc(
            Datetime::from_ymd_hms(2000, 1, 1, 0, 0, 0).expect("valid pinned timestamp"),
        )),
        standards,
        ..PdfOptions::default()
    };
    let bytes = typst_pdf::pdf(&document, &pdf_options)
        .map_err(|errors| RenderError::Pdf(format_diagnostics(&world, &errors)))?;
    Ok((
        RenderedPdf {
            bytes,
            pages,
            theme: theme_name,
            overflow_pages: overflow.clone(),
            theme_source: source,
        },
        document,
    ))
}

/// The text the rendered PDF prints, one text run per line, for tests
/// that compare what the PDF shows with what the HTML shows.
#[doc(hidden)]
pub fn test_pdf_text(cv: &CvDocument, options: &RenderOptions) -> Result<String, RenderError> {
    let (_, document) = render_pdf_document(cv, options)?;
    Ok(crate::diagnostics::page_text(document.pages()))
}

/// Render a CV to PDF and also return a JPEG preview of the first page,
/// with its width and height in pixels.
pub fn render_pdf_and_preview_with_options(
    cv: &CvDocument,
    options: &RenderOptions,
) -> Result<(RenderedPdf, Vec<u8>, u32, u32), RenderError> {
    let Prepared {
        world,
        theme_name,
        source,
        profile_name,
    } = prepare(cv, options)?;
    let document = typst::compile::<PagedDocument>(&world)
        .output
        .map_err(|errors| RenderError::Compile(format_diagnostics(&world, &errors)))?;
    let first_page = document
        .pages()
        .first()
        .ok_or_else(|| RenderError::Image("document has no pages".into()))?;
    let preview_options = typst_render::RenderOptions {
        pixel_per_pt: 1.0.into(),
        render_bleed: false,
    };
    let pixmap = typst_render::render(first_page, &preview_options);
    let width = pixmap.width();
    let height = pixmap.height();
    let rgba = pixmap.take();
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for pixel in rgba.as_chunks::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for channel in &pixel[..3] {
            rgb.push((u16::from(*channel) + 255 - alpha).min(255) as u8);
        }
    }
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
        .write_image(&rgb, width, height, image::ExtendedColorType::Rgb8)
        .map_err(|error| RenderError::Image(error.to_string()))?;
    let standards = PdfStandards::new(&[PdfStandard::A_2b])
        .map_err(|error| RenderError::Pdf(format!("{error:?}")))?;
    let pdf_options = PdfOptions {
        ident: Smart::Custom(format!("cac:{profile_name}")),
        creator: Smart::Custom(Some(format!("cac {}", env!("CARGO_PKG_VERSION")))),
        timestamp: Some(Timestamp::new_utc(
            Datetime::from_ymd_hms(2000, 1, 1, 0, 0, 0).expect("valid pinned timestamp"),
        )),
        standards,
        ..PdfOptions::default()
    };
    let bytes = typst_pdf::pdf(&document, &pdf_options)
        .map_err(|errors| RenderError::Pdf(format_diagnostics(&world, &errors)))?;
    let pages = document.pages().len();
    let overflow = crate::diagnostics::overflow_pages(document.pages());
    for page in &overflow {
        eprintln!("NOTE page {page} has content outside the page area");
    }
    Ok((
        RenderedPdf {
            bytes,
            pages,
            theme: theme_name,
            overflow_pages: overflow.clone(),
            theme_source: source,
        },
        jpeg,
        width,
        height,
    ))
}

/// Whether the theme's exported dictionary is a 0.3 component theme
/// (`components` without `layout`). Decided from the evaluated value, not
/// the source text, so a comment or string that mentions `components:`
/// changes nothing. Only themes on disk can be legacy.
fn theme_exports_components(
    resolved: &ResolvedTheme,
    settings: &Settings,
    options: &RenderOptions,
) -> Result<bool, RenderError> {
    if resolved.directory.is_none() {
        return Ok(false);
    }
    let mut world = CacWorld::new(
        WorldInputs {
            json: b"{}".to_vec(),
            settings: b"{}".to_vec(),
            style: b"{}".to_vec(),
            settings_style: b"{}".to_vec(),
            document_date: "null".into(),
            components: crate::theme::component_registry(&Default::default()),
        },
        settings,
        resolved,
        Default::default(),
        options.project_dir.clone(),
    )?;
    world.main_source = Source::new(world.main, PROBE_TYP.into());
    // A theme that fails to evaluate is reported by the real compile.
    let Ok(document) = typst::compile::<PagedDocument>(&world).output else {
        return Ok(false);
    };
    let label = Label::new(PicoStr::intern("cac-legacy-components")).expect("valid label");
    Ok(document
        .introspector()
        .query(&Selector::Label(label))
        .iter()
        .filter_map(|content| content.to_packed::<MetadataElem>())
        .any(|metadata| metadata.value == Value::Bool(true)))
}

/// `" in a/, b/ or the built-in themes"` for the not-found message.
fn searched_list(searched: &[PathBuf]) -> String {
    let mut places: Vec<String> = searched
        .iter()
        .map(|path| format!("`{}`", path.display()))
        .collect();
    places.push("the built-in themes".into());
    let last = places.pop().unwrap_or_default();
    if places.is_empty() {
        format!(" in {last}")
    } else {
        format!(" in {} or {last}", places.join(", "))
    }
}

pub(crate) struct ResolvedTheme {
    source_text: Option<String>,
    pub(crate) source: ThemeSource,
    pub(crate) directory: Option<PathBuf>,
    embedded_source: Option<&'static str>,
}

pub(crate) fn resolve_theme(
    name: &str,
    options: &RenderOptions,
) -> Result<ResolvedTheme, RenderError> {
    validate_theme_name(name)?;
    let mut searched = Vec::new();
    for (root, source) in [
        (options.project_dir.as_deref(), ThemeSource::Project),
        (options.user_dir.as_deref(), ThemeSource::User),
    ] {
        if let Some(root) = root {
            let directory = root.join("themes").join(name);
            searched.push(directory.clone());
            if directory.join("theme.typ").is_file() {
                return Ok(ResolvedTheme {
                    source_text: std::fs::read_to_string(directory.join("theme.typ")).ok(),
                    source,
                    directory: Some(directory),
                    embedded_source: None,
                });
            }
        }
    }
    if let Some(source) = embedded_theme_source(name) {
        Ok(ResolvedTheme {
            source_text: Some(source.to_string()),
            source: ThemeSource::Embedded,
            directory: None,
            embedded_source: Some(source),
        })
    } else {
        Err(RenderError::ThemeNotFound {
            name: name.into(),
            searched,
        })
    }
}

/// The view JSON the Typst bridge reads (`/.cac/cv.json`) — also what a
/// theme project's on-disk scaffold carries for `typst watch`.
pub fn view_json(cv: &CvDocument) -> String {
    String::from_utf8(crate::view::render_view(cv).unwrap_or_default()).unwrap_or_default()
}

/// The resolved style sheet JSON (`/.cac/style.json`) for a settings file
/// and theme — the same layering the PDF render path uses.
pub fn style_sheet_json(settings: &Settings, theme_name: &str) -> Result<String, SettingsError> {
    let sheet = crate::style::resolved_style_for(settings, theme_name)
        .map_err(|error| SettingsError::Style(error.to_string()))?;
    serde_json::to_vec_pretty(&sheet)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|error| SettingsError::Style(error.to_string()))
}

/// The sparse settings layer JSON (`/.cac/settings-style.json`), with
/// lengths already in the (value, unit) form the bridge reads.
pub fn settings_style_json(settings: &Settings) -> Result<String, SettingsError> {
    let shimmed = crate::style::legacy::shim(settings);
    serde_json::to_vec(&renderer_style_json(&shimmed.style))
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|error| SettingsError::Style(error.to_string()))
}

/// The sparse settings layer, renderer-ready: a `LengthSpec` serializes as
/// its authoring string (`"16mm"`), but the Typst bridge reads
/// `(value, unit)` pairs — so lengths convert here, once, in Rust, and no
/// string ever reaches a Typst `length()` helper.
fn renderer_style_json(style: &crate::style::schema::StyleOverrides) -> serde_json::Value {
    fn walk(value: serde_json::Value) -> serde_json::Value {
        match value {
            serde_json::Value::String(text) => {
                let spec: crate::style::schema::LengthSpec =
                    serde_json::from_value(serde_json::Value::String(text.clone()))
                        .expect("a string rebuilds a length spec");
                match spec.parse() {
                    Ok(length) => {
                        serde_json::to_value(length).unwrap_or(serde_json::Value::String(text))
                    }
                    Err(_) => serde_json::Value::String(text),
                }
            }
            serde_json::Value::Array(items) => {
                serde_json::Value::Array(items.into_iter().map(walk).collect())
            }
            serde_json::Value::Object(map) => serde_json::Value::Object(
                map.into_iter()
                    .filter(|(_, value)| !value.is_null())
                    .map(|(key, value)| (key, walk(value)))
                    .collect(),
            ),
            other => other,
        }
    }
    walk(serde_json::to_value(style).expect("style overrides serialize"))
}

/// The jail root for project files: the `.cac` directory's parent.
pub(crate) fn project_root(options: &RenderOptions) -> Option<PathBuf> {
    options
        .project_dir
        .as_deref()
        .and_then(|dir| dir.parent().map(Path::to_path_buf))
}

/// The pinned document date with its locale spellings, computed here so no
/// theme keeps a second era table: form themes print the 和暦 line from
/// this file instead of reading the clock.
fn document_date_json(settings: &Settings) -> String {
    let date = settings
        .document_date
        .as_deref()
        .and_then(|value| chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").ok());
    let payload = match date {
        Some(date) => {
            let point = cac_core::DatePoint::Full(date);
            serde_json::json!({
                "date": date.to_string(),
                "era": crate::view::dates::era_date_full(date),
                "japanese": crate::view::dates::format_date_locale("ja", &point),
            })
        }
        None => serde_json::json!({ "date": null, "era": null, "japanese": null }),
    };
    serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into())
}

/// Typst diagnostics as `file:line:column: severity: message` lines, with
/// hints and the call trace beneath, so a theme author sees where a
/// problem is instead of internal span ids.
fn format_diagnostics(world: &CacWorld, diagnostics: &[SourceDiagnostic]) -> String {
    let mut out = String::new();
    for diagnostic in diagnostics {
        if !out.is_empty() {
            out.push('\n');
        }
        let severity = match diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        match world.locate(diagnostic.span) {
            Some(location) => {
                let _ = write!(out, "{location}: {severity}: {}", diagnostic.message);
            }
            None => {
                let _ = write!(out, "{severity}: {}", diagnostic.message);
            }
        }
        // Hints about Typst's own command line do not apply inside cac.
        for hint in diagnostic
            .hints
            .iter()
            .filter(|hint| !hint.v.contains("--root"))
        {
            let _ = write!(out, "\n  hint: {}", hint.v);
        }
        for point in &diagnostic.trace {
            if let Some(location) = world.locate(point.span) {
                let _ = write!(out, "\n  {location}: {}", point.v);
            }
        }
    }
    out
}

/// The generated payloads the world serves, built once before compiling.
struct WorldInputs {
    json: Vec<u8>,
    settings: Vec<u8>,
    style: Vec<u8>,
    settings_style: Vec<u8>,
    document_date: String,
    /// `/.cac/component-registry.typ`: the theme's components, generated.
    components: String,
}

struct CacWorld {
    library: LazyHash<Library>,
    fonts: FontStore,
    main: FileId,
    main_source: Source,
    /// The project `.cac` directory, when one exists; on-disk bridge files
    /// there win over the embedded library, so author edits are real.
    project_cac: Option<PathBuf>,
    inputs: WorldInputs,
    document_date_value: Option<Datetime>,
    theme: ResolvedTheme,
    /// The only project files Typst may read: the paths the renderer itself
    /// collected (the document's photo), keyed by the view's spelling.
    assets: std::collections::BTreeMap<String, Bytes>,
}

/// Read a project asset inside the jail: canonicalized root, no `..`, no
/// symlink escapes, absolute paths refused.
fn jailed_read(root: &Path, relative: &Path) -> Result<Vec<u8>, FileError> {
    if relative.is_absolute() {
        return Err(FileError::AccessDenied);
    }
    let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let canonical = canonical_root
        .join(relative)
        .canonicalize()
        .map_err(|error| FileError::Other(Some(error.to_string().into())))?;
    if !canonical.starts_with(&canonical_root) {
        return Err(FileError::AccessDenied);
    }
    fs::read(canonical).map_err(|error| FileError::Other(Some(error.to_string().into())))
}

/// Collect the project assets the render may read: only the document's
/// photo. Everything else stays unreachable from theme code, so a theme
/// cannot embed `.env`, `.git/config`, or settings contents in its output.
pub(crate) fn collect_assets(
    photo: Option<&str>,
    root: Option<&Path>,
) -> Result<std::collections::BTreeMap<String, Bytes>, RenderError> {
    let mut assets = std::collections::BTreeMap::new();
    let Some(photo) = photo else {
        return Ok(assets);
    };
    let Some(root) = root else {
        return Ok(assets);
    };
    // A photo the file cannot supply is a warning, not a hard error: the
    // corpus renders without one, and a theme that needs the image gets
    // Typst's own not-found error at compile time.
    let Ok(data) = jailed_read(root, Path::new(photo)) else {
        eprintln!(
            "NOTE photo `{photo}` was not found in the project directory; rendering without it"
        );
        return Ok(assets);
    };
    const MAX_ASSET_BYTES: usize = 32 * 1024 * 1024;
    if data.len() > MAX_ASSET_BYTES {
        eprintln!(
            "NOTE photo `{photo}` is larger than the {MAX_ASSET_BYTES}-byte asset cap; rendering without it"
        );
        return Ok(assets);
    }
    assets.insert(photo.to_owned(), Bytes::new(data));
    Ok(assets)
}

impl CacWorld {
    fn new(
        inputs: WorldInputs,
        settings_parsed: &Settings,
        theme: &ResolvedTheme,
        assets: std::collections::BTreeMap<String, Bytes>,
        project_cac: Option<PathBuf>,
    ) -> Result<Self, RenderError> {
        let main = file_id("main.typ");
        let mut fonts = FontStore::new();
        fonts.extend(embedded());
        if let Some(directory) = &theme.directory {
            load_theme_fonts(&directory.join("fonts"), &mut fonts)?;
        }
        let document_date = document_date_from(settings_parsed);
        // A theme project's scaffold owns its bridge: an on-disk
        // main.typ renders instead of the embedded one, so the file the
        // author edits with `typst watch` is the file `cac build` runs.
        let main_source = project_cac
            .as_ref()
            .and_then(|root| fs::read_to_string(root.join("main.typ")).ok())
            .map_or_else(
                || Source::new(main, MAIN_TYP.into()),
                |text| Source::new(main, text),
            );
        Ok(Self {
            library: LazyHash::new(Library::default()),
            fonts,
            main,
            main_source,
            inputs: WorldInputs {
                json: inputs.json,
                settings: inputs.settings,
                style: inputs.style,
                settings_style: inputs.settings_style,
                document_date: inputs.document_date,
                components: inputs.components,
            },
            document_date_value: document_date,
            project_cac,
            theme: ResolvedTheme {
                source_text: theme.source_text.clone(),
                source: theme.source,
                directory: theme.directory.clone(),
                embedded_source: theme.embedded_source,
            },
            assets,
        })
    }

    /// A bridge library file: the project scaffold's copy when one
    /// exists, the embedded library otherwise. Author edits under
    /// `.cac/` are real for `cac build`, not just for `typst watch`.
    fn bridge_file(&self, name: &str, embedded: &'static str) -> FileResult<Bytes> {
        if let Some(root) = &self.project_cac {
            let path = root.join(name);
            if path.is_file() {
                return fs::read(path)
                    .map(Bytes::new)
                    .map_err(|error| FileError::Other(Some(error.to_string().into())));
            }
        }
        Ok(Bytes::new(embedded.as_bytes()))
    }

    /// A span as `path:line:column`, naming the theme's own file on disk
    /// when the span points into it.
    fn locate(&self, span: impl Into<DiagSpan>) -> Option<String> {
        let span = span.into();
        let id = span.id()?;
        let range = self.range(span)?;
        let source = self.source(id).ok()?;
        let (line, column) = source.lines().byte_to_line_column(range.start)?;
        let path = id.vpath().get_without_slash();
        let shown = match (&self.theme.directory, path.strip_prefix(".cac/")) {
            (Some(directory), Some(relative))
                if !matches!(
                    relative,
                    "base.typ" | "style.typ" | "layout.typ" | "component-registry.typ"
                ) =>
            {
                directory.join(relative).display().to_string()
            }
            (None, Some("theme.typ")) => "theme.typ (embedded)".to_owned(),
            _ => path.to_owned(),
        };
        Some(format!("{shown}:{}:{}", line + 1, column + 1))
    }

    fn theme_file(&self, relative: &Path) -> FileResult<Bytes> {
        let Some(root) = &self.theme.directory else {
            return Err(FileError::NotFound(relative.into()));
        };
        jailed_read(root, relative).map(Bytes::new)
    }
}

impl World for CacWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.book()
    }
    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main {
            return Ok(self.main_source.clone());
        }
        let path = id.vpath().get_without_slash();
        let contents = match path {
            ".cac/base.typ" => self.bridge_file("base.typ", BASE_TYP)?,
            ".cac/style.typ" => self.bridge_file("style.typ", STYLE_TYP)?,
            ".cac/layout.typ" => self.bridge_file("layout.typ", LAYOUT_TYP)?,
            ".cac/component-registry.typ" => {
                Bytes::new(self.inputs.components.clone().into_bytes())
            }
            ".cac/theme.typ" if self.theme.directory.is_none() => Bytes::new(
                self.theme
                    .embedded_source
                    .expect("embedded theme source")
                    .as_bytes(),
            ),
            value if value.starts_with(".cac/") => self.theme_file(Path::new(&value[5..]))?,
            _ => return Err(FileError::NotFound(path.into())),
        };
        let text = std::str::from_utf8(&contents)
            .map_err(|_| FileError::InvalidUtf8)?
            .to_owned();
        Ok(Source::new(id, text))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let virtual_path = id.vpath().get_without_slash();
        match virtual_path {
            ".cac/cv.json" => Ok(Bytes::new(self.inputs.json.clone())),
            ".cac/settings.json" => Ok(Bytes::new(self.inputs.settings.clone())),
            ".cac/style.json" => Ok(Bytes::new(self.inputs.style.clone())),
            ".cac/settings-style.json" => Ok(Bytes::new(self.inputs.settings_style.clone())),
            ".cac/document-date.json" => {
                Ok(Bytes::new(self.inputs.document_date.clone().into_bytes()))
            }
            value if value.starts_with(".cac/") => self.theme_file(Path::new(&value[5..])),
            // Project files: only the renderer-collected assets (the
            // document's photo) are reachable. A theme asking for anything
            // else — `.env`, `.git/config`, settings — is refused before
            // the filesystem is touched.
            other => self
                .assets
                .get(other)
                .cloned()
                .ok_or(FileError::AccessDenied),
        }
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.font(index)
    }
    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        // Deterministic builds: the document date setting, never the clock.
        self.document_date_value
    }
}

/// The document date from settings, parsed once for the world's clock.
fn document_date_from(settings: &Settings) -> Option<Datetime> {
    let date = settings.document_date.as_deref()?;
    let parsed = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
    use chrono::Datelike;
    Datetime::from_ymd_hms(
        parsed.year(),
        u8::try_from(parsed.month()).ok()?,
        u8::try_from(parsed.day()).ok()?,
        0,
        0,
        0,
    )
}

fn file_id(path: &str) -> FileId {
    FileId::new(RootedPath::new(
        VirtualRoot::Project,
        VirtualPath::new(path).expect("valid embedded path"),
    ))
}

fn load_theme_fonts(directory: &Path, fonts: &mut FontStore) -> Result<(), RenderError> {
    if !directory.exists() {
        return Ok(());
    }
    let entries = fs::read_dir(directory).map_err(|source| RenderError::ThemeFile {
        path: directory.display().to_string(),
        source,
    })?;
    let mut paths = entries
        .map(|entry| {
            let entry = entry.map_err(|source| RenderError::ThemeFile {
                path: directory.display().to_string(),
                source,
            })?;
            Ok(entry.path())
        })
        .collect::<Result<Vec<_>, RenderError>>()?;
    paths.sort();
    for path in paths {
        if path.is_dir() {
            load_theme_fonts(&path, fonts)?;
        } else if path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|extension| {
                matches!(
                    extension.to_ascii_lowercase().as_str(),
                    "ttf" | "otf" | "ttc" | "otc"
                )
            })
        {
            let data = fs::read(&path).map_err(|source| RenderError::ThemeFile {
                path: path.display().to_string(),
                source,
            })?;
            let loaded = Font::iter(Bytes::new(data)).collect::<Vec<_>>();
            if loaded.is_empty() {
                return Err(RenderError::ThemeFont {
                    path: path.display().to_string(),
                });
            }
            fonts.extend(loaded.into_iter().map(|font| {
                let info = font.info().clone();
                (font, info)
            }));
        }
    }
    Ok(())
}
