//! `scoot-look validate` refuses a look whose own `[wallpaper] image` is a
//! relative path that is not a regular file inside the look directory:
//! missing, a directory, or a symlink at any component (the rule static
//! leaves follow). A URL image, a color wallpaper and an inherited one are
//! not looked for on disk.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const HEAD: &str = r##"
schema = 1
name = "look-a"
title = "Look A"
description = "Slate navy."
polarity = "dark"
license = "MIT"

[palette]
background = "#2B3648"
foreground = "#F6EEDC"
dim = "#9C8B95"
accent = "#FFA45C"
urgent = "#E87F6A"

[fonts]
ui = "DroidSansM Nerd Font Propo"
sans = "DejaVu Sans"
mono = "FiraCode Nerd Font"
size = 10

[shape]
radius = 14
ring-width = 2

[cursor]
theme = "Mocu"
size = 24
accent = "#FF9A49"
"##;

const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// A look at `<root>/look-a` whose manifest ends with `wallpaper`.
fn look(root: &Path, wallpaper: &str) -> PathBuf {
    let look = root.join("look-a");
    std::fs::create_dir_all(&look).expect("look dir");
    std::fs::write(look.join("look.toml"), format!("{HEAD}\n{wallpaper}")).expect("manifest");
    look
}

/// An `extends` child at `<root>/look-a`, with `rest` appended.
fn child(root: &Path, rest: &str) -> PathBuf {
    let look = root.join("look-a");
    std::fs::create_dir_all(&look).expect("look dir");
    let manifest = format!(
        "schema = 1\nname = \"look-a\"\ntitle = \"Look A\"\ndescription = \"A child.\"\n\
         license = \"MIT\"\nextends = \"afterglow\"\n{rest}"
    );
    std::fs::write(look.join("look.toml"), manifest).expect("manifest");
    look
}

fn validate(look: &Path, origin: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scoot-look"))
        .arg("validate")
        .arg(look)
        .args(["--origin", origin])
        .output()
        .expect("runs")
}

fn assert_valid(look: &Path, label: &str) {
    for origin in ["user", "shipped"] {
        let out = validate(look, origin);
        assert!(out.status.success(), "{label} [{origin}]: {out:?}");
        assert!(
            String::from_utf8_lossy(&out.stdout).starts_with("valid:"),
            "{label} [{origin}]: {out:?}"
        );
    }
}

/// Refused with an `error:` line naming `wallpaper.image` and `path`, and
/// no `valid:` line, for both origins.
fn assert_refused(look: &Path, path: &str, label: &str) {
    for origin in ["user", "shipped"] {
        let out = validate(look, origin);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{label} [{origin}]: {out:?}");
        assert!(
            stderr
                .lines()
                .any(|l| l.starts_with("error: wallpaper.image") && l.contains(path)),
            "{label} [{origin}]: {stderr}"
        );
        assert!(
            !String::from_utf8_lossy(&out.stdout).contains("valid:"),
            "{label} [{origin}]: {out:?}"
        );
    }
}

#[test]
fn a_missing_wallpaper_image_is_refused() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(root.path(), "[wallpaper]\nimage = \"wallpaper.webp\"\n");
    assert_refused(&dir, "wallpaper.webp", "missing");

    let root = tempfile::tempdir().expect("scratch");
    let dir = look(root.path(), "[wallpaper]\nimage = \"img/wallpaper.webp\"\n");
    assert_refused(&dir, "img/wallpaper.webp", "missing parent directory");

    // A regular file where the parent directory belongs.
    std::fs::write(dir.join("img"), "x").expect("file");
    assert_refused(&dir, "img/wallpaper.webp", "file in place of the parent");
}

#[test]
fn a_directory_named_as_the_wallpaper_image_is_refused() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(root.path(), "[wallpaper]\nimage = \"wallpaper.webp\"\n");
    std::fs::create_dir(dir.join("wallpaper.webp")).expect("dir");
    assert_refused(&dir, "wallpaper.webp", "directory");
}

