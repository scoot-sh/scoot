//! `scheme`, `times` and `variant` in a section: parsed, refused by name,
//! fingerprinted only when present, and the variant chosen swapped in for
//! the top-level image.

use std::path::Path;

use super::*;
use crate::state::format::Pick;

fn parse(json: &str) -> Result<Section, SectionError> {
    Section::parse(json.as_bytes())
}

fn refused(json: &str) -> String {
    match parse(json) {
        Ok(section) => panic!("{json} parses: {section:?}"),
        Err(error) => error.to_string(),
    }
}

const NIGHT: &str = r#"{"image":"/w/day.webp","scheme":"dark","variant":{"night":{"image":"/w/night.webp","time":"night"}}}"#;

#[test]
fn a_section_with_variants_parses_and_keeps_them() {
    let section = parse(NIGHT).expect("parses");
    let plan = section.variants().expect("a plan");
    assert_eq!(plan.base(), "/w/day.webp");
    assert_eq!(plan.list().len(), 1);
    assert_eq!(plan.list()[0].name(), "night");
    assert_eq!(plan.list()[0].image(), "/w/night.webp");
    assert!(plan.timed(), "a time variant needs the clock");
    let scheme_only = parse(
        r#"{"image":"/w/a.webp","scheme":"dark","variant":{"light":{"image":"/w/b.webp","scheme":"light"}}}"#,
    )
    .expect("parses");
    assert!(
        !scheme_only.variants().unwrap().timed(),
        "no time variant: no clock"
    );
}

#[test]
fn a_section_without_the_new_keys_fingerprints_as_before() {
    // The canonical encoding of a section that has none of them is
    // unchanged, so no section already applied re-applies over a `set`.
    let section = parse(r##"{"mode":"fill","image":"/w/a.webp","fill":"#101014"}"##).unwrap();
    assert_eq!(
        section.canonical(),
        r##"{"fill":"#101014","image":"/w/a.webp","mode":"fill"}"##
    );
    assert!(section.variants().is_none());
}

#[test]
fn the_new_keys_are_part_of_the_fingerprint_in_a_canonical_order() {
    let a = parse(
        r#"{"variant":{"night":{"time":"night","image":"/w/n.webp"}},"times":{"night":"21:00","dawn":"05:00"},"scheme":"dark","image":"/w/d.webp"}"#,
    )
    .unwrap();
    assert_eq!(
        a.canonical(),
        r#"{"image":"/w/d.webp","scheme":"dark","times":{"dawn":"05:00","night":"21:00"},"variant":{"night":{"image":"/w/n.webp","time":"night"}}}"#
    );
    let b = parse(
        r#"{"image":"/w/d.webp","scheme":"dark","times":{"dawn":"05:00","night":"21:30"},"variant":{"night":{"image":"/w/n.webp","time":"night"}}}"#,
    )
    .unwrap();
    assert_ne!(a.fingerprint(), b.fingerprint(), "a time changes it");
}

#[test]
fn times_alone_are_a_valid_section_that_shows_nothing() {
    let section = parse(r#"{"times":{"night":"21:00"}}"#).expect("parses");
    assert!(section.is_empty());
    assert!(section.variants().is_none());
}

#[test]
fn malformed_variants_scheme_and_times_are_refused_by_name() {
    for (json, needle) in [
        (r#"{"image":"/w/a.webp","scheme":"dim"}"#, "`scheme`"),
        (r#"{"times":{"night":"9pm"}}"#, "`times.night`"),
        (r#"{"times":{"noon":"12:00"}}"#, "noon"),
        (r#"{"times":{"dawn":"09:00"}}"#, "dawn, day, dusk, night"),
        (
            r#"{"image":"/w/a.webp","variant":{"night":{"image":"/w/n.webp","time":"noon"}}}"#,
            "variant \"night\"",
        ),
        (
            r#"{"image":"/w/a.webp","variant":{"night":{"image":"/w/n.webp","scheme":"dim"}}}"#,
            "variant \"night\"",
        ),
        (
            r#"{"image":"/w/a.webp","variant":{"night":{"image":"/w/n.webp"}}}"#,
            "neither",
        ),
        (
            r#"{"image":"/w/a.webp","variant":{"night":{"image":"n.webp","time":"night"}}}"#,
            "not absolute",
        ),
        (
            r#"{"image":"/w/a.webp","variant":{"night":{"image":"https://x.example/n.webp","time":"night"}}}"#,
            "not absolute",
        ),
        (
            r#"{"image":"/w/a.webp","variant":{"Night":{"image":"/w/n.webp","time":"night"}}}"#,
            "variant name",
        ),
        (
            r#"{"image":"/w/a.webp","variant":{"a":{"image":"/w/n.webp","time":"night"},"b":{"image":"/w/m.webp","time":"night"}}}"#,
            "the same",
        ),
        (
            r##"{"color":"#101014","variant":{"night":{"image":"/w/n.webp","time":"night"}}}"##,
            "file `image`",
        ),
        (
            r#"{"variant":{"night":{"image":"/w/n.webp","time":"night"}}}"#,
            "file `image`",
        ),
        (
            r#"{"image":"https://x.example/a.webp","variant":{"night":{"image":"/w/n.webp","time":"night"}}}"#,
            "file `image`",
        ),
        (
            r#"{"image":"/w/a.webp","variant":{"night":{"image":"/w/n.webp","time":"night","when":"x"}}}"#,
            "unknown field",
        ),
    ] {
        let error = refused(json);
        assert!(error.contains(needle), "{json}: {error}");
    }
}

#[test]
fn at_most_eight_variants() {
    let times = ["dawn", "day", "dusk", "night"];
    let list = |n: usize| {
        (0..n)
            .map(|i| {
                format!(
                    r#""v{i}":{{"image":"/w/{i}.webp","time":"{}","scheme":"{}"}}"#,
                    times[i % 4],
                    if i < 4 { "dark" } else { "light" }
                )
            })
            .collect::<Vec<_>>()
            .join(",")
    };
    assert!(
        parse(&format!(
            r#"{{"image":"/w/a.webp","variant":{{{}}}}}"#,
            list(8)
        ))
        .is_ok()
    );
    let nine = format!(
        r#"{{"image":"/w/a.webp","variant":{{{},"x":{{"image":"/w/x.webp","scheme":"dark"}}}}}}"#,
        list(8)
    );
    assert!(refused(&nine).contains("at most 8"));
}

#[test]
fn the_chosen_variant_is_swapped_in_for_the_top_level_image() {
    let section = parse(NIGHT).unwrap();
    let record = section.record_choosing(Path::new("/cache"), Some("/w/night.webp"));
    match record.all {
        Some(Pick::Image { path, .. }) => assert_eq!(path, "/w/night.webp"),
        other => panic!("{other:?}"),
    }
    let record = section.record_choosing(Path::new("/cache"), None);
    match record.all {
        Some(Pick::Image { path, .. }) => assert_eq!(path, "/w/day.webp"),
        other => panic!("{other:?}"),
    }
}
