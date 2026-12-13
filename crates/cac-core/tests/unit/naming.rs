use chrono::NaiveDate;

use super::*;

fn time() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 13)
        .unwrap()
        .and_hms_opt(9, 5, 7)
        .unwrap()
}

fn values<'a>(name: &'a str, variant: Option<&'a str>, tags: &'a [String]) -> NameValues<'a> {
    NameValues {
        name,
        file: "cv",
        variant,
        tags,
        theme: "classic",
        locale: "vi",
        time: time(),
    }
}

fn render(pattern: &str, name: &str, variant: Option<&str>) -> String {
    NamePattern::parse(pattern)
        .unwrap()
        .render(&values(name, variant, &[]))
        .unwrap()
}

#[test]
fn the_default_pattern_keeps_the_names_cac_always_wrote() {
    let pattern = NamePattern::default_pattern();
    let tags = vec!["backend".to_owned(), "go".to_owned()];
    let named = |variant, tags: &[String]| {
        pattern
            .render(&values("Ada Lovelace", variant, tags))
            .unwrap()
    };
    assert_eq!(named(None, &[]), "cv");
    assert_eq!(named(Some("backend"), &[]), "cv-backend");
    assert_eq!(named(Some("vi/backend"), &[]), "cv-vi-backend");
    assert_eq!(named(None, &tags), "cv-backend_go");
    assert_eq!(named(Some("vi"), &tags), "cv-vi-backend_go");
}

#[test]
fn plain_text_is_a_fixed_name_with_the_variant_appended() {
    assert_eq!(render("Ada_Lovelace", "x", None), "Ada_Lovelace");
    assert_eq!(render("Ada_Lovelace", "x", Some("a/b")), "Ada_Lovelace-a-b");
    assert_eq!(render("2024", "x", None), "2024");
}

#[test]
fn every_token_renders_its_value() {
    let tags = vec!["backend".to_owned(), "go".to_owned()];
    let pattern = NamePattern::parse(
        "{name}|{first}|{last}|{initials}|{file}|{variant}|{variant_leaf}|{tags}|{theme}|{locale}|{date}",
    );
    // `|` is outside braces here only to show each value; it is forbidden.
    assert_eq!(pattern, Err(NamePatternError::ForbiddenText('|')));
    let pattern = NamePattern::parse(
        "{name}+{first}+{last}+{initials}+{file}+{variant}+{variant_leaf}+{tags}+{theme}+{locale}+{date}",
    )
    .unwrap();
    assert_eq!(
        pattern
            .render(&values("Nguyễn  Văn Hiếu", Some("vi/backend"), &tags))
            .unwrap(),
        "Nguyễn Văn Hiếu+Nguyễn+Hiếu+NVH+cv+vi-backend+backend+backend_go+classic+vi+2026-12-13"
    );
    assert!(pattern.uses_variant() && pattern.uses_tags() && pattern.uses_date());
}

#[test]
fn every_filter_changes_the_value_as_documented() {
    let cases = [
        ("{name|lower}", "nguyễn văn hiếu"),
        ("{name|upper}", "NGUYỄN VĂN HIẾU"),
        ("{name|lower|title}", "Nguyễn Văn Hiếu"),
        ("{name|ascii}", "Nguyen Van Hieu"),
        ("{name|kebab}", "nguyễn-văn-hiếu"),
        ("{name|snake}", "nguyễn_văn_hiếu"),
        ("{name|pascal}", "NguyễnVănHiếu"),
        ("{name|slug}", "nguyen-van-hieu"),
        ("{name|ascii|snake|upper}", "NGUYEN_VAN_HIEU"),
        ("{name|ascii|pascal}", "NguyenVanHieu"),
    ];
    for (pattern, expected) in cases {
        assert_eq!(
            render(pattern, "Nguyễn Văn Hiếu", None),
            expected,
            "{pattern}"
        );
    }
}

#[test]
fn ascii_spells_letters_that_do_not_decompose_and_drops_the_rest() {
    assert_eq!(render("{name|ascii}", "Đặng Thị Ðào", None), "Dang Thi Dao");
    assert_eq!(render("{name|ascii}", "Jürgen Weiß", None), "Jurgen Weiss");
    assert_eq!(
        render("{name|ascii}", "Søren Łukasz Æsir", None),
        "Soren Lukasz AEsir"
    );
    assert_eq!(
        render("{name|slug}", "Ada O'Brien-Smith", None),
        "ada-o-brien-smith"
    );
    // CJK has no ASCII spelling; the separator before it goes with it.
    assert_eq!(render("{name|ascii}_{file}", "山田 太郎", None), "cv");
    assert_eq!(render("{name}_{file}", "山田 太郎", None), "山田 太郎_cv");
}

#[test]
fn date_formats_use_strftime_and_default_to_the_iso_day() {
    assert_eq!(render("{date}", "x", None), "2026-12-13");
    assert_eq!(render("{date:%Y%m%d}", "x", None), "20261213");
    assert_eq!(render("{date:%d.%m.%Y}", "x", None), "13.12.2026");
    // `:` and `/` from a format are made safe, not rejected.
    assert_eq!(render("{date:%H:%M:%S}", "x", None), "09-05-07");
    assert_eq!(render("{date:%d/%m/%Y}", "x", None), "13-12-2026");
    assert_eq!(render("{date:%b|upper}", "x", None), "DEC");
}

#[test]
fn bad_date_formats_are_reported_when_the_pattern_is_read() {
    for format in ["%Q", "%Z", "%z", "%", "%:z"] {
        assert_eq!(
            NamePattern::parse(&format!("{{date:{format}}}")),
            Err(NamePatternError::DateFormat(format.to_owned())),
            "{format}"
        );
    }
}

