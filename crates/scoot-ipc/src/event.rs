//! Event subscriptions: push notifications for polling consumers.
//!
//! A connection is a request/reply loop (see the crate root): one [`Request`]
//! per line, one [`Response`] per line. A subscription does not change that
//! framing -- it dedicates one connection to receiving [`Response`]s the
//! compositor sends unasked:
//!
//! ```json
//! {"type": "subscribe", "events": ["output"]}
//! {"type": "subscribed", "events": ["output"]}
//! {"type": "output_removed", "output": 2, ...}
//! ```
//!
//! The rules, which mirror the request/reply contract beside them:
//!
//! - **Subscribe is a request like any other.** `Request::Subscribe` names
//!   the [`EventKind`]s the connection wants, and the reply is
//!   `Response::Subscribed` echoing what it got. An unknown kind is a decode
//!   error the server answers with an ordinary `Error` and keeps serving --
//!   the same asymmetric answer an unknown request tag gets (see
//!   `PROTOCOL_VERSION`'s doc): an older server meets a newer client with an
//!   error, not a kill.
//! - **A subscribed connection serves no further requests.** After the
//!   `Subscribed` reply it carries events only; any other request on it is
//!   refused with an error naming the rule. That keeps reply/event ordering
//!   trivial (the `Subscribed` answer is sent synchronously, before any
//!   event can exist) and a one-shot client that accidentally subscribes
//!   cannot wedge itself waiting for a reply behind an event it never reads.
//!   Open another connection for requests -- requests pipeline, so one is
//!   enough for any number of them.
//! - **Filtering is by kind, not by field.** The subscription names event
//!   kinds (`output`, `keyboard`, `workspace`, `lock`, `columns`, ...); the server sends every event of those
//!   kinds,
//!   and the client filters or debounces further itself. Standby cycles
//!   fire removal/add pairs (and a restore, when the monitor held windows)
//!   routinely -- that is accepted, and stated on each payload, rather
//!   than filtered server-side.
//!
//! [`Request`]: crate::Request
//! [`Response`]: crate::Response
//! [`KeyboardLayout`]: crate::KeyboardLayout

use serde::{Deserialize, Serialize};

