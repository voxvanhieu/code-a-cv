//! The CV model: the document every input format parses into and every
//! renderer reads. This crate does no file or network access.

mod components;
mod date;
mod document;
mod fields;
mod naming;
mod packs;
mod rich_text;

pub use components::{
    NATIVE_COMPONENTS, NativeComponent, component_for_field, component_kind, component_name,
    is_native_component, is_native_kind,
};
pub use date::{DatePoint, Period, PeriodError};
pub use document::{
    Address, Contact, CustomEntry, CvDocument, EducationEntry, Entry, EntryKind, ExperienceEntry,
    LanguageEntry, Origin, Profile, ProjectEntry, PublicationEntry, ReferenceEntry, Section,
    SectionKind, SkillGroupEntry, TagSet, TextEntry,
};
pub use fields::{
    CORE_FIELDS, EntryKindName, FieldDef, FieldMap, FieldParser, FieldScope, FieldValue, OpenField,
    Skill, SkillLevel, core_field, normalize_key,
};
pub use naming::{
    DEFAULT_DATE_FORMAT, MAX_NAME_BYTES, NAME_FILTERS, NAME_TOKENS, NameError, NamePattern,
    NamePatternError, NameValues,
};
pub use packs::{FieldPack, PackFieldDef, PackScope, PackType, validate_field_value};
pub use rich_text::{Inline, RichText, RichTextError, escape_markdown, supported_link};

/// A CV after variants and tags are applied. Same shape as [`CvDocument`];
/// the alias marks which stage a value comes from.
pub type ResolvedCv = CvDocument;
