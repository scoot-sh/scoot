//! The `toast` request, its gates and the compositor's own emitters, over
//! a real `State` and a subscribed socket pair.

use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use scoot_ipc::{EventKind, Request, Response, decode};

use super::*;
use crate::compositor::decorations::Appearance;
use crate::compositor::test_support::Harness;

fn subscribed(state: &mut State, kinds: Vec<EventKind>) -> BufReader<UnixStream> {
    let (server, client) = UnixStream::pair().expect("a socket pair");
    let response = state.subscribe(9, server, kinds);
    assert!(
        matches!(response, Response::Subscribed { .. }),
        "{response:?}"
    );
    client
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a read timeout");
    BufReader::new(client)
}

fn next_event(reader: &mut BufReader<UnixStream>) -> Response {
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .expect("the event arrived within the timeout");
    decode(&line).expect("a decodable event")
}

fn assert_silent(reader: &mut BufReader<UnixStream>) {
    reader
        .get_mut()
        .set_nonblocking(true)
        .expect("non-blocking for the silence check");
    let mut line = String::new();
    let result = reader.read_line(&mut line);
    reader
        .get_mut()
        .set_nonblocking(false)
        .expect("blocking again afterwards");
    match result {
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
        _ => panic!("expected silence, got {result:?} line {line:?}"),
    }
}

fn fixture() -> Harness<(), ()> {
    Harness::bare(Appearance::default())
}

#[test]
fn a_toast_request_answers_with_the_composed_line_and_emits_it() {
    let mut fixture = fixture();
    let mut reader = subscribed(&mut fixture.state, vec![EventKind::Toast]);
    let response = fixture.state.handle_request(Request::Toast {
        source: "clipboard".to_owned(),
        message: Some("Screenshot copied".to_owned()),
        value: None,
        max: None,
        muted: false,
    });
    let Response::Toast(reply) = response else {
        panic!("a toast request answers a toast, got {response:?}");
    };
    assert_eq!(reply.source, "clipboard");
    assert_eq!(reply.message, "Screenshot copied");
    assert_eq!(reply.position, scoot_ipc::ToastPosition::TopRight);
    assert_eq!(reply.duration_ms, 2200);
    let Response::Toast(event) = next_event(&mut reader) else {
        panic!("the event is a toast");
    };
    assert_eq!(event, reply);
}

#[test]
fn a_value_source_composes_its_own_line() {
    let mut fixture = fixture();
    let _reader = subscribed(&mut fixture.state, vec![EventKind::Toast]);
    let response = fixture.state.handle_request(Request::Toast {
        source: "volume".to_owned(),
        message: None,
        value: Some(49),
        max: Some(100),
        muted: false,
    });
    let Response::Toast(reply) = response else {
        panic!("{response:?}");
    };
    assert_eq!(reply.message, "Volume 49%");
    assert_eq!(reply.value, Some(49));
    assert_eq!(reply.max, Some(100));
}

#[test]
fn the_master_switch_and_a_sources_key_gate_the_event_but_not_the_reply() {
    // The two-switch matrix: the request stays valid (the caller asked for a
    // confirmation), the event is what the settings silence.
    for (enabled, own, sent) in [
        (true, true, true),
        (true, false, false),
        (false, true, false),
        (false, false, false),
    ] {
        let mut fixture = fixture();
        fixture.state.toast.enable = enabled;
        fixture.state.toast.clipboard = own;
        let mut reader = subscribed(&mut fixture.state, vec![EventKind::Toast]);
        let response = fixture.state.handle_request(Request::Toast {
            source: "clipboard".to_owned(),
            message: Some("Copied".to_owned()),
            value: None,
            max: None,
            muted: false,
        });
        match (sent, response) {
            (true, Response::Toast(_)) => {
                let Response::Toast(_) = next_event(&mut reader) else {
                    panic!("the enabled source emits");
                };
            }
            (false, Response::Ok { .. }) => assert_silent(&mut reader),
            (sent, other) => panic!("enabled={enabled} own={own} sent={sent}: {other:?}"),
        }
    }
}

