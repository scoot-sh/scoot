//! The password entry and its secret store: editing, the wipes, the
//! refusals (copy, IME, undo, paste by policy), the length a log may not
//! learn, hostile input and the allocation-free keystroke.

use scootbg_mem::count_allocations;

use super::line::{
    InsertOutcome, KEY_BACKSPACE, KEY_DELETE, KEY_END, KEY_ESCAPE, KEY_HOME, KEY_KP_ENTER,
    KEY_LEFT, KEY_RETURN, KEY_RIGHT, KEY_TAB,
};
use super::password::{KeyOutcome, PasswordEntry, PasteError, PastePolicy};
use super::secret::{MAX_SECRET_BYTES, SecretBuf, SecretStorage};

#[test]
fn password_writes_into_the_caller_slice_and_never_past_it() {
    let mut backing = [0u8; 16];
    let mut password = PasswordEntry::new(&mut backing[..]);
    assert_eq!(password.cap(), 16);
    assert_eq!(password.insert_text("s3cret"), InsertOutcome::Inserted);
    assert_eq!(password.len(), 6);
    assert_eq!(password.secret_bytes(), b"s3cret");
    assert_eq!(password.char_len(), 6);
    // Past the slice: a prefix lands, cut whole.
    let big: String = "y".repeat(100);
    assert_eq!(password.insert_text(&big), InsertOutcome::Partial);
    assert_eq!(password.len(), 16);
    assert_eq!(password.insert_text("z"), InsertOutcome::Full);
    // The slice itself was never resized: its length is the caller's.
    assert_eq!(password.cap(), 16);
    // Caret edits inside the slice.
    password.move_home();
    password.move_right();
    password.backspace();
    assert_eq!(password.secret_bytes(), &b"3cretyyyyyyyyyy"[..]);
}

#[test]
fn password_clears_to_zeros_and_drops_to_zeros() {
    let mut backing = [0xA5u8; 64];
    {
        let mut password = PasswordEntry::new(&mut backing[..]);
        assert_eq!(
            password.insert_text("hunter2 hunter2"),
            InsertOutcome::Inserted
        );
        password.move_left();
        password.backspace();
        password.clear();
        // The whole slice reads zeros after clear, not just the used
        // prefix: no length oracle in the freed tail.
        assert!(password.backing_bytes().iter().all(|b| *b == 0));
        assert_eq!(password.insert_text("again"), InsertOutcome::Inserted);
    }
    // Dropped without clearing (an early return past the login
    // screen): the slice still reads zeros.
    assert!(backing.iter().all(|b| *b == 0));
}

#[test]
fn password_deletes_zero_what_they_free() {
    let mut backing = [0u8; 32];
    let mut password = PasswordEntry::new(&mut backing[..]);
    assert_eq!(password.insert_text("abcdefgh"), InsertOutcome::Inserted);
    password.move_home();
    password.move_right();
    password.move_right();
    password.delete();
    assert_eq!(password.secret_bytes(), b"abdefgh");
    // The freed tail byte is zeroed, not left holding 'h'.
    assert_eq!(password.backing_bytes()[7], 0);
    // Replacing the selection zeroes the old secret at once.
    password.select_all();
    assert_eq!(password.insert_text("xy"), InsertOutcome::Inserted);
    assert_eq!(password.secret_bytes(), b"xy");
    assert!(password.backing_bytes()[2..].iter().all(|b| *b == 0));
}

#[test]
fn password_refuses_copy_paste_and_ime_by_default() {
    let mut backing = [0u8; 32];
    let mut password = PasswordEntry::new(&mut backing[..]);
    assert_eq!(password.insert_text("secret"), InsertOutcome::Inserted);
    password.select_all();
    // Even selected, nothing copies out.
    assert_eq!(password.copy_text(), None);
    assert!(!password.accepts_ime());
    // Paste is refused unless the caller chose to allow it.
    assert_eq!(password.paste_policy(), PastePolicy::Refuse);
    assert_eq!(password.paste(b"more"), Err(PasteError::Refused));
    assert_eq!(password.secret_bytes(), b"secret");
}

