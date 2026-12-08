//! What the server sends back.

use serde::{Deserialize, Serialize};

use crate::event::{
    Accessibility, ColumnsSnapshot, EventKind, KeyboardLayout, OutputAdded, OutputChanged,
    OutputRemoved, OutputRestored, SwitcherState, Toast, WorkspaceSnapshot,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutputSnapshot {
    pub id: u64,
    pub name: String,
    pub rect: Rect,
    /// The output's scale: its `rect` is in logical pixels, while
    /// [`Screenshot`] pixels are physical, so an agent needs this to convert
    /// between the two (`physical = logical * scale`, rounded down where an
    /// edge lands mid-pixel -- `logical` is `ceil(physical / scale)`, so a
    /// full-output product can overshoot by under one pixel).
    ///
    /// Defaulted rather than required, deliberately: adding a field does not
    /// change the internally-tagged `Response` discriminant an older client
    /// keys on, and serde ignores an unknown field, so a new client talking to
    /// an older server gets 1.0 (the only scale that existed before output
    /// scaling) instead of a decode failure. That is why this does *not* bump
    /// `PROTOCOL_VERSION` -- see this crate's `PROTOCOL_VERSION` doc, which
    /// reserves a bump for a change that *breaks* existing clients.
    #[serde(default = "default_scale")]
    pub scale: f64,
    /// The part of `rect` ordinary windows are arranged within: the full
    /// output minus whatever a bar reserved at its edges (layer-shell
    /// exclusive zones). An agent mapping screenshot pixels to "where can a
    /// window be" wants this, not `rect`.
    ///
    /// Defaulted like `scale`, for the same wire reason -- but unlike
    /// `scale`, the default is a sentinel, not a truthful value: all
    /// zeros, which no output the platform produces in practice can have
    /// (a zero-sized output has no pixels to arrange into). An older
    /// server *did* reserve bars, so "same as `rect`" would be a lie; the
    /// sentinel tells a new client the server predates the field and it
    /// should fall back to `rect`, exactly what it did before the field
    /// existed.
    #[serde(default)]
    pub usable: Rect,
    /// Whether the output is powered on: `false` while
    /// `zwlr_output_power_v1`/`output-power` has it switched off (no page
    /// flips, no render work, no frame callbacks -- see
    /// `site/src/content/docs/scoot/protocols.md`'s power section).
    ///
    /// Defaulted rather than required, like `scale` above and for the same
    /// wire reason: adding a field does not change the internally-tagged
    /// `Response` discriminant an older client keys on, and serde ignores
    /// an unknown one -- so this strictly adds information without breaking
    /// a single existing client, which is why it does *not* bump
    /// `PROTOCOL_VERSION`. Read it asymmetrically: `false` is always
    /// truthful (only a server new enough to power screens off sends it),
    /// while `true` means "on, or a server predating the field" (whose
    /// screens were always on).
    #[serde(default = "default_powered")]
    pub powered: bool,
    /// Whether the output is currently being driven: `false` while a
    /// `--tty` session has lost DRM master (most often a VT switch back
    /// seatd failed to re-acquire master for -- see
    /// `site/src/content/docs/scoot/backends.md`'s VT-switching section).
    /// The composited frame still exists, so `screenshot` answers -- but
    /// with a stale picture of a screen showing nothing new, which is why
    /// an agent deciding from pixels must read this first.
    ///
    /// Defaulted rather than required, like `powered` above and for the
    /// same wire reason, so no `PROTOCOL_VERSION` bump. Read it
    /// asymmetrically: `false` is always truthful (only a server new
    /// enough to lose master sends it), while `true` means "driven, or a
    /// server predating the field" (whose outputs were always driven).
    /// Always `true` off `--tty`: headless and nested outputs have no DRM
    /// master to lose.
    #[serde(default = "default_live")]
    pub live: bool,
    /// The layout gap, in logical pixels: the space between windows, from
    /// the usable area's edges to the windows, and so under a bar. The
    /// same on every output (`[layout] gap`). A bar and a notification
    /// daemon set to follow it (scootbar's `margin = "gap"`, scootnotify's
    /// unset `margin_px`) read it here, so one value spaces the whole
    /// desktop.
    ///
    /// Defaulted rather than required, like `scale` above and for the same
    /// wire reason, so no `PROTOCOL_VERSION` bump. `None` means the server
    /// predates the field; a client then uses its own default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<u32>,
}

/// The `scale` an [`OutputSnapshot`] carries when the server predates the
/// field. `1.0` because it is the only scale such a server could have run at.
fn default_scale() -> f64 {
    1.0
}

/// The `powered` an [`OutputSnapshot`] carries when the server predates the
/// field. `true` because such a server could never power a screen off.
fn default_powered() -> bool {
    true
}

/// The `live` an [`OutputSnapshot`] carries when the server predates the
/// field. `true` because such a server always drove what it reported.
fn default_live() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSnapshot {
    pub id: u64,
    pub app_id: String,
    pub title: String,
    /// The freedesktop icon name the window's client set through
    /// `xdg-toplevel-icon-v1`, if it set one -- what a bar or dock shows
    /// beside the title, and what an agent matches a window against when the
    /// `app_id` is a generic one.
    ///
    /// `None` means the client set no *name*: it may have set none at all, or
    /// have supplied raw pixel buffers instead, which this protocol allows
    /// and scoot does not expose (see the compositor's `toplevel_icon.rs`).
    /// An X window always reports `None`: `_NET_WM_ICON` is raw pixels,
    /// never a name (bars resolve X icons from the app id through
    /// `.desktop` files).
    ///
    /// Defaulted rather than required, like `OutputSnapshot::scale` above and
    /// `Response::Ok`'s `locked`, and for the same wire reason: adding a
    /// field does not change the internally-tagged `Response` discriminant an
    /// older client keys on, and serde ignores an unknown one -- so this
    /// strictly adds information without breaking a single existing client,
    /// which is why it does *not* bump `PROTOCOL_VERSION`. `None` from an
    /// older server is truthful in the only sense that matters: it had no
    /// icon to report, because it did not implement the protocol.
    #[serde(default)]
    pub icon: Option<String>,
    /// The process id of the client that owns the window, when known: a
    /// Wayland window's client credentials (the kernel's `SO_PEERCRED`,
    /// taken when the client connected, so they cannot be forged), an X
    /// window's `_NET_WM_PID` (which the X client sets itself, so read it
    /// as a claim). What a notification daemon maps a sender to a window
    /// with. `None` when neither is known -- and from a server predating
    /// the field.
    ///
    /// Defaulted like `icon` above, for the same wire reason, so no
    /// `PROTOCOL_VERSION` bump.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    pub output: u64,
    /// Which workspace of that output the window sits on, 0-based -- the
    /// same numbering `focus-workspace-index N` and
    /// `move-window-to-workspace-index N` take, so an agent can switch to
    /// the window's workspace or carry the window without converting.
    /// (Bars see the 1-based twin over `ext-workspace-v1`; see that
    /// module's doc for why the two numberings differ.)
    ///
    /// Defaulted like `floating` above, for the same wire reason, so no
    /// `PROTOCOL_VERSION` bump. Read it asymmetrically: any number from a
    /// new server is truthful, while `0` means "first workspace, or a
    /// server predating the field".
    #[serde(default)]
    pub workspace: usize,
    /// Whether the window's workspace was adopted from an unplugged monitor
    /// (see `adopted` workspaces): with [`WindowSnapshot::origin`], what
    /// tells an agent where an unplugged monitor's windows went.
    ///
    /// Defaulted like `workspace` above, for the same wire reason, so no
    /// `PROTOCOL_VERSION` bump. `false` means "not adopted, or a server
    /// predating the field".
    #[serde(default)]
    pub adopted: bool,
    /// Which connector the window's workspace was adopted from ("DP-1"),
    /// when [`WindowSnapshot::adopted`]. `None` for a workspace that was
    /// never adopted -- and from a server predating the field.
    ///
    /// Defaulted like `adopted` above (`None` decodes from absence), for
    /// the same wire reason, so no `PROTOCOL_VERSION` bump.
    #[serde(default)]
    pub origin: Option<String>,
    /// Where the window's toplevel surface is, in logical pixels (its
    /// popups can draw outside it). Only the part inside its `output`'s own
    /// `rect` is drawn and takes input: a column scrolled part-way past its
    /// output's edge (or a fullscreen window focused away from, below) is
    /// cut at that edge, and beyond it the neighbouring output's own content
    /// is what shows and is clicked -- or nothing, past the last output.
    pub rect: Rect,
    pub visible: bool,
    pub focused: bool,
    /// Whether this window's popup tree currently holds the keyboard through
    /// an explicit `xdg_popup.grab` -- a menu, combo box or typeahead the
    /// client opened and asked input be routed to.
    ///
    /// This is the field that tells "window B is focused" apart from
    /// "window B is focused but window A's menu holds the keyboard":
    /// compositor focus (`focused`) still moves while a grab is live --
    /// keybindings keep firing, by design -- but every keystroke reaches
    /// the grabbing popup instead. An agent that only reads `focused`
    /// would inject its next key at the wrong target with no error; one
    /// that checks this field first will not.
    ///
    /// Defaulted rather than required, like `icon` above and for the same
    /// wire reason: adding it does not change the internally-tagged
    /// `Response` discriminant an older client keys on, and serde ignores
    /// an unknown one -- which is why it does *not* bump
    /// `PROTOCOL_VERSION`. Read it asymmetrically: `true` is always
    /// truthful, while `false` means "no grab, or a server predating the
    /// field". A grab rooted at a layer surface (a bar's own dropdown)
    /// belongs to no window and leaves every window `false`; likewise a
    /// grab that just ended but has not been reaped yet.
    #[serde(default)]
    pub popup_grab: bool,
    /// Whether the window is fullscreen (entered by the client itself, by
    /// `toggle-fullscreen`, or by a taskbar). A fullscreen window covers its
    /// whole output -- `rect` equals that output's `rect`, and every other
    /// window on it is reported `visible: false` -- whenever its column is
    /// the focused one; focused away, it keeps that size and sits in the
    /// strip where a column that wide would, one ordinary gap from its
    /// neighbours (possibly partly `visible`, never overlapping the focused
    /// window, and like any window drawn and hit only within its own
    /// output -- see `rect`).
    ///
    /// Defaulted like `popup_grab` above, for the same wire reason, so no
    /// `PROTOCOL_VERSION` bump. `false` from an older server is truthful: it
    /// had no fullscreen state to report.
    #[serde(default)]
    pub fullscreen: bool,
    /// Whether the window is maximized (entered by the client itself, by
    /// `toggle-maximize`, or by a taskbar). A maximized window fills its
    /// output's usable area -- the full output minus whatever a bar reserved
    /// at its edges, minus the layout gap -- whenever its column is the
    /// focused one and no fullscreen window covers the output; focused away,
    /// it keeps that size and sits in the strip where a column that wide
    /// would, one ordinary gap from its neighbours. The bar stays visible:
    /// this is the difference from `fullscreen`, which covers it.
    ///
    /// Defaulted like `fullscreen` above, for the same wire reason, so no
    /// `PROTOCOL_VERSION` bump. `false` from an older server is truthful: it
    /// had no maximized state to report.
    #[serde(default)]
    pub maximized: bool,
    /// Whether the window floats above its workspace's scrolling strip
    /// (floated as it mapped -- a dialog, a transient, a fixed-size window,
    /// or a `[[window_rule]]` -- or by `toggle-floating` / `set-floating`).
    /// `rect` is then where it really is on screen, centred on its parent or
    /// its output and inside the output's usable area, and it is drawn and
    /// clicked above every tiled window of its output. A floating window
    /// that has not drawn its first frame yet is `visible: false`.
    ///
    /// Defaulted like `fullscreen` above, for the same wire reason, so no
    /// `PROTOCOL_VERSION` bump. `false` from an older server is truthful: it
    /// had no floating windows.
    #[serde(default)]
    pub floating: bool,
    /// The window's rank in the focus history: 0 for the most recently
    /// focused window (the focused one, whenever a window is focused), 1
    /// for the one before it, and so on -- the `n` that `focus-recent`
    /// takes. Sort by it for most-recent-first. `None` for a window past
    /// the history's 256 entries -- and from a server predating the
    /// field.
    ///
    /// Defaulted like `floating` above, for the same wire reason, so no
    /// `PROTOCOL_VERSION` bump.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recent: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screenshot {
    pub width: u32,
    pub height: u32,
    /// A PNG image; base64 on the wire.
    #[serde(with = "base64_bytes")]
    pub png: Vec<u8>,
}

/// One source look in the catalog, as [`Response::Looks`] reports it: the
/// same four columns `scoot look list` prints (name, title, polarity,
/// origin) plus the source directory the winning entry was read from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookEntry {
    /// The look's name (its `name`, matching its directory).
    pub name: String,
    /// Display text, if the manifest carries one.
    pub title: String,
    /// `dark` or `light`.
    pub polarity: String,
    /// Which catalog rung won it: `user`, `installed`, `declared` or
    /// `shipped`.
    pub origin: String,
    /// The source directory the winning entry was read from.
    pub source: String,
}

