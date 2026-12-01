use super::*;

fn body(frame: &[u8]) -> &[u8] {
    let len = body_len(frame[..HEADER].try_into().expect("a header")).expect("in bounds");
    assert_eq!(
        frame.len(),
        HEADER + len,
        "the header names the body exactly"
    );
    &frame[HEADER..]
}

fn encoded(request: Request<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    encode_request(request, &mut out).expect("encodes");
    out
}

fn json(frame: &[u8]) -> serde_json::Value {
    serde_json::from_slice(body(frame)).expect("valid JSON")
}

#[test]
fn the_header_is_native_endian_and_names_the_body() {
    let frame = encoded(Request::CancelSession);
    let len = u32::from_ne_bytes(frame[..4].try_into().expect("four bytes"));
    assert_eq!(len as usize, frame.len() - 4);
    assert_eq!(body(&frame), br#"{"type":"cancel_session"}"#);
}

#[test]
fn each_request_matches_greetd_ipc_shapes() {
    assert_eq!(
        json(&encoded(Request::CreateSession { username: "alice" })),
        serde_json::json!({"type": "create_session", "username": "alice"})
    );
    assert_eq!(
        json(&encoded(Request::Acknowledge)),
        serde_json::json!({"type": "post_auth_message_response", "response": null})
    );
    let cmd = vec!["/usr/bin/scoot-session".to_owned()];
    let env = vec![
        "XDG_SESSION_TYPE=wayland".to_owned(),
        "XDG_CURRENT_DESKTOP=scoot".to_owned(),
    ];
    assert_eq!(
        json(&encoded(Request::StartSession {
            cmd: &cmd,
            env: &env
        })),
        serde_json::json!({
            "type": "start_session",
            "cmd": ["/usr/bin/scoot-session"],
            "env": ["XDG_SESSION_TYPE=wayland", "XDG_CURRENT_DESKTOP=scoot"],
        })
    );
    assert_eq!(
        json(&encoded(Request::StartSession { cmd: &[], env: &[] })),
        serde_json::json!({"type": "start_session", "cmd": [], "env": []})
    );
}

#[test]
fn escaping_round_trips_every_hard_string() {
    let hard = [
        "",
        "plain",
        "quote\"inside",
        "back\\slash",
        "\\\"",
        "new\nline\r\ttab",
        "\u{0}\u{1}\u{8}\u{b}\u{c}\u{1f}",
        "\u{7f}del",
        "grüße 日本語 🔑",
        "\u{2028}\u{2029}",
        "trailing\\",
    ];
    for text in hard {
        let mut out = Vec::new();
        escape_into(text, &mut out);
        assert_eq!(
            out.len(),
            escaped_len(text.as_bytes()),
            "{text:?}: the length is exact"
        );
        let mut fixed = vec![0u8; out.len()];
        assert_eq!(
            escape_into_slice(text.as_bytes(), &mut fixed),
            Some(out.len())
        );
        assert_eq!(fixed, out, "{text:?}: both escapers agree");
        if !out.is_empty() {
            let mut short = vec![0u8; out.len() - 1];
            assert_eq!(escape_into_slice(text.as_bytes(), &mut short), None);
            assert!(short.iter().all(|&b| b == 0), "nothing written");
        }
        let mut quoted = vec![b'"'];
        quoted.extend_from_slice(&out);
        quoted.push(b'"');
        let back: String = serde_json::from_slice(&quoted).expect("valid JSON string");
        assert_eq!(back, text);
        assert!(
            out.iter().all(|&byte| byte >= 0x20),
            "{text:?}: no raw control byte survives"
        );
    }
}

#[test]
fn escapes_use_the_short_forms_and_lowercase_hex() {
    let mut out = Vec::new();
    escape_into("\"\\\n\r\t\u{8}\u{c}\u{1}\u{1f}", &mut out);
    assert_eq!(out, br#"\"\\\n\r\t\b\f\u0001\u001f"#);
}

#[test]
fn the_username_is_escaped() {
    let frame = encoded(Request::CreateSession {
        username: "a\"b\\c\n",
    });
    assert_eq!(json(&frame)["username"], "a\"b\\c\n");
}

#[test]
fn a_header_past_the_cap_is_refused_before_allocation() {
    assert_eq!(body_len((MAX_FRAME as u32).to_ne_bytes()), Ok(MAX_FRAME));
    assert_eq!(
        body_len((MAX_FRAME as u32 + 1).to_ne_bytes()),
        Err(DecodeError::TooLarge(MAX_FRAME as u32 + 1))
    );
    assert_eq!(
        body_len(u32::MAX.to_ne_bytes()),
        Err(DecodeError::TooLarge(u32::MAX))
    );
    assert_eq!(body_len(0u32.to_ne_bytes()), Ok(0));
}

#[test]
fn an_oversized_request_is_refused() {
    let huge = "x".repeat(MAX_FRAME);
    let mut out = Vec::new();
    assert_eq!(
        encode_request(Request::CreateSession { username: &huge }, &mut out),
        Err(TooLarge)
    );
}

#[test]
fn a_request_exactly_at_the_cap_is_sent() {
    let overhead = br#"{"type":"create_session","username":""}"#.len();
    let name = "x".repeat(MAX_FRAME - overhead);
    let mut out = Vec::new();
    encode_request(Request::CreateSession { username: &name }, &mut out).expect("at the cap");
    assert_eq!(out.len(), HEADER + MAX_FRAME);
    let longer = "x".repeat(MAX_FRAME - overhead + 1);
    assert_eq!(
        encode_request(Request::CreateSession { username: &longer }, &mut out),
        Err(TooLarge)
    );
}

#[test]
fn the_buffer_is_reused_between_requests() {
    let mut out = Vec::with_capacity(256);
    let before = out.as_ptr();
    encode_request(Request::CreateSession { username: "alice" }, &mut out).expect("encodes");
    encode_request(Request::CancelSession, &mut out).expect("encodes");
    assert_eq!(out.as_ptr(), before, "no reallocation for small requests");
    assert_eq!(body(&out), br#"{"type":"cancel_session"}"#);
}

#[test]
fn every_response_decodes() {
    assert_eq!(
        decode_response(br#"{"type":"success"}"#),
        Ok(Response::Success)
    );
    assert_eq!(
        decode_response(
            br#"{"type":"error","error_type":"auth_error","description":"pam_authenticate: AUTH_ERR"}"#
        ),
        Ok(Response::Error {
            error_type: ErrorType::AuthError,
            description: "pam_authenticate: AUTH_ERR".into()
        })
    );
    assert_eq!(
        decode_response(br#"{"type":"error","error_type":"error","description":"x"}"#),
        Ok(Response::Error {
            error_type: ErrorType::Error,
            description: "x".into()
        })
    );
    for (wire, kind) in [
        ("visible", MessageKind::Visible),
        ("secret", MessageKind::Secret),
        ("info", MessageKind::Info),
        ("error", MessageKind::Error),
    ] {
        let text = format!(
            r#"{{"type":"auth_message","auth_message_type":"{wire}","auth_message":"Password: "}}"#
        );
        assert_eq!(
            decode_response(text.as_bytes()),
            Ok(Response::AuthMessage {
                auth_message_type: kind,
                auth_message: "Password: ".into()
            })
        );
    }
}

#[test]
fn unknowns_are_handled_deliberately() {
    // An unknown error type is an error, not a retry.
    assert_eq!(
        decode_response(br#"{"type":"error","error_type":"rate_limited","description":"x"}"#),
        Ok(Response::Error {
            error_type: ErrorType::Unknown,
            description: "x".into()
        })
    );
    // An unknown message kind is kept so the conversation can cancel it.
    assert_eq!(
        decode_response(
            br#"{"type":"auth_message","auth_message_type":"fingerprint","auth_message":"m"}"#
        ),
        Ok(Response::AuthMessage {
            auth_message_type: MessageKind::Unknown,
            auth_message: "m".into()
        })
    );
    // Extra fields are ignored, as greetd's own types do.
    assert_eq!(
        decode_response(br#"{"type":"success","extra":[1,2,3]}"#),
        Ok(Response::Success)
    );
    // An unknown response type cannot be answered: malformed.
    assert!(matches!(
        decode_response(br#"{"type":"reboot"}"#),
        Err(DecodeError::Malformed(_))
    ));
}

#[test]
fn malformed_bodies_are_errors_not_panics() {
    let bad: [&[u8]; 12] = [
        b"",
        b"{",
        b"null",
        b"[]",
        b"{}",
        br#"{"type":1}"#,
        br#"{"type":"error"}"#,
        br#"{"type":"error","error_type":"auth_error"}"#,
        br#"{"type":"auth_message","auth_message_type":"secret"}"#,
        br#"{"type":"success"} trailing"#,
        b"\xff\xfe",
        br#"{"type":"auth_message","auth_message_type":"secret","auth_message":"\ud800"}"#,
    ];
    for body in bad {
        assert!(
            matches!(decode_response(body), Err(DecodeError::Malformed(_))),
            "{body:?}"
        );
    }
}

#[test]
fn a_malformed_frame_never_echoes_its_text() {
    let Err(error) = decode_response(br#"{"type":"hunter2-secret"}"#) else {
        panic!("an unknown type is malformed");
    };
    assert!(!error.to_string().contains("hunter2"), "{error}");
}

#[test]
fn a_body_past_the_cap_is_refused() {
    let big = vec![b' '; MAX_FRAME + 1];
    assert!(matches!(
        decode_response(&big),
        Err(DecodeError::TooLarge(_))
    ));
}
