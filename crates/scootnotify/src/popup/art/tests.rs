//! What a card's tile and image load, from fixture themes and entries.

use std::fs;
use std::path::Path;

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
}

impl Rig {
    fn new() -> Self {
        let tmp = tempfile::tempdir().expect("tmp");
        let icons = tmp.path().join("icons");
        for theme in ["Fixture", "hicolor"] {
            fs::create_dir_all(icons.join(theme)).expect("mkdir");
            fs::write(
                icons.join(theme).join("index.theme"),
                "[Icon Theme]\nDirectories=48x48/apps\n\n[48x48/apps]\nSize=48\nType=Scalable\n\
                 MinSize=16\nMaxSize=256\n",
            )
            .expect("index");
        }
        // Something in each theme's directory, so none reads as empty.
        for theme in ["Fixture", "hicolor"] {
            png(&icons.join(theme).join("48x48/apps/filler.png"), BLUE);
        }
        let sources = Sources {
            icon_bases: vec![icons],
            data_dirs: vec![tmp.path().join("data")],
            lookup: Lookup::default(),
        };
        Self { tmp, sources }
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

    fn load(&mut self, art: &mut Art, note: &Notification) {
        self.sources.load(art, note, "Fixture", SIDE, SIDE);
    }

    fn tile(&mut self, note: &Notification) -> Option<[u8; 3]> {
        let mut art = Art::default();
        self.load(&mut art, note);
        color(&art.tile)
    }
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
    rig.sources.load(&mut art, &late, "Fixture", SIDE * 2, SIDE);
    assert_eq!(color(&art.tile), Some(GREEN), "a new scale looks again");
    png(&rig.icon("Other", "late"), RED);
    fs::write(
        rig.tmp.path().join("icons/Other/index.theme"),
        "[Icon Theme]\nDirectories=48x48/apps\n[48x48/apps]\nSize=72\n",
    )
    .expect("index");
    rig.sources.load(&mut art, &late, "Other", SIDE * 2, SIDE);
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
    let mut draw = |art: &mut Art, icon: &str| {
        rig.sources
            .load(art, &note(icon, ""), "Fixture", SIDE, SIDE)
    };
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
    rig.sources
        .load(&mut art, &shown, "Other", SIDE * 2, SIDE * 2);
    assert_eq!(color(&art.tile), Some(BLUE));
}
