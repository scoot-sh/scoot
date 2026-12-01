//! `[appearance] focus_ring_glow`: parsed, clamped, merged from the look
//! layer under the user's file, and refused out of range in a layer.

use super::*;

fn load(text: &str) -> LoadedConfig {
    let (_dir, path) = write_temp(text);
    load_from(&path, true).expect("the file loads").0
}

#[test]
fn unset_is_no_glow() {
    assert_eq!(load("").appearance.focus_ring_glow, 0.0);
}

#[test]
fn a_glow_parses_and_an_out_of_range_one_is_clamped() {
    for (text, want) in [
        ("[appearance]\nfocus_ring_glow = 0.35\n", 0.35),
        ("[appearance]\nfocus_ring_glow = 2.5\n", 1.0),
        ("[appearance]\nfocus_ring_glow = -1.0\n", 0.0),
        ("[appearance]\nfocus_ring_glow = nan\n", 0.0),
        ("[appearance]\nfocus_ring_glow = inf\n", 1.0),
    ] {
        assert_eq!(load(text).appearance.focus_ring_glow, want, "{text}");
    }
}

#[test]
fn the_look_supplies_a_glow_and_the_users_own_wins() {
    let layer = parse_layer("[appearance]\nfocus_ring_glow = 0.35\n").expect("parses");
    let user: FileConfig = toml::from_str("").unwrap();
    let (merged, shadowed) = merge_layer(user, &layer);
    assert_eq!(
        merged.appearance.and_then(|a| a.focus_ring_glow),
        Some(0.35)
    );
    assert!(shadowed.is_empty());
    let user: FileConfig = toml::from_str("[appearance]\nfocus_ring_glow = 0.0\n").unwrap();
    let (merged, shadowed) = merge_layer(user, &layer);
    assert_eq!(merged.appearance.and_then(|a| a.focus_ring_glow), Some(0.0));
    assert_eq!(shadowed, ["appearance.focus_ring_glow"]);
}

#[test]
fn a_layer_glow_out_of_range_is_refused_by_name() {
    for fragment in [
        "[appearance]\nfocus_ring_glow = 1.5\n",
        "[appearance]\nfocus_ring_glow = -0.5\n",
        "[appearance]\nfocus_ring_glow = nan\n",
    ] {
        let error = parse_layer(fragment).expect_err(fragment);
        assert!(error.contains("focus_ring_glow"), "{fragment}: {error}");
    }
}
