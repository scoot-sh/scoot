//! Shared fixtures for the center's tests: a history built entry by entry,
//! and the seven-segment test font.

use ab_glyph::{FontArc, FontVec};
use scootui::text::Text;

use crate::bus::hints::Urgency;
use crate::bus::notify::Action;
use crate::model::history::{History, HistoryEntry};

pub fn text() -> Text {
    Text::new(FontArc::new(
        FontVec::try_from_vec(scootui::testfont::build()).expect("the test font"),
    ))
}

/// One entry: `open` with `actions`, unseen unless `seen`.
pub fn entry(app: &str, summary: &str, open: bool, actions: &[&str], seen: bool) -> HistoryEntry {
    HistoryEntry {
        key: 0,
        id: 1,
        open,
        sender: if open {
            String::from(":1.1")
        } else {
            String::new()
        },
        actions: actions
            .iter()
            .map(|key| Action {
                key: (*key).to_owned(),
                label: key.to_uppercase(),
            })
            .collect(),
        resident: false,
        app_name: app.to_owned(),
        summary: summary.to_owned(),
        body: String::from(
            "a body long enough to wrap onto a second line of the panel, and past it",
        ),
        urgency: Urgency::Normal,
        category: String::new(),
        desktop_entry: String::new(),
        icon: None,
        tile: None,
        value: None,
        origin: Vec::new(),
        created_ms: 1_000,
        seen,
    }
}

/// A history of `entries`, oldest first, keys 1 up.
pub fn history(entries: Vec<HistoryEntry>) -> History {
    let mut history = History::default();
    for entry in entries {
        history.push(entry, 256, drop);
    }
    history
}

/// The sample the screenshots use: two Signal (open, with actions), two
/// foot, one Calendar, oldest first.
pub fn sample() -> History {
    history(vec![
        entry("foot", "cargo build", false, &[], true),
        entry("Calendar", "Standup", false, &[], true),
        entry("foot", "cargo nextest", false, &[], false),
        entry("Signal", "Maya", true, &["reply", "read", "default"], false),
        entry("Signal", "Maya again", true, &["reply"], false),
    ])
}
