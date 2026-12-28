//! The selection rule against the cases the lab reads too
//! (`lab/tests/fixtures/wallpaper-variants.json`), the times of day and
//! their boundaries, daylight-saving days included.

use scoot_rt::tz::tzif::{Tz, days_from_civil};

use super::*;

#[derive(serde::Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[derive(serde::Deserialize)]
struct Case {
    name: String,
    variants: Vec<CaseVariant>,
    now: CaseWhen,
    pick: Option<String>,
}

#[derive(serde::Deserialize)]
struct CaseVariant {
    name: String,
    when: CaseWhen,
}

#[derive(serde::Deserialize, Default)]
struct CaseWhen {
    scheme: Option<String>,
    time: Option<String>,
    season: Option<String>,
}

impl CaseWhen {
    fn conditions(&self) -> Conditions<'_> {
        Conditions {
            scheme: self.scheme.as_deref(),
            time: self.time.as_deref(),
            season: self.season.as_deref(),
        }
    }
}

#[test]
fn the_selection_rule_picks_what_the_lab_picks_in_every_shared_case() {
    let cases: Cases = serde_json::from_str(include_str!(
        "../../../../lab/tests/fixtures/wallpaper-variants.json"
    ))
    .expect("cases parse");
    assert!(cases.cases.len() > 10);
    for case in &cases.cases {
        let picked = select(
            case.variants.iter().map(|v| v.when.conditions()),
            case.now.conditions(),
        )
        .map(|i| case.variants[i].name.as_str());
        assert_eq!(picked, case.pick.as_deref(), "{}", case.name);
    }
}

fn utc(year: i64, month: u32, day: u32, hour: i64, minute: i64) -> i64 {
    days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60
}

fn eastern() -> Tz {
    Tz::posix(b"EST5EDT,M3.2.0,M11.1.0").expect("a POSIX zone")
}

#[test]
fn the_default_times_are_six_eight_eighteen_and_twenty() {
    let times = Times::default();
    let tz = Tz::utc();
    for (hour, minute, want) in [
        (0, 0, TimeOfDay::Night),
        (5, 59, TimeOfDay::Night),
        (6, 0, TimeOfDay::Dawn),
        (7, 59, TimeOfDay::Dawn),
        (8, 0, TimeOfDay::Day),
        (17, 59, TimeOfDay::Day),
        (18, 0, TimeOfDay::Dusk),
        (19, 59, TimeOfDay::Dusk),
        (20, 0, TimeOfDay::Night),
        (23, 59, TimeOfDay::Night),
    ] {
        let (time, _) = times.at(&tz, utc(2026, 6, 1, hour, minute));
        assert_eq!(time, want, "{hour:02}:{minute:02}");
    }
}

#[test]
fn the_next_boundary_is_the_next_time_of_day_to_start() {
    let times = Times::default();
    let tz = Tz::utc();
    assert_eq!(
        times.at(&tz, utc(2026, 6, 1, 12, 0)).1,
        utc(2026, 6, 1, 18, 0)
    );
    assert_eq!(
        times.at(&tz, utc(2026, 6, 1, 18, 0)).1,
        utc(2026, 6, 1, 20, 0)
    );
    // Across midnight: the night runs to tomorrow's dawn.
    assert_eq!(
        times.at(&tz, utc(2026, 6, 1, 21, 0)).1,
        utc(2026, 6, 2, 6, 0)
    );
}

#[test]
fn a_boundary_in_the_skipped_hour_falls_when_the_clock_jumps() {
    // 2026-03-08 in US Eastern: 02:00 EST jumps to 03:00 EDT at 07:00 UTC.
    let times = Times::parse(&[("dawn", "02:30")]).expect("valid times");
    let tz = eastern();
    let (time, next) = times.at(&tz, utc(2026, 3, 8, 6, 59));
    assert_eq!(time, TimeOfDay::Night);
    assert_eq!(
        next,
        utc(2026, 3, 8, 7, 0),
        "02:30 never exists: dawn at 03:00"
    );
    assert_eq!(times.at(&tz, utc(2026, 3, 8, 7, 0)).0, TimeOfDay::Dawn);
}

#[test]
fn a_boundary_in_the_repeated_hour_falls_once() {
    // 2026-11-01 in US Eastern: 01:30 happens at 05:30 and again at 06:30 UTC.
    let times = Times::parse(&[("dawn", "01:30")]).expect("valid times");
    let tz = eastern();
    assert_eq!(
        times.at(&tz, utc(2026, 11, 1, 5, 29)).1,
        utc(2026, 11, 1, 5, 30)
    );
    // The repeated 01:30 is still dawn, not a second boundary.
    let (time, next) = times.at(&tz, utc(2026, 11, 1, 6, 31));
    assert_eq!(time, TimeOfDay::Dawn);
    // Day at 08:00 EST, 13:00 UTC.
    assert_eq!(next, utc(2026, 11, 1, 13, 0));
}

#[test]
fn times_take_the_defaults_for_what_they_leave_out() {
    let times = Times::parse(&[("night", "21:30")]).expect("valid times");
    let tz = Tz::utc();
    assert_eq!(times.at(&tz, utc(2026, 6, 1, 21, 0)).0, TimeOfDay::Dusk);
    assert_eq!(times.at(&tz, utc(2026, 6, 1, 21, 30)).0, TimeOfDay::Night);
    assert_eq!(times.at(&tz, utc(2026, 6, 1, 7, 0)).0, TimeOfDay::Dawn);
}

#[test]
fn times_out_of_order_or_malformed_are_refused() {
    assert!(matches!(
        Times::parse(&[("dawn", "09:00")]),
        Err(TimesError::Order)
    ));
    assert!(matches!(
        Times::parse(&[("dusk", "20:00")]),
        Err(TimesError::Order)
    ));
    assert!(matches!(
        Times::parse(&[("night", "7pm")]),
        Err(TimesError::Malformed { key: "night", .. })
    ));
    assert!(matches!(
        Times::parse(&[("night", "24:00")]),
        Err(TimesError::Malformed { .. })
    ));
}

#[test]
fn far_instants_answer_without_panicking() {
    let times = Times::default();
    for t in [i64::MIN, i64::MAX, 0, -1] {
        let (_, next) = times.at(&eastern(), t);
        let _ = next;
    }
}
