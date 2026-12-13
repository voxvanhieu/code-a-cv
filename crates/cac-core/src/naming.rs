//! File name patterns for built CVs: the `naming` setting and the
//! `--naming` flag.
//!
//! A pattern is text with `{token}` placeholders, each optionally followed
//! by filters: `{name|slug}_{variant}_{date:%Y%m%d}`. Parsing checks the
//! whole pattern up front, so a mistake is reported when the settings are
//! read, before anything is built. Rendering takes the values for one CV
//! and returns a file name stem that is safe on Linux, macOS and Windows.
//! This module reads no clock and no environment: the caller passes the
//! build time in.

use std::fmt::{self, Write as _};

use chrono::NaiveDateTime;
use chrono::format::{Item, StrftimeItems};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The tokens a pattern may use, in the order the docs list them.
pub const NAME_TOKENS: &[&str] = &[
    "name",
    "first",
    "last",
    "initials",
    "file",
    "variant",
    "variant_leaf",
    "tags",
    "theme",
    "locale",
    "date",
];

/// The filters a token may take, in the order the docs list them.
pub const NAME_FILTERS: &[&str] = &[
    "lower", "upper", "title", "ascii", "kebab", "snake", "pascal", "slug",
];

/// The date format `{date}` uses when it names none.
pub const DEFAULT_DATE_FORMAT: &str = "%Y-%m-%d";

/// The longest file name stem a pattern may produce, in bytes. File
/// systems allow 255 bytes; this leaves room for the extension.
pub const MAX_NAME_BYTES: usize = 200;

/// Characters no file name may hold on Windows; `/` and `\` are folder
/// separators everywhere.
const FORBIDDEN: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Characters that separate words around a token, dropped beside a token
/// that renders empty so `{name}-{variant}` reads `Ada` for the main CV.
const SEPARATORS: &[char] = &['-', '_', '.', ' '];

/// Names Windows reserves for devices, whatever the extension.
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A parsed file name pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamePattern {
    parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    Token { token: Token, filters: Vec<Filter> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Name,
    First,
    Last,
    Initials,
    File,
    Variant,
    VariantLeaf,
    Tags,
    Theme,
    Locale,
    Date(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
    Lower,
    Upper,
    Title,
    Ascii,
    Kebab,
    Snake,
    Pascal,
    Slug,
}

/// What one CV's name is made from.
#[derive(Clone, Debug)]
pub struct NameValues<'a> {
    /// The CV's full name, as its header prints it.
    pub name: &'a str,
    /// The CV file's name without its extension (`cv`).
    pub file: &'a str,
    /// The variant path (`vi/backend`), or `None` for the main CV.
    pub variant: Option<&'a str>,
    /// The `--tags` the build keeps, sorted.
    pub tags: &'a [String],
    /// The theme the build uses.
    pub theme: &'a str,
    /// The locale the CV renders in.
    pub locale: &'a str,
    /// The build time `{date}` formats.
    pub time: NaiveDateTime,
}

/// Why a pattern could not be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NamePatternError {
    #[error("the pattern is empty")]
    Empty,
    #[error("`{0}` is not a file name; write a name or a token like {{file}}")]
    NoName(String),
    #[error(
        "`{{` at byte {0} is never closed; end the token with `}}` (in a shell, quote a pattern that has `|`: '{{name|slug}}')"
    )]
    Unclosed(usize),
    #[error("`}}` at byte {0} closes no token; tokens look like `{{name}}`")]
    StrayClose(usize),
    #[error("`{{{{{0}}}}}` uses double braces; file name tokens take single braces: `{{{0}}}`")]
    DoubleBrace(String),
    #[error("`{{}}` names no token; use one of: {tokens}", tokens = NAME_TOKENS.join(", "))]
    EmptyToken,
    #[error("unknown token `{{{0}}}`; use one of: {tokens}", tokens = NAME_TOKENS.join(", "))]
    UnknownToken(String),
    #[error("unknown filter `{0}`; use one of: {filters}", filters = NAME_FILTERS.join(", "))]
    UnknownFilter(String),
    #[error("`{{{0}:...}}` takes no format; only `{{date:FORMAT}}` does")]
    FormatOnNonDate(String),
    #[error(
        "invalid date format `{0}`; use strftime fields such as %Y, %m, %d, %H, %M (time zones are not available)"
    )]
    DateFormat(String),
    #[error(
        "`{0}` cannot appear in a file name; the pattern names a file, not a folder, and Windows forbids < > : \" / \\ | ? *"
    )]
    ForbiddenText(char),
}

