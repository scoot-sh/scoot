//! The notification center to pixels: the panel's repaint.
//!
//! Replays a [`Panel`]: the shadow, the ring and the fill, the title row
//! (title, count, Clear all, the do-not-disturb switch), the status line,
//! the rule, and the body's rows scrolled inside their window, with the
//! focused target and the hovered one filled from the state ladder. No
//! layout and no allocation: every string, rectangle and color was made at
//! layout, and the moon's coverage at the scale it is drawn at.

use scootui::color::Color;
use scootui::paint::{Canvas, Shadow, Span};
use scootui::text::Text;

use super::layout::{
    self as lay, FOCUS_INSET, FOCUS_RADIUS, GLYPH_PX, GROUP_H, KNOB, Panel, Row, RowKind,
    TILE_RADIUS,
};
use super::nav::Target;
use crate::config::Config;
use crate::look::{Look, ShadowStyle};
use crate::view::dev::Dev;
use crate::view::layout::{self as card, Rect};
use crate::view::render::{
    BODY_INK, Ink, fill_card, fill_gradient, paint_cross, paint_line, region,
};

/// What the paint highlights: the keyboard's target and the pointer's.
#[derive(Debug, Clone, Copy, Default)]
pub struct Marks<'a> {
    pub focus: Option<&'a Target>,
    pub hover: Option<&'a Target>,
}

/// The moon's coverage at the scale drawn: `side × side` bytes, built
/// when the scale changes (never per frame).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moon {
    pub side: u32,
    pub coverage: Vec<u8>,
}

/// The do-not-disturb glyph: a crescent, fill only (the lab's twin, and
/// the bar's bell module's).
pub const MOON_PATH: &str = "M13.5 2.6C8.4 2.9 4.5 7 4.5 12C4.5 17.2 8.8 21.5 14 21.5C16.9 21.5 19.5 20.1 21.2 18C15.9 18.4 11.5 14.4 11.5 9C11.5 6.5 12.2 4.3 13.5 2.6Z";

impl Moon {
    /// The crescent at `side` device pixels. An empty moon (a path that
    /// fails to parse, which a test pins against) draws nothing.
    pub fn at(side: u32) -> Self {
        let side = side.clamp(1, 256);
        let mut coverage = vec![0u8; (side * side) as usize];
        let parsed = scootui::icon::path::ViewBox::parse("0 0 24 24")
            .and_then(|view| scootui::icon::path::Vector::parse(MOON_PATH, view));
        match parsed {
            Ok(vector) => {
                let mut raster = scootui::icon::raster::Rasterizer::default();
                if !raster.fill(&vector, side, &mut coverage) {
                    coverage.fill(0);
                }
            }
            Err(_) => coverage.fill(0),
        }
        Self { side, coverage }
    }
}

