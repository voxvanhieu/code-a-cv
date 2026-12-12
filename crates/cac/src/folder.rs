//! A CV folder: the main CV, its section files, and its variants.
//!
//! The folder that holds the main CV (`cv.md`) may also hold one file per
//! section, named for the section's id (`experience.md` holds
//! `## Experience {.experience}`). A line `{{experience}}` in the main CV
//! places that file; files no line places go after the CV's sections.
//!
//! A sub-folder is a variant, named for the folder (`backend/`, and
//! `backend/senior/` inside it). A variant holds the files it changes: a
//! section file replaces the one with the same name or adds a section, and
//! a file named like the main CV changes the front matter key by key and,
//! when it has a body, replaces the main body. Front matter in a variant can
//! also `drop` sections, put them in an `order`, and keep content for some
//! `tags`. Nested variants apply on top of their parent.
//!
//! Everything is joined into one Markdown text and parsed once, so a CV
//! split into files reads exactly like the same CV in one file. Parse
//! errors point back at the file and line they came from.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use cac_core::CvDocument;
use cac_io::ParseError;
use serde_yaml_ng::{Mapping, Value};

use crate::cli::CvFormat;
use crate::error::{Error, Result};
use crate::project::Project;
use crate::source::{display, input_stem, is_stdio, read_cv, read_source};

/// Folder names that are never variants: build output and shared files.
const RESERVED: [&str; 2] = ["dist", "assets"];

/// A CV folder, found from its main CV file.
pub struct CvFolder {
    /// The main CV file, as given.
    pub main: PathBuf,
    /// The folder that holds it.
    pub dir: PathBuf,
}

/// One variant of a CV folder.
pub struct Variant {
    /// The variant's name: its folder path with `/`, like `backend/senior`.
    pub name: String,
    /// The Markdown files it holds directly.
    pub files: Vec<String>,
}

impl CvFolder {
    pub fn new(main: &Path) -> Self {
        let dir = main
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        Self {
            main: main.to_path_buf(),
            dir,
        }
    }

    fn main_name(&self) -> &std::ffi::OsStr {
        self.main.file_name().unwrap_or_default()
    }

    /// Every variant in the folder, parents before their children.
    pub fn variants(&self) -> Result<Vec<Variant>> {
        let mut variants = Vec::new();
        self.collect_variants(&self.dir, "", &mut variants)?;
        Ok(variants)
    }

    fn collect_variants(&self, dir: &Path, prefix: &str, out: &mut Vec<Variant>) -> Result<()> {
        let mut children = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if entry.file_type()?.is_dir() && is_variant_folder_name(name) {
                children.push((name.to_owned(), inside(dir, name)));
            }
        }
        children.sort();
        for (name, path) in children {
            let full = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            let mut files = markdown_files(&path)?;
            files.sort();
            let mut nested = Vec::new();
            self.collect_variants(&path, &full, &mut nested)?;
            if !files.is_empty() || !nested.is_empty() {
                out.push(Variant { name: full, files });
                out.extend(nested);
            }
        }
        Ok(())
    }

    /// The folder of a variant, or an error that lists the variants there are.
    fn variant_dir(&self, name: &str) -> Result<PathBuf> {
        let known = self.variants()?;
        if known.iter().any(|variant| variant.name == name) {
            let mut dir = self.dir.clone();
            for part in name.split('/') {
                dir = inside(&dir, part);
            }
            return Ok(dir);
        }
        Err(Error::Message(unknown_variant(name, &known)))
    }

    /// Join the folder, with `variant` applied, into one CV, with notes
    /// for `cac check`: sections an `order` leaves out, which go after the
    /// listed ones.
    pub fn load_with_notes(&self, variant: Option<&str>) -> Result<(CvDocument, Vec<String>)> {
        let (cv, notes, _, _) = self.load_joined(variant)?;
        Ok((cv, notes))
    }

    /// [`Self::load_with_notes`], plus the `locale` the deepest level's
    /// front matter declares, which sets how its dates read, and where each
    /// section and entry came from. Each entry's origin reads `file:line`.
    pub fn load_joined(
        &self,
        variant: Option<&str>,
    ) -> Result<(CvDocument, Vec<String>, Option<String>, Locations)> {
        let mut levels = vec![self.dir.clone()];
        if let Some(name) = variant {
            let target = self.variant_dir(name)?;
            let mut dir = self.dir.clone();
            for part in name.split('/') {
                dir = inside(&dir, part);
                levels.push(dir.clone());
            }
            debug_assert_eq!(dir, target);
        }
        let mut sources = Sources::default();
        let mut assembly = Assembly::default();
        for (depth, dir) in levels.iter().enumerate() {
            let main = inside(dir, self.main_name());
            if depth == 0 || main.is_file() {
                let text = read_source(&main)?;
                assembly.add_main(sources.add(&main, depth), &main, &text, depth == 0)?;
            }
            for file in markdown_files(dir)? {
                let path = inside(dir, &file);
                let id = file.trim_end_matches(".md").to_owned();
                if path.file_name() == Some(self.main_name()) {
                    continue;
                }
                let text = read_source(&path)?;
                if first_heading_level(&text) == Some(1) {
                    // Another whole CV beside this one, not a section.
                    continue;
                }
                // A deeper variant's file brings a dropped section back; a
                // file beside the `drop` that names it is a contradiction.
                if let Some(&dropper) = assembly.dropped_by.get(&id)
                    && assembly.dropped.contains(&id)
                    && sources.depths[dropper] == depth
                {
                    return Err(Error::Message(format!(
                        "{}: `drop` names section `{id}`, and `{}` sits in the same folder; keep one of them",
                        display(&sources.paths[dropper]).display(),
                        display(&path).display()
                    )));
                }
                assembly.dropped.remove(&id);
                assembly.files.insert(id, (sources.add(&path, depth), text));
            }
        }
        let (text, origins, appended) = assembly.join(&sources)?;
        let mut cv =
            cac_io::parse(&text, cac_io::InputFormat::Markdown).map_err(|error| match error {
                ParseError::Markdown { line, message } => {
                    let (source, line) = origins
                        .get(line.saturating_sub(1))
                        .copied()
                        .unwrap_or((0, line));
                    Error::SourceParse {
                        path: sources.paths[source].clone(),
                        error: ParseError::Markdown { line, message },
                    }
                }
                other => Error::SourceParse {
                    path: self.main.clone(),
                    error: other,
                },
            })?;
        let label = |line: usize| {
            let (source, line) = origins
                .get(line.saturating_sub(1))
                .copied()
                .unwrap_or((0, line));
            sources.label(source, line)
        };
        let mut locations = Locations {
            file: display(&self.main).display().to_string(),
            sections: BTreeMap::new(),
        };
        // The parser sees one heading per section, so the lists line up.
        if let Ok(lines) = cac_io::section_heading_lines(&text)
            && lines.len() == cv.sections.len()
        {
            for (section, line) in cv.sections.iter().zip(lines) {
                locations.sections.insert(section.id.clone(), label(line));
            }
        }
        for entry in cv
            .sections
            .iter_mut()
            .flat_map(|section| &mut section.entries)
        {
            if let Some(line) = joined_line(&entry.origin.path) {
                entry.origin.path = label(line);
            }
        }
        for (source, line, key, value) in &assembly.overrides {
            cac_io::replace_profile_field(&mut cv, key, value, *line).map_err(|error| {
                Error::SourceParse {
                    path: sources.paths[*source].clone(),
                    error,
                }
            })?;
        }
        let mut notes = assembly.shape(&mut cv, &sources)?;
        // With an `order`, its own note covers the sections it leaves out.
        if assembly.order.is_none() {
            let main = assembly.body.as_ref().map_or(0, |(source, ..)| *source);
            for (id, source) in appended {
                if cv.sections.iter().any(|section| section.id == id) {
                    notes.push(format!(
                        "{} has no `{{{{{id}}}}}` line in {}, so section `{id}` goes after the others; add that line or an `order` to place it",
                        display(&sources.paths[source]).display(),
                        display(&sources.paths[main]).display()
                    ));
                }
            }
        }
        let locale = assembly
            .front
            .get("locale")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|locale| !locale.is_empty())
            .map(str::to_owned);
        Ok((cv, notes, locale, locations))
    }
}

