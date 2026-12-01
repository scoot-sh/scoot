//! Painting the strip: the panel chrome the launcher draws, then one card
//! per window on screen. The selected card is lifted off the panel, washed
//! in its app's color and ringed in the color the window's focus ring takes
//! (scoot sends it), so the card and the window it lands on agree.
//!
//! Every length is a logical one from [`super::model`], scaled by the
//! output's factor here and nowhere else. Nothing allocates per paint: the
//! title cut writes into a stack buffer, the icon cache is the launcher's.

use std::path::PathBuf;

use scootui::class::MAX_TEXT;
use scootui::color::Color;
use scootui::ellipsis::{Cut, cut};
use scootui::paint::{Canvas, Span};
use scootui::region::Rect as Region;
use scootui::text::Text;

use super::model::{
    BAR_GAP, BAR_H, BAR_W, CARD_H, CARD_W, ICON, ICON_TOP, Model, RING, TITLE_INSET, bars,
    card_origin,
};
use crate::highlight::fill_round_rect;
use crate::icons::Cache;
use crate::layout::Rect;
use crate::look::Look;

/// How far the selected card's fill is lifted from the panel toward the
/// foreground, out of 255: a quiet step, the hover lift's size.
const LIFT: u8 = 20;

/// What a paint needs besides the model: the look, the font, and the
/// launcher's icon cache and theme.
pub struct Ctx<'a> {
    pub look: &'a Look,
    pub text: &'a mut Text,
    pub icons: &'a mut Cache,
    pub theme: &'a str,
    pub bases: &'a [PathBuf],
}

/// `n` scaled by `factor`, at least 1 for a nonzero length.
fn px(n: u32, factor: f64) -> u32 {
    let scaled = (f64::from(n) * factor).round();
    if n > 0 && scaled < 1.0 {
        1
    } else {
        scaled as u32
    }
}

/// The selected card's fill: the panel lifted a step toward the ink.
pub fn lifted(look: &Look) -> Color {
    look.surface.mix(look.theme.foreground, LIFT)
}

/// The app wash's strength on the selected card: the shared wash alpha,
/// lowered until the title still reads at 4.5:1 on the washed fill where
/// the title starts (`into` device pixels in, of a card `width` wide).
/// `None` with app colors off or when no strength reads.
pub fn wash(look: &Look, app: &str, width: u32, into: u32) -> Option<(Color, u8)> {
    let accent = look.app_color(app)?;
    let base = lifted(look);
    let ink = look.theme.foreground;
    let reach = scootui::surface::wash_reach(width).max(1);
    let left = reach.saturating_sub(into);
    let mut alpha = scootui::surface::WASH_ALPHA;
    while alpha > 0 {
        let at = (u32::from(alpha) * left / reach) as u8;
        if ink.contrast_ratio(base.mix(accent.fill, at)) >= 4.5 {
            return Some((accent.fill, alpha));
        }
        alpha = alpha.saturating_sub(8);
    }
    None
}