#[test]
fn password_debug_does_not_print_the_secret() {
    let mut backing = [0u8; 32];
    let mut password = PasswordEntry::new(&mut backing[..]);
    assert_eq!(password.insert_text("hunter2"), InsertOutcome::Inserted);
    let shown = format!("{password:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    // The derived impl printed the bytes as decimals: 104, 117, 110...
    assert!(!shown.contains("104"), "{shown}");
    // Nor the length (7 bytes, 7 characters): only whether it is empty.
    assert!(!shown.contains('7'), "{shown}");
    assert!(shown.contains("empty: false"), "{shown}");
}

#[test]
fn password_edits_multibyte_and_keys_like_the_entry() {
    let mut backing = [0u8; 64];
    let mut password = PasswordEntry::new(&mut backing[..]);
    assert_eq!(
        password.insert_text("caf\u{e9} ok"),
        InsertOutcome::Inserted
    );
    password.move_home();
    password.move_right();
    password.move_right();
    password.move_right();
    password.move_right();
    assert_eq!(password.caret(), 5, "four characters, five bytes");
    password.delete();
    assert_eq!(password.secret_bytes(), "caf\u{e9}ok".as_bytes());
    assert!(password.apply_key(u32::from(b'a'), true, ""));
    assert!(password.selected_all());
    // A zero-length slice is valid and always full.
    let mut empty: [u8; 0] = [];
    let mut password = PasswordEntry::new(&mut empty[..]);
    assert_eq!(password.insert_text("x"), InsertOutcome::Full);
}

#[test]
fn password_keystrokes_allocate_nothing() {
    let mut backing = [0u8; 256];
    let mut password = PasswordEntry::new(&mut backing[..]);
    assert_eq!(password.insert_text("warm"), InsertOutcome::Inserted);
    password.clear();
    let (_, allocs) = count_allocations(|| {
        for word in ["one", "two", "three"] {
            password.insert_text(word);
            password.move_left();
            password.backspace();
            password.delete_to_start();
            password.select_all();
            password.clear();
        }
    });
    assert_eq!(allocs, 0, "the password path owns no heap at all");
}

// ---- SecretBuf ----

#[test]
fn a_secret_buf_is_fixed_zeroed_and_clamped() {
    let buf = SecretBuf::new(64);
    assert_eq!(buf.capacity(), 64);
    assert!(buf.as_bytes().iter().all(|b| *b == 0));
    assert!(!buf.is_locked(), "the heap is never locked");
    assert_eq!(
        SecretBuf::new(MAX_SECRET_BYTES + 1000).capacity(),
        MAX_SECRET_BYTES
    );
    assert_eq!(SecretBuf::new(0).capacity(), 0);
}

#[test]
fn a_secret_buf_clears_to_zeros_and_stays_usable() {
    let mut buf = SecretBuf::new(32);
    buf.as_mut_bytes()[..7].copy_from_slice(b"hunter2");
    buf.clear();
    assert!(buf.as_bytes().iter().all(|b| *b == 0));
    buf.as_mut_bytes()[0] = b'x';
    assert_eq!(buf.as_bytes()[0], b'x');
    assert_eq!(buf.capacity(), 32);
}

#[test]
fn a_secret_buf_debug_prints_neither_bytes_nor_length() {
    let mut buf = SecretBuf::new(32);
    buf.as_mut_bytes()[..7].copy_from_slice(b"hunter2");
    let shown = format!("{buf:?}");
    assert!(!shown.contains("hunter"), "{shown}");
    assert!(!shown.contains("104"), "{shown}");
    assert!(!shown.contains("32"), "{shown}");
    assert!(!shown.contains('7'), "{shown}");
    assert_eq!(
        shown,
        "SecretBuf { protection: SecretProtection { storage: Heap, locked: false, \
         dont_dump: false, wipe_on_fork: false }, .. }"
    );
}

#[cfg(feature = "locked-secret")]
#[test]
fn a_locked_secret_buf_is_locked_where_the_kernel_allows() {
    // This process may lock a page (root's CAP_IPC_LOCK, or the default
    // 8 MiB RLIMIT_MEMLOCK); scootbg-mem's own tests cover the refusal.
    let mut buf = SecretBuf::locked(1024);
    assert!(buf.is_locked());
    assert_eq!(buf.capacity(), 1024);
    let protection = buf.protection();
    assert_eq!(protection.storage, SecretStorage::Region);
    assert!(protection.is_complete(), "{protection:?}");
    assert!(!format!("{buf:?}").contains("1024"));
    let mut entry = PasswordEntry::new(SecretBuf::locked(64));
    assert_eq!(entry.insert_text("s3cret"), InsertOutcome::Inserted);
    assert_eq!(entry.secret_bytes(), b"s3cret");
    entry.clear();
    assert!(entry.backing_bytes().iter().all(|b| *b == 0));
    buf.as_mut_bytes()[1023] = 1;
    buf.clear();
    assert!(buf.as_bytes().iter().all(|b| *b == 0));
    assert_eq!(
        SecretBuf::locked(MAX_SECRET_BYTES + 1).capacity(),
        MAX_SECRET_BYTES
    );
}

// ---- The entry over an owned buffer ----

#[test]
fn an_entry_owns_its_secret_buf_and_clear_zeroes_it() {
    let mut entry = PasswordEntry::new(SecretBuf::new(32));
    for c in "pa55 word".chars() {
        let mut tmp = [0u8; 4];
        assert_eq!(
            entry.key(u32::from(c), false, c.encode_utf8(&mut tmp)),
            KeyOutcome::Handled
        );
    }
    assert_eq!(entry.secret_bytes(), b"pa55 word");
    assert_eq!(entry.key(KEY_RETURN, false, "\r"), KeyOutcome::Submit);
    // Submit leaves the contents for the caller to read, then clear.
    assert_eq!(entry.secret_bytes(), b"pa55 word");
    entry.clear();
    assert!(entry.is_empty());
    assert!(entry.backing_bytes().iter().all(|b| *b == 0));
}

#[test]
fn a_reused_store_starts_wiped() {
    let mut backing = [0xA5u8; 16];
    let entry = PasswordEntry::new(&mut backing[..]);
    assert!(entry.backing_bytes().iter().all(|b| *b == 0));
}

// ---- Keys: submit, cancel, disabled ----

#[test]
fn enter_submits_escape_cancels_and_the_rest_is_routed() {
    let mut entry = PasswordEntry::new(SecretBuf::new(32));
    assert_eq!(entry.key(KEY_RETURN, false, ""), KeyOutcome::Submit);
    assert_eq!(entry.key(KEY_KP_ENTER, false, ""), KeyOutcome::Submit);
    assert_eq!(entry.key(KEY_ESCAPE, false, ""), KeyOutcome::Cancel);
    assert_eq!(entry.key(KEY_TAB, false, "\t"), KeyOutcome::Ignored);
    assert_eq!(entry.key(u32::from(b'x'), false, "x"), KeyOutcome::Handled);
    assert_eq!(entry.key(KEY_LEFT, false, ""), KeyOutcome::Handled);
    // A key with no text (a bare modifier) does nothing.
    assert_eq!(entry.key(0xffe1, false, ""), KeyOutcome::Ignored);
    assert_eq!(entry.secret_bytes(), b"x");
}

#[test]
fn disabled_ignores_every_edit_but_escape_and_clear() {
    let mut entry = PasswordEntry::with_paste(SecretBuf::new(32), PastePolicy::Allow);
    assert_eq!(entry.insert_text("abc"), InsertOutcome::Inserted);
    entry.set_disabled(true);
    assert!(entry.is_disabled());
    for (keysym, ctrl, text) in [
        (u32::from(b'x'), false, "x"),
        (KEY_BACKSPACE, false, ""),
        (KEY_DELETE, false, ""),
        (KEY_HOME, false, ""),
        (u32::from(b'u'), true, ""),
        (u32::from(b'a'), true, ""),
        (KEY_RETURN, false, "\r"),
        (KEY_KP_ENTER, false, ""),
    ] {
        assert_eq!(entry.key(keysym, ctrl, text), KeyOutcome::Ignored);
        assert!(!entry.apply_key(keysym, ctrl, text));
    }
    assert_eq!(entry.insert_text("y"), InsertOutcome::Full);
    assert_eq!(entry.paste(b"y"), Err(PasteError::Disabled));
    assert_eq!(entry.secret_bytes(), b"abc");
    assert!(!entry.selected_all());
    assert_eq!(entry.key(KEY_ESCAPE, false, ""), KeyOutcome::Cancel);
    // A failed attempt clears while still disabled, then re-enables.
    entry.clear();
    assert!(entry.backing_bytes().iter().all(|b| *b == 0));
    entry.set_disabled(false);
    assert_eq!(entry.key(u32::from(b'z'), false, "z"), KeyOutcome::Handled);
    assert_eq!(entry.secret_bytes(), b"z");
}

// ---- No undo ----

#[test]
fn there_is_no_undo_or_redo() {
    let mut entry = PasswordEntry::new(SecretBuf::new(64));
    assert_eq!(entry.insert_text("first"), InsertOutcome::Inserted);
    entry.select_all();
    assert_eq!(entry.insert_text("second"), InsertOutcome::Inserted);
    entry.backspace();
    // Ctrl+Z, Ctrl+Shift+Z (the shifted keysym), Ctrl+Y, and the control
    // character spelling of Ctrl+Z: nothing restores anything.
    for (keysym, text) in [
        (u32::from(b'z'), ""),
        (u32::from(b'Z'), ""),
        (u32::from(b'y'), ""),
        (u32::from(b'Y'), ""),
        (0x1a, "\u{1a}"),
    ] {
        assert!(!entry.apply_key(keysym, true, text));
        assert_eq!(entry.key(keysym, true, text), KeyOutcome::Ignored);
        assert_eq!(entry.secret_bytes(), b"secon");
    }
    // Without Ctrl, the control character is not text either.
    assert_eq!(entry.key(0x1a, false, "\u{1a}"), KeyOutcome::Ignored);
    assert_eq!(entry.secret_bytes(), b"secon");
    // And "first" exists nowhere in the store: no history to undo from.
    assert!(!entry.backing_bytes().windows(5).any(|w| w == b"first"));
    assert!(entry.backing_bytes()[5..].iter().all(|b| *b == 0));
}

// ---- Paste ----

#[test]
fn an_allowed_paste_lands_without_its_newline_and_never_submits() {
    let mut entry = PasswordEntry::with_paste(SecretBuf::new(64), PastePolicy::Allow);
    assert_eq!(entry.paste_policy(), PastePolicy::Allow);
    assert_eq!(entry.paste(b"correct horse\n"), Ok(InsertOutcome::Inserted));
    assert_eq!(entry.secret_bytes(), b"correct horse");
    // Paste returns an insertion, never a submit; the next key decides.
    assert_eq!(entry.paste(b"\r\n"), Ok(InsertOutcome::Full));
    assert_eq!(entry.secret_bytes(), b"correct horse");
    // Control characters anywhere are stripped, runs kept in order.
    entry.clear();
    assert_eq!(
        entry.paste(b"a\tb\x1b[31mc\x00d\x7fe"),
        Ok(InsertOutcome::Inserted)
    );
    assert_eq!(entry.secret_bytes(), b"ab[31mcde");
    // A paste replaces the selection, as typing does.
    entry.select_all();
    assert_eq!(
        entry.paste("n\u{e9}w".as_bytes()),
        Ok(InsertOutcome::Inserted)
    );
    assert_eq!(entry.secret_bytes(), "n\u{e9}w".as_bytes());
    assert!(entry.backing_bytes()[4..].iter().all(|b| *b == 0));
}

#[test]
fn a_paste_that_is_not_utf8_lands_nothing() {
    let mut entry = PasswordEntry::with_paste(SecretBuf::new(64), PastePolicy::Allow);
    assert_eq!(entry.insert_text("keep"), InsertOutcome::Inserted);
    assert_eq!(entry.paste(b"ab\xffcd"), Err(PasteError::NotUtf8));
    assert_eq!(entry.paste(b"\xc3\x28"), Err(PasteError::NotUtf8));
    assert_eq!(entry.secret_bytes(), b"keep");
    // A last character cut short (the caller's read ended mid-character)
    // drops only that character.
    assert_eq!(entry.paste(b"x\xe2\x82"), Ok(InsertOutcome::Partial));
    assert_eq!(entry.secret_bytes(), b"keepx");
}

#[test]
fn a_paste_past_capacity_is_cut_at_a_character_boundary() {
    let mut entry = PasswordEntry::with_paste(SecretBuf::new(5), PastePolicy::Allow);
    // "aé€": 1 + 2 + 3 bytes; 5 fit "aé" and not half the euro.
    assert_eq!(
        entry.paste("a\u{e9}\u{20ac}".as_bytes()),
        Ok(InsertOutcome::Partial)
    );
    assert_eq!(entry.secret_bytes(), "a\u{e9}".as_bytes());
    assert_eq!(entry.paste(b"zz"), Ok(InsertOutcome::Inserted));
    assert_eq!(entry.secret_bytes(), "a\u{e9}zz".as_bytes());
    assert_eq!(entry.paste(b"z"), Ok(InsertOutcome::Full));
    // A run cut short after a control character still says Partial.
    let mut entry = PasswordEntry::with_paste(SecretBuf::new(3), PastePolicy::Allow);
    assert_eq!(entry.paste(b"a\tbcd"), Ok(InsertOutcome::Partial));
    assert_eq!(entry.secret_bytes(), b"abc");
}

// ---- Length ----

#[test]
fn nothing_public_tells_the_length_beyond_empty() {
    let mut short = PasswordEntry::new(SecretBuf::new(64));
    let mut long = PasswordEntry::new(SecretBuf::new(64));
    short.insert_text("a");
    long.insert_text("\u{1f512}\u{1f512}\u{1f512}correct horse battery");
    // Two very different secrets print the same.
    assert_eq!(format!("{short:?}"), format!("{long:?}"));
    let empty = PasswordEntry::new(SecretBuf::new(64));
    assert_ne!(format!("{short:?}"), format!("{empty:?}"));
    assert!(format!("{empty:?}").contains("empty: true"));
}

#[test]
fn the_caret_moves_by_character_over_the_mask() {
    let mut entry = PasswordEntry::new(SecretBuf::new(64));
    entry.insert_text("a\u{1f512}\u{e9}b");
    assert_eq!(entry.char_len(), 4);
    assert_eq!(entry.caret_chars(), 4);
    entry.move_left();
    assert_eq!(entry.caret_chars(), 3);
    entry.move_left();
    assert_eq!(entry.caret_chars(), 2);
    assert_eq!(entry.caret(), 5);
    entry.move_left();
    assert_eq!(entry.caret_chars(), 1);
    assert_eq!(entry.caret(), 1);
    entry.backspace();
    assert_eq!(entry.secret_bytes(), "\u{1f512}\u{e9}b".as_bytes());
    assert_eq!(entry.caret_chars(), 0);
}

// ---- Hostile input ----

/// xorshift64*: deterministic, so a failure reproduces from the seed.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// A character weighted toward the awkward: controls, 2-, 3- and
    /// 4-byte scalars, and plain ASCII.
    fn char(&mut self) -> char {
        let raw = match self.below(6) {
            0 => self.below(0x20) as u32,
            1 => 0x20 + self.below(0x5f) as u32,
            2 => 0x80 + self.below(0x780) as u32,
            3 => 0x800 + self.below(0xf800) as u32,
            4 => 0x1_0000 + self.below(0x10_0000) as u32,
            _ => 0x7f + self.below(0x21) as u32,
        };
        char::from_u32(raw).unwrap_or('\u{fffd}')
    }
}

