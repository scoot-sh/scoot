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
