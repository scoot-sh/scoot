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
//! shipped contrast bars before it is written. With `--base LOOK` the
//! look `extends` that source look instead and writes only the colors the
//! image decides (`scoot_look::from_image::look_toml`). Any failure
//! removes the directory: a half-made look never lingers in the catalog.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use scoot_look::catalog::{Catalog, data_home};
use scoot_look::from_image::{Base, Emit, Generated, MAX_PPM_BYTES, build, parse_ppm};
use scoot_look::schema::Polarity;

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
    let dir = claim_dir(name, catalog, parent)?;
    let manifest = new_manifest(name, base);
    // The dir is ours alone (just created); a failure here removes it, so
    // a half-made look never lingers in the catalog.
    if let Err(error) = std::fs::write(dir.join("look.toml"), manifest) {
        std::fs::remove_dir_all(&dir).ok();
        return Err(format!(
            "cannot write {}: {error}",
            dir.join("look.toml").display()
        ));
    }
    Ok(dir)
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

/// Refuses a name the catalog or the directory already holds, then creates
/// `parent/name` and returns it.
fn claim_dir(name: &str, catalog: &Catalog, parent: &Path) -> Result<PathBuf, String> {
    if catalog.find(name).is_some() {
        return Err(format!(
            "`{name}` is already a look: pick another name (nothing was written)"
        ));
    }
    let dir = parent.join(name);
    if dir.symlink_metadata().is_ok() {
        return Err(format!(
            "`{}` already exists: pick another name (nothing was written)",
            dir.display()
        ));
    }
    std::fs::create_dir_all(parent)
        .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    // `create_dir`, not `create_dir_all`: a directory that appeared since
    // the check above refuses instead of being written into.
    std::fs::create_dir(&dir).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!(
                "`{}` already exists: pick another name (nothing was written)",
                dir.display()
            )
        } else {
            format!("cannot create {}: {error}", dir.display())
        }
    })?;
    Ok(dir)
}

/// A look generated from an image.
#[derive(Debug)]
pub struct FromImage {
    /// The new look's directory.
    pub dir: PathBuf,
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
    let out = super::bounded::run_bounded_capped(
        &scootbg,
        &["sample-image", &path.to_string_lossy()],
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
/// docs. Uses the real `scootbg`.
pub fn create_from_image(
    name: &str,
    image: &Path,
    polarity: Option<Polarity>,
    base: Option<&str>,
    catalog: &Catalog,
) -> Result<FromImage, String> {
    let parent = user_looks_dir()?;
    create_from_image_into(
        name,
        image,
        polarity,
        base,
        catalog,
        &parent,
        &sample_with_scootbg,
    )
}

/// [`create_from_image`] with the parent directory and the sampler
/// explicit, so tests pin both without touching the environment.
pub fn create_from_image_into(
    name: &str,
    image: &Path,
    polarity: Option<Polarity>,
    base: Option<&str>,
    catalog: &Catalog,
    parent: &Path,
    sample: &dyn Fn(&Path) -> Result<Vec<u8>, String>,
) -> Result<FromImage, String> {
    if !scoot_look::grammar::is_name(name) {
        return Err(format!("`{name}` is not a look name ([a-z0-9-]{{1,32}})"));
    }
    // Everything that can refuse without writing runs first.
    let sources = catalog.sources();
    let resolved_base = match base {
        Some(base) => {
            check_base(base, catalog)?;
            let look = scoot_look::resolve(&sources, base)
                .map_err(|error| format!("cannot resolve base `{base}`: {error}"))?;
            Some((base, look))
        }
        None => None,
    };
    let (bytes, ext) = read_image(image)?;
    let dir = claim_dir(name, catalog, parent)?;
    let made = (|| {
        let file = format!("wallpaper.{ext}");
        let copy = dir.join(&file);
        std::fs::write(&copy, &bytes)
            .map_err(|error| format!("cannot write {}: {error}", copy.display()))?;
        // Sample the copy, not the source: the look's wallpaper is
        // exactly the bytes its palette came from.
        // A refusal names the user's file, not the copy about to go.
        let ppm = sample(&copy).map_err(|error| {
            error.replace(&copy.display().to_string(), &image.display().to_string())
        })?;
        let pixels = parse_ppm(&ppm).map_err(|error| format!("scootbg sample-image: {error}"))?;
        let source = image
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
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
        let (generated, text, warnings) = build(&pixels, polarity, &emit)?;
        let manifest = dir.join("look.toml");
        std::fs::write(&manifest, text)
            .map_err(|error| format!("cannot write {}: {error}", manifest.display()))?;
        Ok(FromImage {
            dir: dir.clone(),
            image: file,
            generated,
            warnings,
        })
    })();
    if made.is_err() {
        // Ours alone (just created): nothing half-made stays behind.
        std::fs::remove_dir_all(&dir).ok();
    }
    made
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
