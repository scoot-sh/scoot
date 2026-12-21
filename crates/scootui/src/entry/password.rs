//! The password entry: the plain entry's caret and edit keys over a
//! fixed-capacity [`SecretStore`], masked at draw time, with no copy, no
//! IME, no undo, paste only when the caller allows it, and nothing that
//! tells a log more than the on-screen dots do.

use scootbg_mem::wipe;

use super::line::{
    InsertOutcome, KEY_BACKSPACE, KEY_DELETE, KEY_END, KEY_ESCAPE, KEY_HOME, KEY_KP_ENTER,
    KEY_LEFT, KEY_RETURN, KEY_RIGHT, ascii_lower, next_boundary, prev_boundary,
};
use super::secret::{SecretBuf, SecretStore};

/// Whether a [`PasswordEntry`] takes a paste, chosen once at construction.
///
/// [`PastePolicy::Refuse`] is the default: a launcher's `--password` has
/// no reason to. A lock screen or greeter may choose
/// [`PastePolicy::Allow`] so a password manager's paste works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PastePolicy {
    #[default]
    Refuse,
    Allow,
}

/// Why [`PasswordEntry::paste`] took nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteError {
    /// The entry was built with [`PastePolicy::Refuse`].
    Refused,
    /// The entry is disabled ([`PasswordEntry::set_disabled`]).
    Disabled,
    /// The bytes are not UTF-8 (a truncated last character excepted: that
    /// is cut, and the rest lands).
    NotUtf8,
}

/// What one key did to a [`PasswordEntry`] ([`PasswordEntry::key`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyOutcome {
    /// It edited the secret or moved the caret: redraw.
    Handled,
    /// Enter (Return or keypad Enter): the caller sends the secret.
    Submit,
    /// Escape: the caller abandons the attempt (and clears).
    Cancel,
    /// Nothing happened: the caller may route the key elsewhere (Tab to
    /// the focus chain), or drop it.
    Ignored,
}

/// The password entry: the same caret and edit keys as
/// [`Entry`](super::Entry) over a fixed-capacity store, which is never
/// resized, masked at draw time.
///
/// The store is an owned [`SecretBuf`] (heap, or locked and never dumped
/// with the `locked-secret` feature) or a caller's `&mut [u8]`. Either
/// way this widget owns no heap of its own, and every byte it frees is
/// zeroed where it stood: deletes zero the freed tail, and
/// [`PasswordEntry::clear`] and `Drop` wipe the whole store.
///
/// **Drop does not run on a panic in a release build**: the workspace
/// builds with `panic = "abort"`, so the process dies with the bytes in
/// place. What covers that case is the process, not this type: an app that
/// holds a secret sets `PR_SET_DUMPABLE` to 0 at start (no core dump, and
/// no `ptrace` or `/proc/PID/mem` read by another process of the same
/// uid), and the kernel zeroes the freed pages before any other process
/// gets them. scootlaunch's `--password` does; scootgreet and the lock
/// screen must.
///
/// What it refuses, and why:
/// - **Copy** ([`PasswordEntry::copy_text`] is always `None`) and **IME**
///   ([`PasswordEntry::accepts_ime`] is false: a candidate popup would
///   show the text).
/// - **Paste**, unless built with [`PastePolicy::Allow`].
/// - **Undo**: there is no history, so no earlier state of the secret
///   exists anywhere. Ctrl+Z and Ctrl+Shift+Z are ignored keys.
/// - **Control characters**, typed or pasted: a pasted newline never
///   lands and never submits, and a multi-line paste keeps its first line
///   only.
/// - **Word structure**: Ctrl+Left and Ctrl+Right go to the start and end,
///   and Ctrl+W deletes to the start, as GTK's and Qt's password fields
///   do. Moving by word would show where the spaces are.
/// - **Length beyond the dots**: the paint shows one mask per character,
///   and nothing public tells more. No byte length, no byte caret, and a
///   `Debug` that prints only whether the entry is empty.
pub struct PasswordEntry<S: SecretStore = SecretBuf> {
    store: S,
    len: usize,
    caret: usize,
    selected_all: bool,
    paste: PastePolicy,
    disabled: bool,
}

// A derived `Debug` would print the store, secret included, and the
// length, which the dots show but a log must not.
impl<S: SecretStore> core::fmt::Debug for PasswordEntry<S> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PasswordEntry")
            .field("empty", &self.is_empty())
            .field("paste", &self.paste)
            .field("disabled", &self.disabled)
            .finish_non_exhaustive()
    }
}

