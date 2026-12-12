use std::collections::{BTreeMap, BTreeSet};

use cac_core::CvDocument;
use serde_json::Value;
use thiserror::Error;
use typst::layout::{Frame, FrameItem};
use typst::model::Destination;

use crate::{RenderOptions, RenderedPdf, pdf::render_pdf_document, view::render_view};

const FIXTURES: &[(&str, &str)] = &[
    ("minimal", include_str!("../fixtures/shared/minimal.json")),
    ("complete", include_str!("../fixtures/shared/complete.json")),
    (
        "translated",
        include_str!("../fixtures/shared/translated.json"),
    ),
    (
        "reordered-empty",
        include_str!("../fixtures/shared/reordered-empty.json"),
    ),
    ("mixed", include_str!("../fixtures/shared/mixed.json")),
    (
        "mixed-reversed",
        include_str!("../fixtures/shared/mixed-reversed.json"),
    ),
    ("missing", include_str!("../fixtures/shared/missing.json")),
    (
        "partial-dates",
        include_str!("../fixtures/shared/partial-dates.json"),
    ),
    (
        "long-labels",
        include_str!("../fixtures/shared/long-labels.json"),
    ),
    ("flexible", include_str!("../fixtures/shared/flexible.json")),
    ("long", include_str!("../fixtures/shared/long.json")),
];

/// A shared-corpus fixture that a theme rendered wrongly, and why.
#[derive(Debug, Error)]
#[error("shared theme fixture `{fixture}` failed: {message}")]
pub struct SharedThemeError {
    pub fixture: String,
    pub message: String,
}

/// One rendered fixture from the shared corpus.
pub struct SharedThemeArtifact {
    pub name: String,
    pub pdf: RenderedPdf,
}

/// Render the bundled shared-theme corpus and check content, order, and links.
/// A passing corpus supplements, rather than replaces, visual and source review.
pub fn test_shared_theme(
    options: &RenderOptions,
) -> Result<Vec<SharedThemeArtifact>, SharedThemeError> {
    // A theme that places sections in regions (a sidebar, say) is held to
    // source order within each region, not across the page.
    // A theme that cannot be found or whose theme.toml is wrong fails here,
    // as rendering the first fixture would.
    let regions = crate::theme::find_theme(options)
        .map_err(|error| SharedThemeError {
            fixture: FIXTURES[0].0.into(),
            message: error.to_string(),
        })?
        .manifest
        .map(|manifest| manifest.layout.regions)
        .unwrap_or_default();
    let mut artifacts = Vec::new();
    for &(name, source) in FIXTURES {
        let cv: CvDocument = serde_json::from_str(source).expect("valid bundled shared fixture");
        check_fixture(name, &cv, options, &regions, &mut artifacts)?;
    }
    let cv = serde_json::from_str(FIXTURES.last().expect("long fixture").1).expect("valid fixture");
    let mut continuation = options.clone();
    continuation.settings.style = Some(
        serde_json::from_value(serde_json::json!({"entry": {"keep_together": false}}))
            .expect("valid continuation sheet"),
    );
    check_fixture(
        "long-breakable",
        &cv,
        &continuation,
        &regions,
        &mut artifacts,
    )?;
    let cv = serde_json::from_str(FIXTURES[1].1).expect("valid complete fixture");
    let mut overrides = options.clone();
    let settings: crate::Settings = serde_json::from_value(serde_json::json!({
        "style": {
            "page": {"paper": "a4", "margin": {"top": "20mm", "bottom": "20mm", "left": "22mm", "right": "22mm"}},
            "fonts": {"body": "Libertinus Serif", "heading": "DejaVu Sans"},
            "text": {"size": "11pt", "leading": "0.8em", "align": "left"},
            "colors": {"accent": "#385070"},
            "links": {"underline": false},
            "header": {"align": "right"},
            "lists": {"bullet": "–"},
            "spacing": {"item": "0.4em", "section": "1.4em", "heading_gap": "0.8em", "entry": "1.1em"},
            "entry": {"keep_together": false}
        }
    })).expect("valid override fixture");
    overrides.settings = crate::Settings {
        theme: options.settings.theme.clone(),
        ..settings
    };
    check_fixture("settings", &cv, &overrides, &regions, &mut artifacts)?;
    Ok(artifacts)
}

