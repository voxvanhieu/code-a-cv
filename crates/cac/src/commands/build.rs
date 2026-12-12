use std::fs;
use std::io::Write as _;
use std::path::PathBuf;

use clap::{Args as ClapArgs, ValueEnum};

use crate::cli::CvFormat;
use crate::commands::schema;
use crate::error::Result;
use crate::folder;
use crate::project::{self, Project};
use crate::source::{is_stdio, print_result};

pub const ABOUT: &str = "Validate and render a CV as PDF or HTML";
pub const AFTER_HELP: &str = "Examples:\n  cac build\n  cac build backend\n  cac build --all --format pdf,html\n  cac build cv.yaml\n  cat cv.md | cac build -";

#[derive(ClapArgs, Clone)]
pub struct Args {
    #[arg(
        value_name = "CV",
        help = "Build a variant folder (like backend or backend/senior) or a CV file; defaults to the project's CV (settings `root`, then cv.md); use - for stdin"
    )]
    pub(crate) input: Option<PathBuf>,
    #[arg(
        long,
        conflicts_with = "input",
        help = "Build the CV and every variant in its folder"
    )]
    all: bool,
    #[arg(
        long,
        value_name = "FORMAT",
        value_enum,
        help = "Set the input format; stdin defaults to markdown"
    )]
    input_format: Option<CvFormat>,
    #[arg(
        short = 'f',
        long = "format",
        value_name = "FORMAT",
        value_delimiter = ',',
        default_value = "pdf",
        help = "Build one or more output formats"
    )]
    formats: Vec<OutputFormat>,
    #[arg(
        short,
        long,
        value_name = "DIR",
        help = "Write artifacts to DIR (default: dist/ in the project), replacing existing artifacts; use - to write one format to stdout"
    )]
    pub(crate) output: Option<PathBuf>,
    #[arg(
        long,
        value_name = "FILE",
        help = "Read rendering settings from FILE; defaults to the project's .cac/settings.json"
    )]
    pub(crate) settings: Option<PathBuf>,
    #[arg(
        long,
        value_name = "TAGS",
        value_delimiter = ',',
        help = "Keep shared content plus everything tagged with any of TAGS, drop the rest, and add the tags to the artifact name"
    )]
    tags: Vec<String>,
    #[arg(
        long,
        help = "With --tags: keep only content explicitly tagged for the variant, dropping shared sections and entries"
    )]
    only_tagged: bool,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum OutputFormat {
    Pdf,
    Html,
}

