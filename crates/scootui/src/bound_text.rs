//! One sanitizer for untrusted text on the lock screen and the greeter:
//! PAM's prompts and messages, GECOS names, session names. A pure
//! function, run when the text arrives (never per frame), into a caller's
//! reusable buffer.
//!
//! - C0 controls, DEL, C1 controls and the bidi embeddings, overrides and
//!   isolates (U+202A..=U+202E, U+2066..=U+2069) become spaces, so a
//!   message cannot reorder what is around it or move the cursor;
//! - invisible format characters (U+200B, U+200E, U+200F, U+061C, U+2060
//!   and the tag block U+E0000..=U+E007F) are removed; U+200D (ZWJ) stays;
//! - whitespace runs fold to one space and the ends are trimmed; with
//!   [`Bound::max_lines`] above one, line breaks are kept between at most
//!   that many non-empty lines;
//! - the result is cut at a character boundary to [`Bound::max_bytes`] of
//!   UTF-8 and [`Bound::max_chars`] characters, the ellipsis (`…`, three
//!   bytes, one character) included.
//!
//! The work is bounded however large the input: only its first
//! `budget · 8 + 64` bytes are read (the budget is `max_bytes`, or
//! `max_chars · 4` when smaller). The design lab's twin is
//! `lab/src/scene/auth/text.ts` (`boundText`); both suites read the cases
//! in `lab/tests/fixtures/bound-text.json`. A `&str` cannot hold the lone
//! surrogates the twin also replaces.
//!
//! One text strips nothing: the user picker's login line, which tells two
//! users apart. [`reveal_into`] draws each invisible, format, bidi,
//! control or whitespace character in it, and its own `…`, as a visible
//! `‹U+XXXX›`, so a `…` on that line is always a cut.

#[cfg(test)]
mod tests;

/// How far untrusted text may reach once drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bound {
    /// UTF-8 bytes, the ellipsis included.
    pub max_bytes: usize,
    /// Characters, the ellipsis included; `None` for no limit past the bytes.
    pub max_chars: Option<usize>,
    /// Lines kept (1: everything on one line).
    pub max_lines: usize,
    /// Mark a cut with `…`.
    pub ellipsis: bool,
}

/// A greeter message (one of at most [`GREET_MAX_MESSAGES`]).
pub const GREETER_MESSAGE: Bound = Bound {
    max_bytes: 512,
    max_chars: None,
    max_lines: 1,
    ellipsis: true,
};
/// A name: GECOS, login, session.
pub const NAME: Bound = Bound {
    max_bytes: 128,
    max_chars: None,
    max_lines: 1,
    ellipsis: true,
};
/// The lock screen's message row: two lines and 120 characters, so
/// pam_faillock's lockout text keeps its wait time.
pub const LOCK_MESSAGE: Bound = Bound {
    max_bytes: 480,
    max_chars: Some(120),
    max_lines: 2,
    ellipsis: true,
};
/// PAM's prompt, as the field's placeholder or its label.
pub const PROMPT: Bound = Bound {
    max_bytes: 192,
    max_chars: Some(48),
    max_lines: 1,
    ellipsis: true,
};
/// The greeter shows the newest this many PAM messages.
pub const GREET_MAX_MESSAGES: usize = 4;

const ELLIPSIS: char = '…';

/// Invisible format characters that can hide or reorder text: removed.
/// ZWSP, LRM, RLM, ALM, the word joiner and the tag block; never ZWJ
/// (U+200D), which emoji sequences and Indic scripts need.
fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{61c}' | '\u{2060}' | '\u{e0000}'..='\u{e007f}'
    )
}

fn stripped(c: char) -> bool {
    c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// JavaScript's `\s`: Unicode White_Space plus U+FEFF, so the twins fold alike.
fn space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{2028}' | '\u{2029}' | '\u{85}' | '\u{b}' | '\u{c}'
    )
}

/// `line` cleaned onto the end of `out`: stripped characters and
/// whitespace runs become one space, nothing at either end. Whether it
/// wrote anything.
fn clean_into(line: &str, out: &mut String) -> bool {
    let mut any = false;
    let mut gap = false;
    for c in line.chars() {
        if invisible(c) {
            continue;
        }
        let c = if stripped(c) { ' ' } else { c };
        if space(c) {
            gap = any;
            continue;
        }
        if gap {
            out.push(' ');
            gap = false;
        }
        out.push(c);
        any = true;
    }
    any
}

