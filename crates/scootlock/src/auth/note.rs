//! Messages from the authenticator for the screen, made safe to draw.
//!
//! PAM modules write whatever they like into `PAM_ERROR_MSG` and
//! `PAM_TEXT_INFO` (pam_faillock's "account locked for N minutes", a
//! fingerprint reader's "place your finger"). The text is a module's,
//! not the user's, so it is bounded and stripped before it reaches a
//! label: at most [`MAX_NOTE_CHARS`] characters, control characters
//! (newlines, escapes, bidi controls) replaced by spaces, runs of spaces
//! collapsed, invalid UTF-8 replaced.

use crate::sys::pam;

/// The most characters a note keeps; longer text ends in `…`.
pub const MAX_NOTE_CHARS: usize = 120;

/// What kind of message a note is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    /// An error a module reported (`PAM_ERROR_MSG`).
    Error,
    /// Information (`PAM_TEXT_INFO`).
    Info,
}

/// One message for the status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub kind: NoteKind,
    pub text: String,
}

impl Note {
    pub(crate) fn from_pam(kind: pam::NoteKind, bytes: &[u8]) -> Self {
        match kind {
            pam::NoteKind::Error => Self {
                kind: NoteKind::Error,
                text: sanitize(bytes),
            },
            pam::NoteKind::Info => Self {
                kind: NoteKind::Info,
                text: sanitize(bytes),
            },
            pam::NoteKind::Unanswerable => Self {
                kind: NoteKind::Error,
                text: String::from("A PAM module asked for something scootlock cannot answer"),
            },
        }
    }
}

/// `bytes` as one bounded, printable line.
pub fn sanitize(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(text.len().min(MAX_NOTE_CHARS * 4));
    let mut count = 0;
    let mut pending_space = false;
    for c in text.chars() {
        let c = if c.is_control() || is_format_control(c) {
            ' '
        } else {
            c
        };
        if c.is_whitespace() {
            pending_space = !out.is_empty();
            continue;
        }
        if count >= MAX_NOTE_CHARS {
            out.push('…');
            return out;
        }
        if pending_space {
            if count + 1 >= MAX_NOTE_CHARS {
                out.push('…');
                return out;
            }
            out.push(' ');
            count += 1;
            pending_space = false;
        }
        out.push(c);
        count += 1;
    }
    out
}

/// Bidi and zero-width format controls, which `char::is_control` does
/// not cover: a module's message must not reorder or hide the line.
pub fn is_format_control(c: char) -> bool {
    matches!(
        c,
        '\u{061c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}'
    )
}

/// The messages one attempt's check produced, kept so the rejection that
/// ends it does not overwrite them: pam_faillock's "The account is locked
/// due to 3 failed logins." and "(10 minutes left to unlock)" are what the
/// user needs to read, not a generic line. The last two notes are kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttemptNotes {
    notes: [Option<String>; 2],
}

impl AttemptNotes {
    /// A new attempt starts with none.
    pub fn clear(&mut self) {
        self.notes = [None, None];
    }

    /// One more note from the running check (with two kept, the older of the two goes).
    pub fn push(&mut self, note: Note) {
        if note.text.is_empty() {
            return;
        }
        self.notes.swap(0, 1);
        self.notes[1] = Some(note.text);
    }

    /// The notes so far, joined into one line (the message row wraps it).
    pub fn joined(&self) -> Option<String> {
        match (&self.notes[0], &self.notes[1]) {
            (Some(a), Some(b)) => Some(format!("{a} {b}")),
            (None, Some(b)) => Some(b.clone()),
            (Some(a), None) => Some(a.clone()),
            (None, None) => None,
        }
    }

    /// The message to show when the check ended with `rejection`: the
    /// attempt's own notes when it produced any (a module's words beat
    /// `pam_strerror`'s, and beat the screen's generic line), else the
    /// rejection's message, else none (the screen's own line).
    pub fn message_for(&self, rejection: &super::Rejection) -> Option<String> {
        self.joined()
            .or_else(|| (!rejection.message.is_empty()).then(|| rejection.message.clone()))
    }
}
