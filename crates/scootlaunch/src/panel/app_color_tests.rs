//! App colors in the launcher: a letter tile takes its app's color, the
//! selected row carries the app's wash on its left and is the plain
//! selection fill past the wash's reach, and `app-accent = false` draws
//! exactly the plain panel.

use scootui::density::Scale;

use super::bytes_tests::{plain, test_text};
use super::*;
use crate::rank::frecency::Frecency;

fn entry(name: &str) -> Entry {
    Entry {
        id: format!("{name}.desktop"),
        name: name.to_owned(),
        generic_name: None,
        comment: None,
        keywords: Vec::new(),
        icon: None,
        exec: vec!["x".to_owned()],
        terminal: false,
        dbus_activatable: false,
        actions: Vec::new(),
        path: PathBuf::from("/usr/share/applications/x.desktop"),
        workdir: None,
        startup_wm_class: None,
        hidden: None,
        app: None,
    }
}

/// The default look as an open settles it: app colors on, the palette
/// built from its final surface and foreground.
fn settled() -> Look {
    let mut look = Look::default();
    look.settle();
    look
}

const APPS: [&str; 3] = ["foot", "Firefox", "Spotify"];

/// The rows' labels in the order the list shows them.
fn labels() -> Vec<String> {
    let ui = Ui::open(APPS.map(entry).to_vec(), Frecency::empty(), 0, 10);
    (0..APPS.len())
        .map(|row| ui.row_label(row).to_owned())
        .collect()
}

/// The panel at `scale` over `APPS`, first row selected: the bytes, the
/// buffer's width and the layout.
fn paint(look: &Look, scale: Scale) -> (Vec<u8>, u32, Layout) {
    let dir = tempfile::tempdir().expect("tmp");
    let mut text = test_text(dir.path());
    let mut icons = crate::icons::Cache::default();
    let ui = Ui::open(APPS.map(entry).to_vec(), Frecency::empty(), 0, 10);
    let rows = 5;
    let logical = Layout::new(look.font_size_px, look.radius, Scale::Integer(1));
    let width = (30.0 * look.font_size_px) as u32;
    let height = logical.height(rows);
    let (width_d, height_d) = (scale_len(width, scale), scale_len(height, scale));
    let mut pixels = vec![0u8; width_d as usize * height_d as usize * 4];
    let view = PanelView {
        ui: &ui,
        look,
        width,
        height,
        rows,
        shown: rows,
        error: None,
        empty_text: "empty",
        scale,
        icon_theme: "Fixture",
        icon_bases: &[],
    };
    paint_panel(
        &mut pixels,
        (width_d, height_d),
        &view,
        &mut text,
        &mut icons,
        None,
    );
    (pixels, width_d, device_layout(look, scale, height, rows))
}

fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = (y as usize * width as usize + x as usize) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

fn bgra(color: scootui::color::Color) -> [u8; 4] {
    color.argb8888(255).to_le_bytes()
}

#[test]
fn tiles_take_their_apps_color_and_the_selected_row_its_wash() {
    let look = settled();
    for scale in [Scale::Integer(1), Scale::Fractional(150), Scale::Integer(2)] {
        let (pixels, width, layout) = paint(&look, scale);
        let width_d = width;
        let labels = labels();
        // Rows 1 and 2 are not selected: each tile's top edge, above the
        // letter, is its app's color.
        for slot in [1, 2] {
            let tile = layout.icon(layout.row(width_d, slot));
            let own = look
                .app_color(&labels[slot as usize])
                .expect("app colors on")
                .fill;
            assert_eq!(
                pixel(&pixels, width, tile.x + tile.width / 2, tile.y + 1),
                bgra(own),
                "scale {scale} {}",
                labels[slot as usize]
            );
        }
        // The selected row: washed at its left, the plain fill past the
        // wash's reach.
        let row = layout.row(width_d, 0);
        let mid = row.y + row.height / 2;
        let fill = bgra(look.selection_fill());
        let (wash, alpha) = look
            .row_wash(&labels[0], row.width, layout.text_x(row) - row.x)
            .expect("the default look keeps a wash");
        assert!(alpha > 0);
        let left = pixel(&pixels, width, row.x + 1, mid);
        assert_ne!(left, fill, "scale {scale}: the wash shows at the left");
        let washed = look.selection_fill().mix(wash, alpha);
        for (got, want) in left.iter().zip(bgra(washed)).take(3) {
            assert!(
                got.abs_diff(want) <= 6,
                "scale {scale}: {left:?} vs {washed}"
            );
        }
        let past = row.x + scootui::surface::wash_reach(row.width) + 2;
        assert_eq!(pixel(&pixels, width, past, mid), fill, "scale {scale}");
        assert_eq!(
            pixel(&pixels, width, row.right() - 2, mid),
            fill,
            "scale {scale}"
        );
    }
}

