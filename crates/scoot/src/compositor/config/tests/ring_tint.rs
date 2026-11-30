//! `[appearance] focus_ring_app_tint`: parsed, clamped, merged from the
//! look layer under the user's file, and refused out of range in a layer.

use super::*;

fn load(text: &str) -> LoadedConfig {
    let (_dir, path) = write_temp(text);
    load_from(&path, true).expect("the file loads").0
}

#[test]
fn unset_is_no_tint() {
    assert_eq!(load("").appearance.focus_ring_app_tint, 0.0);
}

#[test]
fn a_tint_parses_and_an_out_of_range_one_is_clamped() {
    assert_eq!(
        load("[appearance]\nfocus_ring_app_tint = 0.3\n")
            .appearance
            .focus_ring_app_tint,
        0.3
    );
    assert_eq!(
        load("[appearance]\nfocus_ring_app_tint = 2.5\n")
            .appearance
            .focus_ring_app_tint,
        1.0
    );
    assert_eq!(
        load("[appearance]\nfocus_ring_app_tint = -1.0\n")
            .appearance
            .focus_ring_app_tint,
        0.0
    );
    assert_eq!(
        load("[appearance]\nfocus_ring_app_tint = nan\n")
            .appearance
            .focus_ring_app_tint,
        0.0
    );
}

#[test]
fn the_look_supplies_a_tint_and_the_users_own_wins() {
    let layer = parse_layer("[appearance]\nfocus_ring_app_tint = 0.25\n").expect("parses");
    let user: FileConfig = toml::from_str("").unwrap();
    let (merged, shadowed) = merge_layer(user, &layer);
    assert_eq!(
        merged.appearance.and_then(|a| a.focus_ring_app_tint),
        Some(0.25)
    );
    assert!(shadowed.is_empty());
    let user: FileConfig = toml::from_str("[appearance]\nfocus_ring_app_tint = 0.0\n").unwrap();
    let (merged, shadowed) = merge_layer(user, &layer);
    assert_eq!(
        merged.appearance.and_then(|a| a.focus_ring_app_tint),
        Some(0.0)
    );
    assert_eq!(shadowed, ["appearance.focus_ring_app_tint"]);
}

#[test]
fn a_layer_tint_out_of_range_is_refused_by_name() {
    for fragment in [
        "[appearance]\nfocus_ring_app_tint = 1.5\n",
        "[appearance]\nfocus_ring_app_tint = -0.5\n",
        "[appearance]\nfocus_ring_app_tint = nan\n",
    ] {
        let error = parse_layer(fragment).expect_err(fragment);
        assert!(error.contains("focus_ring_app_tint"), "{fragment}: {error}");
    }
}
