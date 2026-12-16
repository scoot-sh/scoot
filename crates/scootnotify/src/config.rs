//! `notify.toml`: the daemon's own file, beside the bar's.
//!
//! Every key is optional; a missing file is the built-in defaults. A bad
//! file at daemon start runs on those defaults and reports the error (an
//! exit would restart-loop with no notification daemon at all); `--check`
//! and a later `msg reload` refuse loudly instead. Unknown keys are
//! refused: a typo that silently did nothing would be worse than an
//! error. The file is capped at 64 KiB (the bar's config discipline).

use std::path::PathBuf;

use serde::Deserialize;

/// A config file past this is refused, not read: it is hand-edited text,
/// and anything larger is a mistake, not a config.
pub const MAX_CONFIG_BYTES: u64 = 64 * 1024;

/// The daemon's own file: `$XDG_CONFIG_HOME/scoot/notify.toml` beside the
/// bar's, or `~/.config/scoot/notify.toml` without `XDG_CONFIG_HOME`.
pub fn default_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"));
    base.join("scoot").join("notify.toml")
}

/// The built-in defaults every row below documents: low 5 s, normal 10 s,
/// critical never (the spec's urgency rule), at most 128 live, a
/// per-sender bucket of 20 per second bursting to 40; a 400 px card
/// list at the top right, inset by the compositor's layout gap, at most 3 cards, bodies
/// wrapped to 5 lines, expiry paused after 60 s without input; a history
/// ring of 64, critical cards showing through DND, no per-update bar
/// icons (empty), and no rules.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    /// Low-urgency expiry for `expire_timeout = -1`, in milliseconds.
    pub timeout_low_ms: u32,
    /// Normal-urgency expiry for `expire_timeout = -1`, in milliseconds.
    pub timeout_normal_ms: u32,
    /// A positive `expire_timeout` is honored up to this, in
    /// milliseconds (1 h: the design's clamp).
    pub timeout_max_ms: u32,
    /// At most this many live notifications; past it the oldest
    /// non-critical one closes with reason 4.
    pub max_live: u32,
    /// Per-sender token-bucket refill, notifications per second.
    pub rate_per_sec: u32,
    /// Per-sender burst: past it a `Notify` still gets its id, but the
    /// card is counted unshown, never stored.
    pub rate_burst: u32,
    /// At most this many closed or held cards kept in the in-memory
    /// history ring (0 keeps none). The ring survives a reload, never a
    /// restart.
    pub history_max: u32,
    /// Whether critical cards show while DND holds everything else.
    pub dnd_allows_critical: bool,
    /// Quiet hours' start: do-not-disturb turns on at this local time
    /// (`HH:MM`, 24-hour) every day. Set with `dnd_to`, or neither.
    pub dnd_from: Option<String>,
    /// Quiet hours' end: do-not-disturb turns off at this local time. A
    /// `dnd_to` before `dnd_from` crosses midnight (22:00 to 07:00).
    pub dnd_to: Option<String>,
    /// The notification center's `[center]` table.
    pub center: CenterConfig,
    /// The `[[rule]]` tables, in file order: every matching rule
    /// applies, and later keys win (the design's rule grammar).
    pub rule: Vec<Rule>,
    /// The card width, in logical pixels.
    pub width_px: u32,
    /// At most this many cards on screen; past it the "N more · Clear
    /// all" pill counts the rest.
    pub max_visible: u32,
    /// The stack's distance from the screen edges, in logical pixels.
    /// Unset follows the compositor's layout gap ([`Config::margin`]), so
    /// the stack's top and side line up with the windows'.
    pub margin_px: Option<u32>,
    /// The compositor's layout gap, which an unset `margin_px` follows:
    /// never read from the file. [`scootui::surface::GAP`] until the
    /// daemon asks scoot (`crate::origin::layout_gap`) at start-up and on
    /// each reload.
    #[serde(skip)]
    pub layout_gap: u32,
    /// The screen corner the stack anchors to.
    pub anchor: Anchor,
    /// The output the stack shows on: `None` is a null output, the
    /// compositor's choice (the output under the pointer, else its
    /// primary). A name pins that output; when it is gone the stack
    /// falls back to the compositor's choice.
    pub output: Option<String>,
    /// Body lines per card before the ellipsis.
    pub body_lines: u32,
    /// How the card header writes the arrival time: `"24h"` (`21:06`,
    /// the default) or `"12h"` (`9:06 PM`).
    pub time_format: TimeFormat,
    /// Whether the header shows how long ago the card arrived (`"now"`,
    /// `"4m"`; the default, relabelled at the minute only while a card
    /// shows) or the arrival time (`"absolute"`).
    pub time_style: TimeStyle,
    /// Where a low-urgency notification goes: straight to the center and
    /// the unread count (`"center"`, the default: low urgency never
    /// interrupts), or on screen like any other (`"popup"`).
    pub low_urgency: LowUrgency,
    /// How two or more cards stack: `"list"` (the default) shows every
    /// visible card in full; `"deck"` collapses them behind the newest,
    /// fanning out while the pointer is on the stack.
    pub stack: StackStyle,
    /// The card ring's width, in logical pixels (0 draws none): the
    /// look's hairline, or `urgent` on a critical card.
    pub border_px: u32,
    /// The card corner radius, in logical pixels, when the file sets one:
    /// `None` leaves it to the look (`Look::radius`), and the built-in 8
    /// when no look is on. The file wins per key, so an unset key must not
    /// stand in for a value.
    pub radius: Option<u32>,
    /// Seconds without input after which every expiry clock pauses (0
    /// disables): `ext-idle-notify` v2 counts only real input, so a
    /// playing video does not count as presence. Someone who walked
    /// away comes back to their notifications.
    pub pause_when_idle_secs: u32,
    /// The icon the bar feed sends beside the unread count (a
    /// per-update icon, so it overrides the module's static icon while
    /// set). Empty sends none, leaving the key out of the payload.
    /// Exactly one character when set: the bar refuses anything else.
    pub bar_icon_unread: String,
    /// The icon the bar feed sends while do-not-disturb is on (a
    /// per-update icon, so it overrides the module's static icon while
    /// set). Empty sends none, leaving the key out of the payload.
    /// Exactly one character when set: the bar refuses anything else.
    pub bar_icon_dnd: String,
    /// Whether the look layer (`<state>/look/notify.toml`) themes the
    /// cards. `false` keeps the built-in colors, font size, opacity and
    /// icon theme whatever the layer holds (the Nix profile's
    /// `theme.targets.notifications.enable = false`).
    pub look: bool,
    /// The `[effects]` table: the user's own shadow, fill and motion
    /// tokens, winning per key over the look layer. Kept as the raw table
    /// so the look module's one parser reads it (see
    /// [`crate::look::user`]); only the key names are checked here.
    pub effects: toml::Table,
    /// The `[card]` table: `enter`, `exit`, `mark`, `shape` and
    /// `app-accent`, over the look layer like `effects`.
    pub card: toml::Table,
    /// The `[title]` table: `weight` and `spacing`, over the look layer
    /// like `effects`.
    pub title: toml::Table,
}

