//! A look's window edge (`shape.ring-edge`) renders the inactive ring as
//! `focus_ring_inactive_color = "#rrggbbaa"`: the look layer carrying one
//! is taken whole, never refused, and the color keeps its alpha.

use super::*;

/// The fragment scoot-look renders for afterglow's ring keys.
const AFTERGLOW: &str = "[appearance]\nfocus_ring_width = 2\nfocus_ring_inactive_width = 1\n\
    focus_ring_active_color = \"#e8997b\"\nfocus_ring_inactive_color = \"#f1efea24\"\n";

#[test]
fn a_look_layer_with_a_translucent_edge_is_taken_and_keeps_its_alpha() {
    let layer = parse_layer(AFTERGLOW).expect("a translucent ring color is a valid layer value");
    let layered = LoadedConfig::from_file_with_layer(
        FileConfig::default(),
        Path::new("/config.toml"),
        false,
        Some(&layer),
    );
    let a = &layered.loaded.appearance;
    assert_eq!(a.focus_ring_inactive_width, Some(1));
    assert_eq!(a.focus_ring_inactive_color.to_argb8888()[3], 0x24);
    assert_eq!(
        a.painted_ring_width(false),
        1,
        "a faint edge is still painted"
    );
    assert_eq!(a.focus_ring_active_color.to_argb8888()[3], 0xff);
    assert!(layered.invalid.is_empty(), "{:?}", layered.invalid);
}

#[test]
fn a_layer_ring_color_that_is_not_a_color_is_still_refused_by_name() {
    for fragment in [
        "[appearance]\nfocus_ring_inactive_color = \"#f1efea2\"\n",
        "[appearance]\nfocus_ring_active_color = \"#f1efea2400\"\n",
        "[appearance]\nfocus_ring_inactive_color = \"f1efea24\"\n",
    ] {
        let error = parse_layer(fragment).expect_err(fragment);
        assert!(error.contains("focus_ring_"), "{fragment}: {error}");
    }
}
