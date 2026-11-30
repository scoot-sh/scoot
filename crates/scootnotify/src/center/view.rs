//! The notification center as the control socket shows it: where the
//! panel is, and the rectangle of every row and button, so an agent can
//! click what it means.
//!
//! Rectangles are `[x, y, width, height]` in logical pixels relative to
//! the panel's surface (its top-left corner, the shadow's room included),
//! as laid out at the scroll in force: a row scrolled out of the body has
//! `"visible": false`. A layer surface's place on the output is the
//! compositor's to choose, so the daemon reports what decides it: the
//! `edge` and `side` it is anchored to, its `margin`, its `size` and the
//! `output` it entered. `scootnotify msg center status` turns those into
//! output-global rectangles (`global`) under scoot, which reports each
//! output's usable area (`scoot msg outputs`); see the docs.

use serde::Serialize;

use super::layout::{Panel, RowKind};
use super::nav::Target;

/// The panel's state and geometry.
#[derive(Debug, Serialize)]
pub struct CenterView {
    pub open: bool,
    /// The panel's first frame is on screen (what the `center` event
    /// says): its pixels are where `rows` say, and opening has marked the
    /// history seen.
    pub shown: bool,
    /// The panel holds the keyboard: keys sent now reach it.
    pub keyboard: bool,
    /// The edge the panel slides from: `top` or `bottom`.
    pub edge: &'static str,
    /// The side it sits on: `right` or `left`.
    pub side: &'static str,
    /// The output it shows on, once the compositor said (null otherwise).
    pub output: Option<String>,
    /// Logical pixels from the edges it is anchored to: top, right,
    /// bottom, left.
    pub margin: [u32; 4],
    /// The surface's logical size, once configured (null otherwise).
    pub size: Option<[u32; 2]>,
    /// How far the body is scrolled, logical pixels.
    pub scroll: u32,
    /// The keyboard's target, if any.
    pub focus: Option<TargetView>,
    /// Rows, top to bottom: the title row first.
    pub rows: Vec<RowView>,
}

/// One row.
#[derive(Debug, Serialize)]
pub struct RowView {
    /// `title`, `group`, `entry` or `empty`.
    pub kind: &'static str,
    /// The group's app (`group` and `entry` rows).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// The history entry's key (`entry` rows).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<u64>,
    /// An entry's summary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// A group's entry count.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    /// Whether a group is collapsed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collapsed: Option<bool>,
    /// Whether an entry is still open (its actions reach the app).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    pub rect: [i64; 4],
    pub visible: bool,
    pub targets: Vec<TargetView>,
}

/// One clickable thing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TargetView {
    /// `clear-all`, `dnd`, `group` (collapse or expand),
    /// `group-clear`, `entry` (go: focus its window and invoke
    /// `default`, else restore it as a card), `action` or `dismiss`
    /// (clear the entry).
    pub target: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<u64>,
    /// An action button's key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// An action button's label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Null for the focus (it names a target; its row has the rect).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rect: Option<[i64; 4]>,
}

impl TargetView {
    /// The view of `target`, without a rectangle.
    pub fn of(target: &Target) -> Self {
        let mut view = Self {
            target: "",
            app: None,
            entry: None,
            action: None,
            label: None,
            rect: None,
        };
        match target {
            Target::ClearAll => view.target = "clear-all",
            Target::Dnd => view.target = "dnd",
            Target::Group(app) => {
                view.target = "group";
                view.app = Some(app.clone());
            }
            Target::GroupClear(app) => {
                view.target = "group-clear";
                view.app = Some(app.clone());
            }
            Target::Entry(key) => {
                view.target = "entry";
                view.entry = Some(*key);
            }
            Target::Action(key, action) => {
                view.target = "action";
                view.entry = Some(*key);
                view.action = Some(action.clone());
            }
            Target::Dismiss(key) => {
                view.target = "dismiss";
                view.entry = Some(*key);
            }
        }
        view
    }
}

/// The rows of `panel` at `scroll`, the title row first.
pub fn rows(panel: &Panel, scroll: u32) -> Vec<RowView> {
    let rect = |r: crate::view::layout::Rect, dy: i64| {
        [
            i64::from(r.x),
            i64::from(r.y) + dy,
            i64::from(r.width),
            i64::from(r.height),
        ]
    };
    let mut out = Vec::with_capacity(panel.rows.len() + 1);
    let title = panel.frame;
    out.push(RowView {
        kind: "title",
        app: None,
        entry: None,
        summary: None,
        count: None,
        collapsed: None,
        open: None,
        rect: [
            i64::from(title.x),
            panel.header.title.baseline,
            i64::from(title.width),
            0,
        ],
        visible: true,
        targets: panel
            .header_targets
            .iter()
            .map(|(target, r)| TargetView {
                rect: Some(rect(*r, 0)),
                ..TargetView::of(target)
            })
            .collect(),
    });
    // The title row's box: from the frame's top to where the title area ends.
    if let Some(row) = out.first_mut() {
        let top = i64::from(title.y);
        row.rect = [
            i64::from(title.x),
            top,
            i64::from(title.width),
            i64::from(panel.header.bottom) - top,
        ];
    }
    let dy = i64::from(panel.body.y) - i64::from(scroll);
    let body = (
        i64::from(panel.body.y),
        i64::from(panel.body.y) + i64::from(panel.body.height),
    );
    let mut app: Option<String> = None;
    for row in &panel.rows {
        let r = rect(row.rect, dy);
        let visible = r[1] < body.1 && r[1] + r[3] > body.0;
        let mut view = RowView {
            kind: "empty",
            app: None,
            entry: None,
            summary: None,
            count: None,
            collapsed: None,
            open: None,
            rect: r,
            visible,
            targets: Vec::new(),
        };
        match &row.kind {
            RowKind::Empty(_) => {}
            RowKind::Group(group) => {
                view.kind = "group";
                app = Some(group.app.clone());
                view.app = Some(group.app.clone());
                view.collapsed = Some(group.collapsed);
                view.count = Some(group.entries);
            }
            RowKind::Entry(entry) => {
                view.kind = "entry";
                view.app = app.clone();
                view.entry = Some(entry.key);
                view.open = Some(entry.open);
                view.summary = Some(
                    entry
                        .summary
                        .runs
                        .iter()
                        .map(|run| run.text.as_str())
                        .collect(),
                );
            }
        }
        view.targets = row
            .targets
            .iter()
            .map(|(target, r)| {
                let mut target_view = TargetView {
                    rect: Some(rect(*r, dy)),
                    ..TargetView::of(target)
                };
                if let (Target::Action(_, key), RowKind::Entry(entry)) = (target, &row.kind) {
                    target_view.label = entry
                        .buttons
                        .iter()
                        .find(|button| &button.key == key)
                        .map(|button| button.label.clone());
                }
                target_view
            })
            .collect();
        out.push(view);
    }
    out
}

#[cfg(test)]
mod tests;