/// The notification center's `[center]` table: the panel's width and
/// where it opens when the request names no edge (the bar's bell names
/// its own).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CenterConfig {
    /// The panel's width, in logical pixels (280 to 720).
    pub width_px: u32,
    /// The output edge the panel slides out from: `"top"` (the default)
    /// or `"bottom"`, where the bar is.
    pub edge: Edge,
    /// The side the panel sits on: `"right"` (the default) or `"left"`.
    pub side: Side,
}

impl Default for CenterConfig {
    fn default() -> Self {
        Self {
            width_px: 400,
            edge: Edge::Top,
            side: Side::Right,
        }
    }
}

/// An output edge the notification center slides out from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    #[default]
    Top,
    Bottom,
}

impl Edge {
    /// The config and wire word.
    pub fn name(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "top" => Some(Self::Top),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }
}

/// The side of the output the notification center sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    #[default]
    Right,
}

impl Side {
    /// The config and wire word.
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// The narrowest and widest `[center] width_px`.
pub const CENTER_WIDTH: std::ops::RangeInclusive<u32> = 280..=720;

/// What the card header's time says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TimeStyle {
    /// How long ago: "now", "4m", then the clock time past an hour.
    #[default]
    Relative,
    /// The arrival time.
    Absolute,
}

/// Where a low-urgency notification goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum LowUrgency {
    /// Straight to the center and the unread count, never on screen.
    #[default]
    Center,
    /// On screen like any other card.
    Popup,
}

