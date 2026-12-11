//! What reading the user's picture costs at start-up: `avatar::load`
//! (open, read, decode, crop to the kept square) for each login given,
//! then scaling it for the 64 px avatar at 1x and 2x.
//!
//! `cargo run --release -p scootlock --example bench_avatar -- DIR LOGIN...`

use std::path::Path;
use std::time::Instant;

use scootlock::avatar;

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("usage: bench_avatar DIR LOGIN...");
    for login in args {
        let runs = 5;
        let t = Instant::now();
        let mut picture = None;
        for _ in 0..runs {
            picture = Some(avatar::load(Path::new(&dir), login.as_bytes()));
        }
        let load_ms = t.elapsed().as_secs_f64() * 1000.0 / runs as f64;
        match picture {
            Some(Ok(mut picture)) => {
                let t = Instant::now();
                picture.prepare(64);
                picture.prepare(128);
                let prepare_ms = t.elapsed().as_secs_f64() * 1000.0;
                println!(
                    "{login}: load {load_ms:.1} ms; scale for 64 and 128 px {prepare_ms:.2} ms"
                );
            }
            Some(Err(why)) => println!("{login}: refused in {load_ms:.1} ms: {why:?}"),
            None => {}
        }
    }
}