const KEYS: [u32; 12] = [
    KEY_BACKSPACE,
    KEY_DELETE,
    KEY_LEFT,
    KEY_RIGHT,
    KEY_HOME,
    KEY_END,
    KEY_RETURN,
    KEY_ESCAPE,
    KEY_TAB,
    0x17, // Ctrl+W as a control character
    b'u' as u32,
    b'a' as u32,
];

/// The invariants every operation keeps: inside the store, on a character
/// boundary, valid UTF-8, and every byte past the secret zero.
fn check<S: super::SecretStore>(entry: &PasswordEntry<S>, seed: u64, step: usize) {
    let cap = entry.cap();
    let len = entry.len();
    let at = format!("seed {seed:#x} step {step}");
    assert!(len <= cap, "{at}: len {len} > cap {cap}");
    assert!(entry.caret() <= len, "{at}: caret past the end");
    let secret = std::str::from_utf8(entry.secret_bytes()).expect("UTF-8 always");
    assert!(secret.is_char_boundary(entry.caret()), "{at}: caret splits");
    assert!(
        !secret.chars().any(char::is_control),
        "{at}: control landed"
    );
    assert!(
        entry.backing_bytes()[len..].iter().all(|b| *b == 0),
        "{at}: bytes past the secret are not zero"
    );
}

