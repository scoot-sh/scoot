//! Output-global rectangles: the surface's origin from its anchor, margins
//! and size inside the output's usable area, added to every rect.

use serde_json::json;

use super::{globalize, globalize_stack};

fn reply(edge: &str, side: &str) -> serde_json::Value {
    json!({
        "type": "center", "open": true, "edge": edge, "side": side,
        "output": "DP-1", "margin": [12, 12, 12, 12], "size": [400, 600],
        "rows": [{"kind": "title", "rect": [0, 0, 400, 70],
                  "targets": [{"target": "dnd", "rect": [350, 20, 34, 20]}]}]
    })
}

fn outputs(usable: [i64; 4]) -> serde_json::Value {
    json!({"type": "outputs", "outputs": [
        {"name": "HDMI-A-1", "rect": {"x": 0, "y": 0, "width": 1920, "height": 1080},
         "usable": {"x": 0, "y": 0, "width": 1920, "height": 1080}},
        {"name": "DP-1", "rect": {"x": 1920, "y": 0, "width": 2560, "height": 1440},
         "usable": {"x": usable[0], "y": usable[1], "width": usable[2], "height": usable[3]}}
    ]})
}

#[test]
fn a_top_right_panel_sits_under_the_bar_against_the_right_edge() {
    let mut reply = reply("top", "right");
    assert!(globalize(&mut reply, &outputs([1920, 34, 2560, 1406])));
    assert_eq!(reply["origin"], json!([1920 + 2560 - 12 - 400, 34 + 12]));
    assert_eq!(reply["rows"][0]["global"], json!([4068, 46, 400, 70]));
    assert_eq!(
        reply["rows"][0]["targets"][0]["global"],
        json!([4068 + 350, 46 + 20, 34, 20])
    );
}

#[test]
fn a_bottom_left_panel_sits_above_a_bottom_bar() {
    let mut reply = reply("bottom", "left");
    assert!(globalize(&mut reply, &outputs([1920, 0, 2560, 1406])));
    assert_eq!(reply["origin"], json!([1920 + 12, 1406 - 12 - 600]));
}

#[test]
fn an_older_scoot_without_a_usable_area_falls_back_to_the_output() {
    let mut reply = reply("top", "right");
    assert!(globalize(&mut reply, &outputs([0, 0, 0, 0])));
    assert_eq!(reply["origin"], json!([1920 + 2560 - 12 - 400, 12]));
}

#[test]
fn nothing_is_added_without_what_it_needs() {
    let mut closed = reply("top", "right");
    closed["open"] = json!(false);
    assert!(!globalize(&mut closed, &outputs([1920, 0, 2560, 1440])));
    assert!(closed.get("origin").is_none());
    let mut unknown = reply("top", "right");
    unknown["output"] = json!("eDP-9");
    assert!(!globalize(&mut unknown, &outputs([1920, 0, 2560, 1440])));
    let mut no_size = reply("top", "right");
    no_size["size"] = serde_json::Value::Null;
    assert!(!globalize(&mut no_size, &outputs([1920, 0, 2560, 1440])));
    let mut misshapen = reply("top", "right");
    assert!(!globalize(
        &mut misshapen,
        &json!({"type": "outputs", "outputs": "nope"})
    ));
}

fn stack(side: &str) -> serde_json::Value {
    json!({
        "type": "stack", "open": true, "edge": "top", "side": side,
        "output": "DP-1", "margin": [12, 12, 12, 12], "size": [400, 600],
        "cards": [{
            "id": 7, "rect": [0, 0, 400, 100],
            "close": {"rect": [364, 8, 26, 26]},
            "buttons": [{"key": "open", "label": "Open", "rect": [12, 60, 80, 26]}]
        }],
        "pill": {"rect": [300, 112, 88, 26]}
    })
}

#[test]
fn a_stack_reply_globalizes_every_card_rectangle_and_the_pill() {
    let mut reply = stack("right");
    assert!(globalize_stack(
        &mut reply,
        &outputs([1920, 34, 2560, 1406])
    ));
    // A top-right surface's origin, as the center's.
    assert_eq!(reply["origin"], json!([1920 + 2560 - 12 - 400, 34 + 12]));
    assert_eq!(reply["cards"][0]["global"], json!([4068, 46, 400, 100]));
    assert_eq!(
        reply["cards"][0]["close"]["global"],
        json!([4068 + 364, 46 + 8, 26, 26])
    );
    assert_eq!(
        reply["cards"][0]["buttons"][0]["global"],
        json!([4068 + 12, 46 + 60, 80, 26])
    );
    assert_eq!(
        reply["pill"]["global"],
        json!([4068 + 300, 46 + 112, 88, 26])
    );
}

#[test]
fn a_stack_globalizes_against_a_left_anchor_too() {
    let mut reply = stack("left");
    assert!(globalize_stack(
        &mut reply,
        &outputs([1920, 34, 2560, 1406])
    ));
    assert_eq!(reply["origin"], json!([1920 + 12, 34 + 12]));
    assert_eq!(reply["cards"][0]["global"], json!([1932, 46, 400, 100]));
}

#[test]
fn a_stack_adds_nothing_without_a_place() {
    let mut closed = stack("right");
    closed["open"] = json!(false);
    assert!(!globalize_stack(
        &mut closed,
        &outputs([1920, 0, 2560, 1440])
    ));
    assert!(closed.get("origin").is_none());
    assert!(closed["cards"][0].get("global").is_none());
    let mut unconfigured = stack("right");
    unconfigured["size"] = serde_json::Value::Null;
    assert!(!globalize_stack(
        &mut unconfigured,
        &outputs([1920, 0, 2560, 1440])
    ));
}
