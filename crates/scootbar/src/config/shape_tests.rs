//! `[bar] shape` and `[bar] chrome`, closed sets of names, and the
//! workspaces `underline` marker. The look layer's half is in
//! `crate::look`'s tests, the reload's in `daemon::respond`'s.

use super::tests::read;
use crate::render::{BarShape, Chrome};

#[test]
fn the_shape_and_chrome_default_to_what_the_bar_always_drew() {
    let config = read("").unwrap();
    assert_eq!(
        (config.shape, config.chrome),
        (BarShape::Span, Chrome::None)
    );
    let style = config.style();
    assert_eq!((style.shape, style.chrome), (BarShape::Span, Chrome::None));
}

#[test]
fn every_shape_and_chrome_is_read_by_name() {
    for (name, shape) in [
        ("span", BarShape::Span),
        ("islands", BarShape::Islands),
        ("island", BarShape::Island),
    ] {
        let config = read(&format!("[bar]\nshape = \"{name}\"\n")).unwrap();
        assert_eq!(config.style().shape, shape, "{name}");
    }
    for (name, chrome) in [
        ("none", Chrome::None),
        ("chips", Chrome::Chips),
        ("separators", Chrome::Separators),
    ] {
        let config = read(&format!("[bar]\nchrome = \"{name}\"\n")).unwrap();
        assert_eq!(config.style().chrome, chrome, "{name}");
    }
    // The separator's width still applies under `separators`.
    let config = read("[bar]\nchrome = \"separators\"\nspacing = 4\nseparator = 3\n").unwrap();
    assert_eq!(config.style().separator, 3);
}

#[test]
fn a_bad_shape_or_chrome_is_refused_naming_its_key_and_its_names() {
    for (text, key, names) in [
        (
            "[bar]\nshape = \"pill\"\n",
            "bar.shape",
            "span, islands, island",
        ),
        (
            "[bar]\nshape = \"Islands\"\n",
            "bar.shape",
            "span, islands, island",
        ),
        ("[bar]\nshape = 2\n", "bar.shape", "span, islands, island"),
        (
            "[bar]\nchrome = \"chip\"\n",
            "bar.chrome",
            "none, chips, separators",
        ),
        (
            "[bar]\nchrome = true\n",
            "bar.chrome",
            "none, chips, separators",
        ),
    ] {
        let error = read(text).unwrap_err().to_string();
        assert!(error.contains(&format!("'{key}'")), "{text}: {error}");
        assert!(error.contains(names), "{text}: {error}");
    }
}

#[test]
#[cfg(feature = "workspaces")]
fn the_underline_marker_is_a_pill_shape_without_corners() {
    use crate::modules::workspaces::Shape;
    let config = read("[workspaces]\npill-shape = \"underline\"\npill-inset = 5\n").unwrap();
    let pill = config.modules.workspaces.pill;
    assert_eq!((pill.shape, pill.inset), (Shape::Underline, 5));
    let error = read("[workspaces]\npill-shape = \"underline\"\npill-radius = 2\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("'workspaces.pill-radius'"), "{error}");
    assert!(error.contains("underline"), "{error}");
    let error = read("[workspaces]\npill-shape = \"underline\"\ndisc = true\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("'workspaces.disc'"), "{error}");
}
