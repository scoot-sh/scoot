//! The open picker as an agent drives it: one request line in, one JSON
//! line out, over the picker's own socket
//! (`$XDG_RUNTIME_DIR/scootlaunch-looks-<display>.sock`, there only while
//! it is open; `scootlaunch --looks-msg REQUEST` is the client).
//!
//! | Request | Does |
//! |---|---|
//! | `state` | nothing: the reply is the state |
//! | `focus NAME` | focuses that look (shown by the filter), its own wallpaper |
//! | `wallpaper NAME` / `wallpaper own` | wears that look's wallpaper |
//! | `query TEXT` | sets the filter (the rest of the line) |
//! | `move left\|right\|up\|down` | what the arrow keys do |
//! | `keep` | Enter: applies the focus for good and closes |
//! | `cancel` | Esc: puts back what the picker opened on and closes |
//! | `close` | the same as `cancel` (what a second `scootlaunch --looks` sends) |
//! | `watch` | the state now, then a line at every change, until it closes |
//!
//! Every reply is the state ([`View`]) with `"ok": true`, or `{"ok":
//! false, "error": …}`. Rectangles are `[x, y, width, height]` in logical
//! pixels from the surface's top-left corner, as the notification
//! center's are, with `visible` false for a column or row scrolled out of
//! the strip.

use serde::Serialize;

#[cfg(test)]
mod tests;

/// The longest request line read.
pub const LINE_MAX: usize = 1024;

/// One parsed request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    State,
    Focus(String),
    Wallpaper(String),
    Query(String),
    Move(i32, i32),
    Keep,
    Cancel,
    Watch,
}

/// Parses one request line (without its newline).
pub fn parse(line: &str) -> Result<Request, String> {
    let line = line.strip_suffix('\r').unwrap_or(line);
    let (verb, rest) = match line.split_once(' ') {
        Some((verb, rest)) => (verb, rest),
        None => (line, ""),
    };
    let name = |what: &str| -> Result<String, String> {
        let rest = rest.trim();
        if scoot_look::grammar::is_name(rest) {
            Ok(rest.to_owned())
        } else {
            Err(format!("`{what}` takes a look name ([a-z0-9-]{{1,32}})"))
        }
    };
    match verb {
        "state" if rest.is_empty() => Ok(Request::State),
        "focus" => name("focus").map(Request::Focus),
        "wallpaper" if rest.trim() == "own" => Ok(Request::Wallpaper("own".to_owned())),
        "wallpaper" => name("wallpaper").map(Request::Wallpaper),
        "query" => Ok(Request::Query(rest.to_owned())),
        "move" => match rest.trim() {
            "left" => Ok(Request::Move(-1, 0)),
            "right" => Ok(Request::Move(1, 0)),
            "up" => Ok(Request::Move(0, -1)),
            "down" => Ok(Request::Move(0, 1)),
            _ => Err("`move` takes left, right, up or down".to_owned()),
        },
        "keep" if rest.is_empty() => Ok(Request::Keep),
        "cancel" | "close" if rest.is_empty() => Ok(Request::Cancel),
        "watch" if rest.is_empty() => Ok(Request::Watch),
        "" => Err("an empty request".to_owned()),
        _ => Err(format!(
            "unknown request `{verb}` (state, focus, wallpaper, query, move, keep, cancel, close, watch)"
        )),
    }
}

/// A look and the look whose wallpaper it wears.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChoiceView {
    pub look: Option<String>,
    pub wallpaper: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LookView {
    pub name: String,
    pub title: String,
    pub dark: bool,
    pub focused: bool,
    pub current: bool,
    pub rect: [i64; 4],
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WallpaperView {
    /// The look whose wallpaper this is.
    pub from: String,
    /// The focused look's own.
    pub own: bool,
    pub focused: bool,
    pub rect: [i64; 4],
    pub visible: bool,
}

/// The picker's state and geometry.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub ok: bool,
    pub open: bool,
    /// The first frame is on screen: the rectangles are where the pixels are.
    pub shown: bool,
    /// The picker holds the keyboard.
    pub keyboard: bool,
    /// The output it shows on, once the compositor said.
    pub output: Option<String>,
    /// The surface's logical size, once configured.
    pub size: Option<[u32; 2]>,
    /// Logical pixels from the edges it is anchored to: top, right,
    /// bottom, left (it is anchored to the top, the left and the right).
    pub margin: [u32; 4],
    /// The pane inside the surface.
    pub pane: [i64; 4],
    pub query: String,
    /// Focus moves preview on the desktop.
    pub live: bool,
    pub focus: Option<ChoiceView>,
    /// What the picker opened on (Esc puts it back).
    pub original: ChoiceView,
    /// What the desktop shows now.
    pub applied: Option<ChoiceView>,
    /// A preview is waiting to settle or running.
    pub previewing: bool,
    /// The last apply's error, if it failed.
    pub error: Option<String>,
    /// Looks whose wallpaper sample is still decoding.
    pub thumbs_pending: usize,
    /// No sample is pending and the last frame committed shows them all
    /// with the current focus: false from a focus move until its frame is
    /// drawn.
    pub thumbs_drawn: bool,
    pub looks: Vec<LookView>,
    /// The focused look's wallpapers, its own first.
    pub wallpapers: Vec<WallpaperView>,
    pub field: [i64; 4],
}

/// A refusal reply.
pub fn error_line(error: &str) -> String {
    let mut line = serde_json::json!({ "ok": false, "error": error }).to_string();
    line.push('\n');
    line
}

/// The state as one reply line.
pub fn view_line(view: &View) -> String {
    let mut line = serde_json::to_string(view).unwrap_or_else(|_| "{\"ok\":false}".to_owned());
    line.push('\n');
    line
}

/// The last line a watcher gets: the picker closed, and how.
pub fn closed_line(kept: Option<&ChoiceView>) -> String {
    let mut line = match kept {
        Some(choice) => serde_json::json!({ "event": "closed", "kept": choice }).to_string(),
        None => serde_json::json!({ "event": "closed", "cancelled": true }).to_string(),
    };
    line.push('\n');
    line
}
