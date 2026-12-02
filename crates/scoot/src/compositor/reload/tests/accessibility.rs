//! `[accessibility]`: the reduced-transparency setting the shell apps
//! follow over IPC.
//!
//! The pins: a subscription starts with the current snapshot (after the
//! `subscribed` reply, on the next tick, never before it); a reload that
//! changes the value sends it once and reports the key applied; a reload
//! that changes nothing sends nothing; a subscriber to another kind never
//! sees one; a typo in the table refuses the file as every other table
//! does.

use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use scoot_ipc::{Accessibility, EventKind, Response, decode};

use super::{Fixture, field};

fn subscriber(fixture: &mut Fixture, conn: u64, kind: EventKind) -> BufReader<UnixStream> {
    let (server, client) = UnixStream::pair().expect("a socket pair");
    let response = fixture.state.subscribe(conn, server, vec![kind]);
    assert!(
        matches!(response, Response::Subscribed { .. }),
        "{response:?}"
    );
    client
        .set_read_timeout(Some(Duration::from_millis(200)))
        .expect("a read timeout");
    BufReader::new(client)
}

/// The next line, if one arrives within the timeout.
fn next(reader: &mut BufReader<UnixStream>) -> Option<Response> {
    let mut line = String::new();
    match reader.read_line(&mut line) {
        Ok(n) if n > 0 => Some(decode(&line).expect("a decodable event")),
        _ => None,
    }
}

fn event(reduce: bool) -> Response {
    Response::Accessibility(Accessibility {
        reduce_transparency: reduce,
    })
}

#[test]
fn a_subscription_starts_with_the_setting_and_hears_each_change_once() {
    let mut fixture = Fixture::with_config("");
    assert!(
        !fixture.state.accessibility.reduce_transparency,
        "off by default"
    );
    fixture.rewrite("[accessibility]\nreduce-transparency = true\n");
    fixture.reload();
    assert!(fixture.state.accessibility.reduce_transparency);
    let mut reader = subscriber(&mut fixture, 7, EventKind::Accessibility);
    assert!(
        fixture.state.accessibility_events_pending(),
        "owed to the tick, not written beside the reply"
    );
    fixture.state.flush_accessibility_events();
    assert_eq!(next(&mut reader), Some(event(true)));
    assert_eq!(next(&mut reader), None, "one baseline");

    fixture.rewrite("[accessibility]\nreduce-transparency = false\n");
    let Response::Reloaded { applied, .. } = fixture.reload() else {
        panic!("the reload applies");
    };
    assert!(
        applied.iter().any(|key| key == field::REDUCE_TRANSPARENCY),
        "{applied:?}"
    );
    fixture.state.flush_accessibility_events();
    assert_eq!(next(&mut reader), Some(event(false)));

    // A reload that changes nothing sends nothing and reports nothing.
    fixture.rewrite("");
    let Response::Reloaded { applied, .. } = fixture.reload() else {
        panic!("the reload applies");
    };
    assert!(
        !applied.iter().any(|key| key == field::REDUCE_TRANSPARENCY),
        "{applied:?}"
    );
    fixture.state.flush_accessibility_events();
    assert_eq!(next(&mut reader), None);
}

#[test]
fn another_kind_never_hears_it() {
    let mut fixture = Fixture::with_config("");
    let mut look = subscriber(&mut fixture, 8, EventKind::Look);
    fixture.rewrite("[accessibility]\nreduce-transparency = true\n");
    fixture.reload();
    assert!(fixture.state.accessibility.reduce_transparency);
    assert!(
        !fixture.state.accessibility_events_pending(),
        "nobody listens: nothing owed"
    );
    fixture.state.flush_accessibility_events();
    assert_eq!(next(&mut look), None);
}

#[test]
fn a_typo_in_the_table_refuses_the_file_like_any_other() {
    let mut fixture = Fixture::with_config("");
    fixture.rewrite("[accessibility]\nreduce-transparancy = true\n");
    assert!(
        matches!(fixture.reload(), Response::Error { .. }),
        "an unknown key is refused"
    );
    assert!(!fixture.state.accessibility.reduce_transparency);
}
