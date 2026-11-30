//! The hand reader against `scoot-ipc`'s own encoding: what scoot sends is
//! what this reads, field for field.

use scoot_ipc::{ColumnInfo, ColumnsSnapshot, EventKind, Response, encode};

use super::*;

fn read(line: &str) -> (Result<Line, serde_json::Error>, Strip, String, String) {
    let (mut strip, mut name, mut message) = (Strip::default(), String::new(), String::new());
    let line = parse(line.as_bytes(), &mut strip, &mut name, &mut message);
    (line, strip, name, message)
}

fn snapshot(columns: usize, focused: Option<usize>) -> ColumnsSnapshot {
    ColumnsSnapshot {
        output: 3,
        name: "DP-1".into(),
        workspace: 2,
        focused,
        view_x: -5,
        view_width: 1888,
        columns: (0..columns)
            .map(|i| ColumnInfo {
                x: i as i32 * 100,
                width: 90,
                windows: i % 3 + 1,
                window: 40 + i as u64,
                app_id: String::new(),
            })
            .collect(),
    }
}

#[test]
fn a_snapshot_scoot_encodes_reads_back_whole() {
    let line = encode(&Response::Columns(snapshot(3, Some(1)))).unwrap();
    let (kind, strip, name, _) = read(&line);
    assert_eq!(kind.unwrap(), Line::Columns);
    assert_eq!(name, "DP-1");
    assert_eq!(strip.workspace, 2);
    assert_eq!(strip.focused, Some(1));
    assert_eq!(strip.view_x, -5);
    assert_eq!(strip.view_width, 1888);
    assert!(!strip.truncated);
    assert_eq!(
        strip.columns,
        vec![
            Column {
                x: 0,
                width: 90,
                windows: 1,
                window: 40,
                hue: None,
            },
            Column {
                x: 100,
                width: 90,
                windows: 2,
                window: 41,
                hue: None,
            },
            Column {
                x: 200,
                width: 90,
                windows: 3,
                window: 42,
                hue: None,
            },
        ]
    );
}

#[test]
fn an_empty_strip_has_no_focus() {
    let line = encode(&Response::Columns(snapshot(0, None))).unwrap();
    let (kind, strip, _, _) = read(&line);
    assert_eq!(kind.unwrap(), Line::Columns);
    assert!(strip.columns.is_empty());
    assert_eq!(strip.focused, None);
}

#[test]
fn the_subscription_line_is_what_scoot_ipc_encodes() {
    // The module writes its request by hand: it must be the protocol's.
    let request = scoot_ipc::Request::Subscribe {
        events: vec![EventKind::Columns],
    };
    let encoded = encode(&request).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(super::super::SUBSCRIBE).unwrap(),
        serde_json::from_str::<serde_json::Value>(&encoded).unwrap()
    );
    assert!(super::super::SUBSCRIBE.ends_with(b"\n"));
}

#[test]
fn the_focus_request_is_what_scoot_ipc_encodes() {
    let request = scoot_ipc::Request::Action(scoot_ipc::Action::FocusWindowId { id: 42 });
    let encoded: serde_json::Value = serde_json::from_str(&encode(&request).unwrap()).unwrap();
    let mut written = String::new();
    std::fmt::Write::write_fmt(
        &mut written,
        format_args!(
            "{{\"type\":\"action\",\"action\":\"focus_window_id\",\"id\":{}}}",
            42
        ),
    )
    .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&written).unwrap(),
        encoded
    );
}

#[test]
fn replies_are_told_apart() {
    let subscribed = encode(&Response::Subscribed {
        events: vec![EventKind::Columns],
    })
    .unwrap();
    assert_eq!(read(&subscribed).0.unwrap(), Line::Subscribed);
    let error = encode(&Response::error("unknown variant `columns`")).unwrap();
    let (kind, _, _, message) = read(&error);
    assert_eq!(kind.unwrap(), Line::Error);
    assert_eq!(message, "unknown variant `columns`");
    let other = encode(&Response::Locked { locked: true }).unwrap();
    assert_eq!(read(&other).0.unwrap(), Line::Other);
}

#[test]
fn a_columns_line_missing_a_field_is_not_taken() {
    for line in [
        r#"{"type":"columns","workspace":0,"focused":null,"view_x":0,"view_width":10,"columns":[]}"#,
        r#"{"type":"columns","name":"a","focused":null,"view_x":0,"view_width":10,"columns":[]}"#,
        r#"{"type":"columns","name":"a","workspace":0,"view_x":0,"view_width":10,"columns":[]}"#,
        r#"{"type":"columns","name":"a","workspace":0,"focused":null,"view_width":10,"columns":[]}"#,
        r#"{"type":"columns","name":"a","workspace":0,"focused":null,"view_x":0,"columns":[]}"#,
        r#"{"type":"columns","name":"a","workspace":0,"focused":null,"view_x":0,"view_width":10}"#,
    ] {
        assert_eq!(read(line).0.unwrap(), Line::Other, "{line}");
    }
}

