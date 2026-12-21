//! The shared cases (`lab/tests/fixtures/bound-text.json`, read by the
//! design lab's `lab/tests/auth-text.test.ts` too), then the Rust-only ones.

use super::*;

#[test]
fn the_shared_fixture_holds() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../lab/tests/fixtures/bound-text.json");
    let text = std::fs::read_to_string(&path).expect("the shared fixture");
    let fixture: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    let cases = fixture["cases"].as_array().expect("cases");
    assert!(cases.len() >= 15);
    for case in cases {
        let name = case["name"].as_str().expect("name");
        let b = &case["bound"];
        let bound = Bound {
            max_bytes: b["max_bytes"].as_u64().expect("max_bytes") as usize,
            max_chars: b["max_chars"].as_u64().map(|n| n as usize),
            max_lines: b["max_lines"].as_u64().expect("max_lines") as usize,
            ellipsis: b["ellipsis"].as_bool().expect("ellipsis"),
        };
        let out = bound_text(case["input"].as_str().expect("input"), &bound);
        assert_eq!(out, case["expected"].as_str().expect("expected"), "{name}");
        assert!(out.len() <= bound.max_bytes, "{name}");
    }
}

#[test]
fn max_chars_zero_is_empty_with_or_without_the_ellipsis() {
    for ellipsis in [true, false] {
        let b = Bound {
            max_bytes: 64,
            max_chars: Some(0),
            max_lines: 1,
            ellipsis,
        };
        assert_eq!(bound_text("abc", &b), "");
    }
}

#[test]
fn multi_line_without_the_ellipsis_keeps_whole_lines() {
    let b = Bound {
        max_bytes: 64,
        max_chars: None,
        max_lines: 2,
        ellipsis: false,
    };
    assert_eq!(bound_text("a\nb\nc", &b), "a\nb");
    let tight = Bound { max_bytes: 3, ..b };
    assert_eq!(bound_text("ab\ncd", &tight), "ab");
}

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
    // Twenty times the bytes, about the same time: a pass over the whole
    // input takes twenty times as long, where a fixed limit holds only for
    // the build and the runner it was tuned on. Each time is the fastest of
    // five, and the 0.2 ms floor absorbs the scheduler at the microseconds
    // the head costs. A scan at 32 GB/s still takes 3 ms over 100 MB, over
    // four times the limit; a faster scan than that would slip through.
    let big = "x".repeat(5_000_000);
    let huge = "x".repeat(100_000_000);
    let fastest = |text: &str| {
        (0..5)
            .map(|_| {
                let start = std::time::Instant::now();
                std::hint::black_box(bound_text(text, &GREETER_MESSAGE));
                start.elapsed()
            })
            .min()
            .unwrap()
    };
    let (for_big, for_huge) = (fastest(&big), fastest(&huge));
    assert!(
        for_huge < for_big * 3 + std::time::Duration::from_micros(200),
        "5 MB took {for_big:?}, 100 MB {for_huge:?}: the cost grows with the input"
    );
    let out = bound_text(&huge, &GREETER_MESSAGE);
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

#[test]
fn a_prompt_becomes_a_placeholder_as_the_labs_does() {
    let mut out = String::new();
    // lab/tests/auth-text.test.ts pins the same cases for `promptLabel`.
    for (prompt, label) in [
        ("Password: ", "Password"),
        ("Verification code:", "Verification code"),
        ("New\u{202e} password: ", "New password"),
        ("", ""),
        (" : \u{feff}", ""),
        ("Token :: ", "Token"),
    ] {
        prompt_label_into(prompt, &mut out);
        assert_eq!(out, label, "{prompt:?}");
    }
    // Bounded by PROMPT first: 48 characters, the ellipsis included.
    prompt_label_into(&"p".repeat(500), &mut out);
    assert_eq!(out.chars().count(), 48);
    assert!(out.ends_with('…'));
}

