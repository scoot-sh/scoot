//! What a card's tile and image load, from fixture themes and entries.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;
use crate::bus::hints::Urgency;
use crate::bus::image::Image;

const SIDE: u32 = 36;
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];

fn png(path: &Path, [r, g, b]: [u8; 3]) {
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 8, 8);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer
        .write_image_data(&[r, g, b, 255].repeat(64))
        .expect("data");
    drop(writer);
    fs::write(path, out).expect("write");
}

/// A temp tree with an icon base (themes `Fixture` and `hicolor`) and a
/// data dir (desktop entries).
struct Rig {
    tmp: tempfile::TempDir,
    sources: Sources,
    /// Reads of the themes begun.
    reads: Arc<AtomicUsize>,
    /// A held read (`Rig::held`): tells when one has begun, lets it end.
    gate: Option<Gate>,
}

struct Gate {
    begun: Receiver<()>,
    release: Sender<()>,
}

const WAIT: Duration = Duration::from_secs(5);

impl Rig {
    fn new() -> Self {
        Self::build(false)
    }

    /// A rig whose reads of the themes wait for `release`.
    fn held() -> Self {
        Self::build(true)
    }

    fn build(held: bool) -> Self {
        let tmp = tempfile::tempdir().expect("tmp");
        let icons = tmp.path().join("icons");
        for theme in ["Fixture", "hicolor"] {
            fs::create_dir_all(icons.join(theme)).expect("mkdir");
            fs::write(
                icons.join(theme).join("index.theme"),
                "[Icon Theme]\nDirectories=48x48/apps,32x32/apps\n\n[48x48/apps]\nSize=48\n\
                 Type=Scalable\nMinSize=16\nMaxSize=256\n\n[32x32/apps]\nSize=32\nType=Fixed\n",
            )
            .expect("index");
        }
        // Something in each theme's directory, so none reads as empty.
        for theme in ["Fixture", "hicolor"] {
            png(&icons.join(theme).join("48x48/apps/filler.png"), BLUE);
        }
        let reads = Arc::new(AtomicUsize::new(0));
        let (begun, release, read) = {
            let (begun_tx, begun) = mpsc::channel();
            let (release, release_rx) = mpsc::channel::<()>();
            let release_rx = Mutex::new(release_rx);
            let reads = Arc::clone(&reads);
            let read: reader::ReadFn = Arc::new(move |theme, bases| {
                reads.fetch_add(1, Ordering::SeqCst);
                let _ = begun_tx.send(());
                if held {
                    let _ = release_rx.lock().expect("lock").recv_timeout(WAIT);
                }
                theme::Themes::read(theme, bases)
            });
            (begun, release, read)
        };
        let sources = Sources::with_read(vec![icons], vec![tmp.path().join("data")], read);
        let gate = Some(Gate { begun, release });
        Self {
            tmp,
            sources,
            reads,
            gate,
        }
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    /// Waits for a read of the themes to begin.
    fn begun(&self) {
        let gate = self.gate.as_ref().expect("gate");
        gate.begun.recv_timeout(WAIT).expect("a read begins");
    }

    /// Lets one held read end.
    fn release(&self) {
        let gate = self.gate.as_ref().expect("gate");
        gate.release.send(()).expect("release");
    }

    /// Waits until a read lands (a read the daemon no longer wants does
    /// not count), as the daemon's poll and its next turn would.
    fn settle(&mut self) -> bool {
        use rustix::event::{PollFd, PollFlags, Timespec, poll};
        let start = std::time::Instant::now();
        loop {
            let Some(left) = WAIT.checked_sub(start.elapsed()) else {
                return false;
            };
            let Some(fd) = self.sources.poll_fd() else {
                return false;
            };
            let mut fds = [PollFd::new(&fd, PollFlags::IN)];
            let spec = Timespec {
                tv_sec: left.as_secs() as i64,
                tv_nsec: i64::from(left.subsec_nanos()),
            };
            let _ = poll(&mut fds, Some(&spec));
            if self.sources.landed() {
                return true;
            }
        }
    }

    fn icon(&self, theme: &str, name: &str) -> PathBuf {
        self.tmp
            .path()
            .join("icons")
            .join(theme)
            .join("48x48/apps")
            .join(format!("{name}.png"))
    }

    fn entry(&self, id: &str, line: &str) {
        let dir = self.tmp.path().join("data/applications");
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(
            dir.join(format!("{id}.desktop")),
            format!("[Desktop Entry]\nType=Application\nName=A\n{line}\n"),
        )
        .expect("write");
    }

    fn load(&mut self, art: &mut Art, note: &Notification) -> bool {
        self.load_at(art, note, "Fixture", SIDE, SIDE)
    }

    /// Loads as the daemon's turns do: again when a read lands, until the
    /// card is no longer waiting on one. True when a picture changed.
    fn load_at(
        &mut self,
        art: &mut Art,
        note: &Notification,
        theme: &str,
        tile_side: u32,
        image_side: u32,
    ) -> bool {
        let mut changed = self.sources.load(art, note, theme, tile_side, image_side);
        for _ in 0..3 {
            if !waiting(art) {
                break;
            }
            assert!(self.settle(), "the read lands");
            changed |= self.sources.load(art, note, theme, tile_side, image_side);
        }
        changed
    }

    fn tile(&mut self, note: &Notification) -> Option<[u8; 3]> {
        let mut art = Art::default();
        self.load(&mut art, note);
        color(&art.tile)
    }
}

/// Whether a picture of the card waits on a read of the themes.
fn waiting(art: &Art) -> bool {
    [&art.tile_asked, &art.image_asked]
        .into_iter()
        .any(|asked| asked.as_ref().is_some_and(|asked| asked.awaiting.is_some()))
}

/// The picture's color, as RGB (the pixels are BGRA).
fn color(bits: &Option<crate::view::render::IconBits>) -> Option<[u8; 3]> {
    bits.as_ref().map(|bits| {
        let at = (bits.side * (bits.side / 2) + bits.side / 2) as usize * 4;
        [bits.pixels[at + 2], bits.pixels[at + 1], bits.pixels[at]]
    })
}

fn note(app_icon: &str, desktop_entry: &str) -> Notification {
    Notification {
        id: 1,
        app_name: "a".to_owned(),
        sender: ":1.1".to_owned(),
        icon: crate::model::store::classify_icon(app_icon),
        image: Icon::None,
        summary: String::new(),
        body: String::new(),
        plain_body: String::new(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        category: String::new(),
        desktop_entry: desktop_entry.to_owned(),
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

#[test]
fn a_theme_name_draws_from_the_theme_then_hicolor() {
    let mut rig = Rig::new();
    png(&rig.icon("hicolor", "firefox"), GREEN);
    png(&rig.icon("hicolor", "mail-unread"), GREEN);
    png(&rig.icon("Fixture", "mail-unread"), RED);
    assert_eq!(rig.tile(&note("firefox", "")), Some(GREEN));
    assert_eq!(rig.tile(&note("mail-unread", "")), Some(RED));
}

#[test]
fn an_empty_app_icon_takes_the_desktop_entrys_icon() {
    let mut rig = Rig::new();
    png(&rig.icon("hicolor", "mail-art"), RED);
    png(&rig.icon("hicolor", "org.example.Mail"), GREEN);
    rig.entry("org.example.Mail", "Icon=mail-art");
    assert_eq!(rig.tile(&note("", "org.example.Mail")), Some(RED));
    // An `app_icon` of its own wins.
    assert_eq!(
        rig.tile(&note("org.example.Mail", "org.example.Mail")),
        Some(GREEN)
    );
}

#[test]
fn an_entrys_icon_may_be_an_absolute_path() {
    let mut rig = Rig::new();
    let file = rig.tmp.path().join("vendor/logo.png");
    png(&file, BLUE);
    rig.entry("vendor", &format!("Icon={}", file.display()));
    assert_eq!(rig.tile(&note("", "vendor")), Some(BLUE));
}

#[test]
fn with_no_entry_or_no_icon_line_the_id_is_the_name() {
    let mut rig = Rig::new();
    png(&rig.icon("hicolor", "chat"), GREEN);
    assert_eq!(rig.tile(&note("", "chat")), Some(GREEN));
    rig.entry("chat", "");
    assert_eq!(rig.tile(&note("", "chat")), Some(GREEN));
}

#[test]
fn a_theme_name_image_path_draws_the_image() {
    let mut rig = Rig::new();
    png(&rig.icon("hicolor", "camera-photo"), BLUE);
    let mut shot = note("", "");
    shot.image = Icon::Name("camera-photo".to_owned());
    let mut art = Art::default();
    rig.load(&mut art, &shot);
    assert_eq!(color(&art.image), Some(BLUE));
    assert_eq!(art.tile, None);
}

#[test]
fn misses_and_hostile_hints_keep_the_letter_tile() {
    let mut rig = Rig::new();
    let dir = rig.icon("hicolor", "x").parent().expect("dir").to_owned();
    fs::create_dir_all(&dir).expect("mkdir");
    fs::write(dir.join("vector-only.svg"), "<svg/>").expect("svg");
    fs::write(dir.join("not-a-png.png"), "garbage").expect("write");
    rustix::fs::mkfifoat(
        rustix::fs::CWD,
        dir.join("pipe.png"),
        rustix::fs::Mode::RWXU,
    )
    .expect("mkfifo");
    for name in ["nothing", "vector-only", "not-a-png", "pipe"] {
        assert_eq!(rig.tile(&note(name, "")), None, "{name}");
        assert_eq!(rig.tile(&note("", name)), None, "entry {name}");
    }
    // A `desktop-entry` is a sender's string: never a path.
    let secret = rig.tmp.path().join("secret.png");
    png(&secret, RED);
    for entry in [secret.to_str().expect("utf-8"), "../../secret"] {
        assert_eq!(rig.tile(&note("", entry)), None, "{entry}");
    }
}

#[test]
fn a_replace_with_another_icon_draws_it_and_the_same_one_is_not_looked_up_again() {
    let mut rig = Rig::new();
    png(&rig.icon("hicolor", "volume-high"), GREEN);
    png(&rig.icon("hicolor", "volume-muted"), RED);
    let mut art = Art::default();
    rig.load(&mut art, &note("volume-high", ""));
    assert_eq!(color(&art.tile), Some(GREEN));
    rig.load(&mut art, &note("volume-muted", ""));
    assert_eq!(color(&art.tile), Some(RED));
    // Gone from disk: still drawn, so nothing read it again.
    fs::remove_file(rig.icon("hicolor", "volume-muted")).expect("remove");
    rig.load(&mut art, &note("volume-muted", ""));
    assert_eq!(color(&art.tile), Some(RED));
    // A replace to a miss drops the old picture.
    rig.load(&mut art, &note("nothing", ""));
    assert_eq!(art.tile, None);
}

#[test]
fn a_miss_is_remembered_until_the_theme_or_the_scale_changes() {
    let mut rig = Rig::new();
    let late = note("late", "");
    let mut art = Art::default();
    rig.load(&mut art, &late);
    png(&rig.icon("hicolor", "late"), GREEN);
    rig.load(&mut art, &late);
    assert_eq!(art.tile, None, "a miss is not walked again");
    rig.load_at(&mut art, &late, "Fixture", SIDE * 2, SIDE);
    assert_eq!(color(&art.tile), Some(GREEN), "a new scale looks again");
    png(&rig.icon("Other", "late"), RED);
    fs::write(
        rig.tmp.path().join("icons/Other/index.theme"),
        "[Icon Theme]\nDirectories=48x48/apps\n[48x48/apps]\nSize=72\n",
    )
    .expect("index");
    rig.load_at(&mut art, &late, "Other", SIDE * 2, SIDE);
    assert_eq!(color(&art.tile), Some(RED), "a new theme looks again");
}

#[test]
fn a_tile_name_that_misses_takes_the_desktop_entrys_icon() {
    let mut rig = Rig::new();
    png(&rig.icon("hicolor", "mail-art"), RED);
    rig.entry("org.example.Mail", "Icon=mail-art");
    assert_eq!(rig.tile(&note("nothing", "org.example.Mail")), Some(RED));
    assert_eq!(rig.tile(&note("nothing", "no-such-entry")), None);
}

#[test]
fn a_card_keeps_one_copy_of_the_senders_pixels() {
    let mut rig = Rig::new();
    let mut art = Art::default();
    let mut shown = note("", "");
    // Two arrivals of the same picture: two allocations, equal bytes.
    for _ in 0..2 {
        let pixels: std::sync::Arc<[u8]> = [9u8, 9, 9, 255].repeat(16).into();
        shown.image = Icon::Data(Image {
            width: 4,
            height: 4,
            pixels: pixels.clone(),
        });
        rig.load(&mut art, &shown);
        let Some(Icon::Data(kept)) = art.image_asked.as_ref().map(|asked| &asked.icon) else {
            panic!("remembered");
        };
        assert!(std::sync::Arc::ptr_eq(&kept.pixels, &pixels));
    }
}

#[test]
fn only_a_load_that_changes_a_picture_asks_for_a_draw() {
    let mut rig = Rig::new();
    png(&rig.icon("hicolor", "one"), GREEN);
    let mut art = Art::default();
    let mut draw = |art: &mut Art, icon: &str| rig.load(art, &note(icon, ""));
    assert!(draw(&mut art, "one"));
    assert!(!draw(&mut art, "one"));
    assert!(draw(&mut art, "nothing"), "back to the letter tile");
    assert!(!draw(&mut art, "nothing-else"), "still the letter tile");
    assert!(draw(&mut art, "one"));
    assert!(draw(&mut art, ""), "the pixels are dropped");
}

#[test]
fn a_new_picture_replaces_the_pixels_of_the_old_one() {
    let mut rig = Rig::new();
    let mut playing = note("", "");
    let mut art = Art::default();
    for (rgb, [r, g, b]) in [(RED, RED), (BLUE, BLUE)] {
        playing.image = Icon::Data(Image {
            width: 4,
            height: 4,
            pixels: [r, g, b, 255].repeat(16).into(),
        });
        rig.load(&mut art, &playing);
        assert_eq!(color(&art.image), Some(rgb));
    }
}

#[test]
fn a_file_that_has_gone_keeps_its_picture_across_scale_and_theme() {
    let mut rig = Rig::new();
    let file = rig.tmp.path().join("cover.png");
    let shown = note(file.to_str().expect("utf-8"), "");
    let mut art = Art::default();
    // Not written yet: a later change tries again, as before.
    rig.load(&mut art, &shown);
    assert_eq!(art.tile, None);
    png(&file, BLUE);
    rig.load(&mut art, &shown);
    assert_eq!(color(&art.tile), Some(BLUE));
    fs::remove_file(&file).expect("remove");
    rig.load_at(&mut art, &shown, "Other", SIDE * 2, SIDE * 2);
    assert_eq!(color(&art.tile), Some(BLUE));
}

/// Holds the read: the call that arrives while one is in flight returns
/// at once, the card keeps its letter tile, and the icon draws when the
/// read lands.
#[test]
fn a_theme_name_draws_when_the_read_lands_not_before() {
    let mut rig = Rig::held();
    png(&rig.icon("hicolor", "firefox"), GREEN);
    let mut art = Art::default();
    let shown = note("firefox", "");
    // The read has not ended and cannot until released: this returns.
    assert!(!rig.sources.load(&mut art, &shown, "Fixture", SIDE, SIDE));
    assert_eq!(art.tile, None, "the letter tile first");
    assert!(waiting(&art));
    rig.begun();
    assert!(!rig.sources.landed(), "nothing has landed yet");
    rig.release();
    assert!(rig.settle());
    assert!(
        rig.sources.load(&mut art, &shown, "Fixture", SIDE, SIDE),
        "the picture asks for a draw"
    );
    assert_eq!(color(&art.tile), Some(GREEN));
    assert!(!waiting(&art));
}

#[test]
fn a_burst_of_cards_costs_one_read_and_a_repeat_costs_none() {
    let mut rig = Rig::held();
    png(&rig.icon("hicolor", "firefox"), GREEN);
    let mut arts: Vec<Art> = (0..20).map(|_| Art::default()).collect();
    let shown = note("firefox", "");
    for art in &mut arts {
        rig.sources.load(art, &shown, "Fixture", SIDE, SIDE);
    }
    // Drawn again while it waits: still the one request.
    for art in &mut arts {
        assert!(!rig.sources.load(art, &shown, "Fixture", SIDE, SIDE));
    }
    rig.begun();
    rig.release();
    assert!(rig.settle());
    for art in &mut arts {
        assert!(rig.sources.load(art, &shown, "Fixture", SIDE, SIDE));
        assert_eq!(color(&art.tile), Some(GREEN));
    }
    // Repaints and replaces of what was answered look nothing up.
    for art in &mut arts {
        assert!(!rig.sources.load(art, &shown, "Fixture", SIDE, SIDE));
    }
    assert_eq!(rig.reads(), 1);
}

/// A read for a theme the look no longer names must never draw.
#[test]
fn a_read_for_a_theme_no_longer_wanted_draws_nothing() {
    let mut rig = Rig::held();
    png(&rig.icon("hicolor", "firefox"), GREEN);
    png(&rig.icon("Other", "firefox"), RED);
    fs::write(
        rig.tmp.path().join("icons/Other/index.theme"),
        "[Icon Theme]\nDirectories=48x48/apps\n[48x48/apps]\nSize=48\nType=Scalable\n\
         MinSize=16\nMaxSize=256\n",
    )
    .expect("index");
    let (mut first, mut second) = (Art::default(), Art::default());
    let shown = note("firefox", "");
    rig.sources.load(&mut first, &shown, "Fixture", SIDE, SIDE);
    rig.begun();
    // The look changed before the first read ended.
    rig.sources.load(&mut second, &shown, "Other", SIDE, SIDE);
    rig.release();
    // The worker takes the second read once the first is posted.
    rig.begun();
    assert!(!rig.sources.landed(), "the old theme's read is dropped");
    rig.sources.load(&mut second, &shown, "Other", SIDE, SIDE);
    assert_eq!(second.tile, None, "and draws nothing");
    rig.release();
    assert!(rig.settle());
    rig.sources.load(&mut second, &shown, "Other", SIDE, SIDE);
    assert_eq!(color(&second.tile), Some(RED));
    assert_eq!(rig.reads(), 2);
}

#[test]
fn a_miss_on_an_old_read_reads_again_off_the_loop_and_a_young_one_does_not() {
    let mut rig = Rig::new();
    let mut art = Art::default();
    let late = note("late", "");
    rig.sources.fresh = Duration::from_secs(3600);
    assert!(!rig.load(&mut art, &late));
    assert_eq!(rig.reads(), 1);
    // Installed where the first read found nothing to probe.
    png(
        &rig.tmp.path().join("icons/hicolor/32x32/apps/late.png"),
        GREEN,
    );
    let mut again = Art::default();
    assert!(!rig.load(&mut again, &late));
    assert_eq!(again.tile, None, "a young read is not read again");
    assert_eq!(rig.reads(), 1);
    // The read is now old: the miss asks, and the call does not wait.
    rig.sources.fresh = Duration::ZERO;
    let mut third = Art::default();
    assert!(!rig.sources.load(&mut third, &late, "Fixture", SIDE, SIDE));
    assert_eq!(third.tile, None);
    assert!(waiting(&third));
    assert!(rig.settle());
    assert!(rig.sources.load(&mut third, &late, "Fixture", SIDE, SIDE));
    assert_eq!(color(&third.tile), Some(GREEN));
    assert_eq!(rig.reads(), 2);
}

#[test]
fn a_path_never_waits_for_the_themes() {
    let mut rig = Rig::held();
    let file = rig.tmp.path().join("vendor/logo.png");
    png(&file, BLUE);
    let mut art = Art::default();
    assert!(rig.sources.load(
        &mut art,
        &note(file.to_str().expect("utf-8"), ""),
        "Fixture",
        SIDE,
        SIDE
    ));
    assert_eq!(color(&art.tile), Some(BLUE));
    // A desktop entry whose icon is a path: the same.
    rig.entry("vendor", &format!("Icon={}", file.display()));
    let mut by_entry = Art::default();
    assert!(
        rig.sources
            .load(&mut by_entry, &note("", "vendor"), "Fixture", SIDE, SIDE)
    );
    assert_eq!(color(&by_entry.tile), Some(BLUE));
    assert_eq!(rig.reads(), 0, "no theme was read");
}

/// The entry's picture waits for the same read: a card is never drawn
/// with the entry's icon first and the name's after.
#[test]
fn a_name_that_waits_does_not_fall_back_to_the_entry_before_the_read() {
    let mut rig = Rig::held();
    png(&rig.icon("hicolor", "named"), GREEN);
    png(&rig.icon("hicolor", "entry-art"), RED);
    rig.entry("app", "Icon=entry-art");
    let mut art = Art::default();
    let shown = note("named", "app");
    rig.sources.load(&mut art, &shown, "Fixture", SIDE, SIDE);
    assert_eq!(art.tile, None);
    rig.release();
    assert!(rig.settle());
    rig.sources.load(&mut art, &shown, "Fixture", SIDE, SIDE);
    assert_eq!(color(&art.tile), Some(GREEN));
}

/// The loop's half of the read: a landing asks the popup for the next
/// layout, once; the same state asks for nothing.
#[test]
fn a_landed_read_asks_the_popup_for_the_next_layout_once() {
    let rig = Rig::new();
    let icons = rig.tmp.path().join("icons");
    png(&rig.icon("hicolor", "x"), GREEN);
    let mut app = crate::popup::App::new(
        crate::config::Config::default(),
        crate::look::Look::default(),
    );
    app.sources = Sources::new(vec![icons], Vec::new());
    assert!(
        app.sources.poll_fd().is_none(),
        "no worker before a card asks"
    );
    app.refresh_due = false;
    assert!(!app.service_icons());
    assert!(!app.refresh_due);
    let mut art = Art::default();
    app.sources
        .load(&mut art, &note("x", ""), "hicolor", SIDE, SIDE);
    let fd = app.sources.poll_fd().expect("a read was asked for");
    let mut fds = [rustix::event::PollFd::new(
        &fd,
        rustix::event::PollFlags::IN,
    )];
    let wait = rustix::event::Timespec {
        tv_sec: 5,
        tv_nsec: 0,
    };
    rustix::event::poll(&mut fds, Some(&wait)).expect("poll");
    assert!(app.service_icons());
    assert!(app.refresh_due, "the cards that waited load again");
    app.refresh_due = false;
    assert!(!app.service_icons(), "taken once");
    assert!(!app.refresh_due);
}

#[test]
fn without_a_worker_the_themes_are_read_where_asked() {
    let mut rig = Rig::held();
    png(&rig.icon("hicolor", "firefox"), GREEN);
    rig.sources.no_worker = true;
    let mut art = Art::default();
    assert!(
        rig.sources
            .load(&mut art, &note("firefox", ""), "Fixture", SIDE, SIDE)
    );
    assert_eq!(color(&art.tile), Some(GREEN));
    assert!(rig.sources.poll_fd().is_none());
    assert_eq!(rig.reads(), 0, "the worker's read was never asked");
}

/// A worker that dies must not leave cards on their letter tiles or spin
/// the loop on a closed pipe.
#[test]
fn a_dead_worker_hands_the_reads_back_to_the_caller() {
    let mut rig = Rig::new();
    png(&rig.icon("hicolor", "firefox"), GREEN);
    let read: reader::ReadFn = Arc::new(|_, _| panic!("a read that dies (expected in this test)"));
    rig.sources = Sources::with_read(vec![rig.tmp.path().join("icons")], Vec::new(), read);
    let mut art = Art::default();
    let shown = note("firefox", "");
    assert!(!rig.sources.load(&mut art, &shown, "Fixture", SIDE, SIDE));
    assert!(waiting(&art));
    assert!(rig.settle(), "the closed pipe is taken as a landing");
    assert!(rig.sources.poll_fd().is_none(), "and polled no more");
    assert!(rig.sources.load(&mut art, &shown, "Fixture", SIDE, SIDE));
    assert_eq!(color(&art.tile), Some(GREEN));
}