/// The line an entry's origin names in the text it was parsed from:
/// `line 12` is 12.
fn joined_line(origin: &str) -> Option<usize> {
    origin.strip_prefix("line ")?.parse().ok()
}

/// Where a loaded CV's parts came from, for messages that point at them.
#[derive(Clone, Debug, Default)]
pub struct Locations {
    /// The CV file (or `stdin`), for anything no line pins down.
    pub file: String,
    /// Each section's heading as `file:line`, by section id. Empty for a
    /// CV that is not Markdown.
    pub sections: BTreeMap<String, String>,
}

impl Locations {
    /// Where the part a diagnostic path names came from: an entry's
    /// `file:line`, a section heading's `file:line`, or, where the file
    /// has no lines to point at (JSON, YAML, TOML, stdin), the file and
    /// the path inside it: `cv.json sections[1].entries[0]`.
    pub fn of(&self, cv: &CvDocument, path: &str) -> String {
        self.line_of(cv, path).unwrap_or_else(|| {
            if path.starts_with("sections[") {
                format!("{} {path}", self.file)
            } else {
                self.file.clone()
            }
        })
    }

    fn line_of(&self, cv: &CvDocument, path: &str) -> Option<String> {
        let index = |text: &str, key: &str| -> Option<(usize, usize)> {
            let rest = text.strip_prefix(key)?.strip_prefix('[')?;
            let end = rest.find(']')?;
            Some((rest[..end].parse().ok()?, key.len() + end + 2))
        };
        let (section_index, used) = index(path, "sections")?;
        let section = cv.sections.get(section_index)?;
        let entry = path[used..]
            .strip_prefix('.')
            .and_then(|rest| index(rest, "entries"))
            .and_then(|(entry_index, _)| section.entries.get(entry_index));
        if let Some(entry) = entry {
            let origin = &entry.origin.path;
            if let Some(line) = joined_line(origin) {
                return Some(format!("{}:{line}", self.file));
            }
            if !origin.is_empty() {
                return Some(origin.clone());
            }
        }
        self.sections.get(&section.id).cloned()
    }
}

/// `dir/name`, without a leading `./` when `dir` is the working directory,
/// so messages name `backend/skills.md`.
pub(crate) fn inside(dir: &Path, name: impl AsRef<Path>) -> PathBuf {
    if dir == Path::new(".") {
        name.as_ref().to_path_buf()
    } else {
        dir.join(name)
    }
}

/// The files a CV was joined from, by index.
#[derive(Default)]
struct Sources {
    paths: Vec<PathBuf>,
    /// How deep each file's folder is: 0 for the CV folder, 1 for a
    /// variant, 2 for a variant inside it.
    depths: Vec<usize>,
}

impl Sources {
    fn add(&mut self, path: &Path, depth: usize) -> usize {
        self.paths.push(path.to_path_buf());
        self.depths.push(depth);
        self.paths.len() - 1
    }

    fn label(&self, source: usize, line: usize) -> String {
        format!("{}:{line}", display(&self.paths[source]).display())
    }
}

/// What the folder's levels add up to, before it is joined.
#[derive(Default)]
struct Assembly {
    /// Front matter, merged key by key, with where each level's began.
    front: Mapping,
    /// The levels that had front matter: (source, raw text, first line).
    front_sources: Vec<(usize, String, usize)>,
    /// The body of the deepest main file that has one.
    body: Option<(usize, String, usize)>,
    /// Section files by id; a deeper level's file replaces its parent's.
    files: BTreeMap<String, (usize, String)>,
    dropped: BTreeSet<String>,
    /// Who dropped each id, for the error when it names no section.
    dropped_by: BTreeMap<String, usize>,
    order: Option<(usize, Vec<String>)>,
    tags: Option<(usize, Vec<String>)>,
    /// Profile keys variants set, applied after parsing so they replace
    /// the main CV's values: (source, line, key, value).
    overrides: Vec<(usize, usize, String, String)>,
}