/// The longest prefix of `text` within `limit` bytes, cut at a character
/// boundary: what bounded work reads of an untrusted string.
pub fn head(text: &str, limit: usize) -> &str {
    if text.len() <= limit {
        return text;
    }
    let mut at = limit;
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    &text[..at]
}

/// `text` bounded by `bound`, written into `out` (cleared first).
pub fn bound_text_into(text: &str, bound: &Bound, out: &mut String) {
    out.clear();
    let max_chars = bound.max_chars.unwrap_or(usize::MAX);
    let budget = bound.max_bytes.min(max_chars.saturating_mul(4));
    // Bounded work: never read more than a generous multiple of the budget.
    let limit = budget.saturating_mul(8).saturating_add(64);
    let head = head(text, limit);
    let mut dropped = head.len() < text.len();
    let max_lines = bound.max_lines.max(1);
    if max_lines == 1 {
        clean_into(head, out);
    } else {
        let mut kept = 0;
        for line in head.split(line_break) {
            let mark = out.len();
            if kept > 0 {
                out.push('\n');
            }
            if !clean_into(line, out) {
                out.truncate(mark);
                continue;
            }
            if kept == max_lines {
                out.truncate(mark);
                dropped = true;
                break;
            }
            kept += 1;
        }
    }
    let chars = out.chars().count();
    if out.len() <= bound.max_bytes && chars <= max_chars && !(dropped && bound.ellipsis) {
        return;
    }
    let (room_bytes, room_chars) = if bound.ellipsis {
        match (bound.max_bytes.checked_sub(3), max_chars.checked_sub(1)) {
            (Some(b), Some(c)) => (b, c),
            _ => {
                out.clear();
                return;
            }
        }
    } else {
        (bound.max_bytes, max_chars)
    };
    let mut cut = 0;
    for (n, (i, c)) in out.char_indices().enumerate() {
        if i + c.len_utf8() > room_bytes || n + 1 > room_chars {
            break;
        }
        cut = i + c.len_utf8();
    }
    out.truncate(cut);
    let trimmed = out.trim_end().len();
    out.truncate(trimmed);
    if bound.ellipsis {
        out.push(ELLIPSIS);
    }
}

/// PAM's prompt as the password field's placeholder or its label, into
/// `out` (cleared first): bounded by [`PROMPT`], then the whitespace and
/// colons at its end dropped, so `"Password: "` is `"Password"`. The
/// lab's `promptLabel`. Run when the prompt arrives, never per frame.
pub fn prompt_label_into(prompt: &str, out: &mut String) {
    bound_text_into(prompt, &PROMPT, out);
    let kept = out.trim_end_matches(|c| space(c) || c == ':').len();
    out.truncate(kept);
}

/// `text` bounded by `bound`, in a new string.
pub fn bound_text(text: &str, bound: &Bound) -> String {
    let mut out = String::new();
    bound_text_into(text, bound, &mut out);
    out
}

/// Unicode's Default_Ignorable_Code_Point (DerivedCoreProperties.txt,
/// Unicode 15.1): what draws nothing in a name, so two names that differ
/// only by these look alike.
fn default_ignorable(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fff8}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// The Hangul fillers and the Braille blank: they draw a blank the width
/// of a letter, so they read as a space.
fn blank(c: char) -> bool {
    matches!(
        c,
        '\u{3164}' | '\u{115f}' | '\u{1160}' | '\u{ffa0}' | '\u{2800}'
    )
}

