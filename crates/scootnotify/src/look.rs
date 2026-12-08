//! The look layer: `<state>/look/notify.toml`, read at start and on
//! re-theme.
//!
//! The fragment carries the thirteen shell-app color roles plus the
//! dotless `font`, `font-size`, `opacity` and `radius` (rendered by
//! `scoot-look`, overridden per key through `[apps.scootnotify]`), and,
//! when the look has `[state]`, the ladder's `hairline`, `state-hover` and
//! `state-selected` tints. Those three are the renderer's own keys, never
//! an `[apps.scootnotify]` override: `[state]` is where a look tunes them.
//! Every ordinary key passes the allowlist and the value grammar
//! (`scoot_look::allowlist::check_app_value`); the three state tints are
//! the renderer's own and are checked as tints instead. A refused key
//! keeps its built-in default and is reported, never wedging the daemon. A
//! missing or dangling layer is "no look", not an error.
//!
//! Onto the six-token [`Theme`](scootui::theme::Theme) the card paints
//! read:
//!
//! | Element | Role | Field |
//! |---|---|---|
//! | Card fill | `surface` (default `background`) | [`Look::surface`] |
//! | Summary | `foreground` | `theme.foreground` |
//! | Body, app name | `dim`, or `foreground` under 4.5:1 | [`Look::body_ink`] |
//! | Time, close glyph, "N more" | `dim` | `theme.dim` |
//! | Ring (low, normal) | the ladder's hairline over `surface` | [`Look::ladder`], [`Look::over_surface`] |
//! | Ring, critical | `urgent` | `theme.urgent` |
//! | Tile, first button fill, mark | the app's accent, `urgent` critical, else `accent` | [`scootui::app_color::app_accent`] |
//! | Hovered quiet button, close, pill | the ladder's hover over `surface` | [`Look::ladder`] |
//! | Glow (`shadow = "glow"`) | `border` low, `focus` normal, `urgent` critical | [`Look::border`], [`Look::focus`] |
//! | Progress bar (a critical card) | `accent` over a `dim` track (a quieter track when `accent` sits under 3:1 on `dim`) | `theme.accent`, [`Look::progress_track`] |
//! | Capsule ring | `accent` over a track of `foreground` at 22% of what is under it | `theme.accent`, [`RING_TRACK_ALPHA`] |
//! | Link text (underlined) | `accent` | `theme.accent` |
//!
//! `hover` and `match` (the card's hover fills come from the state
//! ladder now), `accent-fg` and `selection` are allowlisted and
//! grammar-checked but draw nothing on a card: there is no selected row, and links and the
//! progress bar take `accent` itself, so a look's quiet `selection` (a
//! row fill elsewhere) never lowers their contrast. `selection-text`
//! lands in `theme.background`, which no card part reads either (the tile
//! letter is the foreground or the surface, `scootui::app_color::Accent::on`).
//! Accepting them keeps the fragment forward-compatible: a role the cards
//! grow into never refused yesterday's look.
//!
//! Two more dotless keys give the cards depth, both optional and both
//! off by default (a look that sets neither paints exactly what it
//! always did): `shadow` (`none`, `soft`, `deep` or `glow`) and `fill`
//! (`solid` or `gradient`). A value outside those is reported and the
//! default stays.
//!
//! Motion is the third group, also optional and off by default: `motion`
//! (`none`, `ease-out` or `spring`), `motion-duration-ms` (0 to 1000),
//! `motion-bounce` (0 to 1) and, in a `[card]` table, `enter` and `exit`
//! (`slide`, `fade`, `scale` or `drop`). With `motion` absent or `none`
//! nothing moves and nothing is built for it. Out-of-range numbers are
//! refused at the grammar and clamped again here, so a hand-edited
//! fragment cannot ask for an hour-long slide.
//!
//! Card styles and typography are the fourth group, optional like the rest
//! and off by default: in `[card]`, `mark` (`none`, `stripe`, `dot` or
//! `badge`), `shape` (`rounded` or `pill`) and `app-accent` (a boolean:
//! each app's cards carry a color hashed from its name); in `[title]`,
//! `weight` (100 to 900) and `spacing` (-2 to 8 px per character) for the
//! summary line. See [`style`].
//!
//! The frosted backdrop is the fifth group, off by default: `backdrop`
//! (`none` or `frosted`), `backdrop-tint` (the fill's alpha over the blur,
//! 0 to 1) and `backdrop-blur` (0 to 64 logical pixels). Frosted, the
//! cards and the center paint scootbg's blurred wallpaper under their fill
//! (`scootui::frost`); `opacity` then no longer applies, since the fill
//! over the backdrop is opaque.
//!
//! The user's own `[effects]`, `[card]` and `[title]` tables in
//! `notify.toml` win per key over all of this ([`user`]).
//!
//! The `font` key names the look's UI family and `font-file` the file
//! `scoot look apply` resolved it to (fontconfig, or the look's own font
//! file). There is no fontconfig in this stack: the daemon draws with
//! `--font PATH`, else `font-file` as given, else the family's file found
//! by name in the usual font directories (`scootui::font::family`; the way
//! a hand-edited fragment, or one applied by an older tool, still works),
//! else the first usable well-known file, with a bold file beside it. A
//! reload that changes the family or the file builds the text again (see
//! `popup::App::retheme`).

