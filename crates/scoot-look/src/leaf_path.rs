//! Where a look's static leaf (`apps/helix.toml`, ...) lives on disk,
//! found without following a symlink.
//!
//! `scoot-look build` and `scoot look apply` both read the leaf through
//! [`locate_leaf`], so one rule decides both: no component of the path
//! below the look directory may be a symlink, whether it points inside the
//! look, outside it, nowhere or in a loop. The look directory itself may be
//! one (a catalog entry linked to the store is how home-manager installs a
//! look); only what the look carries is checked.
//!
//! The check is a `symlink_metadata` walk, so a link swapped in between the
//! walk and the read is the reader's job: the leaf is opened `O_NOFOLLOW`
//! and an `ELOOP` refuses. A directory component swapped for a link in that
//! window is the one gap; it takes a write to the look directory, which is
//! already the same user's trust domain.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The path of `rel` inside `base`, `Ok(None)` when it (or a directory on
/// the way to it) is absent, and an error for a symlink at any component
/// or a stat that fails for another reason (permissions, say). `rel` is a
/// normalized relative path (`check_relative_path` shape).
///
/// Presence only: the caller still reads the file with a no-follow open
/// that requires a regular file, so a directory or FIFO at the leaf refuses
/// there.
pub fn locate_leaf(base: &Path, rel: &str) -> Result<Option<PathBuf>, String> {
    let mut path = base.to_path_buf();
    let mut parts = rel.split('/').peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(format!("cannot stat {}: {error}", path.display())),
        };
        if meta.is_symlink() {
            return Err(format!("refused: {} is a symlink", path.display()));
        }
        // A regular file where a directory belongs: nothing below it.
        if parts.peek().is_some() && !meta.is_dir() {
            return Ok(None);
        }
    }
    Ok(Some(path))
}

/// Why the look's own file `[wallpaper] image` is not a regular file
/// inside `dir`, found with [`locate_leaf`]'s no-follow walk: missing, a
/// directory or other non-file, or a symlink at any component. `None` when
/// it is one, and when there is nothing local to check: no `[wallpaper]`
/// table (an `extends` child inherits its base's image, which lives in the
/// base's directory), a color, an `https://` URL, or a path the grammar
/// refuses (that error is the grammar's, and such a path is never probed).
pub fn wallpaper_file_error(dir: &Path, raw: &crate::RawLook) -> Option<String> {
    let image = base_image(raw)?;
    image_file_error(dir, "wallpaper.image", image)
}

/// Every wallpaper file the look itself names that is not a regular file
/// inside `dir`, one line each, by [`wallpaper_file_error`]'s rule: the
/// base image, each `[wallpaper.variant.<name>]` image beside it, each
/// `aspects` shape after the first (the image's own) beside the base and
/// beside each variant (`<stem>.<W>x<H>.<ext>`, scootbg's `file_for`), and
/// `[apps.scoot] "wallpaper.image"`. Only a path its grammar accepts is
/// probed: nothing beside a refused base, no variant image that is not a
/// bare image file name, no `aspects` that does not parse, no value the
/// allowlist refuses. Those errors are the grammar's.
pub fn wallpaper_files_errors(dir: &Path, raw: &crate::RawLook) -> Vec<String> {
    let mut errors = Vec::new();
    if let Some(base) = base_image(raw) {
        errors.extend(image_file_error(dir, "wallpaper.image", base));
        let wallpaper = raw.wallpaper.as_ref().filter(|w| w.color.is_none());
        let beside = base.rfind('/').map_or("", |slash| &base[..=slash]);
        let mut images = vec![base.to_owned()];
        for (name, variant) in wallpaper
            .and_then(|w| w.variant.as_ref())
            .into_iter()
            .flatten()
        {
            let file = variant.image.as_str();
            if file.contains('/') || !crate::grammar::is_image_file_name(file) {
                continue;
            }
            let rel = format!("{beside}{file}");
            errors.extend(image_file_error(
                dir,
                &format!("wallpaper.variant.{name}.image"),
                &rel,
            ));
            images.push(rel);
        }
        let aspects = wallpaper
            .and_then(|w| w.aspects.as_deref())
            .filter(|text| crate::schema::aspects_problem(text).is_none());
        for (w, h) in aspects.into_iter().flat_map(parsed_aspects).skip(1) {
            for image in &images {
                let rel = aspect_file(image, w, h);
                errors.extend(image_file_error(dir, "wallpaper.aspects", &rel));
            }
        }
    }
    if let Some(value) = raw.apps.get("scoot").and_then(|t| t.get("wallpaper.image"))
        && let toml::Value::String(image) = value
        && crate::allowlist::check_app_value("scoot", "wallpaper.image", value).is_none()
    {
        errors.extend(image_file_error(dir, "apps.scoot[wallpaper.image]", image));
    }
    errors
}

/// The look's own `[wallpaper] image` when it is a relative path the
/// grammar accepts: no table (inherited), a color, a URL or a refused
/// path give `None`.
fn base_image(raw: &crate::RawLook) -> Option<&str> {
    let image = raw.wallpaper.as_ref()?.image.as_deref()?;
    (!image.contains("://")
        && crate::grammar::check_relative_path("wallpaper.image", image).is_none())
    .then_some(image)
}

/// Each `W:H` of an `aspects` list [`crate::schema::aspects_problem`]
/// accepted, as numbers (`"016:9"` is `16x9`, as scootbg reads it).
fn parsed_aspects(text: &str) -> impl Iterator<Item = (u32, u32)> + '_ {
    text.split(',').filter_map(|entry| {
        let (w, h) = entry.trim_matches(' ').split_once(':')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    })
}

/// The file beside `image` for the aspect `w:h`: `.<W>x<H>` before the
/// file name's extension (the last `.` of the name, unless it leads it),
/// or at the end without one. scootbg's `aspect::file_for`.
pub(crate) fn aspect_file(image: &str, w: u32, h: u32) -> String {
    let name_at = image.rfind('/').map_or(0, |slash| slash + 1);
    let tag = format!(".{w}x{h}");
    match image[name_at..].rfind('.').filter(|&dot| dot > 0) {
        Some(dot) => {
            let at = name_at + dot;
            format!("{}{tag}{}", &image[..at], &image[at..])
        }
        None => format!("{image}{tag}"),
    }
}

/// Why `rel`, a relative path the grammar accepted, is not a regular file
/// inside `dir` ([`locate_leaf`]'s walk), as an error line under `field`.
fn image_file_error(dir: &Path, field: &str, rel: &str) -> Option<String> {
    let path = match locate_leaf(dir, rel) {
        Ok(Some(path)) => path,
        Ok(None) => {
            return Some(format!(
                "{field}: `{rel}` is missing from the look directory"
            ));
        }
        Err(error) => return Some(format!("{field}: `{rel}`: {error}")),
    };
    match std::fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() => None,
        Ok(_) => Some(format!("{field}: `{rel}` is not a regular file")),
        Err(error) => Some(format!("{field}: cannot stat {}: {error}", path.display())),
    }
}

#[cfg(test)]
mod tests;