/// How the cards stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum StackStyle {
    /// Every visible card in full.
    #[default]
    List,
    /// The newest card in front, the rest collapsed behind it as sheets;
    /// the stack fans out into a list while the pointer is on it.
    Deck,
}

/// How the card header writes the arrival time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
pub enum TimeFormat {
    /// `21:06`.
    #[default]
    #[serde(rename = "24h")]
    H24,
    /// `9:06 PM`.
    #[serde(rename = "12h")]
    H12,
}

/// The screen corner the stack anchors to: the layer-shell anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    /// Top left.
    TopLeft,
    /// Top right (the default).
    #[default]
    TopRight,
    /// Bottom left.
    BottomLeft,
    /// Bottom right.
    BottomRight,
}

/// At most this many `[[rule]]` tables: past it the file is refused,
/// not silently truncated.
pub const MAX_RULES: usize = 32;

/// The most argv words one rule's `exec` may carry: an argv, never a
/// shell line, so a bound on words bounds the spawn, not prose.
pub const MAX_EXEC_ARGV: usize = 16;

/// One argv word past this is refused: commands are short paths and
/// flags, not documents.
pub const MAX_EXEC_WORD: usize = 4096;

/// A rule's urgency, matching or setting: the spec's §7 three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleUrgency {
    Low,
    Normal,
    Critical,
}

/// One `[[rule]]` table: the match keys narrow, the action keys steer.
/// Every key is optional; a rule with no match key matches everything
/// (a catch-all, usually last). Every matching rule applies, and for the
/// scalar actions the later rule wins; every matching `exec` runs,
/// bounded by the spawner's four running children.
///
/// Thematch keys are `app_name` (exact), `desktop_entry` (exact),
/// `category` (exact, or a `class.` prefix when it ends with a dot:
/// `category = "device."` matches `device.added`), `urgency` (exact)
/// and `summary_contains` (a plain substring of the summary, never a
/// regex). The action keys are `set_urgency` (the design's `urgency`
/// action, renamed: one table cannot carry the match `urgency` and the
/// action under the same name), `timeout_ms` (0 never expires, otherwise
/// milliseconds, honored as written), `hide` (straight to history,
/// never on screen), `history` (false never enters history),
/// `output` (pins this card's output, over the file's), `dnd_bypass`
/// (shows through DND like a critical card) and `exec` (an argv run
/// with the notification's fields in `SCOOTNOTIFY_*` variables, under
/// the spawner's bounds: argv not shell, its own process group, reaped
/// by pidfd, at most 4 running).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Rule {
    /// Matches this app name exactly.
    pub app_name: Option<String>,
    /// Matches this desktop entry exactly.
    pub desktop_entry: Option<String>,
    /// Matches this category exactly, or by prefix past a trailing dot.
    pub category: Option<String>,
    /// Matches this urgency exactly.
    pub urgency: Option<RuleUrgency>,
    /// Matches when the summary contains this substring.
    pub summary_contains: Option<String>,
    /// Sets the card's urgency.
    pub set_urgency: Option<RuleUrgency>,
    /// Overrides the resolved expiry: 0 never, otherwise milliseconds.
    pub timeout_ms: Option<u32>,
    /// Hides the card: straight to history, never on screen.
    pub hide: bool,
    /// False keeps the card out of history (held and closed alike).
    pub history: bool,
    /// Pins this card's output, over the file's `output`.
    pub output: Option<String>,
    /// Shows through DND, like a critical card does by default.
    pub dnd_bypass: bool,
    /// An argv run on arrival, never through a shell.
    pub exec: Option<Vec<String>>,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            app_name: None,
            desktop_entry: None,
            category: None,
            urgency: None,
            summary_contains: None,
            set_urgency: None,
            timeout_ms: None,
            hide: false,
            history: true,
            output: None,
            dnd_bypass: false,
            exec: None,
        }
    }
}