use std::path::{Path, PathBuf};

pub mod style;
pub mod user;
pub use style::{CardMark, CardShape};
pub use user::apply_user;

use scootui::color::Color;
use scootui::motion::{Curve, DEFAULT_BOUNCE, DEFAULT_DURATION_MS, Timing};
use scootui::theme::{StateColors, Theme, Tint};

/// The default font size, in logical pixels: the contract's 10 pt
/// `popup-size` default (`clamp(1, 256, (pt*4+1)/3)`).
pub const DEFAULT_FONT_SIZE_PX: f32 = 13.0;
/// The default card corner radius, in logical pixels: the shared surface
/// radius.
pub const DEFAULT_RADIUS: u32 = scootui::surface::RADIUS;
/// The default icon theme, when the fragment names none: what the
/// looks resolve to (`Adwaita`).
pub const DEFAULT_ICON_THEME: &str = "Adwaita";

pub use scootui::effects::{FillStyle, ShadowStyle};

/// How a card arrives (`card.enter`) or leaves (`card.exit`). Every style
/// fades the card with the motion; the style adds a move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardMotion {
    /// Slides in from the edge the stack is anchored to.
    Slide,
    /// Fades only.
    Fade,
    /// Grows from a smaller card (shrinks on the way out).
    Scale,
    /// Drops in from above.
    Drop,
}

impl CardMotion {
    /// The style a `card.enter` or `card.exit` value names, if it names one.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "slide" => Some(Self::Slide),
            "fade" => Some(Self::Fade),
            "scale" => Some(Self::Scale),
            "drop" => Some(Self::Drop),
            _ => None,
        }
    }
}

/// The look's motion tokens as read from the fragment, before they are
/// clamped into a [`Timing`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionTokens {
    /// `motion`: `none` (the default) moves nothing.
    pub curve: Curve,
    /// `motion-duration-ms`.
    pub duration_ms: u32,
    /// `motion-bounce`, the spring's overshoot.
    pub bounce: f32,
    /// `card.enter`.
    pub enter: CardMotion,
    /// `card.exit`.
    pub exit: CardMotion,
}

impl Default for MotionTokens {
    fn default() -> Self {
        Self {
            curve: Curve::None,
            duration_ms: DEFAULT_DURATION_MS,
            bounce: DEFAULT_BOUNCE,
            enter: CardMotion::Slide,
            exit: CardMotion::Fade,
        }
    }
}

impl MotionTokens {
    /// The clamped timing these tokens ask for: [`Timing::NONE`] for
    /// `motion = none` or a zero duration.
    pub fn timing(&self) -> Timing {
        Timing::new(self.curve, self.duration_ms, self.bounce)
    }
}

/// How much of the foreground a capsule's ring track mixes into the card
/// under it, out of 255 (22%). Relative to the pixels there, not to
/// `surface`, so it stays visible on a washed, lifted or frosted card.
pub const RING_TRACK_ALPHA: u8 = 56;