#[test]
fn a_symlinked_wallpaper_image_is_refused_whatever_it_points_at() {
    for case in [
        "to a file in the look",
        "to a file outside the look",
        "dangling",
        "through a symlinked directory",
    ] {
        let root = tempfile::tempdir().expect("scratch");
        let outside = root.path().join("outside.webp");
        std::fs::write(&outside, "x").expect("outside file");
        let (image, dir) = if case == "through a symlinked directory" {
            let dir = look(root.path(), "[wallpaper]\nimage = \"img/wallpaper.webp\"\n");
            let real = root.path().join("real-img");
            std::fs::create_dir(&real).expect("real dir");
            std::fs::write(real.join("wallpaper.webp"), "x").expect("image");
            symlink(&real, dir.join("img")).expect("link");
            ("img/wallpaper.webp", dir)
        } else {
            let dir = look(root.path(), "[wallpaper]\nimage = \"wallpaper.webp\"\n");
            let target = match case {
                "to a file in the look" => {
                    std::fs::write(dir.join("real.webp"), "x").expect("image");
                    dir.join("real.webp")
                }
                "to a file outside the look" => outside.clone(),
                _ => dir.join("missing.webp"),
            };
            symlink(&target, dir.join("wallpaper.webp")).expect("link");
            ("wallpaper.webp", dir)
        };
        assert_refused(&dir, image, case);
    }
}

#[test]
fn a_regular_wallpaper_image_inside_the_look_validates() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(root.path(), "[wallpaper]\nimage = \"wallpaper.webp\"\n");
    std::fs::write(dir.join("wallpaper.webp"), "x").expect("image");
    assert_valid(&dir, "top level");

    let root = tempfile::tempdir().expect("scratch");
    let dir = look(root.path(), "[wallpaper]\nimage = \"img/wallpaper.webp\"\n");
    std::fs::create_dir(dir.join("img")).expect("img");
    std::fs::write(dir.join("img/wallpaper.webp"), "x").expect("image");
    assert_valid(&dir, "in a subdirectory");
}

#[test]
fn a_url_wallpaper_is_not_looked_for_on_disk() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(
        root.path(),
        &format!(
            "[wallpaper]\nimage = \"https://example.com/wallpaper.webp\"\nsha256 = \"{SHA}\"\n"
        ),
    );
    assert_valid(&dir, "https image");
}

#[test]
fn a_color_or_inherited_wallpaper_needs_no_file() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(root.path(), "[wallpaper]\ncolor = \"#2B3648\"\n");
    assert_valid(&dir, "color");

    let root = tempfile::tempdir().expect("scratch");
    let dir = child(root.path(), "");
    assert_valid(&dir, "extends child without [wallpaper]");
}

#[test]
fn an_extends_child_with_its_own_wallpaper_image_is_checked() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = child(root.path(), "\n[wallpaper]\nimage = \"wallpaper.webp\"\n");
    assert_refused(&dir, "wallpaper.webp", "extends child, own image missing");
    std::fs::write(dir.join("wallpaper.webp"), "x").expect("image");
    assert_valid(&dir, "extends child, own image present");
}

#[test]
fn a_path_the_grammar_refuses_is_never_probed() {
    for image in ["../outside.webp", "/etc/outside.webp"] {
        let root = tempfile::tempdir().expect("scratch");
        // The file exists where the escaping path points, so only a probe
        // outside the look could make the wallpaper check pass or fail.
        std::fs::write(root.path().join("outside.webp"), "x").expect("outside");
        let dir = look(root.path(), &format!("[wallpaper]\nimage = \"{image}\"\n"));
        let out = validate(&dir, "user");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{image}: {out:?}");
        let wallpaper_errors: Vec<_> = stderr
            .lines()
            .filter(|l| l.starts_with("error: wallpaper.image"))
            .collect();
        assert_eq!(wallpaper_errors.len(), 1, "{image}: {stderr}");
        assert!(
            ["missing", "regular file", "symlink"]
                .iter()
                .all(|w| !wallpaper_errors[0].contains(w)),
            "{image}: only the grammar error: {stderr}"
        );
    }
}

// The other files a look's wallpaper names: each variant's image beside
// the base image, each `aspects` shape after the first beside the base and
// beside each variant (`<stem>.<W>x<H>.<ext>`), and `[apps.scoot]
// "wallpaper.image"`. Each follows the base image's rule.

