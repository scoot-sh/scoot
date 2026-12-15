//! `install` refuses a look whose variant image, `aspects` file or
//! `[apps.scoot]` image is not a regular file in it, as `validate` does,
//! and leaves nothing behind; a look carrying every file installs.

use std::path::Path;

use super::super::apply::ProdChecks;
use super::super::install_dir_into;
use super::{PNG, ScriptedNet, empty_catalog, manifest};

/// `parent/<name>` with an image wallpaper, a variant, two aspects and an
/// `[apps.scoot]` image, plus `files` as PNGs.
fn source(parent: &Path, name: &str, files: &[&str]) -> std::path::PathBuf {
    let dir = parent.join(name);
    std::fs::create_dir_all(&dir).expect("a source look");
    let text = format!(
        "{}\n[apps.scoot]\n\"wallpaper.image\" = \"alt.png\"\n\n[wallpaper]\n\
         image = \"wallpaper.png\"\nmode = \"fill\"\naspects = \"16:9, 21:9\"\n\n\
         [wallpaper.variant.dusk]\nimage = \"dusk.png\"\ntime = \"dusk\"\n",
        manifest(name).trim_end()
    );
    std::fs::write(dir.join("look.toml"), text).expect("a manifest");
    for file in files {
        std::fs::write(dir.join(file), PNG).expect("an image");
    }
    dir
}

const ALL: &[&str] = &[
    "wallpaper.png",
    "wallpaper.21x9.png",
    "dusk.png",
    "dusk.21x9.png",
    "alt.png",
];

#[test]
fn install_refuses_a_look_missing_a_variant_aspect_or_app_image_and_lands_nothing() {
    for missing in ["dusk.png", "wallpaper.21x9.png", "dusk.21x9.png", "alt.png"] {
        let root = tempfile::tempdir().expect("a scratch tree");
        let files: Vec<&str> = ALL.iter().copied().filter(|f| *f != missing).collect();
        let src = source(&root.path().join("src"), "handed-over", &files);
        let dest = root.path().join("installed-looks");
        let error = install_dir_into(
            &src,
            &dest,
            &empty_catalog(),
            &ProdChecks::none(),
            false,
            &ScriptedNet::failing(),
        )
        .expect_err("a missing wallpaper file refuses the install");
        assert!(
            error.starts_with("refused:") && error.contains(&format!("`{missing}`")),
            "{missing}: {error}"
        );
        let left: Vec<_> = std::fs::read_dir(&dest)
            .map(|entries| entries.flatten().map(|e| e.file_name()).collect())
            .unwrap_or_default();
        assert!(
            left.is_empty(),
            "{missing}: a refused install left {left:?}"
        );
    }
}

#[test]
fn install_lands_a_look_carrying_every_wallpaper_file() {
    let root = tempfile::tempdir().expect("a scratch tree");
    let src = source(&root.path().join("src"), "handed-over", ALL);
    let dest = root.path().join("installed-looks");
    let report = install_dir_into(
        &src,
        &dest,
        &empty_catalog(),
        &ProdChecks::none(),
        false,
        &ScriptedNet::failing(),
    )
    .expect("a look with every file installs");
    for file in ALL {
        assert!(report.dir.join(file).is_file(), "{file} landed");
    }
}
