//! The FieldMark Markdown parser: two phases on the CommonMark AST.
//!
//! Phase one (`ast.rs`) reduces the source to block structure — headings,
//! paragraphs, lists, comments, front matter. Phase two (`entries.rs`)
//! maps that structure onto the document model under the rules in
//! `docs/authoring/markdown.md`. Whitespace between blocks never carries
//! meaning, so a formatter that preserves the AST cannot change the CV.
//! The writer lives in `write.rs`.

pub mod ast;
mod entries;
mod fields;
mod front_matter;
mod write;

use cac_core::{CvDocument, SectionKind};

use crate::ParseError;
pub use fields::{parse_date_point, slugify};
pub(crate) use write::difference;

pub use write::{MarkdownStyle, to_markdown, to_markdown_checked, to_markdown_with_style};

/// The full starter CV: every section kind, used as the sample a theme
/// project renders.
pub const STARTER_MARKDOWN: &str = include_str!("../starter.md");
/// The short CV `cac new` writes: one example of each common section, so
/// a new user sees the shape at a glance. The full [`STARTER_MARKDOWN`]
/// shows every section kind and is what theme projects render.
pub const COMPACT_STARTER_MARKDOWN: &str = include_str!("../starter-compact.md");

fn markdown_error<T>(line: usize, message: &str) -> Result<T, ParseError> {
    Err(ParseError::Markdown {
        line,
        message: message.into(),
    })
}

fn rich(value: &str, line: usize) -> Result<cac_core::RichText, ParseError> {
    cac_core::RichText::try_parse(value).map_err(|error| {
        let prefix = &value[..error.offset.min(value.len())];
        let offset = prefix.bytes().filter(|byte| *byte == b'\n').count();
        let column = prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1;
        ParseError::Markdown {
            line: line + offset,
            message: format!("column {column}: {}", error.message),
        }
    })
}

fn inline(value: &str, line: usize) -> Result<cac_core::RichText, ParseError> {
    let value = rich(value.trim(), line)?;
    if !value.is_empty() && !value.is_inline() {
        return markdown_error(
            line,
            "this field accepts inline formatting, not paragraphs or lists",
        );
    }
    Ok(value)
}

fn heading(value: &str, line: usize) -> Result<String, ParseError> {
    let value = inline(value.trim(), line)?;
    if value.is_empty() {
        return markdown_error(line, "heading must contain visible text");
    }
    Ok(value.plain())
}

fn default_entry_kind(kind: &SectionKind) -> &'static str {
    match kind {
        SectionKind::Experience => "experience",
        SectionKind::Education => "education",
        SectionKind::Projects => "project",
        SectionKind::Publications => "publication",
        SectionKind::Skills => "skill-group",
        // A named kind whose spelling names an entry kind defaults that
        // section's entries to it (`## Languages` → language entries).
        SectionKind::Named(value) => {
            for known in [
                "experience",
                "education",
                "project",
                "publication",
                "skill-group",
                "custom",
                "language",
                "reference",
            ] {
                if value.eq_ignore_ascii_case(known) {
                    return known;
                }
            }
            "custom"
        }
        SectionKind::Custom => "custom",
    }
}

pub use cac_core::{component_kind, component_name};

/// The line (1-based) of each level-two section heading, in order: the
/// line where each of the parsed CV's sections starts, so a tool can point
/// at `sections[i]` in the source.
pub fn section_heading_lines(source: &str) -> Result<Vec<usize>, ParseError> {
    Ok(ast::blocks(source)?
        .into_iter()
        .filter(|block| matches!(block.kind, ast::BlockKind::Heading { level: 2, .. }))
        .map(|block| block.line)
        .collect())
}

/// The component a section uses when it names none: the native component
/// its id names, or `custom`. The title never decides, so a CV reads the
/// same in any language.
pub fn default_section_kind(id: &str) -> SectionKind {
    if cac_core::is_native_component(id) {
        component_kind(id)
    } else {
        SectionKind::Custom
    }
}

/// A component name or id written in heading attributes: lowercase
/// letters, digits, and inner hyphens.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Set a profile field the way a front matter key does, replacing the value
/// the CV gives it: how a CV variant changes the main CV's `Email:` or
/// `headline`. An empty value removes the field. Errors name `line`.
pub fn replace_profile_field(
    cv: &mut CvDocument,
    key: &str,
    value: &str,
    line: usize,
) -> Result<(), ParseError> {
    entries::replace_profile_field(&mut cv.profile, key, value, line)?;
    crate::codec::normalize(cv);
    crate::validate(cv)
}

/// The id a `## ` heading gives its section: its `#id`, or the slug of
/// its title.
pub fn heading_section_id(text: &str) -> Option<String> {
    let (title, attributes) = split_heading_attributes(text, 0).ok()?;
    attributes
        .and_then(|attributes| attributes.id)
        .or_else(|| heading(&title, 0).ok().map(|title| slugify(&title)))
}

