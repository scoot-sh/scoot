use std::path::{Path, PathBuf};

use scoot_look::Origin;
use scoot_look::catalog::discover_ordered;

use super::{load, wallpaper_file};

/// The repository's shipped looks.
fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks")
}

fn look_toml(name: &str, extra: &str) -> String {
    format!(
        "schema = 1\nname = \"{name}\"\ntitle = \"T {name}\"\ndescription = \"d\"\npolarity = \"dark\"\nlicense = \"MIT\"\n\n[palette]\nbackground = \"#2B3648\"\nforeground = \"#F6EEDC\"\ndim = \"#9C8B95\"\naccent = \"#FFA45C\"\nurgent = \"#E87F6A\"\n\n[fonts]\nui = \"DejaVu Sans\"\nsans = \"DejaVu Sans\"\nmono = \"DejaVu Sans Mono\"\nsize = 10\n\n[shape]\nradius = 14\nring-width = 2\n\n[cursor]\ntheme = \"Mocu\"\nsize = 24\n{extra}"
    )
}

#[test]
fn every_shipped_look_loads_with_its_wallpaper_file() {
    let catalog = discover_ordered(&[(shipped(), Origin::Shipped)]);
    let (looks, notes) = load(&catalog);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(looks.len(), catalog.entries.len());
    assert!(looks.len() >= 8);
    for look in &looks {
        let file = look
            .wallpaper
            .as_ref()
            .unwrap_or_else(|| panic!("{} has a wallpaper", look.name));
        assert!(file.is_file(), "{}", file.display());
        assert!(
            !look.title.is_empty() && !look.description.is_empty(),
            "{}",
            look.name
        );
        assert!(look.radius <= 64 && look.ring_width <= 16);
    }
    let linen = looks.iter().find(|l| l.name == "linen").expect("linen");
    assert!(!linen.dark, "linen is light");
}

#[test]
fn a_wallpaper_is_inherited_and_never_leaves_its_look() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = dir.path();
    let base = root.join("base");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(
        base.join("look.toml"),
        look_toml(
            "base",
            "[wallpaper]\nimage = \"w.png\"\nmode = \"fill\"\nfill = \"#112233\"\n",
        ),
    )
    .unwrap();
    std::fs::write(base.join("w.png"), b"not really").unwrap();
    let child = root.join("child");
    std::fs::create_dir_all(&child).unwrap();
    std::fs::write(
        child.join("look.toml"),
        look_toml("child", "").replace("schema = 1\n", "schema = 1\nextends = \"base\"\n"),
    )
    .unwrap();
    // A wallpaper naming a file outside its own directory.
    let escape = root.join("escape");
    std::fs::create_dir_all(&escape).unwrap();
    std::fs::write(
        escape.join("look.toml"),
        look_toml("escape", "[wallpaper]\nimage = \"../base/w.png\"\n"),
    )
    .unwrap();
    // A symlink inside pointing out.
    let link = root.join("link");
    std::fs::create_dir_all(&link).unwrap();
    std::os::unix::fs::symlink(base.join("w.png"), link.join("w.png")).unwrap();
    std::fs::write(
        link.join("look.toml"),
        look_toml("link", "[wallpaper]\nimage = \"w.png\"\n"),
    )
    .unwrap();
    // A file that is not there.
    let gone = root.join("gone");
    std::fs::create_dir_all(&gone).unwrap();
    std::fs::write(
        gone.join("look.toml"),
        look_toml("gone", "[wallpaper]\nimage = \"missing.webp\"\n"),
    )
    .unwrap();
    let catalog = discover_ordered(&[(root.to_owned(), Origin::User)]);
    assert!(wallpaper_file(&catalog, "base").is_some());
    assert_eq!(
        wallpaper_file(&catalog, "child"),
        wallpaper_file(&catalog, "base"),
        "inherited from the base"
    );
    assert_eq!(wallpaper_file(&catalog, "escape"), None);
    assert_eq!(wallpaper_file(&catalog, "link"), None);
    assert_eq!(wallpaper_file(&catalog, "gone"), None);
    assert_eq!(wallpaper_file(&catalog, "nobody"), None);
    // Every look still loads: a missing wallpaper shows the fill.
    let (looks, notes) = load(&catalog);
    assert!(notes.is_empty(), "{notes:?}");
    let gone = looks.iter().find(|l| l.name == "gone").expect("gone loads");
    assert_eq!(gone.wallpaper, None);
    let base = looks.iter().find(|l| l.name == "base").expect("base");
    assert_eq!(base.fill.to_string(), "#112233");
}
