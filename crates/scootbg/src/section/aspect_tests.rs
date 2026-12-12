//! `aspects` in a section: parsed into the files of each image the
//! section owns (the base and each variant), fingerprinted only when
//! present, and refused by name when malformed or beside anything but a
//! file image.

use super::*;

fn parse(json: &str) -> Result<Section, SectionError> {
    Section::parse(json.as_bytes())
}

fn refused(json: &str) -> String {
    match parse(json) {
        Ok(section) => panic!("{json} parses: {section:?}"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn a_section_with_aspects_has_files_for_its_image() {
    let section = parse(r#"{"image":"/l/wallpaper.webp","aspects":"16:9,21:9,9:16"}"#).unwrap();
    let plan = section.aspects().expect("a plan");
    let base = plan
        .for_image("/l/wallpaper.webp")
        .expect("the base's files");
    assert_eq!(base.file(0), "/l/wallpaper.webp");
    assert_eq!(base.file(1), "/l/wallpaper.21x9.webp");
    assert_eq!(base.file(2), "/l/wallpaper.9x16.webp");
    assert!(
        plan.for_image("/elsewhere/other.webp").is_none(),
        "an image the section does not own has no aspects"
    );
}

#[test]
fn aspects_compose_with_variants() {
    let section = parse(
        r#"{"image":"/l/wallpaper.webp","aspects":"16:9,21:9","scheme":"dark","variant":{"night":{"image":"/l/wallpaper.night.webp","time":"night"}}}"#,
    )
    .unwrap();
    let plan = section.aspects().expect("a plan");
    let night = plan
        .for_image("/l/wallpaper.night.webp")
        .expect("the night variant's files");
    assert_eq!(night.file(0), "/l/wallpaper.night.webp");
    assert_eq!(night.file(1), "/l/wallpaper.night.21x9.webp");
    assert!(plan.for_image("/l/wallpaper.webp").is_some());
}

#[test]
fn a_section_without_aspects_has_no_plan_and_encodes_as_before() {
    let section = parse(r#"{"image":"/l/wallpaper.webp","mode":"fill"}"#).unwrap();
    assert!(section.aspects().is_none());
    assert_eq!(
        section.canonical(),
        r#"{"image":"/l/wallpaper.webp","mode":"fill"}"#
    );
}

#[test]
fn aspects_are_part_of_the_fingerprint_as_given() {
    let a = parse(r#"{"aspects":"16:9,21:9","image":"/l/w.webp"}"#).unwrap();
    assert_eq!(
        a.canonical(),
        r#"{"image":"/l/w.webp","aspects":"16:9,21:9"}"#
    );
    let b = parse(r#"{"image":"/l/w.webp","aspects":"16:9,21:9,9:16"}"#).unwrap();
    let c = parse(r#"{"image":"/l/w.webp"}"#).unwrap();
    assert_ne!(a.fingerprint(), b.fingerprint());
    assert_ne!(a.fingerprint(), c.fingerprint());
}

#[test]
fn malformed_aspects_are_refused_by_name() {
    for (json, needle) in [
        (r#"{"image":"/l/w.webp","aspects":"16:9"}"#, "at least two"),
        (r#"{"image":"/l/w.webp","aspects":"16x9,21:9"}"#, "W:H"),
        (
            r#"{"image":"/l/w.webp","aspects":"16:9,32:18"}"#,
            "same shape",
        ),
        (r#"{"image":"/l/w.webp","aspects":7}"#, "string"),
        (
            r##"{"color":"#101014","aspects":"16:9,21:9"}"##,
            "file `image`",
        ),
        (
            r#"{"image":"https://e.com/w.webp","aspects":"16:9,21:9"}"#,
            "file `image`",
        ),
        (r#"{"aspects":"16:9,21:9"}"#, "file `image`"),
    ] {
        let error = refused(json);
        assert!(error.contains(needle), "{json}: {error}");
    }
}

#[test]
fn aspects_in_an_output_table_are_refused() {
    let error = refused(r#"{"output":{"DP-1":{"image":"/l/w.webp","aspects":"16:9,21:9"}}}"#);
    assert!(error.contains("aspects"), "{error}");
}