/// The cards' resolved look: the widget theme plus the cards' own fill,
/// borders, size, opacity and radius.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The card theme (`background` carries `selection-text`'s default;
    /// see the module docs).
    pub theme: Theme,
    /// The card fill (`surface`).
    pub surface: Color,
    /// The normal-urgency glow tint (`focus`, `shadow = "glow"`).
    pub focus: Color,
    /// The low-urgency glow tint (`border`).
    pub border: Color,
    /// The text size in logical pixels (`font-size`, 1 to 256).
    pub font_size_px: f32,
    /// The card fill's alpha (`opacity`, 0 to 1).
    pub opacity: f32,
    /// The card corner radius in logical pixels (`radius`, 0 to 64).
    pub radius: u32,
    /// The look's UI family (`font`), looked for as a font file at start and
    /// when a reload changes it, when [`Look::font_file`] names none or
    /// cannot be used.
    pub font_family: String,
    /// The file `scoot look apply` resolved the family to (`font-file`):
    /// read as given, no font directory walked.
    pub font_file: Option<PathBuf>,
    /// The icon theme names resolve in (`[icons] theme`): the look's
    /// theme, `Adwaita` by default.
    pub icon_theme: String,
    /// The depth under each card (`shadow`).
    pub shadow: ShadowStyle,
    /// How the card fill is laid down (`fill`).
    pub fill: FillStyle,
    /// How cards move: arriving, leaving and restacking.
    pub motion: MotionTokens,
    /// The accent marker on each card (`card.mark`).
    pub mark: CardMark,
    /// The card outline (`card.shape`).
    pub shape: CardShape,
    /// Whether each app's cards carry a color from its name
    /// (`card.app-accent`).
    pub app_accent: bool,
    /// The summary's weight (`title.weight`, 100 to 900).
    pub title_weight: u16,
    /// Extra pixels after each summary character (`title.spacing`, -2 to
    /// 8).
    pub title_spacing: i32,
    /// The frosted backdrop under the cards and the center (`backdrop`,
    /// `backdrop-tint`, `backdrop-blur`): off unless the look or the
    /// user's `[effects]` turns it on.
    pub frost: scootui::frost::Settings,
}

impl Look {
    /// The progress bar's track: `dim`, unless the `accent` fill would sit
    /// under 3:1 on it (a mid-tone accent beside a mid-tone `dim`, as on
    /// most shipped looks); then a track an eighth of the way from the
    /// card's `surface` to its `foreground`, which the fill reads against.
    pub fn progress_track(&self) -> Color {
        if self.theme.accent.contrast_ratio(self.theme.dim) >= 3.0 {
            self.theme.dim
        } else {
            self.surface.mix(self.theme.foreground, 32)
        }
    }

    /// The corner radius cards are drawn with: `configured` (the config
    /// file's `radius`, when it sets one) over the look's own for a rounded
    /// card, [`style::PILL_RADIUS`] for a pill.
    /// Every paint cuts it back to half the card's own size, so a short
    /// card under a pill look is a true pill. The one place the outline
    /// is chosen: paint, shadow and its corner tables all read it.
    pub fn card_radius(&self, configured: Option<u32>) -> u32 {
        match self.shape {
            CardShape::Rounded => configured.unwrap_or(self.radius),
            CardShape::Pill => style::PILL_RADIUS,
        }
    }

    /// How many times a bold summary run is struck
    /// ([`style::title_strikes`]).
    pub fn title_strikes(&self) -> u8 {
        style::title_strikes(self.title_weight)
    }

    /// The face the summary's weight draws in (see [`style::title_face`]).
    pub fn title_face(&self) -> scootui::text::Face {
        style::title_face(self.title_weight)
    }

    /// The summary's letter spacing in logical pixels per character.
    pub fn title_tracking(&self) -> f32 {
        self.title_spacing as f32
    }

    /// The state ladder the card's hairlines and hover fills are drawn
    /// from: the look's own `[state]` when its theme carries one, else the
    /// default ladder of the foreground (`scootui`'s `StateColors::ladder`).
    pub fn ladder(&self) -> StateColors {
        self.theme
            .state
            .unwrap_or_else(|| StateColors::ladder(self.theme.foreground))
    }

    /// `tint` as it reads over the opaque card surface: the ring and the
    /// hover fills are resolved once against the surface, so no pixel is
    /// blended at paint.
    pub fn over_surface(&self, tint: Tint) -> Color {
        self.surface.mix(tint.color, tint.alpha)
    }

    /// The body and app-name ink: `dim` where it reads at 4.5:1 on the
    /// surface, else the foreground (a look whose `dim` is too faint for
    /// running text keeps it legible).
    pub fn body_ink(&self) -> Color {
        if self.theme.dim.contrast_ratio(self.surface) >= style::ACCENT_CONTRAST {
            self.theme.dim
        } else {
            self.theme.foreground
        }
    }

