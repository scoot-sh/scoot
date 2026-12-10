//! A card's pictures: what its tile and its image are loaded from, and
//! when. A picture loads when the card arrives, when what names it changes
//! (a replace, a new icon theme) and when the scale it draws at changes;
//! never on a repaint.
//!
//! The installed icon themes are read on a worker thread ([`reader`]),
//! never on the daemon's loop: a card that names a theme icon draws its
//! letter tile first and the icon when the read lands (`landed`, then the
//! next layout loads it). A name is searched in the last read only; the
//! read is asked for again, off the loop, when the theme the look names
//! changes or a miss finds the read [`FRESH`] old.

use std::os::fd::BorrowedFd;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use scootui::icon::theme::{self, FRESH, Formats, Themes};

use super::{decode_file, decode_icon};
use crate::model::store::{Icon, Notification};
use crate::view::render::{Art, Asked, IconBits};

mod reader;

#[cfg(test)]
mod bench;
#[cfg(test)]
mod tests;

/// Where theme names and desktop entries are looked up.
pub(crate) struct Sources {
    icon_bases: Vec<PathBuf>,
    data_dirs: Vec<PathBuf>,
    /// The installed themes as last read, for a burst of cards.
    snapshot: Option<Snapshot>,
    /// The theme a read was asked for and has not come back: one at a
    /// time, so a burst of cards asks once.
    wanted: Option<String>,
    /// How many reads have landed: what a card that waited compares to
    /// know that its answer may have come.
    reads: u64,
    /// Set by a lookup that could not answer for want of a read.
    waiting: bool,
    /// How old a read may be before a miss asks for another.
    fresh: Duration,
    read: reader::ReadFn,
    reader: Option<reader::Reader>,
    /// A worker that would not start: reads happen where they are asked.
    no_worker: bool,
}

struct Snapshot {
    themes: Themes,
    at: Instant,
}

impl Sources {
    /// The XDG directories, read from the environment once.
    pub(super) fn from_env() -> Self {
        Self::new(theme::theme_bases(), theme::data_dirs())
    }

    pub(crate) fn new(icon_bases: Vec<PathBuf>, data_dirs: Vec<PathBuf>) -> Self {
        Self::with_read(icon_bases, data_dirs, reader::read_themes())
    }

    fn with_read(icon_bases: Vec<PathBuf>, data_dirs: Vec<PathBuf>, read: reader::ReadFn) -> Self {
        Self {
            icon_bases,
            data_dirs,
            snapshot: None,
            wanted: None,
            reads: 0,
            waiting: false,
            fresh: FRESH,
            read,
            reader: None,
            no_worker: false,
        }
    }

    /// How many reads of the themes have landed: what a picture that waited
    /// for one compares to know its answer may have come.
    pub(crate) fn reads(&self) -> u64 {
        self.reads
    }

    /// One picture for an app (a group's tile in the notification center),
    /// looked up as a card's tile is: `icon`, the app's own, else (with
    /// none, or a theme name nothing has) the icon of the desktop entry
    /// `entry`. `bits` and `asked` are the picture and the note of what it
    /// was loaded for, kept by the caller; an unchanged ask costs nothing
    /// and allocates nothing. True when the pixels changed.
    pub(crate) fn load_tile(
        &mut self,
        (bits, asked): (&mut Option<IconBits>, &mut Option<Asked>),
        (icon, entry): (&Icon, &str),
        theme: &str,
        side: u32,
    ) -> bool {
        let entry = match icon {
            Icon::None | Icon::Name(_) => entry,
            _ => "",
        };
        self.slot((bits, asked), (icon, entry), theme, side)
    }

