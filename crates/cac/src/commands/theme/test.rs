use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::source::{print_result, read_cv};

use super::metadata::{self, ThemeFile, ThemeMetadata};
use super::{project, sha256_hex};

pub(super) struct TestedTheme {
    pub project: project::Project,
    pub theme_dir: PathBuf,
}

#[derive(clap::Args)]
pub(super) struct Args {
    /// Check the bundled shared-theme content corpus
    #[arg(long)]
    shared: bool,
}

pub(super) fn run(args: Args) -> Result<()> {
    test_current_with_shared(args.shared)?;
    Ok(())
}

pub(super) fn test_current() -> Result<TestedTheme> {
    test_current_with_shared(false)
}

fn test_current_with_shared(shared: bool) -> Result<TestedTheme> {
    let project = project::current()?;
    let theme_dir = project.root.join(".cac/themes").join(&project.name);
    for path in [
        project.root.join(".cac"),
        project.root.join(".cac/themes"),
        theme_dir.clone(),
    ] {
        if fs::symlink_metadata(&path)?.file_type().is_symlink() {
            return Err(Error::ThemeProject(format!(
                "symlinks are not supported: {}",
                path.display()
            )));
        }
    }
    let mut files = collect_files(&theme_dir)?;
    // theme.toml is what the author writes; theme.json is generated from
    // it below, with the file list and digests a registry install checks.
    let theme_toml =
        cac_render::read_theme_manifest(&theme_dir, &project.name)?.ok_or_else(|| {
            Error::ThemeProject(format!(
                "`{}` is missing; it names the theme and its author",
                theme_dir.join(cac_render::THEME_MANIFEST).display()
            ))
        })?;
    let manifest_path = theme_dir.join("theme.json");
    let mut manifest = metadata::from_theme_toml(&theme_toml.theme).map_err(Error::ThemeProject)?;
    metadata::validate_editable(&manifest).map_err(Error::ThemeProject)?;
    if !theme_dir.join("theme.typ").is_file() {
        return Err(Error::ThemeProject(
            "theme entrypoint `theme.typ` is missing".into(),
        ));
    }
    // The sample CV is the settings' `root`, or cv.md as in any project.
    let root = project
        .settings
        .root
        .as_deref()
        .unwrap_or(crate::project::DEFAULT_CV);
    let cv = read_cv(&project.root.join(root), None)?;
    let options = cac_render::RenderOptions {
        project_dir: Some(project.root.join(".cac")),
        user_dir: None,
        settings: project.settings.clone(),
    };
    let (rendered, preview, width, height) =
        cac_render::render_pdf_and_preview_with_options(&cv, &options)?;
    if rendered.theme_source != cac_render::ThemeSource::Project || rendered.theme != project.name {
        return Err(Error::ThemeProject(
            "rendering did not resolve the project-local development theme".into(),
        ));
    }
    let shared_artifacts = if shared {
        cac_render::test_shared_theme(&options)
            .map_err(|error| Error::ThemeProject(error.to_string()))?
    } else {
        Vec::new()
    };
    let readme = metadata::readme(&manifest, width, height);
    let mut generated = BTreeMap::new();
    generated.insert("README.md".to_owned(), readme.into_bytes());
    generated.insert("preview.jpg".to_owned(), preview);
    files.retain(|path| !matches!(path.as_str(), "theme.json" | "README.md" | "preview.jpg"));
    for path in files {
        generated.insert(path.clone(), fs::read(theme_dir.join(path))?);
    }
    manifest.preview = Some("preview.jpg".into());
    manifest.files = generated
        .iter()
        .map(|(path, bytes)| ThemeFile {
            path: path.clone(),
            sha256: sha256_hex(bytes),
        })
        .collect();
    metadata::validate_packaged(&manifest).map_err(Error::ThemeProject)?;
    let output = project.root.join(crate::project::OUTPUT_DIR);
    if let Ok(metadata) = fs::symlink_metadata(&output)
        && (!metadata.is_dir() || metadata.file_type().is_symlink())
    {
        return Err(Error::ThemeProject(
            "dist must be a regular directory".into(),
        ));
    }
    fs::create_dir_all(&output)?;
    let pdf_path = output.join(format!("{}.pdf", project.name));
    let mut artifacts = vec![
        (theme_dir.join("README.md"), generated["README.md"].clone()),
        (
            theme_dir.join("preview.jpg"),
            generated["preview.jpg"].clone(),
        ),
        (manifest_path, metadata::bytes(&manifest)?),
        (pdf_path.clone(), rendered.bytes),
    ];
    for artifact in shared_artifacts {
        artifacts.push((
            output.join(format!("{}-shared-{}.pdf", project.name, artifact.name)),
            artifact.pdf.bytes,
        ));
    }
    for (path, _) in &artifacts {
        if let Ok(metadata) = fs::symlink_metadata(path)
            && !metadata.is_file()
        {
            return Err(Error::ThemeProject(format!(
                "artifact is not a regular file: {}",
                path.display()
            )));
        }
    }
    let mut staged = Vec::new();
    for (path, bytes) in &artifacts {
        let mut file = tempfile::NamedTempFile::new_in(
            path.parent()
                .expect("artifact paths are files joined onto the project root"),
        )?;
        file.write_all(bytes)?;
        staged.push((file, path));
    }
    for (file, path) in staged {
        file.persist(path).map_err(|error| Error::Io(error.error))?;
    }
    print_result(
        "tested",
        pdf_path.strip_prefix(&project.root).unwrap_or(&pdf_path),
    );
    let preview_path = theme_dir.join("preview.jpg");
    print_result(
        "generated",
        preview_path
            .strip_prefix(&project.root)
            .unwrap_or(&theme_dir),
    );
    let readme_path = theme_dir.join("README.md");
    print_result(
        "generated",
        readme_path
            .strip_prefix(&project.root)
            .unwrap_or(&theme_dir),
    );
    Ok(TestedTheme { project, theme_dir })
}