#[test]
fn a_malformed_request_is_refused_even_with_toasts_off() {
    let mut fixture = fixture();
    fixture.state.toast.enable = false;
    for request in [
        Request::Toast {
            source: "agent".to_owned(),
            message: None,
            value: None,
            max: None,
            muted: false,
        },
        Request::Toast {
            source: "has space".to_owned(),
            message: Some("x".to_owned()),
            value: None,
            max: None,
            muted: false,
        },
        Request::Toast {
            source: "screenshot".to_owned(),
            message: Some(" \n\t ".to_owned()),
            value: None,
            max: None,
            muted: false,
        },
    ] {
        assert!(
            matches!(
                fixture.state.handle_request(request),
                Response::Error { .. }
            ),
            "a malformed toast is an error, not silence"
        );
    }
}

#[test]
fn a_failed_reload_toasts_even_with_no_client_to_see_the_error() {
    let mut fixture = fixture();
    fixture.state.config_path = None;
    let mut reader = subscribed(&mut fixture.state, vec![EventKind::Toast]);
    let response = fixture.state.handle_request(Request::Reload);
    assert!(matches!(response, Response::Error { .. }), "{response:?}");
    let Response::Toast(toast) = next_event(&mut reader) else {
        panic!("a failed reload toasts");
    };
    assert_eq!(toast.source, "reload");
    assert!(
        toast.message.starts_with("Reload failed: no config file"),
        "{}",
        toast.message
    );
}

#[test]
fn a_reload_report_names_the_first_refusal_or_invalid_key() {
    let mut fixture = fixture();
    let mut reader = subscribed(&mut fixture.state, vec![EventKind::Toast]);
    fixture.state.toast_reload_report(
        &[String::from(
            "output.eDP-1.mode (could not switch to 2560x1440; kept 1920x1080)",
        )],
        &[],
    );
    let Response::Toast(toast) = next_event(&mut reader) else {
        panic!("a report toasts");
    };
    // The refusal is already a sentence; it is neither a bare field nor
    // necessarily a restart, so it travels as written.
    assert_eq!(
        toast.message,
        "Reload: output.eDP-1.mode (could not switch to 2560x1440; kept 1920x1080)"
    );
    fixture
        .state
        .toast_reload_report(&[String::from("tty.gpu (takes effect on restart)")], &[]);
    let Response::Toast(toast) = next_event(&mut reader) else {
        panic!("a report toasts");
    };
    assert_eq!(toast.message, "Reload: tty.gpu (takes effect on restart)");
    fixture
        .state
        .toast_reload_report(&[], &[String::from("appearance.focus_ring")]);
    let Response::Toast(toast) = next_event(&mut reader) else {
        panic!("a report toasts");
    };
    assert_eq!(
        toast.message,
        "Reload: `appearance.focus_ring` is invalid, using the look's value"
    );
    // A clean reload is silent.
    fixture.state.toast_reload_report(&[], &[]);
    assert_silent(&mut reader);
}

#[test]
fn a_look_change_toasts_its_name() {
    let mut fixture = fixture();
    let mut reader = subscribed(&mut fixture.state, vec![EventKind::Toast]);
    fixture.state.toast_look_changed(Some("linen"));
    let Response::Toast(toast) = next_event(&mut reader) else {
        panic!("a look change toasts");
    };
    assert_eq!(toast.source, "look");
    assert_eq!(toast.message, "Look changed to linen");
    fixture.state.toast_look_changed(None);
    let Response::Toast(toast) = next_event(&mut reader) else {
        panic!("a look change toasts");
    };
    assert_eq!(toast.message, "Look changed");
}

#[test]
fn no_subscriber_answers_a_warning_so_a_script_can_fall_back() {
    let mut fixture = fixture();
    let response = fixture.state.handle_request(Request::Toast {
        source: "volume".to_owned(),
        message: None,
        value: Some(49),
        max: Some(100),
        muted: false,
    });
    let Response::Warning { message } = response else {
        panic!("no subscriber is a warning, got {response:?}");
    };
    assert!(message.contains("no toast subscriber"), "{message}");
}