pub fn run(args: Args) -> Result<()> {
    let to_stdout = args.output.as_deref().is_some_and(is_stdio);
    if to_stdout && args.formats.len() != 1 {
        return Err(crate::error::Error::Message(
            "`-o -` writes one format to standard output; choose it with --format pdf or --format html"
                .into(),
        ));
    }
    let project = match &args.settings {
        Some(path) => Project::with_settings(path)?,
        None => Project::discover(&project::start_for(args.input.as_deref()))?,
    };
    let loaded = if args.all {
        if to_stdout {
            return Err(crate::error::Error::Message(
                "`-o -` writes one CV to standard output; build variants one at a time, or leave out `-o -`"
                    .into(),
            ));
        }
        folder::load_all(&project.cv_path(), args.input_format)?
    } else {
        vec![folder::load_input(
            &project,
            args.input.as_deref(),
            args.input_format,
        )?]
    };
    // Only once there is a CV to build: a mistyped command in an empty
    // folder must not leave a .cac directory behind.
    if to_stdout {
        schema::sync_and_report_to_stderr(&project.root)?;
    } else {
        schema::sync_and_report(&project.root)?;
    }
    let output = args.output.clone().unwrap_or_else(|| project.output_dir());
    let settings = project.settings.clone();
    let tags = variant_tags(&args.tags)?;
    let render_options = project.render_options(settings.clone());
    let resolved_style = cac_render::resolved_style_with_theme(&render_options)?;
    let stems = artifact_stems(settings.naming.as_deref(), &loaded)?;
    for (loaded, mut stem) in loaded.into_iter().zip(stems) {
        if let Some(variant) = &loaded.variant {
            status(to_stdout, &format!("VARIANT {variant}"));
        }
        // A CV's own `locale` (a vi/ variant, say) outranks the settings'.
        let localized = loaded.locale.as_ref().map(|locale| {
            let mut settings = settings.clone();
            settings.style.get_or_insert_with(Default::default).locale = Some(locale.clone());
            project.render_options(settings)
        });
        let localized_style = match &localized {
            Some(options) => Some(cac_render::resolved_style_with_theme(options)?),
            None => None,
        };
        let render_options = localized.as_ref().unwrap_or(&render_options);
        let resolved_style = localized_style.as_ref().unwrap_or(&resolved_style);
        let cv = match &tags {
            None => loaded.cv,
            Some(tags) => {
                let listed = tags.iter().cloned().collect::<Vec<_>>().join(", ");
                // Shared content alone is not a variant: a tag set that
                // matches nothing is a typo, and the diagnostic fires
                // instead of writing a coincidental artifact.
                let cv = loaded.cv;
                let matched = cv.sections.iter().any(|section| {
                    !section.tags.is_disjoint(tags)
                        || section
                            .entries
                            .iter()
                            .any(|entry| !entry.tags.is_disjoint(tags))
                });
                if !matched {
                    return Err(crate::error::Error::NoTagMatches(listed));
                }
                let kept = if args.only_tagged {
                    cv.only_tagged_variant(tags)
                } else {
                    cv.variant(tags)
                }
                .ok_or(crate::error::Error::NoTagMatches(listed))?;
                let name = tags.iter().cloned().collect::<Vec<_>>().join("_");
                status(to_stdout, &format!("VARIANT {name}"));
                stem = format!("{stem}-{name}");
                kept
            }
        };
        if to_stdout {
            return write_stdout(&cv, args.formats[0], render_options, resolved_style);
        }
        fs::create_dir_all(&output)?;
        for format in &args.formats {
            let path = match format {
                OutputFormat::Pdf => {
                    let rendered = cac_render::render_pdf_with_options(&cv, render_options)?;
                    println!("THEME {} ({})", rendered.theme, rendered.theme_source);
                    let path = output.join(format!("{stem}.pdf"));
                    fs::write(&path, rendered.bytes)?;
                    path
                }
                OutputFormat::Html => {
                    let path = output.join(format!("{stem}.html"));
                    fs::write(
                        &path,
                        cac_render::render_html_with_options(&cv, resolved_style, render_options),
                    )?;
                    path
                }
            };
            print_result("built", &path);
        }
    }
    Ok(())
}

/// The name each CV's artifacts start with: the settings' `naming` or the
/// CV's file name, then the variant with `/` as `-`. Two variants that
/// would share a name are an error, before anything is written.
fn artifact_stems(naming: Option<&str>, loaded: &[folder::Loaded]) -> Result<Vec<String>> {
    let mut seen = std::collections::BTreeMap::<String, String>::new();
    let mut stems = Vec::with_capacity(loaded.len());
    for cv in loaded {
        let base = naming.unwrap_or(&cv.stem);
        let stem = match &cv.variant {
            Some(variant) => format!("{base}-{}", variant.replace('/', "-")),
            None => base.to_owned(),
        };
        let name = cv.variant.as_ref().map_or_else(
            || "the main CV".to_owned(),
            |variant| format!("`{variant}`"),
        );
        if let Some(other) = seen.insert(stem.clone(), name.clone()) {
            return Err(crate::error::Error::Message(format!(
                "variants {other} and {name} would both write `{stem}`; rename one of the variant folders"
            )));
        }
        stems.push(stem);
    }
    Ok(stems)
}