fn collect_files(root: &Path) -> Result<Vec<String>> {
    let mut output = Vec::new();
    visit(root, root, &mut output)?;
    output.sort();
    Ok(output)
}

fn visit(root: &Path, directory: &Path, output: &mut Vec<String>) -> Result<()> {
    let mut entries = fs::read_dir(directory)?.collect::<std::result::Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            return Err(Error::ThemeProject(format!(
                "symlinks are not supported: {}",
                entry.path().display()
            )));
        }
        let relative = entry
            .path()
            .strip_prefix(root)
            .expect("entry is below theme root")
            .to_str()
            .ok_or_else(|| Error::ThemeProject("theme file paths must be UTF-8".into()))?
            .to_owned();
        #[cfg(windows)]
        let relative = relative.replace('\\', "/");
        if !metadata::safe_path(&relative) {
            return Err(Error::ThemeProject(format!(
                "unsafe theme path `{relative}`"
            )));
        }
        if file_type.is_dir() {
            visit(root, &entry.path(), output)?;
        } else if file_type.is_file() {
            output.push(relative);
        } else {
            return Err(Error::ThemeProject(format!(
                "unsupported theme entry: {}",
                entry.path().display()
            )));
        }
    }
    Ok(())
}

pub(super) fn verify_files(theme_dir: &Path, manifest: &ThemeMetadata) -> Result<()> {
    metadata::validate_packaged(manifest).map_err(Error::ThemeProject)?;
    let actual = collect_files(theme_dir)?
        .into_iter()
        .filter(|path| path != "theme.json")
        .collect::<BTreeSet<_>>();
    let declared = manifest
        .files
        .iter()
        .map(|file| file.path.clone())
        .collect();
    if actual != declared {
        return Err(Error::ThemeProject(
            "manifest file list does not match theme contents".into(),
        ));
    }
    for file in &manifest.files {
        let bytes = fs::read(theme_dir.join(&file.path))?;
        if sha256_hex(&bytes) != file.sha256 {
            return Err(Error::ThemeChecksum {
                theme: manifest.name.clone(),
                path: file.path.clone(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/theme_test.rs"]
mod tests;
