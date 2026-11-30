//! `scoot look new NAME --from BASE`: start a user-authored look.
//!
//! Writes `$XDG_DATA_HOME/scoot/user-looks/NAME/look.toml` with
//! `extends = "BASE"`, so the new look inherits every token and overrides
//! from there. BASE names a *source* look — shipped, declared or
//! user-authored (a look made with `new` chains onto the next one) — never
//! a rendered look and never an installed one. Works with no Nix: a plain
//! binary install carries the same catalog directories as plain files.
//!
//! `scoot look new NAME --from-image PATH [--dark|--light]` writes a whole
//! look instead: the image copied in as `wallpaper.<ext>`, `scootbg
//! sample-image` run over that copy (decode, EXIF orientation, at most 256
//! px a side), and `scoot_look::from_image` turning the pixels into the
//! palette, terminal colors and `look.toml`, re-checked against the
//! shipped contrast bars and then validated like `scoot look validate`.
//! The look `extends` a designed look and writes only the colors the
//! image decides (`scoot_look::from_image::look_toml`): `--base LOOK`
//! names it, else the shipped look for the image's polarity
//! (`scoot_look::from_image::default_base`: afterglow or linen). Without that
//! look in the catalog, or with `--no-base`, the look is complete instead.
//!
//! Both build the look in a [`stage::Stage`] outside every catalog
//! directory and publish it with one `rename` only once it is whole (and,
//! for `--from-image`, valid). A failure, or a kill part way, never leaves
//! a half-made `user-looks/NAME` behind.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use scoot_look::catalog::{Catalog, data_home};
use scoot_look::from_image::{
    Base, Emit, Generated, MAX_PPM_BYTES, build_from, default_base, generate, parse_ppm,
};
use scoot_look::schema::Polarity;

use super::ImageBase;
use super::apply::Validation;
use stage::Stage;

mod run;
pub mod stage;

pub(super) use run::run_new_from_image;

/// Creates the source look `name` extending `base`: validates both names,
/// resolves the base through the catalog (refusing unknown and installed
/// bases), refuses a name the catalog or the directory already holds, and
/// writes the manifest. Returns the new directory.
pub fn create_new(name: &str, base: &str, catalog: &Catalog) -> Result<PathBuf, String> {
    let parent = user_looks_dir()?;
    create_new_into(name, base, catalog, &parent)
}

/// [`create_new`] with the parent directory explicit, so tests pin it
/// without touching the process environment.
pub fn create_new_into(
    name: &str,
    base: &str,
    catalog: &Catalog,
    parent: &Path,
) -> Result<PathBuf, String> {
    if !scoot_look::grammar::is_name(name) {
        return Err(format!("`{name}` is not a look name ([a-z0-9-]{{1,32}})"));
    }
    check_base(base, catalog)?;
    let stage = Stage::new(name, catalog, parent)?;
    let manifest = stage.dir().join("look.toml");
    std::fs::write(&manifest, new_manifest(name, base)).map_err(|error| {
        format!(
            "cannot write {}: {error}",
            stage.target().join("look.toml").display()
        )
    })?;
    stage.publish()
}

/// Refuses a base that is not a look name, not in the catalog, or an
/// installed look (applied, never extended).
fn check_base(base: &str, catalog: &Catalog) -> Result<(), String> {
    if !scoot_look::grammar::is_name(base) {
        return Err(format!("`{base}` is not a look name ([a-z0-9-]{{1,32}})"));
    }
    let entry = catalog.find(base).ok_or_else(|| {
        let mut names: Vec<&str> = catalog
            .entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        names.sort();
        if names.is_empty() {
            format!(
                "unknown base look `{base}`: {}",
                super::empty_catalog_hint()
            )
        } else {
            format!(
                "unknown base look `{base}` (available: {})",
                names.join(", ")
            )
        }
    })?;
    if !entry.origin.extendable() {
        return Err(format!(
            "`{base}` is an installed look and can be applied but never extended"
        ));
    }
    Ok(())
}

/// A look generated from an image.
#[derive(Debug)]
pub struct FromImage {
    /// The new look's directory (`user-looks/NAME`): there only when
    /// [`FromImage::published`].
    pub dir: PathBuf,
    /// Whether the look validated and was moved into the catalog. A look
    /// that did not is gone; [`FromImage::validation`] says why.
    pub published: bool,
    /// The validator's report, its paths naming [`FromImage::dir`].
    pub validation: Validation,
    /// The look it extends, if any: `--base`'s, the default base, or none.
    pub base: Option<String>,
    /// Said beside the report: a default base the catalog lacks.
    pub notes: Vec<String>,
    /// The bar's opacity as the written look draws it
    /// ([`scoot_look::from_image::bar_opacity_of`]): the base's, else
    /// [`scoot_look::from_image::BAR_OPACITY`], unless the generator raised
    /// it so the new text reads over any wallpaper.
    pub bar_opacity: f64,
    /// The wallpaper's file name inside it.
    pub image: String,
    pub generated: Generated,
    /// Reported (non-refusing) contrast shortfalls; none for a real image.
    pub warnings: Vec<String>,
}

