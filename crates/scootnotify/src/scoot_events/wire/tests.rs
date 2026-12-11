use scoot_ipc::{Accessibility, EventKind, Request, Response, Toast, ToastPosition};

use super::*;

/// One response as scoot encodes it, decoded here.
fn one(response: &Response) -> Option<Message> {
    let line = scoot_ipc::encode(response).unwrap();
    decode(line.trim_end().as_bytes())
}

#[test]
fn the_subscribe_lines_are_what_scoot_ipc_encodes() {
    let both = scoot_ipc::encode(&Request::Subscribe {
        events: vec![EventKind::Accessibility, EventKind::Toast],
    })
    .unwrap();
    assert_eq!(std::str::from_utf8(SUBSCRIBE).unwrap(), both);
    let setting = scoot_ipc::encode(&Request::Subscribe {
        events: vec![EventKind::Accessibility],
    })
    .unwrap();
    assert_eq!(std::str::from_utf8(SUBSCRIBE_SETTING).unwrap(), setting);
}

#[test]
fn a_toast_event_decodes_to_the_toast_scoot_sent() {
    let full = Toast {
        source: String::from("volume"),
        message: String::from("Volume 40 %"),
        value: Some(40),
        max: Some(100),
        muted: true,
        position: ToastPosition::BottomLeft,
        duration_ms: 1500,
    };
    let bare = Toast {
        source: String::from("scoot"),
        message: String::from("Copied"),
        value: None,
        max: None,
        muted: false,
        position: ToastPosition::TopRight,
        duration_ms: 900,
    };
    for toast in [full, bare] {
        assert_eq!(
            one(&Response::Toast(toast.clone())),
            Some(Message::Toast(toast))
        );
    }
}

#[test]
fn the_accessibility_event_decodes_its_setting() {
    for reduce_transparency in [true, false] {
        assert_eq!(
            one(&Response::Accessibility(Accessibility {
                reduce_transparency
            })),
            Some(Message::Accessibility {
                reduce_transparency
            })
        );
    }
    assert_eq!(
        decode(br#"{"type":"accessibility"}"#),
        Some(Message::Accessibility {
            reduce_transparency: false
        }),
        "a field a newer scoot left out is off"
    );
}

#[test]
fn the_subscribed_reply_decodes_whatever_kinds_it_lists() {
    for events in [vec![EventKind::Toast], Vec::new()] {
        assert_eq!(
            one(&Response::Subscribed { events }),
            Some(Message::Subscribed {})
        );
    }
}

#[test]
fn an_error_reply_is_a_refusal() {
    assert_eq!(
        one(&Response::error("unknown variant `toast`")),
        Some(Message::Error {})
    );
}

#[test]
fn every_other_reply_or_event_is_other_and_never_an_error() {
    for response in [
        Response::Ok { locked: true },
        Response::Version {
            version: String::from("0.8.1"),
            protocol: 9,
        },
        Response::ShortcutsChanged,
    ] {
        assert_eq!(one(&response), Some(Message::Other), "{response:?}");
    }
    assert_eq!(
        decode(br#"{"type":"a_tag_from_a_newer_scoot","x":[1,{}]}"#),
        Some(Message::Other)
    );
}

#[test]
fn a_line_that_is_not_a_message_decodes_to_nothing() {
    for bad in [
        &b"not json"[..],
        br#"{"no":"tag"}"#,
        br#"{"type":"toast","source":"x"}"#,
    ] {
        assert_eq!(decode(bad), None, "{bad:?}");
    }
}
