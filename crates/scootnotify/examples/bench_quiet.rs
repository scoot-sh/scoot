//! Times do-not-disturb's per-turn check: what the daemon's loop pays each
//! turn (animation frames included) while quiet hours are set.
//!
//! ```sh
//! cargo run --release -p scootnotify --example bench_quiet -- [/path/to/tzif]
//! ```
//!
//! Reads the zone from the path given (else `/etc/localtime`, else UTC),
//! sets quiet hours 22:00 to 07:00, and prints the median and 95th
//! percentile of one `Quiet::refresh` in nanoseconds, over turns 16 ms
//! apart (a frame's worth). Dev tooling only: never part of the shipped
//! binary.

use std::time::Instant;

use scoot_rt::tz::tzif::Tz;
use scootnotify::model::schedule::Schedule;
use scootnotify::quiet::Quiet;

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| String::from("/etc/localtime"));
    let tz = std::fs::read(&path)
        .ok()
        .and_then(|data| Tz::parse(&data).ok())
        .unwrap_or_else(Tz::utc);
    let schedule = Schedule::parse("22:00", "07:00").expect("a schedule");
    let mut quiet = Quiet::new(Some(schedule));
    quiet.set_tz(tz);
    // 2026-11-29 12:00 UTC: mid-afternoon, hours from either boundary.
    let start = 1_796_040_000_i64;
    let turns = 200_000;
    let mut samples = Vec::with_capacity(turns);
    let mut sink = 0_u64;
    for turn in 0..turns {
        // A turn every 16 ms: the clock advances one second every ~60.
        let now = start + (turn as i64 * 16) / 1000;
        let begin = Instant::now();
        let status = quiet.refresh(now);
        samples.push(begin.elapsed().as_nanos() as u64);
        sink = sink.wrapping_add(u64::from(status.until.is_some()));
    }
    samples.sort_unstable();
    let at = |q: f64| samples[((samples.len() - 1) as f64 * q) as usize];
    println!(
        "zone {path}: Quiet::refresh p50 {} ns, p95 {} ns ({turns} turns, {sink} with an until)",
        at(0.5),
        at(0.95)
    );
}