    /// Keeps the quiet ink legible over any wallpaper once the cards are
    /// frosted: the fill is then the surface at `backdrop-tint` over the
    /// blurred wallpaper, which on a dark look can be as light as the
    /// surface over white (and on a light look as dark as it over black).
    /// When `dim` falls under 4.5:1 against that worst fill, it moves
    /// toward the foreground, by the least that reaches 4.5:1, so the
    /// hierarchy keeps as much of its step as legibility allows. Unfrosted,
    /// nothing changes. Runs once per resolution of the look
    /// ([`user::apply_user`]), never at paint.
    pub fn settle_frost(&mut self) {
        if !self.frost.frosted {
            return;
        }
        // The fills dim text sits on: the surface and the ladder's hover
        // step over it (a hovered pill or center row), each frosted over
        // the worst wallpaper.
        let ladder = self.ladder();
        let fg = self.theme.foreground;
        let worst = [
            self.surface,
            self.surface.mix(ladder.hover.color, ladder.hover.alpha),
        ]
        .map(|fill| self.frost_worst(fill));
        let reads = |ink: Color| {
            worst
                .iter()
                .all(|on| ink.contrast_ratio(*on) >= style::ACCENT_CONTRAST)
        };
        let dim = self.theme.dim;
        if reads(dim) {
            return;
        }
        self.theme.dim = (1..=u8::MAX)
            .map(|toward| dim.mix(fg, toward))
            .find(|ink| reads(*ink))
            .unwrap_or(fg);
    }

    /// The frosted fill over the wallpaper that reads worst under the
    /// look's text: white under a dark look, black under a light one.
    pub fn frost_worst_fill(&self) -> Color {
        self.frost_worst(self.surface)
    }

    /// `fill` frosted over the wallpaper that reads worst under the look's
    /// text: `fill` at the tint over white (a dark look) or black (a light
    /// one). A card's own fill, washed or lifted, goes through this.
    pub fn frost_worst(&self, fill: Color) -> Color {
        let dark = self.surface.luminance() < self.theme.foreground.luminance();
        let extreme = if dark {
            Color {
                r: 255,
                g: 255,
                b: 255,
            }
        } else {
            Color { r: 0, g: 0, b: 0 }
        };
        extreme.mix(fill, self.frost.tint)
    }

    /// The card fill's top and bottom colors ([`FillStyle::stops`] over
    /// `surface`): the light is at the top whatever the look's polarity,
    /// and the shift is small enough that the text keeps its contrast
    /// across the card.
    pub fn fill_stops(&self) -> (Color, Color) {
        self.fill.stops(self.surface)
    }
}

impl Default for Look {
    fn default() -> Self {
        let theme = Theme::default();
        Self {
            theme,
            surface: Theme::default().background,
            focus: Theme::default().accent,
            border: Theme::default().dim,
            font_size_px: DEFAULT_FONT_SIZE_PX,
            opacity: 1.0,
            radius: DEFAULT_RADIUS,
            font_family: String::new(),
            font_file: None,
            icon_theme: DEFAULT_ICON_THEME.to_string(),
            shadow: ShadowStyle::None,
            fill: FillStyle::Solid,
            motion: MotionTokens::default(),
            mark: CardMark::None,
            shape: CardShape::Rounded,
            app_accent: true,
            title_weight: style::DEFAULT_TITLE_WEIGHT,
            title_spacing: 0,
            frost: scootui::frost::Settings::OFF,
        }
    }
}

/// Reads the look layer: `<state>/look/notify.toml`, where `<state>` is
/// `explicit`, then `$SCOOT_LOOK_STATE`, then `$XDG_STATE_HOME/scoot`,
/// then `~/.local/state/scoot`. Returns the resolved look plus one note
/// per fallback (missing layer, refused key), for the startup warning.
/// Never fails: without a layer every key is its built-in default.
pub fn load(explicit: Option<&Path>) -> (Look, Vec<String>) {
    let mut notes = Vec::new();
    let Some(dir) = scoot_look::state::state_dir_from_env(explicit) else {
        notes.push(String::from("no look state dir: no look layer"));
        return (Look::default(), notes);
    };
    let path = dir.join("look").join("notify.toml");
    let text = match scoot_look::state::read_capped(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            notes.push(format!("no {}: no look layer", path.display()));
            return (Look::default(), notes);
        }
        Err(error) => {
            notes.push(format!(
                "cannot read {} ({error}): no look layer",
                path.display()
            ));
            return (Look::default(), notes);
        }
    };
    let (look, refused) = parse(&text);
    for note in refused {
        notes.push(format!("{}: {note}", path.display()));
    }
    (look, notes)
}

