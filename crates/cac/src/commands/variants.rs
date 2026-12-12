use clap::Args as ClapArgs;

use crate::error::Result;
use crate::folder::CvFolder;
use crate::project::{self, Project};
use crate::source::display;

pub const ABOUT: &str = "List the CV's variants";
pub const AFTER_HELP: &str = "A variant is a folder beside the CV that changes some of its files.\nBuild one with `cac build <variant>`, or all of them with `cac build --all`.\n\nExamples:\n  cac variants";

#[derive(ClapArgs)]
pub struct Args {}

pub fn run(_args: Args) -> Result<()> {
    let project = Project::discover(&project::start_for(None))?;
    let main = project.cv_path();
    if !main.is_file() {
        return Err(crate::error::Error::InputMissing(main));
    }
    let folder = CvFolder::new(&main);
    let variants = folder.variants()?;
    let width = variants
        .iter()
        .map(|variant| variant.name.len())
        .max()
        .unwrap_or(0)
        .max("(main)".len());
    println!("{:width$}  {}", "(main)", display(&main).display());
    for variant in variants {
        println!(
            "{:width$}  {}",
            variant.name,
            if variant.files.is_empty() {
                "(only nested variants)".to_owned()
            } else {
                variant.files.join(", ")
            }
        );
    }
    Ok(())
}
