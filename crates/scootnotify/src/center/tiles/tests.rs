//! What a group's tile draws, from fixture themes and desktop entries.

use std::fs;
use std::path::Path;
use std::time::Duration;

use super::*;
use crate::center::groups::group;
use crate::center::test_support::{entry, history};
use crate::model::history::{History, HistoryEntry};

const SIDE: u32 = 36;
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WAIT: Duration = Duration::from_secs(5);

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

/// A temp tree: an icon base with the theme `hicolor` holding `red` and
/// `blue`, a data dir with desktop entries, and the sources over both.
struct Rig {
    tmp: tempfile::TempDir,
    sources: Sources,
    tiles: Vec<Tile>,
}

impl Rig {
    fn new() -> Self {
        let tmp = tempfile::tempdir().expect("tmp");
        let theme = tmp.path().join("icons/hicolor");
        fs::create_dir_all(&theme).expect("mkdir");
        fs::write(
            theme.join("index.theme"),
            "[Icon Theme]\nDirectories=48x48/apps\n\n[48x48/apps]\nSize=48\nType=Fixed\n",
        )
        .expect("index");
        png(&theme.join("48x48/apps/red.png"), RED);
        png(&theme.join("48x48/apps/blue.png"), BLUE);
        let sources = Sources::new(
            vec![tmp.path().join("icons")],
            vec![tmp.path().join("data")],
        );
        Self {
            tmp,
            sources,
            tiles: Vec::new(),
        }
    }

    /// A desktop entry `id` whose `Icon=` is `icon`.
    fn desktop(&self, id: &str, icon: &str) {
        let dir = self.tmp.path().join("data/applications");
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(
            dir.join(format!("{id}.desktop")),
            format!("[Desktop Entry]\nType=Application\nName=A\nIcon={icon}\n"),
        )
        .expect("write");
    }

    /// Waits until a read of the themes lands, as the daemon's poll does.
    fn settle(&mut self) {
        use rustix::event::{PollFd, PollFlags, Timespec, poll};
        let fd = self.sources.poll_fd().expect("a read was asked for");
        let spec = Timespec {
            tv_sec: WAIT.as_secs() as i64,
            tv_nsec: 0,
        };
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        let _ = poll(&mut fds, Some(&spec));
        assert!(self.sources.landed(), "the read lands");
    }

    /// One layout's load, then again after the read lands while a tile
    /// waits on it, as the daemon's turns do.
    fn load(&mut self, history: &History, side: u32) -> bool {
        let groups = group(history);
        let mut changed = load(&mut self.tiles, &groups, &mut self.sources, "hicolor", side);
        for _ in 0..3 {
            if !self.waiting() {
                break;
            }
            self.settle();
            changed |= load(&mut self.tiles, &groups, &mut self.sources, "hicolor", side);
        }
        changed
    }

    fn waiting(&self) -> bool {
        self.tiles.iter().any(|tile| {
            tile.asked
                .as_ref()
                .is_some_and(|asked| asked.awaiting.is_some())
        })
    }

    /// The center pixel of `app`'s tile, as RGB (the pixels are BGRA).
    fn color(&self, app: &str) -> Option<[u8; 3]> {
        let bits = self
            .tiles
            .iter()
            .find(|tile| tile.app == app)?
            .bits
            .as_ref()?;
        let at = (bits.side * (bits.side / 2) + bits.side / 2) as usize * 4;
        Some([bits.pixels[at + 2], bits.pixels[at + 1], bits.pixels[at]])
    }
}

/// An entry of `app` with the tile icon `tile` and desktop entry `id`.
fn named(app: &str, tile: Option<IconName>, id: &str) -> HistoryEntry {
    HistoryEntry {
        tile,
        desktop_entry: id.to_owned(),
        ..entry(app, "s", false, &[], true)
    }
}

fn name(name: &str) -> Option<IconName> {
    Some(IconName::Name(name.to_owned()))
}

