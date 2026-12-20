//! The CV project on disk: a folder whose `.cac/` holds `settings.json`.
//!
//! Every command finds its project the same way: from the CV it was given,
//! or from the working directory, it walks up to the nearest folder with
//! `.cac/settings.json`. The CV, `dist/` and the project themes all hang off
//! that folder, so commands work the same from any sub-folder.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// The project's own folder, beside the CV.
pub const DIR: &str = ".cac";
/// Settings, relative to the project root.
pub const SETTINGS: &str = ".cac/settings.json";
/// Where `cac build` writes by default, relative to the project root.
pub const OUTPUT_DIR: &str = "dist";
/// The CV a project builds when settings name no other.
pub const DEFAULT_CV: &str = "cv.md";
/// Where settings lived before 0.4.
const LEGACY_SETTINGS: &str = "settings.json";

pub struct Project {
    /// The folder holding `.cac/`, or the starting folder when there is
    /// none. Relative to the working directory where it can be, so paths
    /// cac prints stay short.
    pub root: PathBuf,
    /// The settings file that was read, if any.
    pub settings_path: Option<PathBuf>,
    pub settings: cac_render::Settings,
}

impl Project {
    /// The project around `start` (a folder), or a bare one rooted there.
    pub fn discover(start: &Path) -> Result<Self> {
        reject_legacy_settings(start)?;
        match find_root(start)? {
            Some(root) => {
                let settings_path = if root == Path::new(".") {
                    PathBuf::from(SETTINGS)
                } else {
                    root.join(SETTINGS)
                };
                let settings = cac_render::Settings::from_path(&settings_path)?;
                Ok(Self {
                    root,
                    settings_path: Some(settings_path),
                    settings,
                })
            }
            None => Ok(Self {
                root: start.to_path_buf(),
                settings_path: None,
                settings: cac_render::Settings::default(),
            }),
        }
    }

    /// The project for a command that names its settings file directly.
    /// A file inside `.cac/` belongs to the folder above it.
    pub fn with_settings(path: &Path) -> Result<Self> {
        let settings = cac_render::Settings::from_path(path)?;
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let root = if parent.file_name().is_some_and(|name| name == DIR) {
            parent
                .parent()
                .filter(|root| !root.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
        } else {
            parent
        };
        Ok(Self {
            root: root.to_path_buf(),
            settings_path: Some(path.to_path_buf()),
            settings,
        })
    }

    /// The CV the settings name, or `cv.md`, in the project root.
    pub fn cv_path(&self) -> PathBuf {
        self.path(self.settings.root.as_deref().unwrap_or(DEFAULT_CV))
    }

    /// The default build output folder.
    pub fn output_dir(&self) -> PathBuf {
        self.path(OUTPUT_DIR)
    }

    /// The project theme folder (`.cac`), where `themes/` lives.
    pub fn cac_dir(&self) -> PathBuf {
        self.path(DIR)
    }

    /// The settings file, or the error that says how to start a project.
    pub fn settings_file(&self) -> Result<&Path> {
        self.settings_path.as_deref().ok_or(Error::NoProject)
    }

    /// What a render needs to find this project's themes, with `settings`.
    pub fn render_options(&self, settings: cac_render::Settings) -> cac_render::RenderOptions {
        cac_render::RenderOptions {
            project_dir: Some(self.cac_dir()),
            user_dir: user_dir(),
            settings,
        }
    }

    /// A path inside the project, spelled without a leading `./`.
    pub fn path(&self, relative: &str) -> PathBuf {
        if self.root == Path::new(".") {
            PathBuf::from(relative)
        } else {
            self.root.join(relative)
        }
    }
}

/// The user's own `.cac` folder, whose `themes/` every project can use.
pub fn user_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .map(|path| path.join(DIR))
}

/// The folder a CV path lives in, as a start for [`Project::discover`].
pub fn start_for(input: Option<&Path>) -> PathBuf {
    input
        .filter(|input| !crate::source::is_stdio(input))
        .and_then(Path::parent)
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Walk up from `start` to the nearest folder with `.cac/settings.json`.
/// The answer keeps `start`'s spelling (`..`-joined) so it stays relative.
fn find_root(start: &Path) -> Result<Option<PathBuf>> {
    // `absolute` keeps `..`, whose lexical ancestors would include the
    // folder `start` climbs out of; cancel them first.
    let absolute = tidy(&std::path::absolute(start)?);
    let mut relative = start.to_path_buf();
    for directory in absolute.ancestors() {
        if directory.join(SETTINGS).is_file() {
            return Ok(Some(tidy(&relative)));
        }
        relative = relative.join("..");
    }
    Ok(None)
}

/// `./a/..` reads badly in messages: drop `./`, and let `..` cancel the
/// folder before it, as `find_root` walked up from `start` by name.
fn tidy(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut parts: Vec<Component> = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir if matches!(parts.last(), Some(Component::Normal(_))) => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        PathBuf::from(".")
    } else {
        parts.iter().collect()
    }
}

/// Settings beside the CV are from before 0.4. They are not read silently:
/// the user moves the file once, and every command then finds it.
fn reject_legacy_settings(start: &Path) -> Result<()> {
    let legacy = start.join(LEGACY_SETTINGS);
    if start.join(SETTINGS).is_file() || !legacy.is_file() {
        return Ok(());
    }
    // A settings.json that is not cac's (an editor's, say) is left alone.
    let looks_like_cac = std::fs::read_to_string(&legacy)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| value.as_object().cloned())
        .is_some_and(|object| {
            ["theme", "root", "style", "naming"]
                .iter()
                .any(|key| object.contains_key(*key))
                || object
                    .get("$schema")
                    .and_then(|schema| schema.as_str())
                    .is_some_and(|schema| schema.contains("settings.schema.json"))
        });
    if looks_like_cac {
        Err(Error::LegacySettings(tidy(&legacy)))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidy_drops_dots_and_folders_that_dot_dot_cancels() {
        let cases = [
            ("./vi/..", "."),
            ("vi/backend/../..", "."),
            ("vi/backend/..", "vi"),
            ("./..", ".."),
            ("../..", "../.."),
            (".", "."),
        ];
        for (path, expected) in cases {
            assert_eq!(tidy(Path::new(path)), PathBuf::from(expected), "{path}");
        }
    }
}