impl Assembly {
    fn add_main(&mut self, source: usize, path: &Path, text: &str, root: bool) -> Result<()> {
        let (front, body, body_line) = split_front_matter(text);
        if let Some((raw, line)) = front {
            let mapping = match serde_yaml_ng::from_str::<Value>(&raw) {
                Ok(Value::Mapping(mapping)) => mapping,
                Ok(Value::Null) => Mapping::new(),
                Ok(_) => {
                    return Err(located(
                        path,
                        line,
                        "front matter must be a mapping of keys to values",
                    ));
                }
                Err(error) => {
                    let at = error.location().map_or(line, |at| line + at.line());
                    return Err(located(path, at, &format!("invalid front matter: {error}")));
                }
            };
            let mut contributed = false;
            for (key, value) in mapping {
                let name = key.as_str().map(str::to_ascii_lowercase);
                match name.as_deref() {
                    Some("drop") => {
                        for id in id_list(path, line, "drop", &value)? {
                            self.dropped_by.insert(id.clone(), source);
                            self.dropped.insert(id);
                        }
                    }
                    Some("order") => {
                        self.order = Some((source, id_list(path, line, "order", &value)?));
                    }
                    Some("tags") => {
                        self.tags = Some((source, id_list(path, line, "tags", &value)?));
                    }
                    // A variant's profile keys replace what the main CV
                    // says, in its front matter or under its name.
                    Some(other) if !root && !matches!(other, "locale" | "packs") => {
                        let value = front_value(path, line, other, &value)?;
                        self.overrides
                            .retain(|(_, _, key, _)| key.as_str() != other);
                        self.overrides.push((source, line, other.to_owned(), value));
                    }
                    Some(declaration @ ("locale" | "packs")) => {
                        let declaration = Value::String(declaration.to_owned());
                        self.front.retain(|key, _| {
                            key.as_str().map(str::to_ascii_lowercase).as_deref()
                                != declaration.as_str()
                        });
                        self.front.insert(declaration, value);
                        contributed = true;
                    }
                    _ => {
                        self.front.insert(key, value);
                        contributed = true;
                    }
                }
            }
            if contributed || root {
                self.front_sources.push((source, raw, line));
            }
        }
        if !root && !body.trim().is_empty() && first_heading_level(&body) != Some(1) {
            return Err(located(
                path,
                body_line
                    + body
                        .lines()
                        .take_while(|line| line.trim().is_empty())
                        .count(),
                "a variant's body replaces the main CV's whole body, so it starts with the `# Name` heading; to change only header fields, use front matter",
            ));
        }
        if root || !body.trim().is_empty() {
            self.body = Some((source, body, body_line));
        }
        Ok(())
    }

    /// The joined Markdown, for each of its lines the file and line it
    /// came from, and the section files no `{{id}}` line placed, which go
    /// at the end.
    #[allow(clippy::type_complexity)]
    fn join(
        &self,
        sources: &Sources,
    ) -> Result<(String, Vec<(usize, usize)>, Vec<(String, usize)>)> {
        let mut out = Lines::default();
        // Front matter: one level's text verbatim when it alone has any and
        // uses no folder keys, so its errors keep their lines; otherwise the
        // merged mapping, whose errors point at the first file.
        let verbatim = match self.front_sources.as_slice() {
            [(source, raw, line)] if self.front.len() == count_keys(raw) => {
                Some((*source, raw.as_str(), *line))
            }
            _ => None,
        };
        if let Some((source, raw, line)) = verbatim {
            out.push("---", source, line.saturating_sub(1).max(1));
            for (offset, text) in raw.lines().enumerate() {
                out.push(text, source, line + offset);
            }
            out.push("---", source, line + raw.lines().count());
        } else if !self.front.is_empty() {
            let (source, _, line) = self.front_sources[0];
            let raw = serde_yaml_ng::to_string(&self.front)?;
            out.push("---", source, line);
            for text in raw.lines() {
                out.push(text, source, line);
            }
            out.push("---", source, line);
        }
        let (body_source, body, body_line) = self.body.as_ref().expect("the root sets a body");
        let mut placed = BTreeSet::new();
        let mut fence = Fence::default();
        // While an inline section a variant's file replaces is skipped.
        let mut skipping = false;
        for (offset, text) in body.lines().enumerate() {
            let line = body_line + offset;
            let at = || sources.label(*body_source, line);
            if fence.track(text) {
                if !skipping {
                    out.push(text, *body_source, line);
                }
                continue;
            }
            let level = heading_level(text);
            if skipping && (level.is_some_and(|level| level <= 2) || placeholder(text).is_some()) {
                skipping = false;
            }
            if level == Some(2)
                && let Some(id) = cac_io::heading_section_id(text.trim_start()[2..].trim())
                && let Some((source, file)) = self.files.get(&id)
            {
                // A variant's section file replaces the section the main CV
                // writes inline; in the same folder that is two copies.
                if sources.depths[*source] <= sources.depths[*body_source] {
                    return Err(Error::Message(format!(
                        "{}: section `{id}` is written here and in `{}`; keep one of them",
                        at(),
                        display(&sources.paths[*source]).display()
                    )));
                }
                if !placed.insert(id.clone()) {
                    return Err(Error::Message(format!(
                        "{}: section `{id}` is already placed above; place each section file once",
                        at()
                    )));
                }
                out.section(&id, *source, file, sources)?;
                skipping = true;
                continue;
            }
            if skipping {
                continue;
            }
            let Some(id) = placeholder(text) else {
                out.push(text, *body_source, line);
                continue;
            };
            if !valid_id(id) {
                return Err(Error::Message(format!(
                    "{}: `{{{{{id}}}}}` is not a section id; use lowercase letters, digits and hyphens",
                    at()
                )));
            }
            if !placed.insert(id.to_owned()) {
                return Err(Error::Message(format!(
                    "{}: section `{id}` is already placed above; place each section file once",
                    at()
                )));
            }
            let Some((source, file)) = self.files.get(id) else {
                return Err(Error::Message(format!(
                    "{}: `{{{{{id}}}}}` names no section file; add `{id}.md` beside the CV, or remove the line",
                    at()
                )));
            };
            out.section(id, *source, file, sources)?;
        }
        let mut appended = Vec::new();
        for (id, (source, file)) in &self.files {
            if !placed.contains(id) {
                out.section(id, *source, file, sources)?;
                appended.push((id.clone(), *source));
            }
        }
        Ok((out.text, out.origins, appended))
    }

