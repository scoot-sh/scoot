//! `new` tests: the manifest written, and every refusal. Hermetic: the
//! parent directory is pinned to a tempdir, so no test touches the real
//! home or data dirs.

use std::path::PathBuf;

use scoot_look::Origin;
use scoot_look::catalog::discover_ordered;

use super::run::busy_bar_warning;
use super::stage::{INSIDE_PREFIX, Placement, STAGING, STALE_AFTER, Stage, placement, sweep};
use super::{create_from_image_into, create_new_into, sample_with};
use crate::look::ImageBase;
use crate::look::apply::{Availability, Checks, Validation, validate_dir};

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
        &ImageBase::None,
        &catalog,
        &parent,
        &sampler,
        &validator(&catalog),
    )
    .expect("a look from an image");
    assert_eq!(made.dir, parent.join("from-photo"));
    assert!(made.published);
    assert_eq!(made.image, "wallpaper.png");
    // The staged copy is what was sampled (outside user-looks), and what
    // was published, byte for byte the source.
    let sampled = seen.borrow().clone().expect("sampled");
    assert!(sampled.ends_with("from-photo/wallpaper.png"), "{sampled:?}");
    assert!(!sampled.starts_with(&parent), "{sampled:?}");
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
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect("a first look");
    let b = create_from_image_into(
        "two",
        &image,
        Some(light),
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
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
    let error = create_from_image_into(
        "look-a",
        &image,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect_err("a taken name refuses");
    assert!(error.contains("already a look"), "{error}");
    // A bad name.
    let error = create_from_image_into(
        "LOUD",
        &image,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect_err("a bad name refuses");
    assert!(error.contains("not a look name"), "{error}");
    // Not an image.
    let text = scratch.path().join("notes.png");
    std::fs::write(&text, b"just text").expect("a text file");
    let error = create_from_image_into(
        "from-text",
        &text,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect_err("text refuses");
    assert!(error.contains("not an image scootbg shows"), "{error}");
    nothing_written(&parent, "from-text");
    // A missing file and a directory.
    let error = create_from_image_into(
        "from-missing",
        &scratch.path().join("nope.png"),
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect_err("a missing file refuses");
    assert!(error.contains("cannot open"), "{error}");
    let error = create_from_image_into(
        "from-dir",
        scratch.path(),
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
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
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect_err("an oversized file refuses");
    assert!(error.contains("byte cap"), "{error}");
    nothing_written(&parent, "from-huge");
}

#[test]
fn from_image_refuses_a_fifo_without_hanging() {
    let (scratch, catalog, _) = from_image_case("img-fifo");
    let fifo = scratch.path().join("pipe.png");
    // mkfifo(1) rather than mknodat: rustix has no mknodat on macOS.
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo runs");
    assert!(made.success(), "mkfifo makes a FIFO");
    let parent = scratch.path().join("user-looks");
    let error = create_from_image_into(
        "from-fifo",
        &fifo,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect_err("a FIFO refuses");
    assert!(error.contains("not a regular file"), "{error}");
}

#[test]
fn a_failing_sampler_leaves_nothing_behind() {
    let (scratch, catalog, image) = from_image_case("img-sampler");
    let parent = scratch.path().join("user-looks");
    let failing = |_: &std::path::Path| Err("scootbg could not read the image: corrupt".to_owned());
    let error = create_from_image_into(
        "from-bad",
        &image,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &failing,
        &validator(&catalog),
    )
    .expect_err("a sampler failure refuses");
    assert!(error.contains("corrupt"), "{error}");
    assert!(!parent.join("from-bad").exists());
    // A sampler answering garbage is refused the same way.
    let garbage = |_: &std::path::Path| Ok(b"P6\n9999 1\n255\n".to_vec());
    let error = create_from_image_into(
        "from-junk",
        &image,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &garbage,
        &validator(&catalog),
    )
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
        &ImageBase::Named("designed".to_owned()),
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect("a look over the base");
    assert!(made.published);
    // The base sets no `[opacity]`: its bar is opaque.
    assert_eq!(made.bar_opacity, 1.0);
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
fn from_image_without_a_base_flag_extends_the_default_base_for_its_polarity() {
    // The test image is dark (see `ppm`): it extends `afterglow`, the dark
    // default, never `linen`.
    let scratch = scratch("img-default");
    let shipped = scratch.path().join("shipped");
    write_look(&shipped, "afterglow");
    write_look(&shipped, "linen");
    let catalog = discover_ordered(&[(shipped, Origin::Shipped)]);
    let image = scratch.path().join("pic.png");
    std::fs::write(&image, PNG_HEAD).expect("an image");
    let parent = scratch.path().join("user-looks");
    let made = create_from_image_into(
        "mine",
        &image,
        None,
        &ImageBase::Default,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect("a look over the default base");
    assert!(made.published);
    assert_eq!(made.generated.polarity, scoot_look::schema::Polarity::Dark);
    assert_eq!(made.base.as_deref(), Some("afterglow"));
    assert!(made.notes.is_empty(), "{:?}", made.notes);
    let text = std::fs::read_to_string(made.dir.join("look.toml")).expect("look.toml");
    assert!(text.contains("\nextends = \"afterglow\"\n"), "{text}");
    // `--light` over the same pixels picks the light default.
    let made = create_from_image_into(
        "mine-light",
        &image,
        Some(scoot_look::schema::Polarity::Light),
        &ImageBase::Default,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect("a light look over the default base");
    assert_eq!(made.base.as_deref(), Some("linen"));
}

#[test]
fn from_image_without_the_default_base_makes_a_complete_look_and_says_so() {
    // A catalog without the shipped looks (a bare binary install): the
    // look is still made, complete, with a note naming the missing base.
    let (scratch, catalog, image) = from_image_case("img-nodefault");
    let parent = scratch.path().join("user-looks");
    let made = create_from_image_into(
        "mine",
        &image,
        None,
        &ImageBase::Default,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect("a complete look");
    assert!(made.published);
    assert_eq!(made.base, None);
    assert_eq!(made.notes.len(), 1, "{:?}", made.notes);
    assert!(
        made.notes[0].contains("`afterglow` is not in the catalog"),
        "{:?}",
        made.notes
    );
    let text = std::fs::read_to_string(made.dir.join("look.toml")).expect("look.toml");
    assert!(!text.contains("extends"), "{text}");
}

#[test]
fn from_image_with_no_base_ignores_the_default_base() {
    let scratch = scratch("img-nobase");
    let shipped = scratch.path().join("shipped");
    write_look(&shipped, "afterglow");
    let catalog = discover_ordered(&[(shipped, Origin::Shipped)]);
    let image = scratch.path().join("pic.png");
    std::fs::write(&image, PNG_HEAD).expect("an image");
    let parent = scratch.path().join("user-looks");
    let made = create_from_image_into(
        "mine",
        &image,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect("a complete look");
    assert_eq!(made.base, None);
    assert!(made.notes.is_empty(), "{:?}", made.notes);
    let text = std::fs::read_to_string(made.dir.join("look.toml")).expect("look.toml");
    assert!(!text.contains("extends"), "{text}");
}

#[test]
fn from_image_takes_a_retired_base_as_its_replacement() {
    let scratch = scratch("img-retired");
    let shipped = scratch.path().join("shipped");
    write_look(&shipped, "sumi");
    let catalog = discover_ordered(&[(shipped, Origin::Shipped)]);
    let image = scratch.path().join("pic.png");
    std::fs::write(&image, PNG_HEAD).expect("an image");
    let parent = scratch.path().join("user-looks");
    let made = create_from_image_into(
        "mine",
        &image,
        None,
        &ImageBase::Named("moonrise".to_owned()),
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect("a look over the replacement");
    assert_eq!(made.base.as_deref(), Some("sumi"));
    assert!(
        made.notes.iter().any(|note| note.contains("`moonrise`")),
        "{:?}",
        made.notes
    );
}

#[test]
fn from_image_refuses_a_bad_base_without_writing() {
    let (scratch, catalog, image) = from_image_case("img-badbase");
    let parent = scratch.path().join("user-looks");
    let error = create_from_image_into(
        "mine",
        &image,
        None,
        &ImageBase::Named("nosuch".to_owned()),
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect_err("an unknown base refuses");
    assert!(error.contains("unknown base look `nosuch`"), "{error}");
    assert!(!parent.join("mine").exists());
}

/// The effectful checks, all reported unavailable: what a box without
/// fc-match, scootbg or scootbar validates with.
struct NoChecks;

impl Checks for NoChecks {
    fn font_file(&self, _: &str) -> Result<Availability<String>, String> {
        Ok(Availability::Unavailable("unchecked".to_owned()))
    }
    fn wallpaper(&self, _: &std::path::Path) -> Result<Availability<()>, String> {
        Ok(Availability::Unavailable("unchecked".to_owned()))
    }
    fn bar_fragment(&self, _: &std::path::Path) -> Result<Availability<()>, String> {
        Ok(Availability::Unavailable("unchecked".to_owned()))
    }
    fn foot_fragment(&self, _: &std::path::Path) -> Result<Availability<()>, String> {
        Ok(Availability::Unavailable("unchecked".to_owned()))
    }
}

/// The real validator over `catalog`, as `create_from_image` runs it.
fn validator(
    catalog: &scoot_look::catalog::Catalog,
) -> impl Fn(&std::path::Path) -> Result<Validation, String> + '_ {
    move |dir| validate_dir(dir, Origin::User, catalog, &NoChecks, false, None)
}

/// Every stage: the entries of the staging directory beside `parent`,
/// and the `.staging-*` entries inside it.
fn stages(parent: &std::path::Path) -> Vec<PathBuf> {
    let list = |dir: PathBuf| -> Vec<PathBuf> {
        match std::fs::read_dir(dir) {
            Ok(entries) => entries.map(|e| e.expect("an entry").path()).collect(),
            Err(_) => Vec::new(),
        }
    };
    let mut all = list(parent.parent().expect("a parent").join(STAGING));
    all.extend(list(parent.to_path_buf()).into_iter().filter(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(INSIDE_PREFIX))
    }));
    all
}

/// What `scoot look list` sees in `parent`: entry names and notes.
fn listing(parent: &std::path::Path) -> (Vec<String>, Vec<String>) {
    let catalog = discover_ordered(&[(parent.to_path_buf(), Origin::User)]);
    let names = catalog.entries.iter().map(|e| e.name.clone()).collect();
    (names, catalog.notes)
}

#[test]
fn a_published_look_leaves_no_stage_behind() {
    let (scratch, catalog, image) = from_image_case("img-clean");
    let parent = scratch.path().join("user-looks");
    let made = create_from_image_into(
        "clean",
        &image,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect("a look");
    assert!(made.published);
    assert_eq!(made.bar_opacity, scoot_look::from_image::BAR_OPACITY);
    assert!(made.validation.errors.is_empty(), "{:?}", made.validation);
    assert!(stages(&parent).is_empty(), "{:?}", stages(&parent));
    let (names, notes) = listing(&parent);
    assert_eq!(names, ["clean"]);
    assert!(notes.is_empty(), "{notes:?}");
    // `--from` stages and publishes the same way.
    create_new_into("plain", "look-a", &catalog, &parent).expect("a --from look");
    assert!(stages(&parent).is_empty(), "{:?}", stages(&parent));
}

/// What a kill part way leaves (Ctrl-C while scootbg decodes): the state
/// at the moment the sampler runs, with no cleanup at all. No `NAME`
/// directory, nothing `list` notes, and the name is free for the next run.
#[test]
fn a_kill_mid_run_leaves_no_look_and_nothing_listed() {
    let (scratch, catalog, image) = from_image_case("img-kill");
    let parent = scratch.path().join("user-looks");
    let seen = std::cell::RefCell::new(None);
    let killed = |path: &std::path::Path| -> Result<Vec<u8>, String> {
        *seen.borrow_mut() = Some((
            parent.join("killed").symlink_metadata().is_ok(),
            listing(&parent),
            path.to_path_buf(),
        ));
        panic!("killed mid-run");
    };
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        create_from_image_into(
            "killed",
            &image,
            None,
            &ImageBase::None,
            &catalog,
            &parent,
            &killed,
            &validator(&catalog),
        )
    }));
    assert!(run.is_err(), "the sampler panicked");
    let (exists, (names, notes), staged) = seen.borrow_mut().take().expect("sampled");
    assert!(!exists, "user-looks/killed existed mid-run");
    assert!(names.is_empty(), "{names:?}");
    assert!(notes.is_empty(), "{notes:?}");
    assert!(
        !staged.starts_with(&parent),
        "staged inside user-looks: {}",
        staged.display()
    );
    // An unwinding run removes its stage too.
    assert!(stages(&parent).is_empty(), "{:?}", stages(&parent));
    assert!(!parent.join("killed").exists());

    // A stage a SIGKILL left (no unwinding, so no cleanup): still nothing
    // listed, and the name is free.
    let staging = scratch.path().join(STAGING);
    let leftover = staging.join("4242-1700000000000000000");
    std::fs::create_dir_all(leftover.join("killed")).expect("a leftover stage");
    std::fs::write(leftover.join("killed/wallpaper.png"), PNG_HEAD).expect("its copy");
    let (names, notes) = listing(&parent);
    assert!(names.is_empty() && notes.is_empty(), "{names:?} {notes:?}");
    let made = create_from_image_into(
        "killed",
        &image,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &validator(&catalog),
    )
    .expect("the name is free after a kill");
    assert!(made.published);
    // Fresh, so not swept yet; only this run's own stage went.
    assert_eq!(stages(&parent), [leftover]);
}

#[test]
fn a_stale_stage_is_swept_and_a_fresh_or_foreign_one_stays() {
    let scratch = scratch("sweep");
    let staging = scratch.path().join(STAGING);
    let old = staging.join("4242-1");
    let fresh = staging.join("4243-2");
    let foreign = staging.join("notes");
    for dir in [&old, &fresh, &foreign] {
        std::fs::create_dir_all(dir.join("look")).expect("a stage");
    }
    let now = std::time::SystemTime::now();
    let past = now - STALE_AFTER - std::time::Duration::from_secs(1);
    std::fs::File::open(&old)
        .and_then(|dir| dir.set_modified(past))
        .expect("an old mtime");
    std::fs::File::open(&foreign)
        .and_then(|dir| dir.set_modified(past))
        .expect("an old mtime");
    sweep(&staging, "", now);
    assert!(!old.exists(), "the stale stage stays");
    assert!(fresh.exists(), "a fresh stage (a live run) went");
    assert!(foreign.exists(), "a directory not named like a stage went");
    // A staging directory that is not there is no error.
    sweep(&scratch.path().join("nowhere"), "", now);
    // Inside user-looks only `.staging-<pid>-<nanos>` is a stage: a look
    // named like a bare stage id is never touched.
    let looks = scratch.path().join("user-looks");
    let inside = looks.join(format!("{INSIDE_PREFIX}4242-1"));
    let look = looks.join("4242-1");
    for dir in [&inside, &look] {
        std::fs::create_dir_all(dir).expect("a dir");
        std::fs::File::open(dir)
            .and_then(|dir| dir.set_modified(past))
            .expect("an old mtime");
    }
    sweep(&looks, INSIDE_PREFIX, now);
    assert!(!inside.exists(), "the stale inside stage stays");
    assert!(look.exists(), "a look dir went");
}

#[test]
fn a_name_taken_mid_run_refuses_at_publish_and_keeps_the_other() {
    let (scratch, catalog, image) = from_image_case("img-race");
    let parent = scratch.path().join("user-looks");
    // Another `new` (or the user) makes the name while this one samples.
    let racing = |_: &std::path::Path| {
        write_look(&parent, "raced");
        ok_sampler(std::path::Path::new(""))
    };
    let error = create_from_image_into(
        "raced",
        &image,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &racing,
        &validator(&catalog),
    )
    .expect_err("publish refuses a taken name");
    assert!(error.contains("already exists"), "{error}");
    // The other look is untouched: still its own manifest, no wallpaper.
    let text = std::fs::read_to_string(parent.join("raced/look.toml")).expect("its look.toml");
    assert!(text.contains("title = \"Test raced\""), "{text}");
    assert!(!parent.join("raced/wallpaper.png").exists());
    assert!(stages(&parent).is_empty(), "{:?}", stages(&parent));
    // Even an empty directory (which a plain `rename` would replace).
    let empty = |_: &std::path::Path| {
        std::fs::create_dir(parent.join("empty")).expect("an empty dir");
        ok_sampler(std::path::Path::new(""))
    };
    let error = create_from_image_into(
        "empty",
        &image,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &empty,
        &validator(&catalog),
    )
    .expect_err("publish refuses an empty dir too");
    assert!(error.contains("already exists"), "{error}");
    assert_eq!(
        std::fs::read_dir(parent.join("empty"))
            .expect("still a dir")
            .count(),
        0
    );
}

#[test]
fn a_look_that_does_not_validate_is_never_published() {
    let (scratch, catalog, image) = from_image_case("img-invalid");
    let parent = scratch.path().join("user-looks");
    let refusing = |dir: &std::path::Path| {
        Ok(Validation {
            errors: vec![format!("{} is wrong", dir.join("look.toml").display())],
            ..Validation::default()
        })
    };
    let made = create_from_image_into(
        "refused",
        &image,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &refusing,
    )
    .expect("a report, not an error");
    assert!(!made.published);
    assert!(!parent.join("refused").exists());
    assert!(stages(&parent).is_empty(), "{:?}", stages(&parent));
    // The report names where the look would live, not the gone stage.
    assert_eq!(
        made.validation.errors,
        [format!(
            "{} is wrong",
            parent.join("refused/look.toml").display()
        )]
    );
    // A validator that cannot run refuses outright, keeping nothing.
    let broken = |_: &std::path::Path| Err("cannot resolve".to_owned());
    let error = create_from_image_into(
        "broken",
        &image,
        None,
        &ImageBase::None,
        &catalog,
        &parent,
        &ok_sampler,
        &broken,
    )
    .expect_err("a validator failure refuses");
    assert_eq!(error, "cannot resolve (nothing was kept)");
    assert!(!parent.join("broken").exists());
    assert!(stages(&parent).is_empty(), "{:?}", stages(&parent));
}

#[test]
fn the_busy_bar_warning_follows_the_bar_opacity() {
    let busy = scoot_look::from_image::BarBand {
        rows: 4,
        stdev: 0.2,
        local: 0.18,
        busy: true,
    };
    let warning = busy_bar_warning(&busy, 0.9).expect("a translucent bar warns");
    assert!(warning.contains("90 % opaque"), "{warning}");
    assert!(warning.contains("`[opacity] bar = 1.0`"), "{warning}");
    let warning = busy_bar_warning(&busy, 0.75).expect("a translucent bar warns");
    assert!(warning.contains("75 % opaque"), "{warning}");
    // An opaque bar (a `--base` that sets none) hides the image.
    assert_eq!(busy_bar_warning(&busy, 1.0), None);
    let calm = scoot_look::from_image::BarBand {
        busy: false,
        ..busy
    };
    assert_eq!(busy_bar_warning(&calm, 0.9), None);
}

/// The `scootbg` built beside this test binary
/// (`target/<profile>/deps/scootctl-*` -> `target/<profile>/scootbg`).
fn built_scootbg() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bin = exe.parent()?.parent()?.join("scootbg");
    bin.is_file().then_some(bin)
}

/// The real `scootbg sample-image`, through the same call `--from-image`
/// makes: a 600 x 300 PNG comes back as a pixel map 256 px on its long
/// edge, which pins scootbg's `MAX_SIDE` to scoot-look's (neither crate
/// can depend on the other). Skipped when scootbg is not built (CI builds
/// it before this suite).
#[test]
fn the_real_scootbg_samples_to_scoot_looks_max_side() {
    let Some(scootbg) = built_scootbg() else {
        eprintln!("skipped -- no scootbg beside the test binary (cargo build -p scootbg)");
        return;
    };
    let scratch = scratch("real-scootbg");
    // A non-UTF-8 file name: the path reaches scootbg as is.
    use std::os::unix::ffi::OsStrExt as _;
    let image = scratch
        .path()
        .join(std::ffi::OsStr::from_bytes(b"wide-\xff.png"));
    let (w, h) = (600u32, 300u32);
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            rgb.extend_from_slice(&[(x % 256) as u8, (y % 256) as u8, 128]);
        }
    }
    std::fs::write(&image, png(w, h, &rgb)).expect("a PNG");
    let ppm = sample_with(&scootbg, &image).expect("scootbg samples it");
    let pixels = scoot_look::from_image::parse_ppm(&ppm).expect("a pixel map");
    assert_eq!(
        (pixels.width(), pixels.height()),
        (
            scoot_look::from_image::MAX_SIDE,
            scoot_look::from_image::MAX_SIDE / 2
        )
    );
    // And a file scootbg cannot read is a refusal naming the cause.
    let text = scratch.path().join("text.png");
    std::fs::write(&text, b"not an image").expect("a file");
    let error = sample_with(&scootbg, &text).expect_err("garbage refuses");
    assert!(
        error.starts_with("scootbg could not read the image"),
        "{error}"
    );
}

/// A minimal RGB PNG: stored (uncompressed) deflate blocks, so no
/// encoder is needed.
fn png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    fn crc(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let sum = crc(&out[start..]);
        out.extend_from_slice(&sum.to_be_bytes());
    }
    let row = width as usize * 3;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for line in rgb.chunks(row) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(i + 1 == blocks.len()));
        let len = block.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[test]
fn from_image_reports_the_bar_opacity_the_base_draws() {
    let scratch = scratch("img-opacity");
    let shipped = scratch.path().join("shipped");
    for (name, extra) in [
        ("opaque", ""),
        ("glass", "\n[opacity]\nbar = 0.75\n"),
        (
            "override",
            "\n[opacity]\nbar = 0.75\n\n[apps.scootbar]\n\"bar.opacity\" = 0.6\n",
        ),
    ] {
        let dir = write_look(&shipped, name);
        let mut text = look_toml(name);
        text.push_str(extra);
        std::fs::write(dir.join("look.toml"), text).expect("a base");
    }
    let catalog = discover_ordered(&[(shipped, Origin::Shipped)]);
    let image = scratch.path().join("pic.png");
    std::fs::write(&image, PNG_HEAD).expect("an image");
    let parent = scratch.path().join("user-looks");
    // The base's opacity, unless the generated text needs its bar more
    // opaque to read over any wallpaper: then the least that does, written
    // into the look (to the base's own override when it has one).
    for (base, least) in [("opaque", 1.0), ("glass", 0.75), ("override", 0.6)] {
        let made = create_from_image_into(
            &format!("over-{base}"),
            &image,
            None,
            &ImageBase::Named(base.to_owned()),
            &catalog,
            &parent,
            &ok_sampler,
            &validator(&catalog),
        )
        .expect("a look over the base");
        assert!(made.published, "{base}: {:?}", made.validation);
        assert!(made.bar_opacity >= least, "{base}: {}", made.bar_opacity);
        let text = std::fs::read_to_string(made.dir.join("look.toml")).expect("look.toml");
        let raw = scoot_look::parse_look_toml(text.as_bytes()).expect("parses");
        let mut sources = catalog.sources();
        sources.insert(format!("over-{base}"), (raw, Origin::User));
        let look = scoot_look::resolve(&sources, &format!("over-{base}")).expect("resolves");
        assert_eq!(
            made.bar_opacity,
            scoot_look::from_image::effective_bar_opacity(&look),
            "{base}: the report names the opacity the look draws"
        );
        assert!(
            !scoot_look::contrast::wallpaper::floors(&look).any(),
            "{base}: {text}"
        );
    }
}

#[test]
fn an_inside_stage_is_invisible_and_publishes() {
    let (scratch, catalog, _) = from_image_case("inside");
    let parent = scratch.path().join("user-looks");
    write_look(&parent, "other");
    let stage =
        Stage::new_with("mine", &catalog, &parent, Some(Placement::Inside)).expect("a stage");
    assert!(stage.dir().starts_with(&parent), "{:?}", stage.dir());
    // Mid-run (no manifest yet, as a kill would leave it): nothing listed.
    let (names, notes) = listing(&parent);
    assert_eq!(names, ["other"]);
    assert!(notes.is_empty(), "{notes:?}");
    std::fs::write(stage.dir().join("look.toml"), look_toml("mine")).expect("a manifest");
    assert_eq!(stage.publish().expect("published"), parent.join("mine"));
    assert!(stages(&parent).is_empty(), "{:?}", stages(&parent));
    let (names, notes) = listing(&parent);
    assert_eq!(names, ["mine", "other"]);
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn a_plain_directory_stages_beside() {
    let scratch = scratch("placement");
    let looks = scratch.path().join("user-looks");
    std::fs::create_dir_all(&looks).expect("a dir");
    assert_eq!(placement(&looks), Placement::Beside);
    // A path that cannot be read stages inside: always the right device.
    assert_eq!(placement(&scratch.path().join("gone")), Placement::Inside);
}

/// A mount on `user-looks`, unmounted on drop.
struct Mounted(PathBuf);

impl Drop for Mounted {
    fn drop(&mut self) {
        std::process::Command::new("umount")
            .arg(&self.0)
            .status()
            .ok();
    }
}

/// Mounts with `mount ARGS... target`, or `None` (with the reason) where
/// this box cannot (not root, no `CAP_SYS_ADMIN`, no `mount`): the premise
/// probe, so an unprivileged run skips instead of failing.
fn mount(args: &[&str], target: &std::path::Path) -> Option<Mounted> {
    if !rustix::process::geteuid().is_root() {
        eprintln!("skipped -- mounting needs root");
        return None;
    }
    match std::process::Command::new("mount")
        .args(args)
        .arg(target)
        .output()
    {
        Ok(out) if out.status.success() => Some(Mounted(target.to_path_buf())),
        Ok(out) => {
            eprintln!(
                "skipped -- mount {args:?} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
            None
        }
        Err(error) => {
            eprintln!("skipped -- no mount: {error}");
            None
        }
    }
}

/// Builds `--from-image` and `--from` looks into `parent` and checks both
/// published with no stage left and nothing noted.
fn both_publish(
    parent: &std::path::Path,
    catalog: &scoot_look::catalog::Catalog,
    image: &std::path::Path,
) {
    let made = create_from_image_into(
        "x1",
        image,
        None,
        &ImageBase::None,
        catalog,
        parent,
        &ok_sampler,
        &validator(catalog),
    )
    .expect("--from-image publishes");
    assert!(made.published, "{:?}", made.validation);
    create_new_into("x2", "look-a", catalog, parent).expect("--from publishes");
    assert!(parent.join("x1/wallpaper.png").is_file());
    assert!(parent.join("x2/look.toml").is_file());
    assert!(stages(parent).is_empty(), "{:?}", stages(parent));
    let (names, notes) = listing(parent);
    assert_eq!(names, ["x1", "x2"]);
    assert!(notes.is_empty(), "{notes:?}");
}

/// `user-looks` on its own filesystem (a tmpfs here, a separate volume in
/// life): a stage beside it would fail to publish with `EXDEV`, so the
/// device check stages inside.
#[test]
fn user_looks_on_its_own_filesystem_stages_inside() {
    let (scratch, catalog, image) = from_image_case("own-fs");
    let parent = scratch.path().join("user-looks");
    std::fs::create_dir_all(&parent).expect("a mount point");
    let Some(_mounted) = mount(&["-t", "tmpfs", "none"], &parent) else {
        return;
    };
    assert_eq!(placement(&parent), Placement::Inside);
    both_publish(&parent, &catalog, &image);
    assert!(
        !scratch.path().join(STAGING).exists(),
        "staged beside a separate filesystem"
    );
}

/// `user-looks` bind-mounted from the same filesystem: the device number
/// matches, so the stage goes beside, the rename fails with `EXDEV`, and
/// publish restages inside.
#[test]
fn a_bind_mounted_user_looks_restages_inside_on_exdev() {
    let (scratch, catalog, image) = from_image_case("bind");
    let real = scratch.path().join("real-looks");
    let parent = scratch.path().join("user-looks");
    std::fs::create_dir_all(&real).expect("a source");
    std::fs::create_dir_all(&parent).expect("a mount point");
    let Some(_mounted) = mount(&["--bind", &real.to_string_lossy()], &parent) else {
        return;
    };
    assert_eq!(placement(&parent), Placement::Beside);
    both_publish(&parent, &catalog, &image);
    // Through the bind: the looks are in the real directory.
    assert!(real.join("x1/look.toml").is_file());
}
