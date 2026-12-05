//! `scootlaunch --looks`: the look and wallpaper picker.
//!
//! A pane hanging from the top of the desktop with one column per look in
//! the catalog, each a miniature of the look's desktop over its wallpaper,
//! and under it the wallpapers it can wear: its own, then every other
//! look's. Left and right (or Ctrl+h/l) move between looks, up and down
//! (or Ctrl+j/k, Tab) between the focused look's wallpapers, typing
//! filters; the focused look and wallpaper preview live on the desktop
//! behind ([`preview`]). Enter keeps them (`scoot look apply NAME
//! --wallpaper W`), Escape puts back exactly what the picker opened on.
//!
//! Its pieces: [`catalog`] reads the looks, [`model`] is the focus and
//! the filter, [`geometry`] the layout, [`inks`] the measured colors,
//! [`thumbs`] and [`backdrop`] the pictures, [`paint`] the pixels,
//! [`preview`] the applies, [`ipc`], [`serve`] and [`view`] the agent's
//! side, [`keys`] the keyboard, and [`app`], [`dispatch`] and [`drive`]
//! the Wayland half and the loop.
//!
//! The design lab draws the same picker (`lab/src/scene/picker/`); the
//! design and the choice of this layout are in
//! `https://linear.app/yackey-labs/issue/YAC-912`.

pub mod app;
pub mod backdrop;
pub mod catalog;
pub mod dispatch;
pub mod drive;
pub mod geometry;
pub mod inks;
pub mod ipc;
pub mod keys;
pub mod model;
pub mod paint;
pub mod preview;
pub mod serve;
pub mod thumbs;
pub mod view;

use std::io::{Read as _, Write as _};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use scoot_rt::print::warn;
use scootui::keyboard::KeyboardSeat;
use scootui::surfaces::{Buffers, Demand};
use wayland_client::Connection;

use self::app::{App, Phase};
use self::model::{Model, Original};
use self::paint::{Chrome, Painter, Thumbs};
use self::preview::{Debounce, Runner, Want};

/// What the picker opens with.
pub struct Options {
    pub font: Option<PathBuf>,
    pub config: Option<PathBuf>,
}

/// What the picker opened on: the record's look and the wallpaper it wears.
fn original() -> Original {
    let Some(dir) = scoot_look::state::state_dir_from_env(None) else {
        return Original::default();
    };
    match scoot_look::state::read_record(&dir) {
        scoot_look::state::RecordRead::Present(record) => Original {
            look: Some(record.name),
            wallpaper: record.wallpaper,
        },
        _ => Original::default(),
    }
}