impl Rule {
    /// Range-checks one `[[rule]]` table: bounded match strings, a
    /// bounded `timeout_ms`, a usable `output`, and an `exec` argv that
    /// is really an argv (words, each short and NUL-free). `Err` names
    /// the rule by its file order (1-based) and the key.
    fn check(&self, index: usize) -> Result<(), String> {
        let name = format!("rule {}", index + 1);
        for (key, value) in [
            ("app_name", self.app_name.as_deref()),
            ("desktop_entry", self.desktop_entry.as_deref()),
            ("category", self.category.as_deref()),
            ("summary_contains", self.summary_contains.as_deref()),
        ] {
            if let Some(value) = value {
                if value.is_empty() || value.len() > 128 {
                    return Err(format!(
                        "config refused: {name} {key} is {} bytes (1 to 128)",
                        value.len()
                    ));
                }
                if value.bytes().any(|byte| byte == 0 || byte == 0x7f)
                    || value.contains('\n')
                    || value.contains('\r')
                {
                    return Err(format!(
                        "config refused: {name} {key} carries a control character"
                    ));
                }
            }
        }
        if let Some(timeout) = self.timeout_ms
            && timeout > 86_400_000
        {
            return Err(format!(
                "config refused: {name} timeout_ms is {timeout} (0 to 86400000)"
            ));
        }
        if let Some(output) = &self.output
            && (output.is_empty()
                || output.len() > 256
                || output.bytes().any(|byte| byte < 0x20 || byte == 0x7f))
        {
            return Err(format!(
                "config refused: {name} output is not a usable output name (1 to 256 printable bytes)"
            ));
        }
        if let Some(argv) = &self.exec {
            if argv.is_empty() || argv.len() > MAX_EXEC_ARGV {
                return Err(format!(
                    "config refused: {name} exec carries {} words (1 to {MAX_EXEC_ARGV})",
                    argv.len()
                ));
            }
            for word in argv {
                if word.is_empty() || word.len() > MAX_EXEC_WORD {
                    return Err(format!(
                        "config refused: {name} exec carries a {}-byte word (1 to {MAX_EXEC_WORD})",
                        word.len()
                    ));
                }
                if word.bytes().any(|byte| byte == 0) {
                    return Err(format!("config refused: {name} exec carries a NUL byte"));
                }
            }
        }
        Ok(())
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            timeout_low_ms: 5_000,
            timeout_normal_ms: 10_000,
            timeout_max_ms: 3_600_000,
            max_live: 128,
            rate_per_sec: 20,
            rate_burst: 40,
            history_max: 64,
            dnd_allows_critical: true,
            dnd_from: None,
            dnd_to: None,
            center: CenterConfig::default(),
            rule: Vec::new(),
            width_px: 400,
            max_visible: 3,
            margin_px: None,
            layout_gap: scootui::surface::GAP,
            anchor: Anchor::TopRight,
            output: None,
            body_lines: 5,
            time_format: TimeFormat::H24,
            time_style: TimeStyle::Relative,
            low_urgency: LowUrgency::Center,
            stack: StackStyle::List,
            border_px: 1,
            radius: None,
            pause_when_idle_secs: 60,
            bar_icon_unread: String::new(),
            bar_icon_dnd: String::new(),
            look: true,
            effects: toml::Table::new(),
            card: toml::Table::new(),
            title: toml::Table::new(),
        }
    }
}

/// Loads `path`: `Ok` the file's values over the defaults, `Err` why it
/// was refused (missing is not refused — it is the defaults, said so by
/// the caller deciding nothing was read). Anything past
/// [`MAX_CONFIG_BYTES`] is refused before parsing.
pub fn load(path: &std::path::Path) -> Result<Config, String> {
    let bytes =
        std::fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse(&bytes)
}

