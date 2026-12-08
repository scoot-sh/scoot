//! A card's pictures: what its tile and its image are loaded from, and
//! when. A picture loads when the card arrives, when what names it changes
//! (a replace, a new icon theme) and when the scale it draws at changes;
//! never on a repaint.

use std::path::PathBuf;
use std::sync::Arc;

use scootui::icon::theme::{self, Formats, Lookup};

use super::{decode_file, decode_icon};
use crate::model::store::{Icon, Notification};
use crate::view::render::{Art, Asked, IconBits};

#[cfg(test)]
mod tests;

/// Where theme names and desktop entries are looked up.
pub(super) struct Sources {
    icon_bases: Vec<PathBuf>,
    data_dirs: Vec<PathBuf>,
    /// The installed themes, read once for a burst of cards.
    lookup: Lookup,
}

impl Sources {
    /// The XDG directories, read from the environment once.
    pub(super) fn from_env() -> Self {
        Self {
            icon_bases: theme::theme_bases(),
            data_dirs: theme::data_dirs(),
            lookup: Lookup::default(),
        }
    }

    /// Brings `art` up to date with `note`, under the icon theme `theme`;
    /// true when a picture changed, which the layout cannot see.
    ///
    /// The tile is the app's icon; with none, or a theme name nothing has,
    /// the `desktop-entry`'s icon. The image is the notification's own.
    pub(super) fn load(
        &mut self,
        art: &mut Art,
        note: &Notification,
        theme: &str,
        tile_side: u32,
        image_side: u32,
    ) -> bool {
        let entry = match note.icon {
            Icon::None | Icon::Name(_) => note.desktop_entry.as_str(),
            _ => "",
        };
        let tile = self.slot(
            (&mut art.tile, &mut art.tile_asked),
            (&note.icon, entry),
            theme,
            tile_side,
        );
        let image = self.slot(
            (&mut art.image, &mut art.image_asked),
            (&note.image, ""),
            theme,
            image_side,
        );
        tile || image
    }

    /// One picture and the note of what it was loaded for. Allocates only
    /// when it loads.
    fn slot(
        &mut self,
        (bits, asked): (&mut Option<IconBits>, &mut Option<Asked>),
        (icon, entry): (&Icon, &str),
        theme: &str,
        side: u32,
    ) -> bool {
        if *icon == Icon::None && entry.is_empty() {
            // A replace that dropped its picture drops the pixels too.
            *asked = None;
            return bits.take().is_some();
        }
        // The theme matters only to what is looked up in one: a file or
        // pixels the sender gave are not reread when the look changes.
        let looked_up = matches!(icon, Icon::None | Icon::Name(_));
        let theme = if looked_up { theme } else { "" };
        match asked {
            Some(last) if last.icon == *icon && last.entry == entry && last.theme == theme => {
                adopt(&mut last.icon, icon);
                // A theme lookup that found nothing is not walked again; a
                // file that was not there yet is tried again.
                if last.side == side && (bits.is_some() || looked_up) {
                    return false;
                }
                last.side = side;
                // A refused picture at the new size keeps the one it had.
                match self.resolve(icon, entry, theme, side) {
                    Some(new) => replace(bits, Some(new)),
                    None => false,
                }
            }
            _ => {
                let changed = replace(bits, self.resolve(icon, entry, theme, side));
                *asked = Some(Asked {
                    icon: icon.clone(),
                    entry: entry.to_owned(),
                    theme: theme.to_owned(),
                    side,
                });
                changed
            }
        }
    }

    fn resolve(&mut self, icon: &Icon, entry: &str, theme: &str, side: u32) -> Option<IconBits> {
        match icon {
            Icon::Name(name) => self
                .themed(name, theme, side)
                .or_else(|| self.entry(entry, theme, side)),
            Icon::None => self.entry(entry, theme, side),
            icon => decode_icon(icon, side),
        }
    }

    /// The icon of the desktop entry `id` names: its `Icon=`, else `id` as
    /// a name. `id` is the sender's string: a plain name, never a path.
    fn entry(&mut self, id: &str, theme: &str, side: u32) -> Option<IconBits> {
        if !theme::is_valid_name(id) {
            return None;
        }
        let named = theme::entry_icon(id, &self.data_dirs);
        self.themed(named.as_deref().unwrap_or(id), theme, side)
    }

    /// The PNG `name` (a theme name, or an entry's absolute `Icon=` path)
    /// resolves to.
    fn themed(&mut self, name: &str, theme: &str, side: u32) -> Option<IconBits> {
        let path = self
            .lookup
            .find(theme, name, side, &self.icon_bases, Formats::Png)?;
        decode_file(&path, side)
    }
}

/// Takes the card's current copy of equal pixels, so the old one is freed
/// and the next comparison is a pointer's. A name or path would allocate,
/// and has nothing to free.
fn adopt(kept: &mut Icon, now: &Icon) {
    if let (Icon::Data(old), Icon::Data(new)) = (&*kept, now)
        && !Arc::ptr_eq(&old.pixels, &new.pixels)
    {
        *kept = now.clone();
    }
}

/// Sets `bits` to `new`; true when that changed the pixels.
fn replace(bits: &mut Option<IconBits>, new: Option<IconBits>) -> bool {
    let changed = *bits != new;
    *bits = new;
    changed
}