/// One class of event a connection can subscribe to.
///
/// [`EventKind::Output`] covers output added/removed/restored/changed -- see
/// [`OutputAdded`], [`OutputRemoved`], [`OutputRestored`] and
/// [`OutputChanged`].
/// [`EventKind::Keyboard`] covers the active keyboard layout changing -- see
/// [`KeyboardLayout`].
/// [`EventKind::Workspace`] covers workspace occupancy changing -- see
/// [`WorkspaceSnapshot`]. [`EventKind::Lock`] covers the session locking
/// and unlocking -- see [`Request::Locked`](crate::Request::Locked). Adding a kind is additive on
/// the request half, like adding an action: a client that never names it
/// sends -- and a server decodes -- byte-for-byte what it did before, and
/// an older server meets the new name with an ordinary `Error`, not a kill.
/// (The reply half is a new `Response` variant, which is why the first
/// subscription moved `PROTOCOL_VERSION` -- see that constant's doc.)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// Output added, removed, restored and changed: the new output's mode
    /// and scale for an add, the adoption for a removal and a restore
    /// (which output adopted the removed output's workspaces, the adopted
    /// workspace range, and the adopter's active workspace before and
    /// after), and the new mode for a change.
    Output,
    /// The active keyboard layout (xkb group) changed. No standard Wayland
    /// protocol reports this to an unfocused client -- `wl_keyboard` sends
    /// the keymap and the modifier group only to the client holding keyboard
    /// focus, which a bar never does -- so this is the channel a layout
    /// indicator reads. Read-only: scoot has no layout-switch bind, option
    /// or action, so nothing here switches the layout; the group moves only
    /// through the keymap's own mechanics (a toggle key from the
    /// `XKB_DEFAULT_OPTIONS` the session started with, e.g.
    /// `grp:caps_toggle`).
    Keyboard,
    /// Workspace occupancy changed on an output: which workspaces hold
    /// windows, as a full per-output snapshot -- see [`WorkspaceSnapshot`].
    /// What a bar's workspace module draws (dimming the empty ones) without
    /// polling `windows`, and what tells an agent "workspace 3 now has
    /// windows". No standard Wayland protocol reports occupancy to an
    /// unfocused client -- `ext-workspace-v1` carries the list, positions
    /// and the one `active` bit, but no "holds windows" bit, and no other
    /// standard protocol maps a toplevel to a workspace.
    Workspace,
    /// The session locked or unlocked: what tells an agent "injected input
    /// now reaches the lock screen" without polling `locked`, and what a
    /// clipboard watcher leans on instead of its probe interval. No
    /// standard Wayland protocol reports this to an unfocused client --
    /// `ext-session-lock-v1` events go only to the lock client itself.
    /// The `lock` action (`scoot msg lock`) locks the session by running
    /// the compositor's `[lock] command`; nothing over IPC unlocks it.
    Lock,
    /// The active look layer changed: what tells a bar or an agent "repaint
    /// in the new look" without polling. Fires when a reload sees the
    /// layer's identity change (the rendered look's hash in its
    /// `render.json`), once per change. Read-only: nothing over IPC
    /// selects a look (a swap is a state-dir link move plus a reload).
    Look,
    /// A portal global shortcut fired or changed: what tells a portal
    /// backend (stage 2) to emit `Activated`/`Deactivated`/
    /// `ShortcutsChanged` on `org.freedesktop.portal.GlobalShortcuts`.
    /// Compositor binds always win over these; a shadowed chord stays
    /// listed but never fires (see `https://linear.app/yackey-labs/document/global-shortcuts-design-stage-1-compositor-side-c7be6e47935b`).
    GlobalShortcut,
    /// An output's active strip changed: its columns' places and widths,
    /// how many windows each stacks, the focused column and the scroll --
    /// see [`ColumnsSnapshot`]. What a bar's column minimap draws. No
    /// standard Wayland protocol carries a scrolling layout's columns.
    /// Unlike the other kinds, a `columns` subscription starts with the
    /// current snapshot of every output, so a bar needs no query first.
    Columns,
    /// The window switcher opened, moved its selection, became visible,
    /// lost a window or closed -- see [`SwitcherState`]. What the switcher
    /// UI draws and what tells an agent which window `Alt+Tab` is on. Like
    /// `columns`, a subscription starts with the current state.
    Switcher,
    /// The session's accessibility settings changed (`[accessibility]` in
    /// scoot's config), as a full [`Accessibility`] snapshot. What a shell
    /// app follows to turn its frosted and translucent surfaces opaque the
    /// moment `reduce-transparency` turns on. No standard Wayland protocol
    /// carries a reduced-transparency preference (the freedesktop
    /// appearance portal has none). Like `columns`, **a subscription starts
    /// with the current snapshot**, queued right after the `subscribed`
    /// reply, so an app needs no query first; later events come only when
    /// a reload changes a value. New in protocol 17.
    Accessibility,
    /// A brief, history-free toast for something scoot itself just did (a
    /// screenshot copied, a config reload with warnings, a look change) or
    /// for a shell script that asked through
    /// [`Request::Toast`](crate::Request::Toast): see [`Toast`] for what
    /// the payload carries. What a shell app draws on a corner surface;
    /// never a notification and never stored. New in protocol 18.
    Toast,
}

/// Where a [`Toast`] sits on its output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToastPosition {
    /// The top-right corner (the default, matching the notification stack).
    #[default]
    TopRight,
    /// The top-left corner.
    TopLeft,
    /// The bottom-right corner.
    BottomRight,
    /// The bottom-left corner.
    BottomLeft,
}