fn fuzz_one(seed: u64, cap: usize, steps: usize) {
    let mut rng = Rng(seed | 1);
    let mut backing = vec![0xA5u8; cap];
    {
        let policy = if rng.below(2) == 0 {
            PastePolicy::Allow
        } else {
            PastePolicy::Refuse
        };
        let mut entry = PasswordEntry::with_paste(&mut backing[..], policy);
        let mut text = String::new();
        let mut paste = Vec::new();
        for step in 0..steps {
            text.clear();
            for _ in 0..rng.below(4) {
                text.push(rng.char());
            }
            match rng.below(10) {
                0..=4 => {
                    let keysym = if rng.below(3) == 0 {
                        KEYS[rng.below(KEYS.len() as u64) as usize]
                    } else {
                        rng.next() as u32
                    };
                    let ctrl = rng.below(5) == 0;
                    entry.key(keysym, ctrl, &text);
                }
                5 => {
                    entry.insert_text(&text);
                }
                6 => {
                    paste.clear();
                    for _ in 0..rng.below(2 * cap as u64 + 8) {
                        if rng.below(4) == 0 {
                            paste.push(rng.next() as u8);
                        } else {
                            let mut tmp = [0u8; 4];
                            paste.extend_from_slice(rng.char().encode_utf8(&mut tmp).as_bytes());
                        }
                    }
                    let _ = entry.paste(&paste);
                }
                7 => entry.select_all(),
                8 => entry.set_disabled(rng.below(4) == 0),
                _ => {
                    if rng.below(8) == 0 {
                        entry.clear();
                        assert!(entry.backing_bytes().iter().all(|b| *b == 0));
                    }
                }
            }
            check(&entry, seed, step);
        }
    }
    // Dropped mid-state: the caller's memory reads zeros.
    assert!(
        backing.iter().all(|b| *b == 0),
        "seed {seed:#x}: drop left bytes"
    );
}

