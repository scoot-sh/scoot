//! `new` tests: the manifest written, and every refusal. Hermetic: the
//! parent directory is pinned to a tempdir, so no test touches the real
//! home or data dirs.

use std::path::PathBuf;

use scoot_look::Origin;
use scoot_look::catalog::discover_ordered;

use super::{create_from_image_into, create_new_into};

/// A minimal valid base look.
fn look_toml(name: &str) -> String {
    format!(
        r##"
schema = 1
name = "{name}"
title = "Test {name}"
description = "A test look."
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

[wallpaper]
color = "#2B3648"
mode = "fill"
"##
    )
}

fn scratch(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("scoot-look-new-{tag}-{}-", std::process::id()))
        .tempdir()
        .expect("a scratch dir")
}

fn write_look(dir: &std::path::Path, name: &str) -> PathBuf {
    let look = dir.join(name);
    std::fs::create_dir_all(&look).expect("a look dir");
    std::fs::write(look.join("look.toml"), look_toml(name)).expect("a look.toml");
    look
}

#[test]
fn new_writes_an_extending_manifest() {
    let scratch = scratch("manifest");
    let shipped = scratch.path().join("shipped");
    write_look(&shipped, "look-a");
    let catalog = discover_ordered(&[(shipped, Origin::Shipped)]);
    let parent = scratch.path().join("user-looks");
    let dir = create_new_into("my-look", "look-a", &catalog, &parent).expect("a new look");
    assert_eq!(dir, parent.join("my-look"));
    let text = std::fs::read_to_string(dir.join("look.toml")).expect("a manifest");
    assert!(text.contains("name = \"my-look\""), "{text}");
    assert!(text.contains("extends = \"look-a\""), "{text}");
    // The manifest parses, names its directory, and resolves its base
    // through the catalog.
    let raw = scoot_look::parse_look_toml(text.as_bytes()).expect("it parses");
    assert!(
        scoot_look::check_name_matches_dir(&raw, "my-look").is_none(),
        "the name matches the directory"
    );
    let mut sources = catalog.sources();
    sources.insert(raw.name.clone(), (raw, Origin::User));
    scoot_look::resolve(&sources, "my-look").expect("the base resolves");
}

#[test]
fn new_chains_onto_a_user_look() {
    let scratch = scratch("chain");
    let shipped = scratch.path().join("shipped");
    write_look(&shipped, "look-a");
    let catalog = discover_ordered(&[(shipped, Origin::Shipped)]);
    let parent = scratch.path().join("user-looks");
    create_new_into("my-look", "look-a", &catalog, &parent).expect("a first look");
    // A look made with `new` is user-authored, so it can be the next
    // `new`'s base: rebuild the catalog over the parent dir.
    let catalog = discover_ordered(&[
        (parent.clone(), Origin::User),
        (scratch.path().join("shipped"), Origin::Shipped),
    ]);
    let dir = create_new_into("my-look-2", "my-look", &catalog, &parent).expect("a chained look");
    let text = std::fs::read_to_string(dir.join("look.toml")).expect("a manifest");
    assert!(text.contains("extends = \"my-look\""), "{text}");
}

#[test]
fn new_refuses_an_unknown_base() {
    let scratch = scratch("unknown");
    let catalog = discover_ordered(&[(scratch.path().join("empty"), Origin::Shipped)]);
    let error = create_new_into(
        "my-look",
        "nosuchlook",
        &catalog,
        &scratch.path().join("user-looks"),
    )
    .expect_err("an unknown base refuses");
    assert!(error.contains("unknown base look `nosuchlook`"), "{error}");
}

#[test]
fn new_refuses_an_installed_base() {
    let scratch = scratch("installed");
    let installed = scratch.path().join("installed");
    write_look(&installed, "theirs");
    let catalog = discover_ordered(&[(installed, Origin::Installed)]);
    let error = create_new_into(
        "my-look",
        "theirs",
        &catalog,
        &scratch.path().join("user-looks"),
    )
    .expect_err("an installed base refuses");
    assert!(
        error.contains("can be applied but never extended"),
        "{error}"
    );
}

