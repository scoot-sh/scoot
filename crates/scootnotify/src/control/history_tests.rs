//! The control socket's history and quiet-hours requests through the
//! responder: `clear`, `restore` and `invoke` by entry key, the `dnd`
//! reply's source and schedule, the new verbs' parsing and refusals, and
//! `center` on a headless daemon.

use std::borrow::Cow;

use super::protocol::{BellAt, CenterOp, ClearWhat, Request, parse};
use super::tests::Harness;
use crate::config::Edge;
use crate::model::dnd::Dnd;

/// A card DND held, with the `default` action: its entry's key.
fn held(harness: &mut Harness, app: &str) -> u64 {
    harness.server.choose_dnd(Dnd::On, 1_000);
    let line = Request::Dnd { mode: None }.line();
    harness.ask(&line);
    let id = {
        let incoming = crate::bus::notify::Incoming {
            app_name: app.to_owned(),
            replaces_id: 0,
            app_icon: String::new(),
            summary: String::from("s"),
            body: String::from("b"),
            actions: vec![crate::bus::notify::Action {
                key: String::from("default"),
                label: String::from("Open"),
            }],
            hints: crate::bus::hints::Hints::default(),
            expire_timeout: -1,
            sender: String::from(":1.1"),
        };
        let (arrival, _) =
            harness
                .server
                .store_mut()
                .notify(incoming, std::time::Instant::now(), 1_000);
        match arrival {
            crate::model::store::Arrival::Held { id } => id,
            other => panic!("held: {other:?}"),
        }
    };
    harness.server.store().history().open(id).unwrap().key
}

#[test]
fn the_new_verbs_parse_and_round_trip() {
    let cases = [
        Request::Restore { entry: Some(4) },
        Request::InvokeEntry {
            entry: 4,
            action: Cow::Borrowed("reply"),
        },
        Request::Clear(ClearWhat::Entry(4)),
        Request::Clear(ClearWhat::App(Cow::Borrowed("Signal"))),
        Request::Clear(ClearWhat::All),
        Request::Center {
            op: Some(CenterOp::Toggle),
            edge: Some(Edge::Bottom),
            output: Some(Cow::Borrowed("DP-1")),
            bell: BellAt::new(1594, 1920),
        },
        Request::Center {
            op: None,
            edge: None,
            output: None,
            bell: None,
        },
    ];
    for request in cases {
        let line = request.line();
        assert_eq!(
            parse(line.trim_end().as_bytes()).unwrap(),
            request,
            "{line}"
        );
    }
}

