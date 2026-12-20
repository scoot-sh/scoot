use std::path::{Path, PathBuf};

use super::{Family, find_family, italic_siblings, squash, weight_siblings};
use crate::font::family::font_dirs;
use crate::font::fontconfig::{Env, dirs_from};
use crate::font::{Error, Resolved, Spec, build, text_in, text_resolved_in, text_resolved_with};
use crate::testfont;

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let dir = std::env::temp_dir().join(format!(
            "scootui-family-{}-{nanos}-{tag}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// A font file (the test font's bytes) at `rel`, parents made.
    fn font(&self, rel: &str) -> PathBuf {
        self.file(rel, &testfont::build())
    }

    fn file(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dirs(scratch: &Scratch, rels: &[&str]) -> Vec<PathBuf> {
    rels.iter().map(|rel| scratch.0.join(rel)).collect()
}

#[test]
fn names_squash_to_lowercase_letters_and_digits() {
    assert_eq!(squash("DejaVu Sans"), "dejavusans");
    assert_eq!(squash("Noto_Sans-Regular"), "notosansregular");
    assert_eq!(squash("  "), "");
}

#[test]
fn a_family_finds_its_regular_and_bold_files_and_no_other_style() {
    let s = Scratch::new("styles");
    let regular = s.font("dejavu/DejaVuSans.ttf");
    let bold = s.font("dejavu/DejaVuSans-Bold.ttf");
    s.font("dejavu/DejaVuSans-BoldOblique.ttf");
    s.font("dejavu/DejaVuSans-ExtraLight.ttf");
    let mono = s.font("dejavu/DejaVuSansMono.ttf");
    s.file("dejavu/DejaVuSans.txt", b"not a font");
    s.font("dejavu/DejaVuSans.ttc");
    let dirs = dirs(&s, &["dejavu"]);
    assert_eq!(
        find_family("DejaVu Sans", &dirs, true),
        Some(Family {
            regular,
            bold: Some(bold)
        })
    );
    // The longer family name is its own, not a prefix match.
    let found = find_family("DejaVu Sans Mono", &dirs, true).unwrap();
    assert_eq!(found.regular, mono);
    assert_eq!(found.bold, None);
    // The bold is looked for only when asked.
    assert_eq!(find_family("DejaVu Sans", &dirs, false).unwrap().bold, None);
}

#[test]
fn regular_in_the_name_and_a_nerd_font_family_both_match() {
    let s = Scratch::new("regular");
    let noto = s.font("noto/NotoSans-Regular.ttf");
    let nerd = s.font("nerd/DroidSansMNerdFontPropo-Regular.otf");
    let nerd_bold = s.font("nerd/DroidSansMNerdFontPropo-Bold.otf");
    let dirs = dirs(&s, &["noto", "nerd"]);
    let found = find_family("Noto Sans", &dirs, true).unwrap();
    assert_eq!((found.regular, found.bold), (noto, None));
    let found = find_family("DroidSansM Nerd Font Propo", &dirs, true).unwrap();
    assert_eq!((found.regular, found.bold), (nerd, Some(nerd_bold)));
}

#[test]
fn the_first_directory_with_the_family_wins_and_the_bold_comes_from_it() {
    let s = Scratch::new("order");
    let user = s.font("user/Inter-Regular.ttf");
    s.font("system/Inter-Regular.ttf");
    // A bold only in a later directory is another install's, not a sibling.
    s.font("system/Inter-Bold.ttf");
    let found = find_family("Inter", &dirs(&s, &["user", "system"]), true).unwrap();
    assert_eq!(found.regular, user);
    assert_eq!(found.bold, None);
}

#[test]
fn nested_and_symlinked_directories_are_walked() {
    let s = Scratch::new("nested");
    let deep = s.font("truetype/NerdFonts/Family/Iosevka-Regular.ttf");
    let store = s.0.join("store");
    std::fs::create_dir_all(&store).unwrap();
    let linked = s.font("store/Lato-Regular.ttf");
    std::os::unix::fs::symlink(&store, s.0.join("link")).unwrap();
    std::os::unix::fs::symlink(
        s.0.join("store/Lato-Regular.ttf"),
        s.0.join("truetype/Lato-Regular.ttf"),
    )
    .unwrap();
    let dirs = dirs(&s, &["truetype", "link"]);
    assert_eq!(find_family("Iosevka", &dirs, false).unwrap().regular, deep);
    let found = find_family("Lato", &dirs, false).unwrap();
    assert!(found.regular.ends_with("Lato-Regular.ttf"));
    assert!(linked.is_file());
}

#[test]
fn a_symlink_loop_and_a_missing_directory_end_the_search() {
    let s = Scratch::new("loop");
    s.font("a/Other-Regular.ttf");
    std::os::unix::fs::symlink(s.0.join("a"), s.0.join("a/loop")).unwrap();
    let dirs = dirs(&s, &["missing", "a"]);
    assert_eq!(find_family("NotThere", &dirs, true), None);
    assert_eq!(find_family("", &dirs, true), None);
}

#[test]
fn weight_siblings_are_named_from_the_regular_file() {
    let s = Scratch::new("sibling");
    let plain = s.font("DejaVuSans.ttf");
    let bold = s.font("DejaVuSans-Bold.ttf");
    let noto = s.font("NotoSans-Regular.otf");
    let noto_bold = s.font("NotoSans-Bold.otf");
    let noto_medium = s.font("NotoSans-Medium.otf");
    let noto_demi = s.font("NotoSans-DemiBold.otf");
    let noto_black = s.font("NotoSans-Heavy.otf");
    let alone = s.font("Alone-Regular.ttf");
    assert_eq!(weight_siblings(&plain), vec![(700, bold.clone())]);
    assert_eq!(
        weight_siblings(&noto),
        vec![
            (500, noto_medium.clone()),
            (600, noto_demi),
            (700, noto_bold),
            (900, noto_black)
        ]
    );
    assert_eq!(weight_siblings(&alone), Vec::new());
    // A weighted file has no siblings of its own.
    assert_eq!(weight_siblings(&bold), Vec::new());
    assert_eq!(weight_siblings(&noto_medium), Vec::new());
    assert_eq!(
        weight_siblings(Path::new("/nonexistent/Regular.ttf")),
        Vec::new()
    );
    assert_eq!(weight_siblings(Path::new("/")), Vec::new());
}

#[test]
fn italic_siblings_are_named_from_the_regular_file() {
    let s = Scratch::new("italic");
    let inter = s.font("Inter-Regular.otf");
    let italic = s.font("Inter-Italic.otf");
    let medium_italic = s.font("Inter-MediumItalic.otf");
    let light_italic = s.font("Inter-LightItalic.otf");
    assert_eq!(
        italic_siblings(&inter),
        vec![
            (300, light_italic),
            (400, italic.clone()),
            (500, medium_italic)
        ]
    );
    // A variable font's italic, by both spellings.
    let variable = s.font("InterVariable.ttf");
    let variable_italic = s.font("InterVariable-Italic.ttf");
    assert_eq!(italic_siblings(&variable), vec![(400, variable_italic)]);
    let axes = s.font("Inter[opsz,wght].ttf");
    let axes_italic = s.font("Inter-Italic[opsz,wght].ttf");
    assert_eq!(italic_siblings(&axes), vec![(400, axes_italic)]);
    assert_eq!(italic_siblings(&italic), Vec::new());
}

#[test]
fn a_variable_file_is_its_family_regular_face() {
    let s = Scratch::new("variable");
    let variable = s.font("inter/InterVariable.ttf");
    s.font("inter/InterVariable-Italic.ttf");
    let found = find_family("Inter", &dirs(&s, &["inter"]), false).unwrap();
    assert_eq!(found.regular, variable);
    let s = Scratch::new("axes");
    let axes = s.font("Inter[opsz,wght].ttf");
    s.font("Inter-Italic[opsz,wght].ttf");
    assert_eq!(
        find_family("Inter", &dirs(&s, &["."]), false)
            .unwrap()
            .regular,
        axes
    );
}

#[test]
fn a_text_has_its_bold_face_beside_a_given_file() {
    let s = Scratch::new("given");
    let regular = s.font("Face-Regular.ttf");
    let spec = Spec {
        given: Some(&regular),
        weights: &[700],
        ..Spec::default()
    };
    assert!(!build(&spec, Vec::new).unwrap().0.has_bold());
    s.file(
        "Face-Bold.ttf",
        &testfont::build_symbols_advance(['x'], 900),
    );
    let (text, note) = build(&spec, Vec::new).unwrap();
    assert!(text.has_bold());
    assert_eq!(note, None);
    assert_eq!(
        text.measure_face(None, "x", 50.0, crate::text::Face::BOLD),
        45
    );
    let spec = Spec {
        weights: &[],
        ..spec
    };
    assert!(!build(&spec, Vec::new).unwrap().0.has_bold());
}

#[test]
fn a_family_picks_its_file_and_an_unknown_one_is_a_note() {
    let s = Scratch::new("spec");
    s.font("Brand-Regular.ttf");
    s.file(
        "Brand-Bold.ttf",
        &testfont::build_symbols_advance(['x'], 900),
    );
    let dirs = dirs(&s, &["."]);
    let spec = Spec {
        family: "Brand",
        weights: &[700],
        ..Spec::default()
    };
    let (text, note) = build(&spec, || dirs.clone()).unwrap();
    assert!(text.has_bold());
    assert_eq!(note, None);
    assert_eq!(text.measure(None, "3", 50.0), 30);
    // A family nobody installed: the default font and a note naming it (or
    // no default font on this machine: the error, not a panic).
    let spec = Spec {
        family: "ZZ No Such Family",
        ..Spec::default()
    };
    match build(&spec, || dirs.clone()) {
        Ok((_, note)) => assert!(note.unwrap().contains("ZZ No Such Family")),
        Err(error) => assert!(error.to_string().contains("no font")),
    }
    // A family whose file is not a font: a note too.
    s.file("Broken-Regular.ttf", b"not a font");
    let spec = Spec {
        family: "Broken",
        ..Spec::default()
    };
    match build(&spec, || dirs.clone()) {
        Ok((_, note)) => assert!(note.unwrap().contains("Broken")),
        Err(error) => assert!(error.to_string().contains("no font")),
    }
}

#[test]
fn a_given_file_beats_the_family() {
    let s = Scratch::new("beats");
    let given = s.font("Given.ttf");
    s.font("Brand-Regular.ttf");
    let spec = Spec {
        given: Some(&given),
        family: "Brand",
        ..Spec::default()
    };
    let (_, note) = build(&spec, || dirs(&s, &["."])).unwrap();
    assert_eq!(note, None);
}

#[test]
fn a_resolved_file_is_read_without_walking_a_directory() {
    let s = Scratch::new("file");
    let file = s.font("store/Brand-Regular.ttf");
    s.file(
        "store/Brand-Bold.ttf",
        &testfont::build_symbols_advance(['x'], 900),
    );
    let spec = Spec {
        file: Some(&file),
        family: "Brand",
        weights: &[700],
        ..Spec::default()
    };
    // The directories are never asked for: a file that loads ends the
    // search (the closure would fail the test).
    let (text, note) = build(&spec, || panic!("walked the font directories")).unwrap();
    assert_eq!(note, None);
    assert!(text.has_bold());
    assert_eq!(text.measure(None, "3", 50.0), 30);
}

#[test]
fn a_resolved_file_serves_a_family_no_directory_has() {
    // A look-carried font: in no font directory, so only the file finds it.
    let s = Scratch::new("carried");
    let file = s.font("look/Carried.ttf");
    let spec = Spec {
        file: Some(&file),
        family: "Carried Sans",
        ..Spec::default()
    };
    let (text, note) = build(&spec, || dirs(&s, &["empty"])).unwrap();
    assert_eq!(note, None);
    assert_eq!(text.measure(None, "3", 50.0), 30);
}

#[test]
fn a_given_font_beats_the_resolved_file() {
    let s = Scratch::new("given-file");
    let given = s.font("Given.ttf");
    let resolved = s.file("Resolved.ttf", b"not a font");
    let spec = Spec {
        given: Some(&given),
        file: Some(&resolved),
        ..Spec::default()
    };
    let (_, note) = build(&spec, || panic!("walked")).unwrap();
    assert_eq!(note, None);
}

#[test]
fn a_resolved_file_that_fails_falls_back_to_the_family_walk_with_a_note() {
    let s = Scratch::new("bad-file");
    let broken = s.file("gone/Brand.ttf", b"not a font");
    s.font("fonts/Brand-Regular.ttf");
    let spec = Spec {
        file: Some(&broken),
        family: "Brand",
        ..Spec::default()
    };
    let (text, note) = build(&spec, || dirs(&s, &["fonts"])).unwrap();
    // The directory copy was used, and the broken file is named.
    assert_eq!(text.measure(None, "3", 50.0), 30);
    let note = note.expect("a note");
    assert!(note.contains("Brand.ttf"), "{note}");
    assert!(note.contains("looking for `Brand` instead"), "{note}");
    // The family was found, so the default font is not claimed.
    assert!(!note.contains("default font"), "{note}");
    // A missing file too, with no family to fall back on: the default font
    // (or, where this machine has none, the error naming the file).
    let missing = s.0.join("missing.ttf");
    let spec = Spec {
        file: Some(&missing),
        ..Spec::default()
    };
    match build(&spec, Vec::new) {
        Ok((_, note)) => assert!(note.unwrap().contains("missing.ttf")),
        Err(error) => assert!(error.to_string().contains("missing.ttf"), "{error}"),
    }
}

#[test]
fn a_missing_family_with_no_default_font_names_the_family() {
    let message = crate::font::Error::NoneFound {
        named: vec!["the look's font `ZZ Family` has no .ttf or .otf file".to_owned()],
        tried: Vec::new(),
    }
    .to_string();
    assert!(message.contains("`ZZ Family`"), "{message}");
    assert!(message.contains("--font PATH"), "{message}");
}

/// A text built again from what the first build resolved (an app that
/// drops its text at idle and builds it for the next card) walks no
/// directory, and keeps the bold file the walk found in another folder.
#[test]
fn a_text_built_again_from_its_resolved_files_walks_nothing_and_keeps_its_bold() {
    let s = Scratch::new("again");
    let regular = s.font("regular/Brand-Regular.ttf");
    let bold = s.file(
        "bold/Brand-Bold.ttf",
        &testfont::build_symbols_advance(['x'], 900),
    );
    let spec = Spec {
        family: "Brand",
        weights: &[700],
        ..Spec::default()
    };
    let (text, note, resolved) = text_resolved_in(&spec, || dirs(&s, &["."])).unwrap();
    assert_eq!(note, None);
    assert!(text.has_bold());
    assert_eq!(
        resolved,
        Resolved {
            regular: regular.clone(),
            bold: Some(bold.clone()),
        }
    );
    let again = Spec {
        file: Some(&resolved.regular),
        bold_file: resolved.bold.as_deref(),
        ..spec
    };
    let (text, note, resolved_again) =
        text_resolved_in(&again, || panic!("walked the font directories")).unwrap();
    assert_eq!(note, None);
    assert!(text.has_bold(), "the bold found elsewhere is kept");
    assert_eq!(
        text.measure_face(None, "x", 50.0, crate::text::Face::BOLD),
        45
    );
    assert_eq!(resolved_again, resolved);
}

/// A resolved file that has since gone away is named as what it is, not
/// as a file the look named, and the family is looked for again.
#[test]
fn a_vanished_resolved_file_is_not_called_the_looks_own() {
    let s = Scratch::new("vanished");
    s.font("Brand-Regular.ttf");
    let gone = s.0.join("moved/Brand-Regular.ttf");
    let spec = Spec {
        file: Some(&gone),
        resolved: true,
        family: "Brand",
        ..Spec::default()
    };
    let (_, note, _) = text_resolved_in(&spec, || dirs(&s, &["."])).unwrap();
    let note = note.unwrap();
    assert!(
        note.starts_with("the font file found earlier for the look "),
        "{note}"
    );
    assert!(!note.contains("the look's font file"), "{note}");
    let named = Spec {
        resolved: false,
        ..spec
    };
    let (_, note, _) = text_resolved_in(&named, || dirs(&s, &["."])).unwrap();
    assert!(note.unwrap().starts_with("the look's font file "));
}

/// A NixOS-shaped `/etc/fonts` under `s`: `fonts.conf` including
/// `conf.d`, whose `00-nixos-cache.conf` names each of `packages` (paths
/// under `s`) as a `<dir>`, as `fonts.packages` does. Returns the main file.
fn nixos_fontconfig(s: &Scratch, packages: &[&str]) -> PathBuf {
    let root = s.0.display();
    let dirs: String = packages
        .iter()
        .map(|rel| format!("<dir>{root}/{rel}</dir>\n"))
        .collect();
    s.file(
        "etc/fonts/conf.d/00-nixos-cache.conf",
        format!("<?xml version='1.0'?>\n<fontconfig>\n<!-- Font directories -->\n{dirs}<cachedir>{root}/cache</cachedir>\n</fontconfig>\n").as_bytes(),
    );
    s.file(
        "etc/fonts/fonts.conf",
        format!("<?xml version='1.0'?>\n<fontconfig>\n<include ignore_missing=\"yes\">{root}/etc/fonts/conf.d</include>\n</fontconfig>\n").as_bytes(),
    )
}

/// The font directories of the NixOS-shaped tree, fontconfig's only, as
/// a machine with nothing in the usual places has.
fn nixos_dirs(main: &Path) -> Vec<PathBuf> {
    dirs_from(main, &Env::default())
}

/// The login screen's case on stock NixOS: no well-known file, no look
/// family, fonts only in `fonts.packages`. The default family is found
/// through fontconfig's configuration, with its bold beside it.
#[test]
fn with_no_well_known_file_the_default_family_comes_from_fontconfigs_dirs() {
    let s = Scratch::new("nixos-default");
    let regular = s.font("store/dejavu-fonts-2.37/share/fonts/truetype/DejaVuSans.ttf");
    s.file(
        "store/dejavu-fonts-2.37/share/fonts/truetype/DejaVuSans-Bold.ttf",
        &testfont::build_symbols_advance(['x'], 900),
    );
    let main = nixos_fontconfig(&s, &["store/unrelated-1.0", "store/dejavu-fonts-2.37"]);
    let spec = Spec {
        weights: &[700],
        ..Spec::default()
    };
    let (text, note, resolved) =
        text_resolved_with(&spec, &[], Vec::new, || nixos_dirs(&main)).unwrap();
    assert_eq!(resolved.regular, regular);
    assert_eq!(note, None);
    assert!(text.has_bold());
    assert_eq!(text.measure(None, "3", 50.0), 30);
}

#[test]
fn noto_sans_serves_when_there_is_no_dejavu() {
    let s = Scratch::new("nixos-noto");
    let regular = s.font("store/noto-fonts/share/fonts/noto/NotoSans[wdth,wght].ttf");
    let main = nixos_fontconfig(&s, &["store/noto-fonts"]);
    let (_, _, resolved) =
        text_resolved_with(&Spec::default(), &[], Vec::new, || nixos_dirs(&main)).unwrap();
    assert_eq!(resolved.regular, regular);
}

/// Which of the three sources gives the default font: a given file, a
/// well-known file, a default family in the directories; each present or
/// not. The first present wins, and the directories are listed only when
/// both before it are absent.
#[test]
fn the_default_font_comes_from_the_first_source_that_has_one() {
    let s = Scratch::new("matrix");
    let given = s.font("given/Given.ttf");
    let known = s.font("known/Known.ttf");
    let family = s.font("dirs/DejaVuSans.ttf");
    let known_str = known.to_str().unwrap();
    for (with_given, with_known, with_family) in [
        (true, true, true),
        (true, false, false),
        (false, true, true),
        (false, true, false),
        (false, false, true),
        (false, false, false),
    ] {
        let spec = Spec {
            given: with_given.then_some(given.as_path()),
            ..Spec::default()
        };
        let well_known: &[&str] = if with_known { &[known_str] } else { &[] };
        let walks = !with_given && !with_known;
        let dirs = || {
            assert!(walks, "walked with given {with_given}, known {with_known}");
            if with_family {
                vec![s.0.join("dirs")]
            } else {
                vec![s.0.join("given")]
            }
        };
        let more = || {
            assert!(
                walks,
                "read fontconfig with given {with_given}, known {with_known}"
            );
            Vec::new()
        };
        let got = text_resolved_with(&spec, well_known, dirs, more).map(|(_, _, r)| r.regular);
        let case = (with_given, with_known, with_family);
        match case {
            (true, _, _) => assert_eq!(got.unwrap(), given, "{case:?}"),
            (false, true, _) => assert_eq!(got.unwrap(), known, "{case:?}"),
            (false, false, true) => assert_eq!(got.unwrap(), family, "{case:?}"),
            (false, false, false) => {
                let error = got.unwrap_err();
                assert!(matches!(error, Error::NoneFound { .. }), "{error}");
                assert!(error.to_string().contains("--font PATH"), "{error}");
            }
        }
    }
}

#[test]
fn a_default_family_file_that_is_not_a_font_is_named_and_the_next_tried() {
    let s = Scratch::new("broken-default");
    s.file("fonts/DejaVuSans.ttf", b"not a font");
    let noto = s.font("fonts/NotoSans-Regular.ttf");
    let dirs = vec![s.0.join("fonts")];
    let (_, _, resolved) =
        text_resolved_with(&Spec::default(), &[], || dirs.clone(), Vec::new).unwrap();
    assert_eq!(resolved.regular, noto);
    std::fs::remove_file(&noto).unwrap();
    let error = text_resolved_with(&Spec::default(), &[], || dirs.clone(), Vec::new)
        .err()
        .expect("no font");
    assert!(
        error.to_string().contains("DejaVuSans.ttf: not a TrueType"),
        "{error}"
    );
}

/// A look whose family is not installed, on NixOS: the note names it, and
/// the default family from fontconfig's directories draws, with one listing
/// of the directories for both searches.
#[test]
fn a_missing_look_family_falls_back_to_the_default_family_with_a_note() {
    let s = Scratch::new("nixos-look");
    let regular = s.font("store/dejavu/share/fonts/truetype/DejaVuSans.ttf");
    let main = nixos_fontconfig(&s, &["store/dejavu"]);
    let spec = Spec {
        family: "ZZ Not Installed",
        ..Spec::default()
    };
    let (_, note, resolved) =
        text_resolved_with(&spec, &[], Vec::new, || nixos_dirs(&main)).unwrap();
    assert_eq!(resolved.regular, regular);
    let note = note.expect("a note");
    assert!(note.contains("ZZ Not Installed"), "{note}");
    assert!(note.ends_with("using the default font"), "{note}");
}

/// fontconfig's directories cost nothing when the usual ones have what is
/// looked for: the look's family, or a default family (Noto in the usual
/// directories beats DejaVu in fontconfig's). Read when they do not.
#[test]
fn fontconfigs_directories_are_read_only_when_the_usual_ones_miss() {
    let s = Scratch::new("lazy");
    let brand = s.font("usual/Brand-Regular.ttf");
    let noto = s.font("usual/NotoSans-Regular.ttf");
    let dejavu = s.font("fontconfig/DejaVuSans.ttf");
    let usual = || vec![s.0.join("usual")];
    let unread = || -> Vec<PathBuf> { panic!("read fontconfig's directories") };
    let spec = Spec {
        family: "Brand",
        ..Spec::default()
    };
    let (_, _, got) = text_resolved_with(&spec, &[], usual, unread).unwrap();
    assert_eq!(got.regular, brand);
    let (_, _, got) = text_resolved_with(&Spec::default(), &[], usual, unread).unwrap();
    assert_eq!(got.regular, noto);
    // The usual directories miss: fontconfig's are read, once for both
    // searches.
    let reads = std::cell::Cell::new(0);
    let more = || {
        reads.set(reads.get() + 1);
        vec![s.0.join("fontconfig"), s.0.join("usual")]
    };
    let spec = Spec {
        family: "DejaVu Sans",
        display: &[700],
        display_family: "DejaVu Sans",
        ..Spec::default()
    };
    let (_, _, got) = text_resolved_with(&spec, &[], Vec::new, more).unwrap();
    assert_eq!(got.regular, dejavu);
    assert_eq!(reads.get(), 1);
}

/// What the child run of
/// [`fontconfig_file_names_a_directory_the_production_search_reads`] is told.
const FC_CHILD: &str = "SCOOTUI_FONTCONFIG_TEST_EXPECT";

/// The production search (`text_resolved_in` with [`font_dirs`]) reads the
/// directories `$FONTCONFIG_FILE` names: a family installed only there is
/// found. In a child process, so that no other test sees the environment.
#[test]
fn fontconfig_file_names_a_directory_the_production_search_reads() {
    if let Some(expect) = std::env::var_os(FC_CHILD) {
        let spec = Spec {
            family: "ZZ Fontconfig Only Sans",
            ..Spec::default()
        };
        let (_, note, got) = text_resolved_in(&spec, font_dirs).unwrap();
        assert_eq!(got.regular, PathBuf::from(expect), "{note:?}");
        assert_eq!(note, None);
        return;
    }
    let s = Scratch::new("fc-file");
    let font = s.font("only-here/ZZFontconfigOnlySans-Regular.ttf");
    let conf = s.file(
        "fonts.conf",
        format!(
            "<fontconfig><dir>{}</dir></fontconfig>",
            s.0.join("only-here").display()
        )
        .as_bytes(),
    );
    let name = concat!(
        module_path!(),
        "::fontconfig_file_names_a_directory_the_production_search_reads"
    );
    let name = name.split_once("::").map_or(name, |(_, rest)| rest);
    let out = std::process::Command::new(std::env::current_exe().expect("this test binary"))
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(FC_CHILD, &font)
        .env("FONTCONFIG_FILE", &conf)
        .env("HOME", s.0.join("home"))
        .env("XDG_DATA_DIRS", s.0.join("data"))
        .env_remove("XDG_DATA_HOME")
        .env_remove("USER")
        .output()
        .expect("runs the child");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains("1 passed"),
        "the child failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// What the child runs of [`the_bars_text_reads_fontconfigs_directories`]
/// are told: whether a font is to be found.
const TEXT_CHILD: &str = "SCOOTUI_FONTCONFIG_TEXT_TEST_EXPECT";

/// The bar's text (`text`, through `text_in`) falls back on fontconfig's
/// directories: with no well-known file and nothing in the usual
/// directories, a default family that only `$FONTCONFIG_FILE` names is
/// found, and a configuration that names no directory finds nothing. In a
/// child process, so that no other test sees the environment.
#[test]
fn the_bars_text_reads_fontconfigs_directories() {
    if let Some(expect) = std::env::var_os(TEXT_CHILD) {
        let got = text_in(None, &[], &[], Vec::new);
        if expect == "found" {
            let text = got.expect("the default family from fontconfig's directories");
            assert_eq!(text.measure(None, "3", 50.0), 30);
        } else {
            let error = got.err().expect("no font");
            assert!(matches!(error, Error::NoneFound { .. }), "{error}");
        }
        return;
    }
    let s = Scratch::new("fc-text");
    s.font("only-here/DejaVuSans.ttf");
    let names = s.file(
        "names.conf",
        format!(
            "<fontconfig><dir>{}</dir></fontconfig>",
            s.0.join("only-here").display()
        )
        .as_bytes(),
    );
    let none = s.file("none.conf", b"<fontconfig></fontconfig>");
    let name = concat!(
        module_path!(),
        "::the_bars_text_reads_fontconfigs_directories"
    );
    let name = name.split_once("::").map_or(name, |(_, rest)| rest);
    for (conf, expect) in [(&names, "found"), (&none, "none")] {
        let out = std::process::Command::new(std::env::current_exe().expect("this test binary"))
            .args([name, "--exact", "--nocapture", "--test-threads=1"])
            .env(TEXT_CHILD, expect)
            .env("FONTCONFIG_FILE", conf)
            .env_remove("FONTCONFIG_PATH")
            .env("HOME", s.0.join("home"))
            .output()
            .expect("runs the child");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && stdout.contains("1 passed"),
            "{expect}: the child failed:\n{stdout}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
