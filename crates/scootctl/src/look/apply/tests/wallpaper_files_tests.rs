//! The look's own wallpaper files on the paths a person runs to check or
//! add a look (`validate DIR`, `validate NAME`), and the
//! `[apps.scoot] "wallpaper.image"` override on the path that renders it
//! (`apply`).
//!
//! `validate` refuses a variant image, an `aspects` file or the
//! `[apps.scoot]` image that is not a regular file in the look's
//! directory, as `scoot-look validate` does. `apply` never does: a look
//! already in the catalog keeps applying with scootbg's fallbacks, and an
//! override that does not resolve is left out with a note. An override
//! that does renders as the absolute path of the file `validate` checked.

use std::path::{Path, PathBuf};

use super::super::{WallpaperChoice, cache_key, cache_key_at, collect_chain};
use super::{
    FakeChecks, FakeCompositor, FakeDconf, ScriptedLeaves, options, record_of, scratch,
    validate_dir, validate_entry, write_look,
};
use crate::look::apply::{ApplyFailure, ApplyReport, apply_with_live};
use crate::look::sync::{SyncOptions, TargetSkips, sync_with};
use scoot_look::Origin;
use scoot_look::catalog::{Catalog, discover_ordered};
use scoot_look::render::RenderInputs;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The image wallpaper with one variant, two aspects and an
/// `[apps.scoot]` image, in place of the fixture's color wallpaper.
const WALLPAPER: &str = "[wallpaper]
image = \"wallpaper.png\"
mode = \"fill\"
aspects = \"16:9, 21:9\"

[wallpaper.variant.dusk]
image = \"dusk.png\"
time = \"dusk\"
";

const APP_IMAGE: &str = "\n[apps.scoot]\n\"wallpaper.image\" = \"alt.png\"\n";

/// Every file [`WALLPAPER`] and [`APP_IMAGE`] name.
const ALL_FILES: &[&str] = &[
    "wallpaper.png",
    "wallpaper.21x9.png",
    "dusk.png",
    "dusk.21x9.png",
    "alt.png",
];

/// `parent/<name>` with an image wallpaper (`manifest_tail` after it) and
/// `files` written as PNGs.
fn image_look(parent: &Path, name: &str, manifest_tail: &str, files: &[&str]) -> PathBuf {
    let dir = write_look(parent, name, "");
    let text = std::fs::read_to_string(dir.join("look.toml")).expect("a manifest");
    let cut = text.find("[wallpaper]").expect("a wallpaper table");
    std::fs::write(
        dir.join("look.toml"),
        format!("{}{WALLPAPER}{manifest_tail}", &text[..cut]),
    )
    .expect("an image look");
    for file in files {
        std::fs::write(dir.join(file), PNG).expect("an image");
    }
    dir
}

/// The fake checks over `root/fonts`, the font files written once: their
/// mtimes ride the render's cache key, so a rewrite would move it.
fn checks(root: &Path) -> FakeChecks {
    let fonts = root.join("fonts");
    if fonts.is_dir() {
        return FakeChecks {
            font_dir: Some(fonts),
            ..FakeChecks::default()
        };
    }
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    FakeChecks::with_fonts(&fonts)
}

#[test]
fn validate_dir_refuses_a_missing_variant_aspect_and_app_image() {
    let root = scratch("files-missing");
    let dir = image_look(root.path(), "look-a", APP_IMAGE, &["wallpaper.png"]);
    let validation = validate_dir(
        &dir,
        Origin::User,
        &Catalog::default(),
        &checks(root.path()),
        false,
        None,
    )
    .expect("a validation");
    let errors = validation.errors.join("\n");
    for (field, file) in [
        ("wallpaper.variant.dusk.image", "dusk.png"),
        ("wallpaper.aspects", "wallpaper.21x9.png"),
        ("wallpaper.aspects", "dusk.21x9.png"),
        ("apps.scoot[wallpaper.image]", "alt.png"),
    ] {
        assert!(
            validation
                .errors
                .iter()
                .any(|e| e.starts_with(field) && e.contains(&format!("`{file}`"))),
            "no refusal for {field} {file}:\n{errors}"
        );
    }
    assert_eq!(validation.errors.len(), 4, "one line per file:\n{errors}");
}