/// How long `scootbg sample-image` may run: a 16384x16384 decode takes a
/// few seconds; anything longer is a hung helper.
pub const SAMPLE_TIMEOUT: Duration = Duration::from_secs(30);

/// Runs `scootbg sample-image PATH` (beside this binary, then on `PATH`)
/// and returns its pixel map.
pub fn sample_with_scootbg(path: &Path) -> Result<Vec<u8>, String> {
    let scootbg = super::apply::find_binary("scootbg").ok_or_else(|| {
        "`--from-image` needs `scootbg` (it decodes the image): install scootbg beside scoot or on PATH"
            .to_owned()
    })?;
    sample_with(&scootbg, path)
}

/// Runs `scootbg sample-image PATH` with the `scootbg` at `scootbg`. The
/// path goes to it as is (no lossy conversion): any file name the
/// filesystem holds is sampled.
pub fn sample_with(scootbg: &Path, path: &Path) -> Result<Vec<u8>, String> {
    let out = super::bounded::run_bounded_capped(
        scootbg,
        &[std::ffi::OsStr::new("sample-image"), path.as_os_str()],
        SAMPLE_TIMEOUT,
        MAX_PPM_BYTES,
    )
    .map_err(|error| format!("cannot sample the image: {error}"))?;
    if !out.status.success() {
        let detail = String::from_utf8_lossy(&out.stderr);
        let detail = detail.lines().next().unwrap_or_default().trim();
        let detail = detail.strip_prefix("scootbg: ").unwrap_or(detail);
        return Err(if detail.is_empty() {
            "scootbg could not read the image".to_owned()
        } else {
            format!("scootbg could not read the image: {detail}")
        });
    }
    Ok(out.stdout)
}

/// Reads the source image: a regular file (opened without blocking, so a
/// FIFO refuses instead of hanging), at most [`super::apply::MAX_IMAGE_BYTES`],
/// in a format scootbg shows. Returns the bytes and the extension to save
/// them under.
fn read_image(path: &Path) -> Result<(Vec<u8>, &'static str), String> {
    use rustix::fs::{FileType, Mode, OFlags, fstat, open};
    let fd = open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY,
        Mode::empty(),
    )
    .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    let stat = fstat(&fd).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(format!("{} is not a regular file", path.display()));
    }
    let cap = super::apply::MAX_IMAGE_BYTES;
    let mut bytes = Vec::new();
    std::fs::File::from(fd)
        .take(cap + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if bytes.len() as u64 > cap {
        return Err(format!(
            "{} is over the {cap} byte cap for a wallpaper: pick a smaller file",
            path.display()
        ));
    }
    let head = &bytes[..bytes.len().min(12)];
    let ext = match super::apply::sniff_format(head) {
        Some("PNG") => "png",
        Some("JPEG") => "jpg",
        Some("GIF") => "gif",
        Some("WebP") => "webp",
        _ => {
            return Err(format!(
                "{} is not an image scootbg shows (PNG, JPEG, GIF or WebP)",
                path.display()
            ));
        }
    };
    Ok((bytes, ext))
}

/// Creates the look `name` from the image at `image`: see the module
/// docs. Uses the real `scootbg` and validates as `scoot look validate`
/// does.
pub fn create_from_image(
    name: &str,
    image: &Path,
    polarity: Option<Polarity>,
    base: &ImageBase,
    catalog: &Catalog,
) -> Result<FromImage, String> {
    let parent = user_looks_dir()?;
    let checks = super::apply::ProdChecks::new();
    let validate = |dir: &Path| {
        super::apply::validate_dir(dir, scoot_look::Origin::User, catalog, &checks, false, None)
    };
    create_from_image_into(
        name,
        image,
        polarity,
        base,
        catalog,
        &parent,
        &sample_with_scootbg,
        &validate,
    )
}

/// The sampler [`create_from_image_into`] runs: an image path in, a
/// binary pixel map out.
pub type Sampler<'a> = &'a dyn Fn(&Path) -> Result<Vec<u8>, String>;

/// The validator [`create_from_image_into`] runs over the staged look.
pub type Validator<'a> = &'a dyn Fn(&Path) -> Result<Validation, String>;