#[test]
fn hostile_keys_text_and_pastes_never_break_the_invariants() {
    let mut seeds = Rng(0x5eed_5eed_5eed_5eed);
    for cap in [0, 1, 2, 3, 4, 5, 7, 16, 64, 1024] {
        for _ in 0..40 {
            fuzz_one(seeds.next(), cap, 400);
        }
    }
}

#[test]
fn a_zero_capacity_entry_takes_everything_without_a_panic() {
    let mut entry = PasswordEntry::with_paste(SecretBuf::new(0), PastePolicy::Allow);
    assert_eq!(entry.insert_text("x"), InsertOutcome::Full);
    assert_eq!(entry.paste("\u{1f512}".as_bytes()), Ok(InsertOutcome::Full));
    for keysym in KEYS {
        entry.key(keysym, false, "");
        entry.key(keysym, true, "");
    }
    entry.clear();
    assert!(entry.is_empty());
    assert_eq!(entry.cap(), 0);
}

#[test]
fn a_full_store_cuts_multibyte_at_the_boundary() {
    // 4-byte characters into 1..=7 bytes: never half a character.
    for cap in 1..=7 {
        let mut entry = PasswordEntry::new(SecretBuf::new(cap));
        for _ in 0..4 {
            entry.insert_text("\u{1f512}");
        }
        assert_eq!(entry.len(), cap / 4 * 4, "cap {cap}");
        assert!(std::str::from_utf8(entry.secret_bytes()).is_ok());
    }
    // Filled to the maximum, the store holds exactly that.
    let mut entry = PasswordEntry::new(SecretBuf::new(MAX_SECRET_BYTES));
    let big = "\u{e9}".repeat(MAX_SECRET_BYTES);
    assert_eq!(entry.insert_text(&big), InsertOutcome::Partial);
    assert_eq!(entry.len(), MAX_SECRET_BYTES);
    assert_eq!(entry.char_len(), MAX_SECRET_BYTES / 2);
    assert_eq!(entry.insert_text("a"), InsertOutcome::Full);
}