#[test]
fn name_key_holds_the_shared_fixture() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../lab/tests/fixtures/name-key.json");
    let text = std::fs::read_to_string(&path).expect("the shared fixture");
    let fixture: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    let cases = fixture["cases"].as_array().expect("cases");
    assert!(cases.len() >= 20);
    for case in cases {
        let name = case["name"].as_str().expect("name");
        let input = case["input"].as_str().expect("input");
        assert_eq!(
            name_key(input),
            case["expected"].as_str().expect("expected"),
            "{name}"
        );
    }
}

#[test]
fn two_look_alike_names_share_a_key_and_two_different_ones_do_not() {
    let plain = name_key("Sam Okafor");
    for hidden in [
        '\u{200d}',
        '\u{200c}',
        '\u{ad}',
        '\u{34f}',
        '\u{fe0f}',
        '\u{2061}',
        '\u{e0041}',
    ] {
        assert_eq!(
            name_key(&format!("Sam{hidden} Okafor")),
            plain,
            "U+{:x}",
            hidden as u32
        );
    }
    for blank in ['\u{3164}', '\u{115f}', '\u{1160}', '\u{ffa0}', '\u{2800}'] {
        assert_eq!(
            name_key(&format!("Sam{blank}Okafor")),
            plain,
            "U+{:x}",
            blank as u32
        );
    }
    assert_ne!(name_key("Sam Okafor2"), plain);
}

// The login line: every character that draws nothing, or that draws as a
// space, shown as a visible escape; never stripped.

#[test]
fn reveal_holds_the_shared_fixture() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../lab/tests/fixtures/reveal.json");
    let text = std::fs::read_to_string(&path).expect("the shared fixture");
    let fixture: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    let cases = fixture["cases"].as_array().expect("cases");
    assert!(cases.len() >= 25);
    let mut out = String::new();
    for case in cases {
        let name = case["name"].as_str().expect("name");
        let max = case["max_bytes"].as_u64().expect("max_bytes") as usize;
        reveal_into(case["input"].as_str().expect("input"), max, &mut out);
        assert_eq!(out, case["expected"].as_str().expect("expected"), "{name}");
        assert!(out.len() <= max, "{name}");
    }
}

#[test]
fn a_plain_ascii_login_reveals_as_itself() {
    let mut out = String::new();
    for login in ["admin", "sam2", "a.b-c_d", "x"] {
        reveal_into(login, NAME.max_bytes, &mut out);
        assert_eq!(out, login);
    }
}

#[test]
fn every_character_that_draws_nothing_is_revealed_never_stripped() {
    let mut out = String::new();
    // Every code point name_key ignores, and every whitespace and control
    // character: none may vanish from the login line.
    for c in ('\0'..=char::MAX).filter(|&c| {
        default_ignorable(c)
            || blank(c)
            || c.is_control()
            || c.is_whitespace()
            || matches!(c, '\u{2039}' | '\u{203a}' | '\u{2026}')
    }) {
        reveal_into(&format!("a{c}b"), NAME.max_bytes, &mut out);
        assert_eq!(
            out,
            format!("a\u{2039}U+{:04X}\u{203a}b", c as u32),
            "{:04X}",
            c as u32
        );
    }
}

#[test]
fn a_ten_kilobyte_hostile_login_is_revealed_in_bounded_work_and_marked_cut() {
    let mut out = String::new();
    for huge in [
        "\u{200b}".repeat(3_400),
        "a".repeat(10_000),
        format!("{}\u{202e}", "\u{0}".repeat(10_000)),
    ] {
        reveal_into(&huge, NAME.max_bytes, &mut out);
        assert!(out.len() <= NAME.max_bytes, "{}", out.len());
        assert!(out.ends_with('\u{2026}'), "{out}");
        // Whole escapes only, before the ellipsis.
        let body = out.trim_end_matches('\u{2026}');
        assert_eq!(
            body.matches('\u{2039}').count(),
            body.matches('\u{203a}').count()
        );
    }
}

#[test]
fn reveal_reuses_and_clears_the_buffer() {
    let mut out = String::from("stale");
    reveal_into("ok", 128, &mut out);
    assert_eq!(out, "ok");
    reveal_into("", 128, &mut out);
    assert_eq!(out, "");
}