/// Why a pattern could not name one CV.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    #[error(
        "the file name pattern gives an empty name for this CV; add text or a token that is never empty, like {{file}}"
    )]
    Empty,
    #[error(
        "the file name `{name}` is {bytes} bytes long; keep it under {MAX_NAME_BYTES} by shortening the pattern"
    )]
    TooLong { name: String, bytes: usize },
}

impl NamePattern {
    /// The pattern a project without `naming` uses: the CV's file name,
    /// which keeps the names cac has always written (`cv.pdf`).
    pub fn default_pattern() -> Self {
        Self {
            parts: vec![Part::Token {
                token: Token::File,
                filters: Vec::new(),
            }],
        }
    }

    /// Read a pattern, checking every token, filter and date format.
    pub fn parse(pattern: &str) -> Result<Self, NamePatternError> {
        if pattern.trim().is_empty() {
            return Err(NamePatternError::Empty);
        }
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut rest = pattern;
        let mut offset = 0;
        while let Some(index) = rest.find(['{', '}']) {
            text.push_str(&rest[..index]);
            let at = offset + index;
            if rest[index..].starts_with('}') {
                return Err(NamePatternError::StrayClose(at));
            }
            let after = &rest[index + 1..];
            let Some(close) = after.find('}') else {
                return Err(NamePatternError::Unclosed(at));
            };
            let inner = &after[..close];
            if let Some(nested) = inner.strip_prefix('{') {
                return Err(NamePatternError::DoubleBrace(nested.trim().to_owned()));
            }
            if inner.contains('{') {
                return Err(NamePatternError::Unclosed(at));
            }
            if !text.is_empty() {
                parts.push(Part::Text(check_text(std::mem::take(&mut text))?));
            }
            parts.push(parse_token(inner)?);
            let consumed = index + 1 + close + 1;
            rest = &rest[consumed..];
            offset += consumed;
        }
        text.push_str(rest);
        if !text.is_empty() {
            parts.push(Part::Text(check_text(text)?));
        }
        let fixed = parts.iter().all(|part| matches!(part, Part::Text(_)));
        if fixed
            && pattern
                .trim_matches(|c: char| c == '.' || c.is_whitespace())
                .is_empty()
        {
            return Err(NamePatternError::NoName(pattern.to_owned()));
        }
        Ok(Self { parts })
    }

    /// Whether the pattern places the variant itself; when it does not,
    /// the variant is appended (`cv-backend`) so variants never collide.
    pub fn uses_variant(&self) -> bool {
        self.tokens()
            .any(|token| matches!(token, Token::Variant | Token::VariantLeaf))
    }

    /// Whether the pattern places the `--tags` itself; when it does not,
    /// they are appended (`cv-backend_go`).
    pub fn uses_tags(&self) -> bool {
        self.tokens().any(|token| matches!(token, Token::Tags))
    }

    /// Whether the pattern reads the build time.
    pub fn uses_date(&self) -> bool {
        self.tokens().any(|token| matches!(token, Token::Date(_)))
    }

    fn tokens(&self) -> impl Iterator<Item = &Token> {
        self.parts.iter().filter_map(|part| match part {
            Part::Token { token, .. } => Some(token),
            Part::Text(_) => None,
        })
    }

    /// The file name stem for one CV, without an extension. The variant
    /// and tags are appended when the pattern does not place them.
    pub fn render(&self, values: &NameValues<'_>) -> Result<String, NameError> {
        let mut segments: Vec<(String, bool)> = Vec::new();
        for part in &self.parts {
            match part {
                Part::Text(text) => segments.push((text.clone(), false)),
                Part::Token { token, filters } => {
                    let raw = token_value(token, values);
                    let value = filters
                        .iter()
                        .fold(raw, |value, filter| filter.apply(&value));
                    let value = value.replace(FORBIDDEN, "-").replace(char::is_control, "");
                    segments.push((value.trim().to_owned(), true));
                }
            }
        }
        drop_separators_beside_empty_tokens(&mut segments);
        let mut name: String = segments.into_iter().map(|(text, _)| text).collect();
        if let Some(variant) = values.variant.filter(|_| !self.uses_variant()) {
            name = format!("{name}-{}", variant.replace(FORBIDDEN, "-"));
        }
        if !values.tags.is_empty() && !self.uses_tags() {
            name = format!("{name}-{}", values.tags.join("_"));
        }
        finish(name)
    }
}

