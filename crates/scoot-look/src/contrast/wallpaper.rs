//! Text on a translucent surface over a wallpaper the look cannot know.
//!
//! A look's bar, terminals and popups can be translucent (`[opacity]`),
//! and the user can put any picture under them (`scootbg set`, a
//! `[wallpaper]` of their own). So a translucent surface's text is
//! measured against the worst wallpaper there is, not the look's own:
//! the fill composited at its opacity over every possible color. The
//! composite is linear per channel and luminance rises with each
//! channel, so its lightest is over white and its darkest over black; an
//! ink lighter than the lightest is worst over white, darker than the
//! darkest worst over black, and one in between can meet a wallpaper of
//! its own lightness (a ratio near 1, measured over the gray that gets
//! closest).
//!
//! Only surfaces below full opacity are measured here: an opaque one is
//! already the plain pairs in [`super::check`].

use super::{ContrastPair, gradient_stops, luminance, ratio};
use crate::ladder::rgb;
use crate::resolved::ResolvedLook;
use crate::schema::Origin;

/// One channel of a fill drawn at `alpha` (out of 255) over `under`:
/// `(f·a + u·(255 − a) + 127) / 255`, scootui's `Color::mix` and the
/// compositor's 8-bit blend.
fn channel(fill: u8, under: u8, alpha: u8) -> u8 {
    let (f, u, a) = (u32::from(fill), u32::from(under), u32::from(alpha));
    // At most (255·255 + 127) / 255 = 255: the cast never truncates.
    ((f * a + u * (255 - a) + 127) / 255) as u8
}