/// A section heading's text with its id set to `id`, for a section file
/// whose file name is its id: `Work {.experience}` becomes
/// `Work {.experience #work}`. An `#id` already there must match.
pub fn heading_with_id(text: &str, id: &str) -> Result<String, String> {
    let (title, attributes) = split_heading_attributes(text, 0).map_err(|error| match error {
        ParseError::Markdown { message, .. } => message,
        other => other.to_string(),
    })?;
    let mut attributes = attributes.unwrap_or_default();
    match &attributes.id {
        Some(existing) if existing != id => {
            return Err(format!(
                "the heading names its section `#{existing}`, but the file name makes it `{id}`; drop the `#{existing}` or rename the file"
            ));
        }
        _ => attributes.id = Some(id.to_owned()),
    }
    let mut parts: Vec<String> = attributes
        .classes
        .iter()
        .map(|class| format!(".{class}"))
        .collect();
    parts.push(format!("#{id}"));
    Ok(format!("{} {{{}}}", title.trim_end(), parts.join(" ")))
}

/// Pandoc-style attributes at the end of a heading: `{.component #id}`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct HeadingAttributes {
    pub classes: Vec<String>,
    pub id: Option<String>,
}

/// Split `Title {.component #id}` into the title and its attributes. A
/// trailing brace group is attributes only when it opens with `.` or `#`,
/// so a title that ends in braces for another reason stays text.
pub(crate) fn split_heading_attributes(
    text: &str,
    line: usize,
) -> Result<(String, Option<HeadingAttributes>), ParseError> {
    let trimmed = text.trim_end();
    let Some(open) = trimmed.strip_suffix('}').and_then(|inner| inner.rfind('{')) else {
        return Ok((text.to_owned(), None));
    };
    let body = &trimmed[open + 1..trimmed.len() - 1];
    let before = &trimmed[..open];
    if !body.trim_start().starts_with(['.', '#'])
        || !(before.is_empty() || before.ends_with(char::is_whitespace))
    {
        return Ok((text.to_owned(), None));
    }
    let mut attributes = HeadingAttributes::default();
    for token in body.split_whitespace() {
        let (marker, name) = token.split_at(1);
        if !valid_name(name) {
            return markdown_error(
                line,
                &format!(
                    "invalid heading attribute `{token}`; use lowercase letters, digits and hyphens, like {{.experience #work}}"
                ),
            );
        }
        match marker {
            "." => attributes.classes.push(name.to_owned()),
            "#" if attributes.id.is_none() => attributes.id = Some(name.to_owned()),
            "#" => return markdown_error(line, "a heading takes one #id"),
            _ => {
                return markdown_error(
                    line,
                    &format!(
                        "invalid heading attribute `{token}`; write .component or #id, like {{.experience #work}}"
                    ),
                );
            }
        }
    }
    Ok((before.trim_end().to_owned(), Some(attributes)))
}

/// What a Markdown parse learned about the source beyond the model, for
/// tools that rewrite the file: the spelling the source used, the
/// declarations front matter carried, and how many plain comments the model
/// dropped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarkdownParseInfo {
    /// The spelling the source used: compact when sugar appeared (comma
    /// headings, bare date lines, `·` contacts), explicit otherwise.
    pub style: MarkdownStyle,
    /// The `locale:`/`packs:` declarations, ready to re-emit between `---`
    /// fences; `None` when the source declared none.
    pub declarations: Option<String>,
    /// Plain (non-directive) comments the model has no slot for. A
    /// formatter that would drop them must refuse instead.
    pub plain_comments: usize,
}

/// Parse and report what the source used, for `fmt` and checked writers.
pub fn parse_markdown_with_info(
    source: &str,
) -> Result<(CvDocument, MarkdownParseInfo), ParseError> {
    let blocks = ast::blocks(source)?;
    let mut blocks = blocks.into_iter().peekable();
    let mut profile_updates = Vec::new();
    let mut declarations = None;
    if matches!(
        blocks.peek().map(|block| &block.kind),
        Some(ast::BlockKind::FrontMatter(_))
    ) {
        let first = blocks.next().expect("peeked");
        let ast::BlockKind::FrontMatter(raw) = first.kind else {
            unreachable!("peeked front matter");
        };
        let (front, fields) = front_matter::parse(&raw, first.line)?;
        profile_updates = fields;
        let mut lines = Vec::new();
        if let Some(locale) = &front.locale {
            lines.push(format!("locale: {locale}"));
        }
        if !front.packs.is_empty() {
            lines.push("packs:".into());
            for pack in &front.packs {
                lines.push(format!("  - {pack}"));
            }
        }
        declarations = (!lines.is_empty()).then(|| lines.join("\n"));
    }
    let mut map_info = entries::MapInfo::default();
    let mapped = entries::map(blocks.collect(), &mut map_info)?;
    let mut cv = CvDocument {
        profile: mapped.profile,
        sections: mapped.sections,
    };
    for field in profile_updates {
        entries::apply_profile_field(&mut cv.profile, &field.key, &field.value, field.line)?;
    }
    crate::codec::normalize(&mut cv);
    crate::validate(&cv)?;
    let info = MarkdownParseInfo {
        style: if map_info.sugar {
            MarkdownStyle::Compact
        } else {
            MarkdownStyle::Explicit
        },
        declarations,
        plain_comments: map_info.plain_comments,
    };
    Ok((cv, info))
}

/// Read a CV written in Markdown.
pub fn parse_markdown(source: &str) -> Result<CvDocument, ParseError> {
    parse_markdown_with_info(source).map(|(cv, _)| cv)
}
