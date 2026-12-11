//! The HTML output embeds the profile photo the way the PDF reads it:
//! through the project jail, raster formats only, as a data URI so the
//! single HTML file needs nothing beside it.

use std::fs;
use std::path::Path;

use cac_render::{RenderOptions, Settings, render_html_for_sheet, render_html_with_options};
use tempfile::tempdir;

const MINIMAL_PNG: [u8; 69] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xFF, 0xFF, 0x3F,
    0x00, 0x05, 0xFE, 0x02, 0xFE, 0x0D, 0xEF, 0x46, 0xB8, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];
const MINIMAL_PNG_BASE64: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC";

fn cv_with_photo(photo: &str) -> cac_core::CvDocument {
    serde_json::from_value(serde_json::json!({
        "profile": { "name": "Ada \"The Countess\" Lovelace", "photo": photo },
        "sections": []
    }))
    .unwrap()
}

fn render_in(project: &Path, photo: &str) -> String {
    let options = RenderOptions {
        project_dir: Some(project.join(".cac")),
        user_dir: None,
        settings: Settings::default(),
    };
    render_html_with_options(&cv_with_photo(photo), &cac_render::defaults(), &options)
}

#[test]
fn a_png_photo_is_embedded_as_a_data_uri() {
    let project = tempdir().unwrap();
    fs::create_dir_all(project.path().join("img")).unwrap();
    fs::write(project.path().join("img/ada.png"), MINIMAL_PNG).unwrap();
    let html = render_in(project.path(), "img/ada.png");
    assert!(
        html.contains(&format!(
            "<img class=\"photo\" itemprop=\"image\" src=\"data:image/png;base64,{MINIMAL_PNG_BASE64}\" alt=\"Ada &quot;The Countess&quot; Lovelace\">"
        )),
        "{html}"
    );
}

#[test]
fn the_image_type_comes_from_the_bytes_not_the_name() {
    let project = tempdir().unwrap();
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
    jpeg.extend_from_slice(b"rest");
    fs::write(project.path().join("photo.png"), &jpeg).unwrap();
    let html = render_in(project.path(), "photo.png");
    assert!(
        html.contains("src=\"data:image/jpeg;base64,/9j/4HJlc3Q=\""),
        "{html}"
    );
}

#[test]
fn svg_and_unknown_files_are_left_out() {
    let project = tempdir().unwrap();
    fs::write(
        project.path().join("photo.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>",
    )
    .unwrap();
    let html = render_in(project.path(), "photo.svg");
    assert!(!html.contains("<img"), "an SVG photo is not embedded");
    assert!(!html.contains("alert(1)"));
}

#[test]
fn a_photo_outside_the_project_is_not_read() {
    let outer = tempdir().unwrap();
    let project = outer.path().join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(outer.path().join("secret.png"), MINIMAL_PNG).unwrap();
    let html = render_in(&project, "../secret.png");
    assert!(!html.contains("<img"), "the jail refuses ../ paths");
    let absolute = outer.path().join("secret.png");
    let html = render_in(&project, absolute.to_str().unwrap());
    assert!(!html.contains("<img"), "the jail refuses absolute paths");
}

#[test]
fn missing_photos_and_renders_without_a_project_have_no_image() {
    let project = tempdir().unwrap();
    assert!(!render_in(project.path(), "missing.png").contains("<img"));
    let html = render_html_for_sheet(&cv_with_photo("photo.png"), &cac_render::defaults());
    assert!(!html.contains("<img"), "no project, no file reads");
}