impl<S: SecretStore> PasswordEntry<S> {
    /// Empty, typing into `store` (at most its capacity, never beyond),
    /// refusing paste. A zero-capacity store is a valid, always-full entry.
    pub fn new(store: S) -> Self {
        Self::with_paste(store, PastePolicy::Refuse)
    }

    /// As [`PasswordEntry::new`], with the caller's paste policy.
    pub fn with_paste(mut store: S, paste: PastePolicy) -> Self {
        // The store may arrive holding anything (a reused buffer); the
        // entry starts empty, so nothing earlier may linger past `len`.
        wipe(store.bytes_mut());
        Self {
            store,
            len: 0,
            caret: 0,
            selected_all: false,
            paste,
            disabled: false,
        }
    }

    /// The secret, for the scope of the borrow. The caller builds the
    /// auth frame from these bytes and clears right after; nothing here
    /// copies them elsewhere. Never log or display them, nor their length.
    pub fn secret_bytes(&self) -> &[u8] {
        self.store.bytes().get(..self.len).unwrap_or(&[])
    }

    /// The whole store, used and unused: the seam a test reads to prove
    /// zeroization.
    #[cfg(test)]
    pub(crate) fn backing_bytes(&self) -> &[u8] {
        self.store.bytes()
    }

    /// The secret as text (valid UTF-8: only `&str` enters and cuts keep
    /// boundaries). For caret motion and the mask count only.
    fn secret(&self) -> &str {
        str::from_utf8(self.secret_bytes()).unwrap_or("")
    }

    /// Whether anything is typed: the one thing about the contents a
    /// caller may log or send.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The store's capacity in bytes, fixed for life (the caller's own
    /// choice, not the secret's length).
    pub fn cap(&self) -> usize {
        self.store.bytes().len()
    }

    /// Characters held: what the mask draws, and all a screen reader is
    /// told of the secret (as GTK's password entry tells it). Never log it.
    pub fn char_len(&self) -> usize {
        self.secret().chars().count()
    }

    /// Characters before the caret: where the paint puts the caret bar
    /// over the mask. The caret moves in characters, never bytes.
    pub fn caret_chars(&self) -> usize {
        self.secret()
            .get(..self.caret.min(self.len))
            .unwrap_or("")
            .chars()
            .count()
    }

    /// The caret as a byte index (tests only: a byte offset would tell a
    /// log more than the dots).
    #[cfg(test)]
    pub(crate) fn caret(&self) -> usize {
        self.caret
    }