/// The look state's directory: `$SCOOT_LOOK_STATE` (a private session's),
/// else `$XDG_STATE_HOME/scoot`, else `~/.local/state/scoot`. `None` when
/// no home is usable: there is then no state link, only the defaults.
/// The daemon resolves this once and hands it to every reload, so tests
/// pass their own.
pub fn state_dir() -> Option<PathBuf> {
    scoot_look::state::state_dir_from_env(None)
}

/// Re-reads the look layer for a reload: `Ok(None)` when no layer is
/// there (no state dir, or nothing at its path), `Err` for a
/// present-but-bad fragment (unreadable, or TOML that does not parse at
/// all), so the caller keeps the last good look. A refused key still
/// keeps its default with a warning, as at startup: only a fragment that
/// is not a table at all refuses the reload. `state` is the look state's
/// directory ([`state_dir`]); tests pass their own.
pub fn reload_layer(state: Option<&Path>) -> Result<Option<(Look, Vec<String>)>, String> {
    let Some(dir) = state else {
        return Ok(None);
    };
    let path = dir.join("look").join("notify.toml");
    let text = match scoot_look::state::read_capped(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "cannot read {} ({error}): keeping the running look",
                path.display()
            ));
        }
    };
    let table: toml::Table = text.parse().map_err(|error| {
        format!(
            "{} does not parse ({error}): keeping the running look",
            path.display()
        )
    })?;
    let mut look = Look::default();
    let mut refused = Vec::new();
    apply_table(&mut look, &table, &mut refused);
    let mut notes = Vec::new();
    for note in refused {
        notes.push(format!("{}: {note}", path.display()));
    }
    Ok(Some((look, notes)))
}

/// Parses a `notify.toml` fragment: the allowlisted keys over the
/// defaults, plus one note per refused key. Pure over its input, so tests
/// never touch the filesystem.
pub fn parse(text: &str) -> (Look, Vec<String>) {
    let mut look = Look::default();
    let mut notes = Vec::new();
    let table: toml::Table = match text.parse() {
        Ok(table) => table,
        Err(error) => {
            notes.push(format!("does not parse ({error}): built-in defaults apply"));
            return (look, notes);
        }
    };
    apply_table(&mut look, &table, &mut notes);
    (look, notes)
}

/// Merges one parsed fragment table over `look`, noting refusals.
fn apply_table(look: &mut Look, table: &toml::Table, notes: &mut Vec<String>) {
    for (key, value) in table {
        if key == "colors" {
            let Some(colors) = value.as_table() else {
                notes.push(String::from("`colors` is not a table: skipped"));
                continue;
            };
            // The state ladder's three tints are assembled after the table,
            // so the final `foreground` fills the steps the look leaves out
            // (a rendered fragment carries all three; a hand-written one
            // may carry none).
            let mut ladder = NotifyLadder::default();
            for (name, color) in colors {
                match name.as_str() {
                    "hairline" => ladder.hairline = state_tint("colors.hairline", color, notes),
                    "state-hover" => ladder.hover = state_tint("colors.state-hover", color, notes),
                    "state-selected" => {
                        ladder.selected = state_tint("colors.state-selected", color, notes);
                    }
                    _ => apply(look_color(look, name), "colors", name, color, notes),
                }
            }
            if ladder.any() {
                // The pressed and highlight steps are not drawn by a card;
                // they keep the foreground ladder's values so the type is
                // complete, as the bar's parser does.
                let base = StateColors::ladder(look.theme.foreground);
                look.theme.state = Some(StateColors {
                    hover: ladder.hover.unwrap_or(base.hover),
                    pressed: base.pressed,
                    selected: ladder.selected.unwrap_or(base.selected),
                    hairline: ladder.hairline.unwrap_or(base.hairline),
                    highlight: base.highlight,
                });
            }
            continue;
        }
        if key == "icons" {
            let Some(icons) = value.as_table() else {
                notes.push(String::from("`icons` is not a table: skipped"));
                continue;
            };
            for (name, icon) in icons {
                apply(look_icons(look, name), "icons", name, icon, notes);
            }
            continue;
        }
        if key == "card" {
            let Some(card) = value.as_table() else {
                notes.push(String::from("`card` is not a table: skipped"));
                continue;
            };
            for (name, style) in card {
                apply(look_card(look, name), "card", name, style, notes);
            }
            continue;
        }
        if key == "title" {
            let Some(title) = value.as_table() else {
                notes.push(String::from("`title` is not a table: skipped"));
                continue;
            };
            for (name, style) in title {
                apply(look_title(look, name), "title", name, style, notes);
            }
            continue;
        }
        apply(look_dotless(look, key), "", key, value, notes);
    }
}

