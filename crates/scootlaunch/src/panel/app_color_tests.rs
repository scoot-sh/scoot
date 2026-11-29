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
    }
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
    let look = Look::default();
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

/// A window row's color is keyed on its `app_id`, so two windows of one
/// app share it whatever their titles; an app row's on its name.
#[test]
fn window_rows_take_their_app_ids_color() {
    let windows = crate::windows::to_entries(
        [
            (0, "Inbox - Mail", "thunderbird"),
            (1, "Drafts", "thunderbird"),
            (2, "", ""),
        ],
        &[],
    );
    let ui = Ui::open(windows, Frecency::empty(), 0, 10);
    let apps: Vec<&str> = (0..3).map(|row| ui.row_app(row)).collect();
    assert_eq!(
        apps.iter().filter(|app| **app == "thunderbird").count(),
        2,
        "{apps:?}"
    );
    assert!(apps.contains(&"Untitled"), "{apps:?}");
    assert_eq!(ui.row_app(99), "");
    let ui = Ui::open(vec![entry("Firefox")], Frecency::empty(), 0, 10);
    assert_eq!(ui.row_app(0), "Firefox");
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
    let (look, notes) = crate::look::parse("app-accent = false\n");
    assert!(notes.is_empty(), "{notes:?}");
    assert!(!look.app_accent && look.apps.is_none());
    let (look, notes) = crate::look::parse("app-accent = \"no\"\n");
    assert_eq!(notes.len(), 1, "{notes:?}");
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
        for (label, look) in [("off", plain()), ("on", Look::default())] {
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