/// Refused with an `error:` line starting with `field` and naming `path`,
/// and no `valid:` line, for both origins.
fn assert_refused_at(look: &Path, field: &str, path: &str, label: &str) {
    for origin in ["user", "shipped"] {
        let out = validate(look, origin);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{label} [{origin}]: {out:?}");
        assert!(
            stderr
                .lines()
                .any(|l| l.starts_with(&format!("error: {field}")) && l.contains(path)),
            "{label} [{origin}]: {stderr}"
        );
        assert!(
            !String::from_utf8_lossy(&out.stdout).contains("valid:"),
            "{label} [{origin}]: {out:?}"
        );
    }
}

/// The ways a named file can fail to be a regular file in the look: each
/// leaves `rel` (inside `dir`) as something other than a regular file.
const NOT_A_FILE: [&str; 4] = [
    "missing",
    "a directory",
    "a symlink to a file",
    "dangling symlink",
];

fn break_file(dir: &Path, rel: &str, how: &str) {
    let path = dir.join(rel);
    let _ = std::fs::remove_file(&path);
    match how {
        "missing" => {}
        "a directory" => std::fs::create_dir(&path).expect("dir"),
        "a symlink to a file" => {
            let real = dir.join("real-target.webp");
            std::fs::write(&real, "x").expect("target");
            symlink(&real, &path).expect("link");
        }
        _ => symlink(dir.join("nowhere.webp"), &path).expect("link"),
    }
}

fn touch(dir: &Path, rels: &[&str]) {
    for rel in rels {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("parent dir");
        std::fs::write(path, "x").expect("file");
    }
}

const NIGHT: &str = "[wallpaper]\nimage = \"wallpaper.webp\"\n\n\
                     [wallpaper.variant.night]\nimage = \"wallpaper.night.webp\"\ntime = \"night\"\n";

#[test]
fn a_wallpaper_variant_that_is_not_a_regular_file_is_refused() {
    for how in NOT_A_FILE {
        let root = tempfile::tempdir().expect("scratch");
        let dir = look(root.path(), NIGHT);
        touch(&dir, &["wallpaper.webp"]);
        break_file(&dir, "wallpaper.night.webp", how);
        assert_refused_at(
            &dir,
            "wallpaper.variant.night.image",
            "wallpaper.night.webp",
            how,
        );
    }
}

#[test]
fn a_wallpaper_variant_is_looked_for_beside_the_base_image() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(
        root.path(),
        "[wallpaper]\nimage = \"img/wallpaper.webp\"\n\n\
         [wallpaper.variant.night]\nimage = \"wallpaper.night.webp\"\ntime = \"night\"\n",
    );
    // At the look's top level, not beside the base in img/.
    touch(&dir, &["img/wallpaper.webp", "wallpaper.night.webp"]);
    assert_refused_at(
        &dir,
        "wallpaper.variant.night.image",
        "img/wallpaper.night.webp",
        "variant outside the base's directory",
    );
    touch(&dir, &["img/wallpaper.night.webp"]);
    assert_valid(&dir, "variant beside the base in img/");
}

#[test]
fn a_regular_wallpaper_variant_validates() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(root.path(), NIGHT);
    touch(&dir, &["wallpaper.webp", "wallpaper.night.webp"]);
    assert_valid(&dir, "variant present");
}

const ASPECTS: &str = "[wallpaper]\nimage = \"wallpaper.webp\"\naspects = \"16:9, 21:9 ,9:16\"\n\n\
                       [wallpaper.variant.night]\nimage = \"wallpaper.night.webp\"\ntime = \"night\"\n";

const ASPECT_FILES: [&str; 6] = [
    "wallpaper.webp",
    "wallpaper.21x9.webp",
    "wallpaper.9x16.webp",
    "wallpaper.night.webp",
    "wallpaper.night.21x9.webp",
    "wallpaper.night.9x16.webp",
];

#[test]
fn an_aspect_file_that_is_not_a_regular_file_is_refused() {
    for broken in &ASPECT_FILES[1..] {
        if broken == &"wallpaper.night.webp" {
            continue;
        }
        for how in NOT_A_FILE {
            let root = tempfile::tempdir().expect("scratch");
            let dir = look(root.path(), ASPECTS);
            touch(&dir, &ASPECT_FILES);
            break_file(&dir, broken, how);
            assert_refused_at(
                &dir,
                "wallpaper.aspects",
                broken,
                &format!("{broken} {how}"),
            );
        }
    }
}

