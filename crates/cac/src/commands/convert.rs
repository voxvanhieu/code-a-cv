use std::fs;
use std::path::PathBuf;

use cac_io::{export_json_resume_checked, to_markdown_checked};
use clap::Args as ClapArgs;

use crate::cli::CvFormat;
use crate::error::Result;
use crate::source::{is_stdio, print_result, write_stdout};

pub const ABOUT: &str = "Convert a CV to another source format";
pub const AFTER_HELP: &str = "Examples:\n  cac convert cv.md --format json\n  cac convert backend -f json -o backend.json\n  cac convert cv.yaml -f markdown -o cv.md\n  cat cv.json | cac convert - --input-format json -f toml";

#[derive(ClapArgs)]
pub struct Args {
    #[arg(
        value_name = "CV",
        help = "Read a CV file with its section files, or a variant folder (like backend); use - for stdin"
    )]
    input: PathBuf,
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
        value_enum,
        help = "Set the output format"
    )]
    format: CvFormat,
    #[arg(
        short,
        long,
        value_name = "FILE",
        help = "Write to FILE, replacing it if present; defaults to stdout"
    )]
    output: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<()> {
    // Read the CV the way `build` and `check` do: a Markdown CV is joined
    // with its section files (`{{experience}}` lines), and a folder is a
    // variant, so a split CV converts whole.
    let project = crate::project::Project::discover(&crate::project::start_for(Some(&args.input)))?;
    let loaded = crate::folder::load_input(&project, Some(&args.input), args.input_format)?;
    for note in &loaded.notes {
        eprintln!("warning: {note}");
    }
    let cv = loaded.cv;
    let content = match args.format {
        CvFormat::Markdown => to_markdown_checked(&cv)?,
        CvFormat::Yaml => serde_yaml_ng::to_string(&cv)?,
        CvFormat::Json => serde_json::to_string_pretty(&cv)?,
        CvFormat::Toml => toml::to_string_pretty(&cv)?,
        CvFormat::Jsonresume => serde_json::to_string_pretty(&export_json_resume_checked(&cv)?)?,
    };
    if let Some(path) = args.output.filter(|path| !is_stdio(path)) {
        fs::write(&path, content)?;
        print_result("created", &path);
        Ok(())
    } else {
        write_stdout(&content)
    }
}
