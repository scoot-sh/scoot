//! The wrapper is the core function, color for color, and the palette is
//! the search, read from a table.

use super::*;

fn hex(text: &str) -> Color {
    Color::parse(text).unwrap()
}

#[test]
fn the_wrapper_is_the_core_function() {
    let (surface, fg) = (hex("#1b1d1c"), hex("#f1efea"));
    let accent = app_accent("Screenshot", surface, fg).unwrap();
    assert_eq!(accent.fill.to_string(), "#a96dc3");
    assert_eq!(accent.ink, surface);
    assert_eq!(app_accent(" ", surface, fg), None);
    assert_eq!(
        Accent::on(hex("#ffffff"), hex("#000000"), hex("#ffffff")).ink,
        hex("#000000")
    );
}

#[test]
fn the_palette_reads_what_the_search_finds() {
    for (surface, fg) in [
        ("#1b1d1c", "#f1efea"),
        ("#fbf8f1", "#2a2723"),
        ("#777777", "#777777"),
        ("#000000", "#ffffff"),
    ] {
        let (surface, fg) = (hex(surface), hex(fg));
        let palette = Palette::new(surface, fg);
        let names = (0..300)
            .map(|n| format!("app-{n}"))
            .chain(KNOWN_HUES.iter().map(|(name, _)| (*name).to_owned()))
            .chain(["org.mozilla.firefox", "  Foot ", "日本語"].map(String::from));
        for name in names {
            assert_eq!(palette.of(&name), app_accent(&name, surface, fg), "{name}");
        }
        assert_eq!(palette.of(""), None);
        assert_eq!(palette.of(" \t"), None);
    }
}

#[test]
fn a_palette_lookup_allocates_nothing() {
    let palette = Palette::new(hex("#1b1d1c"), hex("#f1efea"));
    let names = ["foot", "firefox", "org.gnome.Nautilus", "app-7", "x"];
    let (_, allocations) = scootbg_mem::count_allocations(|| {
        let mut sum = 0u32;
        for _ in 0..1000 {
            for name in names {
                sum = sum.wrapping_add(u32::from(palette.of(name).map_or(0, |a| a.fill.r)));
            }
        }
        sum
    });
    assert_eq!(allocations, 0);
}

#[test]
fn a_users_tile_is_the_palettes_tile_for_their_hue() {
    for (dark, bg, fg) in [
        (true, hex("#141615"), hex("#f1efea")),
        (false, hex("#f7f2ea"), hex("#1d2433")),
    ] {
        let palette = AvatarPalette::new(dark, bg, fg);
        for login in ["alex", "Ada", "grace", "", "émile"] {
            assert_eq!(
                palette.of_hue(avatar_hue(login)),
                avatar_accent(login, dark, bg, fg),
                "{login:?}"
            );
        }
        // A hue the table lacks reads the first tile, never panics.
        assert_eq!(palette.of_hue(75), palette.of_hue(AVATAR_HUES[0]));
    }
    assert_eq!(
        avatar_accent("alex", true, hex("#141615"), hex("#f1efea"))
            .fill
            .to_string(),
        "#45cab1"
    );
}