#[test]
fn validate_dir_refuses_a_symlinked_variant_even_one_pointing_inside() {
    let root = scratch("files-symlink");
    let dir = image_look(root.path(), "look-a", "", &ALL_FILES[..2]);
    std::os::unix::fs::symlink("wallpaper.png", dir.join("dusk.png")).expect("a link");
    std::fs::write(dir.join("dusk.21x9.png"), PNG).expect("an image");
    let validation = validate_dir(
        &dir,
        Origin::User,
        &Catalog::default(),
        &checks(root.path()),
        false,
        None,
    )
    .expect("a validation");
    assert_eq!(validation.errors.len(), 1, "{:?}", validation.errors);
    assert!(
        validation.errors[0].starts_with("wallpaper.variant.dusk.image")
            && validation.errors[0].contains("symlink"),
        "{:?}",
        validation.errors
    );
}

#[test]
fn validate_dir_passes_a_look_whose_wallpaper_files_are_all_present() {
    let root = scratch("files-present");
    let dir = image_look(root.path(), "look-a", APP_IMAGE, ALL_FILES);
    let validation = validate_dir(
        &dir,
        Origin::User,
        &Catalog::default(),
        &checks(root.path()),
        false,
        None,
    )
    .expect("a validation");
    assert!(validation.errors.is_empty(), "{:?}", validation.errors);
}

#[test]
fn validate_by_name_refuses_a_catalog_look_missing_a_variant() {
    let root = scratch("files-by-name");
    let sources = root.path().join("looks");
    image_look(
        &sources,
        "look-a",
        "",
        &["wallpaper.png", "wallpaper.21x9.png"],
    );
    let catalog = discover_ordered(&[(sources, Origin::Installed)]);
    assert_eq!(catalog.entries.len(), 1, "{:?}", catalog.notes);
    let validation = validate_entry(&catalog, "look-a", &checks(root.path()), false, None)
        .expect("a validation");
    let errors = validation.errors.join("\n");
    assert!(
        validation
            .errors
            .iter()
            .any(|e| e.starts_with("wallpaper.variant.dusk.image") && e.contains("`dusk.png`")),
        "{errors}"
    );
    assert!(
        validation
            .errors
            .iter()
            .any(|e| e.starts_with("wallpaper.aspects") && e.contains("`dusk.21x9.png`")),
        "{errors}"
    );
}

/// A catalog of `looks` under `origin`, with a cache, state and config
/// home beside it.
struct Desk {
    catalog: Catalog,
    root: tempfile::TempDir,
}

impl Desk {
    fn new(root: tempfile::TempDir, origin: Origin) -> Self {
        let catalog = discover_ordered(&[(root.path().join("looks"), origin)]);
        assert!(catalog.notes.is_empty(), "{:?}", catalog.notes);
        Self { catalog, root }
    }

    fn state(&self) -> PathBuf {
        self.root.path().join("state")
    }

    fn apply(&self, name: &str, wallpaper: WallpaperChoice) -> Result<ApplyReport, ApplyFailure> {
        let checks = checks(self.root.path());
        let mut compositor = FakeCompositor::not_running();
        let mut options = options();
        options.wallpaper = wallpaper;
        apply_with_live(
            name,
            &options,
            &self.catalog,
            &self.root.path().join("cache"),
            &self.state(),
            Some(&self.root.path().join("config")),
            &mut compositor,
            &[],
            &checks,
            &FakeDconf::absent(),
            &ScriptedLeaves::failing(),
            &[],
        )
    }

    /// A login `sync` whose declared default is the live choice `name`,
    /// so it re-resolves that choice and the wallpaper it wears.
    fn sync(&self, name: &str) -> ApplyReport {
        let roots = self.root.path().join("rendered-roots");
        std::fs::create_dir_all(&roots).expect("a roots dir");
        let mut compositor = FakeCompositor::not_running();
        sync_with(
            Some(Some(name.to_owned())),
            Vec::new(),
            TargetSkips::default(),
            Vec::new(),
            &SyncOptions {
                lock_wait: std::time::Duration::from_millis(500),
                no_toolkit: false,
            },
            &self.catalog,
            &self.root.path().join("cache"),
            std::slice::from_ref(&roots),
            &self.state(),
            Some(&self.root.path().join("config")),
            &mut compositor,
            &[],
            &checks(self.root.path()),
            &FakeDconf::absent(),
            &ScriptedLeaves::failing(),
            &[],
        )
        .expect("sync succeeds")
    }

