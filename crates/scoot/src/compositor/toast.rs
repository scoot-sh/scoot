//! `[toast]`: the live settings for scoot's own brief confirmations, and
//! the one-line text each known source carries.
//!
//! The toast itself is drawn by scootnotify (the compositor has no text
//! surface): scoot applies the gates here and puts the result on the wire
//! as one [`scoot_ipc::Toast`], which a subscriber draws on a corner for
//! `duration`. Nothing is stored, so nothing reaches the notification
//! center or history.
//!
//! The settings are read live by a reload: a change applies to the next
//! toast, never to one already up. Every source defaults on, the table can
//! turn one off (or all of them with `enable = false`), and a custom source
//! a client sends is gated only by `enable`.
//!
//! Workspace switches have no key on purpose: they are too frequent for a
//! toast, and the bar already shows the workspace.

use scoot_ipc::{
    TOAST_DURATION_DEFAULT_MS, TOAST_DURATION_MAX_MS, TOAST_DURATION_MIN_MS, Toast, ToastPosition,
};

/// The longest one-line message a toast carries, in characters (not bytes):
/// a reload error can be a whole paragraph, and a toast is a glance.
pub const MESSAGE_MAX_CHARS: usize = 160;
/// The longest a source name may be. It only names a color and a config
/// key, so it is bounded rather than interpreted.
pub const SOURCE_MAX_CHARS: usize = 32;

/// The live `[toast]` settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToastSettings {
    /// The master switch.
    pub enable: bool,
    /// How long a toast holds, milliseconds, already clamped.
    pub duration_ms: u32,
    /// Which corner of its output.
    pub position: ToastPosition,
    /// `screenshot`: a capture written to a file.
    pub screenshot: bool,
    /// `clipboard`: a capture copied to the clipboard.
    pub clipboard: bool,
    /// `reload`: a config reload that failed or found something to report.
    pub reload: bool,
    /// `look`: a look identity change.
    pub look: bool,
    /// `volume`: a sink level, including the no-bar fallback.
    pub volume: bool,
    /// `brightness`: a backlight level, including the no-bar fallback.
    pub brightness: bool,
    /// `microphone`: a source mute, including the no-bar fallback.
    pub microphone: bool,
}

impl Default for ToastSettings {
    fn default() -> Self {
        Self {
            enable: true,
            duration_ms: TOAST_DURATION_DEFAULT_MS,
            position: ToastPosition::default(),
            screenshot: true,
            clipboard: true,
            reload: true,
            look: true,
            volume: true,
            brightness: true,
            microphone: true,
        }
    }
}

impl ToastSettings {
    /// Whether a toast from `source` may show: the master switch, then the
    /// source's own key. A source with no key is gated only by `enable`
    /// (a client's own name has no config entry to turn off).
    pub fn allows(&self, source: &str) -> bool {
        if !self.enable {
            return false;
        }
        match source {
            "screenshot" => self.screenshot,
            "clipboard" => self.clipboard,
            "reload" => self.reload,
            "look" => self.look,
            "volume" => self.volume,
            "brightness" => self.brightness,
            "microphone" => self.microphone,
            _ => true,
        }
    }

    /// The hold clamped into the range the config promises.
    pub fn hold(&self) -> u32 {
        self.duration_ms
            .clamp(TOAST_DURATION_MIN_MS, TOAST_DURATION_MAX_MS)
    }
}

/// The one line `source` shows when the caller did not supply one, or
/// `None` for an unknown source (which then must supply its own).
///
/// `value`/`max` are the level a value source shows; `muted` is said in the
/// line, never by the bar's color alone.
pub fn label(source: &str, value: Option<u32>, max: Option<u32>, muted: bool) -> Option<String> {
    let percent = match (value, max) {
        (Some(value), Some(max)) if max > 0 => {
            let percent = u64::from(value) * 100 / u64::from(max);
            Some(percent.min(1000))
        }
        _ => None,
    };
    let line = match (source, percent) {
        ("volume", Some(percent)) => {
            if muted {
                format!("Volume {percent}% (muted)")
            } else {
                format!("Volume {percent}%")
            }
        }
        ("volume", None) => {
            if muted {
                String::from("Volume (muted)")
            } else {
                String::from("Volume")
            }
        }
        ("brightness", Some(percent)) => format!("Brightness {percent}%"),
        ("brightness", None) => String::from("Brightness"),
        ("microphone", _) => String::from(if muted {
            "Microphone muted"
        } else {
            "Microphone"
        }),
        ("screenshot", _) => String::from("Screenshot saved"),
        ("clipboard", _) => String::from("Copied to clipboard"),
        ("reload", _) => String::from("Config reloaded"),
        ("look", _) => String::from("Look changed"),
        _ => return None,
    };
    Some(line)
}

/// One line, never a paragraph: control characters (a newline in a TOML
/// error, a tab) become one space, runs of whitespace collapse, and the
/// line is cut to [`MESSAGE_MAX_CHARS`] with an ellipsis. A message that is
/// empty after that is refused (there is nothing to show).
pub fn one_line(message: &str) -> Option<String> {
    let mut line = String::with_capacity(message.len().min(MESSAGE_MAX_CHARS * 4));
    let mut count = 0;
    let mut truncated = false;
    let mut space = false;
    for ch in message.chars() {
        if ch.is_control() || ch.is_whitespace() {
            space = !line.is_empty();
            continue;
        }
        if count + usize::from(space) >= MESSAGE_MAX_CHARS {
            truncated = true;
            break;
        }
        if space {
            line.push(' ');
            count += 1;
            space = false;
        }
        line.push(ch);
        count += 1;
    }
    let mut line = line.trim_end().to_owned();
    if line.is_empty() {
        return None;
    }
    if truncated {
        line.push_str("...");
    }
    Some(line)
}

/// A bounded source name (`[A-Za-z0-9_-]{1,32}`): what config keys and color
/// lookups take. An empty or over-long name is refused.
pub fn source_name(source: &str) -> Option<String> {
    if source.is_empty() || source.chars().count() > SOURCE_MAX_CHARS {
        return None;
    }
    if !source
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return None;
    }
    Some(source.to_owned())
}

/// The event a `toast` request or a compositor action puts on the wire:
/// `message` is the caller's line when it gave one, else the source's own.
/// `None` for an unknown source with no message (nothing to show).
pub fn event(
    settings: &ToastSettings,
    source: &str,
    message: Option<&str>,
    value: Option<u32>,
    max: Option<u32>,
    muted: bool,
) -> Option<Toast> {
    let source = source_name(source)?;
    let message = match message {
        Some(message) => one_line(message)?,
        None => one_line(&label(&source, value, max, muted)?)?,
    };
    let max = max.filter(|max| *max > 0);
    Some(Toast {
        source,
        message,
        value: value.filter(|_| max.is_some()),
        max,
        muted,
        position: settings.position,
        duration_ms: settings.hold(),
    })
}

#[cfg(test)]
mod tests;