/// One row of the live keymap: what one combo does, in the canonical
/// spelling the config file's `[binds]` would use for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BindRow {
    /// The combo in canonical spelling: modifiers in `super+shift+ctrl+alt`
    /// order, then the xkb keysym name (`super+shift+slash`).
    pub combo: String,
    /// The action string: the same grammar `scoot msg action` takes and
    /// `[binds]` uses (`focus-column left`, `spawn foot`, `show-keymap`;
    /// `change-vt 3` for the session-managed VT-switch binds, which have no
    /// config spelling).
    pub action: String,
    /// Where the row came from: `default` (a built-in bind, unchanged),
    /// `config` (a combo the defaults leave unbound), `config (replaces
    /// default: <old action>)` (a config bind over a default combo),
    /// `config (unbinds default: <old action>)` (a config unbind -- the
    /// `action` is what was removed, and nothing is bound there now), or
    /// `session (VT switch)` (the `--tty` recovery binds, layered on last).
    /// Derived by diffing the live table against the defaults on every
    /// request, so it is always the merged result the compositor uses --
    /// never a re-parse of the file.
    pub source: String,
    /// Whether the bind re-fires while its key is held. Never true on a
    /// `default` row (no built-in default opts in); `quit`, `close` and
    /// `show-keymap` never repeat even when flagged.
    pub repeat: bool,
    /// Whether a `spawn` bind fires while the session is locked. Only ever
    /// true beside a `spawn` action.
    pub allow_when_locked: bool,
}

