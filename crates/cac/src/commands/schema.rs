use std::fs;
use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::source::print_result;

pub const ABOUT: &str = "Refresh the settings JSON Schema and validate .cac/settings.json";
pub const AFTER_HELP: &str = "The schema is written to .cac/settings.schema.json, then the project's .cac/settings.json is validated.";

/// The schema file, relative to the project root.
pub const SETTINGS_SCHEMA_FILE: &str = ".cac/settings.schema.json";
/// The `$schema` value in `.cac/settings.json`: the file beside it.
pub const SETTINGS_SCHEMA_REFERENCE: &str = "settings.schema.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncStatus {
    Created,
    Updated,
    Unchanged,
}

pub fn run() -> Result<()> {
    let project = crate::project::Project::discover(Path::new("."))?;
    let Some(settings) = project.settings_path else {
        return Err(crate::error::Error::Message(
            "no `.cac/settings.json` here or in a parent folder; run `cac new` to start a CV project"
                .into(),
        ));
    };
    let (path, status) = sync(&project.root)?;
    print_status(&path, status);
    print_result("valid", &settings);
    Ok(())
}

pub fn sync(project: &Path) -> Result<(PathBuf, SyncStatus)> {
    let path = project.join(SETTINGS_SCHEMA_FILE);
    let expected = schema_bytes()?;
    let status = match fs::read(&path) {
        Ok(actual) if actual == expected => SyncStatus::Unchanged,
        Ok(_) => SyncStatus::Updated,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => SyncStatus::Created,
        Err(error) => return Err(error.into()),
    };
    if status != SyncStatus::Unchanged {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, expected)?;
    }
    Ok((path, status))
}

pub fn sync_and_report(project: &Path) -> Result<()> {
    let (path, status) = sync(project)?;
    print_status(&path, status);
    Ok(())
}

/// Like [`sync_and_report`], with the status line on stderr for commands
/// whose stdout carries a document.
pub fn sync_and_report_to_stderr(project: &Path) -> Result<()> {
    let (path, status) = sync(project)?;
    match status {
        SyncStatus::Created => eprintln!("CREATED {}", crate::source::display(&path).display()),
        SyncStatus::Updated => eprintln!("UPDATED {}", crate::source::display(&path).display()),
        SyncStatus::Unchanged => {}
    }
    Ok(())
}

fn schema_bytes() -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(&cac_render::settings_schema())?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn print_status(path: &Path, status: SyncStatus) {
    match status {
        SyncStatus::Created => print_result("created", path),
        SyncStatus::Updated => print_result("updated", path),
        SyncStatus::Unchanged => {}
    }
}
