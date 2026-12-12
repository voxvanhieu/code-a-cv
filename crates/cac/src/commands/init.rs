use std::fs;
use std::path::{Path, PathBuf};

use cac_io::{InputFormat, parse, to_markdown_checked};
use clap::{Args as ClapArgs, ValueEnum};

use crate::commands::schema;
use crate::error::{Error, Result};
use crate::project;
use crate::source::{print_result, read_source};

pub const ABOUT: &str = "Start a CV project: a short starter CV and .cac/settings.json";
pub const AFTER_HELP: &str = "Examples:\n  cac new my-cv\n  cac new\n  cac new --input-format yaml\n  cac new my-cv --from resume.json";

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Markdown,
    Yaml,
    Json,
    Toml,
}

impl Format {
    fn file_name(self) -> &'static str {
        match self {
            Self::Markdown => project::DEFAULT_CV,
            Self::Yaml => "cv.yaml",
            Self::Json => "cv.json",
            Self::Toml => "cv.toml",
        }
    }
}

#[derive(ClapArgs)]
pub struct Args {
    #[arg(
        value_name = "DIR",
        default_value = ".",
        help = "Create the project in DIR, making it if needed"
    )]
    directory: PathBuf,
    #[arg(
        long,
        value_name = "FILE",
        help = "Import a JSON Resume file instead of the starter; use - for stdin"
    )]
    from: Option<PathBuf>,
    #[arg(
        long,
        value_name = "FORMAT",
        value_enum,
        default_value = "markdown",
        help = "Set the CV source format"
    )]
    input_format: Format,
    /// The 0.3 spelling of `--input-format`, kept for one release.
    #[arg(
        long = "format",
        value_enum,
        hide = true,
        conflicts_with = "input_format"
    )]
    format: Option<Format>,
    #[arg(long, help = "Replace an existing CV and settings")]
    force: bool,
}

pub fn run(mut args: Args) -> Result<()> {
    if let Some(format) = args.format {
        eprintln!(
            "NOTE `cac new --format` is now `--input-format`; the old spelling goes in a later release"
        );
        args.input_format = format;
    }
    let root = args.directory;
    let file_name = args.input_format.file_name();
    let cv_path = root.join(file_name);
    let settings_path = root.join(project::SETTINGS);
    if !args.force {
        for path in [&cv_path, &settings_path] {
            if path.exists() {
                return Err(Error::Exists(tidy(path)));
            }
        }
    }
    let content = match (args.from, args.input_format) {
        // The starter is written as-is so its comments survive.
        (None, Format::Markdown) => cac_io::COMPACT_STARTER_MARKDOWN.to_owned(),
        (from, format) => {
            let cv = match from {
                Some(path) => parse(&read_source(&path)?, InputFormat::JsonResume)?,
                None => parse(cac_io::COMPACT_STARTER_MARKDOWN, InputFormat::Markdown)?,
            };
            match format {
                Format::Markdown => to_markdown_checked(&cv)?,
                Format::Yaml => serde_yaml_ng::to_string(&cv)?,
                Format::Json => serde_json::to_string_pretty(&cv)?,
                Format::Toml => toml::to_string_pretty(&cv)?,
            }
        }
    };
    let mut settings = serde_json::to_string_pretty(&cac_render::Settings {
        schema: Some(schema::SETTINGS_SCHEMA_REFERENCE.into()),
        // cv.md is the default; other formats name their file.
        root: (file_name != project::DEFAULT_CV).then(|| file_name.into()),
        theme: Some(cac_render::DEFAULT_THEME.into()),
        ..cac_render::Settings::default()
    })?;
    settings.push('\n');
    fs::create_dir_all(root.join(project::DIR))?;
    fs::write(&cv_path, content)?;
    fs::write(&settings_path, settings)?;
    print_result("created", &tidy(&cv_path));
    print_result("created", &tidy(&settings_path));
    schema::sync_and_report(&root)?;
    let build = if tidy(&root).as_os_str().is_empty() {
        "cac build".to_owned()
    } else {
        format!("cd {} && cac build", root.display())
    };
    eprintln!("Edit {file_name}, then run `{build}` to write dist/cv.pdf.");
    Ok(())
}

/// `./cv.md` prints as `cv.md`.
fn tidy(path: &Path) -> PathBuf {
    path.strip_prefix(".").unwrap_or(path).to_path_buf()
}
