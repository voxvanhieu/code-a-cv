use std::fs;
use std::path::Path;

use clap::Args as ClapArgs;

use crate::commands::schema;
use crate::error::{Error, Result};
use crate::folder::{self, CvFolder};
use crate::project::Project;
use crate::source::display;

pub const ABOUT: &str =
    "Check that the project, its CV, its variants and its theme are ready to build";
pub const AFTER_HELP: &str = "Each line starts with ok, warn or fail, and says what to do about a problem.\n\nExamples:\n  cac doctor";

#[derive(ClapArgs)]
pub struct Args {}

#[derive(Default)]
struct Report {
    failed: usize,
}

impl Report {
    fn ok(&self, line: &str) {
        println!("ok    {line}");
    }

    fn warn(&self, line: &str) {
        println!("warn  {line}");
    }

    fn fail(&mut self, line: &str) {
        self.failed += 1;
        println!("fail  {line}");
    }

    fn finish(self) -> Result<()> {
        if self.failed == 0 {
            println!("PASS");
            Ok(())
        } else {
            println!("FAIL");
            Err(Error::CheckFailed)
        }
    }
}

pub fn run(_args: Args) -> Result<()> {
    let mut report = Report::default();
    report.ok(&format!("cac {}", env!("CARGO_PKG_VERSION")));
    let project = match Project::discover(Path::new(".")) {
        Ok(project) => project,
        Err(error) => {
            report.fail(&format!("project: {error}"));
            return report.finish();
        }
    };
    let Some(settings) = project.settings_path.clone() else {
        report.fail(&format!("project: {}", Error::NoProject));
        return report.finish();
    };
    report.ok(&format!("settings: {}", display(&settings).display()));
    let schema_path = project.path(schema::SETTINGS_SCHEMA_FILE);
    if fs::read(&schema_path).ok() != Some(schema::schema_bytes()?) {
        report.warn(&format!(
            "editor schema: {} is missing or out of date; `cac schema` refreshes it",
            display(&schema_path).display()
        ));
    }

    let main = project.cv_path();
    let cv = match folder::load_input(&project, None, None) {
        Ok(loaded) => {
            report.ok(&format!(
                "CV: {}, {} section{}",
                display(&main).display(),
                loaded.cv.sections.len(),
                if loaded.cv.sections.len() == 1 {
                    ""
                } else {
                    "s"
                }
            ));
            Some(loaded.cv)
        }
        Err(error) => {
            report.fail(&format!("CV: {error}"));
            None
        }
    };
    if cv.is_some() && main.extension().is_some_and(|extension| extension == "md") {
        let folder = CvFolder::new(&main);
        let variants = folder.variants().unwrap_or_else(|error| {
            report.fail(&format!("variants: {error}"));
            Vec::new()
        });
        let mut good = Vec::new();
        for variant in &variants {
            match folder.load_with_notes(Some(&variant.name)) {
                Ok(_) => good.push(variant.name.as_str()),
                Err(error) => report.fail(&format!("variant {}: {error}", variant.name)),
            }
        }
        if !good.is_empty() {
            report.ok(&format!("variants: {}", good.join(", ")));
        }
    }

    let options = project.render_options(project.settings.clone());
    match cac_render::find_theme(&options) {
        Ok(theme) => {
            report.ok(&format!("theme: {} ({})", theme.name, theme.source));
            if let Some(cv) = &cv {
                for note in cac_render::component_notes(cv, &theme) {
                    report.warn(&format!("component: {}: {}", note.path, note.message));
                }
            }
        }
        Err(error) => report.fail(&format!("theme: {error}")),
    }
    report.finish()
}
