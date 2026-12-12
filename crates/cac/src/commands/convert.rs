use std::fs;
use std::path::PathBuf;

use cac_io::{export_json_resume_checked, to_markdown_checked};
use clap::Args as ClapArgs;

use crate::cli::CvFormat;
use crate::error::Result;
use crate::source::{is_stdio, print_result, read_cv, write_stdout};

pub const ABOUT: &str = "Convert a CV to another source format";
pub const AFTER_HELP: &str = "Examples:\n  cac convert cv.md --format json\n  cac convert cv.yaml -f markdown -o cv.md\n  cat cv.json | cac convert - --input-format json -f toml";

#[derive(ClapArgs)]
pub struct Args {
    #[arg(value_name = "FILE", help = "Read a CV source file; use - for stdin")]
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
        required_unless_present = "to",
        help = "Set the output format"
    )]
    format: Option<CvFormat>,
    /// The 0.3 spelling of `--format`, kept for one release.
    #[arg(long, value_enum, hide = true, conflicts_with = "format")]
    to: Option<CvFormat>,
    #[arg(
        short,
        long,
        value_name = "FILE",
        help = "Write to FILE, replacing it if present; defaults to stdout"
    )]
    output: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<()> {
    let cv = read_cv(&args.input, args.input_format)?;
    let format = match (args.format, args.to) {
        (Some(format), _) => format,
        (None, Some(format)) => {
            eprintln!(
                "NOTE `cac convert --to` is now `--format`; the old spelling goes in a later release"
            );
            format
        }
        (None, None) => unreachable!("clap requires --format or --to"),
    };
    let content = match format {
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