/// One config `[binds]` entry that never made it into the live keymap, with
/// why: what the compositor log warns about at load, queryable here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedBind {
    /// The entry's combo string, as written (`Super+H`).
    pub bind: String,
    /// The entry's value in TOML form (`"close"` for a string, `{ action =
    /// "close", ... }` for a table).
    pub value: String,
    /// Why it was skipped: a parse error (bad combo syntax, an unknown key
    /// name, a bad action string, trailing text), a colliding group (two
    /// combo strings resolving to the same combination -- none of the group
    /// applies), or an unbind with nothing to remove.
    pub reason: String,
}

/// One registered portal global shortcut: what
/// [`Response::Shortcuts`] lists, one row per `(app_id, shortcut_id)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutInfo {
    /// The registering app's id (`org.obs-studio`).
    pub app_id: String,
    /// The app's shortcut id within that app (`toggle-record`).
    pub shortcut_id: String,
    /// The app's human description, if it gave one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The app's preferred trigger hint, if it gave one. Never auto-bound:
    /// the user assigns the chord via config or `ShortcutBind`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_trigger: Option<String>,
    /// The user-assigned chord in canonical spelling (`super+ctrl+r`),
    /// if bound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bound: Option<String>,
    /// True when `bound` equals a live compositor combo and so never
    /// fires (compositor wins), or when another registration won the grab
    /// for the same chord. Stays listed so the backend can show it.
    #[serde(default)]
    pub conflicted: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    /// Success. `locked` is the session-lock state when the response was
    /// built -- an agent typing a password over IPC learns the unlock
    /// landed from the very next reply, without polling anything else.
    ///
    /// Defaulted like `OutputSnapshot::scale`, for the same wire reason --
    /// but read it asymmetrically: `true` is always truthful (only a
    /// server new enough to know the state sends it), while `false` means
    /// "unlocked *or* the server predates the field". There is no version
    /// that distinguishes those, by design: this field strictly adds
    /// information (a `true` is new knowledge) without breaking a single
    /// existing client, which is what keeps it off the
    /// `PROTOCOL_VERSION`-bump list.
    Ok {
        #[serde(default)]
        locked: bool,
    },
    Version {
        version: String,
        protocol: u32,
    },
    Outputs {
        outputs: Vec<OutputSnapshot>,
    },
    Windows {
        windows: Vec<WindowSnapshot>,
    },
    Screenshot(Screenshot),
    Idle {
        waited_ms: u64,
    },
    /// Success, but with a side effect the caller should know about that
    /// isn't implied by the request having been accepted.
    Warning {
        message: String,
    },
    /// What a `Reload` request answers on success: which config fields were
    /// re-applied live, and which differed from the running session but
    /// cannot be (`tty.gpu` and `renderer.backend`, which take effect on
    /// restart -- each refused explicitly, never silently ignored -- plus
    /// `output.scale` under `--nested`, where the host compositor owns the
    /// scale, and any reloaded `[autostart]` entry that is not a new `spawn`,
    /// refused by name; new spawns run, and report applied).
    ///
    /// A reload under session lock skips new autostart entries (refused as
    /// skipped-while-locked, run on the first unlocked reload) while
    /// everything else applies as usual -- see the compositor's `reload.rs`
    /// for the while-locked argument.
    ///
    /// Both lists name only fields that *differed*: a field the file and the
    /// running session agree on appears in neither. Two empty lists together
    /// therefore mean "the reload changed nothing it was asked to" -- that
    /// is the honest answer, not a missing one. A reload that could not load
    /// or validate the file at all answers `Error` instead (the running
    /// config untouched), which is why there is no third list here.
    ///
    /// `shadowed` names every user-file key that overrides a look token,
    /// whether or not it differs from the running session (a user key pins
    /// its value even when it equals the look's). `invalid` names user keys
    /// whose values failed to parse and fell back to the look layer's value;
    /// each also appears in `shadowed`. Both are empty without a look layer.
    /// Added with defaults, so no `PROTOCOL_VERSION` move: an older client
    /// ignores the fields, and an older server's reply decodes with both
    /// empty.
    ///
    /// `scope` names which reload ran: absent (plain `Reload`, which
    /// re-read the file and the layer both), `"look"` (scoped `ReloadLook`,
    /// which re-read only the layer under the snapshot). Added with a
    /// default like `shadowed`, so no `PROTOCOL_VERSION` move: an older
    /// client ignores it, and an older server's reply decodes with it
    /// absent (plain). A scoped request against an older compositor never
    /// reaches a reply: the unknown `reload_look` tag is answered with an
    /// ordinary `Error`, never a plain reload.
    ///
    /// A new variant, so this is the half that moved `PROTOCOL_VERSION` (see
    /// that constant's doc): an older client that somehow received one would
    /// fail to decode it. In practice only a client new enough to send
    /// `Reload` or `ReloadLook` ever receives one.
    ///
    /// `fade` is the timing the look change runs at (see [`LookFade`]):
    /// present when the reload took in a look whose `[wallpaper]` animates
    /// (`"look"` scope always; a plain reload only when the look layer
    /// itself changed), absent when the change lands at once. The
    /// compositor cross-fades its window chrome over it, and `scoot look
    /// apply` hands it on to each bar's `reload-look`, so the bar fades its
    /// palette beside the wallpaper. Added with a default like `scope`, so
    /// no `PROTOCOL_VERSION` move: an older client ignores it, and an older
    /// server's reply decodes with it absent (the bar then snaps, as it
    /// always did).
    Reloaded {
        applied: Vec<String>,
        refused: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        shadowed: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        invalid: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<crate::request::ReloadScope>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fade: Option<LookFade>,
    },
    /// What a `Subscribe` request answers on success: the event kinds this
    /// connection is now dedicated to, echoed back. Afterwards the
    /// connection carries [`OutputAdded`]/[`OutputRemoved`]/[`OutputRestored`]/
    /// [`OutputChanged`]/[`KeyboardChanged`]/[`Workspaces`]/[`LookChanged`]
    /// unasked, and
    /// any other request on it is refused with an error.
    ///
    /// A new variant, so this is one of the halves that moved
    /// `PROTOCOL_VERSION` 3 → 4 (see that constant's doc): an older client
    /// handed one would fail its decode. In practice only a client new
    /// enough to send `Subscribe` ever receives one -- and a client that
    /// never subscribes never receives an event either, so the bump costs
    /// existing clients nothing at runtime.
    Subscribed {
        events: Vec<EventKind>,
    },
    /// An output was removed; see [`OutputRemoved`] for what each field
    /// means and when this fires. Sent only to connections subscribed to
    /// [`EventKind::Output`].
    ///
    /// A new variant, so this shares the 3 → 4 `PROTOCOL_VERSION` move with
    /// `Subscribed` above: an older client handed one would fail its
    /// decode, which can only happen to a client new enough to have
    /// subscribed.
    OutputRemoved(OutputRemoved),
    /// An output was restored; see [`OutputRestored`]. Sent only to
    /// connections subscribed to [`EventKind::Output`], under the same
    /// version move as `OutputRemoved`.
    OutputRestored(OutputRestored),
    /// An output's mode changed in place; see [`OutputChanged`] for what
    /// each field means and when this fires. Sent only to connections
    /// subscribed to [`EventKind::Output`].
    ///
    /// A new variant, so this moves `PROTOCOL_VERSION` 4 → 5 (see that
    /// constant's doc): an older client handed one would fail its decode,
    /// which can only happen to a client new enough to have subscribed.
    OutputChanged(OutputChanged),
    /// An output was added; see [`OutputAdded`] for what each field means
    /// and when this fires. Sent only to connections subscribed to
    /// [`EventKind::Output`].
    ///
    /// A new variant, so this moves `PROTOCOL_VERSION` 9 → 10 (see that
    /// constant's doc): an older client handed one would fail its decode,
    /// which can only happen to a client new enough to have subscribed.
    OutputAdded(OutputAdded),
    /// The answer to [`Request::Keyboard`](crate::Request::Keyboard): the
    /// seat keyboard's currently effective layout -- see [`KeyboardLayout`]
    /// for what each field means.
    ///
    /// A new variant, so this shares the 5 → 6 `PROTOCOL_VERSION` move with
    /// `KeyboardChanged` below: an older client handed one would fail its
    /// decode, which can only happen to a client new enough to have asked.
    Keyboard(KeyboardLayout),
    /// The active keyboard layout changed; see [`KeyboardLayout`]. Sent only
    /// to connections subscribed to [`EventKind::Keyboard`], under the same
    /// version move as `Keyboard` above.
    KeyboardChanged(KeyboardLayout),
    /// One output's workspace occupancy changed; see [`WorkspaceSnapshot`]
    /// for what each field means and when this fires. Sent only to
    /// connections subscribed to [`EventKind::Workspace`].
    ///
    /// A new variant, so this moves `PROTOCOL_VERSION` 6 → 7 (see that
    /// constant's doc): an older client handed one would fail its decode,
    /// which can only happen to a client new enough to have subscribed.
    Workspaces(WorkspaceSnapshot),
    /// One output's active strip changed; see [`ColumnsSnapshot`] for what
    /// each field means and when this fires. Sent only to connections
    /// subscribed to [`EventKind::Columns`].
    ///
    /// A new variant, so this moves `PROTOCOL_VERSION` 13 → 14 (see that
    /// constant's doc): an older client handed one would fail its decode,
    /// which can only happen to a client new enough to have subscribed.
    Columns(ColumnsSnapshot),
    /// The window switcher's state; see [`SwitcherState`]. The reply to
    /// [`Request::Switcher`](crate::Request::Switcher), and the event sent
    /// to connections subscribed to [`EventKind::Switcher`].
    ///
    /// A new variant, so this moves `PROTOCOL_VERSION` 15 → 16 (see that
    /// constant's doc).
    Switcher(SwitcherState),
    /// The session's accessibility settings; see [`Accessibility`]. Sent
    /// only to connections subscribed to
    /// [`EventKind::Accessibility`](crate::EventKind::Accessibility): once
    /// right after the `subscribed` reply, then on each change.
    ///
    /// A new variant, so this moves `PROTOCOL_VERSION` 16 → 17 (see that
    /// constant's doc): an older client handed one would fail its decode,
    /// which can only happen to a client new enough to have subscribed.
    Accessibility(Accessibility),
    /// The answer to [`Request::Locked`](crate::Request::Locked): whether
    /// the session is locked, read live off the compositor's lock state on
    /// every request -- there is no scoot-side copy to go stale.
    ///
    /// A new variant, so this shares the 7 → 8 `PROTOCOL_VERSION` move with
    /// `LockChanged` below: an older client handed one would fail its
    /// decode, which can only happen to a client new enough to have asked.
    /// An older server meets the new request tag with an ordinary `Error`,
    /// like any unknown request tag -- so a `locked` probe against one
    /// fails open (no answer), never misread.
    Locked {
        locked: bool,
    },
    /// The session locked or unlocked; see [`Request::Locked`](crate::Request::Locked)
    /// for what the flag means. Sent only to connections subscribed to
    /// [`EventKind::Lock`], under the same version move as `Locked` above.
    ///
    /// Fires once per transition, never per request: a lock that is refused
    /// (another client holds it) changes nothing and sends nothing, and a
    /// takeover of an already-locked session is no transition either. A
    /// fresh subscription starts silent -- read `locked` once for the
    /// baseline, then apply changes after it -- so subscribing never replays
    /// the unsubscribed interval as one change.
    LockChanged {
        locked: bool,
    },
    /// The active look layer changed; see [`EventKind::Look`] for when this
    /// fires. Sent only to connections subscribed to [`EventKind::Look`].
    /// `name` is the rendered look's name, `None` when the layer went away;
    /// `source_hash` is the rendered look's hash from its `render.json`.
    ///
    /// A new variant, so this moves `PROTOCOL_VERSION` 10 → 11 (see that
    /// constant's doc): an older client handed one would fail its decode,
    /// which can only happen to a client new enough to have subscribed.
    LookChanged {
        name: Option<String>,
        source_hash: String,
    },
    /// The answer to [`Request::Binds`](crate::Request::Binds): the live
    /// keymap as the running compositor uses it, plus the config binds that
    /// were skipped with their reasons.
    ///
    /// `bindings` holds the effective table in table order (built-ins first
    /// in their canonical order, then config binds in load order -- which,
    /// like the loader's `HashMap`, has no relationship to the file's line
    /// order), followed by one row per default a config unbind removed, in
    /// default-table order. `skipped` holds every config entry that never
    /// made it in, sorted by combo string, each with its reason.
    ///
    /// A new variant, so this moves `PROTOCOL_VERSION` 8 → 9 (see that
    /// constant's doc): an older client handed one would fail its decode,
    /// which can only happen to a client new enough to have asked. An older
    /// server meets the new request tag with an ordinary `Error`, like any
    /// unknown request tag.
    Binds {
        bindings: Vec<BindRow>,
        skipped: Vec<SkippedBind>,
    },
    /// The answer to [`Request::LookApply`](crate::Request::LookApply): the
    /// swap ran to completion in the child and the reply below is what it
    /// reported -- answered when the child exits, off the loop like
    /// `WaitIdle`, never before the swap lands.
    ///
    /// `name` is the look now active; `applied` the apps reloaded, in
    /// order (`compositor`, `bar <display>`, ...); `refused` is empty on
    /// this reply (a refusal fails the swap and answers `Error` instead,
    /// naming the rollback); `shadowed` every user-file key that
    /// overrides a look token. A swap refused before anything ran (an
    /// unknown look, a bad name, a second swap while one runs) answers
    /// `Error` with nothing touched.
    ///
    /// A new variant, so this moves `PROTOCOL_VERSION` 11 → 12 (see that
    /// constant's doc): an older client handed one would fail its decode,
    /// which can only happen to a client new enough to have asked. An
    /// older server meets the new request tag with an ordinary `Error`,
    /// like any unknown request tag -- so a `look-apply` against one
    /// fails open (no swap, no silent partial), never misread.
    LookApplied {
        name: String,
        applied: Vec<String>,
        refused: Vec<String>,
        shadowed: Vec<String>,
    },
    /// The answer to [`Request::Looks`](crate::Request::Looks): the
    /// catalog in search order, the active look's name (`None` with no
    /// recorded choice), and the session's state directory -- what
    /// `scoot look list` and `scoot look current` read from local files,
    /// for a client that has no files.
    ///
    /// A new variant, sharing the 11 → 12 `PROTOCOL_VERSION` move with
    /// `LookApplied` above: an older client handed one would fail its
    /// decode, which can only happen to a client new enough to have
    /// asked. An older server meets the new request tag with an ordinary
    /// `Error`, like any unknown request tag.
    Looks {
        looks: Vec<LookEntry>,
        active: Option<String>,
        state_dir: String,
    },
    /// The answer to `ShortcutRegister` / `ShortcutUnregister` /
    /// `Shortcuts` / `ShortcutBind`: every registered shortcut with its
    /// user binding and conflict state. Sorted by `(app_id, shortcut_id)`.
    ///
    /// A new variant, so this moves `PROTOCOL_VERSION` 12 → 13 (see that
    /// constant's doc): an older client handed one would fail its decode,
    /// which can only happen to a client new enough to have asked. An
    /// older server meets the new request tags with an ordinary `Error`,
    /// like any unknown request tag.
    Shortcuts {
        shortcuts: Vec<ShortcutInfo>,
    },
    /// One portal global shortcut pressed: sent only to connections
    /// subscribed to [`EventKind::GlobalShortcut`]. What the stage-2
    /// backend turns into the portal `Activated` signal. `timestamp_ms`
    /// is the compositor clock at press intercept time.
    ///
    /// A new variant, sharing the 12 → 13 `PROTOCOL_VERSION` move with
    /// `Shortcuts` above: an older client handed one would fail its
    /// decode, which can only happen to a client new enough to have
    /// subscribed.
    ShortcutActivated {
        app_id: String,
        shortcut_id: String,
        timestamp_ms: u32,
    },
    /// One portal global shortcut released: sent only to connections
    /// subscribed to [`EventKind::GlobalShortcut`]. What the stage-2
    /// backend turns into the portal `Deactivated` signal.
    ///
    /// A new variant, sharing the 12 → 13 `PROTOCOL_VERSION` move with
    /// `Shortcuts` above.
    ShortcutDeactivated {
        app_id: String,
        shortcut_id: String,
        timestamp_ms: u32,
    },
    /// The registered set changed (register, unregister, bind, unbind,
    /// reload, registrant disconnect): sent only to connections
    /// subscribed to [`EventKind::GlobalShortcut`]. What the stage-2
    /// backend turns into the portal `ShortcutsChanged` signal (re-list
    /// with `Shortcuts` for the new state).
    ///
    /// A new variant, sharing the 12 → 13 `PROTOCOL_VERSION` move with
    /// `Shortcuts` above.
    ShortcutsChanged,
    /// A brief, history-free confirmation: the reply to
    /// [`Request::Toast`](crate::Request::Toast), and the event sent to
    /// connections subscribed to [`EventKind::Toast`]. See [`Toast`] for
    /// what it carries.
    ///
    /// A new variant, so this moves `PROTOCOL_VERSION` 17 → 18 (see that
    /// constant's doc): an older client handed one would fail its decode,
    /// which can only happen to a client new enough to have asked or
    /// subscribed.
    Toast(Toast),
    Error {
        message: String,
    },
}

impl Response {
    pub fn error(message: impl Into<String>) -> Self {
        Self::Error {
            message: message.into(),
        }
    }
}

mod base64_bytes {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let encoded = String::deserialize(deserializer)?;
        STANDARD.decode(encoded).map_err(serde::de::Error::custom)
    }
}

/// The timing of a look change, as [`Response::Reloaded`] carries it: how
/// long the cross-fade takes and which curve it follows -- the look's
/// `[wallpaper]` transition, which the compositor's window chrome and the
/// bar fade along so the desktop changes as one.
///
/// `easing` is a name (`linear`, `ease-in`, `ease-out`, `ease-in-out`,
/// `smooth`), never an enum on the wire: a reader that does not know a
/// newer curve falls back to `ease-out` instead of failing the whole
/// reply's decode. `duration_ms` is `1` to `60000`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookFade {
    pub duration_ms: u32,
    pub easing: String,
}
