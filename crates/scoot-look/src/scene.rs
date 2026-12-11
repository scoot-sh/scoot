//! Where a wallpaper's subject sits: the `composition` of the
//! `wallpaper.scene.json` a look's wallpaper was painted from, and the
//! side the lock screen's text takes from it.
//!
//! The lock screen puts its text column in the third opposite the
//! subject, and goes to the centred hero layout for a centred one
//! (https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234,
//! "Where the subject is"). Its order: the look's own `[apps.scootlock]
//! text-side`; else the scene beside the worn wallpaper image; else the
//! left. The tool resolves it once, at render time, into `greet.toml`'s
//! `text-side`, so the locker reads one key and never a look directory.

use std::path::Path;

use crate::render::RenderInputs;
use crate::resolved::ResolvedLook;

#[cfg(test)]
mod tests;

/// The scene file's name, beside the image it paints.
pub const SCENE_FILE: &str = "wallpaper.scene.json";

/// Where a scene puts its subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Composition {
    Left,
    Right,
    Center,
}

/// A scene's composition: its `composition` key, `right` when the scene
/// has none (the generator's default). `None` for text that is not a
/// scene object or names another composition: a broken scene says
/// nothing about the subject.
pub fn parse_composition(json: &str) -> Option<Composition> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let scene = value.as_object()?;
    match scene.get("composition") {
        None => Some(Composition::Right),
        Some(serde_json::Value::String(side)) => match side.as_str() {
            "left" => Some(Composition::Left),
            "right" => Some(Composition::Right),
            "center" => Some(Composition::Center),
            _ => None,
        },
        Some(_) => None,
    }
}

/// The composition of the scene beside `image` (the worn wallpaper's
/// resolved file), if there is one that reads. A missing, unreadable,
/// oversized or broken scene is `None`: a photo or a look without a
/// scene has no known subject.
pub fn composition_beside(image: &Path) -> Option<Composition> {
    let scene = image.parent()?.join(SCENE_FILE);
    let text = crate::state::read_capped_follow(&scene).ok()?;
    parse_composition(&text)
}

/// The lock screen's text side for `look` (one of
/// [`TEXT_SIDES`](crate::allowlist::TEXT_SIDES)), or `None` for the
/// locker's default (the left): the look's `[apps.scootlock] text-side`,
/// else the side opposite the worn scene's subject.
pub fn text_side(look: &ResolvedLook, inputs: &RenderInputs) -> Option<&'static str> {
    let key = look
        .apps
        .get("scootlock")
        .and_then(|table| table.get(crate::allowlist::TEXT_SIDE_KEY))
        .and_then(toml::Value::as_str);
    if let Some(side) = key {
        // The schema already refused anything else; a hand-built look
        // with another value falls through to the scene.
        if let Some(known) = crate::allowlist::TEXT_SIDES
            .iter()
            .find(|known| **known == side)
        {
            return Some(known);
        }
    }
    inputs.wallpaper_composition.map(|subject| match subject {
        Composition::Left => "right",
        Composition::Right => "left",
        Composition::Center => "center",
    })
}