/// A name folded for comparing two of them (the user picker's duplicate
/// check), never for display: the blanks read as spaces, every
/// default-ignorable code point is removed (ZWJ, ZWNJ, the soft hyphen,
/// CGJ, the variation selectors, the tag block), whitespace runs fold to
/// one space with the ends trimmed, and the case is folded. The lab's
/// `nameKey` (`lab/src/scene/auth/text.ts`); both suites read the cases in
/// `lab/tests/fixtures/name-key.json`. Run once per name when the list
/// arrives, never per frame.
pub fn name_key(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut gap = false;
    for c in name.chars() {
        let c = if blank(c) { ' ' } else { c };
        if default_ignorable(c) {
            continue;
        }
        // JavaScript's `\s`, which leaves NEL (U+0085) alone.
        if space(c) && c != '\u{85}' {
            gap = !out.is_empty();
            continue;
        }
        if gap {
            out.push(' ');
            gap = false;
        }
        out.push(c);
    }
    // The whole string at once, so a final sigma folds as the lab's does.
    out.to_lowercase()
}

/// The format characters (General_Category Cf, Unicode 15.1) that are not
/// default-ignorable: the Arabic and Syriac number signs, the
/// interlinear annotation marks, the Kaithi number signs and the Egyptian
/// hieroglyph format controls. Every other Cf is in [`default_ignorable`].
fn format(c: char) -> bool {
    matches!(
        c,
        '\u{600}'..='\u{605}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{890}'..='\u{891}'
            | '\u{8e2}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}'
    )
}

/// What [`reveal_into`] escapes: every character that draws nothing, draws
/// as a blank, or moves or reorders text. Controls (Cc), format
/// characters (Cf: the bidi controls, ZWSP, ZWJ, the soft hyphen, the tag
/// block...), White_Space (the ASCII space too), the rest of
/// Default_Ignorable_Code_Point (variation selectors, CGJ, the Hangul
/// fillers) and the Braille blank; the escape's own brackets, so a login
/// that spells an escape out never reads as one; and the ellipsis, so a
/// login never reads as a cut one.
pub(crate) fn revealed(c: char) -> bool {
    c.is_control()
        || c.is_whitespace()
        || default_ignorable(c)
        || blank(c)
        || format(c)
        || matches!(c, OPEN | CLOSE | ELLIPSIS)
}

/// One character of a login line onto the end of `out`: itself, or its
/// `‹U+XXXX›` escape when it is [`revealed`].
pub(crate) fn reveal_char(c: char, out: &mut String) {
    use std::fmt::Write;
    if revealed(c) {
        let _ = write!(out, "{OPEN}U+{:04X}{CLOSE}", c as u32);
    } else {
        out.push(c);
    }
}

/// An escape's brackets: the single guillemets, which Inter, DejaVu and
/// Noto all draw (Inter has no U+27E8 and U+27E9 angle brackets).
const OPEN: char = '\u{2039}';
const CLOSE: char = '\u{203a}';

/// A login as the user picker's login line shows it, into `out` (cleared
/// first): every [`revealed`] character drawn as a visible `‹U+XXXX›`
/// (upper-case hex, at least four digits), never stripped, so two logins
/// that differ only by an invisible read differently; a plain ASCII login
/// is itself. Then bounded to `max_bytes` of UTF-8: a cut lands between
/// two whole characters or escapes, never inside one, and ends in `…`
/// (inside the bytes; nothing at all when even that does not fit). Reads
/// only as much of `text` as fits, so a 10 kB login costs no more than a
/// short one. Titles keep [`bound_text`]'s cleaning; this is for the
/// login line alone. The lab's `revealText`
/// (`lab/src/scene/auth/text.ts`); both suites read the cases in
/// `lab/tests/fixtures/reveal.json`. Run when the list arrives, never per
/// frame.
pub fn reveal_into(text: &str, max_bytes: usize, out: &mut String) {
    out.clear();
    let room = max_bytes.checked_sub(ELLIPSIS.len_utf8());
    // The longest prefix so far that leaves room for the ellipsis.
    let mut mark = 0;
    for c in text.chars() {
        reveal_char(c, out);
        if out.len() > max_bytes {
            out.truncate(mark);
            match room {
                Some(_) => out.push(ELLIPSIS),
                None => out.clear(),
            }
            return;
        }
        if room.is_some_and(|r| out.len() <= r) {
            mark = out.len();
        }
    }
}

/// [`reveal_into`] into a new string.
pub fn reveal(text: &str, max_bytes: usize) -> String {
    let mut out = String::new();
    reveal_into(text, max_bytes, &mut out);
    out
}
