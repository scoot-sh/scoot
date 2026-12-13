//! The minimap through the harness, with scoot's side of the connection a
//! socket pair the test writes snapshot lines into (encoded by
//! `scoot-ipc`, as scoot encodes them): which output shows what, which
//! lines redraw and which do not, the draw, the hit test, the actions and
//! the connection's failure paths.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use ab_glyph::{FontArc, FontVec};
use rustix::event::PollFlags;
use scoot_ipc::{ColumnInfo, ColumnsSnapshot, Response, encode};

use super::{Minimap, Settings};
use crate::action::{Action, ModuleAction, Trigger};
use crate::density::Scale;
use crate::modules::harness::Harness;
use crate::modules::{
    ClickCtx, CustomDraw, Input, InvokeError, Measure, Module, OutputView, Update,
};
use crate::paint::{Canvas, Span};
use crate::testfont;
use crate::text::Text;
use crate::theme::Theme;

const DP1: OutputView<'static> = OutputView { name: Some("DP-1") };
const DP2: OutputView<'static> = OutputView { name: Some("DP-2") };
const EM: f32 = 20.0;
const PAD: u32 = 8;
const HEIGHT: u32 = 36;

fn text() -> Text {
    let font = FontArc::new(FontVec::try_from_vec(testfont::build()).unwrap());
    Text::new(font)
}

/// A module over a socket pair, `socket` where its focus requests go, and
/// scoot's end of the pair.
fn started_with(settings: Settings, socket: Option<PathBuf>) -> (Harness, UnixStream) {
    let (ours, theirs) = UnixStream::pair().unwrap();
    ours.set_nonblocking(true).unwrap();
    let all = crate::modules::Settings {
        minimap: settings,
        ..Default::default()
    };
    let module = Minimap::new(&all, Some(ours), socket);
    (Harness::new(Box::new(module)), theirs)
}

fn started() -> (Harness, UnixStream) {
    started_with(Settings::default(), None)
}

fn snapshot(name: &str, widths: &[i32], focused: Option<usize>) -> ColumnsSnapshot {
    let mut x = 0;
    ColumnsSnapshot {
        output: 1,
        name: name.into(),
        workspace: 0,
        focused,
        view_x: 0,
        view_width: 1888,
        columns: widths
            .iter()
            .enumerate()
            .map(|(i, &width)| {
                let column = ColumnInfo {
                    x,
                    width,
                    windows: 1,
                    window: 10 + i as u64,
                    app_id: String::new(),
                };
                x += width + 16;
                column
            })
            .collect(),
    }
}

fn send(scoot: &mut UnixStream, snapshot: ColumnsSnapshot) {
    let line = encode(&Response::Columns(snapshot)).unwrap();
    scoot.write_all(line.as_bytes()).unwrap();
}

fn measure_on(harness: &Harness, output: OutputView<'_>) -> u32 {
    let text = text();
    let view = harness.view_on(output.name);
    harness.span_extra(&Measure {
        output,
        view: &view,
        text: &text,
        em: EM,
        scale: Scale::Integer(1),
        height: HEIGHT,
    })
}

/// Waits for the module's source and hands it over.
fn pump(harness: &mut Harness) -> Option<Update> {
    harness.wait(Duration::from_secs(2))
}