    /// Bytes held (tests only, as [`PasswordEntry::caret`]).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub fn selected_all(&self) -> bool {
        self.selected_all
    }

    pub fn paste_policy(&self) -> PastePolicy {
        self.paste
    }

    /// Disabled, the entry ignores every edit, paste and Enter (an auth
    /// request is in flight, or a lockout): only Escape still reports
    /// [`KeyOutcome::Cancel`]. The contents stay as they are.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Insert `s` at the caret, replacing the selection first. Control
    /// characters are dropped; the rest is cut at the last character
    /// boundary that fits. Nothing lands while disabled.
    pub fn insert_text(&mut self, s: &str) -> InsertOutcome {
        if self.disabled {
            return InsertOutcome::Full;
        }
        self.insert_printable(s)
    }

    /// Paste `bytes` (the clipboard's, read by the caller into its own
    /// buffer, which the caller wipes: this entry never sees it again).
    /// They go straight into the store: validated as UTF-8 (a last
    /// character cut short by the caller's read is dropped, anything else
    /// invalid refuses the whole paste), **only the first line kept** (a
    /// password manager may paste the password, a newline, then notes;
    /// the newline never submits), other control characters stripped, cut
    /// at a character boundary at capacity. [`InsertOutcome::Partial`]
    /// when anything was dropped other than the one line break ending the
    /// first line. Refused unless built with [`PastePolicy::Allow`].
    pub fn paste(&mut self, bytes: &[u8]) -> Result<InsertOutcome, PasteError> {
        if self.disabled {
            return Err(PasteError::Disabled);
        }
        if self.paste == PastePolicy::Refuse {
            return Err(PasteError::Refused);
        }
        let (text, cut) = match str::from_utf8(bytes) {
            Ok(text) => (text, false),
            Err(error) if error.error_len().is_none() => {
                let valid = bytes.get(..error.valid_up_to()).unwrap_or(&[]);
                (str::from_utf8(valid).unwrap_or(""), true)
            }
            Err(_) => return Err(PasteError::NotUtf8),
        };
        // The first line: up to the first line break (`\n`, `\r`, the
        // `\r\n` pair, NEL U+0085, or Unicode's LINE and PARAGRAPH
        // SEPARATOR, U+2028 and U+2029). Anything after one line break is the rest of a
        // multi-line clipboard, never part of the password.
        let (line, rest) = match text.find(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']) {
            Some(at) => text.split_at(at),
            None => (text, ""),
        };
        let rest = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']))
            .unwrap_or(rest);
        let dropped = cut || !rest.is_empty();
        Ok(match self.insert_printable(line) {
            InsertOutcome::Inserted if dropped => InsertOutcome::Partial,
            outcome => outcome,
        })
    }

    /// Refused, always: a password is never copied anywhere.
    pub fn copy_text(&self) -> Option<&str> {
        None
    }

    /// Refused, always: an IME candidate popup would show the secret.
    pub fn accepts_ime(&self) -> bool {
        false
    }

    /// One decoded key, with what it means for the caller: Enter submits,
    /// Escape cancels, edit and caret keys are [`KeyOutcome::Handled`],
    /// anything else (Tab, Ctrl+Z, a key with no text) is
    /// [`KeyOutcome::Ignored`]. While disabled, only Escape is not
    /// ignored. `ctrl` and `text` are as for [`PasswordEntry::apply_key`].
    pub fn key(&mut self, keysym: u32, ctrl: bool, text: &str) -> KeyOutcome {
        match keysym {
            KEY_ESCAPE => KeyOutcome::Cancel,
            _ if self.disabled => KeyOutcome::Ignored,
            KEY_RETURN | KEY_KP_ENTER => KeyOutcome::Submit,
            _ if self.apply_key(keysym, ctrl, text) => KeyOutcome::Handled,
            _ => KeyOutcome::Ignored,
        }
    }

    /// The same key table as [`Entry::apply_key`](super::Entry::apply_key):
    /// caret and edit keys act, printable text inserts (control
    /// characters never land). True when the key did anything. Enter and
    /// Escape are not edits and return false; [`PasswordEntry::key`] maps
    /// them. Always false while disabled.
    pub fn apply_key(&mut self, keysym: u32, ctrl: bool, text: &str) -> bool {
        if self.disabled {
            return false;
        }
        if ctrl {
            // No word moves over a password: they would stop at spaces and
            // so show where the words are. Ctrl+Left/Right go to the ends,
            // and Ctrl+W kills to the start (GTK's and Qt's password fields
            // do the same).
            match keysym {
                KEY_LEFT => {
                    self.move_home();
                    return true;
                }
                KEY_RIGHT => {
                    self.move_end();
                    return true;
                }
                _ => {}
            }
            let lower = ascii_lower(keysym);
            if lower == u32::from(b'w') || keysym == 0x17 {
                self.delete_to_start();
                return true;
            }
            if lower == u32::from(b'u') || keysym == 0x15 {
                self.delete_to_start();
                return true;
            }
            if lower == u32::from(b'a') || keysym == 0x01 {
                self.select_all();
                return true;
            }
            // Ctrl+Z, Ctrl+Shift+Z, Ctrl+Y and every other chord: there is
            // no undo and no history to restore from.
            return false;
        }
        match keysym {
            KEY_BACKSPACE => self.backspace(),
            KEY_DELETE => self.delete(),
            KEY_LEFT => self.move_left(),
            KEY_RIGHT => self.move_right(),
            KEY_HOME => self.move_home(),
            KEY_END => self.move_end(),
            _ => {
                if !text.chars().any(|c| !c.is_control()) {
                    return false;
                }
                self.insert_printable(text);
            }
        }
        true
    }

    pub fn move_left(&mut self) {
        self.selected_all = false;
        self.caret = prev_boundary(self.secret(), self.caret);
    }

    pub fn move_right(&mut self) {
        self.selected_all = false;
        self.caret = next_boundary(self.secret(), self.caret);
    }

    pub fn move_home(&mut self) {
        self.selected_all = false;
        self.caret = 0;
    }

    pub fn move_end(&mut self) {
        self.selected_all = false;
        self.caret = self.len;
    }

    pub fn backspace(&mut self) {
        if self.clear_selected() {
            return;
        }
        let prev = prev_boundary(self.secret(), self.caret);
        if prev < self.caret {
            self.remove_range(prev..self.caret);
            self.caret = prev;
        }
    }

    pub fn delete(&mut self) {
        if self.clear_selected() {
            return;
        }
        let next = next_boundary(self.secret(), self.caret);
        if next > self.caret {
            self.remove_range(self.caret..next);
        }
    }

    pub fn delete_to_start(&mut self) {
        if self.clear_selected() {
            return;
        }
        if self.caret > 0 {
            self.remove_range(0..self.caret);
            self.caret = 0;
        }
    }

    pub fn select_all(&mut self) {
        self.selected_all = self.len > 0;
    }

    /// Zero the whole store (volatile stores) and empty the entry. Works
    /// while disabled: a failed attempt clears before re-enabling.
    pub fn clear(&mut self) {
        wipe(self.store.bytes_mut());
        self.len = 0;
        self.caret = 0;
        self.selected_all = false;
    }

    /// Insert the non-control runs of `s` in order, replacing the
    /// selection with the first. `Full` when nothing landed.
    fn insert_printable(&mut self, s: &str) -> InsertOutcome {
        let mut outcome = InsertOutcome::Full;
        for run in s.split(char::is_control).filter(|run| !run.is_empty()) {
            match self.insert_run(run) {
                InsertOutcome::Inserted => outcome = InsertOutcome::Inserted,
                InsertOutcome::Partial => return InsertOutcome::Partial,
                InsertOutcome::Full => {
                    return if outcome == InsertOutcome::Inserted {
                        InsertOutcome::Partial
                    } else {
                        InsertOutcome::Full
                    };
                }
            }
        }
        outcome
    }

    /// Insert `s` (no control characters) at the caret, replacing the
    /// selection first, cut at the last boundary that fits the store.
    fn insert_run(&mut self, s: &str) -> InsertOutcome {
        if self.selected_all {
            self.zero_used();
            self.selected_all = false;
        }
        let cap = self.store.bytes().len();
        let room = cap.saturating_sub(self.len);
        let mut take = room.min(s.len());
        while take > 0 && !s.is_char_boundary(take) {
            take -= 1;
        }
        if take == 0 {
            return InsertOutcome::Full;
        }
        let Some(bytes) = s.as_bytes().get(..take) else {
            return InsertOutcome::Full;
        };
        // Shift the tail right inside the store, then copy in: no heap,
        // only the store's bytes moving inside themselves. (`caret <= len`,
        // and `len + take <= cap` by the `room` cut, so the window exists.)
        let tail = self.len.saturating_sub(self.caret);
        let Some(slot) = self.store.bytes_mut().get_mut(self.caret..self.len + take) else {
            return InsertOutcome::Full;
        };
        slot.copy_within(..tail, take);
        slot[..take].copy_from_slice(bytes);
        self.len += take;
        self.caret += take;
        if take < s.len() {
            InsertOutcome::Partial
        } else {
            InsertOutcome::Inserted
        }
    }

    fn clear_selected(&mut self) -> bool {
        if self.selected_all {
            self.zero_used();
            self.selected_all = false;
            true
        } else {
            false
        }
    }

    /// Remove `range` (a char-aligned span inside the secret), shifting
    /// the tail left and zeroing the freed tail: no trace of the deleted
    /// bytes stays past `len`.
    fn remove_range(&mut self, range: core::ops::Range<usize>) {
        let end = range.end.min(self.len);
        let start = range.start.min(end);
        let tail = self.len.saturating_sub(end);
        let old_len = self.len;
        let Some(window) = self.store.bytes_mut().get_mut(start..old_len) else {
            return;
        };
        window.copy_within(end - start.., 0);
        let kept = tail;
        if let Some(freed) = window.get_mut(kept..) {
            wipe(freed);
        }
        self.len = start + tail;
    }

    /// Zero the used prefix (selection replaced, whole line killed): the
    /// bytes stop existing here, not at the next clear.
    fn zero_used(&mut self) {
        let len = self.len;
        if let Some(used) = self.store.bytes_mut().get_mut(..len) {
            wipe(used);
        }
        self.len = 0;
        self.caret = 0;
    }
}

impl<S: SecretStore> Drop for PasswordEntry<S> {
    /// Zero the whole store: dropping without clearing (an early return,
    /// or unwinding in a test or debug build) leaves nothing either. A
    /// release build aborts on panic and skips this; see the type's docs
    /// for what covers that.
    fn drop(&mut self) {
        wipe(self.store.bytes_mut());
    }
}