/// The three state-ladder steps a notification card reads, as parsed from
/// a fragment's `[colors]`: each `None` when the look leaves it out.
#[derive(Default)]
struct NotifyLadder {
    hover: Option<Tint>,
    selected: Option<Tint>,
    hairline: Option<Tint>,
}

impl NotifyLadder {
    fn any(&self) -> bool {
        self.hover.is_some() || self.selected.is_some() || self.hairline.is_some()
    }
}

/// One rendered state tint: `#rrggbb` or `#rrggbbaa`. A malformed value is
/// a note and leaves its step to the foreground ladder, never a panic.
fn state_tint(dotted: &str, value: &toml::Value, notes: &mut Vec<String>) -> Option<Tint> {
    let parsed = value
        .as_str()
        .filter(|text| scoot_look::grammar::is_hex_tint(text))
        .and_then(|text| Tint::parse(text).ok());
    if parsed.is_none() {
        notes.push(format!(
            "`{dotted}` is not a tint, \"#rrggbb\" or \"#rrggbbaa\": value ignored"
        ));
    }
    parsed
}

/// Applies one fragment value through the allowlist and the grammar: a
/// refused key keeps its default and is reported.
fn apply(
    slot: Option<Slot<'_>>,
    section: &str,
    key: &str,
    value: &toml::Value,
    notes: &mut Vec<String>,
) {
    let dotted = if section.is_empty() {
        key.to_owned()
    } else {
        format!("{section}.{key}")
    };
    let Some(slot) = slot else {
        notes.push(format!("`{dotted}` is not a notifier look key: skipped"));
        return;
    };
    // `font-file` is the tool's own key (`scoot look apply` resolves the
    // family), so it is not in the allowlist an `[apps.scootnotify]` table may
    // set; it has its own check.
    let refused = if dotted == scoot_look::allowlist::FONT_FILE_KEY {
        scoot_look::allowlist::check_font_file(value)
    } else {
        scoot_look::allowlist::check_app_value("scootnotify", &dotted, value)
    };
    if let Some(refused) = refused {
        notes.push(format!("`{dotted}` refused ({refused}): value ignored"));
        return;
    }
    slot.set(value, &dotted, notes);
}