#[test]
fn mistakes_are_named_with_what_to_write_instead() {
    let error = |pattern: &str| NamePattern::parse(pattern).unwrap_err().to_string();
    assert_eq!(error(""), "the pattern is empty");
    assert_eq!(error("  "), "the pattern is empty");
    assert_eq!(
        error(".."),
        "`..` is not a file name; write a name or a token like {file}"
    );
    assert_eq!(
        error(". ."),
        "`. .` is not a file name; write a name or a token like {file}"
    );
    assert!(error("{nam}").starts_with("unknown token `{nam}`; use one of: name, first"));
    assert!(error("{name|loud}").starts_with("unknown filter `loud`; use one of: lower"));
    assert_eq!(
        error("{{name}}"),
        "`{{name}}` uses double braces; file name tokens take single braces: `{name}`"
    );
    assert_eq!(
        error("cv_{name"),
        "`{` at byte 3 is never closed; end the token with `}` (in a shell, quote a pattern that has `|`: '{name|slug}')"
    );
    assert_eq!(
        error("cv}"),
        "`}` at byte 2 closes no token; tokens look like `{name}`"
    );
    assert_eq!(
        error("{a{b}"),
        "`{` at byte 0 is never closed; end the token with `}` (in a shell, quote a pattern that has `|`: '{name|slug}')"
    );
    assert!(error("{}").starts_with("`{}` names no token"));
    assert_eq!(
        error("{name:%Y}"),
        "`{name:...}` takes no format; only `{date:FORMAT}` does"
    );
    assert!(error("cv/{name}").starts_with("`/` cannot appear in a file name"));
    assert!(error("..\\cv").starts_with("`\\` cannot appear in a file name"));
    assert!(error("cv:{name}").starts_with("`:` cannot appear"));
    assert!(error("cv\t").starts_with("`\t` cannot appear"));
}

#[test]
fn spaces_inside_braces_are_allowed() {
    assert_eq!(
        render("{ name | slug }", "Ada Lovelace", None),
        "ada-lovelace"
    );
}

#[test]
fn an_empty_token_takes_its_separator_with_it() {
    let tags: Vec<String> = Vec::new();
    let pattern = NamePattern::parse("{name|slug}_{variant}_{tags}").unwrap();
    assert_eq!(
        pattern
            .render(&values("Ada Lovelace", None, &tags))
            .unwrap(),
        "ada-lovelace"
    );
    assert_eq!(
        pattern
            .render(&values("Ada Lovelace", Some("backend"), &tags))
            .unwrap(),
        "ada-lovelace_backend"
    );
    // At the start, the separator after the empty token goes instead.
    assert_eq!(render("{variant}-cv", "x", None), "cv");
    assert_eq!(render("CV - {variant} - {first}", "Ada", None), "CV - Ada");
}

#[test]
fn values_are_made_safe_for_every_file_system() {
    assert_eq!(
        render("{name}", "Ada: \"The\" <First>?", None),
        "Ada- -The- -First--"
    );
    assert_eq!(render("{name}", "AC/DC", None), "AC-DC");
    assert_eq!(render("{name}", "...hidden", None), "hidden");
    assert_eq!(render("{name}.", "Ada", None), "Ada");
    assert_eq!(render("{name}", "-dash", None), "dash");
    // Windows reserves device names whatever the extension.
    assert_eq!(render("{name}", "con", None), "con_");
    assert_eq!(render("{name}", "Nul", None), "Nul_");
    assert_eq!(render("{name}.x", "COM1", None), "COM1_.x");
    assert_eq!(render("{name}", "Connie", None), "Connie");
}

#[test]
fn an_empty_or_too_long_name_is_an_error() {
    let pattern = NamePattern::parse("{name}").unwrap();
    assert_eq!(
        pattern.render(&values("", None, &[])),
        Err(NameError::Empty)
    );
    assert_eq!(
        pattern.render(&values("...", None, &[])),
        Err(NameError::Empty)
    );
    let long = "a".repeat(MAX_NAME_BYTES + 1);
    assert_eq!(
        pattern.render(&values(&long, None, &[])),
        Err(NameError::TooLong {
            name: long.clone(),
            bytes: MAX_NAME_BYTES + 1
        })
    );
    let fits = "a".repeat(MAX_NAME_BYTES);
    assert_eq!(pattern.render(&values(&fits, None, &[])).unwrap(), fits);
    // Bytes, not characters: Vietnamese letters take two or three.
    let wide = "ễ".repeat(MAX_NAME_BYTES / 3 + 1);
    assert!(matches!(
        pattern.render(&values(&wide, None, &[])),
        Err(NameError::TooLong { .. })
    ));
}

#[test]
fn a_single_word_name_is_both_first_and_last() {
    assert_eq!(
        render("{first}-{last}-{initials}", "Madonna", None),
        "Madonna-Madonna-M"
    );
}

#[test]
fn the_variant_and_tags_are_appended_only_when_the_pattern_leaves_them_out() {
    let tags = vec!["go".to_owned()];
    let leaf = NamePattern::parse("{first}_{variant_leaf}").unwrap();
    assert_eq!(
        leaf.render(&values("Ada", Some("vi/backend"), &tags))
            .unwrap(),
        "Ada_backend-go"
    );
    let both = NamePattern::parse("{tags}_{first}").unwrap();
    assert_eq!(
        both.render(&values("Ada", Some("vi/backend"), &tags))
            .unwrap(),
        "go_Ada-vi-backend"
    );
}