    /// The fd that speaks when a read of the themes is ready, once one was
    /// asked for (the worker starts with the first ask, not before).
    pub(crate) fn poll_fd(&self) -> Option<BorrowedFd<'_>> {
        self.reader.as_ref().map(reader::Reader::poll_fd)
    }

    /// Takes a finished read: true when it is the theme the look names, so
    /// cards that waited load again. A read of a theme no longer wanted is
    /// dropped, never searched.
    pub(crate) fn landed(&mut self) -> bool {
        let Some(reader) = self.reader.as_ref() else {
            return false;
        };
        let Some(themes) = reader.take() else {
            if !reader.is_dead() {
                return false;
            }
            // The worker is gone and its pipe reads as closed for good:
            // drop it, read where asked from now on, and let the cards
            // that waited ask again.
            scoot_rt::print::warn(format_args!(
                "scootnotify: the icon reader thread died; reading icon themes inline"
            ));
            self.reader = None;
            self.no_worker = true;
            self.wanted = None;
            self.reads += 1;
            return true;
        };
        if self.wanted.as_deref() != Some(themes.configured()) {
            return false;
        }
        self.wanted = None;
        self.install(themes);
        true
    }

    fn install(&mut self, themes: Themes) {
        self.snapshot = Some(Snapshot {
            themes,
            at: Instant::now(),
        });
        self.reads += 1;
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
                // A read landed since the lookup went unanswered: ask again.
                let answered = last.awaiting.is_none_or(|reads| reads == self.reads);
                // A theme lookup that found nothing is not walked again; a
                // file that was not there yet is tried again.
                if last.side == side && (bits.is_some() || looked_up) && answered {
                    return false;
                }
                last.side = side;
                self.waiting = false;
                let found = self.resolve(icon, entry, theme, side);
                last.awaiting = self.waiting.then_some(self.reads);
                // A refused picture at the new size keeps the one it had.
                match found {
                    Some(new) => replace(bits, Some(new)),
                    None => false,
                }
            }
            _ => {
                self.waiting = false;
                let found = self.resolve(icon, entry, theme, side);
                let changed = replace(bits, found);
                *asked = Some(Asked {
                    icon: icon.clone(),
                    entry: entry.to_owned(),
                    theme: theme.to_owned(),
                    side,
                    awaiting: self.waiting.then_some(self.reads),
                });
                changed
            }
        }
    }

    fn resolve(&mut self, icon: &Icon, entry: &str, theme: &str, side: u32) -> Option<IconBits> {
        match icon {
            Icon::Name(name) => {
                let named = self.themed(name, theme, side);
                // Not before the read: the entry's picture would draw first
                // and the name's replace it.
                if named.is_some() || self.waiting {
                    named
                } else {
                    self.entry(entry, theme, side)
                }
            }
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
        let path = if name.contains('/') {
            theme::direct(name, Formats::Png)?
        } else {
            self.find(name, theme, side)?
        };
        decode_file(&path, side)
    }

    /// Where `name` is in the last read of `theme`. With no read of it yet
    /// (or an old one and a miss) this asks for one and answers what it
    /// has: `waiting` says the answer may change when the read lands.
    fn find(&mut self, name: &str, theme: &str, side: u32) -> Option<PathBuf> {
        // Twice only where there is no worker: read here, then search.
        for _ in 0..2 {
            let Some(snapshot) = self
                .snapshot
                .as_ref()
                .filter(|snapshot| snapshot.themes.configured() == theme)
            else {
                if self.ask(theme) {
                    self.waiting = true;
                    return None;
                }
                self.install(Themes::read(theme, &self.icon_bases));
                continue;
            };
            let found = snapshot.themes.search(name, side, Formats::Png);
            // Only a miss pays for an old read: what was found is there.
            if found.is_some() || snapshot.at.elapsed() < self.fresh {
                return found;
            }
            if self.ask(theme) {
                self.waiting = true;
                return None;
            }
            self.install(Themes::read(theme, &self.icon_bases));
        }
        None
    }

    /// Asks the worker for a read of `theme` unless one is on its way.
    /// False where there is no worker.
    fn ask(&mut self, theme: &str) -> bool {
        if self.reader.is_none() && !self.no_worker {
            match reader::Reader::new(self.icon_bases.clone(), Arc::clone(&self.read)) {
                Ok(reader) => self.reader = Some(reader),
                Err(error) => {
                    scoot_rt::print::warn(format_args!(
                        "scootnotify: no icon reader thread ({error}); reading icon themes inline"
                    ));
                    self.no_worker = true;
                }
            }
        }
        let Some(reader) = self.reader.as_ref() else {
            return false;
        };
        if self
            .snapshot
            .as_ref()
            .is_some_and(|s| s.themes.configured() != theme)
        {
            // Another theme's read must never answer.
            self.snapshot = None;
        }
        if self.wanted.as_deref() != Some(theme) {
            reader.request(theme);
            self.wanted = Some(theme.to_owned());
        }
        true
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
