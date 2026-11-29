//! The quiet clock: a manual choice, quiet hours in the zone set, and the
//! wake it asks for.

use scoot_rt::tz::tzif::{Tz, days_from_civil};

use super::Quiet;
use crate::model::dnd::{Dnd, Source};
use crate::model::schedule::Schedule;

fn utc(hour: i64) -> i64 {
    days_from_civil(2026, 6, 1) * 86_400 + hour * 3600
}

#[test]
fn without_quiet_hours_nothing_wakes() {
    let mut quiet = Quiet::new(None);
    let status = quiet.refresh(utc(12));
    assert_eq!((status.dnd, status.source), (Dnd::Off, Source::Default));
    assert_eq!(quiet.wake(), None);
    quiet.choose(Dnd::On, utc(12));
    assert_eq!(quiet.refresh(utc(13)).dnd, Dnd::On);
    assert_eq!(
        quiet.wake(),
        None,
        "a choice without quiet hours never lapses"
    );
}

#[test]
fn quiet_hours_read_in_the_zone_set_and_wake_at_the_boundary() {
    let mut quiet = Quiet::new(Some(Schedule::parse("22:00", "07:00").unwrap()));
    quiet.set_tz(Tz::posix(b"JST-9").unwrap());
    // 13:00 UTC is 22:00 in Tokyo: on, until 07:00 JST (22:00 UTC).
    let status = quiet.refresh(utc(13));
    assert_eq!((status.dnd, status.source), (Dnd::On, Source::Schedule));
    assert_eq!(quiet.wake(), Some(utc(22)));
    assert_eq!(quiet.status(), status);
    quiet.set_schedule(None, utc(14));
    assert_eq!(quiet.refresh(utc(14)).dnd, Dnd::Off);
    assert_eq!(quiet.wake(), None);
}