// ---- Allocation ----

#[test]
fn keystrokes_and_pastes_into_a_secret_buf_allocate_nothing() {
    let mut entry = PasswordEntry::with_paste(SecretBuf::new(256), PastePolicy::Allow);
    entry.insert_text("warm");
    entry.clear();
    let (_, allocs) = count_allocations(|| {
        for _ in 0..50 {
            for c in ['p', '\u{e9}', '\u{1f512}', 'x'] {
                let mut tmp = [0u8; 4];
                entry.key(u32::from(c), false, c.encode_utf8(&mut tmp));
            }
            entry.key(KEY_LEFT, false, "");
            entry.key(KEY_BACKSPACE, false, "");
            entry.key(u32::from(b'w'), true, "");
            let _ = entry.paste(b"pasted secret\n");
            let _ = entry.paste(b"bad \xff");
            entry.key(KEY_RETURN, false, "");
            entry.key(KEY_ESCAPE, false, "");
            entry.select_all();
            entry.key(u32::from(b'n'), false, "n");
            entry.set_disabled(true);
            entry.key(u32::from(b'n'), false, "n");
            entry.set_disabled(false);
            entry.clear();
        }
    });
    assert_eq!(allocs, 0, "a keystroke or paste must not allocate");
}

// ---- Review round: word structure, multi-line paste, protection ----

