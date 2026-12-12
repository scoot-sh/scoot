//! The variants' timer: armed only for a variant that names a time of
//! day, and a missing variant file shows the base.

use super::*;

fn section(json: &str) -> Section {
    Section::parse(json.as_bytes()).expect("a valid section")
}

#[test]
fn no_variant_is_no_state_and_no_timer() {
    assert!(Variants::new(&section(r#"{"image":"/w/a.webp"}"#)).is_none());
}

#[test]
fn a_scheme_variant_alone_arms_no_timer() {
    let dir = tempfile::tempdir().unwrap();
    let light = dir.path().join("light.webp");
    std::fs::write(&light, b"x").unwrap();
    let json = format!(
        r#"{{"image":"/w/a.webp","scheme":"light","variant":{{"light":{{"image":{:?},"scheme":"light"}}}}}}"#,
        light.to_str().unwrap()
    );
    let mut variants = Variants::new(&section(&json)).expect("variants");
    assert!(!variants.timed());
    assert_eq!(variants.choose(), light.to_str().unwrap());
    assert!(variants.timer_fd().is_none(), "nothing to wake for");
}

#[test]
fn a_time_variant_arms_the_timer() {
    let mut variants = Variants::new(&section(
        r#"{"image":"/w/a.webp","variant":{"night":{"image":"/w/n.webp","time":"night"}}}"#,
    ))
    .expect("variants");
    assert!(variants.timed());
    let _ = variants.choose();
    assert!(variants.timer_fd().is_some(), "the next time of day");
}

#[test]
fn a_missing_variant_file_shows_the_base() {
    // Every time of day has a variant, so one always matches; none is a
    // file.
    let mut variants = Variants::new(&section(
        r#"{"image":"/w/a.webp","variant":{
            "a":{"image":"/nonexistent/a.webp","time":"dawn"},
            "b":{"image":"/nonexistent/b.webp","time":"day"},
            "c":{"image":"/nonexistent/c.webp","time":"dusk"},
            "d":{"image":"/nonexistent/d.webp","time":"night"}}}"#,
    ))
    .expect("variants");
    assert_eq!(variants.choose(), "/w/a.webp");
}
