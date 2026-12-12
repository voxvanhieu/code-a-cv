//! `cac get` and `cac set`: read and change `.cac/settings.json` by key.

use std::fs;
use std::path::Path;

use clap::Args as ClapArgs;
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::project::Project;
use crate::source::{display, print_result};

pub const GET_ABOUT: &str = "Print a project setting";
pub const GET_AFTER_HELP: &str = "Keys use dots for nested settings. Without a key, prints every setting.\n\nExamples:\n  cac get theme\n  cac get style.page.paper\n  cac get";
pub const SET_ABOUT: &str = "Change a project setting";
pub const SET_AFTER_HELP: &str = "Keys use dots for nested settings. VALUE is read as JSON when it is a number, true, false, a quoted string, a list or an object, and as text otherwise. The settings are checked before they are written.\n\nExamples:\n  cac set style.page.paper us-letter\n  cac set style.text.size 10pt\n  cac set naming Ada_Lovelace\n  cac set naming --unset";

#[derive(ClapArgs)]
pub struct GetArgs {
    #[arg(
        value_name = "KEY",
        help = "The setting, like theme or style.page.paper"
    )]
    key: Option<String>,
}

#[derive(ClapArgs)]
pub struct SetArgs {
    #[arg(
        value_name = "KEY",
        help = "The setting, like theme or style.page.paper"
    )]
    key: String,
    #[arg(
        value_name = "VALUE",
        required_unless_present = "unset",
        conflicts_with = "unset",
        help = "The new value"
    )]
    value: Option<String>,
    #[arg(long, help = "Remove the setting so its default applies")]
    unset: bool,
}

pub fn get(args: GetArgs) -> Result<()> {
    let project = Project::discover(Path::new("."))?;
    let path = project.settings_file()?;
    let Some(key) = args.key else {
        print!("{}", fs::read_to_string(path)?);
        return Ok(());
    };
    let settings = read(path)?;
    let parts = parts(&key)?;
    if !is_setting(&parts) {
        return Err(unknown_setting(&key));
    }
    let mut value = &settings;
    for part in &parts {
        value = value.get(part.as_str()).ok_or_else(|| {
            Error::Message(format!(
                "`{key}` is not set in {}; its default applies",
                display(path).display()
            ))
        })?;
    }
    match value {
        Value::String(text) => println!("{text}"),
        other => println!("{}", serde_json::to_string_pretty(other)?),
    }
    Ok(())
}

pub fn set(args: SetArgs) -> Result<()> {
    let project = Project::discover(Path::new("."))?;
    let path = project.settings_file()?.to_path_buf();
    let mut settings = read(&path)?;
    let parts = parts(&args.key)?;
    if !is_setting(&parts) {
        return Err(unknown_setting(&args.key));
    }
    let checked = match &args.value {
        None => {
            unset(&mut settings, &parts);
            check(&args.key, settings)?
        }
        Some(raw) => {
            let typed = typed_value(raw);
            let text = Value::String(raw.clone());
            let mut attempt = settings.clone();
            insert(&mut attempt, &parts, typed.clone());
            match check(&args.key, attempt) {
                Ok(checked) => checked,
                // `cac set naming 2024` means the text 2024.
                Err(error) if typed != text && !raw.trim_start().starts_with(['"', '[', '{']) => {
                    insert(&mut settings, &parts, text);
                    check(&args.key, settings).map_err(|_| error)?
                }
                Err(error) => return Err(error),
            }
        }
    };
    let mut bytes = serde_json::to_vec_pretty(&checked)?;
    bytes.push(b'\n');
    fs::write(&path, bytes)?;
    print_result("updated", &path);
    Ok(())
}

fn read(path: &Path) -> Result<Value> {
    let text = fs::read_to_string(path)?;
    serde_json::from_str(&text)
        .map_err(|error| Error::Message(format!("{}: {error}", display(path).display())))
}

fn parts(key: &str) -> Result<Vec<String>> {
    let parts: Vec<String> = key.split('.').map(str::to_owned).collect();
    if parts.iter().any(|part| part.trim().is_empty()) {
        return Err(Error::Message(format!(
            "`{key}` is not a setting key; write keys like theme or page.margin"
        )));
    }
    Ok(parts)
}

fn typed_value(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.to_owned()))
}

fn insert(settings: &mut Value, parts: &[String], value: Value) {
    let mut node = settings;
    for part in &parts[..parts.len() - 1] {
        if !node.is_object() {
            *node = Value::Object(Map::new());
        }
        node = node
            .as_object_mut()
            .expect("an object")
            .entry(part.clone())
            .or_insert_with(|| Value::Object(Map::new()));
    }
    if !node.is_object() {
        *node = Value::Object(Map::new());
    }
    node.as_object_mut()
        .expect("an object")
        .insert(parts[parts.len() - 1].clone(), value);
}

/// Remove a key, and any object it leaves empty.
fn unset(settings: &mut Value, parts: &[String]) {
    let Some(object) = settings.as_object_mut() else {
        return;
    };
    if let [last] = parts {
        object.remove(last);
        return;
    }
    if let Some(child) = object.get_mut(&parts[0]) {
        unset(child, &parts[1..]);
        if child.as_object().is_some_and(Map::is_empty) {
            object.remove(&parts[0]);
        }
    }
}

