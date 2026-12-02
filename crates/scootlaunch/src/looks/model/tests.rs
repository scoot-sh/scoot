use scootui::color::Color;

use super::super::catalog::{Palette, PickLook};
use super::{Choice, Model, Original, QUERY_MAX, matches};

pub fn look(name: &str, title: &str) -> PickLook {
    let c = Color {
        r: 10,
        g: 20,
        b: 30,
    };
    PickLook {
        name: name.to_owned(),
        title: title.to_owned(),
        description: String::new(),
        dark: true,
        palette: Palette {
            background: c,
            surface: c,
            foreground: c,
            dim: c,
            accent: c,
            hover: c,
            focus: c,
            urgent: c,
            term: [c; 5],
        },
        radius: 8,
        ring_width: 2,
        terminal_opacity: 1.0,
        bar_opacity: 1.0,
        wallpaper: None,
        fill: c,
    }
}

pub fn eight() -> Vec<PickLook> {
    [
        ("afterglow", "Afterglow"),
        ("frostline", "Frostline"),
        ("graphite", "Graphite"),
        ("hearth", "Hearth"),
        ("linen", "Linen"),
        ("matte-ink", "Matte Ink"),
        ("nocturne", "Nocturne"),
        ("sumi", "Sumi"),
    ]
    .into_iter()
    .map(|(n, t)| look(n, t))
    .collect()
}

fn on(name: &str, wallpaper: Option<&str>) -> Original {
    Original {
        look: Some(name.to_owned()),
        wallpaper: wallpaper.map(str::to_owned),
    }
}

#[test]
fn it_opens_on_the_applied_look_and_wallpaper() {
    let model = Model::new(eight(), on("linen", Some("sumi")));
    assert_eq!(
        model.choice(),
        Some(Choice {
            look: "linen",
            wallpaper: Some("sumi")
        })
    );
    let fresh = Model::new(eight(), Original::default());
    assert_eq!(fresh.choice().map(|c| c.look), Some("afterglow"));
    // A recorded look that is gone, or a wallpaper that is: the first look,
    // its own wallpaper.
    let gone = Model::new(eight(), on("retired", Some("sumi")));
    assert_eq!(gone.focus(), Some(0));
    let wall_gone = Model::new(eight(), on("linen", Some("gone")));
    assert_eq!(
        wall_gone.choice(),
        Some(Choice {
            look: "linen",
            wallpaper: None
        })
    );
}

#[test]
fn wallpapers_are_the_looks_own_then_every_other_in_order() {
    let mut model = Model::new(eight(), on("hearth", None));
    assert_eq!(model.wallpaper_count(), 8);
    let names: Vec<&str> = (0..8)
        .map(|k| model.wallpaper_look(k).map_or("", |l| l.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            "hearth",
            "afterglow",
            "frostline",
            "graphite",
            "linen",
            "matte-ink",
            "nocturne",
            "sumi"
        ]
    );
    assert!(model.wallpaper_look(8).is_none());
    assert!(model.move_wall(1));
    assert_eq!(model.choice().and_then(|c| c.wallpaper), Some("afterglow"));
    // Moving to another look goes back to its own.
    assert!(model.move_look(1));
    assert_eq!(
        model.choice(),
        Some(Choice {
            look: "linen",
            wallpaper: None
        })
    );
}

#[test]
fn moves_clamp_and_never_wrap() {
    let mut model = Model::new(eight(), on("afterglow", None));
    assert!(!model.move_look(-1));
    assert!(!model.move_wall(-1));
    assert!(model.move_look(100));
    assert_eq!(model.choice().map(|c| c.look), Some("sumi"));
    assert!(model.move_wall(100));
    assert_eq!(model.wall(), 7);
    assert!(!model.move_wall(1));
}

#[test]
fn the_filter_keeps_the_focus_while_it_matches() {
    let mut model = Model::new(eight(), on("matte-ink", None));
    assert!(model.type_char('i'));
    // `i` matches matte-ink (and others): the focus stays.
    assert_eq!(model.choice().map(|c| c.look), Some("matte-ink"));
    for c in "nk".chars() {
        model.type_char(c);
    }
    assert_eq!(model.shown().len(), 1);
    assert_eq!(model.choice().map(|c| c.look), Some("matte-ink"));
    // No match: nothing focused, nothing to choose.
    model.type_char('z');
    assert!(model.shown().is_empty());
    assert_eq!(model.focus(), None);
    assert_eq!(model.choice(), None);
    assert!(!model.move_look(1));
    assert!(!model.move_wall(1));
    assert!(model.focus_wallpaper("own").is_err());
    model.backspace();
    assert_eq!(model.choice().map(|c| c.look), Some("matte-ink"));
    model.set_query("");
    assert_eq!(model.shown().len(), 8);
    assert!(!Model::new(eight(), Original::default()).backspace());
}

#[test]
fn matching_is_a_case_blind_subsequence_of_name_or_title() {
    let l = look("matte-ink", "Matte Ink");
    for yes in ["", "  ", "mi", "MI", "matte", "ink", "m-i", "Matte Ink"] {
        assert!(matches(&l, yes), "{yes}");
    }
    for no in ["x", "inkm", "matte-inkk"] {
        assert!(!matches(&l, no), "{no}");
    }
}

#[test]
fn the_filter_is_bounded_and_takes_no_control_characters() {
    let mut model = Model::new(eight(), Original::default());
    assert!(!model.type_char('\n'));
    for _ in 0..QUERY_MAX + 10 {
        model.type_char('a');
    }
    assert_eq!(model.query().chars().count(), QUERY_MAX);
    model.set_query(&"é".repeat(500));
    assert_eq!(model.query().chars().count(), QUERY_MAX);
    model.set_query("li\u{7}n");
    assert_eq!(model.query(), "lin");
}

#[test]
fn focusing_by_name_refuses_what_is_not_shown() {
    let mut model = Model::new(eight(), Original::default());
    assert!(model.focus_look("linen").is_ok());
    assert!(model.focus_wallpaper("sumi").is_ok());
    assert_eq!(
        model.choice(),
        Some(Choice {
            look: "linen",
            wallpaper: Some("sumi")
        })
    );
    assert!(model.focus_wallpaper("linen").is_ok());
    assert_eq!(
        model.choice().and_then(|c| c.wallpaper),
        None,
        "its own name is its own"
    );
    assert!(model.focus_look("nobody").is_err());
    model.set_query("sumi");
    assert!(model.focus_look("linen").is_err(), "filtered out");
}

#[test]
fn one_look_is_a_picker_too() {
    let mut model = Model::new(vec![look("solo", "Solo")], Original::default());
    assert_eq!(model.wallpaper_count(), 1);
    assert!(!model.move_look(1));
    assert!(!model.move_wall(1));
    assert_eq!(
        model.choice(),
        Some(Choice {
            look: "solo",
            wallpaper: None
        })
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_key_allocates_nothing() {
    let mut model = Model::new(eight(), on("afterglow", None));
    // Warm: the query and the shown list hold their capacity already.
    let (_, allocs) = scootbg_mem::count_allocations(|| {
        for _ in 0..3 {
            model.move_look(1);
            model.move_wall(2);
            model.type_char('e');
            model.backspace();
            model.move_look(-1);
            let _ = model.choice();
        }
    });
    assert_eq!(allocs, 0);
}
