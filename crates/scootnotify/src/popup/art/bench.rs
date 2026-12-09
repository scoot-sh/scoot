//! The first-lookup cost of a theme icon, on a fixture the size of the real
//! `hicolor` (649 directories, a handful filled), on whatever filesystem
//! `SCOOT_ICON_BENCH_DIR` is on. Ignored: it measures, it asserts nothing.
//!
//! `SCOOT_ICON_BENCH_DIR=/dev/shm cargo test --release -p scootnotify \
//!     popup::art::bench -- --ignored --nocapture`
//!
//! The first number is how long `Sources::load` holds its caller on a card
//! that names a theme icon: what the daemon's loop waits for between the
//! bus call and the commit. The second is the wait until the icon is drawn
//! (the read on the worker, then the load that finds the file and decodes
//! it); the third is a card that names another icon once the themes are
//! read.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use super::*;
use crate::bus::hints::Urgency;

const TRIALS: usize = 30;
const SIDE: u32 = 36;

/// Directory names shaped like `hicolor`'s: 13 sizes by 12 contexts at
/// four scales, the scalable and symbolic trees, one more: 649.
fn dirs() -> Vec<String> {
    const CONTEXTS: [&str; 12] = [
        "actions",
        "apps",
        "categories",
        "devices",
        "emblems",
        "emotes",
        "filesystems",
        "intl",
        "legacy",
        "mimetypes",
        "places",
        "status",
    ];
    let mut out = Vec::new();
    for scale in 1..=4 {
        for size in [16, 22, 24, 32, 36, 48, 64, 72, 96, 128, 192, 256, 512] {
            for context in CONTEXTS {
                out.push(if scale == 1 {
                    format!("{size}x{size}/{context}")
                } else {
                    format!("{size}x{size}@{scale}/{context}")
                });
            }
        }
    }
    for tree in ["scalable", "symbolic"] {
        out.extend(CONTEXTS.iter().map(|context| format!("{tree}/{context}")));
    }
    out.push("scalable-up-to-32/apps".to_owned());
    out
}

fn png(path: &Path) {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 8, 8);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer
        .write_image_data(&[255, 0, 0, 255].repeat(64))
        .expect("data");
    drop(writer);
    fs::write(path, out).expect("write");
}

/// Two themes of 649 directories each (`hicolor` and `Bench`, which
/// inherits it), eight of them filled, the icon in `hicolor`.
fn fixture(icons: &Path) {
    let dirs = dirs();
    assert_eq!(dirs.len(), 649);
    for theme in ["Bench", "hicolor"] {
        let root = icons.join(theme);
        for dir in &dirs {
            fs::create_dir_all(root.join(dir)).expect("mkdir");
        }
        let mut index = format!("[Icon Theme]\nDirectories={}\n", dirs.join(","));
        if theme == "Bench" {
            index.push_str("Inherits=hicolor\n");
        }
        for dir in &dirs {
            index.push_str(&format!("\n[{dir}]\nSize=48\nType=Fixed\n"));
        }
        fs::write(root.join("index.theme"), index).expect("index");
    }
    let hicolor = icons.join("hicolor");
    for dir in [
        "16x16/status",
        "22x22/actions",
        "32x32/apps",
        "36x36/apps",
        "48x48/apps",
        "64x64/apps",
        "128x128/apps",
        "256x256/apps",
    ] {
        png(&hicolor.join(dir).join("bench-icon.png"));
        png(&hicolor.join(dir).join("filler.png"));
    }
}

fn note(icon: &str) -> Notification {
    Notification {
        id: 1,
        app_name: "a".to_owned(),
        sender: ":1.1".to_owned(),
        icon: crate::model::store::classify_icon(icon),
        image: Icon::None,
        summary: String::new(),
        body: String::new(),
        plain_body: String::new(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        category: String::new(),
        desktop_entry: String::new(),
        transient: false,
        resident: false,
        keep_history: true,
        output: None,
        value: None,
        seq: 1,
        timeout_ms: None,
        created_ms: 0,
        shown_ms: None,
        origin: Vec::new(),
        clock: crate::model::expiry::Clock::waiting(),
    }
}

fn summary(label: &str, mut times: Vec<Duration>) {
    times.sort();
    let at = |q: f64| times[((times.len() - 1) as f64 * q).round() as usize];
    eprintln!(
        "{label}: n={} min {:.3} ms  median {:.3} ms  p95 {:.3} ms  max {:.3} ms",
        times.len(),
        at(0.0).as_secs_f64() * 1e3,
        at(0.5).as_secs_f64() * 1e3,
        at(0.95).as_secs_f64() * 1e3,
        at(1.0).as_secs_f64() * 1e3,
    );
}

#[test]
#[ignore = "measures; run by hand (see the module doc)"]
fn first_lookup_cost() {
    let parent = std::env::var_os("SCOOT_ICON_BENCH_DIR")
        .map(PathBuf::from)
        .expect("SCOOT_ICON_BENCH_DIR names the directory to build the fixture in");
    let tmp = tempfile::Builder::new()
        .prefix("scootnotify-icon-bench")
        .tempdir_in(parent)
        .expect("tempdir");
    let icons = tmp.path().join("icons");
    fixture(&icons);
    let (mut first, mut drawn, mut later) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..TRIALS {
        let mut sources = Sources::new(vec![icons.clone()], vec![]);
        let mut art = Art::default();
        let start = Instant::now();
        let shown = note("bench-icon");
        sources.load(&mut art, &shown, "Bench", SIDE, SIDE);
        first.push(start.elapsed());
        // The loop's next turns: wait for the read, then load again.
        let mut waited = 0;
        while art.tile.is_none() {
            let fd = sources.poll_fd().expect("a read was asked for");
            let mut fds = [rustix::event::PollFd::new(
                &fd,
                rustix::event::PollFlags::IN,
            )];
            let _ = rustix::event::poll(&mut fds, None);
            if sources.landed() {
                sources.load(&mut art, &shown, "Bench", SIDE, SIDE);
            }
            waited += 1;
            assert!(waited < 100, "the icon never drew");
        }
        drawn.push(start.elapsed());
        // A second, other name, once the themes are known.
        let mut art = Art::default();
        let start = Instant::now();
        sources.load(&mut art, &note("filler"), "Bench", SIDE, SIDE);
        later.push(start.elapsed());
    }
    summary("load, themes not yet read", first);
    summary("icon drawn, from the call", drawn);
    summary("load, themes read     ", later);
}
