use cac_core::{
    Contact, CvDocument, EducationEntry, Entry, EntryKind, ExperienceEntry, FieldMap, Origin,
    Period, Profile, RichText, Section, SectionKind, SkillGroupEntry, TagSet,
};
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use crate::{ParseError, parse_date_point};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct JsonResume {
    #[serde(rename = "$schema")]
    _schema: Option<String>,
    #[serde(default)]
    basics: JsonBasics,
    #[serde(default)]
    work: Vec<JsonWork>,
    #[serde(default)]
    education: Vec<JsonEducation>,
    #[serde(default)]
    skills: Vec<JsonSkill>,
    #[serde(default)]
    languages: Vec<JsonLanguage>,
    #[serde(default)]
    references: Vec<JsonReference>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonBasics {
    #[serde(default)]
    name: String,
    email: Option<String>,
    phone: Option<String>,
    location: Option<JsonLocation>,
    url: Option<Url>,
    summary: Option<String>,
    #[serde(default)]
    image: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    profiles: Vec<JsonProfile>,
}

/// A `basics.profiles` item: a social or professional profile. It maps to a
/// profile contact, `Contact: [GitHub](https://github.com/ada)` in Markdown.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonProfile {
    #[serde(default)]
    network: Option<String>,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    url: Option<Url>,
}