/// Standard output carries only the document; status goes to stderr.
fn write_stdout(
    cv: &cac_core::CvDocument,
    format: OutputFormat,
    render_options: &cac_render::RenderOptions,
    resolved_style: &cac_render::ResolvedStyle,
) -> Result<()> {
    let bytes = match format {
        OutputFormat::Pdf => {
            let rendered = cac_render::render_pdf_with_options(cv, render_options)?;
            status(
                true,
                &format!("THEME {} ({})", rendered.theme, rendered.theme_source),
            );
            rendered.bytes
        }
        OutputFormat::Html => {
            cac_render::render_html_with_options(cv, resolved_style, render_options).into_bytes()
        }
    };
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(&bytes)?;
    stdout.flush()?;
    Ok(())
}

/// The `--tags` set, normalized, deduplicated and sorted, so `--tags a,b`
/// and `--tags b,a` build the same artifact. Tags normalize to lowercase
/// when parsed, so `--tags Backend` selects `backend`.
fn variant_tags(tags: &[String]) -> Result<Option<std::collections::BTreeSet<String>>> {
    if tags.is_empty() {
        return Ok(None);
    }
    let tags: std::collections::BTreeSet<String> = tags
        .iter()
        .filter_map(|tag| normalize_variant_tag(tag))
        .collect();
    for tag in &tags {
        if let Err(message) = valid_variant_tag(tag) {
            return Err(crate::error::Error::Message(message));
        }
    }
    Ok(Some(tags))
}

/// A status line: on stdout normally, on stderr when stdout carries the
/// document itself.
fn status(to_stderr: bool, line: &str) {
    if to_stderr {
        eprintln!("{line}");
    } else {
        println!("{line}");
    }
}

/// Normalize one `--tags` value: trimmed, lowercased; underscores fold to
/// hyphens the way field keys do.
fn normalize_variant_tag(tag: &str) -> Option<String> {
    let tag = tag.trim().to_ascii_lowercase().replace('_', "-");
    (!tag.is_empty()).then_some(tag)
}

/// A variant tag is a lowercase word with hyphens inside — it never
/// carries path separators, and never an underscore (the variant name's
/// own join mark).
fn valid_variant_tag(tag: &str) -> std::result::Result<(), String> {
    let valid = !tag.is_empty()
        && tag
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
        && tag
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if valid {
        Ok(())
    } else {
        Err(format!(
            "variant tag `{tag}` must be lowercase letters, digits, and inner hyphens"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded(stem: &str, variant: Option<&str>) -> folder::Loaded {
        folder::Loaded {
            cv: cac_io::parse("# Ada Lovelace\n", cac_io::InputFormat::Markdown).unwrap(),
            stem: stem.to_owned(),
            variant: variant.map(str::to_owned),
            notes: Vec::new(),
            locale: None,
            locations: folder::Locations::default(),
        }
    }

    #[test]
    fn tags_normalize_and_sort_so_the_artifact_name_is_stable() {
        let tags = |list: &[&str]| {
            variant_tags(&list.iter().map(|tag| (*tag).to_owned()).collect::<Vec<_>>())
        };
        assert_eq!(tags(&[]).unwrap(), None);
        let set = tags(&["Backend", " go_lang ", "backend", ""])
            .unwrap()
            .unwrap();
        assert_eq!(set.into_iter().collect::<Vec<_>>(), ["backend", "go-lang"]);
        assert!(tags(&["back/end"]).is_err());
        assert!(tags(&["-backend"]).is_err());
    }

    #[test]
    fn artifact_names_add_the_variant_with_dashes() {
        let cvs = [
            loaded("cv", None),
            loaded("cv", Some("backend")),
            loaded("cv", Some("backend/senior")),
        ];
        assert_eq!(
            artifact_stems(None, &cvs).unwrap(),
            ["cv", "cv-backend", "cv-backend-senior"]
        );
        assert_eq!(
            artifact_stems(Some("Ada_Lovelace"), &cvs[1..]).unwrap(),
            ["Ada_Lovelace-backend", "Ada_Lovelace-backend-senior"]
        );
        let clash = [loaded("cv", Some("a/b")), loaded("cv", Some("a-b"))];
        assert!(
            artifact_stems(None, &clash)
                .unwrap_err()
                .to_string()
                .contains("variants `a/b` and `a-b` would both write `cv-a-b`")
        );
    }
}
