use cac_io::InputFormat;
use clap::{ArgAction, Parser, Subcommand, ValueEnum};

use crate::commands::{build, check, convert, fmt, init, schema, split, theme, variants};
use crate::error::Result;

#[derive(Parser)]
#[command(
    name = "cac",
    version,
    disable_version_flag = true,
    about = "Code a CV helps you manage your CV(s) as Code: version-controlled, tailored per job requirement, and consistently formatted.",
    after_help = "Homepage: https://github.com/voxvanhieu/code-a-cv\nReport bugs: https://github.com/voxvanhieu/code-a-cv/issues"
)]
pub struct Cli {
    // -V is the conventional short flag; -v stays as a hidden alias for
    // one release so existing scripts keep working.
    #[arg(
        short = 'V',
        long = "version",
        short_alias = 'v',
        action = ArgAction::Version,
        help = "Print version"
    )]
    version: Option<bool>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = init::ABOUT, after_help = init::AFTER_HELP, visible_alias = "init")]
    New(init::Args),
    #[command(about = build::ABOUT, after_help = build::AFTER_HELP)]
    Build(build::Args),
    #[command(about = check::ABOUT, after_help = check::AFTER_HELP)]
    Check(check::Args),
    #[command(about = convert::ABOUT, after_help = convert::AFTER_HELP)]
    Convert(convert::Args),
    #[command(about = fmt::ABOUT, after_help = fmt::AFTER_HELP)]
    Fmt(fmt::Args),
    #[command(about = schema::ABOUT, after_help = schema::AFTER_HELP)]
    Schema,
    #[command(about = split::ABOUT, after_help = split::AFTER_HELP)]
    Split(split::Args),
    #[command(about = theme::ABOUT, after_help = theme::AFTER_HELP)]
    Theme(theme::Args),
    #[command(about = variants::ABOUT, after_help = variants::AFTER_HELP)]
    Variants(variants::Args),
}

impl Cli {
    pub fn run(self) -> Result<()> {
        match self.command {
            Command::New(args) => init::run(args),
            Command::Build(args) => build::run(args),
            Command::Check(args) => check::run(args),
            Command::Convert(args) => convert::run(args),
            Command::Fmt(args) => fmt::run(args),
            Command::Schema => schema::run(),
            Command::Split(args) => split::run(args),
            Command::Theme(args) => theme::run(args),
            Command::Variants(args) => variants::run(args),
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum CvFormat {
    Markdown,
    Yaml,
    Json,
    Toml,
    Jsonresume,
}

impl From<CvFormat> for InputFormat {
    fn from(value: CvFormat) -> Self {
        match value {
            CvFormat::Markdown => Self::Markdown,
            CvFormat::Yaml => Self::Yaml,
            CvFormat::Json => Self::Json,
            CvFormat::Toml => Self::Toml,
            CvFormat::Jsonresume => Self::JsonResume,
        }
    }
}