#[test]
fn unknown_fields_and_any_order_still_read() {
    let line = r#"{"columns":[{"window":7,"windows":1,"width":5,"x":0,"later":true}],"view_width":10,"future":{"a":[1,2]},"view_x":0,"focused":0,"workspace":1,"name":"x","type":"columns"}"#;
    let (kind, strip, name, _) = read(line);
    assert_eq!(kind.unwrap(), Line::Columns);
    assert_eq!(name, "x");
    assert_eq!(strip.columns.len(), 1);
    assert_eq!(strip.focused, Some(0));
}

#[test]
fn malformed_lines_are_errors_never_panics() {
    for line in [
        "",
        "{",
        "[]",
        "null",
        r#"{"type":5}"#,
        r#"{"type":"columns","columns":[{"x":"a"}]}"#,
        r#"{"type":"columns","columns":[{"x":1,"width":2,"windows":-1,"window":3}]}"#,
        r#"{"type":"columns","view_x":99999999999}"#,
        r#"{"type":"columns"} trailing"#,
        r#"{"name":"\ud800"}"#,
    ] {
        assert!(read(line).0.is_err(), "{line:?} parsed");
    }
}

#[test]
fn a_focus_past_the_columns_is_no_focus() {
    let line = r#"{"type":"columns","name":"a","workspace":0,"focused":9,"view_x":0,"view_width":10,"columns":[{"x":0,"width":5,"windows":1,"window":1}]}"#;
    let (kind, strip, _, _) = read(line);
    assert_eq!(kind.unwrap(), Line::Columns);
    assert_eq!(strip.focused, None);
}

#[test]
fn columns_past_the_bound_are_dropped_and_flagged() {
    let snapshot = snapshot(MAX_COLUMNS + 10, Some(MAX_COLUMNS + 5));
    let line = encode(&Response::Columns(snapshot)).unwrap();
    let (kind, strip, _, _) = read(&line);
    assert_eq!(kind.unwrap(), Line::Columns);
    assert_eq!(strip.columns.len(), MAX_COLUMNS);
    assert!(strip.truncated);
    // The focused column was among the dropped: no focus, no bad index.
    assert_eq!(strip.focused, None);
}

#[test]
fn long_names_and_messages_are_cut_on_a_character_boundary() {
    let long = "é".repeat(MAX_NAME);
    let line = format!(
        r#"{{"type":"columns","name":"{long}","workspace":0,"focused":null,"view_x":0,"view_width":1,"columns":[]}}"#
    );
    let (_, _, name, _) = read(&line);
    assert!(name.len() <= MAX_NAME);
    assert!(long.starts_with(&name));
    let message = "x".repeat(MAX_MESSAGE * 2);
    let line = format!(r#"{{"type":"error","message":"{message}"}}"#);
    assert_eq!(read(&line).3.len(), MAX_MESSAGE);
}

#[test]
fn reading_into_grown_buffers_allocates_nothing_new() {
    // The second read of a same-sized snapshot reuses the first's buffers:
    // the column list keeps its allocation.
    let line = encode(&Response::Columns(snapshot(20, Some(3)))).unwrap();
    let (mut strip, mut name, mut message) = (Strip::default(), String::new(), String::new());
    parse(line.as_bytes(), &mut strip, &mut name, &mut message).unwrap();
    let (columns, name_buf) = (strip.columns.as_ptr(), name.as_ptr());
    parse(line.as_bytes(), &mut strip, &mut name, &mut message).unwrap();
    assert_eq!(strip.columns.as_ptr(), columns);
    assert_eq!(name.as_ptr(), name_buf);
}

/// Protocol 15's `app_id` reads as the app's hue, without keeping the
/// name: empty or absent is no hue, an escaped name still reads.
#[test]
fn an_app_id_reads_as_its_hue() {
    let mut strip = Strip::default();
    let (mut name, mut message) = (String::new(), String::new());
    let line = br#"{"type":"columns","output":1,"name":"DP-1","workspace":0,"focused":0,"view_x":0,"view_width":800,"columns":[{"x":0,"width":300,"windows":1,"window":3,"app_id":"org.mozilla.firefox"},{"x":316,"width":300,"windows":1,"window":4,"app_id":""},{"x":632,"width":100,"windows":1,"window":5},{"x":748,"width":40,"windows":1,"window":6,"app_id":"fo\u006ft"}]}"#;
    assert_eq!(
        parse(line, &mut strip, &mut name, &mut message).unwrap(),
        Line::Columns
    );
    let hues: Vec<_> = strip.columns.iter().map(|c| c.hue).collect();
    assert_eq!(
        hues,
        [
            Some(scoot_look::app_color::app_hue("firefox")),
            None,
            None,
            Some(scoot_look::app_color::app_hue("foot")),
        ]
    );
}
