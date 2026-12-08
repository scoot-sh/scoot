//! The one timer's deadline: armed only while a visible card owes an
//! expiry or a relabel, disarmed otherwise.

use std::time::{Duration, Instant};

use super::{SourceKey, next_wake, wanted_source};
use crate::config::{Config, TimeStyle};
use crate::model::store::Notification;
use crate::popup::relabel_wait;
use crate::view::layout;

fn text() -> scootui::text::Text {
    crate::view::render::tests::make_text()
}

fn card(id: u32, created_ms: u64) -> Notification {
    let mut note = crate::view::render::tests::note(id, "Build finished", "ok");
    note.created_ms = created_ms;
    note
}

/// The relabel a stack owes, as the daemon reads it: none without a live
/// surface, none for a stack with nothing on it or only absolute times,
/// one at the label's boundary while a relative card shows.
#[test]
fn a_center_focus_wins_over_a_hovered_card() {
    assert_eq!(wanted_source(None, None), None);
    assert_eq!(wanted_source(Some(3), None), Some(SourceKey::Entry(3)));
    assert_eq!(wanted_source(None, Some(9)), Some(SourceKey::Card(9)));
    assert_eq!(
        wanted_source(Some(3), Some(9)),
        Some(SourceKey::Entry(3)),
        "the keyboard's row is the one being read"
    );
}

#[test]
fn the_timer_is_armed_only_while_a_visible_card_owes_a_relabel_or_an_expiry() {
    let text = text();
    let now_ms = 30_000;
    let shown = card(1, 10_000);
    let relative = layout::layout(&[&shown], &Config::default(), &text, 13.0, now_ms);
    // A card showing "now" owes its turn to "1m" at 70 s: 40 s from now,
    // plus the slack.
    let wait = relabel_wait(true, relative.relabel_ms, now_ms).expect("a relabel is owed");
    assert!(
        wait > Duration::from_secs(39) && wait <= Duration::from_millis(40_100),
        "{wait:?}"
    );
    // No surface (the last card left, the compositor hid it): nothing.
    assert_eq!(relabel_wait(false, relative.relabel_ms, now_ms), None);
    let empty = layout::layout(&[], &Config::default(), &text, 13.0, now_ms);
    assert_eq!(relabel_wait(true, empty.relabel_ms, now_ms), None);
    // Absolute times never change on their own.
    let absolute = Config {
        time_style: TimeStyle::Absolute,
        ..Config::default()
    };
    let fixed = layout::layout(&[&shown], &absolute, &text, 13.0, now_ms);
    assert_eq!(relabel_wait(true, fixed.relabel_ms, now_ms), None);
    // A card older than an hour shows the clock time: nothing owed.
    let old = card(2, 0);
    let late = layout::layout(&[&old], &Config::default(), &text, 13.0, 3_700_000);
    assert_eq!(relabel_wait(true, late.relabel_ms, 3_700_000), None);
    // A boundary already past waits the floor, never zero (no spin).
    let past = relabel_wait(true, Some(1_000), now_ms).unwrap();
    assert_eq!(past, Duration::from_millis(250));
    let soon = Instant::now() + Duration::from_secs(1);
    let later = soon + Duration::from_secs(5);
    assert_eq!(next_wake(None, None), None);
    assert_eq!(next_wake(Some(later), None), Some(later));
    assert_eq!(next_wake(None, Some(soon)), Some(soon));
    assert_eq!(next_wake(Some(later), Some(soon)), Some(soon));
}
