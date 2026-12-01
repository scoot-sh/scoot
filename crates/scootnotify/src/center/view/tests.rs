//! The control socket's view of the panel: every row and target with its
//! rectangle, the title row first, visibility under scrolling.

use scootui::paint::Pad;

use super::rows;
use crate::center::groups::group;
use crate::center::layout::{Input, layout};
use crate::center::test_support::{entry, history, sample, text};
use crate::look::Look;
use crate::model::dnd::{Dnd, Source, Status};
use crate::view::clock::Wall;

fn input<'a>(groups: &'a [crate::center::groups::Group<'a>], max_height: u32) -> Input<'a> {
    Input {
        groups,
        collapsed: &[],
        fresh: &[],
        dnd: Status {
            dnd: Dnd::Off,
            source: Source::Default,
            until: None,
        },
        schedule: None,
        width: 400,
        border: 1,
        radius: 12,
        max_height,
        min_height: 0,
        pad: Pad::ZERO,
        now_ms: 2_000,
        time_style: crate::config::TimeStyle::Relative,
    }
}

#[test]
fn rows_carry_their_kind_targets_and_rects() {
    let history = sample();
    let groups = group(&history);
    let panel = layout(&input(&groups, 0), &text(), &Look::default(), &Wall::utc());
    let view = rows(&panel, 0);
    assert_eq!(view.len(), panel.rows.len() + 1);
    assert_eq!(view[0].kind, "title");
    assert_eq!(
        view[0].targets.iter().map(|t| t.target).collect::<Vec<_>>(),
        vec!["clear-all", "dnd"]
    );
    let json = serde_json::to_value(&view).unwrap();
    assert_eq!(json[1]["kind"], "group");
    assert_eq!(json[1]["app"], "Signal");
    assert_eq!(json[1]["count"], 2);
    assert_eq!(json[2]["kind"], "entry");
    assert_eq!(json[2]["app"], "Signal", "an entry names its group's app");
    assert_eq!(json[2]["entry"], 5);
    assert_eq!(json[2]["open"], true);
    let action = &json[2]["targets"][1];
    assert_eq!(action["target"], "action");
    assert_eq!(action["action"], "reply");
    assert_eq!(action["label"], "REPLY");
    let dismiss = &json[2]["targets"][2];
    assert_eq!(dismiss["target"], "dismiss");
    assert_eq!(dismiss["entry"], 5);
    assert_eq!(json[7]["kind"], "group");
    assert_eq!(json[7]["app"], "Calendar");
    assert_eq!(json[7]["count"], 1, "a single entry's count is reported");
    // Rects are on the surface: inside its width.
    for row in &view {
        assert!(row.rect[0] >= 0 && row.rect[0] + row.rect[2] <= i64::from(panel.width));
        assert!(row.visible);
    }
}

#[test]
fn scrolled_rows_report_where_they_are_and_whether_they_show() {
    let entries = (0..30)
        .map(|i| entry("foot", &format!("run {i}"), false, &[], true))
        .collect();
    let history = history(entries);
    let groups = group(&history);
    let panel = layout(
        &input(&groups, 400),
        &text(),
        &Look::default(),
        &Wall::utc(),
    );
    let top = rows(&panel, 0);
    let bottom = rows(&panel, panel.max_scroll());
    assert!(
        top[1].visible && !bottom[1].visible,
        "the group header scrolls away"
    );
    assert!(!top.last().unwrap().visible && bottom.last().unwrap().visible);
    let moved = top[3].rect[1] - bottom[3].rect[1];
    assert_eq!(moved, i64::from(panel.max_scroll()));
}