impl ToastPosition {
    /// The spelling `scoot`'s config file accepts: the same four corners
    /// with a dash (`top-right`), as every other kebab-case value there.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "top-right" | "top_right" => Some(Self::TopRight),
            "top-left" | "top_left" => Some(Self::TopLeft),
            "bottom-right" | "bottom_right" => Some(Self::BottomRight),
            "bottom-left" | "bottom_left" => Some(Self::BottomLeft),
            _ => None,
        }
    }

    /// The config-file spelling (`top-right`).
    pub fn config_name(self) -> &'static str {
        match self {
            Self::TopRight => "top-right",
            Self::TopLeft => "top-left",
            Self::BottomRight => "bottom-right",
            Self::BottomLeft => "bottom-left",
        }
    }
}

/// The shortest a toast holds, in milliseconds: long enough to read one
/// line, never a flicker.
pub const TOAST_DURATION_MIN_MS: u32 = 500;
/// The longest a toast holds, in milliseconds: a glance, not a card.
pub const TOAST_DURATION_MAX_MS: u32 = 10_000;
/// The hold used when a config file does not say.
pub const TOAST_DURATION_DEFAULT_MS: u32 = 2200;

/// What a [`Response::Toast`](crate::Response::Toast) carries: one line of
/// confirmation, with an optional level for a value toast (volume,
/// brightness).
///
/// `source` names what produced it (`screenshot`, `clipboard`, `reload`,
/// `look`, `volume`, `brightness`, `microphone`, or a client's own name);
/// the shell app colors its glyph from it. `message` is the whole line,
/// already composed: a newline in it is replaced by a space before it is
/// sent, and the app ellipsizes it to fit. `value`/`max` draw a thin bar
/// (0..=max); both absent mean a plain line. `muted` quiets the bar, never
/// carries meaning alone (the message says it too).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Toast {
    /// What produced it.
    pub source: String,
    /// The one line to draw.
    pub message: String,
    /// The current level, with [`Toast::max`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<u32>,
    /// The level's full scale; ignored without `value`, and zero is never
    /// a scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<u32>,
    /// A muted state: the value bar draws quiet.
    #[serde(default)]
    pub muted: bool,
    /// Which corner of its output.
    pub position: ToastPosition,
    /// How long it holds.
    pub duration_ms: u32,
}

impl Toast {
    /// Whether the toast carries a value bar: a value with a non-zero
    /// scale. Both come from a client, so neither is trusted to be sane.
    pub fn bar(&self) -> Option<(u32, u32)> {
        let max = self.max.filter(|max| *max > 0)?;
        Some((self.value?, max))
    }

    /// The bar's filled share, 0 to 100, without overflowing on a large
    /// client-supplied value. A level past its scale fills the bar.
    pub fn percent(&self) -> u32 {
        let Some((value, max)) = self.bar() else {
            return 0;
        };
        let percent = u64::from(value) * 100 / u64::from(max);
        u32::try_from(percent.min(100)).unwrap_or(100)
    }
}

/// The session's accessibility settings: what an
/// [`EventKind::Accessibility`] subscription carries. A full snapshot, so a
/// subscriber that missed one is never wrong. Each field is defaulted, so
/// a later field (the reduced-motion setting is the planned next) decodes
/// as its default from an older scoot, and an older client skips it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accessibility {
    /// `[accessibility] reduce-transparency`: frosted and translucent
    /// floating surfaces draw opaque.
    #[serde(default)]
    pub reduce_transparency: bool,
}

