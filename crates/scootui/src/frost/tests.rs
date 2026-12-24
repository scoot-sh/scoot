use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;

use super::*;
use crate::backdrop::{HEADER, MAGIC, VERSION};
use crate::color::Color;

const ON: Settings = Settings {
    frosted: true,
    tint: 204,
    blur: 0,
};

/// Backdrops over a flat `color` picture for output `DP-1`, 400×200
/// logical, in a scratch runtime directory.
fn backdrops(name: &str, color: [u8; 3]) -> (PathBuf, Backdrops) {
    let parent = std::env::temp_dir().join(format!("scootui-frost-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&parent);
    let dir = parent.join("scootbg-t.backdrop");
    fs::create_dir_all(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    let mut bytes = Vec::with_capacity(HEADER + 40 * 20 * 4);
    for field in [u32::from_le_bytes(MAGIC), VERSION, 400, 200, 40, 20] {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
    for _ in 0..40 * 20 {
        bytes.extend_from_slice(&[color[0], color[1], color[2], 255]);
    }
    let file = dir.join("output-7.bgra");
    fs::write(&file, bytes).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(dir.join("index"), format!("DP-1\t{}\n", file.display())).unwrap();
    fs::set_permissions(dir.join("index"), fs::Permissions::from_mode(0o600)).unwrap();
    let backdrops = Backdrops::at(parent.clone(), OsString::from("scootbg-t.backdrop"), 0);
    (parent, backdrops)
}

const RECT: Rect = Rect {
    x: 2,
    y: 2,
    width: 16,
    height: 8,
};
const PLACE: Place = Place {
    x: 100.0,
    y: 50.0,
    scale: 1.0,
};

/// The surface's fill in these tests.
const INK: Color = Color {
    r: 200,
    g: 100,
    b: 50,
};

fn center(buffer: &[u8]) -> [u8; 4] {
    let i = (5 * 20 + 10) * 4;
    [buffer[i], buffer[i + 1], buffer[i + 2], buffer[i + 3]]
}

#[test]
fn frosted_paints_the_backdrop_and_asks_for_the_tint() {
    let (parent, backdrops) = backdrops("on", [10, 20, 30]);
    let mut frost = Frost::with_backdrops(ON, backdrops);
    let mut buffer = vec![0; 20 * 12 * 4];
    let mut canvas = Canvas::new(&mut buffer, 20, 12).unwrap();
    let fill = frost.fill(
        &mut canvas,
        RECT,
        4,
        Some("DP-1"),
        Some(PLACE),
        230,
        (INK, INK),
    );
    assert_eq!(
        fill,
        Fill {
            alpha: 204,
            opaque: true,
            frosted: true
        }
    );
    // The fill at 204/255 over the backdrop, mixed in one pass: opaque.
    let mix =
        |fill: u8, under: u8| ((u32::from(fill) * 204 + u32::from(under) * 51 + 127) / 255) as u8;
    let [b, g, r, a] = center(&buffer);
    assert_eq!(a, 255);
    for (got, want) in [(b, mix(50, 10)), (g, mix(100, 20)), (r, mix(200, 30))] {
        assert!(got.abs_diff(want) <= 1, "{got} {want}");
    }
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn without_a_backdrop_or_a_place_the_flat_fill_stands() {
    let (parent, backdrops) = backdrops("flat", [10, 20, 30]);
    let mut frost = Frost::with_backdrops(ON, backdrops);
    let mut buffer = vec![0; 20 * 12 * 4];
    let mut canvas = Canvas::new(&mut buffer, 20, 12).unwrap();
    let flat = Fill {
        alpha: 230,
        opaque: false,
        frosted: false,
    };
    assert_eq!(
        frost.fill(
            &mut canvas,
            RECT,
            4,
            Some("HDMI-A-1"),
            Some(PLACE),
            230,
            (INK, INK)
        ),
        flat
    );
    assert_eq!(
        frost.fill(&mut canvas, RECT, 4, None, Some(PLACE), 230, (INK, INK)),
        flat
    );
    assert_eq!(
        frost.fill(&mut canvas, RECT, 4, Some("DP-1"), None, 230, (INK, INK)),
        flat
    );
    assert!(
        frost
            .fill(&mut canvas, RECT, 4, None, None, 255, (INK, INK))
            .opaque
    );
    // Off: nothing read, the flat fill.
    let mut off = Frost::detached(Settings::OFF);
    assert_eq!(
        off.fill(
            &mut canvas,
            RECT,
            4,
            Some("DP-1"),
            Some(PLACE),
            230,
            (INK, INK)
        ),
        flat
    );
    // The flat fill is exactly the gradient fill an unfrosted surface paints.
    let mut plain = vec![0; 20 * 12 * 4];
    let mut reference = Canvas::new(&mut plain, 20, 12).unwrap();
    reference.fill_rounded_gradient(RECT, 4, INK, INK, 230);
    let mut once = vec![0; 20 * 12 * 4];
    let mut canvas = Canvas::new(&mut once, 20, 12).unwrap();
    off.fill(&mut canvas, RECT, 4, None, None, 230, (INK, INK));
    assert_eq!(once, plain, "byte for byte");
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn reduced_transparency_is_opaque_and_paints_no_backdrop() {
    let (parent, backdrops) = backdrops("reduce", [10, 20, 30]);
    let mut frost = Frost::with_backdrops(ON, backdrops);
    frost.set_reduce_transparency(true);
    assert!(!frost.frosting());
    let mut buffer = vec![0; 20 * 12 * 4];
    let mut canvas = Canvas::new(&mut buffer, 20, 12).unwrap();
    let fill = frost.fill(
        &mut canvas,
        RECT,
        4,
        Some("DP-1"),
        Some(PLACE),
        120,
        (INK, INK),
    );
    assert_eq!(
        fill,
        Fill {
            alpha: 255,
            opaque: true,
            frosted: false
        }
    );
    assert_eq!(
        center(&buffer),
        [50, 100, 200, 255],
        "the plain fill, opaque, no backdrop"
    );
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn turning_frosting_off_drops_the_backdrops() {
    let (parent, backdrops) = backdrops("drop", [1, 1, 1]);
    let mut frost = Frost::with_backdrops(ON, backdrops);
    assert!(frost.frosting());
    assert_eq!(
        frost.area("DP-1").map(|a| (a.width, a.height)),
        Some((400, 200))
    );
    frost.set_settings(Settings::OFF);
    assert!(!frost.frosting());
    assert_eq!(frost.fds().count(), 0, "no watch, no link");
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn a_layer_surface_is_placed_as_layer_shell_places_it() {
    let area = Area {
        x: 0,
        y: 44,
        width: 1920,
        height: 1036,
    };
    let top_right = Edges {
        top: true,
        right: true,
        ..Edges::default()
    };
    let place = layer_place(top_right, [12, 12, 0, 0], (400, 300), area, 2.0);
    assert_eq!((place.x, place.y, place.scale), (1508.0, 56.0, 2.0));
    let bottom_left = Edges {
        bottom: true,
        left: true,
        ..Edges::default()
    };
    let place = layer_place(bottom_left, [0, 0, 8, 8], (400, 300), area, 1.0);
    assert_eq!((place.x, place.y), (8.0, 44.0 + 1036.0 - 300.0 - 8.0));
    // Neither edge, or both: centered in the area.
    let place = layer_place(Edges::default(), [0; 4], (400, 300), area, 1.0);
    assert_eq!((place.x, place.y), (760.0, 44.0 + 368.0));
    let all = Edges {
        top: true,
        bottom: true,
        left: true,
        right: true,
    };
    let place = layer_place(all, [0; 4], (1920, 1036), area, 1.0);
    assert_eq!((place.x, place.y), (0.0, 44.0));
    // Larger than the area: off its edge, never an overflow.
    let place = layer_place(top_right, [u32::MAX; 4], (u32::MAX, u32::MAX), area, 1.0);
    assert!(place.x.is_finite() && place.y.is_finite());
}

#[test]
fn the_outputs_reply_gives_each_output_s_usable_area() {
    let reply = r#"{"type":"outputs","outputs":[
        {"id":1,"name":"DP-1","rect":{"x":1920,"y":0,"width":2560,"height":1440},
         "usable":{"x":1920,"y":40,"width":2560,"height":1400}},
        {"id":2,"name":"old","rect":{"x":0,"y":0,"width":1920,"height":1080},
         "usable":{"x":0,"y":0,"width":0,"height":0}},
        {"id":3,"rect":{"x":0,"y":0,"width":1,"height":1}}
    ]}"#
    .replace('\n', "");
    let areas = areas_of(&reply).unwrap();
    assert_eq!(
        areas,
        vec![
            (
                "DP-1".to_string(),
                Area {
                    x: 0,
                    y: 40,
                    width: 2560,
                    height: 1400
                }
            ),
            (
                "old".to_string(),
                Area {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080
                }
            ),
        ],
        "a nameless output is skipped; the all-zero sentinel is the whole output"
    );
    assert!(areas_of(r#"{"type":"error","message":"no"}"#).is_none());
    assert!(areas_of("not json").is_none());
}

#[test]
fn subscription_lines_are_read_for_the_setting_alone() {
    assert_eq!(
        event_of(br#"{"type":"subscribed","events":["accessibility"]}"#),
        Ok(None)
    );
    assert_eq!(
        event_of(br#"{"type":"accessibility","reduce_transparency":true}"#),
        Ok(Some(true))
    );
    assert_eq!(
        event_of(br#"{"type":"accessibility","reduce_transparency":false}"#),
        Ok(Some(false))
    );
    assert_eq!(
        event_of(br#"{"type":"error","message":"unknown variant"}"#),
        Err(Refused)
    );
    assert_eq!(event_of(b"garbage"), Ok(None));
}

#[test]
fn the_subscribe_line_is_what_scoot_ipc_encodes() {
    let request = scoot_ipc::Request::Subscribe {
        events: vec![scoot_ipc::EventKind::Accessibility],
    };
    let mut line = serde_json::to_string(&request).unwrap();
    line.push('\n');
    assert_eq!(line, SUBSCRIBE);
}

#[test]
fn the_link_follows_scoot_and_lets_go_when_it_goes() {
    let dir = std::env::temp_dir().join(format!("scootui-frost-link-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scoot.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let mut frost = Frost::detached(Settings::OFF);
    frost.link = Link::open(&path);
    assert!(frost.link.is_some());
    let (mut scoot, _) = listener.accept().unwrap();
    let mut asked = [0_u8; 128];
    let read = std::io::Read::read(&mut scoot, &mut asked).unwrap();
    assert_eq!(&asked[..read], SUBSCRIBE.as_bytes());
    assert!(!frost.service(), "nothing sent yet");
    scoot
        .write_all(b"{\"type\":\"subscribed\",\"events\":[\"accessibility\"]}\n{\"type\":\"accessi")
        .unwrap();
    assert!(!frost.service(), "a reply and half an event");
    scoot
        .write_all(b"bility\",\"reduce_transparency\":true}\n")
        .unwrap();
    assert!(frost.service());
    assert!(frost.reduce_transparency());
    assert!(!frost.service(), "the same value again is no change");
    scoot_rt::test_support::hang_up(scoot);
    assert!(frost.service());
    assert!(!frost.reduce_transparency());
    assert!(frost.link.is_none());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_unlinked_frost_never_dials_scoot() {
    let dir = std::env::temp_dir().join(format!("scootui-frost-unlinked-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scoot.sock");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut frost = Frost::live(Settings::OFF, Some(path.clone()), false);
    assert_eq!(frost.fds().count(), 0, "no subscription to poll");
    assert!(
        listener.accept().is_err(),
        "nothing connected: the app's own subscription carries the setting"
    );
    frost.set_reduce_transparency(true);
    assert!(frost.reduce_transparency());
    assert!(!frost.service(), "nothing of its own to read");
    let linked = Frost::live(Settings::OFF, Some(path), true);
    assert_eq!(linked.fds().count(), 1, "the linked frost subscribes");
    fs::remove_dir_all(dir).unwrap();
}
