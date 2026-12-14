//! Which faces are loaded beside the regular one: static siblings by CSS's
//! rule, a variable font's instances, the italic, and the caps.

use std::path::{Path, PathBuf};

use crate::font::{Spec, build};
use crate::testfont;
use crate::text::{Face, Text};

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let dir = std::env::temp_dir().join(format!(
            "scootui-faces-{}-{nanos}-{tag}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// A face `advance` units wide holding `3` at `name`.
    fn face(&self, name: &str, advance: u16) -> PathBuf {
        self.write(name, &testfont::build_symbols_advance(['3'], advance))
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The text `regular` gives for a body weight, other weights and italic,
/// with the italic loaded as the first italic run would load it.
fn text(regular: &Path, body: u16, weights: &[u16], italic: bool) -> Text {
    let spec = Spec {
        given: Some(regular),
        body,
        weights,
        italic,
        ..Spec::default()
    };
    let (mut text, note) = build(&spec, || panic!("walked")).unwrap();
    assert_eq!(note, None, "a missing face is never a note");
    assert_eq!(text.italic_pending(), italic, "the italic waits for a run");
    text.load_italic();
    text
}

/// The weight the primary is counted as, and the faces beside it.
fn faces(text: &Text) -> (u16, Vec<(u16, bool)>) {
    (text.primary_weight(), text.faces().collect())
}

/// A static family: regular (600 units), Medium 700, SemiBold 800, Bold 900.
fn family(s: &Scratch) -> PathBuf {
    let regular = s.face("Face-Regular.ttf", 600);
    s.face("Face-Medium.ttf", 700);
    s.face("Face-SemiBold.ttf", 800);
    s.face("Face-Bold.ttf", 900);
    regular
}

#[test]
fn a_body_weight_alone_makes_its_face_the_primary_and_drops_regular() {
    let s = Scratch::new("exact");
    let regular = family(&s);
    // The bar at 500: only the Medium is ever drawn, so it is the primary
    // and the regular file is not held.
    let text = text(&regular, 500, &[], false);
    assert_eq!(faces(&text), (500, vec![]));
    assert_eq!(text.body_weight(), 500);
    assert_eq!(text.measure(None, "3", 50.0), 35);
    assert_eq!(text.drawn_weight(Face::BODY), 500);
    // An app that also draws regular keeps it.
    let kept = super::super::text_with(&Spec {
        given: Some(&regular),
        body: 400,
        weights: &[500],
        ..Spec::default()
    })
    .unwrap()
    .0;
    assert_eq!(faces(&kept), (400, vec![(500, false)]));
}

#[test]
fn a_weight_with_no_file_loads_the_nearest() {
    let s = Scratch::new("nearest");
    let regular = family(&s);
    // 550: CSS looks heavier first above 500, so SemiBold.
    let loaded = text(&regular, 400, &[550], false);
    assert_eq!(faces(&loaded), (400, vec![(600, false)]));
    assert_eq!(loaded.measure_face(None, "3", 50.0, Face::weight(550)), 40);
    // 450 with no Medium: down to regular, which loads nothing.
    let s = Scratch::new("nearest-regular");
    let regular = s.face("Face-Regular.ttf", 600);
    s.face("Face-Bold.ttf", 900);
    let loaded = text(&regular, 450, &[], false);
    assert_eq!(faces(&loaded), (400, vec![]));
    assert_eq!(loaded.measure(None, "3", 50.0), 30);
}

#[test]
fn a_family_with_no_other_weights_is_regular_and_no_error() {
    let s = Scratch::new("missing");
    let regular = s.face("Face-Regular.ttf", 600);
    let loaded = text(&regular, 500, &[600, 700], true);
    assert_eq!(faces(&loaded), (400, vec![]));
    assert_eq!(loaded.measure(None, "3", 50.0), 30);
    assert_eq!(loaded.drawn_weight(Face::BOLD), 400);
    // A file named for a weight that is not a font is skipped.
    s.write("Face-Medium.ttf", b"not a font");
    assert_eq!(faces(&text(&regular, 500, &[], false)), (400, vec![]));
}

#[test]
fn heap_read_faces_are_capped_at_three_weights_most_wanted_first() {
    let s = Scratch::new("cap");
    let regular = family(&s);
    s.face("Face-Light.ttf", 500);
    // Every file here is read into the heap (a scratch directory is not a
    // read-only mount): three weighted faces at most, the most wanted
    // first. No weight draws regular, so the body's Medium is the primary.
    let loaded = text(&regular, 500, &[600, 700], false);
    assert_eq!(faces(&loaded), (500, vec![(600, false), (700, false)]));
    // Past the cap, the weight not loaded draws the nearest that was.
    let loaded = text(&regular, 400, &[700, 500, 600, 300], false);
    assert_eq!(
        faces(&loaded),
        (400, vec![(700, false), (500, false), (600, false)])
    );
    assert_eq!(loaded.drawn_weight(Face::weight(300)), 400);
    // Weights that land on one file load it once.
    let loaded = text(&regular, 550, &[600, 650], false);
    assert_eq!(faces(&loaded), (600, vec![(700, false)]));
}

/// The lock screen's weights beside its regular body: the info line's,
/// the message's and the clock kicker's semibold (`scootlock::view::WEIGHTS`).
const LOCK_WEIGHTS: [u16; 3] = [450, 500, 600];

#[test]
fn a_static_family_read_into_the_heap_draws_the_auth_kits_semibold() {
    let s = Scratch::new("auth-static");
    let regular = family(&s);
    s.face("Face-Light.ttf", 500);
    // The lock screen: 450 lands on the Medium, so two files.
    let loaded = text(&regular, 400, &LOCK_WEIGHTS, false);
    assert_eq!(faces(&loaded), (400, vec![(500, false), (600, false)]));
    assert_eq!(loaded.drawn_weight(Face::weight(600)), 600);
    assert_eq!(loaded.measure_face(None, "3", 50.0, Face::weight(600)), 40);
    // The auth kit's light, medium and semibold: three files, all kept.
    let loaded = text(&regular, 400, &[300, 500, 600], false);
    assert_eq!(
        faces(&loaded),
        (400, vec![(300, false), (500, false), (600, false)])
    );
    assert_eq!(loaded.drawn_weight(Face::weight(600)), 600);
    assert_eq!(loaded.drawn_weight(Face::weight(300)), 300);
}

#[test]
fn a_variable_font_read_into_the_heap_draws_the_auth_kits_semibold() {
    let s = Scratch::new("auth-variable");
    let regular = s.write(
        "FaceVariable.ttf",
        &testfont::build_variable(['3'], 600, (100, 900)),
    );
    // Each weight is its own instance, so the lock screen needs three.
    let loaded = text(&regular, 400, &LOCK_WEIGHTS, false);
    assert_eq!(
        faces(&loaded),
        (400, vec![(450, false), (500, false), (600, false)])
    );
    assert_eq!(loaded.drawn_weight(Face::weight(600)), 600);
}

#[test]
fn a_variable_font_is_instanced_at_each_weight_within_its_axis() {
    let s = Scratch::new("variable");
    let regular = s.write(
        "FaceVariable.ttf",
        &testfont::build_variable(['3'], 600, (300, 650)),
    );
    let loaded = text(&regular, 500, &[600], false);
    assert_eq!(faces(&loaded), (500, vec![(600, false)]));
    // 900 is past the axis: clamped to its 650; 400 is the regular itself.
    let loaded = text(&regular, 400, &[900], false);
    assert_eq!(faces(&loaded), (400, vec![(650, false)]));
    let loaded = text(&regular, 200, &[], false);
    assert_eq!(faces(&loaded), (300, vec![]));
    // The read cap holds for instances too: each copies the file.
    let loaded = text(&regular, 400, &[350, 500, 600, 650], false);
    assert_eq!(faces(&loaded).1.len(), super::MAX_READ_WEIGHTS);
    assert_eq!(loaded.drawn_weight(Face::weight(650)), 600);
}

#[test]
fn a_variable_font_draws_400_as_regular_whatever_its_default() {
    let s = Scratch::new("variable-default");
    // A light-default font: loaded at 400, so plain text is not light.
    let light = s.write(
        "LightVariable.ttf",
        &testfont::build_variable_at(['3'], 600, (100, 300, 900)),
    );
    let font = crate::font::load(&light).unwrap();
    assert_eq!(font.wght.map(|axis| axis.default), Some(300.0));
    assert_eq!(font.regular_weight(), 400);
    assert_eq!(faces(&text(&light, 400, &[], false)), (400, vec![]));
    // An axis that stops above 400: its lightest is the regular.
    let heavy = s.write(
        "HeavyVariable.ttf",
        &testfont::build_variable_at(['3'], 600, (500, 700, 900)),
    );
    assert_eq!(crate::font::load(&heavy).unwrap().regular_weight(), 500);
    let loaded = text(&heavy, 400, &[700], false);
    assert_eq!(faces(&loaded), (500, vec![(700, false)]));
    assert_eq!(loaded.drawn_weight(Face::BODY), 500);
}

#[test]
fn the_italic_is_the_file_nearest_the_body_weight_and_loads_late() {
    let s = Scratch::new("italic");
    let regular = family(&s);
    s.face("Face-Italic.ttf", 1000);
    s.face("Face-MediumItalic.ttf", 1100);
    // Before any italic run: no italic face held, the run is slanted.
    let (mut early, _) = build(
        &Spec {
            given: Some(&regular),
            body: 400,
            weights: &[700],
            italic: true,
            ..Spec::default()
        },
        || panic!("walked"),
    )
    .unwrap();
    let italic = Face::BODY.with_italic(true);
    assert!(early.italic_pending());
    assert_eq!(faces(&early), (400, vec![(700, false)]));
    assert_eq!(early.measure_face(None, "3", 50.0, italic), 30);
    assert!(early.load_italic());
    assert!(!early.italic_pending());
    assert!(!early.load_italic(), "loaded once");
    assert_eq!(early.measure_face(None, "3", 50.0, italic), 50);
    // At body 500 the Medium italic.
    let loaded = text(&regular, 500, &[700], true);
    assert_eq!(faces(&loaded), (500, vec![(700, false), (500, true)]));
    assert_eq!(loaded.measure_face(None, "3", 50.0, italic), 55);
    // Not asked for: never pending.
    assert_eq!(faces(&text(&regular, 400, &[], false)), (400, vec![]));
}

#[test]
fn a_variable_italic_is_instanced_at_the_body_weight() {
    let s = Scratch::new("variable-italic");
    let regular = s.write(
        "FaceVariable.ttf",
        &testfont::build_variable(['3'], 600, (100, 900)),
    );
    s.write(
        "FaceVariable-Italic.ttf",
        &testfont::build_variable(['3'], 800, (100, 900)),
    );
    let loaded = text(&regular, 500, &[], true);
    assert_eq!(faces(&loaded), (500, vec![(500, true)]));
}

#[test]
fn no_italic_file_leaves_an_italic_run_slanted() {
    let s = Scratch::new("no-italic");
    let regular = family(&s);
    let loaded = text(&regular, 400, &[], true);
    assert!(faces(&loaded).1.iter().all(|(_, italic)| !italic));
    // Measured as the upright face (a slant keeps the advance).
    assert_eq!(
        loaded.measure_face(None, "3", 50.0, Face::BODY.with_italic(true)),
        30
    );
}

/// A collection's face 0 as `load` returns it from a read-only store:
/// mapped (here the bytes are leaked, standing in for the mapping, which
/// lives as long as the process too).
fn mapped_collection(bytes: Vec<u8>) -> crate::font::Font {
    let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    crate::font::Font {
        face: ab_glyph::FontArc::new(ab_glyph::FontRef::try_from_slice(bytes).unwrap()),
        path: PathBuf::from("/nix/store/x-inter/share/fonts/truetype/Inter.ttc"),
        held: crate::font::Held::Mapped,
        mapped: Some(bytes),
        wght: None,
        opsz: None,
    }
}

#[test]
fn a_mapped_collection_gives_its_familys_faces_by_weight_and_slant() {
    // NixOS's Inter.ttc, in miniature: Inter's regular, medium, semibold,
    // bold and italic, and an Inter Display medium that is another family.
    let font = mapped_collection(testfont::build_collection(&[
        ("Inter", 400, false, 600),
        ("Inter Display", 500, false, 1500),
        ("Inter", 500, false, 700),
        ("Inter", 600, false, 800),
        ("Inter", 700, false, 900),
        ("Inter", 400, true, 1000),
        ("Inter", 500, true, 1100),
    ]));
    let loaded = super::load(&font, 400, None, &[500, 600, 700]);
    let got: Vec<(u16, bool)> = loaded.iter().map(|f| (f.weight, f.italic)).collect();
    assert_eq!(got, vec![(500, false), (600, false), (700, false)]);
    let (italic_weight, italic_face) = super::italic_loader(&font, 500)().expect("an italic");
    assert_eq!(italic_weight, 500);
    // Each is its own face of the collection: the widths tell them apart,
    // and Inter Display's medium (1500 units) is never picked.
    let mut text = Text::new(font.face.clone());
    for face in loaded {
        text = text.with_face(face.weight, face.italic, face.font);
    }
    text = text.with_face(italic_weight, true, italic_face);
    let width = |face: Face| text.measure_face(None, "3", 50.0, face);
    assert_eq!(width(Face::weight(500)), 35);
    assert_eq!(width(Face::weight(600)), 40);
    assert_eq!(width(Face::BOLD), 45);
    assert_eq!(width(Face::weight(500).with_italic(true)), 55);
    // 550 is the semibold (CSS looks heavier first above 500).
    assert_eq!(width(Face::weight(550)), 40);
}

#[test]
fn a_collection_with_nothing_but_its_regular_gives_no_faces() {
    let font = mapped_collection(testfont::build_collection(&[
        ("Inter", 400, false, 600),
        ("Other", 700, false, 900),
    ]));
    assert!(super::load(&font, 400, None, &[500, 700]).is_empty());
    assert!(super::italic_loader(&font, 400)().is_none());
    // Nothing but regular wanted: the collection is not even read.
    assert!(super::load(&font, 400, None, &[400]).is_empty());
}

#[test]
fn a_collection_read_into_the_heap_gives_no_faces() {
    // Each face would copy the whole collection (13 MB for Inter's).
    let s = Scratch::new("ttc-read");
    let path = s.write(
        "Inter.ttc",
        &testfont::build_collection(&[("Inter", 400, false, 600), ("Inter", 500, false, 700)]),
    );
    let loaded = text(&path, 500, &[700], true);
    assert_eq!(faces(&loaded), (400, vec![]));
    assert_eq!(loaded.measure(None, "3", 50.0), 30);
}

/// The text `regular` gives with `display` weights wanted at the display
/// optical size.
fn display_text(regular: &Path, weights: &[u16], display: &[u16]) -> Text {
    let spec = Spec {
        given: Some(regular),
        weights,
        display,
        ..Spec::default()
    };
    let (text, note) = build(&spec, || panic!("walked")).unwrap();
    assert_eq!(note, None, "a missing display face is never a note");
    text
}

/// InterVariable's axes: `wght` 100..900, `opsz` 14..32.
fn inter_variable(s: &Scratch) -> PathBuf {
    s.write(
        "InterVariable.ttf",
        &testfont::build_variable_axes(
            ['3'],
            600,
            &[(*b"opsz", 14, 14, 32), (*b"wght", 100, 400, 900)],
        ),
    )
}

#[test]
fn a_variable_font_with_an_optical_size_axis_gives_display_faces() {
    let s = Scratch::new("opsz");
    let loaded = display_text(&inter_variable(&s), &[500], &[300]);
    assert_eq!(loaded.display_faces().collect::<Vec<_>>(), [300]);
    // The display face stays out of the text faces and plain runs.
    assert_eq!(faces(&loaded), (400, vec![(500, false)]));
    assert_eq!(loaded.drawn_weight(Face::weight(300)), 400);
    // A display run draws it; an italic one never does.
    assert_eq!(
        loaded.drawn_weight(Face::weight(300).with_display(true)),
        300
    );
    assert_eq!(
        loaded.drawn_weight(Face::weight(300).with_display(true).with_italic(true)),
        400
    );
    // Clamped to the `wght` axis like any instance.
    let loaded = display_text(&inter_variable(&s), &[], &[50]);
    assert_eq!(loaded.display_faces().collect::<Vec<_>>(), [100]);
}

#[test]
fn display_faces_are_capped_and_a_heap_read_font_gives_one() {
    let s = Scratch::new("opsz-caps");
    // Read into the heap here (a scratch file is writable): each instance
    // copies the file, so one display face.
    let loaded = display_text(&inter_variable(&s), &[], &[300, 400, 500]);
    assert_eq!(loaded.display_faces().count(), super::MAX_READ_DISPLAY);
    // A display run at another weight draws the nearest display face.
    assert_eq!(
        loaded.drawn_weight(Face::weight(700).with_display(true)),
        300
    );
}

#[test]
fn a_font_with_no_optical_size_gives_no_display_face_and_draws_the_text_face() {
    let s = Scratch::new("no-opsz");
    let variable = s.write(
        "FaceVariable.ttf",
        &testfont::build_variable(['3'], 600, (100, 900)),
    );
    let loaded = display_text(&variable, &[300], &[300]);
    assert_eq!(loaded.display_faces().count(), 0);
    assert_eq!(
        loaded.drawn_weight(Face::weight(300).with_display(true)),
        300
    );
    let regular = family(&s);
    let loaded = display_text(&regular, &[], &[300]);
    assert_eq!(loaded.display_faces().count(), 0);
    assert_eq!(
        loaded.drawn_weight(Face::weight(300).with_display(true)),
        400
    );
}

#[test]
fn a_mapped_collection_gives_its_display_familys_faces() {
    let font = mapped_collection(testfont::build_collection(&[
        ("Inter", 400, false, 600),
        ("Inter", 300, false, 650),
        ("Inter Display", 300, false, 1300),
        ("Inter Display", 400, false, 1400),
        ("Inter Display", 300, true, 1500),
        ("Inter Displayed", 300, false, 1600),
    ]));
    let loaded = super::load_display(&font, &[300, 400, 700]);
    let got: Vec<(u16, bool)> = loaded.iter().map(|f| (f.weight, f.italic)).collect();
    // 700 picks 400, already loaded; the italic and another family never.
    assert_eq!(got, vec![(300, false), (400, false)]);
    let mut text = Text::new(font.face.clone());
    for face in loaded {
        text = text.with_display_face(face.weight, face.font);
    }
    let width = |face: Face| text.measure_face(None, "3", 50.0, face);
    assert_eq!(width(Face::weight(300).with_display(true)), 65);
    assert_eq!(width(Face::weight(400).with_display(true)), 70);
    assert_eq!(
        width(Face::weight(300)),
        30,
        "plain runs keep the text face"
    );
    // No display family: none.
    let plain = mapped_collection(testfont::build_collection(&[
        ("Inter", 400, false, 600),
        ("Inter", 300, false, 650),
    ]));
    assert!(super::load_display(&plain, &[300]).is_empty());
    assert!(super::load_display(&font, &[]).is_empty());
}

/// The text `spec` builds with the font directories holding only `dir`.
fn looked_up(spec: &Spec<'_>, dir: &Path) -> (Text, Option<String>) {
    let dir = dir.to_owned();
    build(spec, move || vec![dir]).unwrap()
}

#[test]
fn a_display_family_draws_the_display_runs_in_its_own_face() {
    let s = Scratch::new("display-family");
    s.face("Body-Regular.ttf", 600);
    s.face("Clock-Regular.ttf", 900);
    let spec = Spec {
        family: "Body",
        display: &[300],
        display_family: "Clock",
        ..Spec::default()
    };
    let (text, note) = looked_up(&spec, &s.0);
    assert_eq!(note, None);
    assert_eq!(text.display_faces().collect::<Vec<_>>(), [400]);
    let display = Face::weight(300).with_display(true);
    assert_eq!(text.measure_face(None, "3", 50.0, display), 45);
    // Plain runs keep the body family.
    assert_eq!(text.measure(None, "3", 50.0), 30);
}

#[test]
fn a_display_family_with_an_optical_size_draws_it_at_the_wanted_weight() {
    let s = Scratch::new("display-family-opsz");
    s.face("Body-Regular.ttf", 600);
    inter_variable(&s);
    let spec = Spec {
        family: "Body",
        display: &[300],
        display_family: "InterVariable",
        ..Spec::default()
    };
    let (text, note) = looked_up(&spec, &s.0);
    assert_eq!(note, None);
    assert_eq!(text.display_faces().collect::<Vec<_>>(), [300]);
}

#[test]
fn a_missing_display_family_keeps_the_ui_faces_display_size_with_a_note() {
    let s = Scratch::new("display-family-missing");
    inter_variable(&s);
    let spec = Spec {
        family: "InterVariable",
        display: &[300],
        display_family: "Nowhere Display",
        ..Spec::default()
    };
    let (text, note) = looked_up(&spec, &s.0);
    assert_eq!(text.display_faces().collect::<Vec<_>>(), [300]);
    let note = note.expect("a note names the missing family");
    assert!(note.contains("`Nowhere Display`"), "{note}");
}

#[test]
fn no_display_family_draws_exactly_what_it_did() {
    let s = Scratch::new("display-family-none");
    inter_variable(&s);
    for display_family in ["", "Nowhere"] {
        let spec = Spec {
            given: Some(&s.0.join("InterVariable.ttf")),
            display: &[300],
            display_family,
            ..Spec::default()
        };
        // `--font` wins over every lookup: no directory is walked.
        let (text, note) = build(&spec, || panic!("walked")).unwrap();
        assert_eq!(note, None);
        assert_eq!(text.display_faces().collect::<Vec<_>>(), [300]);
    }
}