#[test]
fn ctrl_word_keys_never_stop_at_a_space() {
    // A word move would land after "correct", telling the screen (and a
    // shoulder) where the space is. Ctrl+Left/Right go to the ends.
    let mut entry = PasswordEntry::new(SecretBuf::new(64));
    entry.insert_text("correct horse battery");
    entry.move_left();
    assert!(entry.apply_key(KEY_LEFT, true, ""));
    assert_eq!(entry.caret_chars(), 0, "Ctrl+Left goes home");
    assert!(entry.apply_key(KEY_RIGHT, true, ""));
    assert_eq!(
        entry.caret_chars(),
        entry.char_len(),
        "Ctrl+Right goes to the end"
    );
    // Ctrl+W from the middle kills everything before the caret, not the
    // last word.
    entry.move_left();
    entry.move_left();
    assert!(entry.apply_key(u32::from(b'w'), true, ""));
    assert_eq!(entry.secret_bytes(), b"ry");
    assert_eq!(entry.caret_chars(), 0);
    assert!(entry.backing_bytes()[2..].iter().all(|b| *b == 0));
    // The control-character spelling of Ctrl+W does the same.
    let mut entry = PasswordEntry::new(SecretBuf::new(64));
    entry.insert_text("a b c");
    assert!(entry.apply_key(0x17, true, ""));
    assert!(entry.is_empty());
}

