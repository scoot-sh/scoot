//! `margin = "gap"`: the bar's margin follows the compositor's layout gap.

use super::tests::read;
use crate::bar::Margin;

fn uniform(gap: u32) -> Margin {
    Margin {
        top: gap,
        right: gap,
        bottom: gap,
        left: gap,
    }
}

#[test]
fn gap_parses_as_the_shared_default_until_the_compositor_answers() {
    let config = read("[bar]\nmargin = \"gap\"\n").unwrap();
    assert!(config.margin_gap);
    assert_eq!(config.bar.margin, uniform(scootui::surface::GAP));
}

#[test]
fn follow_gap_sets_the_shared_margin_and_every_output_that_follows() {
    let mut config = read(
        "[bar]\nmargin = \"gap\"\n\
         [output.\"DP-1\"]\nmargin = \"gap\"\n\
         [output.\"DP-2\"]\nmargin = 3\n",
    )
    .unwrap();
    config.follow_gap(20);
    assert_eq!(config.bar.margin, uniform(20));
    let of = |name: &str| {
        config
            .outputs
            .overrides
            .iter()
            .find(|each| each.name == name)
            .unwrap()
            .bar
            .margin
    };
    assert_eq!(of("DP-1"), Some(uniform(20)));
    assert_eq!(of("DP-2"), Some(uniform(3)), "a fixed margin stays fixed");
    // 0 is no gaps: the bar sits flush.
    config.follow_gap(0);
    assert_eq!(config.bar.margin, uniform(0));
}

#[test]
fn a_fixed_or_absent_margin_never_follows_the_gap() {
    for text in ["[bar]\nmargin = \"6,8,0,8\"\n", "[bar]\nmargin = 4\n", ""] {
        let mut config = read(text).unwrap();
        let before = config.bar.margin;
        assert!(!config.margin_gap, "{text:?}");
        config.follow_gap(40);
        assert_eq!(config.bar.margin, before, "{text:?}");
    }
}

#[test]
fn a_gap_past_the_largest_margin_is_cut_to_it() {
    let mut config = read("[bar]\nmargin = \"gap\"\n").unwrap();
    config.follow_gap(u32::MAX);
    assert_eq!(config.bar.margin, uniform(crate::bar::MAX_MARGIN));
}

#[test]
fn only_the_bare_word_gap_is_taken() {
    for text in ["\"gaps\"", "\"Gap\"", "\" gap\"", "\"gap,4\"", "true"] {
        let error = read(&format!("[bar]\nmargin = {text}\n"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("bar.margin"), "{text}: {error}");
    }
}

#[test]
fn the_built_in_bar_follows_the_gap() {
    let config = super::default_config();
    assert!(config.margin_gap, "default-bar.toml says margin = \"gap\"");
    assert_eq!(config.bar.margin, uniform(scootui::surface::GAP));
}

#[test]
fn a_reload_without_an_answer_keeps_the_applied_gap() {
    // The running bar applied scoot's 20.
    let mut running = read("[bar]\nmargin = \"gap\"\n").unwrap();
    running.follow_gap(20);
    assert_eq!(running.followed_gap(), Some(20));
    // The reload's fresh parse starts at the constant; scoot does not answer.
    let mut fresh = read("[bar]\nmargin = \"gap\"\n").unwrap();
    let gap = super::resolve_gap(None, running.followed_gap());
    assert_eq!(gap, Some(20));
    fresh.follow_gap(gap.unwrap());
    assert_eq!(fresh.bar.margin, uniform(20), "not the constant 12");
    // An answer always wins over the kept one.
    assert_eq!(super::resolve_gap(Some(8), Some(20)), Some(8));
    // A start with nothing applied keeps the parsed default.
    assert_eq!(super::resolve_gap(None, None), None);
}

#[test]
fn followed_gap_reads_an_output_table_when_the_bar_is_fixed() {
    let mut config = read("[bar]\nmargin = 3\n[output.\"DP-1\"]\nmargin = \"gap\"\n").unwrap();
    config.follow_gap(16);
    assert_eq!(config.followed_gap(), Some(16));
    assert_eq!(read("[bar]\nmargin = 3\n").unwrap().followed_gap(), None);
}
