//! The groups' tile icons: what each group's tile draws in place of its
//! letter, loaded when the panel is laid out, never on a repaint.
//!
//! A group's tile is looked up as a card's is (the same
//! [`Sources`] the cards use, so one worker and one read of the icon
//! themes serve both): the app's own icon of the group's newest entry that
//! names one, else the icon of its desktop entry; a miss is the letter.
//! The pictures live in the open panel and go with it.

use super::groups::Group;
use super::render::Tile;
use crate::model::history::IconName;
use crate::model::store::Icon;
use crate::popup::art::Sources;

/// Brings `tiles` up to date with `groups` at decode side `side` under the
/// icon theme `theme`: one tile per group, loaded only where what names its
/// picture, the theme or the side changed, or a read of the themes landed
/// since it waited for one. True when a picture changed.
pub(crate) fn load(
    tiles: &mut Vec<Tile>,
    groups: &[Group<'_>],
    sources: &mut Sources,
    theme: &str,
    side: u32,
) -> bool {
    let mut changed = false;
    for group in groups {
        let at = tiles
            .iter()
            .position(|tile| tile.app == group.app)
            .unwrap_or_else(|| {
                tiles.push(Tile {
                    app: group.app.to_owned(),
                    ..Tile::default()
                });
                tiles.len() - 1
            });
        let tile = &mut tiles[at];
        let (icon, entry) = source(group);
        changed |= sources.load_tile(
            (&mut tile.bits, &mut tile.asked),
            (&icon, entry),
            theme,
            side,
        );
    }
    changed
}

/// Drops the pictures of groups no longer in `groups`.
pub fn keep(tiles: &mut Vec<Tile>, groups: &[Group<'_>]) {
    tiles.retain(|tile| groups.iter().any(|group| group.app == tile.app));
}

/// What names a group's picture: the newest entry that has the app's icon
/// or a desktop entry (its own icon, and its own entry, together: the
/// pair a card of it would have looked up).
fn source<'g>(group: &Group<'g>) -> (Icon, &'g str) {
    group
        .entries
        .iter()
        .find(|entry| entry.tile.is_some() || !entry.desktop_entry.trim().is_empty())
        .map_or((Icon::None, ""), |entry| {
            (
                entry.tile.as_ref().map_or(Icon::None, IconName::icon),
                entry.desktop_entry.as_str(),
            )
        })
}

#[cfg(test)]
mod tests;