    /// The `[wallpaper] image` the live compositor fragment carries.
    fn worn_image(&self) -> Option<String> {
        let record = record_of(&self.state());
        let text = std::fs::read_to_string(Path::new(&record.rendered).join("scoot.toml"))
            .expect("scoot.toml");
        let parsed: toml::Table = toml::from_str(&text).expect("reparses");
        parsed
            .get("wallpaper")?
            .get("image")?
            .as_str()
            .map(str::to_owned)
    }
}

fn canonical(path: PathBuf) -> String {
    std::fs::canonicalize(path)
        .expect("canonical")
        .to_str()
        .expect("utf-8")
        .to_owned()
}

#[test]
fn apply_still_applies_an_installed_look_missing_its_variant_and_aspect_files() {
    let root = scratch("files-apply-installed");
    let dir = image_look(&root.path().join("looks"), "look-a", "", &["wallpaper.png"]);
    let desk = Desk::new(root, Origin::Installed);
    let report = desk
        .apply("look-a", WallpaperChoice::Keep)
        .expect("an installed look with missing variant and aspect files still applies");
    assert_eq!(report.name, "look-a");
    assert_eq!(
        desk.worn_image(),
        Some(canonical(dir.join("wallpaper.png")))
    );
}

#[test]
fn the_app_wallpaper_image_renders_as_the_file_in_the_look_dir() {
    let root = scratch("files-app-image");
    let dir = image_look(&root.path().join("looks"), "look-a", APP_IMAGE, ALL_FILES);
    let desk = Desk::new(root, Origin::User);
    desk.apply("look-a", WallpaperChoice::Keep)
        .expect("applies");
    assert_eq!(desk.worn_image(), Some(canonical(dir.join("alt.png"))));
}

#[test]
fn an_inherited_app_wallpaper_image_resolves_in_the_base_looks_dir() {
    let root = scratch("files-app-image-inherited");
    let looks = root.path().join("looks");
    let base = image_look(&looks, "look-base", APP_IMAGE, ALL_FILES);
    let child = looks.join("look-child");
    std::fs::create_dir_all(&child).expect("a child dir");
    std::fs::write(
        child.join("look.toml"),
        "schema = 1\nname = \"look-child\"\ntitle = \"Child\"\n\
         description = \"A child.\"\nlicense = \"MIT\"\nextends = \"look-base\"\n",
    )
    .expect("a child manifest");
    let desk = Desk::new(root, Origin::User);
    desk.apply("look-child", WallpaperChoice::Keep)
        .expect("applies");
    assert_eq!(desk.worn_image(), Some(canonical(base.join("alt.png"))));
}

#[test]
fn a_missing_app_wallpaper_image_applies_with_the_looks_own_image_and_a_note() {
    let root = scratch("files-app-image-missing");
    let files: Vec<&str> = ALL_FILES
        .iter()
        .copied()
        .filter(|f| *f != "alt.png")
        .collect();
    let dir = image_look(&root.path().join("looks"), "look-a", APP_IMAGE, &files);
    let desk = Desk::new(root, Origin::Installed);
    let report = desk
        .apply("look-a", WallpaperChoice::Keep)
        .expect("a missing override image never refuses an apply");
    assert_eq!(
        desk.worn_image(),
        Some(canonical(dir.join("wallpaper.png")))
    );
    assert!(
        report.notes.iter().any(|n| n.contains("alt.png")),
        "{:?}",
        report.notes
    );
}

#[test]
fn wearing_another_looks_wallpaper_drops_the_wearers_app_image() {
    let root = scratch("files-app-image-worn");
    let looks = root.path().join("looks");
    image_look(&looks, "look-a", APP_IMAGE, ALL_FILES);
    let lender = image_look(&looks, "look-b", "", ALL_FILES);
    let desk = Desk::new(root, Origin::User);
    desk.apply("look-a", WallpaperChoice::Look("look-b".to_owned()))
        .expect("wears look-b's");
    assert_eq!(
        desk.worn_image(),
        Some(canonical(lender.join("wallpaper.png")))
    );
}

