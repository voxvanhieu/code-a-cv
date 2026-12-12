use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;

use clap::Args as ClapArgs;

use crate::commands::schema;
use crate::error::{Error, Result};
use crate::source::print_result;

use super::SYSTEM_THEME_NAMES;

#[derive(ClapArgs)]
pub(super) struct Args {
    #[arg(
        value_name = "THEME_NAME",
        help = "Name the theme with lowercase letters, numbers, hyphens, or underscores"
    )]
    name: Option<String>,
    #[arg(long, value_name = "AUTHOR", help = "Set the theme author")]
    author: Option<String>,
    #[arg(
        long,
        value_name = "URL",
        help = "Set the optional HTTP or HTTPS author URL"
    )]
    author_url: Option<String>,
    #[arg(
        long,
        help = "Never prompt; fail when the theme name or author is missing"
    )]
    no_input: bool,
}

pub(super) fn run(args: Args) -> Result<()> {
    if let Some(name) = &args.name {
        validate_name(name).map_err(Error::ThemeProject)?;
    }
    if let Some(author) = &args.author {
        validate_author(author).map_err(Error::ThemeProject)?;
    }
    if let Some(url) = &args.author_url {
        parse_url(url).map_err(Error::ThemeProject)?;
    }
    if args.no_input {
        let missing: Vec<&str> = [
            (args.name.is_none(), "THEME_NAME"),
            (args.author.is_none(), "--author"),
        ]
        .into_iter()
        .filter_map(|(missing, name)| missing.then_some(name))
        .collect();
        if !missing.is_empty() {
            return Err(Error::ThemeProject(format!(
                "--no-input needs {} on the command line",
                missing.join(" and ")
            )));
        }
    }
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let name = value(args.name, "Theme name", &mut input, validate_name)?;
    let author = value(args.author, "Author", &mut input, validate_author)?;
    let author_url = if args.no_input && args.author_url.is_none() {
        None
    } else {
        optional_url(args.author_url, &mut input)?
    };
    scaffold(&name, &author, author_url)
}

fn value<R: BufRead>(
    provided: Option<String>,
    prompt: &str,
    input: &mut R,
    validate: fn(&str) -> std::result::Result<(), String>,
) -> Result<String> {
    if let Some(value) = provided {
        validate(&value).map_err(Error::ThemeProject)?;
        return Ok(value.trim().into());
    }
    loop {
        eprint!("{prompt}: ");
        io::stderr().flush()?;
        let mut answer = String::new();
        if input.read_line(&mut answer)? == 0 {
            return Err(Error::ThemeProject(
                "input ended before initialization was complete".into(),
            ));
        }
        let answer = answer.trim().to_owned();
        match validate(&answer) {
            Ok(()) => return Ok(answer),
            Err(error) => eprintln!("Invalid {prompt}: {error}"),
        }
    }
}

fn optional_url<R: BufRead>(provided: Option<String>, input: &mut R) -> Result<Option<url::Url>> {
    if let Some(value) = provided {
        return parse_url(&value).map(Some).map_err(Error::ThemeProject);
    }
    loop {
        eprint!("Author URL (optional): ");
        io::stderr().flush()?;
        let mut answer = String::new();
        if input.read_line(&mut answer)? == 0 {
            return Err(Error::ThemeProject(
                "input ended before initialization was complete".into(),
            ));
        }
        let answer = answer.trim();
        if answer.is_empty() {
            return Ok(None);
        }
        match parse_url(answer) {
            Ok(url) => return Ok(Some(url)),
            Err(error) => eprintln!("Invalid Author URL: {error}"),
        }
    }
}

fn validate_name(name: &str) -> std::result::Result<(), String> {
    cac_render::validate_theme_name(name).map_err(|error| error.to_string())?;
    if SYSTEM_THEME_NAMES.contains(&name) {
        Err(format!("`{name}` is reserved"))
    } else {
        Ok(())
    }
}

fn validate_author(author: &str) -> std::result::Result<(), String> {
    if author.trim().is_empty() || author.contains(['\n', '\r']) {
        Err("expected a nonempty, single-line value".into())
    } else {
        Ok(())
    }
}

fn parse_url(value: &str) -> std::result::Result<url::Url, String> {
    let url = url::Url::parse(value).map_err(|_| "expected an absolute HTTP or HTTPS URL")?;
    if matches!(url.scheme(), "http" | "https") {
        Ok(url)
    } else {
        Err("expected an absolute HTTP or HTTPS URL".into())
    }
}

