//! `scoot-look build` renders `[apps.scoot] "wallpaper.image"` as the
//! absolute path of that file inside the look directory it builds, the
//! file `validate` checks. An override it cannot place renders nothing
//! (the look's own image stands) with a warning, never a relative path and
//! never a failed build.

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
ui = "DejaVu Sans"
sans = "DejaVu Sans"
mono = "DejaVu Sans Mono"
size = 10

[shape]
radius = 14
ring-width = 2

[cursor]
theme = "Mocu"
size = 24

[apps.scoot]
"wallpaper.image" = "alt.png"

[wallpaper]
image = "wallpaper.png"
mode = "fill"
"##;

/// `<root>/look-a` with the manifest and `files` (each an empty file).
fn look(root: &Path, files: &[&str]) -> PathBuf {
    let dir = root.join("look-a");
    std::fs::create_dir_all(&dir).expect("look dir");
    std::fs::write(dir.join("look.toml"), HEAD).expect("manifest");
    for file in files {
        std::fs::write(dir.join(file), b"\x89PNG\r\n\x1a\n").expect("an image");
    }
    dir
}

fn build(look: &Path, out: &Path) -> Output {
    let base = std::fs::canonicalize(look.join("wallpaper.png")).expect("the base image");
    Command::new(env!("CARGO_BIN_EXE_scoot-look"))
        .arg("build")
        .arg(look)
        .arg("--out")
        .arg(out)
        .arg("--wallpaper-abs")
        .arg(base)
        .output()
        .expect("runs")
}

fn rendered_image(out: &Path) -> String {
    let text = std::fs::read_to_string(out.join("scoot.toml")).expect("scoot.toml");
    let parsed: toml::Table = toml::from_str(&text).expect("reparses");
    parsed["wallpaper"]["image"]
        .as_str()
        .expect("an image")
        .to_owned()
}

#[test]
fn build_renders_the_app_wallpaper_image_inside_the_look_dir() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(root.path(), &["wallpaper.png", "alt.png"]);
    let out = root.path().join("out");
    let result = build(&dir, &out);
    assert!(result.status.success(), "{result:?}");
    let want = std::fs::canonicalize(dir.join("alt.png")).expect("alt.png");
    assert_eq!(rendered_image(&out), want.to_str().expect("utf-8"));
}

#[test]
fn build_leaves_out_an_app_wallpaper_image_it_cannot_find_and_warns() {
    let root = tempfile::tempdir().expect("scratch");
    let dir = look(root.path(), &["wallpaper.png"]);
    let out = root.path().join("out");
    let result = build(&dir, &out);
    assert!(result.status.success(), "{result:?}");
    let base = std::fs::canonicalize(dir.join("wallpaper.png")).expect("base");
    assert_eq!(rendered_image(&out), base.to_str().expect("utf-8"));
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("warning:") && stderr.contains("alt.png"),
        "{stderr}"
    );
}