#[test]
fn a_multi_line_paste_keeps_the_first_line_and_never_submits() {
    let mut entry = PasswordEntry::with_paste(SecretBuf::new(64), PastePolicy::Allow);
    // What a password manager may put on the clipboard: the password, a
    // newline, then notes.
    assert_eq!(
        entry.paste(b"hunter2\nusername: me\nnotes: old"),
        Ok(InsertOutcome::Partial)
    );
    assert_eq!(entry.secret_bytes(), b"hunter2");
    assert!(entry.backing_bytes()[7..].iter().all(|b| *b == 0));
    // A CRLF or a lone CR ends the line the same way.
    for (paste, landed) in [
        (&b"pw\r\nnotes"[..], &b"pw"[..]),
        (b"pw\rnotes", b"pw"),
        (b"pw\r\n", b"pw"),
        (b"pw\n", b"pw"),
    ] {
        entry.clear();
        let outcome = entry.paste(paste);
        assert!(outcome.is_ok(), "{outcome:?}");
        assert_eq!(entry.secret_bytes(), landed, "{paste:?}");
    }
    // Only a trailing line break: everything landed.
    entry.clear();
    assert_eq!(entry.paste(b"pw\r\n"), Ok(InsertOutcome::Inserted));
    // A paste starting with a line break lands nothing (the first line is
    // empty), and still never submits.
    entry.clear();
    assert_eq!(entry.paste(b"\nsecret"), Ok(InsertOutcome::Full));
    assert!(entry.is_empty());
}

#[test]
fn a_heap_buffer_says_heap_and_never_claims_a_protection() {
    let buf = SecretBuf::new(16);
    let protection = buf.protection();
    assert_eq!(protection.storage, SecretStorage::Heap);
    assert!(!protection.locked && !protection.dont_dump && !protection.wipe_on_fork);
    assert!(!protection.is_complete());
    assert!(!buf.is_locked());
}

#[test]
fn a_secret_buf_and_its_entry_cross_threads() {
    let mut entry = PasswordEntry::new(SecretBuf::new(16));
    entry.insert_text("abc");
    let entry = std::thread::spawn(move || entry).join().expect("thread");
    assert_eq!(entry.secret_bytes(), b"abc");
}

#[test]
fn unicode_line_breaks_end_the_pasted_line_too() {
    let mut entry = PasswordEntry::with_paste(SecretBuf::new(64), PastePolicy::Allow);
    for brk in ["\u{85}", "\u{2028}", "\u{2029}"] {
        entry.clear();
        let paste = format!("pw{brk}notes");
        assert_eq!(
            entry.paste(paste.as_bytes()),
            Ok(InsertOutcome::Partial),
            "{brk:?}"
        );
        assert_eq!(entry.secret_bytes(), b"pw", "{brk:?}");
        assert!(entry.backing_bytes()[2..].iter().all(|b| *b == 0));
        // Trailing only: the whole first line landed.
        entry.clear();
        let paste = format!("pw{brk}");
        assert_eq!(entry.paste(paste.as_bytes()), Ok(InsertOutcome::Inserted));
        assert_eq!(entry.secret_bytes(), b"pw");
    }
}
