use std::io::{Cursor, ErrorKind};

use scoot_ipc::{EventKind, Request, Response, Toast, ToastPosition};

use super::*;

fn decode_all(bytes: &[u8]) -> Vec<io::Result<Option<Message>>> {
    let mut reader = Cursor::new(bytes.to_vec());
    let mut line = String::new();
    let mut out = Vec::new();
    loop {
        let message = read(&mut reader, &mut line);
        let end = matches!(message, Ok(None));
        out.push(message);
        if end {
            return out;
        }
    }
}

fn one(response: &Response) -> Message {
    let line = scoot_ipc::encode(response).unwrap();
    let mut messages = decode_all(line.as_bytes());
    assert_eq!(messages.len(), 2, "one message, then the end");
    messages.remove(0).unwrap().unwrap()
}

#[test]
fn the_subscribe_line_is_what_scoot_ipc_encodes() {
    let encoded = scoot_ipc::encode(&Request::Subscribe {
        events: vec![EventKind::Toast],
    })
    .unwrap();
    assert_eq!(std::str::from_utf8(SUBSCRIBE).unwrap(), encoded);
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
        assert_eq!(one(&Response::Toast(toast.clone())), Message::Toast(toast));
    }
}

#[test]
fn the_subscribed_reply_decodes_whatever_kinds_it_lists() {
    for events in [vec![EventKind::Toast], Vec::new()] {
        assert_eq!(
            one(&Response::Subscribed { events }),
            Message::Subscribed {}
        );
    }
}

#[test]
fn every_other_reply_or_event_is_other_and_never_an_error() {
    for response in [
        Response::Ok { locked: true },
        Response::error("no such window"),
        Response::Version {
            version: String::from("0.8.1"),
            protocol: 9,
        },
        Response::ShortcutsChanged,
    ] {
        assert_eq!(one(&response), Message::Other, "{response:?}");
    }
    let future = decode_all(b"{\"type\":\"a_tag_from_a_newer_scoot\",\"x\":[1,{}]}\n");
    assert_eq!(future[0].as_ref().unwrap(), &Some(Message::Other));
}

#[test]
fn a_line_that_is_not_a_message_is_invalid_data_and_the_end_is_none() {
    for bad in [
        &b"not json\n"[..],
        b"{\"no\":\"tag\"}\n",
        b"{\"type\":\"toast\",\"source\":\"x\"}\n",
    ] {
        let messages = decode_all(bad);
        let error = messages[0].as_ref().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData, "{bad:?}");
    }
    assert!(matches!(decode_all(b"")[..], [Ok(None)]));
}