#[test]
fn new_refuses_a_taken_name() {
    let scratch = scratch("taken");
    let shipped = scratch.path().join("shipped");
    write_look(&shipped, "look-a");
    let catalog = discover_ordered(&[(shipped, Origin::Shipped)]);
    let parent = scratch.path().join("user-looks");
    for name in ["look-a", "Look-A", "not a name", ""] {
        let error = create_new_into(name, "look-a", &catalog, &parent)
            .expect_err("a taken or bad name refuses");
        assert!(
            error.contains("already a look") || error.contains("not a look name"),
            "{name}: {error}"
        );
    }
    // Nothing was written for any of them.
    assert!(
        std::fs::read_dir(&parent).is_err()
            || std::fs::read_dir(&parent)
                .expect("readable")
                .next()
                .is_none(),
        "no look dir lingers"
    );
}

#[test]
fn new_refuses_an_existing_directory() {
    let scratch = scratch("exists");
    let shipped = scratch.path().join("shipped");
    write_look(&shipped, "look-a");
    let catalog = discover_ordered(&[(shipped, Origin::Shipped)]);
    let parent = scratch.path().join("user-looks");
    std::fs::create_dir_all(parent.join("my-look")).expect("a clashing dir");
    let error = create_new_into("my-look", "look-a", &catalog, &parent)
        .expect_err("an existing directory refuses");
    assert!(error.contains("already exists"), "{error}");
}

// --- `--from-image` ----------------------------------------------------

/// The PNG signature and a few bytes: enough to sniff as PNG. The sampler
/// is faked, so nothing decodes it.
const PNG_HEAD: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

/// A 16x9 pixel map: a dark slate with an orange band, what a fake
/// `scootbg sample-image` answers.
fn ppm() -> Vec<u8> {
    let mut out = b"P6\n16 9\n255\n".to_vec();
    for y in 0..9 {
        for _ in 0..16 {
            out.extend_from_slice(if y == 5 {
                &[240, 120, 30]
            } else {
                &[30, 36, 48]
            });
        }
    }
    out
}

fn ok_sampler(_: &std::path::Path) -> Result<Vec<u8>, String> {
    Ok(ppm())
}

fn from_image_case(tag: &str) -> (tempfile::TempDir, scoot_look::catalog::Catalog, PathBuf) {
    let scratch = scratch(tag);
    let shipped = scratch.path().join("shipped");
    write_look(&shipped, "look-a");
    let catalog = discover_ordered(&[(shipped, Origin::Shipped)]);
    let image = scratch.path().join("My Photo.png");
    std::fs::write(&image, PNG_HEAD).expect("an image");
    (scratch, catalog, image)
}

#[test]
fn from_image_writes_the_wallpaper_and_a_valid_look() {
    let (scratch, catalog, image) = from_image_case("img-ok");
    let parent = scratch.path().join("user-looks");
    let seen = std::cell::RefCell::new(None);
    let sampler = |path: &std::path::Path| {
        *seen.borrow_mut() = Some(path.to_path_buf());
        ok_sampler(path)
    };
    let made = create_from_image_into(
        "from-photo",
        &image,
        None,
        None,
        &catalog,
        &parent,
        &sampler,
    )
    .expect("a look from an image");
    assert_eq!(made.dir, parent.join("from-photo"));
    assert_eq!(made.image, "wallpaper.png");
    // The copy is what was sampled, byte for byte the source.
    assert_eq!(
        seen.borrow().as_deref(),
        Some(made.dir.join("wallpaper.png").as_path())
    );
    assert_eq!(
        std::fs::read(made.dir.join("wallpaper.png")).expect("the copy"),
        PNG_HEAD
    );
    let text = std::fs::read_to_string(made.dir.join("look.toml")).expect("look.toml");
    assert!(text.contains("image = \"wallpaper.png\""), "{text}");
    assert!(text.contains("My Photo.png"), "{text}");
    let raw = scoot_look::parse_look_toml(text.as_bytes()).expect("it parses");
    assert!(scoot_look::check_name_matches_dir(&raw, "from-photo").is_none());
    assert!(made.warnings.is_empty(), "{:?}", made.warnings);
    assert_eq!(made.generated.polarity, scoot_look::schema::Polarity::Dark);
}