fn check_fixture(
    name: &str,
    cv: &CvDocument,
    options: &RenderOptions,
    regions: &BTreeMap<String, Vec<String>>,
    artifacts: &mut Vec<SharedThemeArtifact>,
) -> Result<(), SharedThemeError> {
    let result = (|| -> Result<RenderedPdf, String> {
        let (pdf, document) =
            render_pdf_document(cv, options).map_err(|error| error.to_string())?;
        let mut text = String::new();
        let mut links = BTreeSet::new();
        for page in document.pages() {
            frame_content(&page.frame, &mut text, &mut links);
        }
        let view: Value = serde_json::from_slice(&render_view(cv).map_err(|e| e.to_string())?)
            .expect("serialized view");
        check_content(&view, &text, &links, regions)?;
        Ok(pdf)
    })();
    let pdf = result.map_err(|message| SharedThemeError {
        fixture: name.into(),
        message,
    })?;
    artifacts.push(SharedThemeArtifact {
        name: name.into(),
        pdf,
    });
    Ok(())
}

fn frame_content(frame: &Frame, text: &mut String, links: &mut BTreeSet<String>) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => frame_content(&group.frame, text, links),
            FrameItem::Text(run) => text.push_str(&run.text),
            FrameItem::Link(Destination::Url(url), _) => {
                links.insert(url.to_string());
            }
            _ => {}
        }
    }
}

fn normalize(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{ad}')
        .collect()
}

fn visible_strings(
    value: &Value,
    markers: &mut BTreeMap<String, usize>,
    links: &mut BTreeSet<String>,
) {
    visible_strings_at(value, "", markers, links)
}

/// Walk with the path so the named-slot keys are skipped only where the
/// slots live — a `date` inside an open field dictionary still counts,
/// and a theme dropping a real slot cannot hide behind a namesake
/// elsewhere in the document.
fn visible_strings_at(
    value: &Value,
    path: &str,
    markers: &mut BTreeMap<String, usize>,
    links: &mut BTreeSet<String>,
) {
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                if key == "href" {
                    if let Some(url) = value.as_str() {
                        links.insert(url.into());
                    }
                } else if !matches!(key.as_str(), "id" | "kind" | "role") {
                    // The named slots (V1) carry the same content as the
                    // legacy keys themes render today; count the legacy
                    // keys so the expected counts match what the default
                    // families put on the page. A theme that renders a
                    // slot updates its own expectations.
                    // The named slots (V1) carry the same content as the
                    // legacy keys themes render today; skip them only on
                    // the objects that own them — profile children and
                    // entry children.
                    let owns_slots = path == "profile" || path.ends_with("entries");
                    if owns_slots
                        && matches!(
                            key.as_str(),
                            "structured_period"
                                | "date"
                                | "location"
                                | "url"
                                | "fields"
                                | "tags"
                                | "photo"
                                | "headline"
                                | "address"
                        )
                    {
                        continue;
                    }
                    let child_path = if path.is_empty() {
                        key.clone()
                    } else {
                        format!("{path}.{key}")
                    };
                    visible_strings_at(value, &child_path, markers, links);
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                visible_strings_at(value, path, markers, links);
            }
        }
        Value::String(text) => {
            for marker in text
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|s| s.starts_with("CAC"))
            {
                *markers.entry(marker.into()).or_default() += 1;
            }
        }
        _ => {}
    }
}

