//! Tab expansion for drawn dmenu rows: tab stops, the line cap, and the
//! byte map the highlights ride on.

use super::*;
use crate::dmenu::lines::MAX_LINE_BYTES;

fn expanded(line: &str) -> String {
    let mut out = String::new();
    expand_into(line, MAX_LINE_BYTES, &mut out);
    out
}

#[test]
fn a_tab_shows_as_spaces_to_the_next_eight_column_stop() {
    // cliphist's `id<TAB>text`: the id and the text never run together.
    assert_eq!(expanded("1\tpersist-one"), "1       persist-one");
    assert_eq!(expanded("1234\tx"), "1234    x");
    // A tab right on a stop still moves a whole stop.
    assert_eq!(expanded("12345678\tx"), "12345678        x");
    assert_eq!(expanded("\tx"), "        x");
    assert_eq!(expanded("a\t\tb"), "a               b");
    assert_eq!(expanded("a\tb\tc"), "a       b       c");
    // Columns count characters, not bytes.
    assert_eq!(expanded("\u{e9}\tx"), "\u{e9}       x");
    assert_eq!(expanded("\t"), "        ");
}

#[test]
fn a_line_without_a_tab_shows_unchanged() {
    for line in [
        "",
        "firefox",
        "two words",
        "\u{e9}t\u{e9} \u{1f600}",
        "a\0b",
    ] {
        assert_eq!(expanded(line), line);
    }
}

#[test]
fn expansion_never_passes_the_line_cap() {
    let all_tabs = "\t".repeat(MAX_LINE_BYTES);
    let out = expanded(&all_tabs);
    assert_eq!(out.len(), MAX_LINE_BYTES);
    assert!(out.bytes().all(|byte| byte == b' '));

    let late_tab = format!("{}\t", "x".repeat(MAX_LINE_BYTES - 1));
    assert_eq!(expanded(&late_tab).len(), MAX_LINE_BYTES);

    // Two-byte characters after a tab: the cut lands on a boundary.
    let wide = format!("\t{}", "\u{e9}".repeat((MAX_LINE_BYTES - 2) / 2));
    let out = expanded(&wide);
    assert!(out.len() <= MAX_LINE_BYTES, "{}", out.len());
    assert!(out.starts_with("        \u{e9}"));
    assert!(out.ends_with('\u{e9}'));

    // A small cap holds the same way.
    let mut out = String::new();
    expand_into("ab\tcd", 5, &mut out);
    assert_eq!(out, "ab   ");
    expand_into("\u{e9}\u{e9}\u{e9}", 5, &mut out);
    assert_eq!(out, "\u{e9}\u{e9}");
}

#[test]
fn expanding_reuses_the_buffer() {
    let mut out = String::from("stale text that is long");
    expand_into("a\tb", MAX_LINE_BYTES, &mut out);
    assert_eq!(out, "a       b");
}

#[test]
fn display_offsets_follow_the_expansion() {
    let line = "4\tthree-third";
    let shown = expanded(line);
    assert_eq!(display_offset(line, 0, MAX_LINE_BYTES), 0);
    assert_eq!(display_offset(line, 1, MAX_LINE_BYTES), 1);
    assert_eq!(display_offset(line, 2, MAX_LINE_BYTES), 8);
    let (lo, hi) = (line.find("three").unwrap(), line.find("-").unwrap());
    let (dlo, dhi) = (
        display_offset(line, lo, MAX_LINE_BYTES),
        display_offset(line, hi, MAX_LINE_BYTES),
    );
    assert_eq!(&shown[dlo..dhi], "three");
    assert_eq!(
        display_offset(line, line.len(), MAX_LINE_BYTES),
        shown.len()
    );

    // After a multi-byte character and two tabs.
    let line = "\u{e9}\t\tb";
    let shown = expanded(line);
    let at = display_offset(line, line.find('b').unwrap(), MAX_LINE_BYTES);
    assert_eq!(&shown[at..], "b");

    // A line with no tab maps every offset to itself.
    for at in 0..=7 {
        assert_eq!(display_offset("firefox", at, MAX_LINE_BYTES), at);
    }
}

#[test]
fn odd_offsets_never_panic_and_stay_in_the_drawn_text() {
    let cap = 6;
    for line in ["", "\t", "\u{e9}\t\u{1f600}x", "abc\tdef\tghi", "\t\t\t"] {
        let mut out = String::new();
        expand_into(line, cap, &mut out);
        for at in 0..line.len() + 4 {
            let mapped = display_offset(line, at, cap);
            assert!(
                mapped <= out.len(),
                "{line:?} at {at}: {mapped} > {}",
                out.len()
            );
            assert!(out.is_char_boundary(mapped), "{line:?} at {at}: {mapped}");
        }
    }
}