impl JsonProfile {
    /// The contact a profile reads as: labeled by its network and linked to
    /// its URL. With no URL, the username joins the label so it isn't lost.
    fn into_contact(self) -> Option<Contact> {
        let network = self.network.filter(|value| !value.trim().is_empty());
        let username = self.username.filter(|value| !value.trim().is_empty());
        let label = match (&self.url, network, username) {
            (Some(_), Some(network), _) => network,
            (None, Some(network), Some(username)) => format!("{network}: {username}"),
            (_, Some(network), None) => network,
            (_, None, Some(username)) => username,
            (Some(url), None, None) => url.host_str().unwrap_or(url.as_str()).to_owned(),
            (None, None, None) => return None,
        };
        Some(Contact {
            label,
            href: self.url,
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct JsonLocation {
    city: Option<String>,
    region: Option<String>,
    country_code: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct JsonWork {
    name: String,
    position: String,
    start_date: Option<String>,
    end_date: Option<String>,
    #[serde(default)]
    highlights: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct JsonEducation {
    institution: String,
    #[serde(default)]
    study_type: String,
    #[serde(default)]
    area: String,
    start_date: Option<String>,
    end_date: Option<String>,
    #[serde(default)]
    score: Option<String>,
    #[serde(default)]
    courses: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonLanguage {
    #[serde(default)]
    language: String,
    #[serde(default)]
    fluency: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonReference {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    reference: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonSkill {
    name: String,
    #[serde(default)]
    keywords: Vec<String>,
}

/// Read a JSON Resume document into the CV model.
pub fn import_json_resume(source: &str) -> Result<CvDocument, ParseError> {
    let resume: JsonResume = serde_json::from_str(source).map_err(|error| ParseError::Json {
        path: "jsonresume".into(),
        message: error.to_string(),
    })?;
    let location = resume.basics.location.and_then(|value| {
        let parts: Vec<String> = [value.city, value.region, value.country_code]
            .into_iter()
            .flatten()
            .filter(|value| !value.is_empty())
            .collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    });
    let profile = Profile {
        name: resume.basics.name,
        email: resume.basics.email,
        phone: resume.basics.phone,
        location,
        website: resume.basics.url,
        summary: resume.basics.summary.as_deref().map(RichText::literal),
        contacts: resume
            .basics
            .profiles
            .into_iter()
            .filter_map(JsonProfile::into_contact)
            .collect(),
        // photo/headline/address mapping lands with the core-extension
        // behavior task; the model carries the fields already.
        photo: resume.basics.image.clone(),
        headline: resume.basics.label.clone(),
        address: None,
        fields: FieldMap::new(),
    };
    let mut sections = Vec::new();
    let language_entries: Vec<Entry> = resume
        .languages
        .iter()
        .filter(|language| !language.language.is_empty())
        .map(|language| -> Result<Entry, ParseError> {
            Ok(Entry {
                id: None,
                kind: EntryKind::Language(cac_core::LanguageEntry {
                    name: RichText::literal(&language.language),
                    proficiency: language.fluency.as_deref().map(|level| {
                        cac_core::SkillLevel::parse(level)
                            .unwrap_or(cac_core::SkillLevel::Named(level.to_string()))
                    }),
                }),
                tags: TagSet::new(),
                content: None,
                fields: FieldMap::new(),
                origin: Origin::default(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if !language_entries.is_empty() {
        sections.push(Section {
            fallback: Vec::new(),
            id: "languages".into(),
            title: "Languages".into(),
            kind: SectionKind::Custom,
            tags: TagSet::new(),
            entries: language_entries,
        });
    }
    let reference_entries: Vec<Entry> = resume
        .references
        .iter()
        .enumerate()
        .map(|(index, reference)| -> Result<Entry, ParseError> {
            let name = reference
                .name
                .clone()
                .unwrap_or_else(|| format!("Reference {}", index + 1));
            Ok(Entry {
                id: None,
                kind: EntryKind::Reference(cac_core::ReferenceEntry {
                    name: RichText::literal(&name),
                    organization: None,
                    role: None,
                    email: None,
                    phone: None,
                    note: reference.reference.clone(),
                }),
                tags: TagSet::new(),
                content: None,
                fields: FieldMap::new(),
                origin: Origin::default(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if !reference_entries.is_empty() {
        sections.push(Section {
            fallback: Vec::new(),
            id: "references".into(),
            title: "References".into(),
            kind: SectionKind::Custom,
            tags: TagSet::new(),
            entries: reference_entries,
        });
    }
    if !resume.work.is_empty() {
        sections.push(Section {
            fallback: Vec::new(),
            id: "experience".into(),
            title: "Experience".into(),
            kind: SectionKind::Experience,
            tags: TagSet::new(),
            entries: resume
                .work
                .into_iter()
                .map(|value| -> Result<Entry, ParseError> {
                    Ok(Entry {
                        id: None,
                        kind: EntryKind::Experience(ExperienceEntry {
                            role: RichText::literal(&value.position),
                            organization: RichText::literal(&value.name),
                            location: None,
                            period: json_period(value.start_date, value.end_date)?,
                            date: None,
                            highlights: value
                                .highlights
                                .iter()
                                .map(|value| RichText::literal(value))
                                .collect(),
                        }),
                        tags: TagSet::new(),
                        content: None,
                        fields: FieldMap::new(),
                        origin: Origin::default(),
                    })
                })
                .collect::<Result<Vec<_>, _>>()?,
        });
    }
    if !resume.education.is_empty() {
        sections.push(Section {
            fallback: Vec::new(),
            id: "education".into(),
            title: "Education".into(),
            kind: SectionKind::Education,
            tags: TagSet::new(),
            entries: resume
                .education
                .into_iter()
                .map(|value| -> Result<Entry, ParseError> {
                    let qualification = [value.study_type, value.area]
                        .into_iter()
                        .filter(|value| !value.is_empty())
                        .collect::<Vec<_>>()
                        .join(" in ");
                    Ok(Entry {
                        id: None,
                        kind: EntryKind::Education(EducationEntry {
                            qualification: RichText::literal(&qualification),
                            institution: RichText::literal(&value.institution),
                            period: json_period(value.start_date, value.end_date)?,
                            date: None,
                            score: value.score.clone(),
                            highlights: value
                                .courses
                                .iter()
                                .map(|value| RichText::literal(value))
                                .collect(),
                        }),
                        tags: TagSet::new(),
                        content: None,
                        fields: FieldMap::new(),
                        origin: Origin::default(),
                    })
                })
                .collect::<Result<Vec<_>, _>>()?,
        });
    }
    if !resume.skills.is_empty() {
        sections.push(Section {
            fallback: Vec::new(),
            id: "skills".into(),
            title: "Skills".into(),
            kind: SectionKind::Skills,
            tags: TagSet::new(),
            entries: resume
                .skills
                .into_iter()
                .map(|value| Entry {
                    id: None,
                    kind: EntryKind::SkillGroup(SkillGroupEntry {
                        name: RichText::literal(&value.name),
                        skills: value
                            .keywords
                            .iter()
                            .map(|value| RichText::literal(value))
                            .collect(),
                    }),
                    tags: TagSet::new(),
                    content: None,
                    fields: FieldMap::new(),
                    origin: Origin::default(),
                })
                .collect(),
        });
    }
    Ok(CvDocument { profile, sections })
}

fn json_period(start: Option<String>, end: Option<String>) -> Result<Option<Period>, ParseError> {
    let point = |value: Option<String>, field: &str| {
        value
            .filter(|value| !value.trim().is_empty())
            .map(|value| {
                parse_date_point(&value).ok_or_else(|| {
                    ParseError::Validation(format!("invalid JSON Resume {field} `{value}`"))
                })
            })
            .transpose()
    };
    let start = point(start, "startDate")?;
    let end = point(end, "endDate")?;
    if start.is_none() && end.is_none() {
        return Ok(None);
    }
    Period::partial(start, end)
        .map(Some)
        .map_err(|error| ParseError::Validation(error.to_string()))
}

/// Write a CV as a JSON Resume document. Parts JSON Resume has no place for
/// are dropped; use [`export_json_resume_checked`] to refuse instead.
pub fn export_json_resume(cv: &CvDocument) -> serde_json::Value {
    let work: Vec<_> = cv
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .filter_map(|entry| match &entry.kind {
            EntryKind::Experience(value) => Some(json!({
                "name": value.organization.plain(), "position": value.role.plain(),
                "startDate": value.period.as_ref().map(|period| period.start.as_ref().map(ToString::to_string)),
                "endDate": value.period.as_ref().map(|period| period.end.as_ref().map(ToString::to_string)),
                "highlights": value.highlights.iter().map(RichText::plain).collect::<Vec<_>>()
            })),
            _ => None,
        })
        .collect();
    let education: Vec<_> = cv
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .filter_map(|entry| match &entry.kind {
            EntryKind::Education(value) => Some(json!({
                "institution": value.institution.plain(), "studyType": value.qualification.plain(),
                "startDate": value.period.as_ref().map(|period| period.start.as_ref().map(ToString::to_string)),
                "endDate": value.period.as_ref().map(|period| period.end.as_ref().map(ToString::to_string)),
                "courses": value.highlights.iter().map(RichText::plain).collect::<Vec<_>>()
            })),
            _ => None,
        })
        .collect();
    let skills: Vec<_> = cv.sections.iter().flat_map(|section| &section.entries).filter_map(|entry| match &entry.kind {
        EntryKind::SkillGroup(value) => Some(json!({ "name": value.name.plain(), "keywords": value.skills.iter().map(RichText::plain).collect::<Vec<_>>() })),
        _ => None,
    }).collect();
    let languages: Vec<_> = cv
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .filter_map(|entry| match &entry.kind {
            EntryKind::Language(value) => Some(json!({
                "language": value.name.plain(),
                "fluency": value.proficiency.as_ref().map(ToString::to_string),
            })),
            _ => None,
        })
        .collect();
    let references: Vec<_> = cv
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .filter_map(|entry| match &entry.kind {
            EntryKind::Reference(value) => Some(json!({
                "name": value.name.plain(),
                "reference": value.note,
            })),
            _ => None,
        })
        .collect();
    let education: Vec<_> = education
        .into_iter()
        .enumerate()
        .map(|(index, mut value)| {
            // Education scores live in the model; walk the source entries in
            // order to find the matching score.
            let score = cv
                .sections
                .iter()
                .flat_map(|section| &section.entries)
                .filter_map(|entry| match &entry.kind {
                    EntryKind::Education(value) => value.score.clone(),
                    _ => None,
                })
                .nth(index);
            if let Some(score) = score {
                value["score"] = serde_json::Value::String(score);
            }
            value
        })
        .collect();
    let mut basics = json!({
        "name": cv.profile.name, "email": cv.profile.email, "phone": cv.profile.phone,
        "url": cv.profile.website, "summary": cv.profile.summary.as_ref().map(RichText::plain),
        "location": cv
            .profile
            .location
            .as_ref()
            .map(|city| json!({ "city": city }))
            .unwrap_or(Value::Null),
    });
    if let Some(photo) = &cv.profile.photo {
        basics["image"] = serde_json::Value::String(photo.clone());
    }
    if let Some(headline) = &cv.profile.headline {
        basics["label"] = serde_json::Value::String(headline.clone());
    }
    if !cv.profile.contacts.is_empty() {
        basics["profiles"] = cv
            .profile
            .contacts
            .iter()
            .map(|contact| match &contact.href {
                Some(url) => json!({ "network": contact.label, "url": url }),
                // The inverse of an imported profile with no URL, whose
                // username joined its label as `Network: username`.
                None => match contact.label.split_once(": ") {
                    Some((network, username)) => {
                        json!({ "network": network, "username": username })
                    }
                    None => json!({ "network": contact.label }),
                },
            })
            .collect();
    }
    json!({
        "$schema": "https://raw.githubusercontent.com/jsonresume/resume-schema/master/schema.json",
        "basics": basics,
        "work": work, "education": education, "skills": skills,
        "languages": languages, "references": references
    })
}

/// Write a CV as a JSON Resume document, failing with the first part that
/// would be lost instead of dropping it.
pub fn export_json_resume_checked(cv: &CvDocument) -> Result<serde_json::Value, ParseError> {
    crate::validate(cv)?;
    let output = export_json_resume(cv);
    let reparsed = crate::parse(&output.to_string(), crate::InputFormat::JsonResume)?;
    if &reparsed != cv {
        return Err(ParseError::Validation(format!(
            "JSON Resume conversion cannot preserve {}; use Markdown, JSON, YAML, or TOML instead",
            crate::markdown::difference(
                &crate::codec::to_json(cv),
                &crate::codec::to_json(&reparsed),
                "cv"
            )
        )));
    }
    Ok(output)
}
