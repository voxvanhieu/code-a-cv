use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use clap::Args as ClapArgs;

use crate::error::{Error, Result};
use crate::folder::{CvFolder, Fence, heading_level, placeholder, valid_id};
use crate::project::{self, Project};
use crate::source::{display, print_result, read_source};

pub const ABOUT: &str = "Move sections of the CV into their own files";
pub const AFTER_HELP: &str = "Each section moves to a file named for its id, like experience.md, and the CV keeps a {{experience}} line in its place. The CV builds the same before and after.\n\nExamples:\n  cac split\n  cac split experience projects\n  cac split --dry-run";

#[derive(ClapArgs)]
pub struct Args {
    #[arg(
        value_name = "SECTION",
        help = "Move only these sections, by id; defaults to every section written in the CV"
    )]
    sections: Vec<String>,
    #[arg(
        long,
        help = "List the files that would be written without writing them"
    )]
    dry_run: bool,
}

/// One inline section: its id and its lines in the main CV.
struct Inline {
    id: String,
    start: usize,
    end: usize,
}

pub fn run(args: Args) -> Result<()> {
    let project = Project::discover(&project::start_for(None))?;
    let main = project.cv_path();
    if main.extension().and_then(|extension| extension.to_str()) != Some("md") {
        return Err(Error::Message(format!(
            "`cac split` works on a Markdown CV, and `{}` is not one",
            display(&main).display()
        )));
    }
    let text = read_source(&main)?;
    let folder = CvFolder::new(&main);
    let before = folder.load_with_notes(None)?.0;
    let lines: Vec<&str> = text.lines().collect();
    let sections = inline_sections(&lines);
    let wanted: BTreeSet<&str> = args.sections.iter().map(String::as_str).collect();
    for id in &wanted {
        if !sections.iter().any(|section| section.id == *id) {
            let written = sections
                .iter()
                .map(|section| format!("`{}`", section.id))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(Error::Message(if written.is_empty() {
                format!(
                    "`{}` has no sections written in it to move",
                    display(&main).display()
                )
            } else {
                format!(
                    "`{}` has no section `{id}` written in it; the sections it holds are {written}",
                    display(&main).display()
                )
            }));
        }
    }
    let chosen: Vec<&Inline> = sections
        .iter()
        .filter(|section| wanted.is_empty() || wanted.contains(section.id.as_str()))
        .collect();
    if chosen.is_empty() {
        println!("NOTHING TO SPLIT");
        return Ok(());
    }
    let mut files = Vec::new();
    for section in &chosen {
        if !valid_id(&section.id) {
            return Err(Error::Message(format!(
                "section `{}` has an id that cannot be a file name; give it one with {{#id}} first",
                section.id
            )));
        }
        let path = folder.dir.join(format!("{}.md", section.id));
        let path = if folder.dir == std::path::Path::new(".") {
            PathBuf::from(format!("{}.md", section.id))
        } else {
            path
        };
        if path.exists() {
            return Err(Error::Message(format!(
                "`{}` already exists; move or rename it, then run `cac split` again",
                display(&path).display()
            )));
        }
        let body = lines[section.start..section.end].join("\n");
        files.push((path, format!("{}\n", body.trim_end())));
    }
    let mut rewritten: Vec<String> = Vec::new();
    let mut next = 0;
    for section in &chosen {
        rewritten.extend(
            lines[next..section.start]
                .iter()
                .map(|line| (*line).to_owned()),
        );
        rewritten.push(format!("{{{{{}}}}}", section.id));
        next = section.end;
    }
    rewritten.extend(lines[next..].iter().map(|line| (*line).to_owned()));
    let mut new_main = rewritten.join("\n");
    new_main.push('\n');
    if args.dry_run {
        for (path, _) in &files {
            print_result("would create", path);
        }
        print_result("would update", &main);
        return Ok(());
    }
    for (path, content) in &files {
        fs::write(path, content)?;
    }
    fs::write(&main, &new_main)?;
    // The split must not change the CV; if it would, put everything back.
    let after = folder.load_with_notes(None).map(|(cv, _)| cv);
    if !matches!(&after, Ok(after) if *after == before) {
        fs::write(&main, &text)?;
        for (path, _) in &files {
            fs::remove_file(path)?;
        }
        return Err(Error::Message(match after {
            Err(error) => format!("splitting would make the CV fail to read ({error}); nothing was changed"),
            Ok(_) => "splitting would change what the CV holds, so nothing was changed; split the sections one at a time to find the one that moves differently".to_owned(),
        }));
    }
    for (path, _) in &files {
        print_result("created", path);
    }
    print_result("updated", &main);
    Ok(())
}

/// The `##` sections written in the CV, each up to the next `#` or `##`
/// heading or `{{placeholder}}` line, without trailing blank lines.
fn inline_sections(lines: &[&str]) -> Vec<Inline> {
    let mut sections: Vec<Inline> = Vec::new();
    let mut fence = Fence::default();
    let mut open: Option<(String, usize)> = None;
    let close = |open: &mut Option<(String, usize)>, end: usize, sections: &mut Vec<Inline>| {
        if let Some((id, start)) = open.take() {
            let mut end = end;
            while end > start + 1 && lines[end - 1].trim().is_empty() {
                end -= 1;
            }
            sections.push(Inline { id, start, end });
        }
    };
    let body_start = front_matter_end(lines);
    for (index, line) in lines.iter().enumerate().skip(body_start) {
        if fence.track(line) {
            continue;
        }
        let level = heading_level(line);
        if level.is_some_and(|level| level <= 2) || placeholder(line).is_some() {
            close(&mut open, index, &mut sections);
        }
        if level == Some(2)
            && let Some(id) = cac_io::heading_section_id(line.trim_start()[2..].trim())
        {
            open = Some((id, index));
        }
    }
    close(&mut open, lines.len(), &mut sections);
    sections
}

/// The first line after front matter.
fn front_matter_end(lines: &[&str]) -> usize {
    if lines.first().map(|line| line.trim_end()) != Some("---") {
        return 0;
    }
    lines
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, line)| matches!(line.trim_end(), "---" | "..."))
        .map_or(0, |(index, _)| index + 1)
}