/// One writable look key: what `apply` writes after the grammar passed.
/// The typed read is defensive (`Color::parse`, numeric casts): the
/// grammar already constrained the shape, so a failure here names the key
/// and keeps the default rather than panicking.
enum Slot<'a> {
    Color(&'a mut Color),
    FontSize(&'a mut f32),
    Opacity(&'a mut f32),
    Radius(&'a mut u32),
    FontFamily(&'a mut String),
    FontFile(&'a mut Option<PathBuf>),
    IconTheme(&'a mut String),
    Shadow(&'a mut ShadowStyle),
    Fill(&'a mut FillStyle),
    Motion(&'a mut Curve),
    MotionMs(&'a mut u32),
    MotionBounce(&'a mut f32),
    CardMotion(&'a mut CardMotion),
    Mark(&'a mut CardMark),
    Shape(&'a mut CardShape),
    Flag(&'a mut bool),
    TitleWeight(&'a mut u16),
    TitleSpacing(&'a mut i32),
    Backdrop(&'a mut bool),
    BackdropTint(&'a mut u8),
    BackdropBlur(&'a mut u32),
    /// An allowlisted key the cards draw nothing with (`accent-fg`):
    /// validated above, then dropped.
    Ignore,
}

impl Slot<'_> {
    fn set(self, value: &toml::Value, dotted: &str, notes: &mut Vec<String>) {
        match self {
            Slot::Ignore => {
                let _ = (value, dotted, notes);
            }
            Slot::Color(slot) => match value.as_str().and_then(|text| Color::parse(text).ok()) {
                Some(color) => *slot = color,
                None => notes.push(format!("`{dotted}` is not a color: value ignored")),
            },
            Slot::FontSize(slot) => match value.as_integer() {
                Some(size) => *slot = size as f32,
                None => notes.push(format!("`{dotted}` is not a size: value ignored")),
            },
            Slot::Opacity(slot) => {
                let alpha = value
                    .as_float()
                    .or_else(|| value.as_integer().map(|int| int as f64));
                match alpha {
                    Some(alpha) => *slot = alpha as f32,
                    None => notes.push(format!("`{dotted}` is not an opacity: value ignored")),
                }
            }
            Slot::Radius(slot) => match value.as_integer() {
                Some(radius) => *slot = radius.max(0) as u32,
                None => notes.push(format!("`{dotted}` is not a radius: value ignored")),
            },
            Slot::FontFamily(slot) => match value.as_str() {
                Some(family) => *slot = family.to_owned(),
                None => notes.push(format!("`{dotted}` is not a font name: value ignored")),
            },
            Slot::FontFile(slot) => match value.as_str() {
                Some(path) => *slot = Some(PathBuf::from(path)),
                None => notes.push(format!("`{dotted}` is not a path: value ignored")),
            },
            Slot::Shadow(slot) => match value.as_str().and_then(ShadowStyle::parse) {
                Some(style) => *slot = style,
                None => notes.push(format!(
                    "`{dotted}` is not a shadow style (none, soft, deep or glow): value ignored"
                )),
            },
            Slot::Fill(slot) => match value.as_str().and_then(FillStyle::parse) {
                Some(style) => *slot = style,
                None => notes.push(format!(
                    "`{dotted}` is not a fill style (solid or gradient): value ignored"
                )),
            },
            Slot::Motion(slot) => match value.as_str().and_then(Curve::parse) {
                Some(curve) => *slot = curve,
                None => notes.push(format!(
                    "`{dotted}` is not a motion (none, ease-out or spring): value ignored"
                )),
            },
            Slot::MotionMs(slot) => match value.as_integer() {
                // The grammar bounds it; the clamp keeps a caller that
                // skipped the grammar from asking for an unbounded wait.
                Some(ms) => *slot = ms.clamp(0, i64::from(scootui::motion::MAX_DURATION_MS)) as u32,
                None => notes.push(format!(
                    "`{dotted}` is not a duration in milliseconds: value ignored"
                )),
            },
            Slot::MotionBounce(slot) => {
                let bounce = value
                    .as_float()
                    .or_else(|| value.as_integer().map(|int| int as f64));
                match bounce {
                    Some(bounce) if bounce.is_finite() => *slot = bounce.clamp(0.0, 1.0) as f32,
                    _ => notes.push(format!("`{dotted}` is not a bounce: value ignored")),
                }
            }
            Slot::CardMotion(slot) => match value.as_str().and_then(CardMotion::parse) {
                Some(style) => *slot = style,
                None => notes.push(format!(
                    "`{dotted}` is not a card motion (slide, fade, scale or drop): value ignored"
                )),
            },
            Slot::Mark(slot) => match value.as_str().and_then(CardMark::parse) {
                Some(mark) => *slot = mark,
                None => notes.push(format!(
                    "`{dotted}` is not a card mark (none, stripe, dot or badge): value ignored"
                )),
            },
            Slot::Shape(slot) => match value.as_str().and_then(CardShape::parse) {
                Some(shape) => *slot = shape,
                None => notes.push(format!(
                    "`{dotted}` is not a card shape (rounded or pill): value ignored"
                )),
            },
            Slot::Flag(slot) => match value.as_bool() {
                Some(flag) => *slot = flag,
                None => notes.push(format!("`{dotted}` is not true or false: value ignored")),
            },
            // The grammar bounds both; the clamps keep a caller that
            // skipped it from asking for an absurd weight or spacing.
            Slot::TitleWeight(slot) => match value.as_integer() {
                Some(weight) => *slot = weight.clamp(100, 900) as u16,
                None => notes.push(format!("`{dotted}` is not a weight: value ignored")),
            },
            Slot::TitleSpacing(slot) => match value.as_integer() {
                Some(spacing) => *slot = spacing.clamp(-2, 8) as i32,
                None => notes.push(format!(
                    "`{dotted}` is not a spacing in pixels: value ignored"
                )),
            },
            Slot::Backdrop(slot) => match value.as_str() {
                Some("frosted") => *slot = true,
                Some("none") => *slot = false,
                _ => notes.push(format!(
                    "`{dotted}` is not a backdrop (none or frosted): value ignored"
                )),
            },
            Slot::BackdropTint(slot) => {
                let tint = value
                    .as_float()
                    .or_else(|| value.as_integer().map(|int| int as f64));
                match tint {
                    // The grammar bounds it; the clamp keeps a caller that
                    // skipped it from wrapping the alpha.
                    Some(tint) if tint.is_finite() => {
                        *slot = (tint.clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                    _ => notes.push(format!("`{dotted}` is not a tint (0 to 1): value ignored")),
                }
            }
            Slot::BackdropBlur(slot) => match value.as_integer() {
                Some(blur) => {
                    *slot = blur.clamp(0, scoot_look::allowlist::BACKDROP_BLUR_MAX) as u32;
                }
                None => notes.push(format!("`{dotted}` is not a blur in pixels: value ignored")),
            },
            Slot::IconTheme(slot) => match value.as_str() {
                Some(theme) if is_icon_theme(theme) => *slot = theme.to_owned(),
                _ => notes.push(format!("`{dotted}` is not an icon theme: value ignored")),
            },
        }
    }
}

/// The color slot for a `[colors]` name, if it is one of the thirteen.
fn look_color<'a>(look: &'a mut Look, name: &str) -> Option<Slot<'a>> {
    match name {
        "background" => Some(Slot::Color(&mut look.theme.background)),
        "foreground" => Some(Slot::Color(&mut look.theme.foreground)),
        "dim" => Some(Slot::Color(&mut look.theme.dim)),
        "accent" => Some(Slot::Color(&mut look.theme.accent)),
        "urgent" => Some(Slot::Color(&mut look.theme.urgent)),
        "surface" => Some(Slot::Color(&mut look.surface)),
        "hover" => Some(Slot::Color(&mut look.theme.hover)),
        "focus" => Some(Slot::Color(&mut look.focus)),
        "border" => Some(Slot::Color(&mut look.border)),
        "accent-fg" | "selection" => Some(Slot::Ignore),
        "selection-text" => Some(Slot::Color(&mut look.theme.background)),
        "match" => Some(Slot::Color(&mut look.theme.hover)),
        _ => None,
    }
}

/// The slot for a dotless top-level key, if it is one of the nine.
fn look_dotless<'a>(look: &'a mut Look, key: &str) -> Option<Slot<'a>> {
    match key {
        "font" => Some(Slot::FontFamily(&mut look.font_family)),
        "font-file" => Some(Slot::FontFile(&mut look.font_file)),
        "font-size" => Some(Slot::FontSize(&mut look.font_size_px)),
        "opacity" => Some(Slot::Opacity(&mut look.opacity)),
        "radius" => Some(Slot::Radius(&mut look.radius)),
        "shadow" => Some(Slot::Shadow(&mut look.shadow)),
        "fill" => Some(Slot::Fill(&mut look.fill)),
        "motion" => Some(Slot::Motion(&mut look.motion.curve)),
        "motion-duration-ms" => Some(Slot::MotionMs(&mut look.motion.duration_ms)),
        "motion-bounce" => Some(Slot::MotionBounce(&mut look.motion.bounce)),
        "backdrop" => Some(Slot::Backdrop(&mut look.frost.frosted)),
        "backdrop-tint" => Some(Slot::BackdropTint(&mut look.frost.tint)),
        "backdrop-blur" => Some(Slot::BackdropBlur(&mut look.frost.blur)),
        _ => None,
    }
}

/// The slot for a `[card]` key: `enter`, `exit`, `mark`, `shape` and
/// `app-accent`.
fn look_card<'a>(look: &'a mut Look, name: &str) -> Option<Slot<'a>> {
    match name {
        "enter" => Some(Slot::CardMotion(&mut look.motion.enter)),
        "exit" => Some(Slot::CardMotion(&mut look.motion.exit)),
        "mark" => Some(Slot::Mark(&mut look.mark)),
        "shape" => Some(Slot::Shape(&mut look.shape)),
        "app-accent" => Some(Slot::Flag(&mut look.app_accent)),
        _ => None,
    }
}

/// The slot for a `[title]` key: `weight` and `spacing`.
fn look_title<'a>(look: &'a mut Look, name: &str) -> Option<Slot<'a>> {
    match name {
        "weight" => Some(Slot::TitleWeight(&mut look.title_weight)),
        "spacing" => Some(Slot::TitleSpacing(&mut look.title_spacing)),
        _ => None,
    }
}

/// The slot for an `[icons]` key: only `theme` today.
fn look_icons<'a>(look: &'a mut Look, name: &str) -> Option<Slot<'a>> {
    match name {
        "theme" => Some(Slot::IconTheme(&mut look.icon_theme)),
        _ => None,
    }
}

/// Whether `theme` is a usable icon theme name: 1 to 64 ASCII letters,
/// digits and `._+-`, never starting with a dot (no traversal, no
/// absolute path).
fn is_icon_theme(theme: &str) -> bool {
    if theme.is_empty() || theme.len() > 64 || theme.starts_with('.') {
        return false;
    }
    theme.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'_' || byte == b'+' || byte == b'-'
    })
}

#[cfg(test)]
mod tests;
