use super::*;

const AFTERGLOW: (Rgb, Rgb) = ([0x14, 0x16, 0x15], [0xf1, 0xef, 0xea]);
const LINEN: (Rgb, Rgb) = ([0xf7, 0xf2, 0xea], [0x1d, 0x24, 0x33]);

fn hex(rgb: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

#[test]
fn no_hue_sits_in_the_yellow_olive_band() {
    for hue in AVATAR_HUES {
        assert!(!(65..=135).contains(&hue), "hue {hue}");
    }
}

/// The same table as `lab/tests/auth-kit.test.ts` "pins scoot-look's
/// avatar colors": the lab's avatarColor gives these exact colors.
#[test]
fn a_login_gets_the_labs_exact_tile_on_both_default_looks() {
    let cases: [(&str, u32, &str, &str); 9] = [
        ("alex", 178, "#45cab1", "#007463"),
        ("Ada", 310, "#c89bea", "#784d96"),
        ("grace", 232, "#55bef0", "#006c93"),
        ("kenji", 232, "#55bef0", "#006c93"),
        ("noor", 345, "#e791c2", "#914373"),
        ("", 310, "#c89bea", "#784d96"),
        ("  Sam  ", 232, "#55bef0", "#006c93"),
        ("émile", 178, "#45cab1", "#007463"),
        (&"x".repeat(300), 28, "#f49286", "#9c443b"),
    ];
    for (user, hue, dark_fill, light_fill) in cases {
        let dark = avatar_color(user, true, AFTERGLOW.0, AFTERGLOW.1);
        let light = avatar_color(user, false, LINEN.0, LINEN.1);
        assert_eq!(
            (dark.hue, hex(dark.fill), dark.ink),
            (hue, dark_fill.into(), AFTERGLOW.0),
            "{user:?}"
        );
        assert_eq!(
            (light.hue, hex(light.fill), light.ink),
            (hue, light_fill.into(), LINEN.0),
            "{user:?}"
        );
    }
}

#[test]
fn the_initials_always_read_at_four_and_a_half_to_one_on_both_default_looks() {
    for user in [
        "alex", "ada", "grace", "kenji", "noor", "sam", "sam2", "lin", "tomas", "", "é",
    ] {
        for (dark, (bg, fg)) in [(true, AFTERGLOW), (false, LINEN)] {
            let c = avatar_color(user, dark, bg, fg);
            assert!(ratio(c.ink, c.fill) >= AVATAR_CONTRAST, "{user:?} {dark}");
            assert!(AVATAR_HUES.contains(&c.hue));
        }
    }
}

#[test]
fn case_and_surrounding_space_never_change_a_users_color() {
    assert_eq!(avatar_hue("Alex"), avatar_hue("  alex "));
    assert_eq!(avatar_hue("ÉMILE"), avatar_hue("émile"));
    assert_eq!(avatar_hue(""), avatar_hue("?"));
    assert_eq!(avatar_hue("   "), avatar_hue("?"));
}

#[test]
fn a_look_no_tile_reads_on_falls_back_to_the_first_tile_and_its_better_ink() {
    // A mid-gray background reaches 4.5:1 on no tile in 0.30..=0.92.
    let gray = [0x77, 0x77, 0x77];
    let white = [0xff, 0xff, 0xff];
    let c = avatar_color("alex", true, gray, white);
    assert_eq!(c.fill, oklch(0.76, AVATAR_CHROMA, f64::from(c.hue)));
    let better = if ratio(white, c.fill) > ratio(gray, c.fill) {
        white
    } else {
        gray
    };
    assert_eq!(c.ink, better);
}