/// One identity for an app wherever it shows: its launcher row (the
/// desktop id), its windows (`app_id` through the desktop id it names, or
/// itself) and its notifications (`desktop-entry`, else the app name) all
/// read one color. Files is `org.gnome.Nautilus.desktop`; Visual Studio
/// Code is `code.desktop`.
#[test]
fn an_app_reads_one_color_from_its_row_its_windows_and_its_notifications() {
    let look = settled();
    let mut files = entry("Files");
    files.id = "org.gnome.Nautilus.desktop".to_owned();
    let mut code = entry("Visual Studio Code");
    code.id = "code.desktop".to_owned();
    code.startup_wm_class = Some("Code".to_owned());
    let apps = vec![files, code];
    let ui = Ui::open(apps.clone(), Frecency::empty(), 0, 10);
    let row = |name: &str| {
        (0..2)
            .find(|&row| ui.row_label(row) == name)
            .map(|row| ui.row_app(row).to_owned())
            .expect("the row")
    };
    let windows = crate::windows::to_entries(
        [
            (0, "Home", "org.gnome.Nautilus"),
            (1, "Downloads", "nautilus"),
            (2, "main.rs", "Code"),
            (3, "", ""),
        ],
        &apps,
    );
    let wins = Ui::open(windows, Frecency::empty(), 0, 10);
    let win = |title: &str| {
        (0..4)
            .find(|&row| wins.row_label(row) == title)
            .map(|row| wins.row_app(row).to_owned())
            .expect("the window row")
    };
    let color = |key: &str| look.app_color(key).expect("a color");
    // Files: the row, both windows, and a notification sending
    // app_name "Files" with desktop-entry "org.gnome.Nautilus".
    let files_color = color(&row("Files"));
    for key in [
        win("Home"),
        win("Downloads"),
        "org.gnome.Nautilus".into(),
        "nautilus".into(),
    ] {
        assert_eq!(color(&key), files_color, "{key}");
    }
    // Visual Studio Code: the row, its window (app_id Code, its
    // StartupWMClass), and a notification with desktop-entry "code".
    let code_color = color(&row("Visual Studio Code"));
    for key in [win("main.rs"), "code".into(), "code.desktop".into()] {
        assert_eq!(color(&key), code_color, "{key}");
    }
    assert_ne!(files_color, code_color);
    // A window with neither title nor app_id goes by its name.
    assert_eq!(win("Untitled"), "Untitled");
    assert_eq!(ui.row_app(99), "");
}

/// A run row keys on its command, never its `run:` id: `firefox` is
/// Firefox's red, and `python3.12` keys on its whole name, not on "12".
#[test]
fn run_rows_key_on_their_command() {
    let look = settled();
    let ui = Ui::open(
        crate::run::to_entries(&["firefox".to_owned(), "python3.12".to_owned()]),
        Frecency::empty(),
        0,
        10,
    );
    let key = |name: &str| {
        (0..2)
            .find(|&row| ui.row_label(row) == name)
            .map(|row| ui.row_app(row).to_owned())
            .expect("the row")
    };
    assert_eq!(key("firefox"), "firefox");
    assert_eq!(
        look.app_color(&key("firefox")),
        look.app_color("org.mozilla.firefox")
    );
    assert_eq!(
        scootui::app_color::app_hue(&key("firefox")),
        15,
        "Firefox's listed hue"
    );
    assert_eq!(key("python3.12"), "python3.12");
    assert_eq!(
        scootui::app_color::app_key(&key("python3.12")),
        "python3.12"
    );
}