/// An output was removed: its workspaces were adopted onto a remaining
/// output (or, with no adopter, wait in `unplaced` -- see `adopter`).
///
/// All workspace indices are 0-based, the numbering `windows` and
/// `focus-workspace-index` speak. `adopted_start`/`adopted_count` name the
/// block the adoption put on the adopter, in the post-removal list --
/// which is what a restore verifies positions against, so a client holding
/// this range can tell whether later workspace changes moved it.
///
/// Fires on every removal with an adopter, including standby cycles (a
/// monitor dropping its connection in standby is a routine unplug to
/// scoot) and removals that adopted nothing (`adopted_count` 0, `origin`
/// `None`, both actives equal): a consumer that only cares about moved
/// windows filters on `adopted_count`, one that wants every plug event
/// debounces. scoot draws and sends nothing itself either way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputRemoved {
    /// The removed output's id, as `outputs` reported it.
    pub output: u64,
    /// Its connector name (`DP-1` under `--tty`, `headless-2` otherwise) --
    /// the same string `outputs` names it by, and the identity a later
    /// restore matches on.
    pub name: String,
    /// The output that adopted its workspaces. `None` when nothing adopted
    /// them (they wait in `unplaced` for an output to appear for them).
    pub adopter: Option<u64>,
    /// The 0-based workspace index the adopted block starts at on the
    /// adopter, in the post-removal list.
    pub adopted_start: usize,
    /// How many workspaces were adopted (0 when the removed output held no
    /// windows).
    pub adopted_count: usize,
    /// The adopter's active workspace before the removal, 0-based. `None`
    /// with no live adopter to read it off.
    pub adopter_prev_active: Option<usize>,
    /// The adopter's active workspace after the removal, 0-based: where it
    /// was already looking, or the adopted workspace the switch moved it
    /// to when focus was on the removed output.
    pub adopter_active: Option<usize>,
    /// Which connector the adopted workspaces are tagged as coming from
    /// (`DP-1`) -- what bars show and what `windows` reports each adopted
    /// window adopted from. `None` when nothing was adopted.
    pub origin: Option<String>,
}

/// An output came back under a matching identity: the still-open windows
/// moved back onto it.
///
/// The adoption fields describe the record this restore consumed, as filed
/// by the removal: `adopter` which output had adopted the block,
/// `adopted_start`/`adopted_count` where the record placed it, `origin`
/// the connector name the adopted workspaces were tagged with until now.
/// Intervening changes (a hand move, a close, an unrelated shift) keep a
/// window where it is instead -- `moved` says how many still-open windows
/// actually went back -- and a dead adopter (a chained unplug whose middle
/// monitor never returned) leaves the actives `None`: there is no view to
/// report, and nothing moved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputRestored {
    /// The returned output's id. A fresh one, never the removed output's --
    /// ids are stable for the session, not across unplug cycles.
    pub output: u64,
    /// Its connector name -- the identity the removal filed, matched again.
    pub name: String,
    /// The output that had adopted the removed output's workspaces, if the
    /// removal recorded one.
    pub adopter: Option<u64>,
    /// Where the removal's record placed the adopted block on the adopter.
    pub adopted_start: usize,
    /// How many workspaces the removal adopted.
    pub adopted_count: usize,
    /// The adopter's active workspace before the restore, 0-based. `None`
    /// when the adopter is gone.
    pub adopter_prev_active: Option<usize>,
    /// The adopter's active workspace after the restore, 0-based: back at
    /// its pre-adopt view while it was still showing the adopted block,
    /// left alone otherwise. `None` when the adopter is gone.
    pub adopter_active: Option<usize>,
    /// The connector name the adopted workspaces were tagged with, cleared
    /// by this restore.
    pub origin: Option<String>,
    /// How many still-open windows actually moved back. Windows moved by
    /// hand or closed in between stay where they are.
    pub moved: usize,
}