/// Literal text is the user's own typing: a character no file name may
/// hold is a mistake to report, not to rewrite.
fn check_text(text: String) -> Result<String, NamePatternError> {
    match text
        .chars()
        .find(|c| FORBIDDEN.contains(c) || c.is_control())
    {
        Some(c) => Err(NamePatternError::ForbiddenText(c)),
        None => Ok(text),
    }
}

fn parse_token(inner: &str) -> Result<Part, NamePatternError> {
    let mut pieces = inner.split('|');
    let head = pieces.next().unwrap_or_default().trim();
    if head.is_empty() {
        return Err(NamePatternError::EmptyToken);
    }
    let (word, format) = match head.split_once(':') {
        Some((word, format)) => (word.trim(), Some(format)),
        None => (head, None),
    };
    let token = match (word, format) {
        ("date", format) => {
            let format = format.unwrap_or(DEFAULT_DATE_FORMAT);
            check_date_format(format)?;
            Token::Date(format.to_owned())
        }
        (word, Some(_)) if NAME_TOKENS.contains(&word) => {
            return Err(NamePatternError::FormatOnNonDate(word.to_owned()));
        }
        ("name", None) => Token::Name,
        ("first", None) => Token::First,
        ("last", None) => Token::Last,
        ("initials", None) => Token::Initials,
        ("file", None) => Token::File,
        ("variant", None) => Token::Variant,
        ("variant_leaf", None) => Token::VariantLeaf,
        ("tags", None) => Token::Tags,
        ("theme", None) => Token::Theme,
        ("locale", None) => Token::Locale,
        (word, _) => return Err(NamePatternError::UnknownToken(word.to_owned())),
    };
    let filters = pieces
        .map(|filter| Filter::parse(filter.trim()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Part::Token { token, filters })
}

/// A format is good when every field is one chrono knows and formatting a
/// sample time succeeds; time zone fields fail, since build times carry
/// none.
fn check_date_format(format: &str) -> Result<(), NamePatternError> {
    let invalid = || NamePatternError::DateFormat(format.to_owned());
    if StrftimeItems::new(format).any(|item| matches!(item, Item::Error)) {
        return Err(invalid());
    }
    let sample = NaiveDateTime::default();
    format_date(sample, format).map(drop).map_err(|_| invalid())
}

fn format_date(time: NaiveDateTime, format: &str) -> Result<String, fmt::Error> {
    let mut out = String::new();
    write!(out, "{}", time.format(format))?;
    Ok(out)
}

fn token_value(token: &Token, values: &NameValues<'_>) -> String {
    let words = || values.name.split_whitespace();
    match token {
        Token::Name => words().collect::<Vec<_>>().join(" "),
        Token::First => words().next().unwrap_or_default().to_owned(),
        Token::Last => words().last().unwrap_or_default().to_owned(),
        Token::Initials => words()
            .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()))
            .flat_map(char::to_uppercase)
            .collect(),
        Token::File => values.file.to_owned(),
        Token::Variant => values.variant.unwrap_or_default().replace('/', "-"),
        Token::VariantLeaf => values
            .variant
            .and_then(|variant| variant.rsplit('/').next())
            .unwrap_or_default()
            .to_owned(),
        Token::Tags => values.tags.join("_"),
        Token::Theme => values.theme.to_owned(),
        Token::Locale => values.locale.to_owned(),
        // The format was checked when the pattern was parsed; a sample
        // time formatted, so every time does.
        Token::Date(format) => format_date(values.time, format).unwrap_or_default(),
    }
}

