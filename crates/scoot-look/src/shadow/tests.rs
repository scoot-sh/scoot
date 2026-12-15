use super::*;
use crate::allowlist::SHADOW_STYLES;

#[test]
fn every_shadow_style_but_none_names_a_preset() {
    for name in SHADOW_STYLES {
        assert_eq!(preset(name).is_some(), *name != "none", "{name}");
    }
}

#[test]
fn a_name_outside_the_styles_names_no_preset() {
    for bad in ["", "Soft", "huge", " soft", "none"] {
        assert_eq!(preset(bad), None, "{bad:?}");
    }
}

#[test]
fn the_presets_keep_their_shipped_numbers() {
    let numbers = |name| {
        let p = preset(name).expect("a preset");
        (p.offset_x, p.offset_y, p.blur, p.alpha)
    };
    assert_eq!(numbers("soft"), (0, 4, 12, 92));
    assert_eq!(numbers("deep"), (0, 10, 28, 140));
    assert_eq!(numbers("glow"), (0, 0, 16, 130));
}