/// Paints the panel's chrome into `canvas` (cleared first): the shadow,
/// the ring and the fill, which depend only on the panel's size, the scale
/// and the look. The center paints this once per size into a kept buffer
/// and copies it under every repaint ([`paint`] with `chrome_done`), so a
/// hover or a scroll repaints the rows, not a full-panel blend. Allocates
/// nothing.
pub fn paint_chrome(
    canvas: &mut Canvas<'_>,
    panel: &Panel,
    config: &Config,
    look: &Look,
    shadow: Option<&Shadow>,
    dev: Dev,
) {
    canvas.clear();
    let radius = dev.len(panel.radius);
    let frame = dev.rect(panel.frame);
    if let Some(shadow) = shadow {
        let tint = match look.shadow {
            ShadowStyle::Glow => look.focus,
            _ => Color { r: 0, g: 0, b: 0 },
        };
        shadow.paint(canvas, region(frame), radius, tint);
    }
    let hairline = look.over_surface(look.ladder().hairline);
    let alpha = (look.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    let inset = dev.thick(config.border_px);
    if config.border_px > 0 {
        fill_card(canvas, frame, radius, hairline, 255);
        let inner = Rect {
            x: frame.x + inset,
            y: frame.y + inset,
            width: frame.width.saturating_sub(2 * inset),
            height: frame.height.saturating_sub(2 * inset),
        };
        fill_gradient(
            canvas,
            inner,
            radius.saturating_sub(inset),
            look.fill_stops(),
            alpha,
        );
    } else {
        fill_gradient(canvas, frame, radius, look.fill_stops(), alpha);
    }
}

/// Paints `panel` scrolled by `scroll` into `canvas`, through `dev`:
/// the chrome first ([`paint_chrome`]) unless `chrome_done` says the
/// canvas already holds it (copied from the center's kept buffer), then
/// the title row, the status line, the rule, the rows and the scroll
/// thumb. Allocates nothing.
#[allow(clippy::too_many_arguments)] // A paint helper, as the cards' are.
pub fn paint(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    panel: &Panel,
    config: &Config,
    look: &Look,
    shadow: Option<&Shadow>,
    moon: &Moon,
    marks: Marks<'_>,
    scroll: u32,
    dev: Dev,
    chrome_done: bool,
) {
    if !chrome_done {
        paint_chrome(canvas, panel, config, look, shadow, dev);
    }
    let clip = Span {
        x: 0,
        width: canvas.width(),
    };
    let ladder = look.ladder();
    let hairline = look.over_surface(ladder.hairline);
    let hover_fill = look.over_surface(ladder.hover);
    let focus_fill = look.over_surface(ladder.selected);
    let em = dev.em(look.font_size_px);
    let meta = dev.em(card::meta_em(look.font_size_px));
    let label_em = dev.em(card::button_em(look.font_size_px));
    let body_ink = look.body_ink();
    let fg = look.theme.foreground;
    let title_ink = Ink {
        strikes: look.title_strikes(),
        tracking: look.title_tracking(),
        heavy: scootui::text::Face::Bold,
    };
    let small = dev.len(TILE_RADIUS.min(panel.radius));
    // Matched by predicate, so no target is built (cloned) per frame.
    let marked_if = |is: &dyn Fn(&Target) -> bool| -> Option<Color> {
        if marks.focus.is_some_and(is) {
            Some(focus_fill)
        } else if marks.hover.is_some_and(is) {
            Some(hover_fill)
        } else {
            None
        }
    };
    let marked = |target: &Target| marked_if(&|t: &Target| t == target);

    // The title row.
    let header = &panel.header;
    paint_line(
        text,
        canvas,
        &header.title,
        fg,
        look,
        em,
        clip,
        title_ink,
        dev,
    );
    if let Some(count) = &header.count {
        paint_line(
            text,
            canvas,
            count,
            look.theme.dim,
            look,
            meta,
            clip,
            BODY_INK,
            dev,
        );
    }
    if let Some((rect, label)) = &header.clear {
        if let Some(fill) = marked(&Target::ClearAll) {
            fill_card(
                canvas,
                dev.rect(*rect),
                dev.len(lay::CLEAR_H / 3).min(small.max(1)),
                fill,
                255,
            );
        }
        paint_line(
            text, canvas, label, body_ink, look, label_em, clip, BODY_INK, dev,
        );
    }
    paint_switch(
        canvas,
        header.switch,
        header.on,
        look,
        marked(&Target::Dnd),
        dev,
        (moon, clip),
    );
    if let Some((glyph, line)) = &header.status {
        paint_moon(canvas, dev.rect(*glyph), moon, body_ink, clip);
        paint_line(
            text, canvas, line, body_ink, look, meta, clip, BODY_INK, dev,
        );
    }
    hairline_at(canvas, dev.rect(header.rule), hairline, dev);

    // The body, scrolled inside its window.
    let top = dev.y_at(panel.body.y);
    let bottom = dev.y_at(panel.body.y.saturating_add(panel.body.height));
    let mut window = canvas.window(top, bottom.saturating_sub(top));
    let body_dev = dev.scrolled(i64::from(panel.body.y) - i64::from(scroll), i64::from(top));
    let visible = |row: &Row| {
        let y0 = i64::from(row.rect.y) - i64::from(scroll);
        let y1 = y0 + i64::from(row.rect.height);
        y1 > 0 && y0 < i64::from(panel.body.height)
    };
    for row in panel.rows.iter().filter(|row| visible(row)) {
        // The focused or hovered row's fill, reaching past the content.
        if let Some((target, _)) = row.targets.first()
            && let Some(fill) = marked(target)
        {
            let wide = Rect {
                x: panel.content_x.saturating_sub(FOCUS_INSET),
                width: panel.content_w + 2 * FOCUS_INSET,
                ..row.rect
            };
            if let Some(rect) = clipped(body_dev, wide, window.height()) {
                fill_card(&mut window, rect, body_dev.len(FOCUS_RADIUS), fill, 255);
            }
        }
        match &row.kind {
            RowKind::Empty(line) => {
                paint_line(
                    text,
                    &mut window,
                    line,
                    look.theme.dim,
                    look,
                    em,
                    clip,
                    BODY_INK,
                    body_dev,
                );
            }
            RowKind::Group(group) => {
                if let Some(rule) = group.rule
                    && let Some(rect) = clipped(body_dev, rule, window.height())
                {
                    hairline_at(&mut window, rect, hairline, body_dev);
                }
                // The app's wash across the header row, over any focus or
                // hover fill, as across the app's cards.
                if let Some(wash) = group.wash
                    && let Some(rect) = clipped(
                        body_dev,
                        wash_rect(panel.content_x, panel.content_w, row.rect),
                        window.height(),
                    )
                {
                    window.fill_rounded_hfade(
                        region(rect),
                        body_dev.len(FOCUS_RADIUS),
                        wash,
                        scootui::surface::WASH_ALPHA,
                        scootui::surface::wash_reach(rect.width),
                    );
                }
                if let Some(rect) = clipped(body_dev, group.tile, window.height()) {
                    fill_card(&mut window, rect, small, group.accent.fill, 255);
                    let mut buf = [0u8; 4];
                    let letter = group.letter.encode_utf8(&mut buf);
                    let face = card::face(true);
                    let w = text.measure_face(None, letter, meta, face) as i64;
                    let tile = body_dev.rect(group.tile);
                    let tile_y = body_dev.y(i64::from(group.tile.y));
                    let baseline = tile_y + text.metrics(meta).baseline(tile.height);
                    text.draw_tracked(
                        &mut window,
                        None,
                        letter,
                        (meta, face, 0.0),
                        i64::from(tile.x) + (i64::from(tile.width) - w) / 2,
                        baseline,
                        group.accent.ink,
                        clip,
                    );
                }
                paint_line(
                    text,
                    &mut window,
                    &group.name,
                    fg,
                    look,
                    meta,
                    clip,
                    BODY_INK,
                    body_dev,
                );
                paint_line(
                    text,
                    &mut window,
                    &group.count,
                    group.count_ink,
                    look,
                    meta,
                    clip,
                    BODY_INK,
                    body_dev,
                );
                let clear = marked_if(
                    &|t: &Target| matches!(t, Target::GroupClear(app) if *app == group.app),
                );
                paint_icon_box(
                    &mut window,
                    group.clear,
                    clear,
                    small,
                    body_dev,
                    |canvas, glyph, hovered| {
                        let ink = if hovered { fg } else { look.theme.dim };
                        paint_cross(canvas, glyph, body_dev.em(1.5), ink, clip);
                    },
                );
                paint_icon_box(
                    &mut window,
                    group.chevron,
                    None,
                    small,
                    body_dev,
                    |canvas, glyph, _| {
                        paint_chevron(canvas, glyph, group.collapsed, look.theme.dim, clip);
                    },
                );
                if let Some(peek) = &group.peek {
                    paint_line(
                        text,
                        &mut window,
                        peek,
                        group.peek_ink,
                        look,
                        em,
                        clip,
                        BODY_INK,
                        body_dev,
                    );
                }
            }
            RowKind::Entry(entry) => {
                if let Some(dot) = entry.dot
                    && let Some(rect) = clipped(body_dev, dot, window.height())
                {
                    fill_card(&mut window, rect, rect.width / 2, entry.accent.fill, 255);
                }
                paint_line(
                    text,
                    &mut window,
                    &entry.summary,
                    fg,
                    look,
                    em,
                    clip,
                    title_ink,
                    body_dev,
                );
                paint_line(
                    text,
                    &mut window,
                    &entry.time,
                    look.theme.dim,
                    look,
                    meta,
                    clip,
                    BODY_INK,
                    body_dev,
                );
                for line in &entry.body {
                    paint_line(
                        text,
                        &mut window,
                        line,
                        body_ink,
                        look,
                        em,
                        clip,
                        BODY_INK,
                        body_dev,
                    );
                }
                let button_radius = body_dev.len(lay::BUTTON_H / 3).min(small.max(1));
                for (index, button) in entry.buttons.iter().enumerate() {
                    let mark = marked_if(
                        &|t: &Target| matches!(t, Target::Action(key, action) if *key == entry.key && *action == button.key),
                    );
                    let fill = match (index, mark) {
                        (_, Some(fill)) if index > 0 => Some(fill),
                        (0, Some(_)) => Some(entry.primary.1),
                        (0, None) => Some(entry.primary.0),
                        _ => None,
                    };
                    let Some(rect) = clipped(body_dev, button.rect, window.height()) else {
                        continue;
                    };
                    if let Some(fill) = fill {
                        fill_card(&mut window, rect, button_radius, fill, 255);
                    }
                    let baseline = body_dev.y(i64::from(button.rect.y))
                        + text
                            .metrics(label_em)
                            .baseline(body_dev.len(button.rect.height));
                    let label_w = text.measure(None, &button.label, label_em) as i64;
                    let x = body_dev.x(i64::from(button.rect.x))
                        + (i64::from(body_dev.len(button.rect.width)) - label_w).max(0) / 2;
                    text.draw(
                        &mut window,
                        None,
                        &button.label,
                        label_em,
                        x,
                        baseline,
                        fg,
                        clip,
                    );
                }
            }
        }
    }
    // The scroll thumb, while the body scrolls: 2 px in `dim` at the
    // content's right edge.
    if panel.content_h > panel.body.height && panel.body.height > 0 {
        let track = panel.body.height;
        let thumb_h =
            (u64::from(track) * u64::from(track) / u64::from(panel.content_h)).max(16) as u32;
        let travel = track.saturating_sub(thumb_h);
        let at =
            (u64::from(scroll) * u64::from(travel) / u64::from(panel.max_scroll().max(1))) as u32;
        let thumb = Rect {
            x: panel.content_x + panel.content_w + FOCUS_INSET + 2,
            y: panel.body.y + at.min(travel),
            width: 2,
            height: thumb_h.min(track),
        };
        let rect = dev.rect(thumb);
        fill_card(canvas, rect, rect.width / 2, look.theme.dim, 160);
    }
}

/// Scales a frame's alpha down to `alpha` (the entrance's fade): every
/// premultiplied byte times `alpha / 255`. Allocates nothing.
pub fn fade(pixels: &mut [u8], alpha: u8) {
    if alpha == 255 {
        return;
    }
    let a = u16::from(alpha);
    for byte in pixels.iter_mut() {
        *byte = ((u16::from(*byte) * a + 127) / 255) as u8;
    }
}

/// A group header's wash: the header row alone ([`GROUP_H`] tall, never a
/// collapsed group's peek line under it, whose body ink is checked against
/// the plain row), reaching [`FOCUS_INSET`] past the content either side
/// like its focus fill.
pub(crate) fn wash_rect(content_x: u32, content_w: u32, row: Rect) -> Rect {
    Rect {
        x: content_x.saturating_sub(FOCUS_INSET),
        width: content_w.saturating_add(2 * FOCUS_INSET),
        height: row.height.min(GROUP_H),
        ..row
    }
}

/// A logical rect in the body's window as a device rect cut to the
/// window's rows; `None` when none of it shows.
fn clipped(dev: Dev, rect: Rect, height: u32) -> Option<Rect> {
    let y0 = dev.y(i64::from(rect.y));
    let y1 = dev.y(i64::from(rect.y) + i64::from(rect.height));
    let (top, bottom) = (y0.max(0), y1.min(i64::from(height)));
    if bottom <= top || rect.width == 0 {
        return None;
    }
    Some(Rect {
        x: dev.x_at(rect.x),
        y: top as u32,
        width: dev.thick(rect.width),
        height: (bottom - top) as u32,
    })
}

/// A 1 logical pixel rule across `rect` (device).
fn hairline_at(canvas: &mut Canvas<'_>, rect: Rect, color: Color, dev: Dev) {
    canvas.fill_rect(
        Span {
            x: rect.x,
            width: rect.width,
        },
        rect.y,
        rect.y + dev.thick(1),
        color,
    );
}

/// The do-not-disturb switch: the track (the accent while on, the
/// ladder's selected step while off), the knob at its end with the moon
/// cut into it in the track's color (so the switch says what it is even
/// off, with no status line beside it), and the focus or hover fill as a
/// ring around the track.
fn paint_switch(
    canvas: &mut Canvas<'_>,
    track: Rect,
    on: bool,
    look: &Look,
    mark: Option<Color>,
    dev: Dev,
    (moon, clip): (&Moon, Span),
) {
    let rect = dev.rect(track);
    let radius = rect.height / 2;
    let ladder = look.ladder();
    if let Some(mark) = mark {
        let ring = dev.len(3);
        let around = Rect {
            x: rect.x.saturating_sub(ring),
            y: rect.y.saturating_sub(ring),
            width: rect.width + 2 * ring,
            height: rect.height + 2 * ring,
        };
        fill_card(canvas, around, radius + ring, mark, 255);
    }
    let accent = look.theme.accent;
    let fill = if on {
        accent
    } else {
        look.over_surface(ladder.selected)
    };
    fill_card(canvas, rect, radius, fill, 255);
    let knob = dev.len(KNOB);
    let gap = rect.height.saturating_sub(knob) / 2;
    let x = if on {
        rect.x + rect.width.saturating_sub(knob + gap)
    } else {
        rect.x + gap
    };
    let ink = if on {
        scootui::app_color::Accent::on(accent, look.theme.foreground, look.surface).ink
    } else {
        look.body_ink()
    };
    let knob_rect = Rect {
        x,
        y: rect.y + gap,
        width: knob,
        height: knob,
    };
    fill_card(canvas, knob_rect, knob / 2, ink, 255);
    paint_moon(canvas, knob_rect, moon, fill, clip);
}

/// The moon's coverage blended in `ink` at `glyph` (device), centered.
fn paint_moon(canvas: &mut Canvas<'_>, glyph: Rect, moon: &Moon, ink: Color, clip: Span) {
    if moon.side == 0 || moon.coverage.len() < (moon.side * moon.side) as usize {
        return;
    }
    let ox = i64::from(glyph.x) + (i64::from(glyph.width) - i64::from(moon.side)) / 2;
    let oy = i64::from(glyph.y) + (i64::from(glyph.height) - i64::from(moon.side)) / 2;
    for row in 0..moon.side {
        for col in 0..moon.side {
            let coverage = moon.coverage[(row * moon.side + col) as usize];
            if coverage > 0 {
                canvas.blend(
                    ox + i64::from(col),
                    oy + i64::from(row),
                    coverage,
                    ink,
                    clip,
                );
            }
        }
    }
}

/// A 22 px icon box (device-mapped): its hover or focus fill, then
/// `glyph` drawn into the centered glyph square.
fn paint_icon_box(
    canvas: &mut Canvas<'_>,
    rect: Rect,
    mark: Option<Color>,
    radius: u32,
    dev: Dev,
    glyph: impl FnOnce(&mut Canvas<'_>, Rect, bool),
) {
    let Some(boxed) = clipped(dev, rect, canvas.height()) else {
        return;
    };
    // A box cut by the window's edge draws nothing: half a glyph reads
    // as a glitch, and the row scrolls into view on focus anyway.
    if boxed.height < dev.len(rect.height) {
        return;
    }
    if let Some(mark) = mark {
        fill_card(canvas, boxed, radius, mark, 255);
    }
    let side = dev.len(GLYPH_PX);
    let square = Rect {
        x: boxed.x + boxed.width.saturating_sub(side) / 2,
        y: boxed.y + boxed.height.saturating_sub(side) / 2,
        width: side,
        height: side,
    };
    glyph(canvas, square, mark.is_some());
}

/// A chevron in the `glyph` square: pointing down (expanded) or right
/// (collapsed), two anti-aliased strokes.
fn paint_chevron(canvas: &mut Canvas<'_>, glyph: Rect, collapsed: bool, color: Color, clip: Span) {
    let side = glyph.width.min(glyph.height) as f32;
    if side < 3.0 {
        return;
    }
    let half = (side / 7.0).max(0.75);
    // Down: (0.2, 0.35) -> (0.5, 0.65) -> (0.8, 0.35); right: the same turned.
    let points: [(f32, f32); 3] = if collapsed {
        [(0.35, 0.2), (0.65, 0.5), (0.35, 0.8)]
    } else {
        [(0.2, 0.35), (0.5, 0.65), (0.8, 0.35)]
    };
    let p = |(x, y): (f32, f32)| (x * side, y * side);
    let (a, b, c) = (p(points[0]), p(points[1]), p(points[2]));
    let segment = |px: f32, py: f32, (ax, ay): (f32, f32), (bx, by): (f32, f32)| {
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let (cx, cy) = (ax + t * dx - px, ay + t * dy - py);
        (cx * cx + cy * cy).sqrt()
    };
    for row in 0..glyph.height {
        for col in 0..glyph.width {
            let (px, py) = (col as f32 + 0.5, row as f32 + 0.5);
            let d = segment(px, py, a, b).min(segment(px, py, b, c));
            let coverage = (half + 0.5 - d).clamp(0.0, 1.0);
            if coverage > 0.0 {
                canvas.blend(
                    i64::from(glyph.x + col),
                    i64::from(glyph.y + row),
                    (coverage * 255.0).round() as u8,
                    color,
                    clip,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