/// The settings as cac reads them, or why they would not be valid.
fn check(key: &str, settings: Value) -> Result<cac_render::Settings> {
    let parsed: cac_render::Settings = serde_json::from_value(settings)
        .map_err(|error| Error::Message(format!("cannot set `{key}`: {error}")))?;
    cac_render::Settings::validate(parsed.clone())
        .map_err(|error| Error::Message(format!("cannot set `{key}`: {error}")))?;
    Ok(parsed)
}

fn unknown_setting(key: &str) -> Error {
    Error::Message(format!(
        "`{key}` is not a setting; the settings are listed in .cac/settings.schema.json, which `cac schema` writes"
    ))
}

/// Whether the settings schema has a place for `parts`, so a mistyped key
/// is an error rather than a setting that is "not set".
fn is_setting(parts: &[String]) -> bool {
    let settings = cac_render::settings_schema();
    let style = cac_render::style_schema_document();
    let mut root = &settings;
    let mut node = &settings;
    for part in parts {
        let Some(object) = resolve(&mut root, node, &style) else {
            return false;
        };
        match object
            .get("properties")
            .and_then(|properties| properties.get(part.as_str()))
        {
            Some(child) => node = child,
            // An open map, like a component's fields, takes any key.
            None => {
                return object
                    .get("additionalProperties")
                    .is_some_and(Value::is_object);
            }
        }
    }
    true
}

/// The object schema `node` stands for, following `$ref`, `allOf` and
/// `anyOf`; `root` becomes the document the reference was found in.
fn resolve<'a>(
    root: &mut &'a Value,
    node: &'a Value,
    style: &'a Value,
) -> Option<&'a Map<String, Value>> {
    let mut node = node;
    for _ in 0..16 {
        if let Some(reference) = node.get("$ref").and_then(Value::as_str) {
            if let Some(name) = reference.strip_prefix("#/$defs/") {
                node = root.get("$defs")?.get(name)?;
            } else if Some(reference) == style.get("$id").and_then(Value::as_str) {
                *root = style;
                node = style;
            } else {
                return None;
            }
            continue;
        }
        if let Some(branch) = ["allOf", "anyOf", "oneOf"].iter().find_map(|key| {
            node.get(*key)?
                .as_array()?
                .iter()
                .find(|branch| branch.get("$ref").is_some() || branch.get("properties").is_some())
        }) {
            node = branch;
            continue;
        }
        return node.as_object().filter(|object| {
            object.contains_key("properties")
                || object
                    .get("additionalProperties")
                    .is_some_and(Value::is_object)
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn keys(key: &str) -> Vec<String> {
        parts(key).unwrap()
    }

    #[test]
    fn keys_are_dotted_and_have_no_empty_parts() {
        assert_eq!(keys("page.margins.top"), ["page", "margins", "top"]);
        for bad in ["", ".", "page.", ".page", "page..paper", "page. .paper"] {
            assert!(parts(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn values_are_json_when_they_read_as_json() {
        assert_eq!(typed_value("true"), json!(true));
        assert_eq!(typed_value("10"), json!(10));
        assert_eq!(typed_value("\"10\""), json!("10"));
        assert_eq!(typed_value("[\"a\"]"), json!(["a"]));
        assert_eq!(typed_value("us-letter"), json!("us-letter"));
        assert_eq!(typed_value("10pt"), json!("10pt"));
    }

    #[test]
    fn insert_makes_the_objects_on_its_way() {
        let mut settings = json!({"theme": "classic", "page": "not an object"});
        insert(&mut settings, &keys("page.margins.top"), json!("1cm"));
        insert(&mut settings, &keys("naming"), json!("cv"));
        assert_eq!(
            settings,
            json!({"theme": "classic", "page": {"margins": {"top": "1cm"}}, "naming": "cv"})
        );
    }

    #[test]
    fn unset_removes_the_key_and_the_objects_it_empties() {
        let mut settings =
            json!({"theme": "classic", "page": {"margins": {"top": "1cm"}, "paper": "a4"}});
        unset(&mut settings, &keys("page.margins.top"));
        assert_eq!(
            settings,
            json!({"theme": "classic", "page": {"paper": "a4"}})
        );
        unset(&mut settings, &keys("page.paper"));
        assert_eq!(settings, json!({"theme": "classic"}));
        unset(&mut settings, &keys("not.there"));
        assert_eq!(settings, json!({"theme": "classic"}));
    }

    #[test]
    fn settings_keys_follow_the_schema() {
        for known in [
            "theme",
            "root",
            "naming",
            "document_date",
            "style",
            "style.page",
            "style.page.paper",
            "style.page.margin.top",
            "style.text.size",
            "style.colors.accent",
        ] {
            assert!(is_setting(&keys(known)), "{known}");
        }
        for unknown in [
            "thme",
            "page.paper",
            "typography.font_size",
            "style.accent_color",
            "style.page.papr",
            "style.page.paper.size",
            "theme.name",
            "style.colrs",
        ] {
            assert!(!is_setting(&keys(unknown)), "{unknown}");
        }
    }
}
