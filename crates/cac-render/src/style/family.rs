//! The classic family's own style values.

use super::schema::StyleOverrides;

/// The classic family's own values, which used to live in the embedded
/// classic.typ. They sit between the defaults and user settings: the sheet
/// resolver layers them below the theme and settings so a user's 9.5pt
/// still wins over the family's 10pt.
pub fn classic_family() -> StyleOverrides {
    serde_json::from_str(
        r##"{
            "page": { "paper": "us-letter", "margin": { "top": "12.7mm", "right": "12.7mm", "bottom": "12.7mm", "left": "12.7mm" } },
            "fonts": { "body": "New Computer Modern", "heading": "New Computer Modern" },
            "text": { "size": "10pt" },
            "header": { "align": "center" },
            "headings": {
                "name": { "size": "24pt" },
                "section": { "size": "12pt", "weight": "regular" },
                "entry": { "size": "10pt" }
            }
        }"##,
    )
    .expect("the classic family sheet is well-formed")
}
