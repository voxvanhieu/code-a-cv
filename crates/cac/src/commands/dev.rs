use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, SystemTime};

use clap::Args as ClapArgs;

use crate::commands::build;
use crate::error::{Error, Result};
use crate::project::{self, Project};
use crate::source::{display, is_stdio};

pub const ABOUT: &str = "Build the CV, then build it again whenever a project file changes";
pub const AFTER_HELP: &str = "Takes the same options as `cac build`. Watches the CV, its section files and variants, the settings and the project's themes. Press Ctrl-C to stop.\n\nExamples:\n  cac dev\n  cac dev backend --format pdf,html\n  cac dev --all";

/// How often the project is looked at for changes.
const POLL: Duration = Duration::from_millis(300);
/// How long to wait after a change for an editor to finish saving.
const SETTLE: Duration = Duration::from_millis(150);

#[derive(ClapArgs)]
pub struct DevArgs {
    #[command(flatten)]
    build: build::Args,
    /// Stop after this many builds; for tests.
    #[arg(long, hide = true)]
    max_builds: Option<usize>,
}

/// A file's modification time and size.
type Snapshot = BTreeMap<PathBuf, (Option<SystemTime>, u64)>;

pub fn run(args: DevArgs) -> Result<()> {
    if args.build.output.as_deref().is_some_and(is_stdio) {
        return Err(Error::Message(
            "`cac dev` writes files on every change; leave out `-o -`".into(),
        ));
    }
    let project = match &args.build.settings {
        Some(path) => Project::with_settings(path)?,
        None => Project::discover(&project::start_for(args.build.input.as_deref()))?,
    };
    let root = project.root.clone();
    let mut skip = vec![project.output_dir()];
    skip.extend(args.build.output.clone());
    let mut builds = 0;
    let mut state = snapshot(&root, &skip);
    loop {
        match build::run(args.build.clone()) {
            Ok(()) | Err(Error::CheckFailed) => {}
            Err(error) => eprintln!("error: {error}"),
        }
        builds += 1;
        if args.max_builds.is_some_and(|max| builds >= max) {
            return Ok(());
        }
        if builds == 1 {
            println!("WATCHING the project for changes; press Ctrl-C to stop");
        }
        let changed = loop {
            sleep(POLL);
            let now = snapshot(&root, &skip);
            if now != state {
                sleep(SETTLE);
                let settled = snapshot(&root, &skip);
                let changed = first_change(&state, &settled);
                state = settled;
                break changed;
            }
        };
        if let Some(path) = changed {
            println!("CHANGED {}", display(&path).display());
        }
    }
}

/// The first path that was added, removed or changed.
fn first_change(before: &Snapshot, after: &Snapshot) -> Option<PathBuf> {
    after
        .iter()
        .find(|(path, stamp)| before.get(*path) != Some(*stamp))
        .map(|(path, _)| path.clone())
        .or_else(|| {
            before
                .keys()
                .find(|path| !after.contains_key(*path))
                .cloned()
        })
}

/// Every file a build reads from the project: everything under the root
/// but the output, hidden folders other than `.cac`, and the schema the
/// build itself writes.
fn snapshot(root: &Path, skip: &[PathBuf]) -> Snapshot {
    let skip: Vec<PathBuf> = skip
        .iter()
        .filter_map(|path| std::path::absolute(path).ok())
        .collect();
    let mut files = Snapshot::new();
    walk(root, &skip, &mut files);
    files
}

fn walk(dir: &Path, skip: &[PathBuf], files: &mut Snapshot) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = if dir == Path::new(".") {
            PathBuf::from(entry.file_name())
        } else {
            entry.path()
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let hidden = name.starts_with('.') && name != ".cac";
            let absolute = std::path::absolute(&path).unwrap_or_else(|_| path.clone());
            if hidden
                || matches!(name.as_str(), "target" | "node_modules")
                || skip.contains(&absolute)
            {
                continue;
            }
            walk(&path, skip, files);
        } else if !name.ends_with(".schema.json") {
            let metadata = entry.metadata().ok();
            files.insert(
                path,
                (
                    metadata
                        .as_ref()
                        .and_then(|metadata| metadata.modified().ok()),
                    metadata.map_or(0, |metadata| metadata.len()),
                ),
            );
        }
    }
}
