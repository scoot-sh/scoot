//! The hold test: DND starts off, toggles, and names itself; quiet hours
//! and a manual choice decide it together.

use scoot_rt::tz::tzif::{Tz, days_from_civil};

use super::{Control, Dnd, Source};
use crate::model::schedule::Schedule;

fn utc(day: u32, hour: i64, minute: i64) -> i64 {
    days_from_civil(2026, 6, day) * 86_400 + hour * 3600 + minute * 60
}

fn night() -> Option<Schedule> {
    Some(Schedule::parse("22:00", "07:00").unwrap())
}

#[test]
fn dnd_starts_off_and_toggles() {
    assert_eq!(Dnd::default(), Dnd::Off);
    assert_eq!(Dnd::Off.name(), "off");
    assert_eq!(Dnd::On.name(), "on");
    assert!(!Dnd::Off.holds());
    assert!(Dnd::On.holds());
    assert_eq!(Dnd::On.flipped(), Dnd::Off);
}

#[test]
fn without_quiet_hours_a_choice_holds_until_the_next() {
    let tz = Tz::utc();
    let mut control = Control::new(None);
    let status = control.evaluate(&tz, 0);
    assert_eq!(
        (status.dnd, status.source, status.until),
        (Dnd::Off, Source::Default, None)
    );
    control.set_manual(Dnd::On, &tz, 100);
    let status = control.evaluate(&tz, i64::MAX / 2);
    assert_eq!(
        (status.dnd, status.source, status.until),
        (Dnd::On, Source::Manual, None)
    );
}

#[test]
fn quiet_hours_turn_it_on_and_off() {
    let tz = Tz::utc();
    let mut control = Control::new(night());
    let evening = control.evaluate(&tz, utc(1, 21, 0));
    assert_eq!((evening.dnd, evening.source), (Dnd::Off, Source::Schedule));
    assert_eq!(evening.until, Some(utc(1, 22, 0)));
    let late = control.evaluate(&tz, utc(1, 23, 0));
    assert_eq!(late.dnd, Dnd::On);
    assert_eq!(late.until, Some(utc(2, 7, 0)));
}

#[test]
fn a_manual_off_inside_quiet_hours_lasts_until_they_end_and_on_until_the_next_start() {
    let tz = Tz::utc();
    let mut control = Control::new(night());
    control.set_manual(Dnd::Off, &tz, utc(1, 23, 0));
    let status = control.evaluate(&tz, utc(2, 3, 0));
    assert_eq!((status.dnd, status.source), (Dnd::Off, Source::Manual));
    // Quiet hours end at 07:00 and agree with the choice: the mode next
    // changes at their next start.
    assert_eq!(status.until, Some(utc(2, 22, 0)));
    let after = control.evaluate(&tz, utc(2, 7, 0));
    assert_eq!((after.dnd, after.source), (Dnd::Off, Source::Schedule));
    assert_eq!(control.evaluate(&tz, utc(2, 22, 0)).dnd, Dnd::On);
}

#[test]
fn a_manual_on_before_quiet_hours_is_carried_through_them() {
    let tz = Tz::utc();
    let mut control = Control::new(night());
    control.set_manual(Dnd::On, &tz, utc(1, 18, 0));
    let status = control.evaluate(&tz, utc(1, 19, 0));
    assert_eq!((status.dnd, status.source), (Dnd::On, Source::Manual));
    assert_eq!(status.until, Some(utc(2, 7, 0)), "on until quiet hours end");
    let night = control.evaluate(&tz, utc(1, 23, 0));
    assert_eq!((night.dnd, night.source), (Dnd::On, Source::Schedule));
    assert_eq!(control.evaluate(&tz, utc(2, 7, 0)).dnd, Dnd::Off);
}

#[test]
fn a_manual_off_before_quiet_hours_lapses_at_their_start() {
    let tz = Tz::utc();
    let mut control = Control::new(night());
    control.set_manual(Dnd::Off, &tz, utc(1, 18, 0));
    let status = control.evaluate(&tz, utc(1, 19, 0));
    assert_eq!(status.until, Some(utc(1, 22, 0)));
    assert_eq!(control.evaluate(&tz, utc(1, 22, 0)).dnd, Dnd::On);
}

#[test]
fn a_reload_keeps_the_choice_and_moves_its_lapse() {
    let tz = Tz::utc();
    let mut control = Control::new(night());
    control.set_manual(Dnd::On, &tz, utc(1, 12, 0));
    control.set_schedule(
        Some(Schedule::parse("13:00", "14:00").unwrap()),
        &tz,
        utc(1, 12, 0),
    );
    let status = control.evaluate(&tz, utc(1, 12, 30));
    assert_eq!((status.dnd, status.source), (Dnd::On, Source::Manual));
    assert_eq!(status.until, Some(utc(1, 14, 0)));
    // Quiet hours removed: the choice holds for good.
    control.set_schedule(None, &tz, utc(1, 12, 30));
    let status = control.evaluate(&tz, utc(9, 0, 0));
    assert_eq!(
        (status.dnd, status.source, status.until),
        (Dnd::On, Source::Manual, None)
    );
}

#[test]
fn a_reload_drops_a_choice_that_lapsed_unevaluated() {
    let tz = Tz::utc();
    let mut control = Control::new(night());
    control.set_manual(Dnd::Off, &tz, utc(1, 6, 0));
    assert_eq!(control.manual_lapse(), Some(utc(1, 7, 0)));
    // No evaluation between the 07:00 lapse and a 12:00 reload.
    control.set_schedule(
        Some(Schedule::parse("10:00", "14:00").unwrap()),
        &tz,
        utc(1, 12, 0),
    );
    assert_eq!(control.manual_lapse(), None);
    let status = control.evaluate(&tz, utc(1, 12, 0));
    assert_eq!((status.dnd, status.source), (Dnd::On, Source::Schedule));
    // A choice still in force survives a reload, re-lapsing on the new hours.
    control.set_manual(Dnd::Off, &tz, utc(1, 12, 0));
    control.set_schedule(night(), &tz, utc(1, 13, 0));
    assert_eq!(control.manual_lapse(), Some(utc(1, 22, 0)));
}