fn scaffold(name: &str, author: &str, author_url: Option<url::Url>) -> Result<()> {
    let theme_dir = Path::new(".cac/themes").join(name);
    for path in [
        Path::new("cv.md"),
        Path::new(crate::project::SETTINGS),
        Path::new(".cac/settings.schema.json"),
        theme_dir.as_path(),
    ] {
        if fs::symlink_metadata(path).is_ok() {
            return Err(Error::Exists(path.into()));
        }
    }
    for path in [Path::new(".cac"), Path::new(".cac/themes")] {
        if let Ok(metadata) = fs::symlink_metadata(path)
            && (!metadata.is_dir() || metadata.file_type().is_symlink())
        {
            return Err(Error::Exists(path.into()));
        }
    }
    let settings = cac_render::Settings {
        schema: Some(schema::SETTINGS_SCHEMA_REFERENCE.into()),
        root: Some("cv.md".into()),
        theme: Some(name.into()),
        // The themeProject marker is retired: the presence of the theme
        // directory says everything (Y1).
        theme_project: None,
        ..Default::default()
    };
    fs::create_dir_all(theme_dir.join("assets"))?;
    fs::create_dir_all(theme_dir.join("fonts"))?;
    fs::write("cv.md", cac_io::STARTER_MARKDOWN)?;
    let mut settings_bytes = serde_json::to_vec_pretty(&settings)?;
    settings_bytes.push(b'\n');
    fs::write(crate::project::SETTINGS, settings_bytes)?;
    schema::sync(Path::new(""))?;
    fs::write(
        theme_dir.join(cac_render::THEME_MANIFEST),
        theme_toml(name, author, author_url.as_ref()),
    )?;
    // Real files under .cac/ so `typst watch main.typ` and editor
    // extensions work outside cac (Y1): the bridge, the base library, the
    // layout families, and a root document rendering the starter CV.
    for (source, target) in [
        (cac_render::STYLE_TYP_SOURCE, Path::new(".cac/style.typ")),
        (cac_render::LAYOUT_TYP_SOURCE, Path::new(".cac/layout.typ")),
        (cac_render::BASE_TYP_SOURCE, Path::new(".cac/base.typ")),
        (cac_render::MAIN_TYP_SOURCE, Path::new(".cac/main.typ")),
        (
            cac_render::EMPTY_COMPONENT_REGISTRY,
            Path::new(".cac/component-registry.typ"),
        ),
    ] {
        fs::write(target, source)?;
    }
    fs::write(
        theme_dir.join("theme.typ"),
        "#import \"/.cac/base.typ\" as base\n\n#let theme = (layout: base.families.classic)\n",
    )?;
    // The data inputs the bridge reads, generated from the starter CV so
    // `typst watch` compiles outside cac: the view, the resolved sheet,
    // and the sparse settings layer — exactly what `cac build` serves.
    let cv_source = fs::read_to_string("cv.md")?;
    let cv = cac_io::parse(&cv_source, cac_io::InputFormat::Markdown)?;
    fs::write(Path::new(".cac/cv.json"), cac_render::view_json(&cv))?;
    let settings = cac_render::Settings::from_path(Path::new(crate::project::SETTINGS))?;
    let theme_name = settings.theme.clone().unwrap_or_else(|| name.to_owned());
    fs::write(
        Path::new(".cac/style.json"),
        cac_render::style_sheet_json(&settings, &theme_name)?,
    )?;
    fs::write(
        Path::new(".cac/settings-style.json"),
        cac_render::settings_style_json(&settings)?,
    )?;
    for path in [
        Path::new("cv.md"),
        Path::new(crate::project::SETTINGS),
        Path::new(".cac/settings.schema.json"),
        theme_dir.join(cac_render::THEME_MANIFEST).as_path(),
        theme_dir.join("theme.typ").as_path(),
        Path::new(".cac/style.typ"),
        Path::new(".cac/layout.typ"),
        Path::new(".cac/base.typ"),
        Path::new(".cac/main.typ"),
        Path::new(".cac/component-registry.typ"),
        Path::new(".cac/cv.json"),
        Path::new(".cac/style.json"),
        Path::new(".cac/settings-style.json"),
    ] {
        print_result("created", path);
    }
    // Without `--root .`, Typst resolves `/` to the input's directory and
    // every `/.cac/...` import misses.
    eprintln!("Run `typst watch --root . .cac/main.typ` for live preview outside cac.");
    eprintln!(
        "Edit the description in {} before running `cac theme test`.",
        theme_dir.join(cac_render::THEME_MANIFEST).display()
    );
    Ok(())
}

/// The starting `theme.toml`: the theme's name and author, and commented
/// examples of the two things a theme usually adds.
fn theme_toml(name: &str, author: &str, author_url: Option<&url::Url>) -> String {
    let quote = |value: &str| toml::Value::String(value.to_owned()).to_string();
    let author_url = author_url.map_or_else(String::new, |url| {
        format!("author_url = {}\n", quote(url.as_str()))
    });
    format!(
        "[theme]\nname = {}\ndescription = \"\"\nauthor = {}\n{author_url}license = \"MIT\"\n\n\
# Style values for this theme. A CV's .cac/settings.json still wins.\n\
# [style.colors]\n\
# accent = \"#1f4e79\"\n\n\
# A component of this theme's own; a CV uses it as `## Results {{.metrics .custom}}`.\n\
# [components.metrics]\n\
# description = \"Big numbers with a label\"\n\
# fields = [\"value\", \"label\"]\n\
# render = \"components/metrics.typ\"\n",
        quote(name),
        quote(author),
    )
}