#[test]
fn every_aspect_file_present_validates_and_the_first_aspect_is_the_image_itself() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(root.path(), ASPECTS);
    // No `wallpaper.16x9.webp` nor `wallpaper.night.16x9.webp`: the first
    // aspect is the image's own.
    touch(&dir, &ASPECT_FILES);
    assert_valid(&dir, "every aspect file present");
}

const APP_IMAGE: &str = "[wallpaper]\ncolor = \"#2B3648\"\n\n\
                         [apps.scoot]\n\"wallpaper.image\" = \"img/nope.webp\"\n";

#[test]
fn an_app_wallpaper_image_that_is_not_a_regular_file_is_refused() {
    for how in NOT_A_FILE {
        let root = tempfile::tempdir().expect("scratch");
        let dir = look(root.path(), APP_IMAGE);
        std::fs::create_dir(dir.join("img")).expect("img");
        break_file(&dir, "img/nope.webp", how);
        assert_refused_at(&dir, "apps.scoot[wallpaper.image]", "img/nope.webp", how);
    }
}

#[test]
fn a_regular_app_wallpaper_image_validates() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(root.path(), APP_IMAGE);
    touch(&dir, &["img/nope.webp"]);
    assert_valid(&dir, "app image present");
}

/// Error lines of `validate --origin user` that start with `field`.
fn errors_at(look: &Path, field: &str) -> Vec<String> {
    let out = validate(look, "user");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| l.starts_with(&format!("error: {field}")))
        .map(str::to_owned)
        .collect()
}

fn assert_only_grammar(look: &Path, field: &str, label: &str) {
    let errors = errors_at(look, field);
    assert!(!errors.is_empty(), "{label}: no {field} error");
    for line in &errors {
        assert!(
            ["missing from", "not a regular file", "symlink"]
                .iter()
                .all(|w| !line.contains(w)),
            "{label}: probed on disk: {errors:?}"
        );
    }
}

/// Today `validate` stops at the grammar errors before any file is
/// probed, so this pins the outcome end to end rather than the guard in
/// `wallpaper_files_errors` itself: it fails if a refused path ever gets a
/// file error, whichever layer lets it through.
#[test]
fn a_side_file_path_the_grammar_refuses_is_never_probed() {
    // A variant name the grammar refuses, with the file where it points.
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(
        root.path(),
        "[wallpaper]\nimage = \"wallpaper.webp\"\n\n\
         [wallpaper.variant.night]\nimage = \"../outside.webp\"\ntime = \"night\"\n",
    );
    touch(&dir, &["wallpaper.webp"]);
    assert_only_grammar(&dir, "wallpaper.variant.night", "escaping variant");

    // Variants and aspects beside a base the grammar refuses: nothing
    // beside it is looked for.
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(
        root.path(),
        "[wallpaper]\nimage = \"../wallpaper.webp\"\naspects = \"16:9,21:9\"\n\n\
         [wallpaper.variant.night]\nimage = \"wallpaper.night.webp\"\ntime = \"night\"\n",
    );
    let errors = errors_at(&dir, "wallpaper.");
    assert!(
        errors.iter().all(|l| !l.contains("missing from")),
        "beside a refused base: {errors:?}"
    );

    // An `aspects` list that does not parse, and one beside a color.
    for wallpaper in [
        "[wallpaper]\nimage = \"wallpaper.webp\"\naspects = \"16:9,abc\"\n",
        "[wallpaper]\ncolor = \"#2B3648\"\naspects = \"16:9,21:9\"\n",
    ] {
        let root = tempfile::tempdir().expect("scratch");
        let dir = look(root.path(), wallpaper);
        touch(&dir, &["wallpaper.webp"]);
        assert_only_grammar(&dir, "wallpaper.aspects", wallpaper);
    }

    // `[apps.scoot]` values the allowlist refuses.
    for value in ["https://example.com/x.webp", "../outside.webp", "look.toml"] {
        let root = tempfile::tempdir().expect("scratch");
        let dir = look(
            root.path(),
            &format!(
                "[wallpaper]\ncolor = \"#2B3648\"\n\n[apps.scoot]\n\"wallpaper.image\" = \"{value}\"\n"
            ),
        );
        assert_only_grammar(&dir, "apps.scoot[wallpaper.image]", value);
    }
}