/// An output was added: a monitor plugged in (or back in) under `--tty`, or
/// an output created at startup.
///
/// Fires on **every** add, whatever came before it: a monitor never seen
/// this session, a replug of one that held no windows, and a replug that
/// also restores windows -- that one sends this first, then
/// [`OutputRestored`] for the windows. So a consumer that wants "the
/// connected set changed" listens to this and [`OutputRemoved`] alone;
/// [`OutputRestored`] fires only when a removal filed windows to bring
/// back, which a first plug or an empty monitor's replug never does.
///
/// Sent after the new output is laid out, so an `outputs` query answered
/// after it already lists the output. The outputs a session starts with
/// predate any subscriber (no connection is served before the event loop
/// runs): read `outputs` once for the baseline, then apply events after it.
///
/// The same fields as [`OutputChanged`]: the size and the scale the output
/// came up at, for a density-watching script deciding the scale it wants.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutputAdded {
    /// The new output's id, as `outputs` reports it. A fresh one on every
    /// add, never a removed output's: ids are stable for the session, not
    /// across unplug cycles.
    pub output: u64,
    /// Its connector name (`DP-1` under `--tty`, `headless-2` otherwise) --
    /// the same string `outputs` names it by.
    pub name: String,
    /// The framebuffer size in physical pixels.
    pub width: i32,
    /// The framebuffer size in physical pixels.
    pub height: i32,
    /// The scale the output came up at (its live `output-scale` scale, else
    /// the config file's).
    pub scale: f64,
}

/// An output's mode changed in place: the same connector at a new
/// framebuffer size, with the scale it keeps running at.
///
/// This is the re-probe resize -- a `--tty` hotplug offering a new mode for
/// a connector that stays connected (a VM window moving between displays of
/// different densities), or a `--nested` host window being resized -- not a
/// removal: no workspace is adopted, nothing moves, and no restored event
/// follows. A script watching density (per-pixel size against physical size)
/// recomputes the scale it wants from `width`/`height` and applies it with
/// a config reload (`output.scale` and `outputs.<name>.scale` apply live);
/// polling `outputs` gives the same numbers, this just says when to look.
///
/// Fires once per applied resize, after the windows are re-laid-out at the
/// new size. A resize the render target refuses fires nothing: the output
/// stays at its old size, which no client was left believing otherwise. A
/// same-size call still counts as applied: callers skip those before
/// reaching here, so every event names a size that actually changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutputChanged {
    /// The output's id, as `outputs` reports it.
    pub output: u64,
    /// Its connector name (`DP-1` under `--tty`, `headless-2` otherwise) --
    /// the same string `outputs` names it by.
    pub name: String,
    /// The new framebuffer size in physical pixels.
    pub width: i32,
    /// The new framebuffer size in physical pixels.
    pub height: i32,
    /// The scale the output keeps running at: a mode change never changes
    /// the scale, so this is the scale to recompute *from*.
    pub scale: f64,
}

/// The seat keyboard's currently effective layout (xkb group): what
/// [`Request::Keyboard`](crate::Request::Keyboard) answers with, and what a
/// [`EventKind::Keyboard`] subscription carries when it changes.
///
/// The `index` is the 0-based group -- the same numbering `msg type`
/// resolves each character in, so an agent reads off which layout its next
/// `type` will produce. The `name` is the keymap's own name for that group
/// (`us` reads as `"English (US)"`, `ru` as `"Russian"`), which is what a
/// bar shows. Both are read live off the compositor's keymap: there is no
/// scoot-side copy to go stale.
///
/// Fires once per change, never per keypress: typing on one layout sends
/// nothing, and one group switch sends exactly one event. Rapid successive
/// switches each send their own -- every event names the layout in effect
/// when it was sent, so a reader that processes them in order ends where
/// the keyboard is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyboardLayout {
    /// The keymap's name for the active group (`"English (US)"`).
    pub name: String,
    /// The active group, 0-based.
    pub index: u32,
}

