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

/// The text `regular` gives for a body weight, other weights and italic.
fn text(regular: &Path, body: u16, weights: &[u16], italic: bool) -> Text {
    let spec = Spec {
        given: Some(regular),
        body,
        weights,
        italic,
        ..Spec::default()
    };
    let (text, note) = build(&spec, || panic!("walked")).unwrap();
    assert_eq!(note, None, "a missing face is never a note");
    text
}

fn faces(text: &Text) -> Vec<(u16, bool)> {
    text.faces().collect()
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
fn an_exact_static_weight_is_loaded_and_draws() {
    let s = Scratch::new("exact");
    let regular = family(&s);
    let text = text(&regular, 500, &[], false);
    assert_eq!(faces(&text), vec![(500, false)]);
    assert_eq!(text.body_weight(), 500);
    // The body draws the Medium file's 700-unit `3`: 35 pixels at 50.
    assert_eq!(text.measure(None, "3", 50.0), 35);
}

#[test]
fn a_weight_with_no_file_loads_the_nearest() {
    let s = Scratch::new("nearest");
    let regular = family(&s);
    // 550: CSS looks heavier first above 500, so SemiBold.
    let loaded = text(&regular, 400, &[550], false);
    assert_eq!(faces(&loaded), vec![(600, false)]);
    assert_eq!(loaded.measure_face(None, "3", 50.0, Face::weight(550)), 40);
    // 450 with no Medium: down to regular, which loads nothing.
    let s = Scratch::new("nearest-regular");
    let regular = s.face("Face-Regular.ttf", 600);
    s.face("Face-Bold.ttf", 900);
    let loaded = text(&regular, 450, &[], false);
    assert!(faces(&loaded).is_empty());
    assert_eq!(loaded.measure(None, "3", 50.0), 30);
}

#[test]
fn a_family_with_no_other_weights_is_regular_and_no_error() {
    let s = Scratch::new("missing");
    let regular = s.face("Face-Regular.ttf", 600);
    let loaded = text(&regular, 500, &[600, 700], true);
    assert!(faces(&loaded).is_empty());
    assert_eq!(loaded.measure(None, "3", 50.0), 30);
    assert_eq!(loaded.drawn_weight(Face::BOLD), 400);
    // A file named for a weight that is not a font is skipped.
    s.write("Face-Medium.ttf", b"not a font");
    assert!(faces(&text(&regular, 500, &[], false)).is_empty());
}

#[test]
fn heap_read_faces_are_capped_at_a_middle_weight_and_a_bold() {
    let s = Scratch::new("cap");
    let regular = family(&s);
    // Every file here is read into the heap (a scratch directory is not a
    // read-only mount): two weighted faces at most, the most wanted first.
    let loaded = text(&regular, 500, &[600, 700], false);
    assert_eq!(faces(&loaded), vec![(500, false), (600, false)]);
    // The bold that was not loaded draws the nearest that was.
    assert_eq!(loaded.drawn_weight(Face::BOLD), 600);
    // Asked in another order, the bold wins its place.
    let loaded = text(&regular, 400, &[700, 500, 600], false);
    assert_eq!(faces(&loaded), vec![(700, false), (500, false)]);
    // Weights that land on one file load it once.
    let loaded = text(&regular, 550, &[600, 650], false);
    assert_eq!(faces(&loaded), vec![(600, false), (700, false)]);
}

#[test]
fn a_variable_font_is_instanced_at_each_weight_within_its_axis() {
    let s = Scratch::new("variable");
    let regular = s.write(
        "FaceVariable.ttf",
        &testfont::build_variable(['3'], 600, (300, 650)),
    );
    let loaded = text(&regular, 500, &[600], false);
    assert_eq!(faces(&loaded), vec![(500, false), (600, false)]);
    // 900 is past the axis: clamped to its 650; 400 is the regular itself.
    let loaded = text(&regular, 400, &[900], false);
    assert_eq!(faces(&loaded), vec![(650, false)]);
    let loaded = text(&regular, 200, &[], false);
    assert_eq!(faces(&loaded), vec![(300, false)]);
    // The read cap holds for instances too: each copies the file.
    let loaded = text(&regular, 500, &[600, 650], false);
    assert_eq!(faces(&loaded).len(), 2);
}

#[test]
fn the_italic_is_the_file_nearest_the_body_weight() {
    let s = Scratch::new("italic");
    let regular = family(&s);
    s.face("Face-Italic.ttf", 1000);
    s.face("Face-MediumItalic.ttf", 1100);
    let loaded = text(&regular, 500, &[700], true);
    // The italic does not count against the upright faces' cap.
    assert_eq!(
        faces(&loaded),
        vec![(500, false), (700, false), (500, true)]
    );
    let italic = Face::BODY.with_italic(true);
    assert_eq!(loaded.measure_face(None, "3", 50.0, italic), 55);
    // Body 400: the plain italic.
    let loaded = text(&regular, 400, &[], true);
    assert_eq!(faces(&loaded), vec![(400, true)]);
    assert_eq!(loaded.measure_face(None, "3", 50.0, italic), 50);
    // Not asked for: not loaded.
    assert!(faces(&text(&regular, 400, &[], false)).is_empty());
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
    assert_eq!(faces(&loaded), vec![(500, false), (500, true)]);
}

#[test]
fn no_italic_file_leaves_an_italic_run_slanted() {
    let s = Scratch::new("no-italic");
    let regular = family(&s);
    let loaded = text(&regular, 400, &[], true);
    assert!(faces(&loaded).iter().all(|(_, italic)| !italic));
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
    let loaded = super::load(&font, None, &[500, 600, 700], Some(500));
    let got: Vec<(u16, bool)> = loaded.iter().map(|f| (f.weight, f.italic)).collect();
    assert_eq!(
        got,
        vec![(500, false), (600, false), (700, false), (500, true)]
    );
    // Each is its own face of the collection: the widths tell them apart,
    // and Inter Display's medium (1500 units) is never picked.
    let mut text = Text::new(font.face.clone());
    for face in loaded {
        text = text.with_face(face.weight, face.italic, face.font);
    }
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
    assert!(super::load(&font, None, &[500, 700], Some(400)).is_empty());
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
    assert!(faces(&loaded).is_empty());
    assert_eq!(loaded.measure(None, "3", 50.0), 30);
}
