//! The config file: what it takes, and how it refuses.

use std::path::PathBuf;

use super::{Config, Error, MAX_FILE, load_startup};
#[cfg(all(feature = "clock", feature = "workspaces"))]
use crate::bar::Edge;
use crate::bar::Margin;
#[cfg(any(feature = "clock", feature = "workspaces"))]
use crate::layout::Layout;

/// A scratch directory, removed on drop. The tests run one per process
/// (nextest), so a pid-suffixed directory cannot collide; no new
/// dependency for what `std` already does.
struct Scratch {
    path: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NONCE: AtomicU64 = AtomicU64::new(0);
        let path = PathBuf::from(format!(
            "/tmp/opencode/scootbar-config-test-{}-{}",
            std::process::id(),
            NONCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn file(&self, text: &str) -> PathBuf {
        let path = self.path.join("bar.toml");
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub(super) fn read(text: &str) -> Result<Config, Error> {
    let scratch = Scratch::new();
    super::read_file(&scratch.file(text))
}

/// A module id this build has, for the layout tests (every feature
/// combination has at least the shape tested: each module alone, both, or
/// neither).
#[cfg(feature = "clock")]
pub(super) const MODULE: &str = "clock";
#[cfg(all(not(feature = "clock"), feature = "workspaces"))]
pub(super) const MODULE: &str = "workspaces";

fn missing_path() -> PathBuf {
    PathBuf::from("/tmp/opencode/scootbar-config-test-no-such-dir/bar.toml")
}

#[test]
fn an_empty_file_is_the_defaults() {
    assert_eq!(read("").unwrap(), Config::default());
    assert_eq!(read("# only a comment\n").unwrap(), Config::default());
}

#[test]
fn an_unset_hover_follows_a_custom_accent() {
    let config = read("[colors]\naccent = \"#89b4fa\"\n").unwrap();
    assert_eq!(config.theme.accent.to_string(), "#89b4fa");
    assert_eq!(
        config.theme.hover.to_string(),
        "#89b4fa",
        "an unset hover follows the accent"
    );
    let config = read("[colors]\naccent = \"#89b4fa\"\nhover = \"#000000\"\n").unwrap();
    assert_eq!(
        config.theme.hover.to_string(),
        "#000000",
        "a set hover wins over the accent"
    );
}

#[test]
#[cfg(all(feature = "clock", feature = "workspaces"))]
fn a_full_file_is_read_whole() {
    let config = read(
        r##"
left = ["workspaces"]
center = ["clock"]
right = []

[bar]
edge = "bottom"
layer = "overlay"
exclusive = false
height = 40
margin = "8,4"
font = "/fonts/DejaVuSans.ttf"
font-size = 13
padding = 4
spacing = 2

[colors]
background = "#101014"
foreground = "#e0e0e0"
accent = "#f9e2af"
hover = "#89b4fa"
dim = "#6c7086"
urgent = "#f38ba8"

[clock]
format = "%H:%M"

[workspaces]
"##,
    )
    .unwrap();
    assert_eq!(config.bar.edge, Edge::Bottom);
    assert_eq!(config.bar.layer, crate::bar::Layer::Overlay);
    assert!(!config.bar.exclusive);
    assert_eq!(config.bar.height, 40);
    assert_eq!(
        config.bar.margin,
        Margin {
            top: 8,
            right: 4,
            bottom: 8,
            left: 4
        }
    );
    assert_eq!(config.font, Some(PathBuf::from("/fonts/DejaVuSans.ttf")));
    assert_eq!(config.font_size, 13);
    assert_eq!(config.layout.padding, 4);
    assert_eq!(config.layout.spacing, 2);
    assert_eq!(config.layout.left, ["workspaces"]);
    assert_eq!(config.layout.center, ["clock"]);
    assert!(config.layout.right.is_empty());
    assert_eq!(config.theme.background.to_string(), "#101014");
    assert_eq!(config.theme.foreground.to_string(), "#e0e0e0");
    assert_eq!(config.theme.accent.to_string(), "#f9e2af");
    assert_eq!(config.theme.hover.to_string(), "#89b4fa");
    assert_eq!(config.theme.dim.to_string(), "#6c7086");
    assert_eq!(config.theme.urgent.to_string(), "#f38ba8");
    #[cfg(feature = "clock")]
    assert_eq!(
        config.modules.clock.format,
        crate::modules::clock::format::Format::parse("%H:%M").unwrap()
    );
}

#[test]
fn a_margin_is_a_number_or_the_shorthand() {
    let margin = |text: &str| read(text).unwrap().bar.margin;
    assert_eq!(margin("[bar]\nmargin = 8\n").top, 8);
    assert_eq!(margin("[bar]\nmargin = 8\n").left, 8);
    assert_eq!(
        margin("[bar]\nmargin = \"8,4\"\n"),
        Margin {
            top: 8,
            right: 4,
            bottom: 8,
            left: 4
        }
    );
}

#[test]
#[cfg(any(feature = "clock", feature = "workspaces"))]
fn giving_one_section_sets_the_whole_layout() {
    let layout = read(&format!("left = [\"{MODULE}\"]\n")).unwrap().layout;
    assert_eq!(layout.left, [MODULE]);
    assert!(layout.center.is_empty() && layout.right.is_empty());
    // Nothing given: the defaults.
    assert_eq!(read("").unwrap().layout, Layout::default());
}

#[test]
fn unknown_keys_are_a_loud_error_naming_them() {
    for (text, key) in [
        ("[bar]\nhieght = 28\n", "hieght"),
        ("[colours]\n", "colours"),
        ("[workspaces]\nanything = 1\n", "anything"),
        ("up = 1\n", "up"),
        ("[clock]\nfmt = \"%H\"\n", "fmt"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text}: {error}");
    }
}

#[test]
fn bad_values_name_their_key() {
    let cases = [
        ("[bar]\nedge = \"left\"\n", "bar.edge"),
        ("[bar]\nlayer = \"background\"\n", "bar.layer"),
        ("[bar]\nlayer = 1\n", "layer"),
        ("[bar]\nexclusive = \"yes\"\n", "exclusive"),
        ("[bar]\nheight = 0\n", "bar.height"),
        ("[bar]\nheight = 2048\n", "bar.height"),
        ("[bar]\nheight = \"tall\"\n", "height"),
        ("[bar]\nmargin = \"8,x\"\n", "bar.margin"),
        ("[bar]\nmargin = -1\n", "bar.margin"),
        ("[bar]\nmargin = [1]\n", "bar.margin"),
        ("[bar]\nfont-size = 0\n", "bar.font-size"),
        ("[bar]\nfont-weight = 99\n", "bar.font-weight"),
        ("[bar]\nfont-weight = 901\n", "bar.font-weight"),
        ("[bar]\nfont-weight = 70000\n", "bar.font-weight"),
        ("[bar]\nfont-weight = \"bold\"\n", "font-weight"),
        ("[bar]\npadding = 2048\n", "bar.padding"),
        ("[colors]\nbackground = \"red\"\n", "colors.background"),
        ("[colors]\nhover = \"blue\"\n", "colors.hover"),
        ("[colors]\nurgent = \"#12345\"\n", "colors.urgent"),
        ("left = [\"wifi\"]\n", "left"),
    ];
    for (text, key) in cases {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text}: {error}");
    }
}

/// A module placed twice, in one section or across two, is refused naming
/// the section.
#[test]
#[cfg(any(feature = "clock", feature = "workspaces"))]
fn a_module_placed_twice_is_refused() {
    for text in [
        format!("left = [\"{MODULE}\", \"{MODULE}\"]\n"),
        format!("left = [\"{MODULE}\"]\nright = [\"{MODULE}\"]\n"),
    ] {
        let error = read(&text).unwrap_err().to_string();
        assert!(error.contains("placed twice"), "{text}: {error}");
    }
}

#[test]
#[cfg(any(feature = "clock", feature = "workspaces"))]
fn too_many_modules_are_refused() {
    let mut text = String::from("left = [");
    for n in 0..40 {
        if n > 0 {
            text.push_str(", ");
        }
        text.push('"');
        text.push_str(MODULE);
        text.push('"');
    }
    text.push_str("]\n");
    let error = read(&text).unwrap_err().to_string();
    assert!(error.contains("left"), "{error}");
    assert!(error.contains("at most"), "{error}");
}

#[test]
fn malformed_toml_says_what_and_where() {
    let scratch = Scratch::new();
    let path = scratch.file("[bar\n");
    let error = super::read_file(&path).unwrap_err();
    let message = error.to_string();
    assert!(message.contains(&path.display().to_string()), "{message}");
    assert!(matches!(error, Error::Parse { .. }));
}

#[test]
fn a_missing_file_is_an_error_naming_it() {
    let path = missing_path();
    let error = super::read_file(&path).unwrap_err().to_string();
    assert!(error.contains("no-such-dir"), "{error}");
}

#[test]
fn a_file_past_the_bound_is_refused() {
    let scratch = Scratch::new();
    let path = scratch.path.join("bar.toml");
    std::fs::write(&path, vec![b'#'; MAX_FILE as usize + 1]).unwrap();
    let error = super::read_file(&path).unwrap_err();
    assert!(matches!(error, Error::TooLarge { .. }), "{error:?}");
}

#[test]
fn a_fifo_is_refused_without_blocking() {
    // A FIFO with no writer: `File::open` on it blocks, which would wedge
    // start-up, and a reload wedges the daemon's whole loop. Read on a
    // thread: before the non-blocking open this never answers, and the
    // timeout below fails the test instead of hanging it.
    let scratch = Scratch::new();
    let fifo = scratch.path.join("bar.toml");
    rustix::fs::mkfifoat(
        rustix::fs::CWD,
        &fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
    )
    .unwrap();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let error = super::read_file(&fifo).unwrap_err().to_string();
        let _ = done_tx.send(error);
    });
    let message = done_rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("reading a FIFO must not block: refusing it took over 5 s");
    assert!(message.contains("bar.toml"), "{message}");
    assert!(message.contains("regular"), "{message}");
}

#[test]
fn an_explicit_missing_file_is_a_refusal() {
    assert!(load_startup(Some(&missing_path())).is_err());
}

#[test]
fn reload_without_a_file_is_a_refusal() {
    // The same refusal through the look layer's plain reload: no usable
    // config home means no reload, whatever the look state.
    let look = crate::look::LookState::new(toml::from_str("").expect("empty parses"), false);
    assert!(
        crate::look::reload_user(None, &look, &crate::look::Features::compiled(), None).is_err()
    );
}

#[test]
#[cfg(feature = "clock")]
fn clock_format_bounds_hold() {
    // Longer than the clock takes: refused naming the key.
    let long = "x".repeat(300);
    let error = read(&format!("[clock]\nformat = \"{long}\"\n"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("clock.format"), "{error}");
    let error = read("[clock]\nformat = \"%Q\"\n").unwrap_err().to_string();
    assert!(error.contains("clock.format"), "{error}");
}

#[test]
fn the_default_path_follows_its_homes() {
    // Whatever this machine's homes are, the path ends in the file.
    if let Some(path) = super::default_path() {
        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some("bar.toml")
        );
        assert!(path.parent().is_some_and(|dir| dir.ends_with("scoot")));
    }
}

#[test]
fn a_radius_and_an_opacity_default_to_square_and_opaque() {
    let config = read("").unwrap();
    assert_eq!((config.radius, config.opacity), (0, 255));
    let config = read("[bar]\nradius = 12\nopacity = 0.5\n").unwrap();
    assert_eq!((config.radius, config.opacity), (12, 128));
    let style = config.style();
    assert_eq!((style.radius, style.opacity), (12, 128));
    let opacity = |text: &str| read(&format!("[bar]\nopacity = {text}\n")).map(|c| c.opacity);
    assert_eq!(opacity("1").unwrap(), 255);
    assert_eq!(opacity("1.0").unwrap(), 255);
    assert_eq!(opacity("0").unwrap(), 0);
    assert_eq!(opacity("0.0").unwrap(), 0);
    assert_eq!(opacity("0.9").unwrap(), 230);
}

#[test]
fn shadow_and_fill_default_to_none_and_solid() {
    use scootui::effects::{FillStyle, ShadowStyle};
    let config = read("").unwrap();
    assert_eq!(config.shadow, ShadowStyle::None);
    assert_eq!(config.fill, FillStyle::Solid);
    let style = config.style();
    assert_eq!(style.shadow, ShadowStyle::None);
    assert_eq!(style.fill, FillStyle::Solid);
    // `shadow = "none"` builds nothing: the style reports no translucency
    // from depth alone, and the opaque region stays whole.
    assert_eq!(style.opaque_inset(), Some(0));
    let config = read("[bar]\nshadow = \"soft\"\nfill = \"gradient\"\n").unwrap();
    assert_eq!(config.shadow, ShadowStyle::Soft);
    assert_eq!(config.fill, FillStyle::Gradient);
    let style = config.style();
    assert_eq!(style.shadow, ShadowStyle::Soft);
    assert_eq!(style.fill, FillStyle::Gradient);
    assert!(style.translucent(), "a shadow needs an alpha channel");
    assert_eq!(
        style.opaque_inset(),
        None,
        "a shadowed bar blends everywhere"
    );
    for (text, shadow) in [
        ("soft", ShadowStyle::Soft),
        ("deep", ShadowStyle::Deep),
        ("glow", ShadowStyle::Glow),
        ("none", ShadowStyle::None),
    ] {
        let config = read(&format!("[bar]\nshadow = \"{text}\"\n")).unwrap();
        assert_eq!(config.shadow, shadow, "{text}");
        assert_eq!(config.fill, FillStyle::Solid, "{text}");
    }
    let config = read("[bar]\nfill = \"gradient\"\n").unwrap();
    assert_eq!(config.fill, FillStyle::Gradient);
    let config = read("[bar]\nfill = \"solid\"\n").unwrap();
    assert_eq!(config.fill, FillStyle::Solid);
}

#[test]
fn a_bad_shadow_or_fill_is_refused_naming_its_key() {
    for (text, key) in [
        ("[bar]\nshadow = \"huge\"\n", "bar.shadow"),
        ("[bar]\nshadow = \"SOFT\"\n", "bar.shadow"),
        ("[bar]\nshadow = 1\n", "bar.shadow"),
        ("[bar]\nshadow = true\n", "bar.shadow"),
        ("[bar]\nfill = \"rainbow\"\n", "bar.fill"),
        ("[bar]\nfill = \"\"\n", "bar.fill"),
        ("[bar]\nfill = 1\n", "bar.fill"),
        ("[bar]\nfill = true\n", "bar.fill"),
        ("[effects]\nshadow = \"huge\"\n", "bar.shadow"),
        ("[effects]\nfill = \"rainbow\"\n", "bar.fill"),
        ("[effects]\nshadow = 1\n", "bar.shadow"),
        ("[bar]\nmotion = \"bouncy\"\n", "bar.motion"),
        ("[bar]\nmotion = 1\n", "bar.motion"),
        ("[effects]\nmotion = \"bouncy\"\n", "bar.motion"),
        (
            "[effects]\nmotion-duration-ms = -1\n",
            "bar.motion-duration-ms",
        ),
        (
            "[effects]\nmotion-duration-ms = 1001\n",
            "bar.motion-duration-ms",
        ),
        ("[effects]\nmotion-bounce = 2\n", "bar.motion-bounce"),
    ] {
        let error = read(text).unwrap_err().to_string();
        // The outer key attribution, quoted (`'bar.fill': …`), not just the
        // inner allowlist text (which names the key unquoted inside
        // `apps.scootbar[…]`): a wrong outer key must fail here.
        let outer = format!("'{key}'");
        assert!(
            error.contains(&outer),
            "{text} refused without the outer key {outer}: {error}"
        );
    }
}

#[test]
fn effects_wins_over_bar_and_shares_the_allowlist() {
    use scootui::effects::{FillStyle, ShadowStyle};
    // The user's own `[effects]` table wins per key over `[bar]` above and
    // over the look layer, through the look's own allowlist (never a copy):
    // unknown `[effects]` keys refuse by name, and refused values name the
    // dotted look key.
    let config = read("[bar]\nshadow = \"soft\"\n[effects]\nshadow = \"deep\"\n").unwrap();
    assert_eq!(config.shadow, ShadowStyle::Deep);
    let config = read("[bar]\nfill = \"solid\"\n[effects]\nfill = \"gradient\"\n").unwrap();
    assert_eq!(config.fill, FillStyle::Gradient);
    // The motion tokens ride the same path: `[bar]` sets them, `[effects]`
    // wins per key, and the timing follows.
    let config = read("[bar]\nmotion = \"spring\"\n").unwrap();
    assert_eq!(config.motion, scootui::motion::Curve::Spring);
    assert!(config.style().timing.active());
    let config = read("[bar]\nmotion = \"spring\"\n[effects]\nmotion = \"ease-out\"\n").unwrap();
    assert_eq!(config.motion, scootui::motion::Curve::EaseOut);
    let config =
        read("[bar]\nmotion = \"spring\"\nmotion-duration-ms = 380\nmotion-bounce = 0.5\n")
            .unwrap();
    assert_eq!(config.motion_ms, 380);
    assert_eq!(config.motion_bounce, 0.5);
    assert!(config.style().timing.active());
    // `none` (the default) opens instantly and costs nothing.
    let config = read("").unwrap();
    assert_eq!(config.motion, scootui::motion::Curve::None);
    assert_eq!(config.style().timing, scootui::motion::Timing::NONE);
    assert!(!config.style().timing.active());
    // Unknown or refused tokens behave like today: reported and ignored?
    // No — the file refuses loudly (the layer reports and ignores); both
    // name the key.
    for (text, key) in [
        ("[effects]\nfont-size = 40\n", "effects.font-size"),
        ("[effects]\n\"card.mark\" = \"dot\"\n", "effects.card.mark"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text}: {error}");
    }
}

#[test]
fn a_radius_is_at_most_half_the_height() {
    // The default height is 28: 14 is a pill, 15 is refused.
    assert_eq!(read("[bar]\nradius = 14\n").unwrap().radius, 14);
    let error = read("[bar]\nradius = 15\n").unwrap_err().to_string();
    assert!(
        error.contains("'bar.radius'") && error.contains("(14)"),
        "{error}"
    );
    assert_eq!(
        read("[bar]\nheight = 40\nradius = 20\n").unwrap().radius,
        20
    );
    assert!(read("[bar]\nheight = 40\nradius = 21\n").is_err());
    // The most any bar has.
    assert!(read("[bar]\nheight = 1024\nradius = 512\n").is_ok());
    assert!(read("[bar]\nheight = 1024\nradius = 513\n").is_err());
}

#[test]
fn a_bad_radius_or_opacity_is_refused_naming_its_key() {
    for (text, key) in [
        ("[bar]\nradius = -1\n", "bar.radius"),
        ("[bar]\nradius = \"8\"\n", "bar.radius"),
        ("[bar]\nradius = 1.5\n", "bar.radius"),
        ("[bar]\nopacity = 1.1\n", "bar.opacity"),
        ("[bar]\nopacity = -0.1\n", "bar.opacity"),
        ("[bar]\nopacity = 2\n", "bar.opacity"),
        ("[bar]\nopacity = nan\n", "bar.opacity"),
        ("[bar]\nopacity = inf\n", "bar.opacity"),
        ("[bar]\nopacity = \"0.5\"\n", "bar.opacity"),
        ("[bar]\nopacity = true\n", "bar.opacity"),
    ] {
        let error = read(text).unwrap_err().to_string();
        // Type errors come from the TOML layer and name the key too.
        assert!(
            error.contains(key.strip_prefix("bar.").unwrap()),
            "{text:?}: {error}"
        );
    }
}

#[test]
fn fallback_fonts_are_at_most_two_paths() {
    assert!(read("").unwrap().fallback_fonts.is_empty());
    let config = read("[bar]\nfallback-fonts = [\"/f/Symbols.ttf\", \"/f/Cjk.otf\"]\n").unwrap();
    assert_eq!(
        config.fallback_fonts,
        [PathBuf::from("/f/Symbols.ttf"), PathBuf::from("/f/Cjk.otf")]
    );
    let error = read("[bar]\nfallback-fonts = [\"a\", \"b\", \"c\"]\n")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("bar.fallback-fonts") && error.contains("at most 2"),
        "{error}"
    );
    // The wrong type is a parse refusal naming the key.
    let error = read("[bar]\nfallback-fonts = \"a\"\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("fallback-fonts"), "{error}");
}

#[test]
#[cfg(feature = "clock")]
fn a_clock_icon_is_exactly_one_character() {
    assert_eq!(read("").unwrap().modules.clock.icon, None);
    let config = read("[clock]\nicon = \"\u{f0e65}\"\n").unwrap();
    assert_eq!(
        config.modules.clock.icon,
        Some(crate::icon::Icon::Glyph('\u{f0e65}'))
    );
    for bad in ["", "ab", "\\n", "\\u0065\\u0301"] {
        let error = read(&format!("[clock]\nicon = \"{bad}\"\n"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("clock.icon"), "{bad:?}: {error}");
    }
}

#[test]
#[cfg(feature = "window-title")]
fn a_window_title_section_is_read_whole() {
    use crate::modules::window_title::DEFAULT_MAX_WIDTH;
    let modules = read("").unwrap().modules.window_title;
    assert!(!modules.show_app_id);
    assert_eq!(modules.max_width, DEFAULT_MAX_WIDTH);
    assert!(modules.placeholder.is_empty());
    assert!(!modules.allow_close);
    assert!(modules.icon.is_none());
    assert!(modules.show_text);
    let modules = read(
        "left = [\"window-title\"]\n\
         [window-title]\n\
         show-app-id = true\n\
         max-width = 200\n\
         placeholder = \"empty\"\n\
         allow-close = true\n\
         on-click = \"activate\"\n\
         on-middle-click = \"close\"\n",
    )
    .unwrap()
    .modules
    .window_title;
    assert!(modules.show_app_id);
    assert_eq!(modules.max_width, 200);
    assert_eq!(modules.placeholder, "empty");
    assert!(modules.allow_close);
}

#[test]
#[cfg(feature = "window-title")]
fn a_window_title_icon_is_read_whole() {
    use crate::icon::Icon;
    let modules = read(
        "left = [\"window-title\"]\n\
         [window-title]\n\
         icon = \"W\"\n\
         show-text = false\n",
    )
    .unwrap()
    .modules
    .window_title;
    assert_eq!(modules.icon, Some(Icon::Glyph('W')));
    assert!(!modules.show_text);
    // A path icon, and two reads of it are equal configs (a reload
    // compares).
    let modules = read("[window-title]\nicon-path = \"M0 0h10v10z\"\n")
        .unwrap()
        .modules
        .window_title;
    assert!(matches!(modules.icon, Some(Icon::Art(_))));
    let a = read("[window-title]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    let b = read("[window-title]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    assert_eq!(a, b);
}

#[test]
#[cfg(feature = "window-title")]
fn a_window_title_icon_is_refused_loudly() {
    for (text, key) in [
        ("[window-title]\nicon = \"too long\"\n", "window-title.icon"),
        (
            "[window-title]\nicon = \"W\"\nicon-path = \"M0 0h10v10z\"\n",
            "window-title.icon-path",
        ),
        (
            "[window-title]\nicon-viewbox = \"0 0 24 24\"\n",
            "window-title.icon-viewbox",
        ),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
}

#[test]
#[cfg(feature = "window-title")]
fn a_window_title_section_is_refused_loudly() {
    for (text, key) in [
        ("[window-title]\nmax-width = 0\n", "window-title.max-width"),
        (
            "[window-title]\nmax-width = 4097\n",
            "window-title.max-width",
        ),
        ("[window-title]\nwhatever = 1\n", "whatever"),
        (
            "[window-title]\non-click = \"raise\"\n",
            "window-title.on-click",
        ),
        (
            "[window-title]\non-click = \"activate 3\"\n",
            "window-title.on-click",
        ),
        (
            "[window-title]\non-click = \"close\"\n",
            "window-title.on-click",
        ),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
    // Type errors come from the TOML layer and name the key without its
    // section.
    for (text, key) in [
        ("[window-title]\nmax-width = -1\n", "max-width"),
        ("[window-title]\nmax-width = \"200\"\n", "max-width"),
        ("[window-title]\nshow-app-id = \"yes\"\n", "show-app-id"),
        ("[window-title]\nallow-close = 1\n", "allow-close"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
    // A `close` binding with closing off is a click that would do nothing.
    let error = read("[window-title]\non-middle-click = \"close\"\n")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("window-title.on-middle-click") && error.contains("allow-close"),
        "{error}"
    );
    // ... and allowed with it on.
    assert!(read("[window-title]\nallow-close = true\non-middle-click = \"close\"\n").is_ok());
    // A placeholder past the view's bound is refused, not cut silently.
    let long = "x".repeat(crate::modules::MAX_TEXT + 1);
    let error = read(&format!("[window-title]\nplaceholder = \"{long}\"\n"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("window-title.placeholder"), "{error}");
}

#[test]
#[cfg(feature = "volume")]
fn a_volume_section_is_read_whole() {
    use crate::modules::volume::{DEFAULT_MAX_VOLUME, DEFAULT_STEP};
    let modules = read("").unwrap().modules.volume;
    assert_eq!(modules.step, DEFAULT_STEP);
    assert_eq!(modules.max_volume, DEFAULT_MAX_VOLUME);
    assert!(modules.icon.is_none());
    let modules = read(
        "left = [\"volume\"]\n\
         [volume]\n\
         step = 10\n\
         max-volume = 120\n\
         on-click = \"toggle-mute\"\n\
         on-scroll-up = \"raise\"\n\
         on-scroll-down = \"lower\"\n",
    )
    .unwrap()
    .modules
    .volume;
    assert_eq!(modules.step, 10);
    assert_eq!(modules.max_volume, 120);
}

#[test]
#[cfg(feature = "volume")]
fn a_volume_section_is_refused_loudly() {
    for (text, key) in [
        ("[volume]\nstep = 0\n", "volume.step"),
        ("[volume]\nstep = 51\n", "volume.step"),
        ("[volume]\nmax-volume = 99\n", "volume.max-volume"),
        ("[volume]\nmax-volume = 151\n", "volume.max-volume"),
        ("[volume]\nwhatever = 1\n", "whatever"),
        // Another module's action, and a number where none is taken.
        ("[volume]\non-click = \"activate\"\n", "volume.on-click"),
        ("[volume]\non-click = \"raise 3\"\n", "volume.on-click"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
}

#[test]
#[cfg(feature = "microphone")]
fn a_microphone_section_is_read_whole() {
    use crate::modules::volume::{DEFAULT_MAX_VOLUME, DEFAULT_STEP};
    let modules = read("").unwrap().modules.microphone;
    assert_eq!(modules.step, DEFAULT_STEP);
    assert_eq!(modules.max_volume, DEFAULT_MAX_VOLUME);
    let modules = read(
        "left = [\"microphone\"]\n\
         [microphone]\n\
         step = 2\n\
         on-click = \"toggle-mute\"\n",
    )
    .unwrap()
    .modules
    .microphone;
    assert_eq!(modules.step, 2);
}

#[test]
#[cfg(feature = "microphone")]
fn a_microphone_section_is_refused_loudly() {
    for (text, key) in [
        ("[microphone]\nstep = 0\n", "microphone.step"),
        ("[microphone]\nmax-volume = 151\n", "microphone.max-volume"),
        ("[microphone]\nwhatever = 1\n", "whatever"),
        (
            "[microphone]\non-click = \"activate\"\n",
            "microphone.on-click",
        ),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
}

#[test]
#[cfg(feature = "brightness")]
fn a_brightness_section_is_read_whole() {
    use crate::modules::brightness::DEFAULT_STEP;
    let modules = read("").unwrap().modules.brightness;
    assert!(modules.device.is_none());
    assert_eq!(modules.step, DEFAULT_STEP);
    let modules = read(
        "left = [\"brightness\"]\n\
         [brightness]\n\
         device = \"apple-panel-bl\"\n\
         step = 10\n\
         on-scroll-up = \"raise\"\n\
         on-click = { exec = [\"foot\", \"-e\", \"light\"] }\n",
    )
    .unwrap()
    .modules
    .brightness;
    assert_eq!(modules.device.as_deref(), Some("apple-panel-bl"));
    assert_eq!(modules.step, 10);
}

#[test]
#[cfg(feature = "brightness")]
fn a_brightness_icon_is_read_whole() {
    use crate::modules::brightness::BrightnessIcon;
    let modules = read("").unwrap().modules.brightness;
    assert!(modules.icon.is_none());
    assert!(modules.show_text);
    let modules = read(
        "left = [\"brightness\"]\n\
         [brightness]\n\
         icon = \"B\"\n\
         show-text = false\n",
    )
    .unwrap()
    .modules
    .brightness;
    assert_eq!(modules.icon, Some(BrightnessIcon::One('B')));
    assert!(!modules.show_text);
    // Four glyphs, dim to bright: the level picks one.
    let modules = read("[brightness]\nicon = [\"0\", \"1\", \"2\", \"3\"]\n")
        .unwrap()
        .modules
        .brightness;
    assert_eq!(
        modules.icon,
        Some(BrightnessIcon::Levels(['0', '1', '2', '3']))
    );
    // And two reads of it are equal configs (a reload compares).
    let a = read("[brightness]\nicon = [\"0\", \"1\", \"2\", \"3\"]\n").unwrap();
    let b = read("[brightness]\nicon = [\"0\", \"1\", \"2\", \"3\"]\n").unwrap();
    assert_eq!(a, b);
    // A path icon, and two reads of it are equal configs too.
    let modules = read("[brightness]\nicon-path = \"M0 0h10v10z\"\n")
        .unwrap()
        .modules
        .brightness;
    assert!(matches!(modules.icon, Some(BrightnessIcon::Art(_))));
    let a = read("[brightness]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    let b = read("[brightness]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    assert_eq!(a, b);
}

#[test]
#[cfg(feature = "brightness")]
fn a_brightness_icon_is_refused_loudly() {
    for (text, key) in [
        ("[brightness]\nicon = \"too long\"\n", "brightness.icon"),
        // The 4-glyph array: exactly 4 entries, each one glyph; anything
        // else is refused naming the key.
        (
            "[brightness]\nicon = [\"0\", \"1\", \"2\"]\n",
            "brightness.icon",
        ),
        (
            "[brightness]\nicon = [\"0\", \"1\", \"2\", \"3\", \"4\"]\n",
            "brightness.icon",
        ),
        (
            "[brightness]\nicon = [\"0\", \"too long\", \"2\", \"3\"]\n",
            "brightness.icon",
        ),
        (
            "[brightness]\nicon = [\"0\", 1, \"2\", \"3\"]\n",
            "brightness.icon",
        ),
        ("[brightness]\nicon = 3\n", "brightness.icon"),
        // At most one static icon, and levels beside a path or picture
        // are two icons; no viewbox without a path.
        (
            "[brightness]\nicon = \"B\"\nicon-path = \"M0 0h10v10z\"\n",
            "brightness.icon-path",
        ),
        (
            "[brightness]\nicon = [\"0\", \"1\", \"2\", \"3\"]\nicon-path = \"M0 0h10v10z\"\n",
            "brightness.icon-path",
        ),
        (
            "[brightness]\nicon-viewbox = \"0 0 24 24\"\n",
            "brightness.icon-viewbox",
        ),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
}

#[test]
#[cfg(feature = "network")]
fn a_network_section_is_read_whole() {
    let modules = read("").unwrap().modules.network;
    assert!(modules.interface.is_none());
    assert!(modules.show_ssid);
    assert!(modules.menu_command.is_empty());
    assert!(modules.connect_command.is_empty());
    assert!(modules.icon.is_none());
    assert!(modules.icon_ethernet.is_none());
    assert!(modules.icon_wifi.is_none());
    assert!(modules.icon_vpn.is_none());
    assert!(modules.icon_offline.is_none());
    assert!(modules.show_text);
    let modules = read(
        "left = [\"network\"]\n\
         [network]\n\
         interface = \"wlan0\"\n\
         show-ssid = false\n\
         menu-command = [\"fuzzel\", \"--dmenu\"]\n\
         connect-command = [\"nmcli\", \"device\", \"wifi\", \"connect\"]\n\
         on-click = \"menu\"\n",
    )
    .unwrap()
    .modules
    .network;
    assert_eq!(modules.interface.as_deref(), Some("wlan0"));
    assert!(!modules.show_ssid);
    assert_eq!(modules.menu_command, ["fuzzel", "--dmenu"]);
    assert_eq!(
        modules.connect_command,
        ["nmcli", "device", "wifi", "connect"]
    );
    let modules = read(
        "left = [\"network\"]\n\
         [network]\n\
         icon = \"N\"\n\
         icon-ethernet = \"E\"\n\
         icon-wifi = \"W\"\n\
         icon-vpn = \"V\"\n\
         icon-offline = \"O\"\n\
         show-text = false\n",
    )
    .unwrap()
    .modules
    .network;
    assert_eq!(modules.icon, Some(crate::icon::Icon::Glyph('N')));
    assert_eq!(modules.icon_ethernet, Some(crate::icon::Icon::Glyph('E')));
    assert_eq!(
        modules.icon_wifi,
        Some(crate::modules::network::WifiIcon::One('W'))
    );
    assert_eq!(modules.icon_vpn, Some(crate::icon::Icon::Glyph('V')));
    assert_eq!(modules.icon_offline, Some(crate::icon::Icon::Glyph('O')));
    assert!(!modules.show_text);
    // A path icon, and two reads of it are equal configs (a reload
    // compares).
    let modules = read("[network]\nicon-path = \"M0 0h10v10z\"\n")
        .unwrap()
        .modules
        .network;
    assert!(matches!(modules.icon, Some(crate::icon::Icon::Art(_))));
    let a = read("[network]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    let b = read("[network]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    assert_eq!(a, b);
}

#[test]
#[cfg(feature = "network")]
fn a_four_glyph_wifi_icon_is_read_whole() {
    // Four glyphs, weakest to strongest: the level picks one.
    let modules = read("[network]\nicon-wifi = [\"1\", \"2\", \"3\", \"4\"]\n")
        .unwrap()
        .modules
        .network;
    assert_eq!(
        modules.icon_wifi,
        Some(crate::modules::network::WifiIcon::Levels([
            '1', '2', '3', '4'
        ]))
    );
    // And two reads of it are equal configs (a reload compares).
    let a = read("[network]\nicon-wifi = [\"1\", \"2\", \"3\", \"4\"]\n").unwrap();
    let b = read("[network]\nicon-wifi = [\"1\", \"2\", \"3\", \"4\"]\n").unwrap();
    assert_eq!(a, b);
}

#[test]
#[cfg(feature = "network")]
fn a_network_section_is_refused_loudly() {
    for (text, key) in [
        ("[network]\ninterface = \"\"\n", "network.interface"),
        (
            "[network]\ninterface = \"0123456789abcdef\"\n",
            "network.interface",
        ),
        ("[network]\nmenu-command = [\"\"]\n", "network.menu-command"),
        (
            "[network]\nconnect-command = [\"\"]\n",
            "network.connect-command",
        ),
        ("[network]\nwhatever = 1\n", "whatever"),
        ("[network]\non-click = \"raise\"\n", "network.on-click"),
        ("[network]\non-click = \"menu 2\"\n", "network.on-click"),
        // The icon keys refuse like the clock's: at most one static
        // icon, one glyph per state, no viewbox without a path.
        (
            "[network]\nicon = \"N\"\nicon-path = \"M0 0h10v10z\"\n",
            "network.icon-path",
        ),
        ("[network]\nicon-wifi = \"too long\"\n", "network.icon-wifi"),
        // The 4-glyph array: exactly 4 entries, each one glyph; anything
        // else is refused naming the key.
        (
            "[network]\nicon-wifi = [\"1\", \"2\", \"3\"]\n",
            "network.icon-wifi",
        ),
        (
            "[network]\nicon-wifi = [\"1\", \"2\", \"3\", \"4\", \"5\"]\n",
            "network.icon-wifi",
        ),
        (
            "[network]\nicon-wifi = [\"1\", \"too long\", \"3\", \"4\"]\n",
            "network.icon-wifi",
        ),
        (
            "[network]\nicon-wifi = [\"1\", 2, \"3\", \"4\"]\n",
            "network.icon-wifi",
        ),
        ("[network]\nicon-wifi = 3\n", "network.icon-wifi"),
        (
            "[network]\nicon-viewbox = \"0 0 24 24\"\n",
            "network.icon-viewbox",
        ),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
    // Type errors come from the TOML layer and name the key without its
    // section.
    for (text, key) in [
        ("[network]\nshow-ssid = \"yes\"\n", "show-ssid"),
        ("[network]\nmenu-command = \"fuzzel\"\n", "menu-command"),
        (
            "[network]\nconnect-command = \"nmcli\"\n",
            "connect-command",
        ),
        ("[network]\ninterface = 3\n", "interface"),
        ("[network]\nshow-text = \"yes\"\n", "show-text"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
}

#[test]
#[cfg(all(feature = "network", feature = "popup"))]
fn a_network_popup_binding_is_accepted() {
    // Opt-in, as the volume popup is: a click opens the list, and `connect`
    // takes its row number.
    read("left = [\"network\"]\n[network]\non-click = \"popup\"\n").unwrap();
    read("left = [\"network\"]\n[network]\non-click = \"connect 1\"\n").unwrap();
}

#[test]
#[cfg(feature = "brightness")]
fn a_brightness_section_is_refused_loudly() {
    for (text, key) in [
        ("[brightness]\ndevice = \"\"\n", "brightness.device"),
        (
            "[brightness]\ndevice = \"../escape\"\n",
            "brightness.device",
        ),
        ("[brightness]\nstep = 0\n", "brightness.step"),
        ("[brightness]\nstep = 51\n", "brightness.step"),
        ("[brightness]\nwhatever = 1\n", "whatever"),
        // `raise` takes no number, `set` takes one.
        (
            "[brightness]\non-click = \"raise 2\"\n",
            "brightness.on-click",
        ),
        ("[brightness]\non-click = \"set\"\n", "brightness.on-click"),
        (
            "[brightness]\non-click = \"frobnicate\"\n",
            "brightness.on-click",
        ),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
    // Type errors come from the TOML layer and name the key without its
    // section.
    for (text, key) in [
        ("[brightness]\nstep = \"five\"\n", "step"),
        ("[brightness]\ndevice = 3\n", "device"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
}

#[test]
#[cfg(feature = "battery")]
fn a_battery_section_is_read_whole() {
    use crate::modules::battery::{Batteries, DEFAULT_URGENT_BELOW, DEFAULT_WARN_BELOW};
    let modules = read("").unwrap().modules.battery;
    assert_eq!(modules.warn_below, DEFAULT_WARN_BELOW);
    assert_eq!(modules.urgent_below, DEFAULT_URGENT_BELOW);
    assert_eq!(modules.batteries, Batteries::Combine);
    assert!(modules.on_low.is_none());
    let modules = read(
        "left = [\"battery\"]\n\
         [battery]\n\
         warn-below = 30\n\
         urgent-below = 15\n\
         batteries = \"first\"\n\
         on-low = { exec = [\"notify-send\", \"low\"] }\n\
         on-click = { exec = [\"foot\", \"-e\", \"powertop\"] }\n",
    )
    .unwrap()
    .modules
    .battery;
    assert_eq!(modules.warn_below, 30);
    assert_eq!(modules.urgent_below, 15);
    assert_eq!(modules.batteries, Batteries::First);
    assert_eq!(
        modules.on_low,
        Some(vec!["notify-send".to_owned(), "low".to_owned()])
    );
}

#[test]
#[cfg(feature = "battery")]
fn a_battery_section_is_refused_loudly() {
    for (text, key) in [
        ("[battery]\nwarn-below = 101\n", "battery.warn-below"),
        ("[battery]\nurgent-below = 101\n", "battery.urgent-below"),
        ("[battery]\nbatteries = \"many\"\n", "battery.batteries"),
        ("[battery]\nwhatever = 1\n", "whatever"),
        // An inverted band (warn below urgent) would never show: refused.
        (
            "[battery]\nwarn-below = 5\nurgent-below = 10\n",
            "battery.warn-below",
        ),
        ("[battery]\nurgent-below = 21\n", "battery.warn-below"),
        // The hook takes `{ exec = [...] }`, one key, exec only.
        ("[battery]\non-low = \"notify-send\"\n", "battery.on-low"),
        ("[battery]\non-low = {}\n", "battery.on-low"),
        (
            "[battery]\non-low = { exec = [\"a\"], extra = 1 }\n",
            "battery.on-low",
        ),
        (
            "[battery]\non-low = { scoot = \"quit\" }\n",
            "battery.on-low",
        ),
        (
            "[battery]\non-low = { exec = \"notify-send\" }\n",
            "battery.on-low",
        ),
        ("[battery]\non-low = { exec = [] }\n", "battery.on-low"),
        // The module defines no actions of its own: a string names
        // nothing, and a number has nothing to take it.
        ("[battery]\non-click = \"raise\"\n", "battery.on-click"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
}

#[test]
#[cfg(feature = "battery")]
fn a_battery_icon_is_read_whole() {
    use crate::icon::Icon;
    use crate::modules::battery::BatteryIcon;
    let modules = read("").unwrap().modules.battery;
    assert!(modules.icon.is_none());
    assert!(modules.icon_charging.is_none());
    assert!(modules.icon_full.is_none());
    assert!(modules.show_text);
    let modules = read(
        "left = [\"battery\"]\n\
         [battery]\n\
         icon = \"B\"\n\
         icon-charging = \"C\"\n\
         icon-full = \"F\"\n\
         show-text = false\n",
    )
    .unwrap()
    .modules
    .battery;
    assert_eq!(modules.icon, Some(BatteryIcon::One('B')));
    assert_eq!(modules.icon_charging, Some(Icon::Glyph('C')));
    assert_eq!(modules.icon_full, Some(Icon::Glyph('F')));
    assert!(!modules.show_text);
    // Five glyphs, empty to full: the level picks one.
    let modules = read("[battery]\nicon = [\"0\", \"1\", \"2\", \"3\", \"4\"]\n")
        .unwrap()
        .modules
        .battery;
    assert_eq!(
        modules.icon,
        Some(BatteryIcon::Levels(['0', '1', '2', '3', '4']))
    );
    // And two reads of it are equal configs (a reload compares).
    let a = read("[battery]\nicon = [\"0\", \"1\", \"2\", \"3\", \"4\"]\n").unwrap();
    let b = read("[battery]\nicon = [\"0\", \"1\", \"2\", \"3\", \"4\"]\n").unwrap();
    assert_eq!(a, b);
    // A path icon, and two reads of it are equal configs too.
    let modules = read("[battery]\nicon-path = \"M0 0h10v10z\"\n")
        .unwrap()
        .modules
        .battery;
    assert!(matches!(modules.icon, Some(BatteryIcon::Art(_))));
    let a = read("[battery]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    let b = read("[battery]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    assert_eq!(a, b);
}

#[test]
#[cfg(feature = "battery")]
fn a_battery_icon_is_refused_loudly() {
    for (text, key) in [
        ("[battery]\nicon = \"too long\"\n", "battery.icon"),
        // The 5-glyph array: exactly 5 entries, each one glyph; anything
        // else is refused naming the key.
        (
            "[battery]\nicon = [\"0\", \"1\", \"2\", \"3\"]\n",
            "battery.icon",
        ),
        (
            "[battery]\nicon = [\"0\", \"1\", \"2\", \"3\", \"4\", \"5\"]\n",
            "battery.icon",
        ),
        (
            "[battery]\nicon = [\"0\", \"too long\", \"2\", \"3\", \"4\"]\n",
            "battery.icon",
        ),
        (
            "[battery]\nicon = [\"0\", 1, \"2\", \"3\", \"4\"]\n",
            "battery.icon",
        ),
        ("[battery]\nicon = 3\n", "battery.icon"),
        // At most one static icon, and levels beside a path or picture
        // are two icons; no viewbox without a path.
        (
            "[battery]\nicon = \"B\"\nicon-path = \"M0 0h10v10z\"\n",
            "battery.icon-path",
        ),
        (
            "[battery]\nicon = [\"0\", \"1\", \"2\", \"3\", \"4\"]\nicon-path = \"M0 0h10v10z\"\n",
            "battery.icon-path",
        ),
        (
            "[battery]\nicon-viewbox = \"0 0 24 24\"\n",
            "battery.icon-viewbox",
        ),
        (
            "[battery]\nicon-charging = \"too long\"\n",
            "battery.icon-charging",
        ),
        ("[battery]\nicon-full = \"too long\"\n", "battery.icon-full"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
}

#[test]
#[cfg(feature = "tray")]
fn a_tray_section_is_read_whole() {
    let modules = read("").unwrap().modules.tray;
    assert_eq!(modules, crate::modules::tray::Settings::default());
    let config = read(
        "left = [\"tray\"]\n\
         [tray]\n\
         on-click = \"activate 0\"\n\
         on-scroll-up = \"wheel-up 1\"\n",
    )
    .unwrap();
    assert!(config.layout.left.contains(&"tray"));
    let bindings = config.modules.bindings_of("tray");
    assert!(!bindings.is_empty());
    // The scroll convention defaults to GTK and reads `qt`.
    assert_eq!(
        config.modules.tray.scroll_convention,
        crate::modules::tray::ScrollConvention::Gtk
    );
    let config = read("[tray]\nscroll-convention = \"qt\"\n").unwrap();
    assert_eq!(
        config.modules.tray.scroll_convention,
        crate::modules::tray::ScrollConvention::Qt
    );
}

#[test]
#[cfg(feature = "tray")]
fn a_tray_section_is_refused_loudly() {
    for (text, key) in [
        ("[tray]\nwhatever = 1\n", "whatever"),
        // `activate` takes a number.
        ("[tray]\non-click = \"activate\"\n", "tray.on-click"),
        ("[tray]\non-click = \"frobnicate 0\"\n", "tray.on-click"),
        ("[tray]\nmargin = 99999\n", "tray.margin"),
        (
            "[tray]\nscroll-convention = \"kde\"\n",
            "tray.scroll-convention",
        ),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
}

#[cfg(feature = "popup")]
#[test]
fn a_tooltip_delay_defaults_to_half_a_second_and_zero_turns_tooltips_off() {
    assert_eq!(read("").unwrap().tooltip_delay, 500);
    assert_eq!(
        read("[bar]\ntooltip-delay = 250\n").unwrap().tooltip_delay,
        250
    );
    assert_eq!(read("[bar]\ntooltip-delay = 0\n").unwrap().tooltip_delay, 0);
    assert_eq!(
        read("[bar]\ntooltip-delay = 10000\n")
            .unwrap()
            .tooltip_delay,
        10_000
    );
}

#[cfg(feature = "popup")]
#[test]
fn a_tooltip_delay_out_of_range_or_not_a_whole_number_is_refused_naming_the_key() {
    for bad in ["10001", "-1", "0.5", "\"slow\"", "true"] {
        let error = read(&format!("[bar]\ntooltip-delay = {bad}\n"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("tooltip-delay"), "{bad}: {error}");
    }
}

#[cfg(not(feature = "popup"))]
#[test]
fn without_popups_there_is_no_tooltip_delay_key() {
    let error = read("[bar]\ntooltip-delay = 250\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("tooltip-delay"), "{error}");
}

#[cfg(feature = "popup")]
#[test]
fn a_popup_radius_follows_the_bar_and_is_bounded() {
    // A square bar's popups are floating surfaces: the shared radius.
    assert_eq!(read("").unwrap().popup_radius, scootui::surface::RADIUS);
    assert_eq!(
        read("[bar]\nradius = 0\n").unwrap().popup_radius,
        scootui::surface::RADIUS
    );
    assert_eq!(read("[bar]\nradius = 12\n").unwrap().popup_radius, 12);
    let config = read("[bar]\nradius = 12\npopup-radius = 4\n").unwrap();
    assert_eq!(config.popup_radius, 4);
    assert_eq!(config.style().popup_radius, 4);
    assert_eq!(
        read("[bar]\nradius = 12\npopup-radius = 0\n")
            .unwrap()
            .popup_radius,
        0
    );
    assert_eq!(
        read("[bar]\npopup-radius = 512\n").unwrap().popup_radius,
        512
    );
}

#[cfg(feature = "popup")]
#[test]
fn a_popup_radius_past_its_max_or_not_a_whole_number_is_refused() {
    for bad in ["513", "-1", "1.5", "\"8\"", "true"] {
        let error = read(&format!("[bar]\npopup-radius = {bad}\n"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("popup-radius"), "{bad}: {error}");
    }
}

#[cfg(not(feature = "popup"))]
#[test]
fn without_popups_there_is_no_popup_radius_key() {
    let error = read("[bar]\npopup-radius = 8\n").unwrap_err().to_string();
    assert!(error.contains("popup-radius"), "{error}");
}

#[test]
#[cfg(feature = "media")]
fn a_media_section_is_read_whole() {
    use crate::modules::media::DEFAULT_MAX_WIDTH;
    let modules = read("").unwrap().modules.media;
    assert_eq!(modules, crate::modules::media::Settings::default());
    assert!(modules.player.is_none());
    assert_eq!(modules.max_width, DEFAULT_MAX_WIDTH);
    let config = read(
        "left = [\"media\"]\n\
         [media]\n\
         player = \"spotify\"\n\
         max-width = 200\n\
         margin = 4\n\
         on-click = \"play-pause\"\n\
         on-scroll-up = \"previous\"\n\
         on-scroll-down = \"next\"\n\
         on-middle-click = { exec = [\"foot\", \"-e\", \"ncmpcpp\"] }\n",
    )
    .unwrap();
    assert!(config.layout.left.contains(&"media"));
    assert_eq!(config.modules.media.player.as_deref(), Some("spotify"));
    assert_eq!(config.modules.media.max_width, 200);
    assert!(!config.modules.bindings_of("media").is_empty());
    // A dotted name is a name (`org.example.Player`).
    assert!(read("[media]\nplayer = \"org.example.Player\"\n").is_ok());
}

#[test]
#[cfg(feature = "media")]
fn a_media_section_is_refused_loudly() {
    for (text, key) in [
        ("[media]\nplayer = \"\"\n", "media.player"),
        ("[media]\nplayer = \"has space\"\n", "media.player"),
        ("[media]\nplayer = \"a/b\"\n", "media.player"),
        ("[media]\nmax-width = 0\n", "media.max-width"),
        ("[media]\nmax-width = 4097\n", "media.max-width"),
        ("[media]\nmargin = 99999\n", "media.margin"),
        ("[media]\nwhatever = 1\n", "whatever"),
        // The actions take no number, and there is no `seek`.
        ("[media]\non-click = \"next 2\"\n", "media.on-click"),
        ("[media]\non-click = \"seek\"\n", "media.on-click"),
        // The icon keys refuse like the clock's: at most one static
        // icon, one glyph per state, no viewbox without a path.
        (
            "[media]\nicon = \"M\"\nicon-path = \"M0 0h10v10z\"\n",
            "media.icon-path",
        ),
        (
            "[media]\nicon-playing = \"too long\"\n",
            "media.icon-playing",
        ),
        ("[media]\nicon-paused = \"too long\"\n", "media.icon-paused"),
        (
            "[media]\nicon-viewbox = \"0 0 24 24\"\n",
            "media.icon-viewbox",
        ),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
    // Type errors come from the TOML layer and name the key without its
    // section.
    for (text, key) in [
        ("[media]\nplayer = 3\n", "player"),
        ("[media]\nmax-width = \"wide\"\n", "max-width"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
}

#[test]
#[cfg(feature = "media")]
fn a_media_icon_is_read_whole() {
    use crate::icon::Icon;
    let modules = read("").unwrap().modules.media;
    assert!(modules.icon.is_none());
    assert!(modules.icon_playing.is_none());
    assert!(modules.icon_paused.is_none());
    assert!(modules.show_text);
    let modules = read(
        "left = [\"media\"]\n\
         [media]\n\
         icon = \"M\"\n\
         icon-playing = \">\"\n\
         icon-paused = \"=\"\n\
         show-text = false\n",
    )
    .unwrap()
    .modules
    .media;
    assert_eq!(modules.icon, Some(Icon::Glyph('M')));
    assert_eq!(modules.icon_playing, Some(Icon::Glyph('>')));
    assert_eq!(modules.icon_paused, Some(Icon::Glyph('=')));
    assert!(!modules.show_text);
    // A path icon, and two reads of it are equal configs (a reload
    // compares).
    let modules = read("[media]\nicon-path = \"M0 0h10v10z\"\n")
        .unwrap()
        .modules
        .media;
    assert!(matches!(modules.icon, Some(Icon::Art(_))));
    let a = read("[media]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    let b = read("[media]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    assert_eq!(a, b);
}

/// Without the feature the section is a loud error naming the key, as the
/// missing flag would be.
#[test]
#[cfg(not(feature = "media"))]
fn a_media_section_without_the_feature_is_refused() {
    let error = read("[media]\nplayer = \"mpv\"\n").unwrap_err().to_string();
    assert!(error.contains("player"), "{error}");
}

#[test]
#[cfg(feature = "bluetooth")]
fn a_bluetooth_section_is_read_whole() {
    let modules = read("").unwrap().modules.bluetooth;
    assert_eq!(modules, crate::modules::bluetooth::Settings::default());
    assert!(modules.menu_command.is_empty());
    let config = read(
        "left = [\"bluetooth\"]\n\
         [bluetooth]\n\
         menu-command = [\"fuzzel\", \"--dmenu\"]\n\
         on-click = \"toggle\"\n\
         on-right-click = \"menu\"\n",
    )
    .unwrap();
    assert!(config.layout.left.contains(&"bluetooth"));
    assert_eq!(config.modules.bluetooth.menu_command, ["fuzzel", "--dmenu"]);
    assert!(!config.modules.bindings_of("bluetooth").is_empty());
}

#[test]
#[cfg(feature = "bluetooth")]
fn a_bluetooth_section_is_refused_loudly() {
    for (text, key) in [
        (
            "[bluetooth]\nmenu-command = [\"\"]\n",
            "bluetooth.menu-command",
        ),
        ("[bluetooth]\nwhatever = 1\n", "whatever"),
        // The actions take no number, and there is no `pair`.
        (
            "[bluetooth]\non-click = \"toggle 2\"\n",
            "bluetooth.on-click",
        ),
        ("[bluetooth]\non-click = \"pair\"\n", "bluetooth.on-click"),
        // The icon keys refuse like the clock's: at most one static
        // icon, one glyph per state, no viewbox without a path.
        (
            "[bluetooth]\nicon = \"B\"\nicon-path = \"M0 0h10v10z\"\n",
            "bluetooth.icon-path",
        ),
        (
            "[bluetooth]\nicon-off = \"too long\"\n",
            "bluetooth.icon-off",
        ),
        ("[bluetooth]\nicon-on = \"too long\"\n", "bluetooth.icon-on"),
        (
            "[bluetooth]\nicon-connected = \"too long\"\n",
            "bluetooth.icon-connected",
        ),
        (
            "[bluetooth]\nicon-viewbox = \"0 0 24 24\"\n",
            "bluetooth.icon-viewbox",
        ),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
    // Type errors come from the TOML layer and name the key without its
    // section.
    let error = read("[bluetooth]\nmenu-command = \"fuzzel\"\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("menu-command"), "{error}");
}

#[test]
#[cfg(feature = "bluetooth")]
fn a_bluetooth_icon_is_read_whole() {
    use crate::icon::Icon;
    let modules = read("").unwrap().modules.bluetooth;
    assert!(modules.icon.is_none());
    assert!(modules.icon_off.is_none());
    assert!(modules.icon_on.is_none());
    assert!(modules.icon_connected.is_none());
    assert!(modules.show_text);
    let modules = read(
        "left = [\"bluetooth\"]\n\
         [bluetooth]\n\
         icon = \"B\"\n\
         icon-off = \"0\"\n\
         icon-on = \"1\"\n\
         icon-connected = \"C\"\n\
         show-text = false\n",
    )
    .unwrap()
    .modules
    .bluetooth;
    assert_eq!(modules.icon, Some(Icon::Glyph('B')));
    assert_eq!(modules.icon_off, Some(Icon::Glyph('0')));
    assert_eq!(modules.icon_on, Some(Icon::Glyph('1')));
    assert_eq!(modules.icon_connected, Some(Icon::Glyph('C')));
    assert!(!modules.show_text);
    // A path icon, and two reads of it are equal configs (a reload
    // compares).
    let modules = read("[bluetooth]\nicon-path = \"M0 0h10v10z\"\n")
        .unwrap()
        .modules
        .bluetooth;
    assert!(matches!(modules.icon, Some(Icon::Art(_))));
    let a = read("[bluetooth]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    let b = read("[bluetooth]\nicon-path = \"M0 0h10v10z\"\n").unwrap();
    assert_eq!(a, b);
}

/// Without the feature the section is a loud error naming the key, as the
/// missing flag would be.
#[test]
#[cfg(not(feature = "bluetooth"))]
fn a_bluetooth_section_without_the_feature_is_refused() {
    let error = read("[bluetooth]\nmenu-command = [\"fuzzel\"]\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("menu-command"), "{error}");
}

#[test]
#[cfg(feature = "power")]
fn a_power_section_is_read_whole() {
    let modules = read("").unwrap().modules.power;
    assert_eq!(modules, crate::modules::power::Settings::default());
    assert!(modules.icon.is_none());
    assert!(modules.commands.iter().all(Vec::is_empty));
    assert!(modules.hidden.iter().all(|hidden| !hidden));
    let config = read(
        "left = [\"power\"]\n\
         [power]\n\
         icon = \"⏻\"\n\
         icon-logout = \"l\"\n\
         rows = [\"lock\", \"logout\"]\n\
         lock-command = [\"loginctl\", \"lock-session\"]\n\
         logout-command = [\"sh\", \"-c\", \"x\"]\n\
         on-right-click = \"logout\"\n",
    )
    .unwrap();
    assert!(config.layout.left.contains(&"power"));
    assert_eq!(
        config.modules.power.icon,
        Some(crate::icon::Icon::Glyph('⏻'))
    );
    assert_eq!(
        config.modules.power.row_icons[1],
        Some(crate::icon::Icon::Glyph('l'))
    );
    assert_eq!(
        config.modules.power.hidden,
        [false, false, true, true, true]
    );
    assert_eq!(
        config.modules.power.commands[0],
        ["loginctl", "lock-session"]
    );
    // The click binding is the popup's, as read.
    let bindings = config.modules.bindings_of("power");
    assert!(!bindings.is_empty());
    // An explicit click binding wins over nothing: no keys means no
    // bindings entry at all.
    let config = read("[power]\n").unwrap();
    assert!(config.modules.bindings_of("power").is_empty());
}

#[test]
#[cfg(feature = "power")]
fn a_power_section_is_refused_loudly() {
    for (text, key) in [
        ("[power]\nrows = [\"quit\"]\n", "power.rows"),
        ("[power]\nicon = \"ab\"\n", "power.icon"),
        ("[power]\nicon-lock = \"\"\n", "power.icon-lock"),
        (
            "[power]\nicon = \"⏻\"\nicon-path = \"M0 0h24v24H0z\"\n",
            "power.icon-path",
        ),
        ("[power]\nlock-command = [\"\"]\n", "power.lock-command"),
        ("[power]\nwhatever = 1\n", "whatever"),
        // The actions take no number, and there is no `quit`.
        ("[power]\non-click = \"logout 2\"\n", "power.on-click"),
        ("[power]\non-click = \"quit\"\n", "power.on-click"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
    // An argument past the bound names its key.
    let long = "x".repeat(crate::action::MAX_EXEC_ARG + 1);
    let error = read(&format!("[power]\nsuspend-command = [\"s\", \"{long}\"]\n"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("power.suspend-command"), "{error}");
    // Type errors come from the TOML layer and name the key without its
    // section.
    let error = read("[power]\nlock-command = \"loginctl\"\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("lock-command"), "{error}");
}

/// Without the feature the section is a loud error naming the key, as the
/// missing flag would be.
#[test]
#[cfg(not(feature = "power"))]
fn a_power_section_without_the_feature_is_refused() {
    let error = read("[power]\nlock-command = [\"loginctl\"]\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("lock-command"), "{error}");
}

#[test]
#[cfg(feature = "minimap")]
fn a_minimap_section_reads_and_follows_the_workspaces_inset() {
    use crate::modules::minimap::DEFAULT_MAX_WIDTH;
    let minimap = read("").unwrap().modules.minimap;
    assert_eq!(minimap.max_width, DEFAULT_MAX_WIDTH);
    assert!(minimap.show_empty && minimap.stack);
    assert_eq!((minimap.active_color, minimap.inset), (None, None));
    let config = read(
        "left = [\"minimap\"]\n[minimap]\nmax-width = 80\nshow-empty = false\nstack = false\n\
         active-color = \"#ff0088\"\npill-inset = 4\non-scroll-down = \"next\"\n\
         on-click = \"focus 2\"\n",
    )
    .unwrap();
    let minimap = &config.modules.minimap;
    assert_eq!(minimap.max_width, 80);
    assert!(!minimap.show_empty && !minimap.stack);
    assert_eq!(
        minimap.active_color,
        Some(crate::color::Color::parse("#ff0088").unwrap())
    );
    assert_eq!(minimap.inset, Some(4));
    assert!(!config.modules.bindings_of("minimap").is_empty());
}

#[test]
#[cfg(feature = "minimap")]
fn a_minimap_section_is_refused_loudly() {
    for (text, key) in [
        ("[minimap]\nmax-width = 15\n", "minimap.max-width"),
        ("[minimap]\nmax-width = 513\n", "minimap.max-width"),
        ("[minimap]\npill-inset = 5000\n", "minimap.pill-inset"),
        (
            "[minimap]\nactive-color = \"pink\"\n",
            "minimap.active-color",
        ),
        ("[minimap]\non-click = \"wiggle\"\n", "minimap.on-click"),
        ("[minimap]\non-click = \"next 2\"\n", "minimap.on-click"),
        ("[minimap]\non-click = \"focus\"\n", "minimap.on-click"),
        ("[minimap]\nwhatever = 1\n", "whatever"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
    for (text, key) in [
        ("[minimap]\nshow-empty = \"yes\"\n", "show-empty"),
        ("[minimap]\nmax-width = -1\n", "max-width"),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(key), "{text:?}: {error}");
    }
}

/// `bar.font-weight`: regular unset, any weight 100 to 900 taken as given
/// (the text draws the family's nearest face), and the bar's text carries
/// it as its body weight.
#[test]
fn the_font_weight_is_read_and_reaches_the_text() {
    assert_eq!(read("").unwrap().font_weight, 400);
    for weight in [100u16, 500, 550, 900] {
        let config = read(&format!("[bar]\nfont-weight = {weight}\n")).unwrap();
        assert_eq!(config.font_weight, weight);
    }
    // With a font file the bar loads, the text's body weight is the
    // config's (a missing Medium face draws regular: no refusal).
    let dir = std::env::temp_dir().join(format!("scootbar-weight-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let font = dir.join("Face-Regular.ttf");
    std::fs::write(&font, scootui::testfont::build()).unwrap();
    let mut config = read("[bar]\nfont-weight = 500\n").unwrap();
    config.font = Some(font);
    let text = config.text().unwrap();
    assert_eq!(text.body_weight(), 500);
    assert_eq!(text.faces().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