/// Opens the picker and runs it to Enter or Escape: 0 when a choice was
/// kept, 1 for a cancel or a failure.
pub fn open(opts: Options) -> i32 {
    // The toggle first: a picker already open is told to close (Escape),
    // and this invocation exits.
    let socket_path = match crate::socket::live_looks_socket_path() {
        Ok(path) => path,
        Err(error) => {
            warn(format_args!("scootlaunch: {error}"));
            return 1;
        }
    };
    let claim = match crate::socket::open(&socket_path) {
        Ok(crate::socket::Open::Signalled) => {
            // The open picker closes as Escape; this run says so, so a
            // caller (`scoot look pick`) can tell it from a choice.
            println!("{{\"toggled\":true}}");
            return 0;
        }
        Ok(crate::socket::Open::Listen(claim)) => claim,
        Err(error) => {
            warn(format_args!("scootlaunch: {error}"));
            return 1;
        }
    };
    let config_path = opts
        .config
        .clone()
        .unwrap_or_else(crate::config::default_path);
    let config = match std::fs::read(&config_path) {
        Ok(bytes) => match crate::config::parse(&bytes) {
            Ok(config) => config,
            Err(error) => {
                warn(format_args!("scootlaunch: {error}"));
                return 1;
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && opts.config.is_none() => {
            crate::config::Config::default()
        }
        Err(error) => {
            warn(format_args!(
                "scootlaunch: cannot read {}: {error}",
                config_path.display()
            ));
            return 1;
        }
    };
    let (mut look, mut notes) = crate::look::load(None);
    crate::look::apply_user(&mut look, &config, &config_path, &mut notes);
    for note in &notes {
        warn(format_args!("scootlaunch: {note}"));
    }
    look.settle();
    let catalog = catalog::discover();
    let (looks, notes) = catalog::load(&catalog);
    for note in &notes {
        warn(format_args!("scootlaunch: {note}"));
    }
    if looks.is_empty() {
        warn(format_args!(
            "scootlaunch: no looks in the catalog (`scoot look list` shows where it looks)"
        ));
        return 1;
    }
    let original = original();
    let model = Model::new(looks, original.clone());
    let given = opts
        .font
        .clone()
        .or_else(|| config.font.clone().map(PathBuf::from));
    let mut text = match load_text(
        given.as_deref(),
        look.font_file.as_deref(),
        &look.font_family,
        look.font_weight,
    ) {
        Ok(text) => text,
        Err(error) => {
            warn(format_args!("scootlaunch: {error}"));
            return 1;
        }
    };
    let has_bold = text.has_bold();
    let conn = match Connection::connect_to_env() {
        Ok(conn) => conn,
        Err(error) => {
            warn(format_args!(
                "scootlaunch: cannot reach the Wayland display: {error}"
            ));
            return 1;
        }
    };
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());
    let runner = Runner::new(preview::find_on_path("scoot"), preview::record_generation());
    let live_preview = original.look.is_some() && runner.available();
    let applied = original.look.clone().map(|look| Want {
        look,
        wallpaper: original.wallpaper.clone(),
    });
    let looks_len = model.looks().len();
    let chrome = Chrome {
        surface: look.surface,
        foreground: look.theme.foreground,
        dim: look.theme.dim,
        accent: look.theme.accent,
        radius: look.radius.min(24),
    };
    let mut app = App {
        compositor: None,
        shm: None,
        layer_shell: None,
        viewporter: None,
        fractional: None,
        seat_proxy: None,
        keyboard: None,
        pointer: None,
        outputs: Vec::new(),
        entered: None,
        scales: scootui::density::outputs::OutputScales::default(),
        seat: KeyboardSeat::new(),
        mods: 0,
        pressed: Vec::with_capacity(32),
        pointer_in: false,
        pointer_at: (0.0, 0.0),
        wheel: 0.0,
        demand: Demand::new(),
        buffers: Buffers::new(c"scootlaunch"),
        live: None,
        phase: Phase::Probing,
        free: None,
        configured: None,
        asked_height: 0,
        dirty: true,
        shown: false,
        exit: None,
        model,
        geometry: None,
        inks: inks::inks(chrome.surface, chrome.foreground, chrome.dim),
        chrome,
        shadow: None,
        shadow_style: look.shadow,
        has_bold,
        painter: Painter::new(),
        thumbs: Thumbs::new(looks_len),
        sampler: thumbs::Sampler::spawn(preview::find_on_path("scootbg"), thumbs::cache_dir()).ok(),
        sample_edge: 0,
        debounce: Debounce::new(applied),
        runner,
        live_preview,
        error: None,
        picture: None,
        picture_sig: None,
        picture_gen: 0,
        backdrop_checks: Vec::new(),
        claim: Some(claim),
        watchers: Vec::new(),
        watch_dirty: false,
        region: None,
        font: app::FontSource {
            given,
            family: look.font_family.clone(),
            file: look.font_file.clone(),
            weight: look.font_weight,
            pending: false,
        },
        config,
        config_path,
    };
    // Two bounded round trips: the globals, then the seat and outputs.
    let deadline = Instant::now() + Duration::from_secs(2);
    for _ in 0..2 {
        if queue.roundtrip(&mut app).is_err() || Instant::now() > deadline {
            warn(format_args!("scootlaunch: the compositor did not answer"));
            return 1;
        }
    }
    if app.layer_shell.is_none() || app.compositor.is_none() || app.shm.is_none() {
        warn(format_args!(
            "scootlaunch: the compositor offers no layer-shell: the picker needs one"
        ));
        return 1;
    }
    app::run(conn, queue, app, &mut text)
}

/// `scootlaunch --looks-msg REQUEST`: sends one request to the open picker
/// and prints its reply (for `watch`, every line until it closes). 0 for
/// an `ok` reply, 1 for a refusal or no picker.
pub fn msg(request: &str) -> i32 {
    let path = match crate::socket::live_looks_socket_path() {
        Ok(path) => path,
        Err(error) => {
            warn(format_args!("scootlaunch: {error}"));
            return 1;
        }
    };
    let mut stream = match std::os::unix::net::UnixStream::connect(&path) {
        Ok(stream) => stream,
        Err(_) => {
            warn(format_args!("scootlaunch: no look picker is open"));
            return 1;
        }
    };
    let watching = request.trim() == "watch";
    let _ = stream.set_read_timeout(if watching {
        None
    } else {
        Some(Duration::from_secs(5))
    });
    if stream
        .write_all(format!("{}\n", request.trim_end_matches('\n')).as_bytes())
        .is_err()
    {
        warn(format_args!("scootlaunch: the look picker went away"));
        return 1;
    }
    let mut ok = false;
    let mut pending = Vec::new();
    let mut buf = [0u8; 4096];
    let mut out = std::io::stdout();
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                pending.extend_from_slice(&buf[..n]);
                while let Some(end) = pending.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = pending.drain(..=end).collect();
                    if line.windows(9).any(|w| w == b"\"ok\":true")
                        || line.starts_with(b"{\"event\"")
                    {
                        ok = true;
                    }
                    if out.write_all(&line).is_err() {
                        return 1;
                    }
                    let _ = out.flush();
                    if !watching {
                        return if ok { 0 } else { 1 };
                    }
                }
            }
            Err(_) => break,
        }
    }
    if ok { 0 } else { 1 }
}

/// The picker's text in the launcher look's font, bold included: the
/// font the user named wins, then the look's file, then its family.
/// Plain text draws at `weight` (the launcher's `font-weight`, from
/// `fonts.ui-weight`), as on the panel; the bold labels at 700.
pub(crate) fn load_text(
    given: Option<&std::path::Path>,
    file: Option<&std::path::Path>,
    family: &str,
    weight: u16,
) -> Result<scootui::text::Text, String> {
    let spec = scootui::font::Spec {
        given,
        file,
        family,
        body: weight,
        weights: &[scootui::text::face::BOLD],
        ..scootui::font::Spec::default()
    };
    match scootui::font::text_with(&spec) {
        Ok((text, note)) => {
            if let Some(note) = note {
                warn(format_args!("scootlaunch: {note}"));
            }
            Ok(text)
        }
        Err(error) => Err(error.to_string()),
    }
}
