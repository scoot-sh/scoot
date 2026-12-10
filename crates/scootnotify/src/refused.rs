//! The card a config refused at daemon start posts: the daemon runs on
//! the built-in defaults, and without it only the log says so.
//!
//! Pure: the daemon posts what [`notification`] builds through the store,
//! like a `Notify`. Built only on a refusal, so a good file costs nothing.

use std::path::Path;

use crate::bus::hints::Hints;
use crate::bus::notify::{Incoming, drop_controls};

/// The app name the daemon's own cards carry.
pub(crate) const OWN_APP: &str = "scootnotify";

/// Whether a card of `app_name` is the daemon's own: it has no window to go
/// to, so its layouts keep the meta line the pointer would otherwise swap
/// for "Go to app".
pub(crate) fn is_own(app_name: &str) -> bool {
    app_name == OWN_APP
}

/// The most characters of the error the card keeps. The check command
/// opens the body, so it survives however narrow the card; the cap keeps
/// the error to a few lines on a roomy toast.
const MAX_ERROR: usize = 80;

/// The notification for `error`, refusing the file at `path`. `asked` is
/// the `--config` argument, if one was given: the check command has to name
/// the same file.
///
/// The sender is empty, which no bus client's unique name is.
pub(crate) fn notification(path: &Path, asked: Option<&str>, error: &str) -> Incoming {
    let summary = match path.file_name() {
        Some(name) => format!("{} refused", one_line(&name.to_string_lossy())),
        None => String::from("Config refused"),
    };
    let mut check = String::from("scootnotify daemon --check");
    if let Some(asked) = asked {
        check.push_str(" --config ");
        check.push_str(&shell_word(&one_line(asked)));
    }
    // Sentences, not lines: one paragraph shows more of itself in the
    // center's two body lines. The check command comes first: a body that
    // does not fit is cut at its end, and the command is what shows the
    // rest of the error.
    let body = format!(
        "Check: {}; using built-in defaults. {}",
        escape(&check),
        escape(&error_line(path, error))
    );
    Incoming {
        app_name: String::from(OWN_APP),
        replaces_id: 0,
        app_icon: String::new(),
        summary,
        body,
        actions: Vec::new(),
        hints: Hints::default(),
        expire_timeout: -1,
        sender: String::new(),
    }
}

/// The loader's error as one bounded line. A TOML error is a source
/// excerpt with the message under it: the line number and the message
/// are kept, without the list of every key the file may hold.
fn error_line(path: &Path, error: &str) -> String {
    let error = error.strip_prefix("config refused: ").unwrap_or(error);
    let unreadable = format!("cannot read {}: ", path.display());
    let line = if let Some(why) = error.strip_prefix(&unreadable) {
        format!("Cannot read it: {why}")
    } else if let Some(at) = error.strip_prefix("TOML parse error at line ") {
        let number = at.split(',').next().unwrap_or_default();
        let mut lines = at.lines().skip(1);
        // Past the caret under the excerpt is the message.
        let caret = lines
            .clone()
            .position(|line| line.trim_start().starts_with('|') && line.contains('^'));
        if let Some(caret) = caret {
            lines.nth(caret);
        }
        let message = lines.collect::<Vec<_>>().join(" ");
        format!("Line {number}: {message}")
    } else {
        error.to_owned()
    };
    let line = one_line(line.split(", expected one of ").next().unwrap_or_default());
    match line.char_indices().nth(MAX_ERROR) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}

/// Control characters dropped, and line breaks and tabs made spaces.
fn one_line(text: &str) -> String {
    drop_controls(text).trim().replace(['\n', '\t'], " ")
}

/// `path` as one shell word, quoted only when it needs to be.
fn shell_word(path: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "/._-+".contains(c);
    if !path.is_empty() && path.chars().all(plain) {
        path.to_owned()
    } else {
        format!("'{}'", path.replace('\'', r"'\''"))
    }
}

/// The body is markup: the error quotes the user's file, so it is escaped.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests;
