//! The same cases as the design lab's `lab/tests/auth-text.test.ts`.

use super::*;

fn bytes_bound(max_bytes: usize) -> Bound {
    Bound {
        max_bytes,
        max_chars: None,
        max_lines: 1,
        ellipsis: true,
    }
}

#[test]
fn controls_bidi_and_whitespace_fold_into_one_plain_line() {
    assert_eq!(
        bound_text(
            "Account temporarily locked\n\tdue to 3 failed logins",
            &GREETER_MESSAGE
        ),
        "Account temporarily locked due to 3 failed logins"
    );
    assert_eq!(
        bound_text("a\u{202e}evil\u{202c} b\u{7}", &NAME),
        "a evil b"
    );
    assert_eq!(bound_text("\u{2066}x\u{2069}\u{1b}[31m", &NAME), "x [31m");
    assert_eq!(bound_text("\u{85}\u{9b}ok\u{7f}", &NAME), "ok");
    assert_eq!(bound_text("one\u{2028}two", &NAME), "one two");
    assert_eq!(bound_text("   ", &NAME), "");
    assert_eq!(bound_text("", &NAME), "");
}

#[test]
fn a_cut_lands_on_a_character_boundary_with_the_ellipsis_inside_the_bytes() {
    let x128 = "x".repeat(128);
    assert_eq!(bound_text(&x128, &NAME), x128);
    let cut = bound_text(&"x".repeat(129), &NAME);
    assert!(cut.len() <= 128);
    assert_eq!(cut, format!("{}…", "x".repeat(125)));
    let emoji = bound_text(&"😀".repeat(100), &NAME);
    assert!(emoji.len() <= 128);
    assert!(emoji.chars().all(|c| c == '😀' || c == '…'));
    assert_eq!(bound_text("ab cdef", &bytes_bound(6)), "ab…");
    assert_eq!(bound_text("abcdef", &bytes_bound(2)), "");
    let plain = Bound {
        ellipsis: false,
        ..bytes_bound(2)
    };
    assert_eq!(bound_text("abcdef", &plain), "ab");
    assert_eq!(bound_text("abcdef", &bytes_bound(0)), "");
}

#[test]
fn the_lock_line_caps_characters_as_well_as_bytes() {
    let long = bound_text(&"é".repeat(300), &LOCK_MESSAGE);
    assert_eq!(long.chars().count(), 120);
    assert!(long.ends_with('…'));
    assert!(long.len() <= LOCK_MESSAGE.max_bytes);
}

#[test]
fn up_to_max_lines_lines_are_kept_and_a_dropped_one_is_marked() {
    let four = Bound {
        max_lines: 4,
        ..bytes_bound(64)
    };
    assert_eq!(bound_text("a\n\n b \r\nc", &four), "a\nb\nc");
    let two = Bound {
        max_lines: 2,
        ..bytes_bound(64)
    };
    assert_eq!(bound_text("a\nb\nc", &two), "a\nb…");
}

#[test]
fn a_huge_string_costs_only_its_head() {
    let huge = "x".repeat(50_000_000);
    let start = std::time::Instant::now();
    let out = bound_text(&huge, &GREETER_MESSAGE);
    assert!(start.elapsed() < std::time::Duration::from_millis(50));
    assert!(out.len() <= 512);
    assert!(out.ends_with('…'));
    // A multibyte character straddling the head's limit is never split.
    let wide = "é".repeat(10_000);
    assert!(bound_text(&wide, &NAME).len() <= 128);
}

#[test]
fn the_buffer_is_reused_and_cleared() {
    let mut out = String::with_capacity(64);
    bound_text_into("first", &NAME, &mut out);
    bound_text_into("2nd", &NAME, &mut out);
    assert_eq!(out, "2nd");
}