/// Paints the panel (`dims` device pixels, rows packed) for `model`'s cards
/// in `range`, at `factor` device pixels per logical one.
pub fn paint(
    pixels: &mut [u8],
    dims: (u32, u32),
    factor: f64,
    model: &Model,
    range: std::ops::Range<usize>,
    ctx: &mut Ctx<'_>,
) {
    let look = ctx.look;
    let radius = px(look.radius, factor);
    crate::panel::chrome_scaled(
        pixels,
        dims.0,
        dims.0,
        dims.1,
        // The launcher's own border: the two panels are one family.
        px(crate::layout::BORDER, factor),
        radius,
        look,
        look.fill_stops(),
    );
    let Some(mut canvas) = Canvas::new(pixels, dims.0, dims.1) else {
        return;
    };
    let card_w = px(CARD_W, factor);
    let card_h = px(CARD_H, factor);
    let card_radius = px(scootui::surface::ROW_RADIUS, factor);
    for (slot, index) in range.enumerate() {
        let Some(card) = model.cards.get(index) else {
            continue;
        };
        let (x, y) = card_origin(slot);
        let rect = Rect {
            x: px(x, factor),
            y: px(y, factor),
            width: card_w,
            height: card_h,
        };
        let selected = index == model.selected;
        if selected {
            fill_round_rect(&mut canvas, rect, card_radius, lifted(look));
            let title_into = px(TITLE_INSET, factor);
            if let Some((color, alpha)) = wash(look, &card.app, rect.width, title_into) {
                canvas.fill_rounded_hfade(
                    region(rect),
                    card_radius,
                    color,
                    alpha,
                    scootui::surface::wash_reach(rect.width),
                );
            }
            canvas.stroke_rounded(
                region(rect),
                card_radius,
                px(RING, factor),
                card.ring.unwrap_or(look.focus),
                255,
            );
        }
        // The icon, centered.
        let side = px(ICON, factor);
        let icon = Rect {
            x: rect.x + (rect.width.saturating_sub(side)) / 2,
            y: rect.y + px(ICON_TOP, factor),
            width: side,
            height: side,
        };
        crate::panel::draw_icon(
            &mut canvas,
            ctx.text,
            look,
            ctx.icons,
            ctx.theme,
            ctx.bases,
            card.icon.as_deref(),
            (&card.name, &card.app),
            icon,
            false,
        );
        // The title: one line, centered, cut with an ellipsis.
        let em = (look.font_size_px * factor as f32).clamp(1.0, 512.0);
        let inset = px(TITLE_INSET, factor);
        let room = rect.width.saturating_sub(2 * inset);
        let line_h = (em * 1.5).round() as u32;
        let title_top = icon.y + side + px(10, factor);
        let metrics = ctx.text.metrics(em);
        let baseline = i64::from(title_top) + metrics.baseline(line_h);
        let mut buf = [0u8; MAX_TEXT];
        let shown = match cut(ctx.text, &card.label, em, room, &mut buf) {
            Cut::Fits => Some(card.label.as_str()),
            Cut::Shown(text) => Some(text),
            Cut::Blank => None,
        };
        if let Some(title) = shown {
            let width = ctx.text.measure(None, title, em);
            let at = rect.x + inset + room.saturating_sub(width) / 2;
            ctx.text.draw(
                &mut canvas,
                None,
                title,
                em,
                i64::from(at),
                baseline,
                look.theme.foreground,
                Span {
                    x: rect.x + inset,
                    width: room,
                },
            );
        }
        // Where the window sits: its workspace number, then one bar per
        // column of that strip with the window's own lit in its app color
        // -- the bar's minimap, in miniature.
        let strip_top = title_top + line_h + px(6, factor);
        paint_position(&mut canvas, ctx, card, rect, strip_top, factor);
    }
}

fn region(rect: Rect) -> Region {
    Region {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

/// The position strip under a card's title.
fn paint_position(
    canvas: &mut Canvas<'_>,
    ctx: &mut Ctx<'_>,
    card: &super::model::Card,
    rect: Rect,
    top: u32,
    factor: f64,
) {
    let look = ctx.look;
    let (count, lit) = bars(card.column, card.columns);
    let bar_w = px(BAR_W, factor);
    let bar_h = px(BAR_H, factor);
    let bar_gap = px(BAR_GAP, factor);
    let em = (look.font_size_px * 0.85 * factor as f32).clamp(1.0, 512.0);
    // The workspace number, 1-based like the bar's workspaces module.
    let mut number = [0u8; 20];
    let digits = format_number(card.workspace.saturating_add(1), &mut number);
    let number_w = ctx.text.measure(None, digits, em);
    let gap = px(6, factor);
    let bars_w = count as u32 * bar_w + (count as u32).saturating_sub(1) * bar_gap;
    let total = number_w + gap + bars_w;
    let left = rect.x + rect.width.saturating_sub(total) / 2;
    let line_h = (em * 1.4).round() as u32;
    let baseline = i64::from(top) + ctx.text.metrics(em).baseline(line_h);
    ctx.text.draw(
        canvas,
        None,
        digits,
        em,
        i64::from(left),
        baseline,
        look.theme.dim,
        Span {
            x: rect.x,
            width: rect.width,
        },
    );
    let lit_color = look
        .app_color(&card.app)
        .map_or(look.focus, |accent| accent.fill);
    let quiet = look.surface.mix(look.theme.dim, 140);
    let bar_top = top + line_h.saturating_sub(bar_h) / 2;
    for bar in 0..count {
        let x = left + number_w + gap + bar as u32 * (bar_w + bar_gap);
        let color = if Some(bar) == lit { lit_color } else { quiet };
        fill_round_rect(
            canvas,
            Rect {
                x,
                y: bar_top,
                width: bar_w,
                height: bar_h,
            },
            bar_h / 2,
            color,
        );
    }
    // A floating window has no column: a small dot above the strip's
    // middle says it floats over it.
    if card.floating {
        let dot = bar_h;
        let x = left + number_w + gap + bars_w / 2 - dot / 2;
        fill_round_rect(
            canvas,
            Rect {
                x,
                y: bar_top.saturating_sub(dot + px(2, factor)),
                width: dot,
                height: dot,
            },
            dot / 2,
            lit_color,
        );
    }
}

/// `n` in decimal, into `buf`, without allocating.
pub fn format_number(mut n: usize, buf: &mut [u8; 20]) -> &str {
    let mut at = buf.len();
    loop {
        at -= 1;
        buf[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 || at == 0 {
            break;
        }
    }
    // Only ASCII digits were written.
    std::str::from_utf8(&buf[at..]).unwrap_or("")
}