#[test]
fn each_output_shows_its_own_snapshot() {
    let (mut harness, mut scoot) = started();
    assert_eq!(harness.source_count(), 1);
    assert_eq!(measure_on(&harness, DP1), 0);
    send(&mut scoot, snapshot("DP-1", &[936, 936], Some(1)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(measure_on(&harness, DP1), super::DEFAULT_MAX_WIDTH);
    assert_eq!(measure_on(&harness, DP2), 0, "DP-2 has no snapshot yet");
    send(&mut scoot, snapshot("DP-2", &[1888], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let one = harness.value_on(Some("DP-1")).unwrap();
    let two = harness.value_on(Some("DP-2")).unwrap();
    assert_eq!(one["columns"].as_array().unwrap().len(), 2);
    assert_eq!(one["focused"], 1);
    assert_eq!(two["columns"].as_array().unwrap().len(), 1);
    assert_eq!(
        harness.value_on(None),
        None,
        "an unnamed output matches none"
    );
    // The view holds no text: the capsule is drawn, not written.
    assert!(harness.view_on(Some("DP-1")).is_empty());
}

#[test]
fn an_unchanged_snapshot_does_not_redraw() {
    let (mut harness, mut scoot) = started();
    send(&mut scoot, snapshot("DP-1", &[936, 936], Some(1)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    // scoot repeats every output's snapshot when another bar subscribes:
    // the same strip again changes nothing.
    send(&mut scoot, snapshot("DP-1", &[936, 936], Some(1)));
    assert_eq!(pump(&mut harness), Some(Update::Unchanged));
    send(&mut scoot, snapshot("DP-1", &[936, 936], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
}

#[test]
fn lines_split_across_reads_and_batched_in_one_read_both_land() {
    let (mut harness, mut scoot) = started();
    let line = encode(&Response::Columns(snapshot("DP-1", &[900], Some(0)))).unwrap();
    let (head, tail) = line.split_at(line.len() / 2);
    scoot.write_all(head.as_bytes()).unwrap();
    assert_eq!(pump(&mut harness), Some(Update::Unchanged), "half a line");
    scoot.write_all(tail.as_bytes()).unwrap();
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    // Two outputs' lines in one write: both taken in one turn.
    let mut both = encode(&Response::Columns(snapshot("DP-1", &[900, 900], Some(1)))).unwrap();
    both.push_str(&encode(&Response::Columns(snapshot("DP-2", &[900], Some(0)))).unwrap());
    scoot.write_all(both.as_bytes()).unwrap();
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(
        harness.value_on(Some("DP-1")).unwrap()["columns"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(harness.value_on(Some("DP-2")).is_some());
}

#[test]
fn replies_and_bad_lines_are_skipped_without_dropping_the_connection() {
    let (mut harness, mut scoot) = started();
    let subscribed = encode(&Response::Subscribed {
        events: vec![scoot_ipc::EventKind::Columns],
    })
    .unwrap();
    scoot.write_all(subscribed.as_bytes()).unwrap();
    scoot.write_all(b"{not json\n\n   \n").unwrap();
    assert_eq!(pump(&mut harness), Some(Update::Unchanged));
    assert_eq!(harness.source_count(), 1, "still subscribed");
    send(&mut scoot, snapshot("DP-1", &[900], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
}

#[test]
fn a_refusal_ends_the_subscription_and_keeps_nothing_polled() {
    let (mut harness, mut scoot) = started();
    let refused = encode(&Response::error("unknown variant `columns`")).unwrap();
    scoot.write_all(refused.as_bytes()).unwrap();
    assert_eq!(pump(&mut harness), Some(Update::Unchanged));
    assert_eq!(harness.source_count(), 0);
}

#[test]
fn a_closed_subscription_forgets_its_strips() {
    // No socket to reconnect to (`started` has none): the strips go, so
    // nothing stale is drawn, and nothing is polled.
    let (mut harness, mut scoot) = started();
    send(&mut scoot, snapshot("DP-1", &[900], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    drop(scoot);
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(harness.source_count(), 0);
    assert!(harness.value_on(Some("DP-1")).is_none());
    assert_eq!(measure_on(&harness, DP1), 0);
}

/// A scoot that keeps listening: what the module reconnects to.
struct Listener {
    dir: PathBuf,
    path: PathBuf,
    listener: UnixListener,
}

impl Listener {
    fn bind(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("scootbar-minimap-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("scoot.sock");
        let listener = UnixListener::bind(&path).unwrap();
        Self {
            dir,
            path,
            listener,
        }
    }

    /// The next connection, after reading its subscription line.
    fn accept(&self) -> UnixStream {
        let (stream, _) = self.listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        assert_eq!(line.as_bytes(), super::SUBSCRIBE);
        stream
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A module subscribed to `listener`, as `init` subscribes.
fn subscribed_to(listener: &Listener) -> (Harness, UnixStream) {
    let ours = super::subscribe(&listener.path).unwrap();
    let theirs = listener.accept();
    let all = crate::modules::Settings::default();
    let module = Minimap::new(&all, Some(ours), Some(listener.path.clone()));
    (Harness::new(Box::new(module)), theirs)
}

/// How often the module's sources are ready over `millis`: what a quiet
/// module must keep at zero.
fn wakeups_over(harness: &mut Harness, millis: u64) -> u32 {
    let until = std::time::Instant::now() + Duration::from_millis(millis);
    let mut n = 0;
    while let Some(left) = until.checked_duration_since(std::time::Instant::now()) {
        if harness.wait(left).is_some() {
            n += 1;
        }
    }
    n
}

#[test]
fn a_dropped_subscription_reconnects_for_a_fresh_baseline() {
    let listener = Listener::bind("reconnect");
    let (mut harness, mut scoot) = subscribed_to(&listener);
    send(&mut scoot, snapshot("DP-1", &[900, 900], Some(1)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(wakeups_over(&mut harness, 300), 0, "connected and idle");
    // scoot drops the subscriber (its stall timeout): the stale strips go
    // at once, and the module subscribes again straight away.
    drop(scoot);
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert!(harness.value_on(Some("DP-1")).is_none());
    let mut scoot = listener.accept();
    assert_eq!(harness.source_count(), 1);
    send(&mut scoot, snapshot("DP-1", &[900], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(
        harness.value_on(Some("DP-1")).unwrap()["columns"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(wakeups_over(&mut harness, 300), 0, "connected and idle");
}

#[test]
fn a_connection_that_never_worked_backs_off_instead_of_spinning() {
    let listener = Listener::bind("backoff");
    let (mut harness, scoot) = subscribed_to(&listener);
    // Closed before any snapshot: no immediate retry, the timer instead.
    drop(scoot);
    assert_eq!(pump(&mut harness), Some(Update::Unchanged));
    assert_eq!(harness.source_count(), 1, "the reconnect timer");
    listener.listener.set_nonblocking(true).unwrap();
    assert!(listener.listener.accept().is_err(), "no immediate retry");
    assert_eq!(wakeups_over(&mut harness, 600), 0);
    assert_eq!(
        harness.wait(super::RETRY_FIRST * 2),
        Some(Update::Unchanged),
        "the timer fired"
    );
    listener.listener.set_nonblocking(false).unwrap();
    let mut scoot = listener.accept();
    send(&mut scoot, snapshot("DP-1", &[900], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
}

#[test]
fn a_gone_socket_retries_on_the_timer() {
    let listener = Listener::bind("gone");
    let (mut harness, mut scoot) = subscribed_to(&listener);
    send(&mut scoot, snapshot("DP-1", &[900], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let path = listener.path.clone();
    drop(listener);
    drop(scoot);
    // The immediate reconnect finds no socket: the timer is armed.
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(harness.source_count(), 1);
    assert!(!path.exists());
    assert_eq!(wakeups_over(&mut harness, 600), 0);
}

#[test]
fn a_line_past_the_bound_drops_the_connection() {
    let (mut harness, scoot) = started();
    let writer = thread::spawn(move || {
        let mut scoot = scoot;
        // No newline, ever: past the 64 KiB line bound.
        let _ = scoot.write_all(&vec![b' '; super::MAX_LINE + 1024]);
        scoot
    });
    let mut turns = 0;
    while harness.source_count() == 1 && turns < 100 {
        let _ = pump(&mut harness);
        turns += 1;
    }
    assert_eq!(harness.source_count(), 0);
    drop(writer.join().unwrap());
}

#[test]
fn stray_poll_flags_on_a_live_socket_change_nothing() {
    let (mut harness, _scoot) = started();
    for flags in [PollFlags::IN, PollFlags::ERR, PollFlags::HUP] {
        assert_eq!(harness.deliver(0, flags), Update::Unchanged);
    }
    assert_eq!(harness.source_count(), 1);
}

#[test]
fn an_empty_workspace_shows_an_empty_capsule_or_hides() {
    let (mut harness, mut scoot) = started();
    send(&mut scoot, snapshot("DP-1", &[], None));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(measure_on(&harness, DP1), super::DEFAULT_MAX_WIDTH);

    let hidden = Settings {
        show_empty: false,
        ..Settings::default()
    };
    let (mut harness, mut scoot) = started_with(hidden, None);
    send(&mut scoot, snapshot("DP-1", &[], None));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(measure_on(&harness, DP1), 0);
    send(&mut scoot, snapshot("DP-1", &[900], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(measure_on(&harness, DP1), super::DEFAULT_MAX_WIDTH);
}

#[test]
fn the_capsule_scales_with_the_output() {
    let settings = Settings {
        max_width: 40,
        ..Settings::default()
    };
    let (mut harness, mut scoot) = started_with(settings, None);
    send(&mut scoot, snapshot("DP-1", &[900], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let text = text();
    let view = harness.view_on(Some("DP-1"));
    let at = |scale| {
        harness.span_extra(&Measure {
            output: DP1,
            view: &view,
            text: &text,
            em: EM,
            scale,
            height: HEIGHT,
        })
    };
    assert_eq!(at(Scale::Integer(1)), 40);
    assert_eq!(at(Scale::Integer(2)), 80);
}

/// Draws the module for DP-1 into a fresh bar canvas, returning its pixels
/// as `[r, g, b]` by `(x, y)`.
fn draw(harness: &Harness, theme: &Theme, hovered: bool) -> impl Fn(u32, u32) -> [u8; 3] + use<> {
    let width = PAD * 2 + super::DEFAULT_MAX_WIDTH;
    let mut pixels = vec![0u8; (width * HEIGHT * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, width, HEIGHT).unwrap();
    let span = Span { x: 0, width };
    canvas.fill_span(span, theme.background);
    let view = harness.view_on(Some("DP-1"));
    let mut font = text();
    let baseline = font.metrics(EM).baseline(HEIGHT);
    let drawn = harness.custom_draw(&mut CustomDraw {
        output: DP1,
        view: &view,
        canvas: &mut canvas,
        text: &mut font,
        span,
        em: EM,
        baseline,
        padding: PAD,
        hovered,
        scale: Scale::Integer(1),
        theme,
    });
    assert!(drawn);
    move |x: u32, y: u32| {
        let i = ((y * width + x) * 4) as usize;
        [pixels[i + 2], pixels[i + 1], pixels[i]]
    }
}

fn rgb(color: crate::color::Color) -> [u8; 3] {
    [color.r, color.g, color.b]
}

#[test]
fn the_focused_block_is_the_accent_and_the_rest_a_tint_over_the_bar() {
    let (mut harness, mut scoot) = started();
    send(&mut scoot, snapshot("DP-1", &[936, 936], Some(1)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let theme = Theme::default();
    let at = draw(&harness, &theme, false);
    let middle = HEIGHT / 2;
    // Left block (unfocused): a blend, neither the bar nor the accent.
    let left = at(PAD + 3 + 6, middle);
    assert_ne!(left, rgb(theme.background));
    assert_ne!(left, rgb(theme.accent));
    let right = at(PAD + super::DEFAULT_MAX_WIDTH - 3 - 6, middle);
    assert_eq!(right, rgb(theme.accent));
    assert_eq!(at(1, middle), rgb(theme.background));
    assert_eq!(at(PAD + 10, 1), rgb(theme.background), "above the capsule");
    let edge = (PAD + super::DEFAULT_MAX_WIDTH / 2, {
        let text = text();
        let m = text.metrics(EM);
        let line = (m.ascent - m.descent).ceil() as u32;
        (HEIGHT - line) / 2
    });
    let inset = super::DEFAULT_INSET.min(edge.1);
    assert_eq!(at(edge.0, inset), rgb(theme.dim));
    let hovered = draw(&harness, &theme, true);
    assert_eq!(hovered(edge.0, inset), rgb(theme.hover));
}

#[test]
fn a_marked_column_is_the_cards_app_color_at_full_strength() {
    let (mut harness, mut scoot) = started();
    let mut snapshot = snapshot("DP-1", &[936, 936], Some(1));
    snapshot.columns[0].app_id = String::from("foot");
    snapshot.columns[1].app_id = String::from("firefox");
    send(&mut scoot, snapshot);
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let theme = Theme::default();
    let x = PAD + 3 + 6;
    let middle = HEIGHT / 2;
    let before = draw(&harness, &theme, false)(x, middle);
    let foot = scootui::app_color::app_accent("foot", theme.background, theme.foreground)
        .expect("foot has a color")
        .fill;
    let claude = scootui::app_color::app_accent("claude", theme.background, theme.foreground)
        .expect("claude has a color")
        .fill;
    assert_ne!(
        before,
        rgb(foot),
        "an unmarked column is a half-strength tint"
    );
    assert_ne!(before, rgb(theme.background));

    // The card's own hue, not the column's app: the mark says whose card
    // this is, the same color its tile and wash carry.
    assert_eq!(
        harness.highlight_window(Some(10), Some(scootui::app_color::app_hue("claude"))),
        Update::Changed
    );
    assert_eq!(draw(&harness, &theme, false)(x, middle), rgb(claude));
    assert_eq!(
        harness.highlight_window(Some(10), Some(scootui::app_color::app_hue("claude"))),
        Update::Unchanged
    );
    // A window no column holds marks nothing, and says so.
    assert_eq!(
        harness.highlight_window(Some(999), Some(0)),
        Update::Changed
    );
    assert_eq!(draw(&harness, &theme, false)(x, middle), before);
    assert_eq!(harness.highlight_window(None, None), Update::Changed);
    assert_eq!(draw(&harness, &theme, false)(x, middle), before);
}

#[test]
fn a_dropped_subscription_clears_the_source_mark() {
    let settings = crate::modules::Settings {
        minimap: Settings::default(),
        ..Default::default()
    };
    let mut module = Minimap::new(&settings, None, None);
    assert_eq!(
        module.highlight_window(Some(10), Some(280)),
        Update::Changed
    );
    assert!(module.forget(), "the mark alone is worth a redraw");
    assert_eq!(module.highlight_window(None, None), Update::Unchanged);
}

#[test]
fn a_focused_column_keeps_its_own_fill_under_a_mark() {
    let (mut harness, mut scoot) = started();
    let mut strip = snapshot("DP-1", &[936, 936], Some(0));
    strip.columns[0].app_id = String::from("foot");
    strip.columns[1].app_id = String::from("firefox");
    send(&mut scoot, strip);
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let theme = Theme::default();
    let foot = scootui::app_color::app_accent("foot", theme.background, theme.foreground)
        .expect("foot has a color")
        .fill;
    assert_eq!(
        harness.highlight_window(Some(10), Some(scootui::app_color::app_hue("claude"))),
        Update::Changed
    );
    assert_eq!(
        draw(&harness, &theme, false)(PAD + 3 + 6, HEIGHT / 2),
        rgb(foot),
        "the focused column keeps its app color, not the card's hue"
    );

    // A configured active color also wins over the mark.
    let color = crate::color::Color::parse("#ff0088").unwrap();
    let (mut harness, mut scoot) = started_with(
        Settings {
            active_color: Some(color),
            ..Settings::default()
        },
        None,
    );
    let mut strip = snapshot("DP-1", &[936, 936], Some(0));
    strip.columns[0].app_id = String::from("foot");
    send(&mut scoot, strip);
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(
        harness.highlight_window(Some(10), Some(scootui::app_color::app_hue("claude"))),
        Update::Changed
    );
    assert_eq!(
        draw(&harness, &Theme::default(), false)(PAD + 3 + 6, HEIGHT / 2),
        rgb(color)
    );
}

#[test]
fn a_mark_without_app_colors_uses_the_accent() {
    let (mut harness, mut scoot) = started_with(
        Settings {
            app_colors: false,
            ..Settings::default()
        },
        None,
    );
    let mut snapshot = snapshot("DP-1", &[936, 936], Some(1));
    snapshot.columns[0].app_id = String::from("foot");
    send(&mut scoot, snapshot);
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let theme = Theme::default();
    assert_eq!(
        harness.highlight_window(Some(10), Some(scootui::app_color::app_hue("claude"))),
        Update::Changed
    );
    assert_eq!(
        draw(&harness, &theme, false)(PAD + 3 + 6, HEIGHT / 2),
        rgb(theme.accent)
    );
}

#[test]
fn a_custom_active_color_wins_over_the_accent() {
    let color = crate::color::Color::parse("#ff0088").unwrap();
    let settings = Settings {
        active_color: Some(color),
        ..Settings::default()
    };
    let (mut harness, mut scoot) = started_with(settings, None);
    send(&mut scoot, snapshot("DP-1", &[1888], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let at = draw(&harness, &Theme::default(), false);
    assert_eq!(
        at(PAD + super::DEFAULT_MAX_WIDTH / 2, HEIGHT / 2),
        rgb(color)
    );
}

#[test]
fn a_stacked_column_draws_segments() {
    let (mut harness, mut scoot) = started();
    let mut stacked = snapshot("DP-1", &[1888], Some(0));
    stacked.columns[0].windows = 2;
    send(&mut scoot, stacked);
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let theme = Theme::default();
    let at = draw(&harness, &theme, false);
    let x = PAD + super::DEFAULT_MAX_WIDTH / 2;
    // Down the block's middle column: accent, a background row, accent.
    let column: Vec<bool> = (0..HEIGHT).map(|y| at(x, y) == rgb(theme.accent)).collect();
    let runs = column.windows(2).filter(|w| w[0] != w[1]).count();
    assert_eq!(runs, 4, "two accent runs split by a gap: {column:?}");

    let flat = Settings {
        stack: false,
        ..Settings::default()
    };
    let (mut harness, mut scoot) = started_with(flat, None);
    let mut stacked = snapshot("DP-1", &[1888], Some(0));
    stacked.columns[0].windows = 2;
    send(&mut scoot, stacked);
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let at = draw(&harness, &theme, false);
    let column: Vec<bool> = (0..HEIGHT).map(|y| at(x, y) == rgb(theme.accent)).collect();
    assert_eq!(column.windows(2).filter(|w| w[0] != w[1]).count(), 2);
}

fn click(harness: &Harness, x: u32, trigger: Trigger) -> Option<Action> {
    let text = text();
    let view = harness.view_on(Some("DP-1"));
    let ctx = ClickCtx {
        output: DP1,
        x,
        view: &view,
        text: &text,
        em: EM,
        padding: PAD,
        span_width: PAD * 2 + super::DEFAULT_MAX_WIDTH,
        height: HEIGHT,
        scale: Scale::Integer(1),
        spot: None,
    };
    harness.input(&Input { trigger, at: &ctx })
}

#[test]
fn a_click_names_the_block_and_scroll_steps() {
    let (mut harness, mut scoot) = started();
    send(&mut scoot, snapshot("DP-1", &[936, 936], Some(1)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let focus = |n| Some(Action::Module(ModuleAction::new("focus", Some(n))));
    assert_eq!(click(&harness, PAD + 3 + 2, Trigger::Click), focus(1));
    assert_eq!(
        click(&harness, PAD + super::DEFAULT_MAX_WIDTH - 5, Trigger::Click),
        focus(2)
    );
    assert_eq!(click(&harness, 2, Trigger::Click), None);
    assert_eq!(
        click(&harness, 20, Trigger::ScrollDown),
        Some(Action::Module(ModuleAction::new("next", None)))
    );
    assert_eq!(
        click(&harness, 20, Trigger::ScrollUp),
        Some(Action::Module(ModuleAction::new("previous", None)))
    );
    assert_eq!(click(&harness, 20, Trigger::RightClick), None);
}

/// Every pixel of the drawn span that is not the bar's background.
fn inked(at: &impl Fn(u32, u32) -> [u8; 3], theme: &Theme) -> Vec<(u32, u32)> {
    let width = PAD * 2 + super::DEFAULT_MAX_WIDTH;
    (0..HEIGHT)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .filter(|&(x, y)| at(x, y) != rgb(theme.background))
        .collect()
}

/// The top row of the capsule, where the outline's top edge runs.
fn outline_row() -> u32 {
    let text = text();
    let m = text.metrics(EM);
    let line = (m.ascent - m.descent).ceil() as u32;
    super::DEFAULT_INSET.min((HEIGHT - line) / 2)
}

#[test]
fn an_empty_workspace_draws_no_outline_and_keeps_its_width() {
    let (mut harness, mut scoot) = started();
    send(&mut scoot, snapshot("DP-1", &[], None));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(measure_on(&harness, DP1), super::DEFAULT_MAX_WIDTH);
    let theme = Theme::default();
    let at = draw(&harness, &theme, false);
    assert_eq!(inked(&at, &theme), Vec::new(), "nothing but the bar's fill");
}

/// The bar never marks the minimap hovered today (`tints_on_hover` is
/// false), so an empty capsule has no hover state to keep; were it ever
/// passed `hovered`, it would still outline nothing.
#[test]
fn a_hovered_empty_capsule_draws_nothing_either() {
    let (mut harness, mut scoot) = started();
    send(&mut scoot, snapshot("DP-1", &[], None));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let theme = Theme::default();
    let at = draw(&harness, &theme, true);
    assert_eq!(inked(&at, &theme), Vec::new());
}

#[test]
fn the_outline_comes_with_the_first_window_and_goes_with_the_last() {
    let (mut harness, mut scoot) = started();
    let theme = Theme::default();
    let middle = PAD + super::DEFAULT_MAX_WIDTH / 2;
    send(&mut scoot, snapshot("DP-1", &[], None));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(
        draw(&harness, &theme, false)(middle, outline_row()),
        rgb(theme.background)
    );
    send(&mut scoot, snapshot("DP-1", &[900], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(measure_on(&harness, DP1), super::DEFAULT_MAX_WIDTH);
    let one = draw(&harness, &theme, false);
    assert_eq!(one(middle, outline_row()), rgb(theme.dim), "one column");
    send(&mut scoot, snapshot("DP-1", &[], None));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(measure_on(&harness, DP1), super::DEFAULT_MAX_WIDTH);
    let at = draw(&harness, &theme, false);
    assert_eq!(inked(&at, &theme), Vec::new(), "the last window closed");
}

#[test]
fn the_empty_capsule_takes_no_click_and_refuses_scroll() {
    let (mut harness, mut scoot) = started();
    send(&mut scoot, snapshot("DP-1", &[], None));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    for x in [PAD + 3 + 2, PAD + super::DEFAULT_MAX_WIDTH / 2] {
        assert_eq!(click(&harness, x, Trigger::Click), None);
    }
    for name in ["previous", "next"] {
        assert!(matches!(
            harness.invoke(&DP1, &ModuleAction::new(name, None), 1),
            Err(InvokeError::Refused(_))
        ));
    }
}

/// A scoot that takes one request and answers `ok`, handing the request
/// line back.
fn fake_scoot(tag: &str) -> (PathBuf, thread::JoinHandle<String>) {
    let dir = std::env::temp_dir().join(format!("scootbar-minimap-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scoot.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        (&stream).write_all(b"{\"type\":\"ok\"}\n").unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        line
    });
    (path, server)
}

#[test]
fn focus_sends_the_columns_window_to_scoot() {
    let (path, server) = fake_scoot("focus");
    let (mut harness, mut scoot) = started_with(Settings::default(), Some(path));
    send(&mut scoot, snapshot("DP-1", &[936, 936, 936], Some(2)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let asked = harness.invoke(&DP1, &ModuleAction::new("focus", Some(1)), 1);
    assert_eq!(asked, Ok(Update::Unchanged), "the event redraws, not this");
    let line = server.join().unwrap();
    let request: scoot_ipc::Request = scoot_ipc::decode(&line).unwrap();
    assert_eq!(
        request,
        scoot_ipc::Request::Action(scoot_ipc::Action::FocusWindowId { id: 10 })
    );
}

#[test]
fn previous_and_next_step_and_clamp() {
    let (path, server) = fake_scoot("step");
    let (mut harness, mut scoot) = started_with(Settings::default(), Some(path));
    send(&mut scoot, snapshot("DP-1", &[936, 936, 936], Some(1)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    // Past the last column clamps to it.
    let asked = harness.invoke(&DP1, &ModuleAction::new("next", None), 5);
    assert_eq!(asked, Ok(Update::Unchanged));
    let request: scoot_ipc::Request = scoot_ipc::decode(&server.join().unwrap()).unwrap();
    assert_eq!(
        request,
        scoot_ipc::Request::Action(scoot_ipc::Action::FocusWindowId { id: 12 })
    );
}

/// The strip's focus is not the keyboard's (the bar's output may not be
/// focused, a floating window may hold the keyboard): the focused column
/// is still sent, so a click on the accent block focuses it.
#[test]
fn the_strips_focused_column_is_still_sent() {
    let (path, server) = fake_scoot("focused");
    let (mut harness, mut scoot) = started_with(Settings::default(), Some(path));
    send(&mut scoot, snapshot("DP-1", &[936, 936], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    // `previous` clamps to the first column, the focused one.
    assert_eq!(
        harness.invoke(&DP1, &ModuleAction::new("previous", None), 3),
        Ok(Update::Unchanged)
    );
    let request: scoot_ipc::Request = scoot_ipc::decode(&server.join().unwrap()).unwrap();
    assert_eq!(
        request,
        scoot_ipc::Request::Action(scoot_ipc::Action::FocusWindowId { id: 10 })
    );
}

#[test]
fn bad_actions_are_refused() {
    let (mut harness, mut scoot) = started();
    let ask = |harness: &mut Harness, output, name, arg| {
        harness.invoke(output, &ModuleAction::new(name, arg), 1)
    };
    assert!(matches!(
        ask(&mut harness, &DP1, "focus", Some(1)),
        Err(InvokeError::Refused(_))
    ));
    send(&mut scoot, snapshot("DP-1", &[936, 936], Some(0)));
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    assert_eq!(
        ask(&mut harness, &DP1, "focus", None),
        Err(InvokeError::NeedsArg)
    );
    assert_eq!(
        ask(&mut harness, &DP1, "next", Some(2)),
        Err(InvokeError::NoArg)
    );
    for n in [0, 3, -1, i32::MIN, i32::MAX] {
        assert!(matches!(
            ask(&mut harness, &DP1, "focus", Some(n)),
            Err(InvokeError::Refused(_))
        ));
    }
    assert_eq!(
        ask(&mut harness, &DP1, "wiggle", None),
        Err(InvokeError::Unknown)
    );
    assert!(matches!(
        ask(&mut harness, &DP2, "next", None),
        Err(InvokeError::Refused(_))
    ));
    // No socket known: refused, not a panic.
    assert!(matches!(
        ask(&mut harness, &DP1, "focus", Some(2)),
        Err(InvokeError::Refused(_))
    ));
}

#[test]
fn past_the_output_bound_the_stalest_slot_is_reused() {
    let (mut harness, mut scoot) = started();
    for i in 0..super::MAX_OUTPUTS + 4 {
        send(&mut scoot, snapshot(&format!("out-{i}"), &[900], Some(0)));
    }
    while pump(&mut harness) == Some(Update::Changed) {}
    let newest = format!("out-{}", super::MAX_OUTPUTS + 3);
    assert!(harness.value_on(Some(&newest)).is_some());
    assert!(
        harness.value_on(Some("out-0")).is_none(),
        "the stalest went"
    );
}

/// The draw's own cost, as a measurement and not a check (it prints
/// `BENCH` lines):
/// `cargo test -p scootbar --release minimap::tests::draw_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement: run with --ignored --nocapture"]
fn draw_cost() {
    for (label, widths, scale) in [
        ("3-columns-1x", vec![620, 1252, 936], 1),
        ("3-columns-2x", vec![620, 1252, 936], 2),
        ("40-columns-1x", vec![500; 40], 1),
    ] {
        let (mut harness, mut scoot) = started();
        let mut snap = snapshot("DP-1", &widths, Some(1));
        snap.columns[1].windows = 2;
        send(&mut scoot, snap);
        assert_eq!(pump(&mut harness), Some(Update::Changed));
        let theme = Theme::default();
        let width = (PAD * 2 + super::DEFAULT_MAX_WIDTH) * scale;
        let height = HEIGHT * scale;
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let view = harness.view_on(Some("DP-1"));
        let mut font = text();
        let em = EM * scale as f32;
        let baseline = font.metrics(em).baseline(height);
        let runs = 20_000u32;
        let start = std::time::Instant::now();
        for _ in 0..runs {
            let mut canvas = Canvas::new(&mut pixels, width, height).unwrap();
            let span = Span { x: 0, width };
            canvas.fill_span(span, theme.background);
            assert!(harness.custom_draw(&mut CustomDraw {
                output: DP1,
                view: &view,
                canvas: &mut canvas,
                text: &mut font,
                span,
                em,
                baseline,
                padding: PAD * scale,
                hovered: false,
                scale: Scale::Integer(scale),
                theme: &theme,
            }));
        }
        let each = start.elapsed().as_nanos() as f64 / f64::from(runs);
        println!("BENCH draw={label} ns_per_draw={each:.0} (span fill included)");
    }
}

/// Protocol 15: a block takes its app's color (the shared app color on the
/// bar's background and foreground), opaque when focused and blended over
/// the bar when not; `app-colors = false` keeps the plain colors.
#[test]
fn blocks_take_their_apps_color() {
    let apps = |snapshot: &mut ColumnsSnapshot| {
        snapshot.columns[0].app_id = "foot".into();
        snapshot.columns[1].app_id = "org.mozilla.firefox".into();
    };
    let theme = Theme::default();
    let palette = scootui::app_color::Palette::new(theme.background, theme.foreground);
    let foot = palette.of("foot").unwrap().fill;
    let firefox = palette.of("firefox").unwrap().fill;
    let middle = HEIGHT / 2;
    let (left_x, right_x) = (PAD + 3 + 6, PAD + super::DEFAULT_MAX_WIDTH - 3 - 6);

    let (mut harness, mut scoot) = started();
    let mut shot = snapshot("DP-1", &[936, 936], Some(1));
    apps(&mut shot);
    send(&mut scoot, shot);
    assert_eq!(pump(&mut harness), Some(Update::Changed));
    let at = draw(&harness, &theme, false);
    assert_eq!(
        at(right_x, middle),
        rgb(firefox),
        "focused: the app's color, opaque"
    );
    let blended = theme.background.mix(foot, super::UNFOCUSED_APP_ALPHA);
    let left = at(left_x, middle);
    for (got, want) in left.iter().zip(rgb(blended)) {
        assert!(
            got.abs_diff(want) <= 2,
            "unfocused: the app's color over the bar, {left:?}"
        );
    }

    // A repaint in app colors allocates nothing (the palette is built once
    // per bar colors, on the first paint above).
    let width = PAD * 2 + super::DEFAULT_MAX_WIDTH;
    let mut pixels = vec![0u8; (width * HEIGHT * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, width, HEIGHT).unwrap();
    let view = harness.view_on(Some("DP-1"));
    let mut font = text();
    let baseline = font.metrics(EM).baseline(HEIGHT);
    let mut ctx = CustomDraw {
        output: DP1,
        view: &view,
        canvas: &mut canvas,
        text: &mut font,
        span: Span { x: 0, width },
        em: EM,
        baseline,
        padding: PAD,
        hovered: false,
        scale: Scale::Integer(1),
        theme: &theme,
    };
    let (_, allocs) = scootbg_mem::count_allocations(|| harness.custom_draw(&mut ctx));
    assert_eq!(allocs, 0, "an app-colored repaint allocates");

    let (mut plain, mut scoot) = started_with(
        Settings {
            app_colors: false,
            ..Settings::default()
        },
        None,
    );
    let mut shot = snapshot("DP-1", &[936, 936], Some(1));
    apps(&mut shot);
    send(&mut scoot, shot);
    assert_eq!(pump(&mut plain), Some(Update::Changed));
    let at = draw(&plain, &theme, false);
    assert_eq!(
        at(right_x, middle),
        rgb(theme.accent),
        "app-colors off: the accent"
    );
}
