//! Reading and writing CVs: Markdown, YAML, JSON, TOML and JSON Resume in,
//! the same formats out, and the field packs that validate open fields.

mod codec;
mod json_resume;
mod markdown;
pub mod packs;

pub use codec::{InputFormat, ParseError, parse, validate};
pub use json_resume::{export_json_resume, export_json_resume_checked, import_json_resume};

pub use markdown::{
    COMPACT_STARTER_MARKDOWN, MarkdownParseInfo, MarkdownStyle, STARTER_MARKDOWN,
    heading_section_id, heading_with_id, parse_date_point, parse_markdown,
    parse_markdown_with_info, replace_profile_field, section_heading_lines, slugify, to_markdown,
    to_markdown_checked, to_markdown_with_style,
};
