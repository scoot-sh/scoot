//! The picture behind the card: the file decoded once for each output size,
//! kept only as the small blurred copy that size shows
//! (`picture::soften`), so a wallpaper costs tens of kilobytes once it is
//! up.
//!
//! The screen never waits for it: the first frame shows the look's color,
//! and the picture follows. One that cannot be used leaves the color.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use scootui::auth_screen::image::{self, Image, Limits};
use scootui::auth_screen::picture::{
    MAX_PICTURE_BYTES, MAX_PIXELS, MAX_SIDE, Picture, open_regular, soften,
};

#[cfg(test)]
mod tests;

const LIMITS: Limits = Limits {
    side: MAX_SIDE,
    pixels: MAX_PIXELS,
};

#[derive(Debug, Default)]
pub struct Wallpaper {
    path: Option<PathBuf>,
    made: Vec<((u32, u32), Picture)>,
}

impl Wallpaper {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self {
            path,
            made: Vec::new(),
        }
    }

    /// The picture for an output of this size, once made.
    pub fn of(&self, size: (u32, u32)) -> Option<&Picture> {
        self.made
            .iter()
            .find(|(made, _)| *made == size)
            .map(|(_, picture)| picture)
    }

    /// Whether an output of this size still waits for its picture.
    pub fn owed(&self, size: (u32, u32)) -> bool {
        self.path.is_some() && size.0 > 0 && size.1 > 0 && self.of(size).is_none()
    }

    /// Makes the picture for every size in `sizes` that waits for one. An
    /// error is the last: the picture is not tried again.
    pub fn make(&mut self, sizes: &[(u32, u32)]) -> Result<(), String> {
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let image = match load(path) {
            Ok(image) => image,
            Err(why) => {
                self.path = None;
                return Err(why);
            }
        };
        // Sizes no output has any more go.
        self.made.retain(|(size, _)| sizes.contains(size));
        for &size in sizes {
            if self.of(size).is_none()
                && let Some(picture) = soften(&image, size)
            {
                self.made.push((size, picture));
            }
        }
        Ok(())
    }
}

fn load(path: &Path) -> Result<Image, String> {
    let named = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    // The admin names it, so a link is followed: a distribution's default
    // background is one.
    let real = std::fs::canonicalize(path).map_err(|error| named(&error))?;
    let mut bytes = Vec::new();
    open_regular(&real, MAX_PICTURE_BYTES)?
        .take(MAX_PICTURE_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|error| named(&error))?;
    image::decode(&bytes, LIMITS).map_err(|error| named(&error))
}
