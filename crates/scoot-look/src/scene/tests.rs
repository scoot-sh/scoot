use std::path::PathBuf;

use super::*;

fn repo_looks() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../looks")
}

#[test]
fn a_scene_names_its_subjects_side() {
    assert_eq!(
        parse_composition(r#"{"composition":"left"}"#),
        Some(Composition::Left)
    );
    assert_eq!(
        parse_composition(r#"{"composition":"right"}"#),
        Some(Composition::Right)
    );
    assert_eq!(
        parse_composition(r#"{"composition":"center"}"#),
        Some(Composition::Center)
    );
}

#[test]
fn a_scene_without_a_composition_reads_as_right() {
    assert_eq!(
        parse_composition(r#"{"version":1,"layers":[]}"#),
        Some(Composition::Right)
    );
}

#[test]
fn a_broken_scene_names_no_subject() {
    for text in [
        "",
        "not json",
        "[]",
        r#""left""#,
        r#"{"composition":"top"}"#,
        r#"{"composition":3}"#,
        r#"{"composition":null}"#,
    ] {
        assert_eq!(parse_composition(text), None, "{text:?}");
    }
}

#[test]
fn an_image_with_no_scene_beside_it_names_no_subject() {
    let dir = std::env::temp_dir().join(format!("scoot-look-scene-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("photo.jpg");
    assert_eq!(composition_beside(&image), None);
    std::fs::write(dir.join(SCENE_FILE), r#"{"composition":"left"}"#).unwrap();
    assert_eq!(composition_beside(&image), Some(Composition::Left));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_shipped_looks_put_the_lock_text_opposite_their_subject() {
    let mut seen = 0;
    for entry in std::fs::read_dir(repo_looks()).unwrap() {
        let dir = entry.unwrap().path();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        if !dir.join(SCENE_FILE).is_file() {
            // A photo look has no scene to name its subject, so it picks
            // the lock's side itself.
            if dir.join("credits.json").is_file() {
                let toml = std::fs::read_to_string(dir.join("look.toml")).unwrap();
                let lock = toml.split("[apps.scootlock]").nth(1).unwrap_or("");
                let lock = lock.split("\n[").next().unwrap_or("");
                assert!(
                    lock.contains("text-side = "),
                    "{name}: a photo look sets [apps.scootlock] text-side"
                );
            }
            continue;
        }
        seen += 1;
        let composition = composition_beside(&dir.join("wallpaper.webp"));
        let expected = match name.as_str() {
            "frostline" | "sumi" => Composition::Left,
            _ => Composition::Right,
        };
        assert_eq!(composition, Some(expected), "{name}");
    }
    assert!(seen >= 6, "found {seen} shipped scenes");
}