/// [`create_from_image`] with the parent directory, the sampler and the
/// validator explicit, so tests pin them without touching the
/// environment. The look is built and validated in a [`Stage`] and
/// published only when it validates; a look that does not is removed and
/// comes back with `published: false` and the validator's errors. A
/// failure before validation is an `Err`, and nothing is left behind.
#[allow(clippy::too_many_arguments)]
pub fn create_from_image_into(
    name: &str,
    image: &Path,
    polarity: Option<Polarity>,
    base: &ImageBase,
    catalog: &Catalog,
    parent: &Path,
    sample: Sampler<'_>,
    validate: Validator<'_>,
) -> Result<FromImage, String> {
    if !scoot_look::grammar::is_name(name) {
        return Err(format!("`{name}` is not a look name ([a-z0-9-]{{1,32}})"));
    }
    // Everything that can refuse without writing runs first: a named base
    // is checked before the image is read.
    let sources = catalog.sources();
    let resolve_base = |base: &str| -> Result<(String, scoot_look::ResolvedLook), String> {
        check_base(base, catalog)?;
        let look = scoot_look::resolve(&sources, base)
            .map_err(|error| format!("cannot resolve base `{base}`: {error}"))?;
        Ok((base.to_owned(), look))
    };
    let mut notes = Vec::new();
    let mut resolved_base = match base {
        ImageBase::Named(base) => Some(resolve_base(match catalog.migrate(base) {
            Some(new) => {
                notes.push(scoot_look::retired::note(base, new));
                new
            }
            None => base,
        })?),
        ImageBase::Default | ImageBase::None => None,
    };
    let (bytes, ext) = read_image(image)?;
    // Dropped on every early return below: the stage goes with it.
    let stage = Stage::new(name, catalog, parent)?;
    let file = format!("wallpaper.{ext}");
    let copy = stage.dir().join(&file);
    std::fs::write(&copy, &bytes)
        .map_err(|error| format!("cannot write {}: {error}", copy.display()))?;
    drop(bytes);
    // Sample the copy, not the source: the look's wallpaper is exactly
    // the bytes its palette came from. A refusal names the user's file,
    // not the staged copy.
    let ppm = sample(&copy).map_err(|error| {
        error.replace(&copy.display().to_string(), &image.display().to_string())
    })?;
    let pixels = parse_ppm(&ppm).map_err(|error| format!("scootbg sample-image: {error}"))?;
    let source = image
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let generated = generate(&pixels, polarity);
    // The default base follows the polarity the image gave (or the one
    // asked for). A catalog without it (no shipped looks installed, or a
    // user look by that name that does not resolve) makes a complete look
    // instead, and says so: the image's look is never refused for it.
    if *base == ImageBase::Default {
        let want = default_base(generated.polarity);
        match catalog.find(want) {
            Some(entry) if entry.origin.extendable() => match resolve_base(want) {
                Ok(found) => resolved_base = Some(found),
                Err(error) => notes.push(format!(
                    "the default base `{want}` does not resolve ({error}): made a complete look"
                )),
            },
            _ => notes.push(format!(
                "the default base `{want}` is not in the catalog: made a complete look"
            )),
        }
    }
    let emit = Emit {
        name,
        image: Some(&file),
        source: &source,
        base: resolved_base.as_ref().map(|(name, look)| Base {
            name,
            look,
            sources: &sources,
        }),
    };
    let (generated, text, warnings) = build_from(generated, &emit)?;
    // As the written look draws it: the base's, or the complete look's own,
    // unless the generator raised it for the new text.
    let bar_opacity =
        scoot_look::from_image::bar_opacity_of(&text, emit.base.as_ref().map(|base| base.sources))
            .unwrap_or(scoot_look::from_image::BAR_OPACITY);
    let manifest = stage.dir().join("look.toml");
    std::fs::write(&manifest, text)
        .map_err(|error| format!("cannot write {}: {error}", manifest.display()))?;
    // The report names where the look lives, not the stage it was built in.
    let staged = stage.dir().display().to_string();
    let target = stage.target().display().to_string();
    let renamed = |lines: Vec<String>| -> Vec<String> {
        lines
            .into_iter()
            .map(|line| line.replace(&staged, &target))
            .collect()
    };
    let validation = validate(stage.dir())
        .map_err(|error| format!("{} (nothing was kept)", error.replace(&staged, &target)))?;
    let validation = Validation {
        errors: renamed(validation.errors),
        warnings: renamed(validation.warnings),
        notes: renamed(validation.notes),
    };
    let dir = stage.target().to_path_buf();
    let published = validation.errors.is_empty();
    if published {
        stage.publish()?;
    }
    Ok(FromImage {
        dir,
        published,
        validation,
        base: resolved_base.map(|(name, _)| name),
        notes,
        bar_opacity,
        image: file,
        generated,
        warnings,
    })
}

#[cfg(test)]
mod tests;

/// The user-looks directory: `$XDG_DATA_HOME/scoot/user-looks`, else
/// `~/.local/share/scoot/user-looks`. `None` only when no home resolves.
pub fn user_looks_dir() -> Result<PathBuf, String> {
    let xdg = std::env::var_os("XDG_DATA_HOME");
    let home = std::env::var_os("HOME");
    data_home(xdg.as_deref(), home.as_deref())
        .map(|base| base.join("scoot/user-looks"))
        .ok_or_else(|| "no home resolves: set XDG_DATA_HOME or HOME".to_owned())
}

/// The starting manifest: the name, a title to rename, and the base. Every
/// other token inherits from the base until the author overrides it below
/// (colors are `#rrggbb`; the full token list is the look format
/// reference). The description inherits too, until the look earns its own.
fn new_manifest(name: &str, base: &str) -> String {
    format!(
        "\
schema = 1
name = \"{name}\"
title = \"{name}\"
extends = \"{base}\"

# Override any token from {base} below. Examples:
#
# [palette]
# accent = \"#FFA45C\"
#
# [fonts]
# size = 11
"
    )
}
