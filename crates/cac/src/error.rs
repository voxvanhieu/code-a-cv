use std::path::PathBuf;

use cac_io::ParseError;
use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error(
        "no `.cac/settings.json` here or in a parent folder; run `cac new` to start a CV project"
    )]
    NoProject,
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Parse(#[from] ParseError),
    #[error("{path}: {error}")]
    SourceParse { path: PathBuf, error: ParseError },
    #[error("{0}")]
    Render(#[from] cac_render::RenderError),
    #[error("{0}")]
    Settings(#[from] cac_render::SettingsError),
    #[error("could not serialize output: {0}")]
    Json(#[from] serde_json::Error),
    #[error("could not serialize YAML: {0}")]
    Yaml(#[from] serde_yaml_ng::Error),
    #[error("could not serialize TOML: {0}")]
    Toml(#[from] toml::ser::Error),
    #[error(
        "CV file `{}` was not found; run `cac new` to start a CV project here, or pass the path to your CV",
        .0.display()
    )]
    InputMissing(PathBuf),
    #[error("could not read `{}`: {source}", path.display())]
    Input {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{0} already exists; use --force to replace it")]
    Exists(PathBuf),
    #[error(
        "`{}` is from before 0.4: settings now live in `.cac/settings.json`; move it there (`mkdir -p .cac && mv settings.json .cac/`) and set its \"$schema\" to \"settings.schema.json\"",
        .0.display()
    )]
    LegacySettings(PathBuf),
    #[error("input path `{0}` has no supported extension")]
    Unsupported(PathBuf),
    #[error("CV checks failed")]
    CheckFailed,
    #[error("could not determine the user home directory")]
    HomeDirectory,
    #[error(
        "theme `{0}` is not available in the downloadable theme registry; run `cac theme search` to see the themes you can install"
    )]
    DownloadableTheme(String),
    #[error("theme name `{0}` is reserved by cac and cannot be installed")]
    SystemThemeName(String),
    #[error("theme registry error: {0}")]
    ThemeRegistry(String),
    #[error(
        "theme `{name}` requires cac {required} or newer; you are running {running}. Update cac (see Install in the README), or pick a theme that `cac theme search` lists without `needs cac`"
    )]
    ThemeNeedsNewerCac {
        name: String,
        required: String,
        running: String,
    },
    #[error("downloaded theme `{theme}` file `{path}` failed checksum verification")]
    ThemeChecksum { theme: String, path: String },
    #[error(
        "theme `{name}` is not installed in `{}`; run `cac theme list` to see where your themes are",
        directory.display()
    )]
    ThemeNotInstalled { name: String, directory: PathBuf },
    #[error("theme project error: {0}")]
    ThemeProject(String),
    #[error("no sections or entries are tagged with {0}; nothing to build")]
    NoTagMatches(String),
    #[error("{0}")]
    Message(String),
}