#[test]
fn the_new_verbs_refuse_by_name() {
    for (line, needle) in [
        (r#"{"protocol":3,"type":"clear"}"#, "exactly one"),
        (
            r#"{"protocol":3,"type":"clear","entry":1,"all":true}"#,
            "exactly one",
        ),
        (r#"{"protocol":3,"type":"clear","entry":0}"#, "entry"),
        (r#"{"protocol":3,"type":"clear","app":""}"#, "1 to 256"),
        (r#"{"protocol":3,"type":"restore","entry":-1}"#, "entry"),
        (r#"{"protocol":3,"type":"invoke","entry":1.5}"#, "entry"),
        (
            r#"{"protocol":3,"type":"center","op":"spin"}"#,
            "unknown center op",
        ),
        (
            r#"{"protocol":3,"type":"center","edge":"left"}"#,
            "unknown center edge",
        ),
        (
            r#"{"protocol":3,"type":"center","bell":[1921,1920]}"#,
            "`bell` takes",
        ),
        (
            r#"{"protocol":3,"type":"center","bell":[5,0]}"#,
            "`bell` takes",
        ),
        (
            r#"{"protocol":3,"type":"center","bell":[1,2,3]}"#,
            "`bell` takes",
        ),
        (
            r#"{"protocol":3,"type":"center","bell":[-1,20]}"#,
            "`bell` takes",
        ),
        (
            r#"{"protocol":3,"type":"center","bell":"5,20"}"#,
            "`bell` takes",
        ),
        (
            r#"{"protocol":3,"type":"subscribe","events":["centre"]}"#,
            "center",
        ),
    ] {
        let error = parse(line.as_bytes()).unwrap_err().to_string();
        assert!(error.contains(needle), "{line}: {error}");
    }
}

#[test]
fn history_shows_keys_ids_open_and_actions() {
    let mut harness = Harness::new();
    let key = held(&mut harness, "Chat");
    let reply = harness.ask(&Request::History.line());
    let entry = &reply["history"][0];
    assert_eq!(entry["key"], key);
    assert_eq!(entry["open"], true);
    assert_eq!(entry["actions"][0]["key"], "default");
    assert!(entry["id"].as_u64().unwrap() > 0);
}

#[test]
fn invoke_by_entry_reaches_an_open_entry_and_refuses_a_closed_one() {
    let mut harness = Harness::new();
    let key = held(&mut harness, "Chat");
    let line = Request::InvokeEntry {
        entry: key,
        action: Cow::Borrowed("default"),
    }
    .line();
    let reply = harness.ask(&line);
    assert_eq!(reply["type"], "invoked", "{reply}");
    let again = harness.ask(&line);
    assert_eq!(again["type"], "error");
    assert!(
        again["message"].as_str().unwrap().contains("closed"),
        "{again}"
    );
    let missing = harness.ask(
        &Request::InvokeEntry {
            entry: key + 50,
            action: Cow::Borrowed("default"),
        }
        .line(),
    );
    assert!(
        missing["message"]
            .as_str()
            .unwrap()
            .contains("unknown history entry")
    );
}

#[test]
fn clear_by_entry_app_and_all_counts_what_went() {
    let mut harness = Harness::new();
    let a = held(&mut harness, "Chat");
    held(&mut harness, "Chat");
    held(&mut harness, "Mail");
    held(&mut harness, "Mail");
    let reply = harness.ask(&Request::Clear(ClearWhat::Entry(a)).line());
    assert_eq!(
        (reply["type"].as_str(), reply["count"].as_u64()),
        (Some("cleared"), Some(1))
    );
    let reply = harness.ask(&Request::Clear(ClearWhat::Entry(a)).line());
    assert_eq!(reply["type"], "error");
    let reply = harness.ask(&Request::Clear(ClearWhat::App(Cow::Borrowed("Chat"))).line());
    assert_eq!(reply["count"], 1);
    let reply = harness.ask(&Request::Clear(ClearWhat::App(Cow::Borrowed("Nobody"))).line());
    assert_eq!(
        reply["count"], 0,
        "an app with nothing clears nothing, quietly"
    );
    let reply = harness.ask(&Request::Clear(ClearWhat::All).line());
    assert_eq!(reply["count"], 2);
    assert!(harness.server.store().history().is_empty());
}

#[test]
fn restore_by_entry_answers_the_id_it_shows_under() {
    let mut harness = Harness::new();
    let key = held(&mut harness, "Chat");
    let id = harness.server.store().history().get(key).unwrap().id;
    let reply = harness.ask(&Request::Restore { entry: Some(key) }.line());
    assert_eq!(
        (reply["type"].as_str(), reply["id"].as_u64()),
        (Some("restored"), Some(u64::from(id)))
    );
    let missing = harness.ask(&Request::Restore { entry: Some(key) }.line());
    assert!(
        missing["message"]
            .as_str()
            .unwrap()
            .contains("unknown history entry")
    );
}

#[test]
fn the_dnd_reply_names_its_source_and_quiet_hours() {
    let mut harness = Harness::new();
    let reply = harness.ask(&Request::Dnd { mode: None }.line());
    assert_eq!(reply["dnd"], "off");
    assert_eq!(reply["source"], "default");
    assert!(reply["until"].is_null() && reply["schedule"].is_null());
    let reply = harness.ask(
        &Request::Dnd {
            mode: Some(super::protocol::DndMode::Toggle),
        }
        .line(),
    );
    assert_eq!(
        (reply["dnd"].as_str(), reply["source"].as_str()),
        (Some("on"), Some("manual"))
    );
    harness
        .server
        .store_mut()
        .set_config(crate::config::Config {
            dnd_from: Some(String::from("22:00")),
            dnd_to: Some(String::from("07:00")),
            ..crate::config::Config::default()
        });
    harness.server.reconfigure_quiet(1_000);
    let reply = harness.ask(&Request::Dnd { mode: None }.line());
    assert_eq!(reply["schedule"]["from"], "22:00");
    assert_eq!(reply["schedule"]["to"], "07:00");
    assert_eq!(reply["source"], "manual", "a reload keeps the choice");
    assert!(
        reply["until"].as_u64().is_some(),
        "it lapses at a boundary now"
    );
}

#[test]
fn center_on_a_headless_daemon_is_refused_by_name() {
    let mut harness = Harness::new();
    let reply = harness.ask(
        &Request::Center {
            op: Some(CenterOp::Open),
            edge: None,
            output: None,
            bell: None,
        }
        .line(),
    );
    assert_eq!(reply["type"], "error");
    assert!(
        reply["message"].as_str().unwrap().contains("headless"),
        "{reply}"
    );
}