    /// Apply `drop`, `tags` and `order` to the parsed CV.
    fn shape(&self, cv: &mut CvDocument, sources: &Sources) -> Result<Vec<String>> {
        let mut notes = Vec::new();
        let written: BTreeSet<String> = cv
            .sections
            .iter()
            .map(|section| section.id.clone())
            .collect();
        let ids = cv
            .sections
            .iter()
            .map(|section| format!("`{}`", section.id))
            .collect::<Vec<_>>()
            .join(", ");
        for id in &self.dropped {
            if !cv.sections.iter().any(|section| &section.id == id) {
                let source = self.dropped_by.get(id).copied().unwrap_or(0);
                return Err(Error::Message(format!(
                    "{}: `drop` names section `{id}`, which this CV does not have; its sections are {}",
                    display(&sources.paths[source]).display(),
                    ids
                )));
            }
        }
        cv.sections
            .retain(|section| !self.dropped.contains(&section.id));
        if let Some((source, tags)) = &self.tags {
            let tags: BTreeSet<String> = tags.iter().cloned().collect();
            // Shared content alone is not a variant: tags nothing carries
            // are a typo, as with `cac build --tags`.
            let matched = cv.sections.iter().any(|section| {
                !section.tags.is_disjoint(&tags)
                    || section
                        .entries
                        .iter()
                        .any(|entry| !entry.tags.is_disjoint(&tags))
            });
            if !matched {
                return Err(Error::Message(format!(
                    "{}: `tags` names {}, which no section or entry carries",
                    display(&sources.paths[*source]).display(),
                    tags.iter()
                        .map(|tag| format!("`{tag}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }
            *cv = cv.variant(&tags).ok_or_else(|| {
                Error::Message(format!(
                    "{}: `tags` keeps nothing; no section or entry is tagged {}",
                    display(&sources.paths[*source]).display(),
                    tags.iter().cloned().collect::<Vec<_>>().join(", ")
                ))
            })?;
        }
        if let Some((source, order)) = &self.order {
            let mut sorted = Vec::with_capacity(cv.sections.len());
            for id in order {
                let Some(at) = cv.sections.iter().position(|section| &section.id == id) else {
                    // Gone through `drop` or `tags`: nothing to place.
                    if written.contains(id) {
                        continue;
                    }
                    return Err(Error::Message(format!(
                        "{}: `order` names section `{id}`, which this CV does not have; its sections are {}",
                        display(&sources.paths[*source]).display(),
                        ids
                    )));
                };
                sorted.push(cv.sections.remove(at));
            }
            for section in &cv.sections {
                notes.push(format!(
                    "section `{}` is not in the `order` of {}, so it goes after the sections listed there",
                    section.id,
                    display(&sources.paths[*source]).display()
                ));
            }
            sorted.append(&mut cv.sections);
            cv.sections = sorted;
        }
        Ok(notes)
    }
}

/// Joined text with each line's origin.
#[derive(Default)]
struct Lines {
    text: String,
    origins: Vec<(usize, usize)>,
}

impl Lines {
    fn push(&mut self, text: &str, source: usize, line: usize) {
        self.text.push_str(text);
        self.text.push('\n');
        self.origins.push((source, line));
    }

    /// A section file, its heading given the file's id, with blank lines
    /// around it so it never runs into its neighbours.
    fn section(&mut self, id: &str, source: usize, text: &str, sources: &Sources) -> Result<()> {
        self.push("", source, 1);
        let mut heading_seen = false;
        let mut fence = Fence::default();
        for (offset, line_text) in text.lines().enumerate() {
            let line = offset + 1;
            let at = || sources.label(source, line);
            if fence.track(line_text) {
                self.push(line_text, source, line);
                continue;
            }
            match heading_level(line_text) {
                Some(2) if !heading_seen => {
                    heading_seen = true;
                    let heading = line_text.trim_start()[2..].trim();
                    let heading = cac_io::heading_with_id(heading, id)
                        .map_err(|message| Error::Message(format!("{}: {message}", at())))?;
                    self.push(&format!("## {heading}"), source, line);
                }
                Some(level @ (1 | 2)) => {
                    return Err(Error::Message(format!(
                        "{}: a section file holds one `## ` section{}; move this heading to its own file",
                        at(),
                        if level == 1 { " and no `# ` name" } else { "" }
                    )));
                }
                _ if !heading_seen && !line_text.trim().is_empty() => {
                    return Err(Error::Message(format!(
                        "{}: a section file starts with its `## ` heading, like `## Experience {{.experience}}`; name files that are not sections with a leading `_`",
                        at()
                    )));
                }
                _ => self.push(line_text, source, line),
            }
        }
        if !heading_seen {
            return Err(Error::Message(format!(
                "{}: a section file starts with its `## ` heading, like `## Experience {{.experience}}`",
                sources.label(source, 1)
            )));
        }
        self.push("", source, text.lines().count().max(1));
        Ok(())
    }
}

/// Code fences, so lines inside one are never headings or placeholders.
#[derive(Default)]
pub(crate) struct Fence {
    open: Option<String>,
}

impl Fence {
    /// Whether `line` is a fence or inside one.
    pub(crate) fn track(&mut self, line: &str) -> bool {
        let trimmed = line.trim_start();
        let marker: String = trimmed
            .chars()
            .take_while(|c| *c == '`' || *c == '~')
            .collect();
        let is_fence =
            marker.len() >= 3 && marker.chars().all(|c| c == marker.as_bytes()[0] as char);
        match &self.open {
            Some(open) => {
                if is_fence
                    && marker.starts_with(open.as_str())
                    && trimmed[marker.len()..].trim().is_empty()
                {
                    self.open = None;
                }
                true
            }
            None if is_fence => {
                self.open = Some(marker);
                true
            }
            None => false,
        }
    }
}

pub(crate) fn heading_level(line: &str) -> Option<usize> {
    if line.starts_with("    ") || line.starts_with('\t') {
        return None;
    }
    let trimmed = line.trim_start();
    let level = trimmed.chars().take_while(|c| *c == '#').count();
    let rest = &trimmed[level..];
    ((1..=6).contains(&level) && (rest.is_empty() || rest.starts_with([' ', '\t'])))
        .then_some(level)
}

/// The level of a file's first heading outside front matter and fences.
fn first_heading_level(text: &str) -> Option<usize> {
    let (_, body, _) = split_front_matter(text);
    let mut fence = Fence::default();
    body.lines()
        .filter(|line| !fence.track(line))
        .find_map(heading_level)
}

/// `{{id}}` alone on a line.
pub(crate) fn placeholder(line: &str) -> Option<&str> {
    line.trim()
        .strip_prefix("{{")?
        .strip_suffix("}}")
        .map(str::trim)
}

/// Front matter's raw text and first line, the body, and the body's first
/// line (all 1-based).
fn split_front_matter(text: &str) -> (Option<(String, usize)>, String, usize) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return (None, text.to_owned(), 1);
    }
    let mut raw = Vec::new();
    for (offset, line) in lines.by_ref().enumerate() {
        if matches!(line.trim_end(), "---" | "...") {
            let body: Vec<&str> = lines.collect();
            let mut body = body.join("\n");
            body.push('\n');
            return (Some((raw.join("\n"), 2)), body, offset + 3);
        }
        raw.push(line);
    }
    (None, text.to_owned(), 1)
}

/// Every key in raw front matter, folder keys included: a count that
/// matches the merged CV keys only when there are no folder keys.
fn count_keys(raw: &str) -> usize {
    match serde_yaml_ng::from_str::<Value>(raw) {
        Ok(Value::Mapping(mapping)) => mapping.len(),
        _ => usize::MAX,
    }
}

fn id_list(path: &Path, line: usize, key: &str, value: &Value) -> Result<Vec<String>> {
    let items: Vec<&Value> = match value {
        Value::Sequence(items) => items.iter().collect(),
        Value::String(_) => vec![value],
        _ => {
            return Err(located(
                path,
                line,
                &format!("front matter `{key}` must be a list of section ids"),
            ));
        }
    };
    items
        .into_iter()
        .map(|item| {
            item.as_str()
                .map(|id| id.trim().to_ascii_lowercase())
                .filter(|id| valid_id(id))
                .ok_or_else(|| {
                    located(
                        path,
                        line,
                        &format!(
                            "front matter `{key}` takes lowercase ids with hyphens, like [projects, talks]"
                        ),
                    )
                })
        })
        .collect()
}

/// A variant's profile value as text; null or empty removes the field.
fn front_value(path: &Path, line: usize, key: &str, value: &Value) -> Result<String> {
    match value {
        Value::Null => Ok(String::new()),
        Value::String(text) => Ok(text.clone()),
        Value::Number(number) => Ok(number.to_string()),
        Value::Bool(flag) => Ok(flag.to_string()),
        _ => Err(located(
            path,
            line,
            &format!("front matter `{key}` must be a scalar value"),
        )),
    }
}

fn located(path: &Path, line: usize, message: &str) -> Error {
    Error::SourceParse {
        path: path.to_path_buf(),
        error: ParseError::Markdown {
            line,
            message: message.to_owned(),
        },
    }
}

/// The `.md` files in `dir` whose names are section ids.
fn markdown_files(dir: &Path) -> Result<Vec<String>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if let Some(stem) = name.strip_suffix(".md")
            && valid_id(stem)
            && entry.file_type()?.is_file()
        {
            files.push(name.to_owned());
        }
    }
    files.sort();
    Ok(files)
}

/// A section id or variant name part: lowercase letters, digits and inner
/// hyphens.
pub fn valid_id(id: &str) -> bool {
    id.chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && !id.ends_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn is_variant_folder_name(name: &str) -> bool {
    valid_id(name) && !RESERVED.contains(&name)
}

/// Whether `name` could name a variant, like `backend/senior`.
pub fn looks_like_variant(name: &str) -> bool {
    !name.is_empty() && name.split('/').all(is_variant_folder_name)
}

fn unknown_variant(name: &str, known: &[Variant]) -> String {
    if known.is_empty() {
        format!(
            "there is no variant `{name}`: this CV has no variants yet; a variant is a folder beside the CV, like `{name}/`"
        )
    } else {
        format!(
            "there is no variant `{name}`; this CV has {}",
            known
                .iter()
                .map(|variant| format!("`{}`", variant.name))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

/// A folder given on the command line as a variant of `folder`: its name,
/// or `None` for the CV folder itself.
pub fn variant_of(folder: &CvFolder, path: &Path) -> Result<Option<String>> {
    let base = std::path::absolute(&folder.dir)?;
    let target = std::path::absolute(path)?;
    let normalize = |path: &Path| -> PathBuf {
        let mut out = PathBuf::new();
        for component in path.components() {
            match component {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    out.pop();
                }
                other => out.push(other),
            }
        }
        out
    };
    let (base, target) = (normalize(&base), normalize(&target));
    let Ok(relative) = target.strip_prefix(&base) else {
        return Err(Error::Message(format!(
            "`{}` is a folder outside the CV folder `{}`; a variant is a folder beside the CV",
            display(path).display(),
            display(&folder.dir).display()
        )));
    };
    let parts: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.is_empty() {
        return Ok(None);
    }
    let name = parts.join("/");
    if !looks_like_variant(&name) {
        return Err(Error::Message(format!(
            "`{}` is not a variant: variant folders are named with lowercase letters, digits and hyphens, and `dist` and `assets` are reserved",
            display(path).display()
        )));
    }
    Ok(Some(name))
}

/// A CV read for a command: the document, the name its artifacts start
/// with, and the variant it is, if any.
pub struct Loaded {
    pub cv: CvDocument,
    pub stem: String,
    pub variant: Option<String>,
    /// Notes on how the CV folder was joined, for `cac check`.
    pub notes: Vec<String>,
    /// The `locale` the CV's front matter declares, which overrides the
    /// settings' `style.locale` for this CV.
    pub locale: Option<String>,
    /// Where the CV's sections and entries came from, for `cac check`.
    pub locations: Locations,
}

/// What a command's CV argument names: nothing (the project's CV), `-`, a
/// CV file, or a variant folder (`backend`, `backend/senior`).
pub fn load_input(
    project: &Project,
    input: Option<&Path>,
    format: Option<CvFormat>,
) -> Result<Loaded> {
    let main = project.cv_path();
    match input {
        Some(path) if is_stdio(path) => Ok(Loaded {
            cv: read_cv(path, format)?,
            stem: input_stem(path).to_owned(),
            variant: None,
            notes: Vec::new(),
            locale: None,
            locations: Locations {
                file: "stdin".to_owned(),
                sections: BTreeMap::new(),
            },
        }),
        Some(path) if path.is_dir() || names_missing_variant(path) => {
            if !is_markdown(&main, format) {
                return Err(Error::Message(format!(
                    "variants need a Markdown CV, and `{}` is not one",
                    display(&main).display()
                )));
            }
            let folder = CvFolder::new(&main);
            let variant = if path.is_dir() {
                variant_of(&folder, path)?
            } else {
                Some(path.to_string_lossy().replace('\\', "/"))
            };
            load_folder(&folder, variant)
        }
        Some(path) => load_file(path, format),
        None => load_file(&main, format),
    }
}

/// The root CV of `main`'s folder and every variant, for `build --all`.
pub fn load_all(main: &Path, format: Option<CvFormat>) -> Result<Vec<Loaded>> {
    if !is_markdown(main, format) {
        return Err(Error::Message(format!(
            "`--all` builds a CV folder's variants, which need a Markdown CV; `{}` is not one",
            display(main).display()
        )));
    }
    let folder = CvFolder::new(main);
    let mut loaded = vec![load_folder(&folder, None)?];
    for variant in folder.variants()? {
        loaded.push(load_folder(&folder, Some(variant.name))?);
    }
    Ok(loaded)
}

fn load_file(path: &Path, format: Option<CvFormat>) -> Result<Loaded> {
    if !is_markdown(path, format) {
        return Ok(Loaded {
            cv: read_cv(path, format)?,
            stem: input_stem(path).to_owned(),
            variant: None,
            notes: Vec::new(),
            locale: None,
            locations: Locations {
                file: display(path).display().to_string(),
                sections: BTreeMap::new(),
            },
        });
    }
    load_folder(&CvFolder::new(path), None)
}

fn load_folder(folder: &CvFolder, variant: Option<String>) -> Result<Loaded> {
    let (cv, notes, locale, locations) = folder.load_joined(variant.as_deref())?;
    Ok(Loaded {
        cv,
        stem: input_stem(&folder.main).to_owned(),
        variant,
        notes,
        locale,
        locations,
    })
}

fn is_markdown(path: &Path, format: Option<CvFormat>) -> bool {
    match format {
        Some(format) => matches!(format, CvFormat::Markdown),
        None => path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                matches!(extension.to_ascii_lowercase().as_str(), "md" | "markdown")
            }),
    }
}

/// A path that does not exist and reads like a variant name, so the error
/// can list the variants rather than say a file is missing.
fn names_missing_variant(path: &Path) -> bool {
    !path.exists()
        && path.extension().is_none()
        && looks_like_variant(&path.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_a_whole_line() {
        assert_eq!(placeholder("{{experience}}"), Some("experience"));
        assert_eq!(placeholder("  {{ skills }} "), Some("skills"));
        assert_eq!(placeholder("see {{x}}"), None);
    }

    #[test]
    fn front_matter_splits_with_lines() {
        let (front, body, line) = split_front_matter("---\nname: A\n---\n# A\n");
        assert_eq!(front, Some(("name: A".to_owned(), 2)));
        assert_eq!(body, "# A\n");
        assert_eq!(line, 4);
    }

    #[test]
    fn fences_hide_headings() {
        assert_eq!(first_heading_level("```\n# no\n```\n## Yes\n"), Some(2));
    }

    #[test]
    fn fences_close_on_the_same_marker_at_least_as_long() {
        let mut fence = Fence::default();
        assert!(fence.track("~~~~ rust"));
        assert!(fence.track("```"), "a backtick line inside a tilde fence");
        assert!(fence.track("~~~"), "a shorter marker does not close");
        assert!(fence.track("~~~~~"), "a longer marker closes");
        assert!(!fence.track("## Heading"));
        assert!(!fence.track("``"), "two backticks are not a fence");
    }

    #[test]
    fn headings_need_a_space_and_at_most_three_spaces_of_indent() {
        assert_eq!(heading_level("## Skills"), Some(2));
        assert_eq!(heading_level("   # Name"), Some(1));
        assert_eq!(heading_level("##"), Some(2));
        assert_eq!(heading_level("##Skills"), None);
        assert_eq!(heading_level("    ## code"), None);
        assert_eq!(heading_level("\t## code"), None);
        assert_eq!(heading_level("####### seven"), None);
    }

    #[test]
    fn front_matter_handles_a_bom_a_dot_close_and_no_close() {
        let (front, body, line) = split_front_matter("\u{feff}---\na: 1\n...\nbody\n");
        assert_eq!(front, Some(("a: 1".to_owned(), 2)));
        assert_eq!((body.as_str(), line), ("body\n", 4));
        let (front, body, line) = split_front_matter("---\na: 1\n# never closed\n");
        assert_eq!(front, None);
        assert_eq!((body.as_str(), line), ("---\na: 1\n# never closed\n", 1));
    }

    #[test]
    fn ids_and_variant_names() {
        for good in ["experience", "talks-2024", "2024", "a-b-c"] {
            assert!(valid_id(good), "{good}");
        }
        for bad in ["", "Experience", "-a", "a-", "a_b", "a b", "é"] {
            assert!(!valid_id(bad), "{bad}");
        }
        assert!(looks_like_variant("backend/senior"));
        assert!(!looks_like_variant("backend//senior"));
        assert!(!looks_like_variant("dist"));
        assert!(!looks_like_variant("backend/assets"));
        assert!(!looks_like_variant("cv.md"));
    }

    #[test]
    fn id_lists_take_a_list_or_one_id() {
        let path = Path::new("cv.md");
        let list = |yaml: &str| id_list(path, 2, "drop", &serde_yaml_ng::from_str(yaml).unwrap());
        assert_eq!(list("[Talks, projects]").unwrap(), ["talks", "projects"]);
        assert_eq!(list("talks").unwrap(), ["talks"]);
        assert!(list("{a: 1}").is_err());
        assert!(list("[my talks]").is_err());
    }

    /// A CV folder on disk for the joining tests.
    fn folder(files: &[(&str, &str)]) -> (tempfile::TempDir, CvFolder) {
        let directory = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let mut target = directory.path().to_path_buf();
            target.extend(path.split('/'));
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, text).unwrap();
        }
        let main = directory.path().join("cv.md");
        (directory, CvFolder::new(&main))
    }

    fn ids(cv: &CvDocument) -> Vec<&str> {
        cv.sections
            .iter()
            .map(|section| section.id.as_str())
            .collect()
    }

    const NAME: &str = "# Ada Lovelace\n\n";

    #[test]
    fn variants_list_parents_first_and_skip_folders_that_are_not_variants() {
        let (_directory, folder) = folder(&[
            ("cv.md", NAME),
            ("backend/senior/skills.md", "## Skills\n"),
            ("backend/cv.md", "---\nheadline: B\n---\n"),
            ("vi/skills.md", "## Kỹ năng {#skills}\n"),
            ("dist/cv.md", NAME),
            ("assets/photo.md", "## Photo\n"),
            ("_drafts/skills.md", "## Skills\n"),
            ("Notes/skills.md", "## Skills\n"),
            ("empty/readme.txt", "not markdown"),
        ]);
        let variants = folder.variants().unwrap();
        let names: Vec<&str> = variants
            .iter()
            .map(|variant| variant.name.as_str())
            .collect();
        assert_eq!(names, ["backend", "backend/senior", "vi"]);
        assert_eq!(variants[0].files, ["cv.md"]);
    }

    #[test]
    fn placeholders_place_files_and_the_rest_follow_in_name_order() {
        let (_directory, folder) = folder(&[
            (
                "cv.md",
                "# Ada Lovelace\n\n{{skills}}\n\n## Education\n\n- BSc\n",
            ),
            ("skills.md", "## Skills\n\n- Rust\n"),
            ("talks.md", "## Talks\n\n- One\n"),
            ("awards.md", "## Awards\n\n- One\n"),
            ("_notes.md", "anything at all"),
            ("README.md", "# Not a section\n"),
            ("other-cv.md", "# Another Person\n"),
        ]);
        let (cv, notes) = folder.load_with_notes(None).unwrap();
        assert_eq!(ids(&cv), ["skills", "education", "awards", "talks"]);
        assert_eq!(notes.len(), 2);
        for (note, id) in notes.iter().zip(["awards", "talks"]) {
            assert!(
                note.contains(&format!("{id}.md has no `{{{{{id}}}}}` line in ")),
                "{note}"
            );
            assert!(note.ends_with(&format!(
                "cv.md, so section `{id}` goes after the others; add that line or an `order` to place it"
            )));
        }
    }

    #[test]
    fn a_placeholder_line_inside_a_fence_is_text() {
        let (_directory, folder) = folder(&[(
            "cv.md",
            "# Ada Lovelace\n\n## Notes\n\n```\n{{skills}}\n```\n",
        )]);
        // The fence reaches the parser, which turns code blocks away, rather
        // than the line being read as a placeholder for a missing file.
        let message = folder.load_with_notes(None).unwrap_err().to_string();
        assert!(
            message.contains("code blocks are not supported"),
            "{message}"
        );
    }

    #[test]
    fn joining_mistakes_are_errors() {
        let cases: [(&[(&str, &str)], &str); 6] = [
            (
                &[("cv.md", "# A\n\n{{talks}}\n")],
                "`{{talks}}` names no section file; add `talks.md` beside the CV",
            ),
            (
                &[("cv.md", "# A\n\n{{Talks}}\n")],
                "`{{Talks}}` is not a section id",
            ),
            (
                &[
                    ("cv.md", "# A\n\n{{talks}}\n{{talks}}\n"),
                    ("talks.md", "## Talks\n"),
                ],
                "section `talks` is already placed above",
            ),
            (
                &[("cv.md", "# A\n\n## Talks\n"), ("talks.md", "## Talks\n")],
                "section `talks` is written here and in",
            ),
            (
                &[("cv.md", "# A\n"), ("talks.md", "Some text\n## Talks\n")],
                "a section file starts with its `## ` heading",
            ),
            (
                &[("cv.md", "# A\n"), ("talks.md", "## Talks\n\n## More\n")],
                "a section file holds one `## ` section",
            ),
        ];
        for (files, expected) in cases {
            let (_directory, folder) = folder(files);
            let message = folder.load_with_notes(None).unwrap_err().to_string();
            assert!(message.contains(expected), "{message}");
        }
    }

    #[test]
    fn a_section_file_must_agree_with_its_heading_id() {
        let (_directory, folder) =
            folder(&[("cv.md", NAME), ("talks.md", "## Talks {#speaking}\n")]);
        let message = folder.load_with_notes(None).unwrap_err().to_string();
        assert!(
            message.contains(
                "the heading names its section `#speaking`, but the file name makes it `talks`"
            ),
            "{message}"
        );
    }

    #[test]
    fn variant_layers_add_up() {
        let (_directory, folder) = folder(&[
            (
                "cv.md",
                "---\nheadline: Engineer\n---\n# Ada Lovelace\n\n## Skills\n\n- Rust\n\n## Talks\n\n- One\n",
            ),
            (
                "backend/cv.md",
                "---\ndrop: [talks]\nheadline: Backend engineer\n---\n",
            ),
            ("backend/skills.md", "## Skills\n\n- Go\n"),
            ("backend/senior/cv.md", "---\norder: [talks, skills]\n---\n"),
            ("backend/senior/talks.md", "## Talks\n\n- Keynote\n"),
        ]);
        let (root, _) = folder.load_with_notes(None).unwrap();
        assert_eq!(ids(&root), ["skills", "talks"]);
        let (backend, _) = folder.load_with_notes(Some("backend")).unwrap();
        assert_eq!(ids(&backend), ["skills"]);
        assert_eq!(
            backend.profile.headline.as_deref(),
            Some("Backend engineer")
        );
        let (senior, notes) = folder.load_with_notes(Some("backend/senior")).unwrap();
        assert_eq!(
            ids(&senior),
            ["talks", "skills"],
            "the deeper file brings talks back"
        );
        assert_eq!(senior.profile.headline.as_deref(), Some("Backend engineer"));
        assert!(notes.is_empty(), "{notes:?}");
    }

    #[test]
    fn an_order_that_leaves_sections_out_notes_them() {
        let (_directory, folder) = folder(&[
            (
                "cv.md",
                "# Ada Lovelace\n\n## Skills\n\n- Rust\n\n## Talks\n\n- One\n",
            ),
            ("short/cv.md", "---\norder: [talks]\n---\n"),
        ]);
        let (cv, notes) = folder.load_with_notes(Some("short")).unwrap();
        assert_eq!(ids(&cv), ["talks", "skills"]);
        assert_eq!(notes.len(), 1);
        assert!(
            notes[0].starts_with("section `skills` is not in the `order` of"),
            "{notes:?}"
        );
    }

    #[test]
    fn shaping_mistakes_name_the_variant_file() {
        let cases = [
            (
                "---\ndrop: [awards]\n---\n",
                "`drop` names section `awards`, which this CV does not have",
            ),
            (
                "---\norder: [awards]\n---\n",
                "`order` names section `awards`, which this CV does not have",
            ),
            (
                "---\ntags: [nothing]\n---\n",
                "`tags` names `nothing`, which no section or entry carries",
            ),
            (
                "---\n- a list\n---\n",
                "front matter must be a mapping of keys to values",
            ),
            (
                "---\nemail: [a, b]\n---\n",
                "front matter `email` must be a scalar value",
            ),
        ];
        for (variant, expected) in cases {
            let (_directory, folder) = folder(&[
                ("cv.md", "# Ada Lovelace\n\n## Skills\n\n- Rust\n"),
                ("v/cv.md", variant),
            ]);
            let message = folder.load_with_notes(Some("v")).unwrap_err().to_string();
            assert!(message.contains(expected), "{message}");
            assert!(message.replace('\\', "/").contains("v/cv.md"), "{message}");
        }
    }

    #[test]
    fn an_unknown_variant_lists_the_ones_there_are() {
        let (_directory, with_vi) = folder(&[("cv.md", NAME), ("vi/skills.md", "## Skills\n")]);
        let message = with_vi.load_with_notes(Some("de")).unwrap_err().to_string();
        assert_eq!(message, "there is no variant `de`; this CV has `vi`");
        let (_directory, bare) = folder(&[("cv.md", NAME)]);
        let message = bare.load_with_notes(Some("de")).unwrap_err().to_string();
        assert!(message.contains("this CV has no variants yet"), "{message}");
    }

    #[test]
    fn a_folder_path_names_its_variant() {
        let (directory, folder) =
            folder(&[("cv.md", NAME), ("backend/senior/skills.md", "## Skills\n")]);
        let senior = directory.path().join("backend").join("senior");
        assert_eq!(
            variant_of(&folder, &senior).unwrap().as_deref(),
            Some("backend/senior")
        );
        assert_eq!(variant_of(&folder, directory.path()).unwrap(), None);
        let outside = directory.path().join("..");
        assert!(
            variant_of(&folder, &outside)
                .unwrap_err()
                .to_string()
                .contains("outside the CV folder")
        );
        let reserved = directory.path().join("dist");
        assert!(
            variant_of(&folder, &reserved)
                .unwrap_err()
                .to_string()
                .contains("is not a variant")
        );
    }

    #[test]
    fn parse_errors_point_at_the_section_file_and_line() {
        let (_directory, folder) = folder(&[
            ("cv.md", "# Ada Lovelace\n\n{{experience}}\n"),
            (
                "experience.md",
                "## Experience {.experience}\n\n### Engineer\nPeriod: someday\n",
            ),
        ]);
        let message = folder
            .load_with_notes(None)
            .unwrap_err()
            .to_string()
            .replace('\\', "/");
        assert!(message.contains("experience.md"), "{message}");
        assert!(message.contains("line 4"), "{message}");
    }

    #[test]
    fn a_variant_body_starts_with_the_name_heading() {
        let (_directory, folder) = folder(&[
            ("cv.md", "# Ada Lovelace\n\n{{skills}}\n"),
            ("skills.md", "## Skills\n\n- Rust\n"),
            ("vi/cv.md", "---\nlocale: vi\n---\n\nKỹ sư phần mềm.\n"),
        ]);
        let message = folder.load_with_notes(Some("vi")).unwrap_err().to_string();
        assert!(message.contains("line 5"), "{message}");
        assert!(
            message.contains("a variant's body replaces the main CV's whole body, so it starts with the `# Name` heading"),
            "{message}"
        );
    }

    #[test]
    fn the_deepest_locale_wins_and_nested_variants_inherit_it() {
        let (_directory, folder) = folder(&[
            ("cv.md", "---\nlocale: en\n---\n# Ada Lovelace\n"),
            ("vi/cv.md", "---\nLocale: vi\n---\n"),
            ("vi/backend/cv.md", "---\nheadline: Backend\n---\n"),
            ("plain/skills.md", "## Skills\n\n- Rust\n"),
        ]);
        let locale = |variant| folder.load_joined(variant).unwrap().2;
        assert_eq!(locale(None).as_deref(), Some("en"));
        assert_eq!(locale(Some("vi")).as_deref(), Some("vi"));
        assert_eq!(locale(Some("vi/backend")).as_deref(), Some("vi"));
        assert_eq!(locale(Some("plain")).as_deref(), Some("en"));
    }
}