#[test]
fn from_image_honors_a_forced_polarity_and_is_deterministic() {
    let (scratch, catalog, image) = from_image_case("img-forced");
    let parent = scratch.path().join("user-looks");
    let light = scoot_look::schema::Polarity::Light;
    let a = create_from_image_into(
        "one",
        &image,
        Some(light),
        None,
        &catalog,
        &parent,
        &ok_sampler,
    )
    .expect("a first look");
    let b = create_from_image_into(
        "two",
        &image,
        Some(light),
        None,
        &catalog,
        &parent,
        &ok_sampler,
    )
    .expect("a second look");
    assert_eq!(a.generated.polarity, light);
    assert_eq!(a.generated, b.generated);
    let body = |dir: &std::path::Path| {
        std::fs::read_to_string(dir.join("look.toml"))
            .expect("look.toml")
            .lines()
            .filter(|l| !l.starts_with("name =") && !l.starts_with("title ="))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(body(&a.dir), body(&b.dir));
}

#[test]
fn from_image_refuses_without_writing() {
    let (scratch, catalog, image) = from_image_case("img-refuse");
    let parent = scratch.path().join("user-looks");
    let nothing_written = |parent: &std::path::Path, name: &str| {
        assert!(!parent.join(name).exists(), "{name} was written");
    };
    // A name the catalog holds.
    let error =
        create_from_image_into("look-a", &image, None, None, &catalog, &parent, &ok_sampler)
            .expect_err("a taken name refuses");
    assert!(error.contains("already a look"), "{error}");
    // A bad name.
    let error = create_from_image_into("LOUD", &image, None, None, &catalog, &parent, &ok_sampler)
        .expect_err("a bad name refuses");
    assert!(error.contains("not a look name"), "{error}");
    // Not an image.
    let text = scratch.path().join("notes.png");
    std::fs::write(&text, b"just text").expect("a text file");
    let error = create_from_image_into(
        "from-text",
        &text,
        None,
        None,
        &catalog,
        &parent,
        &ok_sampler,
    )
    .expect_err("text refuses");
    assert!(error.contains("not an image scootbg shows"), "{error}");
    nothing_written(&parent, "from-text");
    // A missing file and a directory.
    let error = create_from_image_into(
        "from-missing",
        &scratch.path().join("nope.png"),
        None,
        None,
        &catalog,
        &parent,
        &ok_sampler,
    )
    .expect_err("a missing file refuses");
    assert!(error.contains("cannot open"), "{error}");
    let error = create_from_image_into(
        "from-dir",
        scratch.path(),
        None,
        None,
        &catalog,
        &parent,
        &ok_sampler,
    )
    .expect_err("a directory refuses");
    assert!(error.contains("not a regular file"), "{error}");
    nothing_written(&parent, "from-dir");
    // Over the byte cap (sparse: costs no disk).
    let huge = scratch.path().join("huge.png");
    let file = std::fs::File::create(&huge).expect("a file");
    file.set_len(super::super::apply::MAX_IMAGE_BYTES + 1)
        .expect("sized");
    drop(file);
    let error = create_from_image_into(
        "from-huge",
        &huge,
        None,
        None,
        &catalog,
        &parent,
        &ok_sampler,
    )
    .expect_err("an oversized file refuses");
    assert!(error.contains("byte cap"), "{error}");
    nothing_written(&parent, "from-huge");
}

#[test]
fn from_image_refuses_a_fifo_without_hanging() {
    let (scratch, catalog, _) = from_image_case("img-fifo");
    let fifo = scratch.path().join("pipe.png");
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &fifo,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .expect("a FIFO");
    let parent = scratch.path().join("user-looks");
    let error = create_from_image_into(
        "from-fifo",
        &fifo,
        None,
        None,
        &catalog,
        &parent,
        &ok_sampler,
    )
    .expect_err("a FIFO refuses");
    assert!(error.contains("not a regular file"), "{error}");
}

#[test]
fn a_failing_sampler_leaves_nothing_behind() {
    let (scratch, catalog, image) = from_image_case("img-sampler");
    let parent = scratch.path().join("user-looks");
    let failing = |_: &std::path::Path| Err("scootbg could not read the image: corrupt".to_owned());
    let error = create_from_image_into("from-bad", &image, None, None, &catalog, &parent, &failing)
        .expect_err("a sampler failure refuses");
    assert!(error.contains("corrupt"), "{error}");
    assert!(!parent.join("from-bad").exists());
    // A sampler answering garbage is refused the same way.
    let garbage = |_: &std::path::Path| Ok(b"P6\n9999 1\n255\n".to_vec());
    let error =
        create_from_image_into("from-junk", &image, None, None, &catalog, &parent, &garbage)
            .expect_err("a bad pixel map refuses");
    assert!(error.contains("sample-image"), "{error}");
    assert!(!parent.join("from-junk").exists());
}

#[test]
fn from_image_over_a_base_extends_it_and_overrides_only_colors() {
    let scratch = scratch("img-base");
    let shipped = scratch.path().join("shipped");
    let base = write_look(&shipped, "designed");
    // A designed base: its own focus, a bar color and a non-color bar key.
    let mut text = look_toml("designed");
    text = text.replace(
        "urgent = \"#E87F6A\"\n",
        "urgent = \"#E87F6A\"\nfocus = \"#FF9A49\"\nhover = \"#FFD54A\"\n",
    );
    text.push_str(
        "\n[apps.scootbar]\n\"bar.padding\" = 14\n\"workspaces.inactive-color\" = \"#B595AD\"\n",
    );
    std::fs::write(base.join("look.toml"), text).expect("the base");
    let catalog = discover_ordered(&[(shipped, Origin::Shipped)]);
    let image = scratch.path().join("pic.png");
    std::fs::write(&image, PNG_HEAD).expect("an image");
    let parent = scratch.path().join("user-looks");
    let made = create_from_image_into(
        "mine",
        &image,
        None,
        Some("designed"),
        &catalog,
        &parent,
        &ok_sampler,
    )
    .expect("a look over the base");
    let text = std::fs::read_to_string(made.dir.join("look.toml")).expect("look.toml");
    assert!(text.contains("\nextends = \"designed\"\n"), "{text}");
    assert!(
        !text.contains("[fonts]") && !text.contains("[shape]"),
        "{text}"
    );
    assert!(!text.contains("bar.padding"), "{text}");
    let raw = scoot_look::parse_look_toml(text.as_bytes()).expect("parses");
    let mut sources = catalog.sources();
    sources.insert("mine".to_owned(), (raw, Origin::User));
    let look = scoot_look::resolve(&sources, "mine").expect("resolves over the base");
    // Structure from the base, colors from the image.
    assert_eq!(look.shape.radius, 14);
    assert_eq!(look.apps["scootbar"]["bar.padding"].as_integer(), Some(14));
    assert_eq!(look.palette.focus, made.generated.roles.accent);
    assert_eq!(look.palette.hover, made.generated.roles.accent);
    assert_eq!(
        look.apps["scootbar"]["workspaces.inactive-color"].as_str(),
        Some(made.generated.roles.dim.as_str())
    );
    let report = scoot_look::check_contrast(&look, Origin::Shipped);
    assert!(report.refusals().is_empty(), "{:?}", report.refusals());
}

#[test]
fn from_image_refuses_a_bad_base_without_writing() {
    let (scratch, catalog, image) = from_image_case("img-badbase");
    let parent = scratch.path().join("user-looks");
    let error = create_from_image_into(
        "mine",
        &image,
        None,
        Some("nosuch"),
        &catalog,
        &parent,
        &ok_sampler,
    )
    .expect_err("an unknown base refuses");
    assert!(error.contains("unknown base look `nosuch`"), "{error}");
    assert!(!parent.join("mine").exists());
}