/// `{name}-{variant}` for the main CV reads `Ada`, not `Ada-`: an empty
/// token takes the separators before it with it, or, at the start of the
/// name, the ones after it.
fn drop_separators_beside_empty_tokens(segments: &mut [(String, bool)]) {
    for index in 0..segments.len() {
        let (value, is_token) = &segments[index];
        if !*is_token || !value.is_empty() {
            continue;
        }
        let before = segments[..index]
            .iter()
            .rposition(|(text, _)| !text.is_empty());
        match before {
            Some(at) if !segments[at].1 => {
                let trimmed = segments[at].0.trim_end_matches(SEPARATORS).len();
                segments[at].0.truncate(trimmed);
            }
            Some(_) => {}
            None => {
                if let Some(at) = segments[index + 1..]
                    .iter()
                    .position(|(text, _)| !text.is_empty())
                    .map(|offset| index + 1 + offset)
                    .filter(|at| !segments[*at].1)
                {
                    segments[at].0 = segments[at].0.trim_start_matches(SEPARATORS).to_owned();
                }
            }
        }
    }
}

/// Trim what Windows and shells handle badly at the ends, keep device
/// names usable, and enforce the length limit.
fn finish(name: String) -> Result<String, NameError> {
    let name = name
        .trim_start_matches(|c: char| c.is_whitespace() || c == '.' || c == '-')
        .trim_end_matches(|c: char| c.is_whitespace() || c == '.')
        .to_owned();
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    let device = name.split('.').next().unwrap_or_default();
    let name = if RESERVED
        .iter()
        .any(|reserved| reserved.eq_ignore_ascii_case(device))
    {
        format!("{device}_{}", &name[device.len()..])
    } else {
        name
    };
    if name.len() > MAX_NAME_BYTES {
        let bytes = name.len();
        return Err(NameError::TooLong { name, bytes });
    }
    Ok(name)
}

impl Filter {
    fn parse(name: &str) -> Result<Self, NamePatternError> {
        Ok(match name {
            "lower" => Self::Lower,
            "upper" => Self::Upper,
            "title" => Self::Title,
            "ascii" => Self::Ascii,
            "kebab" => Self::Kebab,
            "snake" => Self::Snake,
            "pascal" => Self::Pascal,
            "slug" => Self::Slug,
            other => return Err(NamePatternError::UnknownFilter(other.to_owned())),
        })
    }

    fn apply(self, value: &str) -> String {
        match self {
            Self::Lower => value.to_lowercase(),
            Self::Upper => value.to_uppercase(),
            Self::Title => title_case(value),
            Self::Ascii => to_ascii(value),
            Self::Kebab => words(value).join("-").to_lowercase(),
            Self::Snake => words(value).join("_").to_lowercase(),
            Self::Pascal => words(value).iter().map(|word| title_case(word)).collect(),
            Self::Slug => words(&to_ascii(value)).join("-").to_lowercase(),
        }
    }
}

/// Words are runs of letters and digits; everything else separates them.
fn words(value: &str) -> Vec<&str> {
    value
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect()
}

/// Upper-case the first letter of each word and lower-case the rest,
/// keeping the characters between words.
fn title_case(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut start = true;
    for c in value.chars() {
        if c.is_alphanumeric() {
            if start {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            start = false;
        } else {
            out.push(c);
            start = true;
        }
    }
    out
}

/// Latin letters lose their accents (`Nguyễn` → `Nguyen`, `đ` → `d`,
/// `ß` → `ss`); characters with no ASCII spelling, such as CJK, are
/// dropped.
fn to_ascii(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.nfd() {
        if c.is_ascii() {
            out.push(c);
            continue;
        }
        if is_combining_mark(c) {
            continue;
        }
        let spelled = match c {
            'đ' | 'ð' => "d",
            'Đ' | 'Ð' => "D",
            'ß' => "ss",
            'æ' => "ae",
            'Æ' => "AE",
            'œ' => "oe",
            'Œ' => "OE",
            'ø' => "o",
            'Ø' => "O",
            'ł' => "l",
            'Ł' => "L",
            'þ' => "th",
            'Þ' => "Th",
            'ı' => "i",
            _ if c.is_whitespace() => " ",
            _ => "",
        };
        out.push_str(spelled);
    }
    out
}

#[cfg(test)]
#[path = "../tests/unit/naming.rs"]
mod tests;
