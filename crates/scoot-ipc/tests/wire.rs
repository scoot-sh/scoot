//! The JSON shapes clients depend on. A change that breaks one of these needs a
//! `PROTOCOL_VERSION` bump.

use scoot_ipc::{
    Action, BindRow, EventKind, Horizontal, KeyboardLayout, LookEntry, OutputAdded, OutputChanged,
    OutputRemoved, OutputRestored, OutputSnapshot, OutputTarget, PROTOCOL_VERSION, PointerButton,
    Rect, ReloadScope, Request, Response, SCREENSHOT_CURSOR_DEFAULT, Screenshot, ShortcutInfo,
    SkippedBind, Toast, ToastPosition, WindowSnapshot, WorkspaceSnapshot, decode, encode,
};
use serde_json::{Value, json};
fn json_of<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

#[test]
fn unit_requests_are_just_a_type() {
    assert_eq!(json_of(&Request::Windows), json!({ "type": "windows" }));
    assert_eq!(json_of(&Request::Reload), json!({ "type": "reload" }));
    assert_eq!(
        decode::<Request>(r#"{"type":"reload"}"#).unwrap(),
        Request::Reload
    );
    assert_eq!(json_of(&Request::Keyboard), json!({ "type": "keyboard" }));
    assert_eq!(
        decode::<Request>(&encode(&Request::Keyboard).unwrap()).unwrap(),
        Request::Keyboard
    );
    assert_eq!(
        json_of(&Request::Subscribe {
            events: vec![EventKind::Output]
        }),
        json!({ "type": "subscribe", "events": ["output"] })
    );
    assert_eq!(
        decode::<Request>(&encode(&Request::Reload).unwrap()).unwrap(),
        Request::Reload
    );
    assert_eq!(
        decode::<Request>(
            &encode(&Request::Subscribe {
                events: vec![EventKind::Output]
            })
            .unwrap()
        )
        .unwrap(),
        Request::Subscribe {
            events: vec![EventKind::Output]
        }
    );
}

#[test]
fn actions_flatten_into_the_request() {
    let request = Request::Action(Action::FocusColumn {
        direction: Horizontal::Left,
    });
    assert_eq!(
        json_of(&request),
        json!({ "type": "action", "action": "focus_column", "direction": "left" })
    );
}

/// The lock action: a bare tag, additive, so the protocol did not move.
#[test]
fn the_lock_action_travels_as_a_bare_tag() {
    let request = Request::Action(Action::Lock);
    assert_eq!(
        json_of(&request),
        json!({ "type": "action", "action": "lock" })
    );
    assert_eq!(
        decode::<Request>(r#"{"type":"action","action":"lock"}"#).unwrap(),
        request
    );
}

#[test]
fn the_indexed_workspace_actions_travel_as_snake_case_with_an_index() {
    // Both directions: the exact JSON shape a client sends, and the decode
    // of that shape back into the same request. Pinning both keeps an
    // additive variant honest about what it actually puts on the wire.
    for (action, tag, index) in [
        (
            Action::FocusWorkspaceIndex { index: 2 },
            "focus_workspace_index",
            2,
        ),
        (
            Action::MoveWindowToWorkspaceIndex { index: 3 },
            "move_window_to_workspace_index",
            3,
        ),
    ] {
        let request = Request::Action(action);
        assert_eq!(
            json_of(&request),
            json!({ "type": "action", "action": tag, "index": index })
        );
        assert_eq!(
            decode::<Request>(&encode(&request).unwrap()).unwrap(),
            request
        );
    }
}

#[test]
fn the_targeted_workspace_switch_travels_as_snake_case_with_output_and_index() {
    // The sibling tag, not an optional field on the focused-output one, so a
    // client that never sends this tag speaks byte-for-byte what it did before.
    let request = Request::Action(Action::FocusOutputWorkspaceIndex {
        output: 2,
        index: 1,
    });
    assert_eq!(
        json_of(&request),
        json!({ "type": "action", "action": "focus_output_workspace_index", "output": 2, "index": 1 })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );
}

#[test]
fn set_column_width_travels_as_snake_case_with_an_index() {
    let request = Request::Action(Action::SetColumnWidth { index: 2 });
    assert_eq!(
        json_of(&request),
        json!({ "type": "action", "action": "set_column_width", "index": 2 })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );
}

#[test]
fn scroll_view_to_column_travels_as_snake_case_with_an_index() {
    let request = Request::Action(Action::ScrollViewToColumn { index: 2 });
    assert_eq!(
        json_of(&request),
        json!({ "type": "action", "action": "scroll_view_to_column", "index": 2 })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );
}

#[test]
fn toggle_fullscreen_travels_as_a_bare_snake_case_tag() {
    let request = Request::Action(Action::ToggleFullscreen);
    assert_eq!(
        json_of(&request),
        json!({ "type": "action", "action": "toggle_fullscreen" })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );
}

#[test]
fn the_floating_actions_travel_as_snake_case() {
    for (request, expected) in [
        (
            Request::Action(Action::ToggleFloating),
            json!({ "type": "action", "action": "toggle_floating" }),
        ),
        (
            Request::Action(Action::SetFloating {
                id: 7,
                floating: false,
            }),
            json!({ "type": "action", "action": "set_floating", "id": 7, "floating": false }),
        ),
        (
            Request::Action(Action::ToggleFloatingFocus),
            json!({ "type": "action", "action": "toggle_floating_focus" }),
        ),
        (
            Request::Action(Action::MoveFloating {
                id: 7,
                x: -30,
                y: 40,
            }),
            json!({ "type": "action", "action": "move_floating", "id": 7, "x": -30, "y": 40 }),
        ),
        (
            Request::Action(Action::ResizeFloating {
                id: 7,
                width: 640,
                height: 480,
            }),
            json!({
                "type": "action", "action": "resize_floating", "id": 7,
                "width": 640, "height": 480
            }),
        ),
    ] {
        assert_eq!(json_of(&request), expected);
        assert_eq!(
            decode::<Request>(&encode(&request).unwrap()).unwrap(),
            request
        );
    }
}

/// A negative size is refused at decode (the fields are unsigned), and so is
/// a position past `i32`: an ordinary decode error the server answers, not a
/// value that could reach the layout.
#[test]
fn floating_geometry_actions_refuse_out_of_range_numbers() {
    for line in [
        r#"{"type":"action","action":"resize_floating","id":7,"width":-1,"height":10}"#,
        r#"{"type":"action","action":"move_floating","id":7,"x":2147483648,"y":0}"#,
        r#"{"type":"action","action":"move_floating","id":7,"x":0}"#,
    ] {
        assert!(decode::<Request>(line).is_err(), "{line}");
    }
}

#[test]
fn set_fullscreen_travels_as_snake_case_with_an_id_and_a_bool() {
    let request = Request::Action(Action::SetFullscreen {
        id: 7,
        fullscreen: true,
    });
    assert_eq!(
        json_of(&request),
        json!({ "type": "action", "action": "set_fullscreen", "id": 7, "fullscreen": true })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );
}

/// `fullscreen` is additive and defaulted like `popup_grab` before it: an
/// older server's snapshot decodes as "not fullscreen", and a new server's
/// carries it and still decodes for an older client (the struct-without-it
/// half is pinned by `a_window_snapshot_carries_its_popup_grab_on_the_wire`).
#[test]
fn a_window_snapshot_carries_fullscreen_and_defaults_it_when_absent() {
    let old: WindowSnapshot = decode(
        r#"{"id":1,"app_id":"mpv","title":"video","output":1,"rect":{"x":0,"y":0,"width":800,"height":600},"visible":true,"focused":true}"#,
    )
    .expect("an older server's window snapshot still decodes");
    assert!(!old.fullscreen);

    let new: WindowSnapshot = decode(
        r#"{"id":1,"app_id":"mpv","title":"video","output":1,"rect":{"x":0,"y":0,"width":800,"height":600},"visible":true,"focused":true,"fullscreen":true}"#,
    )
    .unwrap();
    assert!(new.fullscreen);
    assert_eq!(
        decode::<WindowSnapshot>(&encode(&new).unwrap()).unwrap(),
        new
    );
}

/// `floating` is additive and defaulted the same way: an older server's
/// snapshot decodes as "not floating".
#[test]
fn a_window_snapshot_carries_floating_and_defaults_it_when_absent() {
    let old: WindowSnapshot = decode(
        r#"{"id":1,"app_id":"zenity","title":"Question","output":1,"rect":{"x":0,"y":0,"width":300,"height":200},"visible":true,"focused":true,"fullscreen":false}"#,
    )
    .expect("an older server's window snapshot still decodes");
    assert!(!old.floating);

    let new: WindowSnapshot = decode(
        r#"{"id":1,"app_id":"zenity","title":"Question","output":1,"rect":{"x":0,"y":0,"width":300,"height":200},"visible":true,"focused":true,"fullscreen":false,"floating":true}"#,
    )
    .unwrap();
    assert!(new.floating);
    assert_eq!(
        decode::<WindowSnapshot>(&encode(&new).unwrap()).unwrap(),
        new
    );
}

#[test]
fn the_output_actions_travel_as_snake_case_with_an_output() {
    for (action, tag) in [
        (
            Action::MoveFocusedWindowToOutput { output: 2 },
            "move_focused_window_to_output",
        ),
        (Action::FocusOutput { output: 2 }, "focus_output"),
    ] {
        let request = Request::Action(action);
        assert_eq!(
            json_of(&request),
            json!({ "type": "action", "action": tag, "output": 2 })
        );
        assert_eq!(
            decode::<Request>(&encode(&request).unwrap()).unwrap(),
            request
        );
    }
}

#[test]
fn the_positional_output_actions_travel_as_snake_case_with_an_index() {
    // The position-based halves, so a client can name the second screen without
    // knowing its id.
    for (action, tag) in [
        (
            Action::MoveFocusedWindowToOutputIndex { index: 1 },
            "move_focused_window_to_output_index",
        ),
        (Action::FocusOutputIndex { index: 1 }, "focus_output_index"),
    ] {
        let request = Request::Action(action);
        assert_eq!(
            json_of(&request),
            json!({ "type": "action", "action": tag, "index": 1 })
        );
        assert_eq!(
            decode::<Request>(&encode(&request).unwrap()).unwrap(),
            request
        );
    }
}

#[test]
fn the_relative_output_actions_travel_as_snake_case_with_a_direction() {
    // The stepping halves take a direction, like the column and workspace
    // steppers, so a client can step across screens without knowing any id or
    // position.
    for (action, tag, direction) in [
        (
            Action::FocusOutputDirection {
                direction: Horizontal::Left,
            },
            "focus_output_direction",
            "left",
        ),
        (
            Action::MoveWindowToOutputDirection {
                direction: Horizontal::Right,
            },
            "move_window_to_output_direction",
            "right",
        ),
    ] {
        let request = Request::Action(action);
        assert_eq!(
            json_of(&request),
            json!({ "type": "action", "action": tag, "direction": direction })
        );
        assert_eq!(
            decode::<Request>(&encode(&request).unwrap()).unwrap(),
            request
        );
    }
}

#[test]
fn unknown_action_tags_are_rejected_like_unknown_request_types() {
    // The no-`PROTOCOL_VERSION`-bump half of the argument: a new action tag
    // is nested inside `Request::Action`, so an older server's decode of the
    // whole request fails exactly the way an unknown `Request` tag does --
    // answered with an ordinary `Error` while the server keeps serving (see
    // the crate's `PROTOCOL_VERSION` doc), never a kill and never a silent
    // misroute. An older client never sends a tag it doesn't know, so the
    // other direction needs nothing.
    assert!(
        decode::<Request>(r#"{"type":"action","action":"hypothetical_future_action"}"#).is_err()
    );
}

#[test]
fn key_combos_travel_as_strings() {
    let request = Request::Key {
        keys: "ctrl+shift+t".parse().unwrap(),
    };
    assert_eq!(
        json_of(&request),
        json!({ "type": "key", "keys": "ctrl+shift+t" })
    );
}

#[test]
fn click_defaults_to_the_left_button() {
    let request: Request = decode(r#"{"type":"click","x":10,"y":20}"#).unwrap();
    assert_eq!(
        request,
        Request::Click {
            x: 10.0,
            y: 20.0,
            button: PointerButton::Left
        }
    );
}

#[test]
fn a_screenshot_request_without_cursor_is_the_old_shape_exactly() {
    // The field is additive: a client that never names it sends -- and a
    // server decodes -- byte-for-byte what it did before the field existed.
    let old = Request::Screenshot {
        output: None,
        cursor: None,
    };
    assert_eq!(json_of(&old), json!({ "type": "screenshot" }));
    assert_eq!(
        decode::<Request>(r#"{"type":"screenshot","output":2}"#).unwrap(),
        Request::Screenshot {
            output: Some(2),
            cursor: None,
        }
    );
}

#[test]
fn a_screenshot_request_names_its_cursor_when_it_says() {
    let request = Request::Screenshot {
        output: None,
        cursor: Some(false),
    };
    assert_eq!(
        json_of(&request),
        json!({ "type": "screenshot", "cursor": false })
    );
    assert_eq!(
        decode::<Request>(r#"{"type":"screenshot","cursor":true}"#).unwrap(),
        Request::Screenshot {
            output: None,
            cursor: Some(true),
        }
    );
}

#[test]
fn the_screenshot_cursor_default_is_drawn_in() {
    // The documented default (`site/src/content/docs/msg/index.md`): an agent that does not ask
    // sees the pointer, on every backend.
    const { assert!(SCREENSHOT_CURSOR_DEFAULT) };
}

#[test]
fn screenshots_carry_png_bytes_as_base64() {
    let response = Response::Screenshot(Screenshot {
        width: 2,
        height: 1,
        png: vec![0x89, b'P', b'N', b'G'],
    });
    assert_eq!(
        json_of(&response),
        json!({ "type": "screenshot", "width": 2, "height": 1, "png": "iVBORw==" })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

#[test]
fn warnings_carry_a_message_and_round_trip() {
    let response = Response::Warning {
        message: "switched away from this session over IPC".into(),
    };
    assert_eq!(
        json_of(&response),
        json!({
            "type": "warning",
            "message": "switched away from this session over IPC",
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

#[test]
fn a_reload_report_round_trips_with_both_lists() {
    let response = Response::Reloaded {
        applied: vec!["layout.gap".into(), "binds".into()],
        refused: vec!["output.scale".into()],
        shadowed: Vec::new(),
        invalid: Vec::new(),
        scope: None,
        fade: None,
    };
    assert_eq!(
        json_of(&response),
        json!({
            "type": "reloaded",
            "applied": ["layout.gap", "binds"],
            "refused": ["output.scale"],
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// The Phase 4-6 record: the refusal *strings* moved (restart wording, the
/// autostart spawn delta) while the reply *shape* did not -- so this still
/// decodes as the same two string lists. (The protocol is at 10 now for the
/// lock query and event, the binds query, and the output-added event, below;
/// these strings are still payload, not wire.)
/// Strings are payload, not wire format: an older client parses this reply
/// exactly as it parsed the old strings.
#[test]
fn reworded_reload_refusals_are_payload_not_wire_format() {
    assert_eq!(
        PROTOCOL_VERSION, 18,
        "the look IPC moved the protocol 11 → 12 (and the global shortcuts 12 → 13, the strip event 13 → 14, the columns' app_id 14 → 15, the switcher 15 → 16, the accessibility event 16 → 17, the toast event 17 → 18)"
    );
    let response = Response::Reloaded {
        applied: vec!["autostart.commands".into()],
        refused: vec![
            "tty.gpu (takes effect on restart: the session already drives its device)".into(),
            "renderer.backend (takes effect on restart: the live renderer holds client textures)"
                .into(),
            "autostart.commands (Quit is not a spawn entry; only new spawn entries run on reload)"
                .into(),
        ],
        shadowed: Vec::new(),
        invalid: Vec::new(),
        scope: None,
        fade: None,
    };
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

#[test]
fn every_request_round_trips_on_one_line() {
    let requests = [
        Request::Version,
        Request::Outputs,
        Request::Windows,
        Request::Reload,
        Request::ReloadLook,
        Request::Action(Action::Spawn {
            command: vec!["foot".into()],
        }),
        Request::Screenshot {
            output: Some(1),
            cursor: None,
        },
        Request::Screenshot {
            output: None,
            cursor: None,
        },
        Request::Screenshot {
            output: None,
            cursor: Some(false),
        },
        Request::Screenshot {
            output: Some(2),
            cursor: Some(true),
        },
        Request::PointerMove { x: 1.5, y: 2.0 },
        Request::PointerButton {
            button: PointerButton::Right,
            pressed: true,
        },
        Request::Click {
            x: 3.0,
            y: 4.0,
            button: PointerButton::Middle,
        },
        Request::Scroll { dx: 0.0, dy: -15.0 },
        Request::Key {
            keys: "Return".parse().unwrap(),
        },
        Request::Type {
            text: "hello\nworld".into(),
        },
        Request::WaitIdle {
            quiet_ms: 200,
            timeout_ms: 5000,
        },
        Request::Subscribe {
            events: vec![EventKind::Output],
        },
        Request::Subscribe {
            events: vec![EventKind::Output, EventKind::Keyboard],
        },
        Request::Subscribe {
            events: vec![EventKind::Lock],
        },
        Request::Subscribe {
            events: vec![EventKind::Look],
        },
        Request::Keyboard,
        Request::Locked,
        Request::OutputScale {
            output: OutputTarget::Id(2),
            scale: Some(2.0),
        },
        Request::OutputScale {
            output: OutputTarget::Name("DP-1".into()),
            scale: None,
        },
        Request::ShortcutRegister {
            app_id: "org.obs-studio".into(),
            shortcut_id: "toggle-record".into(),
            preferred_trigger: Some("super+ctrl+r".into()),
            description: Some("toggle recording".into()),
        },
        Request::ShortcutUnregister {
            app_id: "org.obs-studio".into(),
            shortcut_id: "toggle-record".into(),
        },
        Request::Shortcuts,
        Request::ShortcutBind {
            app_id: "org.obs-studio".into(),
            shortcut_id: "toggle-record".into(),
            combo: Some("super+ctrl+r".parse().unwrap()),
        },
        Request::ShortcutBind {
            app_id: "org.obs-studio".into(),
            shortcut_id: "toggle-record".into(),
            combo: None,
        },
        Request::Subscribe {
            events: vec![EventKind::GlobalShortcut],
        },
    ];
    for request in requests {
        let line = encode(&request).unwrap();
        assert!(
            line.ends_with('\n') && !line.trim_end().contains('\n'),
            "{line}"
        );
        assert_eq!(decode::<Request>(&line).unwrap(), request);
    }
}

#[test]
fn unknown_request_types_are_rejected() {
    assert!(decode::<Request>(r#"{"type":"format_disk"}"#).is_err());
}

/// `scale` is additive and defaulted: an older server that predates the field
/// must still decode, as scale 1.0 -- the only scale such a server ran at.
/// This is what lets the field ship without a `PROTOCOL_VERSION` bump (see
/// the crate's `PROTOCOL_VERSION` doc for the "breaks existing clients" bar).
#[test]
fn an_output_snapshot_defaults_a_missing_scale_to_one() {
    let decoded: OutputSnapshot =
        decode(r#"{"id":1,"name":"headless","rect":{"x":0,"y":0,"width":800,"height":600}}"#)
            .expect("an older server's output snapshot still decodes");
    assert_eq!(decoded.scale, 1.0);
    assert_eq!(
        decoded.rect,
        Rect {
            x: 0,
            y: 0,
            width: 800,
            height: 600
        }
    );
}

#[test]
fn an_output_snapshot_carries_its_scale_on_the_wire() {
    let snapshot = OutputSnapshot {
        id: 1,
        name: "headless".into(),
        rect: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1200,
        },
        scale: 1.5,
        usable: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1200,
        },
        powered: true,
        live: true,
        gap: None,
    };
    assert_eq!(
        json_of(&snapshot),
        json!({
            "id": 1,
            "name": "headless",
            "rect": { "x": 0, "y": 0, "width": 1920, "height": 1200 },
            "scale": 1.5,
            "usable": { "x": 0, "y": 0, "width": 1920, "height": 1200 },
            "powered": true,
            "live": true,
        })
    );
    assert_eq!(
        decode::<OutputSnapshot>(&encode(&snapshot).unwrap()).unwrap(),
        snapshot
    );
}

#[test]
fn an_output_snapshot_carries_its_usable_rect_on_the_wire() {
    let snapshot = OutputSnapshot {
        id: 1,
        name: "headless".into(),
        rect: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1200,
        },
        scale: 1.0,
        usable: Rect {
            x: 0,
            y: 30,
            width: 1920,
            height: 1170,
        },
        powered: true,
        live: true,
        gap: None,
    };
    assert_eq!(
        json_of(&snapshot),
        json!({
            "id": 1,
            "name": "headless",
            "rect": { "x": 0, "y": 0, "width": 1920, "height": 1200 },
            "scale": 1.0,
            "usable": { "x": 0, "y": 30, "width": 1920, "height": 1170 },
            "powered": true,
            "live": true,
        })
    );
}

/// The layout gap rides the snapshot when the server knows it, and an
/// older server's reply (no `gap`) decodes to `None`, so a client can
/// tell "predates the field" from a real 0 (no gaps).
#[test]
fn an_output_snapshot_carries_the_layout_gap() {
    let snapshot = OutputSnapshot {
        id: 1,
        name: "headless".into(),
        rect: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1200,
        },
        scale: 1.0,
        usable: Rect {
            x: 0,
            y: 30,
            width: 1920,
            height: 1170,
        },
        powered: true,
        live: true,
        gap: Some(0),
    };
    assert_eq!(json_of(&snapshot)["gap"], json!(0));
    assert_eq!(
        decode::<OutputSnapshot>(&encode(&snapshot).unwrap()).unwrap(),
        snapshot
    );
    let older: OutputSnapshot =
        decode(r#"{"id":1,"name":"headless","rect":{"x":0,"y":0,"width":1920,"height":1200}}"#)
            .unwrap();
    assert_eq!(older.gap, None);
}

/// An older server's reply -- no `usable`, no `scale` -- still decodes:
/// `usable` falls back to the all-zero sentinel (never a real area, so a
/// client can tell "predates the field" apart from a value), exactly the
/// contract that keeps this off the `PROTOCOL_VERSION`-bump list.
#[test]
fn an_output_snapshot_from_before_usable_still_decodes() {
    let snapshot: OutputSnapshot =
        decode(r#"{"id":1,"name":"headless","rect":{"x":0,"y":0,"width":1920,"height":1200}}"#)
            .unwrap();
    assert_eq!(snapshot.scale, 1.0);
    assert_eq!(
        snapshot.usable,
        Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0
        }
    );
}

/// `powered` is additive and defaulted like `scale` before it: an older
/// server's output snapshot still decodes (as "on" -- such a server could
/// never power a screen off), and a powered-off snapshot still decodes for
/// an older client (serde ignores the unknown field) -- which is what keeps
/// the field off the `PROTOCOL_VERSION`-bump list.
#[test]
fn an_output_snapshot_from_before_powered_still_decodes() {
    let snapshot: OutputSnapshot =
        decode(r#"{"id":1,"name":"headless","rect":{"x":0,"y":0,"width":1920,"height":1200}}"#)
            .unwrap();
    assert!(snapshot.powered);

    #[derive(serde::Deserialize, PartialEq, Debug)]
    struct OldSnapshot {
        id: u64,
    }
    let raw = r#"{"id":1,"name":"headless","powered":false}"#;
    let old: OldSnapshot = decode(raw).unwrap();
    assert_eq!(old, OldSnapshot { id: 1 });
}

/// `live` is additive and defaulted like `powered` before it: an older
/// server's output snapshot still decodes (as "driven" -- such a server
/// always drove what it reported), and a master-less snapshot still decodes
/// for an older client (serde ignores the unknown field) -- which is what
/// keeps the field off the `PROTOCOL_VERSION`-bump list.
#[test]
fn an_output_snapshot_from_before_live_still_decodes() {
    let snapshot: OutputSnapshot =
        decode(r#"{"id":1,"name":"headless","rect":{"x":0,"y":0,"width":1920,"height":1200}}"#)
            .unwrap();
    assert!(snapshot.live);

    #[derive(serde::Deserialize, PartialEq, Debug)]
    struct OldSnapshot {
        id: u64,
    }
    let raw = r#"{"id":1,"name":"headless","live":false}"#;
    let old: OldSnapshot = decode(raw).unwrap();
    assert_eq!(old, OldSnapshot { id: 1 });
}

#[test]
fn a_master_less_output_snapshot_carries_live_false_on_the_wire() {
    let snapshot: OutputSnapshot = decode(
        r#"{"id":1,"name":"DP-1","rect":{"x":0,"y":0,"width":1920,"height":1080},"live":false}"#,
    )
    .unwrap();
    assert!(!snapshot.live);
}

#[test]
fn an_output_power_request_round_trips() {
    let request = Request::OutputPower {
        output: Some(2),
        powered: false,
    };
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );
    // `all` omits the field, like `screenshot`'s omitted output.
    let request = Request::OutputPower {
        output: None,
        powered: true,
    };
    assert_eq!(
        json_of(&request),
        json!({"type":"output_power","powered":true})
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );
}

/// `output-scale` names its output by id or by connector name: a number on
/// the wire is the id, a string is the name. `scale` is a number to set,
/// or `null` to drop the live scale back to the config file's. An older
/// server meets any of these with an ordinary `Error` (unknown tag), like
/// any new request -- which, with the existing `Ok` reply, is why this
/// ships without a `PROTOCOL_VERSION` bump.
#[test]
fn an_output_scale_request_round_trips_by_id_or_name() {
    for (request, wire) in [
        (
            Request::OutputScale {
                output: OutputTarget::Id(2),
                scale: Some(2.0),
            },
            json!({"type":"output_scale","output":2,"scale":2.0}),
        ),
        (
            Request::OutputScale {
                output: OutputTarget::Name("DP-1".into()),
                scale: Some(1.5),
            },
            json!({"type":"output_scale","output":"DP-1","scale":1.5}),
        ),
        (
            Request::OutputScale {
                output: OutputTarget::Name("DP-1".into()),
                scale: None,
            },
            json!({"type":"output_scale","output":"DP-1","scale":null}),
        ),
    ] {
        assert_eq!(json_of(&request), wire);
        assert_eq!(
            decode::<Request>(&encode(&request).unwrap()).unwrap(),
            request
        );
    }
    // An integer scale is a scale, as JSON writes it.
    assert_eq!(
        decode::<Request>(r#"{"type":"output_scale","output":1,"scale":2}"#).unwrap(),
        Request::OutputScale {
            output: OutputTarget::Id(1),
            scale: Some(2.0),
        }
    );
}

/// A missing `scale` is refused, not read as `null`: serde's derive would
/// otherwise default a missing `Option` to `None`, turning a client's
/// forgotten field into a silent reset. Likewise an output that is
/// neither an id nor a name (a negative or fractional number, a bool) is
/// a decode error the server answers with an `Error`, never a guess.
#[test]
fn an_output_scale_request_without_a_scale_or_with_a_bad_target_is_refused() {
    for line in [
        r#"{"type":"output_scale","output":"DP-1"}"#,
        r#"{"type":"output_scale","scale":2.0}"#,
        r#"{"type":"output_scale","output":-1,"scale":2.0}"#,
        r#"{"type":"output_scale","output":1.5,"scale":2.0}"#,
        r#"{"type":"output_scale","output":true,"scale":2.0}"#,
        r#"{"type":"output_scale","output":1,"scale":"2"}"#,
    ] {
        assert!(decode::<Request>(line).is_err(), "{line} must not decode");
    }
}

/// Same contract for the lock flag: `{"type":"ok"}` from an older server
/// decodes with `locked: false`, and a new server's reply still decodes
/// for an older client (serde ignores the unknown field -- asserted here
/// by decoding with a struct that lacks it, the way an old client would).
#[test]
fn an_ok_from_before_locked_still_decodes() {
    let response: Response = decode(r#"{"type":"ok"}"#).unwrap();
    assert_eq!(response, Response::Ok { locked: false });

    #[derive(serde::Deserialize, PartialEq, Debug)]
    #[serde(tag = "type", rename_all = "snake_case")]
    enum OldResponse {
        Ok,
    }
    let old: OldResponse = decode(r#"{"type":"ok","locked":true}"#).unwrap();
    assert_eq!(old, OldResponse::Ok);
}

/// `popup_grab` is additive and defaulted like `icon` before it: an older
/// server's window snapshot still decodes (as "no grab"), and a new server's
/// reply still decodes for an older client -- which is what keeps the field
/// off the `PROTOCOL_VERSION`-bump list.
#[test]
fn a_window_snapshot_from_before_popup_grab_still_decodes() {
    let snapshot: WindowSnapshot = decode(
        r#"{"id":1,"app_id":"foot","title":"zsh","output":1,"rect":{"x":0,"y":0,"width":800,"height":600},"visible":true,"focused":true}"#,
    )
    .expect("an older server's window snapshot still decodes");
    assert!(!snapshot.popup_grab);
}

#[test]
fn a_window_snapshot_from_before_maximized_still_decodes() {
    // `maximized` is additive and defaulted like `fullscreen` before it: an
    // older server's window snapshot still decodes (as "not maximized"),
    // which is what keeps the field off the `PROTOCOL_VERSION`-bump list.
    let snapshot: WindowSnapshot = decode(
        r#"{"id":1,"app_id":"foot","title":"zsh","output":1,"rect":{"x":0,"y":0,"width":800,"height":600},"visible":true,"focused":true,"fullscreen":false}"#,
    )
    .expect("an older server's window snapshot still decodes");
    assert!(!snapshot.maximized);
}

#[test]
fn a_window_snapshot_carries_its_popup_grab_on_the_wire() {
    let snapshot = WindowSnapshot {
        id: 1,
        app_id: "foot".into(),
        title: "zsh".into(),
        icon: None,
        pid: None,
        output: 1,
        workspace: 0,
        adopted: false,
        origin: None,
        rect: Rect {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        },
        visible: true,
        focused: false,
        popup_grab: true,
        fullscreen: false,
        maximized: false,
        floating: true,
        recent: None,
    };
    assert_eq!(
        json_of(&snapshot),
        json!({
            "id": 1,
            "app_id": "foot",
            "title": "zsh",
            "icon": null,
            "output": 1,
            "workspace": 0,
            "adopted": false,
            "origin": null,
            "rect": { "x": 0, "y": 0, "width": 800, "height": 600 },
            "visible": true,
            "focused": false,
            "popup_grab": true,
            "fullscreen": false,
            "maximized": false,
            "floating": true,
        })
    );
    assert_eq!(
        decode::<WindowSnapshot>(&encode(&snapshot).unwrap()).unwrap(),
        snapshot
    );

    // ...and an older client, decoding with a struct that lacks the field,
    // ignores it rather than failing.
    #[derive(serde::Deserialize, PartialEq, Debug)]
    struct OldWindowSnapshot {
        id: u64,
        focused: bool,
    }
    let old: OldWindowSnapshot = decode(&encode(&snapshot).unwrap()).unwrap();
    assert_eq!(
        old,
        OldWindowSnapshot {
            id: 1,
            focused: false,
        }
    );
}

/// `pid` is additive and defaulted: an older server's snapshot decodes as
/// `None`, a known pid rides the wire, and an unknown one is left out of
/// the JSON entirely (so a snapshot without one encodes as it always did).
#[test]
fn a_window_snapshot_carries_its_pid_when_known() {
    let old: WindowSnapshot = decode(
        r#"{"id":1,"app_id":"foot","title":"zsh","output":1,"rect":{"x":0,"y":0,"width":800,"height":600},"visible":true,"focused":true}"#,
    )
    .unwrap();
    assert_eq!(old.pid, None);
    assert!(!encode(&old).unwrap().contains("pid"));
    let new: WindowSnapshot = decode(
        r#"{"id":1,"app_id":"foot","title":"zsh","pid":4242,"output":1,"rect":{"x":0,"y":0,"width":800,"height":600},"visible":true,"focused":true}"#,
    )
    .unwrap();
    assert_eq!(new.pid, Some(4242));
    assert_eq!(
        decode::<WindowSnapshot>(&encode(&new).unwrap()).unwrap(),
        new
    );
}

/// `workspace`, `adopted` and `origin` are additive and defaulted like
/// `floating` before them: an older server's snapshot still decodes (as
/// "first workspace, not adopted, no origin"), and a new server's carries
/// them.
#[test]
fn a_window_snapshot_carries_its_workspace_and_adoption_on_the_wire() {
    let old: WindowSnapshot = decode(
        r#"{"id":1,"app_id":"foot","title":"zsh","output":1,"rect":{"x":0,"y":0,"width":800,"height":600},"visible":true,"focused":true}"#,
    )
    .expect("an older server's window snapshot still decodes");
    assert_eq!(old.workspace, 0);
    assert!(!old.adopted);
    assert_eq!(old.origin, None);

    let new: WindowSnapshot = decode(
        r#"{"id":1,"app_id":"foot","title":"zsh","output":1,"workspace":2,"adopted":true,"origin":"DP-1","rect":{"x":0,"y":0,"width":800,"height":600},"visible":false,"focused":false}"#,
    )
    .unwrap();
    assert_eq!(new.workspace, 2);
    assert!(new.adopted);
    assert_eq!(new.origin.as_deref(), Some("DP-1"));
    assert_eq!(
        decode::<WindowSnapshot>(&encode(&new).unwrap()).unwrap(),
        new
    );
}

/// The subscription handshake: the request names kinds, the reply echoes
/// them, and both travel as snake_case tags.
#[test]
fn a_subscribe_names_its_kinds_and_the_reply_echoes_them() {
    let request = Request::Subscribe {
        events: vec![EventKind::Output],
    };
    assert_eq!(
        json_of(&request),
        json!({ "type": "subscribe", "events": ["output"] })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );

    let response = Response::Subscribed {
        events: vec![EventKind::Output],
    };
    assert_eq!(
        json_of(&response),
        json!({ "type": "subscribed", "events": ["output"] })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// A keyboard subscription names its kind the same way, and the reply
/// echoes it back.
#[test]
fn a_keyboard_subscribe_names_its_kind_and_the_reply_echoes_it() {
    let request = Request::Subscribe {
        events: vec![EventKind::Keyboard],
    };
    assert_eq!(
        json_of(&request),
        json!({ "type": "subscribe", "events": ["keyboard"] })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );

    let response = Response::Subscribed {
        events: vec![EventKind::Keyboard],
    };
    assert_eq!(
        json_of(&response),
        json!({ "type": "subscribed", "events": ["keyboard"] })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// The keyboard query's reply and the layout-changed event share one
/// payload: the active group's index and the keymap's name for it.
#[test]
fn a_keyboard_layout_round_trips_as_query_and_event() {
    let layout = KeyboardLayout {
        name: "Russian".into(),
        index: 1,
    };
    let response = Response::Keyboard(layout.clone());
    assert_eq!(
        json_of(&response),
        json!({ "type": "keyboard", "name": "Russian", "index": 1 })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );

    let response = Response::KeyboardChanged(layout);
    assert_eq!(
        json_of(&response),
        json!({ "type": "keyboard_changed", "name": "Russian", "index": 1 })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// An unknown event kind is rejected like an unknown request type: a decode
/// error the server answers with an ordinary `Error` while it keeps
/// serving -- never a kill, never a silent misroute. This is the
/// adversarial half of the subscription contract: a client naming a kind
/// from the future meets an error, and an older server meets a newer
/// subscriber the same way.
#[test]
fn unknown_event_kinds_are_rejected_like_unknown_request_types() {
    assert!(
        decode::<Request>(r#"{"type":"subscribe","events":["hypothetical_future_kind"]}"#).is_err()
    );
    assert!(
        decode::<Request>(r#"{"type":"subscribe","events":["output","hypothetical_future_kind"]}"#)
            .is_err()
    );
    assert_eq!(
        decode::<Request>(r#"{"type":"subscribe","events":["output"]}"#).unwrap(),
        Request::Subscribe {
            events: vec![EventKind::Output]
        }
    );
    assert_eq!(
        decode::<Request>(r#"{"type":"subscribe","events":["keyboard"]}"#).unwrap(),
        Request::Subscribe {
            events: vec![EventKind::Keyboard]
        }
    );
    assert_eq!(
        decode::<Request>(r#"{"type":"subscribe","events":["workspace"]}"#).unwrap(),
        Request::Subscribe {
            events: vec![EventKind::Workspace]
        }
    );
}

/// The removal payload on the wire: the adopter, the adopted range, and the
/// adopter's previous and new active workspace, in the 0-based indices IPC
/// speaks, with the origin connector name.
#[test]
fn an_output_removed_event_round_trips_with_the_adoption() {
    let event = OutputRemoved {
        output: 2,
        name: "DP-1".into(),
        adopter: Some(1),
        adopted_start: 2,
        adopted_count: 2,
        adopter_prev_active: Some(0),
        adopter_active: Some(2),
        origin: Some("DP-1".into()),
    };
    let response = Response::OutputRemoved(event.clone());
    assert_eq!(
        json_of(&response),
        json!({
            "type": "output_removed",
            "output": 2,
            "name": "DP-1",
            "adopter": 1,
            "adopted_start": 2,
            "adopted_count": 2,
            "adopter_prev_active": 0,
            "adopter_active": 2,
            "origin": "DP-1",
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
    assert_eq!(event.origin.as_deref(), Some("DP-1"));
}

/// The restore payload: the same adoption record the removal filed, plus
/// how many still-open windows actually moved back.
#[test]
fn an_output_restored_event_round_trips_with_what_moved() {
    let response = Response::OutputRestored(OutputRestored {
        output: 3,
        name: "DP-1".into(),
        adopter: Some(1),
        adopted_start: 2,
        adopted_count: 2,
        adopter_prev_active: Some(2),
        adopter_active: Some(0),
        origin: Some("DP-1".into()),
        moved: 3,
    });
    assert_eq!(
        json_of(&response),
        json!({
            "type": "output_restored",
            "output": 3,
            "name": "DP-1",
            "adopter": 1,
            "adopted_start": 2,
            "adopted_count": 2,
            "adopter_prev_active": 2,
            "adopter_active": 0,
            "origin": "DP-1",
            "moved": 3,
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// The changed-mode payload: the same connector at a new framebuffer size,
/// with the scale it keeps running at.
#[test]
fn an_output_changed_event_round_trips_with_the_new_mode() {
    let response = Response::OutputChanged(OutputChanged {
        output: 1,
        name: "DP-1".into(),
        width: 2952,
        height: 1660,
        scale: 1.5,
    });
    assert_eq!(
        json_of(&response),
        json!({
            "type": "output_changed",
            "output": 1,
            "name": "DP-1",
            "width": 2952,
            "height": 1660,
            "scale": 1.5,
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// The added payload: the new output's id and connector name, with the size
/// and scale it came up at -- the same fields as `output_changed`. A new
/// tag on the `output` kind, so it moved the protocol 9 → 10: an older
/// subscriber handed one fails its decode, which is the break the bump
/// announces.
#[test]
fn an_output_added_event_round_trips_and_moved_the_protocol() {
    assert_eq!(
        PROTOCOL_VERSION, 18,
        "the output-added event moved the protocol 9 → 10 (and the look-layer event 10 → 11, the look IPC 11 → 12, the global shortcuts 12 → 13, the strip event 13 → 14, the columns' app_id 14 → 15, the switcher 15 → 16, the accessibility event 16 → 17, the toast event 17 → 18)"
    );
    let response = Response::OutputAdded(OutputAdded {
        output: 3,
        name: "DP-1".into(),
        width: 3840,
        height: 2160,
        scale: 1.5,
    });
    assert_eq!(
        json_of(&response),
        json!({
            "type": "output_added",
            "output": 3,
            "name": "DP-1",
            "width": 3840,
            "height": 2160,
            "scale": 1.5,
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// A removal with no adopter and a restore against a gone one still have a
/// shape: explicit nulls, not missing fields. New variants, new clients --
/// nothing here decodes asymmetrically against an older server, because an
/// older server never sends them.
#[test]
fn adoption_events_name_a_missing_adopter_explicitly() {
    let removed: Response = decode(
        r#"{"type":"output_removed","output":2,"name":"DP-1","adopter":null,"adopted_start":0,"adopted_count":0,"adopter_prev_active":null,"adopter_active":null,"origin":null}"#,
    )
    .unwrap();
    assert_eq!(
        removed,
        Response::OutputRemoved(OutputRemoved {
            output: 2,
            name: "DP-1".into(),
            adopter: None,
            adopted_start: 0,
            adopted_count: 0,
            adopter_prev_active: None,
            adopter_active: None,
            origin: None,
        })
    );
}

/// A workspace subscription names its kind the same way, and the reply
/// echoes it back.
#[test]
fn a_workspace_subscribe_names_its_kind_and_the_reply_echoes_it() {
    let request = Request::Subscribe {
        events: vec![EventKind::Workspace],
    };
    assert_eq!(
        json_of(&request),
        json!({ "type": "subscribe", "events": ["workspace"] })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );

    let response = Response::Subscribed {
        events: vec![EventKind::Workspace],
    };
    assert_eq!(
        json_of(&response),
        json!({ "type": "subscribed", "events": ["workspace"] })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// The occupancy payload on the wire: one output's full snapshot -- its id
/// and connector name, its active workspace, and one window count per
/// workspace in the 0-based numbering `windows` speaks. Counts, not a
/// plain occupied flag: a bar derives the flag, while an agent reads how
/// many windows each workspace holds.
#[test]
fn a_workspace_snapshot_event_round_trips_with_counts() {
    let response = Response::Workspaces(WorkspaceSnapshot {
        output: 1,
        name: "DP-1".into(),
        active: 0,
        counts: vec![2, 0, 1],
    });
    assert_eq!(
        json_of(&response),
        json!({
            "type": "workspaces",
            "output": 1,
            "name": "DP-1",
            "active": 0,
            "counts": [2, 0, 1],
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// The side-effect-free lock probe on the wire: a bare `locked` request,
/// answered with a `locked` reply carrying the live state.
#[test]
fn a_locked_query_round_trips_with_the_live_state() {
    let request = Request::Locked;
    assert_eq!(json_of(&request), json!({ "type": "locked" }));
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );

    for locked in [false, true] {
        let response = Response::Locked { locked };
        assert_eq!(
            json_of(&response),
            json!({ "type": "locked", "locked": locked })
        );
        assert_eq!(
            decode::<Response>(&encode(&response).unwrap()).unwrap(),
            response
        );
    }
}

/// The live keymap on the wire: a bare `binds` request, answered with the
/// effective rows plus the skipped config binds, each with its reason.
#[test]
fn a_binds_query_round_trips_rows_and_skipped() {
    assert_eq!(
        PROTOCOL_VERSION, 18,
        "the binds reply moved the protocol 8 → 9 (and the output-added event 9 → 10, the look-layer event 10 → 11, the look IPC 11 → 12, the global shortcuts 12 → 13, the strip event 13 → 14, the columns' app_id 14 → 15, the switcher 15 → 16, the accessibility event 16 → 17, the toast event 17 → 18)"
    );
    let request = Request::Binds;
    assert_eq!(json_of(&request), json!({ "type": "binds" }));
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );

    let response = Response::Binds {
        bindings: vec![
            BindRow {
                combo: "super+h".into(),
                action: "focus-column left".into(),
                source: "default".into(),
                repeat: false,
                allow_when_locked: false,
            },
            BindRow {
                combo: "super+m".into(),
                action: "close".into(),
                source: "config (replaces default: toggle-maximize)".into(),
                repeat: false,
                allow_when_locked: false,
            },
            BindRow {
                combo: "super+q".into(),
                action: "close".into(),
                source: "config (unbinds default: close)".into(),
                repeat: false,
                allow_when_locked: false,
            },
        ],
        skipped: vec![SkippedBind {
            bind: "super+notakey".into(),
            value: "\"close\"".into(),
            reason: "unknown key `notakey`".into(),
        }],
    };
    assert_eq!(
        json_of(&response),
        json!({
            "type": "binds",
            "bindings": [
                {
                    "combo": "super+h",
                    "action": "focus-column left",
                    "source": "default",
                    "repeat": false,
                    "allow_when_locked": false
                },
                {
                    "combo": "super+m",
                    "action": "close",
                    "source": "config (replaces default: toggle-maximize)",
                    "repeat": false,
                    "allow_when_locked": false
                },
                {
                    "combo": "super+q",
                    "action": "close",
                    "source": "config (unbinds default: close)",
                    "repeat": false,
                    "allow_when_locked": false
                }
            ],
            "skipped": [
                {
                    "bind": "super+notakey",
                    "value": "\"close\"",
                    "reason": "unknown key `notakey`"
                }
            ]
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// A lock subscription names its kind the same way, and the reply echoes
/// it back -- the same shape the workspace subscription pins above.
#[test]
fn a_lock_subscribe_names_its_kind_and_the_reply_echoes_it() {
    let request = Request::Subscribe {
        events: vec![EventKind::Lock],
    };
    assert_eq!(
        json_of(&request),
        json!({ "type": "subscribe", "events": ["lock"] })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );

    let response = Response::Subscribed {
        events: vec![EventKind::Lock],
    };
    assert_eq!(
        json_of(&response),
        json!({ "type": "subscribed", "events": ["lock"] })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// The lock/unlock event on the wire: one flag, both transitions.
#[test]
fn a_lock_changed_event_round_trips_for_both_transitions() {
    for locked in [true, false] {
        let response = Response::LockChanged { locked };
        assert_eq!(
            json_of(&response),
            json!({ "type": "lock_changed", "locked": locked })
        );
        assert_eq!(
            decode::<Response>(&encode(&response).unwrap()).unwrap(),
            response
        );
    }
}

/// The look-layer event on the wire: the rendered look's name (absent when
/// the layer went away) and its hash from `render.json`. A new tag, so it
/// moved the protocol 10 → 11: an older subscriber handed one fails its
/// decode, which is the break the bump announces.
#[test]
fn a_look_changed_event_round_trips_and_moved_the_protocol() {
    assert_eq!(
        PROTOCOL_VERSION, 18,
        "the look-layer event moved the protocol 10 → 11 (and the look IPC 11 → 12, the global shortcuts 12 → 13, the strip event 13 → 14, the columns' app_id 14 → 15, the switcher 15 → 16, the accessibility event 16 → 17, the toast event 17 → 18)"
    );
    let request = Request::Subscribe {
        events: vec![EventKind::Look],
    };
    assert_eq!(
        json_of(&request),
        json!({ "type": "subscribe", "events": ["look"] })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );

    let response = Response::LookChanged {
        name: Some("moonrise".into()),
        source_hash: "9f2c".into(),
    };
    assert_eq!(
        json_of(&response),
        json!({ "type": "look_changed", "name": "moonrise", "source_hash": "9f2c" })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );

    let gone = Response::LookChanged {
        name: None,
        source_hash: String::new(),
    };
    assert_eq!(decode::<Response>(&encode(&gone).unwrap()).unwrap(), gone);
}

/// The look swap over IPC: `look_apply` carries the look name and an
/// optional preview hold, answered with what the swap applied once the
/// child exits. New tags, so they moved the protocol 11 → 12: an older
/// client handed one fails its decode, and an older server meets the new
/// request with an ordinary unknown-tag error (proved below), never a
/// misapplied swap.
#[test]
fn a_look_apply_round_trips_and_moved_the_protocol() {
    assert_eq!(
        PROTOCOL_VERSION, 18,
        "the look IPC moved the protocol 11 → 12 (and the global shortcuts 12 → 13, the strip event 13 → 14, the columns' app_id 14 → 15, the switcher 15 → 16, the accessibility event 16 → 17, the toast event 17 → 18)"
    );
    let request = Request::LookApply {
        name: "moonrise".into(),
        for_ms: None,
    };
    assert_eq!(
        json_of(&request),
        json!({ "type": "look_apply", "name": "moonrise" })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );
    // A request that omits `for_ms` is a stay, not a preview.
    assert_eq!(
        decode::<Request>(r#"{"type":"look_apply","name":"moonrise"}"#).unwrap(),
        request
    );
    let preview = Request::LookApply {
        name: "moonrise".into(),
        for_ms: Some(20_000),
    };
    assert_eq!(
        json_of(&preview),
        json!({ "type": "look_apply", "name": "moonrise", "for_ms": 20_000 })
    );
    assert_eq!(
        decode::<Request>(&encode(&preview).unwrap()).unwrap(),
        preview
    );

    let response = Response::LookApplied {
        name: "moonrise".into(),
        applied: vec!["compositor".into(), "bar wayland-1".into()],
        refused: Vec::new(),
        shadowed: vec!["appearance.focus_ring_active_color".into()],
    };
    assert_eq!(
        json_of(&response),
        json!({
            "type": "look_applied",
            "name": "moonrise",
            "applied": ["compositor", "bar wayland-1"],
            "refused": [],
            "shadowed": ["appearance.focus_ring_active_color"],
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// The look catalog over IPC: the catalog in search order, the active
/// look's name, and the session's state directory. New tags under the
/// same 11 → 12 move as `look_apply` above.
#[test]
fn a_looks_query_round_trips_catalog_active_and_state_dir() {
    assert_eq!(
        PROTOCOL_VERSION, 18,
        "the look IPC moved the protocol 11 → 12 (and the global shortcuts 12 → 13, the strip event 13 → 14, the columns' app_id 14 → 15, the switcher 15 → 16, the accessibility event 16 → 17, the toast event 17 → 18)"
    );
    let request = Request::Looks;
    assert_eq!(json_of(&request), json!({ "type": "looks" }));
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );

    let response = Response::Looks {
        looks: vec![LookEntry {
            name: "moonrise".into(),
            title: "Moonrise".into(),
            polarity: "dark".into(),
            origin: "shipped".into(),
            source: "/prefix/share/scoot/looks/moonrise".into(),
        }],
        active: Some("moonrise".into()),
        state_dir: "/run/user/1000/scoot-look-wayland-1".into(),
    };
    assert_eq!(
        json_of(&response),
        json!({
            "type": "looks",
            "looks": [{
                "name": "moonrise",
                "title": "Moonrise",
                "polarity": "dark",
                "origin": "shipped",
                "source": "/prefix/share/scoot/looks/moonrise",
            }],
            "active": "moonrise",
            "state_dir": "/run/user/1000/scoot-look-wayland-1",
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );

    let empty = Response::Looks {
        looks: Vec::new(),
        active: None,
        state_dir: "/home/user/.local/state/scoot".into(),
    };
    assert_eq!(decode::<Response>(&encode(&empty).unwrap()).unwrap(), empty);
}

/// The look tags' wire shapes: exact spellings, and refusals for a
/// missing name or a mistyped hold. The spellings matter beyond style: an
/// older server refuses any `type` it does not know with an ordinary
/// `Error`, so these exact strings are what an older compositor meets and
/// refuses (never a silent plain reload, never a misapplied swap).
#[test]
fn the_look_tags_decode_from_their_exact_wire_spellings() {
    assert_eq!(
        decode::<Request>(r#"{"type":"look_apply","name":"moonrise"}"#).unwrap(),
        Request::LookApply {
            name: "moonrise".into(),
            for_ms: None,
        }
    );
    assert_eq!(
        decode::<Request>(r#"{"type":"looks"}"#).unwrap(),
        Request::Looks
    );
    // A missing name is a refusal, never a defaulted swap of nothing.
    assert!(decode::<Request>(r#"{"type":"look_apply"}"#).is_err());
    // A mistyped hold is a refusal, never a silently ignored preview.
    assert!(
        decode::<Request>(r#"{"type":"look_apply","name":"moonrise","for_ms":"soon"}"#).is_err()
    );
}

/// The reload reply's look lists: shadowed user keys and invalid user values
/// that fell back to the layer. Added with defaults, so an older server's
/// reply (both missing) decodes with both empty -- no bump for the fields.
#[test]
fn a_reload_report_round_trips_shadowed_and_invalid() {
    let response = Response::Reloaded {
        applied: vec!["appearance.focus_ring_active_color".into()],
        refused: Vec::new(),
        shadowed: vec![
            "appearance.focus_ring_active_color".into(),
            "wallpaper".into(),
        ],
        invalid: vec!["appearance.focus_ring_active_color".into()],
        scope: None,
        fade: None,
    };
    assert_eq!(
        json_of(&response),
        json!({
            "type": "reloaded",
            "applied": ["appearance.focus_ring_active_color"],
            "refused": [],
            "shadowed": ["appearance.focus_ring_active_color", "wallpaper"],
            "invalid": ["appearance.focus_ring_active_color"],
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
    let older: Response =
        decode(r#"{"type":"reloaded","applied":[],"refused":[]}"#).expect("an older reply decodes");
    match older {
        Response::Reloaded {
            applied,
            refused,
            shadowed,
            invalid,
            scope,
            fade,
        } => {
            assert!(applied.is_empty() && refused.is_empty());
            assert!(shadowed.is_empty() && invalid.is_empty());
            assert!(scope.is_none());
            assert!(fade.is_none(), "an older reply has no fade");
        }
        other => panic!("expected a reload report, got {other:?}"),
    }
}

/// The look-scoped reload on the wire: a distinct tag, not a `scope` field.
///
/// `{"type":"reload_look"}` decodes to the scoped request and
/// `{"type":"reload"}` stays plain. The tag must be distinct because
/// serde's internally-tagged unit variants drain and ignore extra fields:
/// an older compositor would decode `{"type":"reload","scope":"look"}`
/// (and even `"scope":"bogus"`) as a plain `Reload` and apply the pending
/// edits the scope exists to skip. With a distinct tag an older server
/// meets the scoped request with an ordinary unknown-request `Error`,
/// never a silent plain reload. The reply carries the scope that ran; a
/// plain reply omits it, so the old shape still decodes.
#[test]
fn a_look_scoped_reload_round_trips_as_its_own_tag() {
    assert_eq!(
        json_of(&Request::ReloadLook),
        json!({ "type": "reload_look" })
    );
    assert_eq!(
        decode::<Request>(r#"{"type":"reload_look"}"#).unwrap(),
        Request::ReloadLook
    );
    assert_eq!(
        decode::<Request>(r#"{"type":"reload"}"#).unwrap(),
        Request::Reload
    );
    assert_eq!(
        decode::<Request>(&encode(&Request::ReloadLook).unwrap()).unwrap(),
        Request::ReloadLook
    );
    let response = Response::Reloaded {
        applied: vec!["appearance.focus_ring_active_color".into()],
        refused: Vec::new(),
        shadowed: Vec::new(),
        invalid: Vec::new(),
        scope: Some(ReloadScope::Look),
        fade: None,
    };
    assert_eq!(
        json_of(&response),
        json!({
            "type": "reloaded",
            "applied": ["appearance.focus_ring_active_color"],
            "refused": [],
            "scope": "look",
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
}

/// An older compositor meets a scoped reload with an error, never a plain
/// reload. `OldRequest` is the pre-scoped request shape (a unit `Reload`,
/// as on `origin/main` before the scoped tag): the new tag must fail its
/// decode like any unknown request tag, while `{"type":"reload"}` still
/// decodes to the plain reload it always was.
#[test]
fn a_scoped_reload_against_an_older_server_is_an_error_never_a_plain_reload() {
    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    #[serde(tag = "type", rename_all = "snake_case")]
    enum OldRequest {
        Version,
        Reload,
    }

    assert_eq!(
        serde_json::from_str::<OldRequest>(r#"{"type":"reload"}"#).unwrap(),
        OldRequest::Reload,
        "plain reload keeps its wire shape"
    );
    assert!(
        serde_json::from_str::<OldRequest>(r#"{"type":"reload_look"}"#).is_err(),
        "an older server must answer the scoped tag with an unknown-request error"
    );
    // Why the tag had to be distinct: the old shape with a `scope` field
    // would have degraded silently. Serde's internally-tagged unit
    // variant drains and ignores the extra field, so this decodes as a
    // plain reload -- exactly the harm the scope exists to prevent.
    assert_eq!(
        serde_json::from_str::<OldRequest>(r#"{"type":"reload","scope":"look"}"#).unwrap(),
        OldRequest::Reload,
        "a scope field would have degraded to a plain reload on an older server"
    );
}

/// The wallpaper-wait reload on the wire: a distinct tag, not a flag.
///
/// `{"type":"reload_wait_wallpaper"}` runs a plain reload and parks the
/// `reloaded` reply until the wallpaper run exits (or a bound passes).
/// The tag must be distinct for the same reason `reload_look` is: serde's
/// internally-tagged unit variants drain and ignore extra fields, so an
/// older compositor would decode `{"type":"reload","wait_wallpaper":true}`
/// as a plain `Reload` and answer at once -- a false "landed". With a
/// distinct tag an older server meets it with an ordinary unknown-request
/// `Error`, never a silent immediate answer. Additive like `reload_look`,
/// and the reply half is the existing `Reloaded`, so no `PROTOCOL_VERSION`
/// move: a client that never sends it speaks byte-for-byte what it did
/// before.
#[test]
fn a_wallpaper_wait_reload_round_trips_as_its_own_tag() {
    assert_eq!(
        json_of(&Request::ReloadWaitWallpaper),
        json!({ "type": "reload_wait_wallpaper" })
    );
    assert_eq!(
        decode::<Request>(r#"{"type":"reload_wait_wallpaper"}"#).unwrap(),
        Request::ReloadWaitWallpaper
    );
    assert_eq!(
        decode::<Request>(&encode(&Request::ReloadWaitWallpaper).unwrap()).unwrap(),
        Request::ReloadWaitWallpaper
    );
    assert_eq!(
        decode::<Request>(r#"{"type":"reload"}"#).unwrap(),
        Request::Reload,
        "plain reload keeps its wire shape"
    );
}

/// An older compositor meets a wallpaper-wait reload with an error, never
/// an immediate answer. `OldRequest` is the pre-wait shape (unit `Reload`
/// and `ReloadLook`): the new tag must fail its decode like any unknown
/// tag, while the old tags keep theirs.
#[test]
fn a_wallpaper_wait_reload_against_an_older_server_is_an_error_never_immediate() {
    assert_eq!(
        PROTOCOL_VERSION, 18,
        "the wallpaper-wait reload is additive: the request half is a new tag, \
         the reply half the existing Reloaded, so that tag does not move the protocol \
         (later reply tags, the toast among them, did)"
    );
    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    #[serde(tag = "type", rename_all = "snake_case")]
    enum OldRequest {
        Version,
        Reload,
        ReloadLook,
    }

    assert_eq!(
        serde_json::from_str::<OldRequest>(r#"{"type":"reload"}"#).unwrap(),
        OldRequest::Reload,
        "plain reload keeps its wire shape"
    );
    assert_eq!(
        serde_json::from_str::<OldRequest>(r#"{"type":"reload_look"}"#).unwrap(),
        OldRequest::ReloadLook,
        "scoped reload keeps its wire shape"
    );
    assert!(
        serde_json::from_str::<OldRequest>(r#"{"type":"reload_wait_wallpaper"}"#).is_err(),
        "an older server must answer the wait tag with an unknown-request error"
    );
    // Why the tag had to be distinct: a flag field would have degraded
    // silently to an immediate answer on an older server.
    assert_eq!(
        serde_json::from_str::<OldRequest>(r#"{"type":"reload","wait_wallpaper":true}"#).unwrap(),
        OldRequest::Reload,
        "a wait flag would have degraded to an immediate reload on an older server"
    );
}

/// Portal global shortcuts, stage 1: four new request tags with one new
/// list reply, plus three new event replies on the new `GlobalShortcut`
/// kind. New variants, so they moved the protocol 12 → 13: an older
/// client handed one would fail its decode, which can only happen to a
/// client new enough to have asked or subscribed.
#[test]
fn global_shortcut_requests_and_events_round_trip_and_moved_the_protocol() {
    assert_eq!(
        PROTOCOL_VERSION, 18,
        "the global shortcuts moved the protocol 12 → 13 (and the strip event 13 → 14, the columns' app_id 14 → 15, the switcher 15 → 16, the accessibility event 16 → 17, the toast event 17 → 18)"
    );
    let register = Request::ShortcutRegister {
        app_id: "org.obs-studio".into(),
        shortcut_id: "toggle-record".into(),
        preferred_trigger: Some("super+ctrl+r".into()),
        description: Some("toggle recording".into()),
    };
    assert_eq!(
        json_of(&register),
        json!({
            "type": "shortcut_register",
            "app_id": "org.obs-studio",
            "shortcut_id": "toggle-record",
            "preferred_trigger": "super+ctrl+r",
            "description": "toggle recording",
        })
    );
    assert_eq!(
        decode::<Request>(&encode(&register).unwrap()).unwrap(),
        register
    );

    let bind = Request::ShortcutBind {
        app_id: "org.obs-studio".into(),
        shortcut_id: "toggle-record".into(),
        combo: Some("super+ctrl+r".parse().unwrap()),
    };
    assert_eq!(
        json_of(&bind),
        json!({
            "type": "shortcut_bind",
            "app_id": "org.obs-studio",
            "shortcut_id": "toggle-record",
            "combo": "super+ctrl+r",
        })
    );
    assert_eq!(decode::<Request>(&encode(&bind).unwrap()).unwrap(), bind);

    let unbind = Request::ShortcutBind {
        app_id: "org.obs-studio".into(),
        shortcut_id: "toggle-record".into(),
        combo: None,
    };
    assert_eq!(
        json_of(&unbind),
        json!({
            "type": "shortcut_bind",
            "app_id": "org.obs-studio",
            "shortcut_id": "toggle-record",
            "combo": null,
        })
    );
    assert_eq!(
        decode::<Request>(&encode(&unbind).unwrap()).unwrap(),
        unbind
    );

    let response = Response::Shortcuts {
        shortcuts: vec![ShortcutInfo {
            app_id: "org.obs-studio".into(),
            shortcut_id: "toggle-record".into(),
            description: Some("toggle recording".into()),
            preferred_trigger: Some("super+ctrl+r".into()),
            bound: Some("super+ctrl+r".into()),
            conflicted: false,
        }],
    };
    assert_eq!(
        json_of(&response),
        json!({
            "type": "shortcuts",
            "shortcuts": [{
                "app_id": "org.obs-studio",
                "shortcut_id": "toggle-record",
                "description": "toggle recording",
                "preferred_trigger": "super+ctrl+r",
                "bound": "super+ctrl+r",
                "conflicted": false,
            }],
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );

    let activated = Response::ShortcutActivated {
        app_id: "org.obs-studio".into(),
        shortcut_id: "toggle-record".into(),
        timestamp_ms: 4242,
    };
    assert_eq!(
        json_of(&activated),
        json!({
            "type": "shortcut_activated",
            "app_id": "org.obs-studio",
            "shortcut_id": "toggle-record",
            "timestamp_ms": 4242,
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&activated).unwrap()).unwrap(),
        activated
    );

    let deactivated = Response::ShortcutDeactivated {
        app_id: "org.obs-studio".into(),
        shortcut_id: "toggle-record".into(),
        timestamp_ms: 4300,
    };
    assert_eq!(
        decode::<Response>(&encode(&deactivated).unwrap()).unwrap(),
        deactivated
    );

    let changed = Response::ShortcutsChanged;
    assert_eq!(json_of(&changed), json!({ "type": "shortcuts_changed" }));
    assert_eq!(
        decode::<Response>(&encode(&changed).unwrap()).unwrap(),
        changed
    );

    let subscribe = Request::Subscribe {
        events: vec![EventKind::GlobalShortcut],
    };
    assert_eq!(
        json_of(&subscribe),
        json!({ "type": "subscribe", "events": ["global_shortcut"] })
    );
    assert_eq!(
        decode::<Request>(&encode(&subscribe).unwrap()).unwrap(),
        subscribe
    );
}

/// The strip subscription names its kind `columns`, and its event carries
/// one output's whole active strip: the columns' strip positions, widths
/// and stacked windows, the focused column (`null` with none), the scroll
/// and the view width. A new reply tag, so it moved the protocol 13 → 14.
#[test]
fn a_columns_subscribe_and_snapshot_round_trip() {
    assert_eq!(
        PROTOCOL_VERSION, 18,
        "the strip event moved the protocol 13 → 14 (and the columns' app_id 14 → 15, the switcher 15 → 16, the accessibility event 16 → 17, the toast event 17 → 18)"
    );
    let request = Request::Subscribe {
        events: vec![EventKind::Columns],
    };
    assert_eq!(
        json_of(&request),
        json!({ "type": "subscribe", "events": ["columns"] })
    );
    for focused in [Some(1), None] {
        let response = Response::Columns(scoot_ipc::ColumnsSnapshot {
            output: 2,
            name: "DP-1".into(),
            workspace: 0,
            focused,
            view_x: 120,
            view_width: 1888,
            columns: if focused.is_some() {
                vec![
                    scoot_ipc::ColumnInfo {
                        x: 0,
                        width: 940,
                        windows: 1,
                        window: 4,
                        app_id: "foot".into(),
                    },
                    scoot_ipc::ColumnInfo {
                        x: 956,
                        width: 1260,
                        windows: 2,
                        window: 7,
                        app_id: String::new(),
                    },
                ]
            } else {
                Vec::new()
            },
        });
        let columns = if focused.is_some() {
            json!([
                { "x": 0, "width": 940, "windows": 1, "window": 4, "app_id": "foot" },
                { "x": 956, "width": 1260, "windows": 2, "window": 7, "app_id": "" },
            ])
        } else {
            json!([])
        };
        assert_eq!(
            json_of(&response),
            json!({
                "type": "columns",
                "output": 2,
                "name": "DP-1",
                "workspace": 0,
                "focused": focused,
                "view_x": 120,
                "view_width": 1888,
                "columns": columns,
            })
        );
        assert_eq!(
            decode::<Response>(&encode(&response).unwrap()).unwrap(),
            response
        );
    }
}

/// Protocol 15's `app_id` on a column is additive: an older scoot's event
/// (no `app_id`) decodes with it empty.
#[test]
fn a_column_without_an_app_id_decodes_empty() {
    let line = r#"{"type":"columns","output":1,"name":"DP-1","workspace":0,"focused":0,"view_x":0,"view_width":800,"columns":[{"x":0,"width":400,"windows":1,"window":3}]}"#;
    let Ok(Response::Columns(snapshot)) = scoot_ipc::decode::<Response>(line) else {
        panic!("a columns event decodes");
    };
    assert_eq!(snapshot.columns[0].app_id, "");
    assert_eq!(snapshot.columns[0].window, 3);
}

/// The window switcher's wire shapes: the two action tags (additive), the
/// `switcher` request and event kind, and the state they carry. A new reply
/// tag, so it moved the protocol 15 → 16.
#[test]
fn the_switcher_actions_request_and_event_round_trip() {
    assert_eq!(
        PROTOCOL_VERSION, 18,
        "the switcher moved the protocol 15 → 16 (and the accessibility event 16 → 17, the toast event 17 → 18)"
    );
    let recent = Request::Action(Action::FocusRecent { n: 1 });
    assert_eq!(
        json_of(&recent),
        json!({ "type": "action", "action": "focus_recent", "n": 1 })
    );
    let next = Request::Action(Action::Switcher {
        step: scoot_ipc::SwitcherStep::Next,
        window: None,
    });
    assert_eq!(
        json_of(&next),
        json!({ "type": "action", "action": "switcher", "step": "next" })
    );
    let click = Request::Action(Action::Switcher {
        step: scoot_ipc::SwitcherStep::Commit,
        window: Some(7),
    });
    assert_eq!(
        json_of(&click),
        json!({ "type": "action", "action": "switcher", "step": "commit", "window": 7 })
    );
    for request in [recent, next, click, Request::Switcher] {
        assert_eq!(
            decode::<Request>(&encode(&request).unwrap()).unwrap(),
            request
        );
    }
    assert_eq!(json_of(&Request::Switcher), json!({ "type": "switcher" }));
    assert_eq!(
        json_of(&Request::Subscribe {
            events: vec![EventKind::Switcher]
        }),
        json!({ "type": "subscribe", "events": ["switcher"] })
    );

    let open = Response::Switcher(scoot_ipc::SwitcherState {
        cycle: 3,
        open: true,
        visible: false,
        output: Some(1),
        output_name: Some("DP-1".into()),
        selected: Some(1),
        selected_id: Some(4),
        windows: Some(vec![
            scoot_ipc::SwitcherWindow {
                id: 2,
                app_id: "foot".into(),
                title: "zsh".into(),
                output: 1,
                workspace: 0,
                column: Some(1),
                columns: 2,
                floating: false,
                fullscreen: false,
                ring: "#ff8a65".into(),
            },
            scoot_ipc::SwitcherWindow {
                id: 4,
                app_id: "firefox".into(),
                title: "News".into(),
                output: 1,
                workspace: 1,
                column: None,
                columns: 0,
                floating: true,
                fullscreen: false,
                ring: String::new(),
            },
        ]),
        committed: None,
    });
    assert_eq!(
        json_of(&open),
        json!({
            "type": "switcher", "cycle": 3, "open": true, "visible": false,
            "output": 1, "output_name": "DP-1", "selected": 1, "selected_id": 4,
            "windows": [
                { "id": 2, "app_id": "foot", "title": "zsh", "output": 1, "workspace": 0,
                  "column": 1, "columns": 2, "floating": false, "fullscreen": false,
                  "ring": "#ff8a65" },
                { "id": 4, "app_id": "firefox", "title": "News", "output": 1, "workspace": 1,
                  "columns": 0, "floating": true, "fullscreen": false }
            ]
        })
    );
    let closed = Response::Switcher(scoot_ipc::SwitcherState {
        cycle: 3,
        open: false,
        visible: false,
        output: None,
        output_name: None,
        selected: None,
        selected_id: None,
        windows: None,
        committed: Some(4),
    });
    assert_eq!(
        json_of(&closed),
        json!({ "type": "switcher", "cycle": 3, "open": false, "visible": false, "committed": 4 })
    );
    for response in [open, closed] {
        assert_eq!(
            decode::<Response>(&encode(&response).unwrap()).unwrap(),
            response
        );
    }
}

/// `recent` on a window snapshot is additive: absent from an older server
/// (decodes `None`), and skipped on the wire when unknown.
#[test]
fn a_window_snapshot_without_recent_still_decodes() {
    let line = r#"{"id":1,"app_id":"foot","title":"zsh","output":1,"rect":{"x":0,"y":0,"width":1,"height":1},"visible":true,"focused":true}"#;
    let snapshot: WindowSnapshot = decode(line).expect("an older snapshot decodes");
    assert_eq!(snapshot.recent, None);
}

/// The look-change timing rides `Reloaded` as an additive field: present
/// as `{"duration_ms":N,"easing":"..."}`, absent (not null) without one,
/// and an easing this build does not know still decodes (it is a name, not
/// an enum), so a newer compositor's curve never fails the reply.
#[test]
fn reloaded_carries_the_fade_additively() {
    let response = Response::Reloaded {
        applied: Vec::new(),
        refused: Vec::new(),
        shadowed: Vec::new(),
        invalid: Vec::new(),
        scope: Some(scoot_ipc::ReloadScope::Look),
        fade: Some(scoot_ipc::LookFade {
            duration_ms: 500,
            easing: "ease-out".to_owned(),
        }),
    };
    let value: serde_json::Value = serde_json::from_str(&encode(&response).unwrap()).unwrap();
    assert_eq!(
        value["fade"],
        serde_json::json!({"duration_ms": 500, "easing": "ease-out"})
    );
    assert_eq!(
        decode::<Response>(&encode(&response).unwrap()).unwrap(),
        response
    );
    let newer: Response = decode(
        r#"{"type":"reloaded","applied":[],"refused":[],"scope":"look","fade":{"duration_ms":9,"easing":"a-curve-from-later"}}"#,
    )
    .expect("an unknown curve decodes");
    assert!(
        matches!(newer, Response::Reloaded { fade: Some(ref f), .. } if f.easing == "a-curve-from-later")
    );
    let none = Response::Reloaded {
        applied: Vec::new(),
        refused: Vec::new(),
        shadowed: Vec::new(),
        invalid: Vec::new(),
        scope: None,
        fade: None,
    };
    let value: serde_json::Value = serde_json::from_str(&encode(&none).unwrap()).unwrap();
    assert!(value.get("fade").is_none(), "{value}");
}

/// The accessibility subscription names its kind `accessibility`, and its
/// event is the whole settings snapshot. A new reply tag, so it moved the
/// protocol 16 → 17. A field the event grows later (reduced motion) is
/// defaulted, so today's event decodes from an older scoot's bare one.
#[test]
fn an_accessibility_subscribe_and_snapshot_round_trip() {
    assert_eq!(
        PROTOCOL_VERSION, 18,
        "the accessibility event moved it 16 → 17 (and the toast event 17 → 18)"
    );
    let request = Request::Subscribe {
        events: vec![EventKind::Accessibility],
    };
    assert_eq!(
        json_of(&request),
        json!({ "type": "subscribe", "events": ["accessibility"] })
    );
    for reduce in [true, false] {
        let response = Response::Accessibility(scoot_ipc::Accessibility {
            reduce_transparency: reduce,
        });
        assert_eq!(
            json_of(&response),
            json!({ "type": "accessibility", "reduce_transparency": reduce })
        );
        assert_eq!(
            decode::<Response>(&encode(&response).unwrap()).unwrap(),
            response
        );
    }
    let Ok(Response::Accessibility(bare)) = decode::<Response>(r#"{"type":"accessibility"}"#)
    else {
        panic!("a bare accessibility event decodes");
    };
    assert!(!bare.reduce_transparency);
}

/// The toast request, its reply and its event kind: one line, an optional
/// value bar, and the position/duration the config applied. Both optional
/// fields are omitted (not null) when absent, so the compact shape is the
/// common one. A new reply tag, so it moved the protocol 17 → 18; the
/// request half stays additive.
#[test]
fn a_toast_request_reply_and_event_round_trip() {
    let request = Request::Toast {
        source: "volume".to_owned(),
        message: Some("Volume 49 %".to_owned()),
        value: Some(49),
        max: Some(100),
        muted: false,
    };
    assert_eq!(
        json_of(&request),
        json!({
            "type": "toast",
            "source": "volume",
            "message": "Volume 49 %",
            "value": 49,
            "max": 100,
            "muted": false,
        })
    );
    assert_eq!(
        decode::<Request>(&encode(&request).unwrap()).unwrap(),
        request
    );
    // The bare shape: no message (the source names its own), no bar.
    let bare = Request::Toast {
        source: "screenshot".to_owned(),
        message: None,
        value: None,
        max: None,
        muted: false,
    };
    assert_eq!(
        json_of(&bare),
        json!({ "type": "toast", "source": "screenshot", "muted": false })
    );
    assert_eq!(decode::<Request>(&encode(&bare).unwrap()).unwrap(), bare);

    let toast = Toast {
        source: "reload".to_owned(),
        message: "Reload failed: unknown key `gapx`".to_owned(),
        value: None,
        max: None,
        muted: false,
        position: ToastPosition::TopRight,
        duration_ms: 2200,
    };
    assert_eq!(
        json_of(&Response::Toast(toast.clone())),
        json!({
            "type": "toast",
            "source": "reload",
            "message": "Reload failed: unknown key `gapx`",
            "muted": false,
            "position": "top_right",
            "duration_ms": 2200,
        })
    );
    assert_eq!(
        decode::<Response>(&encode(&Response::Toast(toast.clone())).unwrap()).unwrap(),
        Response::Toast(toast)
    );
    // A newer server's event with fields this build does not know still
    // decodes, and a bare one defaults its optionals.
    let Ok(Response::Toast(bare)) = decode::<Response>(
        r#"{"type":"toast","source":"look","message":"Look changed","position":"bottom_left","duration_ms":900,"future":1}"#,
    ) else {
        panic!("a toast event with an unknown field decodes");
    };
    assert_eq!(bare.value, None);
    assert!(bare.position == ToastPosition::BottomLeft);

    assert_eq!(
        json_of(&Request::Subscribe {
            events: vec![EventKind::Toast]
        }),
        json!({ "type": "subscribe", "events": ["toast"] })
    );
}