/// The selected row's wash keys on the window's app, never its title: two
/// windows of one `app_id` under different titles wash in the same color.
#[test]
fn a_window_rows_wash_follows_its_app_id_not_its_title() {
    let look = settled();
    let titles = ["Inbox - Mail", "Drafts"];
    // The titles alone would color differently: the test means something.
    assert_ne!(look.app_color(titles[0]), look.app_color(titles[1]));
    let dir = tempfile::tempdir().expect("tmp");
    let mut text = test_text(dir.path());
    let mut icons = crate::icons::Cache::default();
    let rows = crate::windows::to_entries(
        [(0, titles[0], "thunderbird"), (1, titles[1], "thunderbird")],
        &[],
    );
    let mut ui = Ui::open(rows, Frecency::empty(), 0, 10);
    let scale = Scale::Integer(1);
    let logical = Layout::new(look.font_size_px, look.radius, scale);
    let (width, height) = ((30.0 * look.font_size_px) as u32, logical.height(5));
    let layout = device_layout(&look, scale, height, 5);
    let mut washed = Vec::new();
    for slot in 0..2u32 {
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        let view = PanelView {
            ui: &ui,
            look: &look,
            width,
            height,
            rows: 5,
            shown: 5,
            error: None,
            empty_text: "empty",
            scale,
            icon_theme: "Fixture",
            icon_bases: &[],
        };
        paint_panel(
            &mut pixels,
            (width, height),
            &view,
            &mut text,
            &mut icons,
            None,
        );
        let row = layout.row(width, slot);
        washed.push(pixel(&pixels, width, row.x + 1, row.y + row.height / 2));
        ui.key(scootui::entry::KEY_DOWN, false, "");
    }
    assert_eq!(washed[0], washed[1], "one app, one wash");
    assert_ne!(washed[0], bgra(look.selection_fill()), "the wash is drawn");
    let (wash, alpha) = look
        .row_wash("thunderbird", layout.row(width, 0).width, 0)
        .expect("a wash");
    let want = bgra(look.selection_fill().mix(wash, alpha));
    for (got, want) in washed[0].iter().zip(want).take(3) {
        assert!(got.abs_diff(want) <= 6, "{washed:?} vs {want:?}");
    }
}

#[test]
fn app_accent_off_draws_the_plain_panel() {
    let off = plain();
    let (pixels, width, layout) = paint(&off, Scale::Integer(1));
    let row = layout.row(width, 0);
    let mid = row.y + row.height / 2;
    assert_eq!(
        pixel(&pixels, width, row.x + 1, mid),
        bgra(off.selection_fill())
    );
    let tile = layout.icon(layout.row(width, 1));
    assert_eq!(
        pixel(&pixels, width, tile.x + tile.width / 2, tile.y + 1),
        bgra(off.theme.accent)
    );
    // Parsed from a fragment, the key turns them off too.
    let (mut look, notes) = crate::look::parse("app-accent = false\n");
    assert!(notes.is_empty(), "{notes:?}");
    look.settle();
    assert!(!look.app_accent && look.apps.is_none());
    let (mut look, notes) = crate::look::parse("app-accent = \"no\"\n");
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(look.apps.is_none(), "no palette before the open settles it");
    look.settle();
    assert!(look.app_accent && look.apps.is_some());
}

/// The paint cost of app colors: the panel painted with them on (tiles
/// from the palette, the selected row's wash) and off (the plain panel,
/// byte-identical to the panel before app colors, as `bytes_tests`
/// pins), at 1x and 2x, 8 rows. Ignored: run in release for numbers,
/// `cargo test --release -p scootlaunch bench_app_colors -- --ignored
/// --nocapture`.
#[test]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
fn bench_app_colors() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut text = test_text(dir.path());
    let mut icons = crate::icons::Cache::default();
    let names = [
        "Firefox",
        "Foot",
        "Files",
        "Claude",
        "Code",
        "Spotify",
        "Calculator",
        "Slack",
    ];
    let ui = Ui::open(names.map(entry).to_vec(), Frecency::empty(), 0, 10);
    for scale in [Scale::Integer(1), Scale::Integer(2)] {
        for (label, look) in [("off", plain()), ("on", settled())] {
            let rows = 8;
            let logical = Layout::new(look.font_size_px, look.radius, Scale::Integer(1));
            let width = (30.0 * look.font_size_px) as u32;
            let height = logical.height(rows);
            let (width_d, height_d) = (scale_len(width, scale), scale_len(height, scale));
            let mut pixels = vec![0u8; width_d as usize * height_d as usize * 4];
            let view = PanelView {
                ui: &ui,
                look: &look,
                width,
                height,
                rows,
                shown: rows,
                error: None,
                empty_text: "empty",
                scale,
                icon_theme: "Fixture",
                icon_bases: &[],
            };
            let mut times = Vec::with_capacity(400);
            for i in 0..450 {
                let start = std::time::Instant::now();
                paint_panel(
                    &mut pixels,
                    (width_d, height_d),
                    &view,
                    &mut text,
                    &mut icons,
                    None,
                );
                if i >= 50 {
                    times.push(start.elapsed().as_nanos() as u64);
                }
            }
            times.sort_unstable();
            println!(
                "scale {scale} app colors {label}: median {} us, p95 {} us",
                times[times.len() / 2] / 1000,
                times[times.len() * 95 / 100] / 1000
            );
        }
    }
}