fn check_content(
    view: &Value,
    text: &str,
    actual_links: &BTreeSet<String>,
    regions: &BTreeMap<String, Vec<String>>,
) -> Result<(), String> {
    let text = normalize(text);
    let mut markers = BTreeMap::new();
    let mut links = BTreeSet::new();
    visible_strings(view, &mut markers, &mut links);
    let mut repeatable = BTreeMap::new();
    visible_strings(
        &view["profile"]["name"],
        &mut repeatable,
        &mut BTreeSet::new(),
    );
    visible_strings(
        &view["profile"]["contacts"],
        &mut repeatable,
        &mut BTreeSet::new(),
    );
    for section in view["sections"].as_array().expect("sections") {
        visible_strings(&section["title"], &mut repeatable, &mut BTreeSet::new());
    }
    for (marker, expected) in markers {
        let actual = text.matches(&marker).count();
        if actual < expected || (actual != expected && !repeatable.contains_key(&marker)) {
            return Err(format!(
                "content marker `{marker}` appeared {actual} times; expected {expected}"
            ));
        }
    }
    for link in links {
        if !actual_links.contains(&link) {
            return Err(format!("missing link target `{link}`"));
        }
    }
    // Periods and phone numbers have no marker, but are visible contract fields.
    let mut values = BTreeMap::<String, usize>::new();
    let mut repeatable_values = BTreeSet::new();
    for section in view["sections"].as_array().expect("sections") {
        for entry in section["entries"].as_array().expect("entries") {
            if let Some(period) = entry["period"].as_str() {
                *values.entry(normalize(period)).or_default() += 1;
            }
        }
    }
    for contact in view["profile"]["contacts"].as_array().expect("contacts") {
        if contact["kind"] == "phone" {
            repeatable_values.insert(normalize(contact["label"].as_str().expect("label")));
            *values
                .entry(normalize(contact["label"].as_str().expect("label")))
                .or_default() += 1;
        }
    }
    for (value, expected) in values {
        let actual = text.matches(&value).count();
        if actual < expected || (actual != expected && !repeatable_values.contains(&value)) {
            return Err(format!("missing or duplicated visible value `{value}`"));
        }
    }
    check_regions(
        view["sections"].as_array().expect("sections"),
        regions,
        &text,
    )
}

/// Each region's sections, and their entries, appear in source order; the
/// error names the region when the theme declares regions.
fn check_regions(
    sections: &[Value],
    regions: &BTreeMap<String, Vec<String>>,
    text: &str,
) -> Result<(), String> {
    let mut placed = BTreeMap::<&str, Vec<&Value>>::new();
    for section in sections {
        placed
            .entry(region_of(section, regions))
            .or_default()
            .push(section);
    }
    for (region, sections) in &placed {
        check_order(sections, text).map_err(|message| {
            if region.is_empty() {
                message
            } else {
                format!("{message} in region `{region}`")
            }
        })?;
    }
    Ok(())
}

/// The region a section lands in: the region naming its id, else the one
/// naming its kind, else the one holding `*`, else the rest of the page.
/// An id is the more specific name, so it wins over the kind.
fn region_of<'a>(section: &Value, regions: &'a BTreeMap<String, Vec<String>>) -> &'a str {
    let holding = |name: &str| {
        regions
            .iter()
            .find(|(_, placed)| placed.iter().any(|item| item == name))
            .map(|(region, _)| region.as_str())
    };
    [&section["id"], &section["kind"]]
        .into_iter()
        .filter_map(Value::as_str)
        .filter(|name| !name.is_empty())
        .find_map(holding)
        .or_else(|| holding("*"))
        .unwrap_or("")
}

/// Sections, and the entries in each, appear in source order.
fn check_order(sections: &[&Value], text: &str) -> Result<(), String> {
    let mut offset = 0;
    for section in sections {
        let title = normalize(section["title"].as_str().expect("title"));
        let marker = title
            .split_once(|c: char| !c.is_ascii_alphanumeric())
            .map_or(title.as_str(), |(first, _)| first);
        let position = text[offset..]
            .find(marker)
            .ok_or_else(|| format!("section order changed at `{title}`"))?;
        offset += position + marker.len();
        for entry in section["entries"].as_array().expect("entries") {
            let mut bodies = vec![&entry["primary"]];
            if entry["kind"] == "text" {
                bodies.extend(entry["highlights"].as_array().expect("highlights"));
            }
            for body in bodies {
                let mut entry_markers = BTreeMap::new();
                visible_strings(body, &mut entry_markers, &mut BTreeSet::new());
                if let Some(marker) = entry_markers.keys().next() {
                    let position = text[offset..]
                        .find(marker)
                        .ok_or_else(|| format!("entry order changed at `{marker}`"))?;
                    offset += position + marker.len();
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/shared.rs"]
mod tests;