#[test]
fn a_theme_icon_the_app_named_is_the_groups_tile() {
    let mut rig = Rig::new();
    let ring = history(vec![named("Chat", name("red"), "")]);
    assert!(rig.load(&ring, SIDE), "a picture changed");
    assert_eq!(rig.color("Chat"), Some(RED));
}

#[test]
fn an_app_with_no_icon_takes_its_desktop_entrys() {
    let mut rig = Rig::new();
    rig.desktop("org.example.Mail", "blue");
    let ring = history(vec![named("Mail", None, "org.example.Mail")]);
    rig.load(&ring, SIDE);
    assert_eq!(rig.color("Mail"), Some(BLUE));
}

#[test]
fn a_name_nothing_has_falls_back_to_the_desktop_entry_then_the_letter() {
    let mut rig = Rig::new();
    rig.desktop("org.example.Mail", "blue");
    let ring = history(vec![
        named("Mail", name("no-such-icon"), "org.example.Mail"),
        named("Other", name("no-such-icon"), ""),
        named("Bare", None, ""),
    ]);
    rig.load(&ring, SIDE);
    assert_eq!(rig.color("Mail"), Some(BLUE), "the entry's icon");
    assert_eq!(rig.color("Other"), None, "a miss is the letter");
    assert_eq!(rig.color("Bare"), None, "no icon is the letter");
}

/// A card that carried a photo kept it in `icon`: only the app's own icon
/// (`tile`) is the group's, so a photo is never the app's.
#[test]
fn a_picture_the_card_carried_is_not_the_apps_icon() {
    let mut rig = Rig::new();
    let photo = rig.tmp.path().join("photo.png");
    png(&photo, GREEN);
    let ring = history(vec![HistoryEntry {
        icon: Some(IconName::Path(photo.to_string_lossy().into_owned())),
        ..named("Chat", None, "")
    }]);
    rig.load(&ring, SIDE);
    assert_eq!(rig.color("Chat"), None);
}

#[test]
fn the_newest_entry_that_names_an_icon_keys_the_tile() {
    let mut rig = Rig::new();
    // Oldest first: red, then blue, then one that names nothing.
    let ring = history(vec![
        named("Chat", name("red"), ""),
        named("Chat", name("blue"), ""),
        named("Chat", None, ""),
    ]);
    rig.load(&ring, SIDE);
    assert_eq!(rig.color("Chat"), Some(BLUE));
}

/// The first read of the themes runs off the loop: the tile is the letter
/// until it lands, then the icon, and nothing blocks in between.
#[test]
fn the_letter_draws_until_the_read_lands_then_the_icon() {
    let mut rig = Rig::new();
    let ring = history(vec![named("Chat", name("red"), "")]);
    let groups = group(&ring);
    let early = load(&mut rig.tiles, &groups, &mut rig.sources, "hicolor", SIDE);
    assert!(!early, "nothing to draw yet");
    assert_eq!(rig.color("Chat"), None);
    assert!(rig.waiting(), "the tile waits on the read");
    rig.settle();
    let late = load(&mut rig.tiles, &groups, &mut rig.sources, "hicolor", SIDE);
    assert!(late, "the landing is a change to draw");
    assert_eq!(rig.color("Chat"), Some(RED));
}

#[test]
fn a_load_that_nothing_changed_costs_no_lookup() {
    let mut rig = Rig::new();
    let ring = history(vec![
        named("Chat", name("red"), ""),
        named("Quiet", None, ""),
    ]);
    rig.load(&ring, SIDE);
    let reads = rig.sources.reads();
    let groups = group(&ring);
    let (changed, allocs) = scootbg_mem::count_allocations(|| {
        load(&mut rig.tiles, &groups, &mut rig.sources, "hicolor", SIDE)
    });
    assert!(!changed);
    assert_eq!(rig.sources.reads(), reads, "no read asked for");
    // Only the lookup key (`Icon::Name`) is built again; no file is read.
    assert!(allocs <= 4, "{allocs} allocations for an unchanged load");
    assert_eq!(rig.color("Chat"), Some(RED));
}