/// One output's workspace occupancy: which workspaces hold windows.
///
/// What an [`EventKind::Workspace`] subscription carries when it changes,
/// one event per output whose snapshot moved. A **full snapshot** rather
/// than a delta: every event names every workspace of the output, so a
/// subscriber that missed one is never wrong -- it just shows the latest.
///
/// `active` is the output's active workspace and `counts[i]` the number of
/// windows on its `i`-th workspace, both 0-based in the numbering `windows`
/// and `focus-workspace-index` speak. Counts rather than a plain occupied
/// flag: a bar derives the flag (`counts[i] > 0`), while an agent reads how
/// many windows each workspace holds -- and the extra bytes are one small
/// integer per workspace.
///
/// Fires at most once per output per frame tick, however fast windows open,
/// close or move: changes mark the snapshot dirty and the tick sends the
/// latest, so a client opening and closing windows at its maximum rate is
/// one event per tick, not an event stream. A fresh subscription starts
/// silent -- read `windows` once for the baseline, then apply snapshots
/// after it -- so subscribing never replays the whole unsubscribed interval
/// as one change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    /// The output's id, as `outputs` reports it.
    pub output: u64,
    /// Its connector name (`DP-1` under `--tty`, `headless-2` otherwise) --
    /// the same string `outputs` names it by.
    pub name: String,
    /// The output's active workspace, 0-based.
    pub active: usize,
    /// One entry per workspace, in order: how many windows sit on it.
    pub counts: Vec<usize>,
}

/// One output's active strip: what an [`EventKind::Columns`] subscription
/// carries, one event per output whose strip changed.
///
/// A **full snapshot** of the output's active workspace, like
/// [`WorkspaceSnapshot`]: a subscriber that missed one is never wrong. It
/// changes when a column opens, closes, moves or changes width, a window
/// stacks into or out of a column, focus moves to another column, the strip
/// scrolls, the active workspace switches, or the usable area changes.
///
/// Fires at most once per output per frame tick, however fast those
/// happen, and only when the snapshot differs from the one last sent.
/// **A subscription starts with the current snapshot of every output**,
/// queued right after the `subscribed` reply: a bar draws its first frame
/// from those, with no query and no race between a query and the
/// subscription. (Subscribers already listening receive that round too;
/// a snapshot equal to the one they hold changes nothing for them.)
///
/// Strip coordinates are logical pixels from the strip's left edge: the
/// first column at `x` 0, the layout gap between neighbours. The view, the
/// part of the strip on screen, is `view_x .. view_x + view_width` in the
/// same coordinates. Removing an output sends nothing here (the `output`
/// kind reports it); its snapshots simply stop.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnsSnapshot {
    /// The output's id, as `outputs` reports it.
    pub output: u64,
    /// Its connector name (`DP-1` under `--tty`, `headless-2` otherwise) --
    /// the same string `outputs` names it by, and `wl_output.name`.
    pub name: String,
    /// The output's active workspace, 0-based: the workspace these columns
    /// are on.
    pub workspace: usize,
    /// The focused column's index into `columns`, `None` with no columns.
    /// The strip's own focus: while a floating window has the keyboard this
    /// is still the column focus returns to.
    pub focused: Option<usize>,
    /// The scroll offset: the strip coordinate at the view's left edge.
    pub view_x: i32,
    /// The view's width: the output's usable width less the layout gap at
    /// each side.
    pub view_width: i32,
    /// The columns, left to right.
    pub columns: Vec<ColumnInfo>,
}

/// One column of a [`ColumnsSnapshot`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnInfo {
    /// The column's left edge, in strip coordinates.
    pub x: i32,
    /// Its width in logical pixels: the output's whole width while its
    /// focused window is fullscreen.
    pub width: i32,
    /// How many windows it stacks, at least one.
    pub windows: usize,
    /// The column's focused window, as `windows` reports ids: the one
    /// focus lands on in this column, so `focus-window-id` with it focuses
    /// the column (on whichever output it is).
    pub window: u64,
    /// That window's `app_id` (`xdg_toplevel.set_app_id`), empty when it
    /// set none: what a bar colors the column by, keyed as every surface
    /// keys an app (`scoot_look::app_color::app_key`). New in protocol 15;
    /// absent from an older scoot's events, which decode with it empty.
    #[serde(default)]
    pub app_id: String,
}