#[test]
fn an_app_wallpaper_image_keys_its_render_apart() {
    let plain = RenderInputs::default();
    let with = RenderInputs {
        scoot_image_abs: Some("/looks/look-a/alt.png".to_owned()),
        ..RenderInputs::default()
    };
    let other = RenderInputs {
        scoot_image_abs: Some("/looks/look-a/other.png".to_owned()),
        ..RenderInputs::default()
    };
    let key = |inputs: &RenderInputs| cache_key(&[], inputs, false, &[], &[]);
    assert_ne!(key(&plain), key(&with));
    assert_ne!(key(&with), key(&other));
}

/// The render version that rendered `[apps.scoot] "wallpaper.image"`
/// verbatim. Its renders sit in users' caches under keys from the same
/// sources and inputs.
const VERBATIM_RENDER_VERSION: u32 = 19;

#[test]
fn a_render_cached_before_the_override_was_resolved_is_never_reused() {
    let root = scratch("files-app-image-prebump");
    image_look(
        &root.path().join("looks"),
        "look-a",
        APP_IMAGE,
        &["wallpaper.png"],
    );
    let desk = Desk::new(root, Origin::User);
    let chain = collect_chain(&desk.catalog, "look-a").expect("a chain");
    // The two renders that keep main's inputs: an override that does not
    // resolve, and one dropped under a worn wallpaper (both `None`).
    let inputs = RenderInputs {
        wallpaper_abs: Some("/looks/look-a/wallpaper.png".to_owned()),
        ..RenderInputs::default()
    };
    assert_ne!(
        cache_key(&chain, &inputs, false, &[], &[]),
        cache_key_at(VERBATIM_RENDER_VERSION, &chain, &inputs, false, &[], &[]),
        "a render holding the relative image would be reused"
    );
}

#[test]
fn a_look_whose_override_does_not_resolve_reuses_its_own_render() {
    let root = scratch("files-app-image-stable");
    let files: Vec<&str> = ALL_FILES
        .iter()
        .copied()
        .filter(|f| *f != "alt.png")
        .collect();
    image_look(&root.path().join("looks"), "look-a", APP_IMAGE, &files);
    let desk = Desk::new(root, Origin::User);
    let first = desk
        .apply("look-a", WallpaperChoice::Keep)
        .expect("applies");
    let again = desk
        .apply("look-a", WallpaperChoice::Keep)
        .expect("applies again");
    assert_eq!(first.rendered, again.rendered, "one key for one look");
    assert!(
        again
            .notes
            .iter()
            .any(|n| n.starts_with("reusing cached render")),
        "{:?}",
        again.notes
    );
}

#[test]
fn a_childs_app_wallpaper_image_wins_over_its_bases() {
    let root = scratch("files-app-image-child-wins");
    let looks = root.path().join("looks");
    image_look(&looks, "look-base", APP_IMAGE, ALL_FILES);
    let child = looks.join("look-child");
    std::fs::create_dir_all(&child).expect("a child dir");
    std::fs::write(
        child.join("look.toml"),
        "schema = 1\nname = \"look-child\"\ntitle = \"Child\"\n\
         description = \"A child.\"\nlicense = \"MIT\"\nextends = \"look-base\"\n\
         \n[apps.scoot]\n\"wallpaper.image\" = \"mine.png\"\n",
    )
    .expect("a child manifest");
    std::fs::write(child.join("mine.png"), PNG).expect("the child's image");
    let desk = Desk::new(root, Origin::User);
    desk.apply("look-child", WallpaperChoice::Keep)
        .expect("applies");
    assert_eq!(desk.worn_image(), Some(canonical(child.join("mine.png"))));
}

#[test]
fn under_a_worn_wallpaper_the_left_out_note_names_the_lenders() {
    let root = scratch("files-app-image-worn-note");
    let looks = root.path().join("looks");
    let files: Vec<&str> = ALL_FILES
        .iter()
        .copied()
        .filter(|f| *f != "alt.png")
        .collect();
    image_look(&looks, "look-a", APP_IMAGE, &files);
    image_look(&looks, "look-b", "", ALL_FILES);
    let desk = Desk::new(root, Origin::User);
    let report = desk
        .apply("look-a", WallpaperChoice::Look("look-b".to_owned()))
        .expect("wears look-b's");
    let note = report
        .notes
        .iter()
        .find(|n| n.contains("alt.png"))
        .unwrap_or_else(|| panic!("no left-out note: {:?}", report.notes));
    assert!(
        note.ends_with("`look-b`'s wallpaper shows") && !note.contains("own wallpaper"),
        "{note}"
    );
}