#[test]
fn a_new_decode_side_loads_the_picture_again() {
    let mut rig = Rig::new();
    let ring = history(vec![named("Chat", name("red"), "")]);
    rig.load(&ring, SIDE);
    assert_eq!(rig.tiles[0].bits.as_ref().map(|bits| bits.side), Some(SIDE));
    assert!(rig.load(&ring, 72), "the new side decodes again");
    assert_eq!(rig.tiles[0].bits.as_ref().map(|bits| bits.side), Some(72));
}

#[test]
fn a_new_icon_for_the_app_replaces_the_old_pixels() {
    let mut rig = Rig::new();
    rig.load(&history(vec![named("Chat", name("red"), "")]), SIDE);
    assert_eq!(rig.color("Chat"), Some(RED));
    rig.load(
        &history(vec![
            named("Chat", name("red"), ""),
            named("Chat", name("blue"), ""),
        ]),
        SIDE,
    );
    assert_eq!(rig.color("Chat"), Some(BLUE));
    // Its only entry now names nothing: back to the letter, no stale icon.
    rig.load(&history(vec![named("Chat", None, "")]), SIDE);
    assert_eq!(rig.color("Chat"), None);
}

#[test]
fn keep_drops_the_pictures_of_groups_that_left() {
    let mut rig = Rig::new();
    let both = history(vec![
        named("Chat", name("red"), ""),
        named("Mail", name("blue"), ""),
    ]);
    rig.load(&both, SIDE);
    assert_eq!(rig.tiles.len(), 2);
    let chat = history(vec![named("Chat", name("red"), "")]);
    keep(&mut rig.tiles, &group(&chat));
    assert_eq!(rig.tiles.len(), 1);
    assert_eq!(rig.color("Chat"), Some(RED));
}

#[test]
fn a_hostile_desktop_entry_id_draws_the_letter() {
    let mut rig = Rig::new();
    rig.desktop("evil", "red");
    let ring = history(vec![named("Chat", None, "../evil")]);
    rig.load(&ring, SIDE);
    assert_eq!(rig.color("Chat"), None, "an id is a name, never a path");
}

/// What opening the panel pays for icons: the first load of a full ring (64
/// groups, each its own 48 px PNG) once the themes are read, then the same
/// layout again (every group asked and unchanged). Ignored: it measures,
/// it asserts only the unchanged load's cost.
///
/// `cargo test --release -p scootnotify center::tiles::tests::bench -- --ignored --nocapture`
#[test]
#[ignore = "measures"]
fn bench_a_full_ring_of_distinct_icons() {
    let mut rig = Rig::new();
    let theme = rig.tmp.path().join("icons/hicolor/48x48/apps");
    let mut entries = Vec::new();
    for i in 0..64 {
        png(&theme.join(format!("app{i}.png")), [i as u8 * 3, 90, 200]);
        entries.push(named(&format!("App{i}"), name(&format!("app{i}")), ""));
    }
    let ring = history(entries);
    let groups = group(&ring);
    // Ask once so the read is done before the clock starts.
    load(&mut rig.tiles, &groups, &mut rig.sources, "hicolor", 72);
    rig.settle();
    let start = std::time::Instant::now();
    load(&mut rig.tiles, &groups, &mut rig.sources, "hicolor", 72);
    let first = start.elapsed();
    assert_eq!(
        rig.tiles.iter().filter(|tile| tile.bits.is_some()).count(),
        64
    );
    let trials = 200;
    let start = std::time::Instant::now();
    for _ in 0..trials {
        load(&mut rig.tiles, &groups, &mut rig.sources, "hicolor", 72);
    }
    let again = start.elapsed() / trials;
    println!("64 groups: first load {first:?}, unchanged load {again:?}");
    assert!(
        again < Duration::from_millis(1),
        "{again:?} for an unchanged load"
    );
}
