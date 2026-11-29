//! Output-global rectangles: the surface's origin from its anchor, margins
//! and size inside the output's usable area, added to every rect.

use serde_json::json;

use super::globalize;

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