/// One portal global-shortcut press or release: what
/// [`EventKind::GlobalShortcut`] subscriptions carry, and what the portal
/// backend turns into `Activated`/`Deactivated`. `timestamp_ms` is the
/// compositor clock (`State::millis`) at intercept time, the same clock
/// `InputTime` uses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutEvent {
    /// The registering app's id (`org.obs-studio`).
    pub app_id: String,
    /// The app's shortcut id within that app (`toggle-record`).
    pub shortcut_id: String,
    /// Milliseconds since session start, at press (activated) or release
    /// (deactivated) intercept time.
    pub timestamp_ms: u32,
}

/// The window switcher's state: what an [`EventKind::Switcher`]
/// subscription carries, and the reply to
/// [`Request::Switcher`](crate::Request::Switcher).
///
/// One event per change: the switcher opening (`open` turns true under a
/// new `cycle`), the selection moving, the switcher becoming `visible`, a
/// window in it closing, and the switcher closing (`open` false, with
/// `committed` naming the window focused, or `None` for a cancel). **A
/// subscription starts with the current state**, queued right after the
/// `subscribed` reply, so a client started mid-cycle draws at once.
///
/// `windows` is sent when the list is new or has changed (an open, a
/// window closing mid-cycle, and the first state a subscription gets);
/// a step (the selection moving, the switcher becoming visible) carries
/// only `cycle`, `open`, `visible`, `selected` and `selected_id`, leaving
/// `windows`, `output` and `output_name` `None`, so a client keeps what it
/// has. It holds at most 64 windows, most recent first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitcherState {
    /// Which switcher this is: a fresh number each time one opens, 0
    /// before any has. A client tells a new switcher from the last one by
    /// this, not by `open`.
    pub cycle: u64,
    /// Whether a switcher is open.
    pub open: bool,
    /// Whether the UI should be on screen: a keyboard switcher shows only
    /// once it has been open for a moment, so a quick `Alt+Tab` flips
    /// windows without a flash. An IPC switcher is visible at once.
    pub visible: bool,
    /// The output it opened on (the focused output then), as `outputs`
    /// reports it. `None` when closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<u64>,
    /// That output's connector name (`DP-1`, `headless-2`): what a UI
    /// matches against `wl_output.name` to put itself on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_name: Option<String>,
    /// The selected window's position in `windows`. `None` when closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<usize>,
    /// The selected window's id, so a client that skipped a list never
    /// has to guess. `None` when closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_id: Option<u64>,
    /// The windows it cycles through, most recently focused first. See the
    /// type's doc for when this is sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows: Option<Vec<SwitcherWindow>>,
    /// On the event that closes a switcher: the window it focused, or
    /// `None` when it was cancelled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committed: Option<u64>,
}

/// One window in a [`SwitcherState`]: what a card shows, and where the
/// window sits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitcherWindow {
    /// The window's id, as `windows` reports it.
    pub id: u64,
    pub app_id: String,
    /// The title, cut to at most 256 bytes (on a character boundary).
    pub title: String,
    /// The output it is on, as `outputs` reports it.
    pub output: u64,
    /// Its workspace on that output, 0-based.
    pub workspace: usize,
    /// Its column in that workspace's strip, 0-based. `None` for a
    /// floating window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
    /// How many columns that workspace's strip holds.
    pub columns: usize,
    #[serde(default)]
    pub floating: bool,
    #[serde(default)]
    pub fullscreen: bool,
    /// The color the window's focus ring takes when it is focused
    /// (`#rrggbb`): the active ring color, turned toward the window's app
    /// hue by `focus_ring_app_tint`. What a switcher rings the selected
    /// card with, so the card and the window it lands on agree. Empty when
    /// unknown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ring: String,
}