/// Parses `bytes` as a config file: the fuzz target's check and the
/// corpus replay call this, so no I/O hides behind it.
pub fn parse(bytes: &[u8]) -> Result<Config, String> {
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err(format!(
            "config larger than {} KiB is refused",
            MAX_CONFIG_BYTES / 1024
        ));
    }
    let text = core::str::from_utf8(bytes).map_err(|_| String::from("config is not UTF-8"))?;
    let config: Config =
        toml::from_str(text).map_err(|error| format!("config refused: {error}"))?;
    config.check()
}

/// The largest `margin_px`, and the most an unset one takes from the gap.
pub const MAX_MARGIN: u32 = 128;

impl Config {
    /// The stack's (and the center's) distance from the screen edges, in
    /// logical pixels: `margin_px` when the file sets it, else the
    /// compositor's layout gap, bounded like `margin_px`.
    pub fn margin(&self) -> u32 {
        self.margin_px.unwrap_or(self.layout_gap.min(MAX_MARGIN))
    }

    /// Asks scoot for its layout gap when `margin_px` follows it (unset):
    /// called once per load, at start-up (`last` `None`) and on each
    /// reload (`last` the running daemon's gap). Without an answer a reload
    /// keeps `last` rather than snapping to the constant; a start keeps
    /// [`scootui::surface::GAP`].
    pub fn follow_gap(self, last: Option<u32>) -> Self {
        if self.margin_px.is_some() {
            return self;
        }
        let asked = crate::origin::layout_gap();
        self.with_gap(asked, last)
    }

    /// [`Config::follow_gap`] with scoot's answer given: `asked` wins,
    /// else `last`, else the gap this config already holds.
    pub fn with_gap(mut self, asked: Option<u32>, last: Option<u32>) -> Self {
        if self.margin_px.is_none()
            && let Some(gap) = asked.or(last)
        {
            self.layout_gap = gap;
        }
        self
    }