/// The notes that mention the wearer's `[apps.scoot]` image, `alt.png`.
fn alt_notes(report: &ApplyReport) -> Vec<&str> {
    report
        .notes
        .iter()
        .filter(|n| n.contains("alt.png"))
        .map(String::as_str)
        .collect()
}

/// `look-a` with its `[apps.scoot]` image present and `look-b` to lend
/// a wallpaper, applied wearing look-b's.
fn wearing_with_the_app_image_present(tag: &str) -> (Desk, ApplyReport, PathBuf) {
    let root = scratch(tag);
    let looks = root.path().join("looks");
    image_look(&looks, "look-a", APP_IMAGE, ALL_FILES);
    let lender = image_look(&looks, "look-b", "", ALL_FILES);
    let desk = Desk::new(root, Origin::User);
    let report = desk
        .apply("look-a", WallpaperChoice::Look("look-b".to_owned()))
        .expect("wears look-b's");
    (desk, report, lender)
}

/// Every note on the wearer's `[apps.scoot]` image says it was set
/// aside for the lender's wallpaper, never that it is the image in use.
fn assert_set_aside_for_the_lenders(report: &ApplyReport) {
    let notes = alt_notes(report);
    assert!(
        !notes.is_empty(),
        "no note on the set-aside image: {:?}",
        report.notes
    );
    for note in notes {
        assert!(
            !note.starts_with("[apps.scoot] wallpaper.image: ")
                && note.contains("set aside")
                && note.ends_with("`look-b`'s wallpaper shows"),
            "{note}"
        );
    }
}

#[test]
fn apply_wearing_another_wallpaper_notes_the_present_app_image_as_set_aside() {
    let (desk, report, lender) = wearing_with_the_app_image_present("files-app-image-worn-present");
    assert_set_aside_for_the_lenders(&report);
    assert_eq!(
        desk.worn_image(),
        Some(canonical(lender.join("wallpaper.png")))
    );
}

#[test]
fn sync_keeping_a_worn_wallpaper_notes_the_present_app_image_as_set_aside() {
    let (desk, _, lender) = wearing_with_the_app_image_present("files-app-image-sync-present");
    let report = desk.sync("look-a");
    assert!(
        report
            .notes
            .iter()
            .any(|n| n == "wallpaper worn from `look-b`"),
        "the sync must still wear look-b's: {:?}",
        report.notes
    );
    assert_set_aside_for_the_lenders(&report);
    assert_eq!(
        desk.worn_image(),
        Some(canonical(lender.join("wallpaper.png")))
    );
}

#[test]
fn sync_keeping_a_worn_wallpaper_names_the_lenders_in_the_left_out_note() {
    let root = scratch("files-app-image-sync-missing");
    let looks = root.path().join("looks");
    let files: Vec<&str> = ALL_FILES
        .iter()
        .copied()
        .filter(|f| *f != "alt.png")
        .collect();
    image_look(&looks, "look-a", APP_IMAGE, &files);
    image_look(&looks, "look-b", "", ALL_FILES);
    let desk = Desk::new(root, Origin::User);
    desk.apply("look-a", WallpaperChoice::Look("look-b".to_owned()))
        .expect("wears look-b's");
    let report = desk.sync("look-a");
    let notes = alt_notes(&report);
    assert!(!notes.is_empty(), "no left-out note: {:?}", report.notes);
    for note in notes {
        assert!(
            note.ends_with("`look-b`'s wallpaper shows") && !note.contains("own wallpaper"),
            "{note}"
        );
    }
}

#[test]
fn apply_without_a_worn_wallpaper_notes_the_app_image_in_use() {
    let root = scratch("files-app-image-own-note");
    let dir = image_look(&root.path().join("looks"), "look-a", APP_IMAGE, ALL_FILES);
    let desk = Desk::new(root, Origin::User);
    let report = desk
        .apply("look-a", WallpaperChoice::Keep)
        .expect("applies");
    let expected = format!(
        "[apps.scoot] wallpaper.image: {}",
        canonical(dir.join("alt.png"))
    );
    assert_eq!(
        alt_notes(&report),
        [expected.as_str()],
        "{:?}",
        report.notes
    );
}
