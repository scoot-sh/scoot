//! The user's avatar: their AccountsService picture, else scootui's
//! initials tile in their own color.
//!
//! The file is read and checked by scootui's
//! [`account_picture`](scootui::auth_screen::account_picture), which the
//! login screen reads with too (its threat model is there). scootlock reads
//! it once, after it has asked for the lock and before the first frame: a
//! big picture delays the first frame (and the ready line), never the lock
//! request itself. Any refusal draws the initials tile; only a missing file
//! is silent. Neither stops or delays the lock.

use std::path::Path;

pub use scootui::auth_screen::account_picture::{
    ICONS_DIR, LIMITS, MAX_ICON_BYTES, MAX_PIXELS, MAX_SIDE, NoPicture, decode, fits, icon_path,
    image, load,
};
pub use scootui::auth_screen::image::{Image, Limits};
use scootui::entry::Avatar;
#[cfg(test)]
use scootui::entry::AvatarPicture;

#[cfg(test)]
mod tests;

/// The avatar of `login` with full name `full_name`: its picture from
/// `dir` (AccountsService's [`ICONS_DIR`]) when one loads, else the
/// initials tile. A refused file is said once on stderr; a missing one is
/// not.
pub fn avatar(dir: &Path, login: &[u8], full_name: &str) -> Avatar {
    let shown = String::from_utf8_lossy(login);
    let avatar = Avatar::new(&shown, full_name);
    match load(dir, login) {
        Ok(picture) => avatar.with_picture(picture),
        Err(NoPicture::Missing) => avatar,
        Err(NoPicture::Refused(why)) => {
            scoot_rt::print::warn(format_args!(
                "scootlock: avatar: {why}; showing the initials"
            ));
            avatar
        }
    }
}
