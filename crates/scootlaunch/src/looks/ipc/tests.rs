use super::*;

#[test]
fn requests_parse() {
    assert_eq!(parse("state"), Ok(Request::State));
    assert_eq!(parse("state\r"), Ok(Request::State));
    assert_eq!(parse("focus linen"), Ok(Request::Focus("linen".into())));
    assert_eq!(parse("wallpaper own"), Ok(Request::Wallpaper("own".into())));
    assert_eq!(
        parse("wallpaper willow"),
        Ok(Request::Wallpaper("willow".into()))
    );
    assert_eq!(
        parse("query misty pink"),
        Ok(Request::Query("misty pink".into()))
    );
    assert_eq!(parse("query"), Ok(Request::Query(String::new())));
    assert_eq!(parse("move left"), Ok(Request::Move(-1, 0)));
    assert_eq!(parse("move down"), Ok(Request::Move(0, 1)));
    assert_eq!(parse("keep"), Ok(Request::Keep));
    assert_eq!(parse("cancel"), Ok(Request::Cancel));
    assert_eq!(
        parse("close"),
        Ok(Request::Cancel),
        "what a second --looks sends"
    );
    assert_eq!(parse("watch"), Ok(Request::Watch));
}

#[test]
fn bad_requests_refuse_with_a_reason() {
    for bad in [
        "",
        "focus",
        "focus ../x",
        "focus A",
        "move sideways",
        "keep now",
        "launch x",
        "wallpaper",
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn replies_are_one_json_line() {
    let line = error_line("nope \"quoted\"");
    assert!(line.ends_with('\n') && line.matches('\n').count() == 1);
    let value: serde_json::Value = serde_json::from_str(line.trim()).expect("json");
    assert_eq!(value["ok"], false);
    let kept = closed_line(Some(&ChoiceView {
        look: Some("linen".into()),
        wallpaper: None,
    }));
    let value: serde_json::Value = serde_json::from_str(kept.trim()).expect("json");
    assert_eq!(value["kept"]["look"], "linen");
    let value: serde_json::Value = serde_json::from_str(closed_line(None).trim()).expect("json");
    assert_eq!(value["cancelled"], true);
}