/// An opacity (0 to 1) as the byte every scoot surface draws it at:
/// rounded, clamped (a NaN reads as opaque, as nothing in scoot draws one).
pub fn alpha_byte(opacity: f64) -> u8 {
    if opacity.is_nan() {
        return u8::MAX;
    }
    (opacity.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// `fill` drawn at `opacity` over `under`.
pub fn over(fill: [u8; 3], opacity: f64, under: [u8; 3]) -> [u8; 3] {
    let a = alpha_byte(opacity);
    [
        channel(fill[0], under[0], a),
        channel(fill[1], under[1], a),
        channel(fill[2], under[2], a),
    ]
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The least contrast `ink` reaches on `fill` drawn at `opacity` over
/// any wallpaper, and the composite it reaches it on. `None` for a
/// malformed color (the schema refuses one before it gets here).
pub fn worst_over_any_wallpaper(ink: &str, fill: &str, opacity: f64) -> Option<(f64, String)> {
    let fill = rgb(fill)?;
    rgb(ink)?;
    let light = hex(over(fill, opacity, [255; 3]));
    let dark = hex(over(fill, opacity, [0; 3]));
    let l = luminance(ink);
    if l >= luminance(&light) {
        return Some((ratio(ink, &light), light));
    }
    if l <= luminance(&dark) {
        return Some((ratio(ink, &dark), dark));
    }
    // In between: the gray wallpaper whose composite comes closest to the
    // ink's own lightness. 256 candidates, measured once per check.
    let closest = (0..=255u8)
        .map(|g| hex(over(fill, opacity, [g; 3])))
        .min_by(|a, b| {
            (luminance(a) - l)
                .abs()
                .total_cmp(&(luminance(b) - l).abs())
        })?;
    Some((ratio(ink, &closest), closest))
}

/// The worse of `fills` (a solid fill twice, or a gradient's two stops).
fn worst_on(ink: &str, fills: &[String; 2], opacity: f64) -> Option<(f64, String)> {
    fills
        .iter()
        .filter_map(|fill| worst_over_any_wallpaper(ink, fill, opacity))
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The least opacity, in 1/255 steps, at which every `(ink, bar)` reads
/// at its bar on `fill` over any wallpaper; `None` when not even an
/// opaque fill does. Raising the opacity only narrows what the fill can
/// composite to, so the first opacity that passes is the least.
pub fn legible_opacity(fill: &str, inks: &[(&str, f64)]) -> Option<f64> {
    (0..=255u8).map(|a| f64::from(a) / 255.0).find(|&opacity| {
        inks.iter().all(|(ink, bar)| {
            worst_over_any_wallpaper(ink, fill, opacity).is_some_and(|(r, _)| r >= *bar)
        })
    })
}

/// The bar's opacity as scootbar draws it: an `[apps.scootbar]
/// "bar.opacity"` override wins over `[opacity] bar` (as the rendered bar
/// fragment merges them).
pub fn effective_bar_opacity(look: &ResolvedLook) -> f64 {
    let over = look
        .apps
        .get("scootbar")
        .and_then(|keys| keys.get("bar.opacity"))
        .and_then(|value| match value {
            toml::Value::Float(f) => Some(*f),
            toml::Value::Integer(i) => Some(*i as f64),
            _ => None,
        });
    over.unwrap_or(look.opacity.bar)
}

/// The bar's text colors besides its foreground: `dim`, and the
/// workspaces' inactive color when the look sets one apart.
fn inactive_color(look: &ResolvedLook) -> Option<&str> {
    match look
        .apps
        .get("scootbar")?
        .get("workspaces.inactive-color")?
    {
        toml::Value::String(color) => Some(color.as_str()),
        _ => None,
    }
}

/// The fill's stops: a gradient's two, or the solid fill twice.
fn stops(fill: &str, style: Option<&str>) -> [String; 2] {
    if style == Some("gradient") {
        gradient_stops(fill)
    } else {
        [fill.to_owned(), fill.to_owned()]
    }
}

/// The least opacity each translucent surface needs for every one of its
/// pairs ([`pairs`]) to reach its bar over any wallpaper, where that is
/// more than the look has; `None` where the look's own is enough (or the
/// surface is opaque, or not even opaque would do). Two decimals, rounded
/// up, so the byte drawn is never under the least that passes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Floors {
    pub bar: Option<f64>,
    pub popups: Option<f64>,
    pub terminal: Option<f64>,
}

impl Floors {
    pub fn any(&self) -> bool {
        self.bar.is_some() || self.popups.is_some() || self.terminal.is_some()
    }
}

/// [`Floors`] for `look`.
pub fn floors(look: &ResolvedLook) -> Floors {
    let raise = |was: f64, fills: &[String; 2], inks: &[(&str, f64)]| -> Option<f64> {
        if alpha_byte(was) == u8::MAX {
            return None;
        }
        let least = fills
            .iter()
            .map(|fill| legible_opacity(fill, inks))
            .try_fold(0.0f64, |most, l| l.map(|l| most.max(l)))?;
        if alpha_byte(was) >= alpha_byte(least) {
            return None;
        }
        let mut written = (least * 100.0).ceil() / 100.0;
        while alpha_byte(written) < alpha_byte(least) && written < 1.0 {
            written += 0.01;
        }
        Some((written * 100.0).round().min(100.0) / 100.0)
    };
    let (bar_palette, bar_fill) = crate::ladder::bar_colors(look);
    let mut bar_inks = vec![
        (bar_palette.foreground.as_str(), 4.5),
        (bar_palette.dim.as_str(), 3.0),
    ];
    if let Some(inactive) = inactive_color(look) {
        bar_inks.push((inactive, 3.0));
    }
    let p = &look.palette;
    Floors {
        bar: raise(
            effective_bar_opacity(look),
            &stops(&bar_palette.background, bar_fill.as_deref()),
            &bar_inks,
        ),
        popups: raise(
            look.opacity.popups,
            &stops(&p.surface, look.effects.fill.as_deref()),
            &[(p.foreground.as_str(), 4.5), (p.dim.as_str(), 4.5)],
        ),
        terminal: raise(
            look.opacity.terminal,
            &stops(&p.background, None),
            &[(p.foreground.as_str(), 4.5)],
        ),
    }
}

/// What to change to fix a failing pair on a surface: the least opacity
/// that passes ([`floors`]), in the key the look draws it from, or, when
/// no opacity is enough, the text color.
fn fix_for(key: &str, floor: Option<f64>) -> String {
    match floor {
        Some(least) => format!("raise {key} to at least {least}"),
        None => "no opacity is enough: move the text color further from the fill".to_owned(),
    }
}

/// One pair per text color on each translucent surface. `foreground` is
/// held to 4.5; it refuses a shipped look and warns for every other origin
/// (an installed, declared or user look keeps applying, as it did before
/// these pairs existed). The quiet inks always only report, at the bars
/// their opaque pairs have (`dim` 3.0 on the bar, as inactive text; 4.5 on
/// a popup, as `dim/surface`). A pair under its bar carries the fix
/// (`ContrastPair::fix`): the opacity that passes, from [`floors`].
pub(crate) fn pairs(look: &ResolvedLook, origin: Origin) -> Vec<ContrastPair> {
    let refuses = origin == Origin::Shipped;
    let mut out = Vec::new();
    // Computed only once a pair fails, and once per look.
    let mut floors_once: Option<Floors> = None;
    let mut push = |name: &'static str,
                    ink: &str,
                    fills: &[String; 2],
                    opacity: f64,
                    threshold: f64,
                    refuses: bool,
                    surface: Surface| {
        if let Some((ratio, background)) = worst_on(ink, fills, opacity) {
            let fix = (ratio < threshold).then(|| {
                let f = *floors_once.get_or_insert_with(|| floors(look));
                match surface {
                    Surface::Bar => fix_for(bar_key(look), f.bar),
                    Surface::Terminal => fix_for("[opacity] terminal", f.terminal),
                    Surface::Popups => fix_for("[opacity] popups", f.popups),
                }
            });
            out.push(ContrastPair {
                name,
                foreground: ink.to_owned(),
                background,
                ratio,
                threshold,
                refuses,
                fix,
            });
        }
    };
    let bar = effective_bar_opacity(look);
    if alpha_byte(bar) < u8::MAX {
        let (palette, fill) = crate::ladder::bar_colors(look);
        let fills = stops(&palette.background, fill.as_deref());
        push(
            "foreground/bar over any wallpaper",
            &palette.foreground,
            &fills,
            bar,
            4.5,
            refuses,
            Surface::Bar,
        );
        push(
            "dim/bar over any wallpaper",
            &palette.dim,
            &fills,
            bar,
            3.0,
            false,
            Surface::Bar,
        );
        if let Some(inactive) = inactive_color(look) {
            push(
                "inactive workspace/bar over any wallpaper",
                inactive,
                &fills,
                bar,
                3.0,
                false,
                Surface::Bar,
            );
        }
    }
    let p = &look.palette;
    let terminal = look.opacity.terminal;
    if alpha_byte(terminal) < u8::MAX {
        let fills = stops(&p.background, None);
        push(
            "foreground/terminal over any wallpaper",
            &p.foreground,
            &fills,
            terminal,
            4.5,
            refuses,
            Surface::Terminal,
        );
    }
    let popups = look.opacity.popups;
    if alpha_byte(popups) < u8::MAX {
        let fills = stops(&p.surface, look.effects.fill.as_deref());
        push(
            "foreground/popup over any wallpaper",
            &p.foreground,
            &fills,
            popups,
            4.5,
            refuses,
            Surface::Popups,
        );
        push(
            "dim/popup over any wallpaper",
            &p.dim,
            &fills,
            popups,
            4.5,
            false,
            Surface::Popups,
        );
    }
    out
}

/// Which translucent surface a pair is on, for its fix.
#[derive(Clone, Copy)]
enum Surface {
    Bar,
    Terminal,
    Popups,
}

/// The key the bar's opacity is drawn from: a `"bar.opacity"` override
/// wins over `[opacity] bar` ([`effective_bar_opacity`]).
fn bar_key(look: &ResolvedLook) -> &'static str {
    let overridden = look
        .apps
        .get("scootbar")
        .is_some_and(|keys| keys.contains_key("bar.opacity"));
    if overridden {
        "[apps.scootbar] \"bar.opacity\""
    } else {
        "[opacity] bar"
    }
}

#[cfg(test)]
mod tests;