    /// Range-checks the parsed values: out-of-range numbers are refused
    /// with the key named, never clamped silently.
    fn check(self) -> Result<Self, String> {
        if self.max_live == 0 || self.max_live > 1024 {
            return Err(format!(
                "config refused: max_live is {} (1 to 1024)",
                self.max_live
            ));
        }
        if self.rate_per_sec == 0 || self.rate_per_sec > 1000 {
            return Err(format!(
                "config refused: rate_per_sec is {} (1 to 1000)",
                self.rate_per_sec
            ));
        }
        if self.rate_burst == 0 || self.rate_burst > 1000 {
            return Err(format!(
                "config refused: rate_burst is {} (1 to 1000)",
                self.rate_burst
            ));
        }
        if self.history_max > 256 {
            return Err(format!(
                "config refused: history_max is {} (0 to 256)",
                self.history_max
            ));
        }
        if self.rule.len() > MAX_RULES {
            return Err(format!(
                "config refused: {} [[rule]] tables (at most {MAX_RULES})",
                self.rule.len()
            ));
        }
        for (index, rule) in self.rule.iter().enumerate() {
            rule.check(index)?;
        }
        if self.timeout_max_ms == 0 || self.timeout_max_ms > 86_400_000 {
            return Err(format!(
                "config refused: timeout_max_ms is {} (1 to 86400000)",
                self.timeout_max_ms
            ));
        }
        if self.timeout_low_ms > self.timeout_max_ms {
            return Err(format!(
                "config refused: timeout_low_ms is {} (past timeout_max_ms {})",
                self.timeout_low_ms, self.timeout_max_ms
            ));
        }
        if self.timeout_normal_ms > self.timeout_max_ms {
            return Err(format!(
                "config refused: timeout_normal_ms is {} (past timeout_max_ms {})",
                self.timeout_normal_ms, self.timeout_max_ms
            ));
        }
        if self.width_px < 10 || self.width_px > 1024 {
            return Err(format!(
                "config refused: width_px is {} (10 to 1024)",
                self.width_px
            ));
        }
        if self.max_visible == 0 || self.max_visible > 16 {
            return Err(format!(
                "config refused: max_visible is {} (1 to 16)",
                self.max_visible
            ));
        }
        if let Some(margin) = self.margin_px
            && margin > MAX_MARGIN
        {
            return Err(format!(
                "config refused: margin_px is {margin} (0 to {MAX_MARGIN})"
            ));
        }
        if let Some(output) = &self.output
            && (output.is_empty()
                || output.len() > 256
                || output.bytes().any(|byte| byte < 0x20 || byte == 0x7f))
        {
            return Err(
                "config refused: output is not a usable output name (1 to 256 printable bytes)"
                    .to_string(),
            );
        }
        if self.body_lines == 0 || self.body_lines > 16 {
            return Err(format!(
                "config refused: body_lines is {} (1 to 16)",
                self.body_lines
            ));
        }
        if self.border_px > 8 {
            return Err(format!(
                "config refused: border_px is {} (0 to 8)",
                self.border_px
            ));
        }
        if let Some(radius) = self.radius.filter(|radius| *radius > 64) {
            return Err(format!("config refused: radius is {radius} (0 to 64)"));
        }
        if !CENTER_WIDTH.contains(&self.center.width_px) {
            return Err(format!(
                "config refused: [center] width_px is {} ({} to {})",
                self.center.width_px,
                CENTER_WIDTH.start(),
                CENTER_WIDTH.end()
            ));
        }
        match (&self.dnd_from, &self.dnd_to) {
            (None, None) => {}
            (Some(from), Some(to)) => {
                crate::model::schedule::Schedule::parse(from, to)
                    .map_err(|why| format!("config refused: {why}"))?;
            }
            (Some(_), None) => {
                return Err(String::from(
                    "config refused: dnd_from needs dnd_to (quiet hours take both)",
                ));
            }
            (None, Some(_)) => {
                return Err(String::from(
                    "config refused: dnd_to needs dnd_from (quiet hours take both)",
                ));
            }
        }
        if self.pause_when_idle_secs > 3600 {
            return Err(format!(
                "config refused: pause_when_idle_secs is {} (0 to 3600)",
                self.pause_when_idle_secs
            ));
        }
        for (key, icon) in [
            ("bar_icon_unread", &self.bar_icon_unread),
            ("bar_icon_dnd", &self.bar_icon_dnd),
        ] {
            let mut chars = icon.chars();
            match (chars.next(), chars.next()) {
                (None, _) | (Some(_), None) => {}
                _ => {
                    return Err(format!(
                        "config refused: {key} is not exactly one character (empty or one glyph)"
                    ));
                }
            }
            if icon.chars().any(|c| c.is_control()) {
                return Err(format!("config refused: {key} carries a control character"));
            }
        }
        for (table, values) in self.user_look_tables() {
            for key in values.keys() {
                if scoot_look::allowlist::user_effect_key("scootnotify", table, key).is_none() {
                    return Err(format!("config refused: [{table}] has no key `{key}`"));
                }
            }
        }
        Ok(self)
    }

    /// Quiet hours, when the file sets both `dnd_from` and `dnd_to`. A
    /// checked config always parses; an unchecked one that does not reads
    /// as none.
    pub fn schedule(&self) -> Option<crate::model::schedule::Schedule> {
        let (from, to) = (self.dnd_from.as_deref()?, self.dnd_to.as_deref()?);
        crate::model::schedule::Schedule::parse(from, to).ok()
    }

    /// The three tables that hold the user's look tokens, with their
    /// names: `[effects]`, `[card]` and `[title]`.
    pub fn user_look_tables(&self) -> [(&'static str, &toml::Table); 3] {
        [
            ("effects", &self.effects),
            ("card", &self.card),
            ("title", &self.title),
        ]
    }
}

#[cfg(test)]
mod site_copy_tests;
#[cfg(test)]
mod tests;
