//! Painting the picker: the pane over its backdrop, the header, and one
//! column per shown look, in device pixels.
//!
//! **Buffers.** Everything is drawn into buffers kept for the open: the
//! pane, the column strip (the columns are drawn there with a column's
//! width of slack each side, so a column scrolled half out of view is
//! clipped by the copy instead of by every fill), the backdrop composite,
//! and each look's composed miniature. They are sized at the first frame
//! and on a size or scale change; a key moves no allocation (the tests pin
//! it with the counting allocator).
//!
//! **What a key costs.** The backdrop copy, the header and the visible
//! columns: a thumbnail is composed once per look, size and worn
//! wallpaper ([`Thumbs`]), then blitted.

use scootui::class::MAX_TEXT;
use scootui::color::Color;
use scootui::ellipsis::{Cut, cut};
use scootui::paint::{Canvas, Corners};
use scootui::region::Rect;
use scootui::surface::{GAP, PAD};
use scootui::text::{Face, Run, Text};

use super::catalog::PickLook;
use super::geometry::{
    BODY_PX, COL_PAD, COUNT_X, DESC_LINES, Geometry, KBD_PX, LINE_H, MINI_H, MINI_W, NAME_H,
    NAME_PX, ROW_H, TITLE_PX,
};
use super::inks::{HAIRLINE_ALPHA, Inks, LIFT_ALPHA};
use super::model::Model;
use super::thumbs::{self, Sampled};

#[cfg(test)]
mod tests;

/// The picker's own colors: the active look's, from its launcher
/// fragment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chrome {
    pub surface: Color,
    pub foreground: Color,
    pub dim: Color,
    pub accent: Color,
    /// The pane's corner radius, logical pixels (the launcher's, at most 24).
    pub radius: u32,
}

impl Chrome {
    /// A thumbnail's and a focus fill's radius inside the pane.
    pub fn inner_radius(&self) -> u32 {
        self.radius.saturating_sub(8).max(6)
    }
}

/// The key hints on the header's right, right to left as drawn.
pub const HINTS: [(&[&str], &str); 4] = [
    (&["Esc"], "Revert"),
    (&["Enter"], "Keep"),
    (&["↑", "↓"], "Wallpaper"),
    (&["←", "→"], "Look"),
];
/// A key chip: its height, side padding and the gaps around it.
pub const CHIP_H: u32 = 18;
pub const CHIP_PAD: u32 = 6;
pub const CHIP_GAP: u32 = 4;
pub const CHIP_LABEL_GAP: u32 = 5;
pub const HINT_GAP: u32 = 14;
pub const CHIP_RADIUS: u32 = 5;
pub const PLACEHOLDER: &str = "Type to filter";
pub const OWN_WALLPAPER: &str = "Own wallpaper";
pub const CURRENT: &str = "Current";

/// Logical to device pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale(pub f64);

impl Scale {
    pub fn px(self, logical: u32) -> u32 {
        (f64::from(logical) * self.0).round() as u32
    }
    pub fn pxi(self, logical: i64) -> i64 {
        (logical as f64 * self.0).round() as i64
    }
    pub fn em(self, logical: f32) -> f32 {
        logical * self.0 as f32
    }
    pub fn rect(self, r: Rect) -> Rect {
        let x0 = self.px(r.x);
        let y0 = self.px(r.y);
        Rect {
            x: x0,
            y: y0,
            width: self.px(r.x + r.width).saturating_sub(x0),
            height: self.px(r.y + r.height).saturating_sub(y0),
        }
    }
}

/// The looks' sampled wallpapers and composed miniatures for one open.
#[derive(Debug, Default)]
pub struct Thumbs {
    /// Per look: its wallpaper sampled small, once it arrived.
    pub sampled: Vec<Option<Sampled>>,
    /// Per look: whether its sampling was asked for.
    pub requested: Vec<bool>,
    /// Per look: its sample came back at the current size (or it has
    /// none to wait for: no image, no sampler, a refused file).
    settled: Vec<bool>,
    /// A committed frame shows every settled sample.
    drawn: bool,
    /// Per look: its own miniature at `dims`, once composed.
    own: Vec<Option<Vec<u8>>>,
    /// Per look: its wallpaper as a row's mini at `mini_dims`.
    mini: Vec<Option<Vec<u8>>>,
    /// The focused look over another's wallpaper: `(look, worn)` and the
    /// pixels.
    worn: Option<((usize, usize), Vec<u8>)>,
    dims: (u32, u32),
    mini_dims: (u32, u32),
}

impl Thumbs {
    pub fn new(looks: usize) -> Self {
        Self {
            sampled: vec![None; looks],
            requested: vec![false; looks],
            settled: vec![false; looks],
            drawn: false,
            own: vec![None; looks],
            mini: vec![None; looks],
            worn: None,
            dims: (0, 0),
            mini_dims: (0, 0),
        }
    }

    /// A sampled wallpaper arrived: what was composed from the old one goes.
    pub fn arrived(&mut self, look: usize, sampled: Option<Sampled>) {
        if let Some(slot) = self.sampled.get_mut(look) {
            *slot = sampled;
            self.drawn = false;
        }
        self.settle(look);
        if let Some(slot) = self.own.get_mut(look) {
            *slot = None;
        }
        if let Some(slot) = self.mini.get_mut(look) {
            *slot = None;
        }
        if self
            .worn
            .as_ref()
            .is_some_and(|((a, b), _)| *a == look || *b == look)
        {
            self.worn = None;
        }
    }

    /// `look` has nothing more to wait for (no image to sample, or no
    /// sampler): its fill color is final.
    pub fn settle(&mut self, look: usize) {
        if let Some(slot) = self.settled.get_mut(look) {
            *slot = true;
        }
    }

    /// The sampling size changed: every look is asked for and waited on
    /// again.
    pub fn restart(&mut self) {
        self.requested.iter_mut().for_each(|r| *r = false);
        self.settled.iter_mut().for_each(|r| *r = false);
        self.drawn = false;
    }

    /// Looks whose sample has not come back at the current size.
    pub fn pending(&self) -> usize {
        self.settled.iter().filter(|s| !**s).count()
    }

    /// A frame painted from the current samples was committed.
    pub fn painted(&mut self) {
        self.drawn = self.pending() == 0;
    }

    /// Every miniature is on screen with its final wallpaper.
    pub fn drawn(&self) -> bool {
        self.drawn
    }

    /// Sizes the miniatures; a change drops every composed one.
    fn size(&mut self, dims: (u32, u32), mini_dims: (u32, u32)) {
        if self.dims != dims || self.mini_dims != mini_dims {
            self.own.iter_mut().for_each(|slot| *slot = None);
            self.mini.iter_mut().for_each(|slot| *slot = None);
            self.worn = None;
            self.dims = dims;
            self.mini_dims = mini_dims;
        }
    }

    /// `look`'s miniature over `wears`' wallpaper (itself: its own),
    /// composed on first use.
    fn miniature(&mut self, looks: &[PickLook], look: usize, wears: usize) -> Option<&[u8]> {
        let (w, h) = self.dims;
        let wearer = looks.get(look)?;
        let worn_look = looks.get(wears)?;
        let compose = |sampled: Option<&Sampled>| {
            let mut px = vec![0u8; w as usize * h as usize * 4];
            thumbs::cover(sampled, worn_look.fill, &mut px, w, h);
            thumbs::chrome(wearer, &mut px, w, h);
            px
        };
        if look == wears {
            if self.own.get(look)?.is_none() {
                let px = compose(self.sampled.get(wears)?.as_ref());
                *self.own.get_mut(look)? = Some(px);
            }
            return self.own.get(look)?.as_deref();
        }
        if self.worn.as_ref().map(|(key, _)| *key) != Some((look, wears)) {
            let px = compose(self.sampled.get(wears)?.as_ref());
            self.worn = Some(((look, wears), px));
        }
        self.worn.as_ref().map(|(_, px)| px.as_slice())
    }

    /// `look`'s wallpaper as a row's mini.
    fn mini(&mut self, looks: &[PickLook], look: usize) -> Option<&[u8]> {
        let (w, h) = self.mini_dims;
        if self.mini.get(look)?.is_none() {
            let mut px = vec![0u8; w as usize * h as usize * 4];
            thumbs::cover(
                self.sampled.get(look)?.as_ref(),
                looks.get(look)?.fill,
                &mut px,
                w,
                h,
            );
            *self.mini.get_mut(look)? = Some(px);
        }
        self.mini.get(look)?.as_deref()
    }
}

/// Everything one frame needs that is not a buffer.
pub struct Frame<'a> {
    pub model: &'a Model,
    pub geometry: &'a Geometry,
    pub scale: Scale,
    pub chrome: Chrome,
    pub inks: Inks,
    pub has_bold: bool,
}

/// Corner tables by radius, built once each (a handful of radii per open).
#[derive(Debug, Default)]
struct CornerCache {
    tables: Vec<Corners>,
}

impl CornerCache {
    fn get(&mut self, radius: u32) -> &Corners {
        if let Some(at) = self.tables.iter().position(|c| c.radius() == radius) {
            return &self.tables[at];
        }
        // Bounded: a scale change brings new radii; the old ones go.
        if self.tables.len() >= 16 {
            self.tables.clear();
        }
        self.tables.push(Corners::new(radius));
        let last = self.tables.len() - 1;
        &self.tables[last]
    }
}

/// The buffers kept for the open.
#[derive(Debug)]
pub struct Painter {
    pane: Vec<u8>,
    strip: Vec<u8>,
    /// The backdrop composite at the pane's device size, and what it was
    /// made for: `(width, height, generation)`.
    pub backdrop: Vec<u8>,
    pub backdrop_key: Option<(u32, u32, u64)>,
    cut: Box<[u8; MAX_TEXT]>,
    corners: CornerCache,
}

impl Painter {
    pub fn new() -> Self {
        Self {
            pane: Vec::new(),
            strip: Vec::new(),
            backdrop: Vec::new(),
            backdrop_key: None,
            cut: Box::new([0; MAX_TEXT]),
            corners: CornerCache::default(),
        }
    }

    /// The pane's device size for `geometry` at `scale`.
    pub fn pane_dims(geometry: &Geometry, scale: Scale) -> (u32, u32) {
        (scale.px(geometry.width), scale.px(geometry.height))
    }

    /// Paints one frame of the pane; the caller copies [`Painter::pane`]
    /// into the surface. `backdrop` must be composed for these dims.
    pub fn paint(&mut self, frame: &Frame<'_>, thumbs: &mut Thumbs, text: &mut Text) {
        let (pw, ph) = Self::pane_dims(frame.geometry, frame.scale);
        let len = pw as usize * ph as usize * 4;
        if self.pane.len() != len {
            self.pane.resize(len, 0);
        }
        match self.backdrop.get(..len) {
            Some(backdrop)
                if self
                    .backdrop_key
                    .is_some_and(|(w, h, _)| (w, h) == (pw, ph)) =>
            {
                self.pane.copy_from_slice(backdrop);
            }
            _ => {
                let fill = frame.chrome.surface;
                for px in self.pane.as_chunks_mut::<4>().0 {
                    *px = [fill.b, fill.g, fill.r, 255];
                }
            }
        }
        let s = frame.scale;
        let g = frame.geometry;
        let c = frame.chrome;
        let quiet = frame.inks.quiet;
        let Some(mut canvas) = Canvas::new(&mut self.pane, pw, ph) else {
            return;
        };
        let full = Rect {
            x: 0,
            y: 0,
            width: pw,
            height: ph,
        };
        let radius = s.px(c.radius);
        canvas.stroke_rounded(full, radius, s.px(1).max(1), c.foreground, HAIRLINE_ALPHA);
        let head_mid = s.px(PAD) + s.px(super::geometry::HEAD_H) / 2;
        let span_all = scootui::paint::Span { x: 0, width: pw };
        let draw = |text: &mut Text,
                    canvas: &mut Canvas<'_>,
                    words: &str,
                    em: f32,
                    face: Face,
                    x: i64,
                    mid: u32,
                    color: Color,
                    clip: scootui::paint::Span| {
            let metrics = text.metrics(em);
            let baseline = metrics.baseline(0) + i64::from(mid);
            text.draw_run(
                canvas,
                None,
                words,
                Run::new(em).with_face(face),
                x,
                baseline,
                color,
                clip,
            );
        };
        let title_face = if frame.has_bold {
            Face::BOLD
        } else {
            Face::BODY
        };
        draw(
            text,
            &mut canvas,
            "Looks",
            s.em(TITLE_PX),
            title_face,
            i64::from(s.px(PAD + 4)),
            head_mid,
            c.foreground,
            span_all,
        );
        let shown = frame.model.shown().len();
        let total = frame.model.looks().len();
        let focus = frame.model.focus().map_or(0, |f| f + 1);
        let mut count = CountText::default();
        count.write(focus, shown, total);
        draw(
            text,
            &mut canvas,
            count.as_str(),
            s.em(BODY_PX),
            Face::BODY,
            i64::from(s.px(PAD + COUNT_X)),
            head_mid,
            quiet,
            span_all,
        );
        let field = s.rect(g.field());
        canvas.fill_rounded_gradient(
            field,
            field.height / 2,
            frame.inks.field,
            frame.inks.field,
            255,
        );
        let field_text_x = i64::from(field.x + s.px(14));
        let field_clip = scootui::paint::Span {
            x: field.x + s.px(14),
            width: field.width.saturating_sub(s.px(28)),
        };
        let query = frame.model.query();
        if query.is_empty() {
            draw(
                text,
                &mut canvas,
                PLACEHOLDER,
                s.em(BODY_PX + 1.0),
                Face::BODY,
                field_text_x,
                field.y + field.height / 2,
                quiet,
                field_clip,
            );
        } else {
            draw(
                text,
                &mut canvas,
                query,
                s.em(BODY_PX + 1.0),
                Face::BODY,
                field_text_x,
                field.y + field.height / 2,
                c.foreground,
                field_clip,
            );
            let caret_x =
                field_text_x as u32 + text.measure(None, query, s.em(BODY_PX + 1.0)) + s.px(1);
            let caret_h = s.px(15);
            if caret_x < field.x + field.width {
                canvas.fill_rounded_gradient(
                    Rect {
                        x: caret_x,
                        y: field.y + (field.height - caret_h) / 2,
                        width: s.px(2).max(1),
                        height: caret_h,
                    },
                    0,
                    c.accent,
                    c.accent,
                    255,
                );
            }
        }
        let mut x = i64::from(pw) - i64::from(s.px(PAD + 4));
        let min_x = i64::from(field.x + field.width + s.px(HINT_GAP));
        for (keys, label) in HINTS {
            let label_w = i64::from(text.measure(None, label, s.em(BODY_PX)));
            let mut width = label_w + i64::from(s.px(CHIP_LABEL_GAP));
            for key in keys {
                width += i64::from(
                    text.measure(None, key, s.em(KBD_PX)) + 2 * s.px(CHIP_PAD) + s.px(CHIP_GAP),
                );
            }
            width -= i64::from(s.px(CHIP_GAP));
            if x - width < min_x {
                break;
            }
            let mut at = x - width;
            for key in keys {
                let w = text.measure(None, key, s.em(KBD_PX)) + 2 * s.px(CHIP_PAD);
                let chip = Rect {
                    x: at as u32,
                    y: head_mid - s.px(CHIP_H) / 2,
                    width: w,
                    height: s.px(CHIP_H),
                };
                canvas.fill_rounded_gradient(
                    chip,
                    s.px(CHIP_RADIUS),
                    frame.inks.field,
                    frame.inks.field,
                    255,
                );
                draw(
                    text,
                    &mut canvas,
                    key,
                    s.em(KBD_PX),
                    Face::BODY,
                    at + i64::from(s.px(CHIP_PAD)),
                    head_mid,
                    c.foreground,
                    span_all,
                );
                at += i64::from(w + s.px(CHIP_GAP));
            }
            at += i64::from(s.px(CHIP_LABEL_GAP)) - i64::from(s.px(CHIP_GAP));
            draw(
                text,
                &mut canvas,
                label,
                s.em(BODY_PX),
                Face::BODY,
                at,
                head_mid,
                quiet,
                span_all,
            );
            x -= width + i64::from(s.px(HINT_GAP));
        }
        self.paint_strip(frame, thumbs, text, (pw, ph));
        let corners = self.corners.get(radius.min(pw / 2).min(ph / 2));
        mask_corners(&mut self.pane, pw, ph, corners);
    }

    /// The columns: drawn into the strip buffer with a column's slack each
    /// side, then copied into the pane between its pads.
    fn paint_strip(
        &mut self,
        frame: &Frame<'_>,
        thumbs: &mut Thumbs,
        text: &mut Text,
        (pw, _ph): (u32, u32),
    ) {
        let s = frame.scale;
        let g = frame.geometry;
        let c = frame.chrome;
        let model = frame.model;
        let inner = pw.saturating_sub(2 * s.px(PAD));
        let slack = s.px(g.col_w);
        let sw = inner + 2 * slack;
        let sh = s.px(g.col_h);
        let len = sw as usize * sh as usize * 4;
        if self.strip.len() != len {
            self.strip.resize(len, 0);
        }
        self.strip.fill(0);
        let thumb_dims = (s.px(g.thumb_w), s.px(g.thumb_h));
        let mini_dims = (s.px(MINI_W), s.px(MINI_H));
        thumbs.size(thumb_dims, mini_dims);
        let looks = model.looks();
        let shown = model.shown();
        let focus = model.focus();
        let rin = s.px(c.inner_radius());
        let original = model.original().look.as_deref();
        {
            let Some(mut canvas) = Canvas::new(&mut self.strip, sw, sh) else {
                return;
            };
            if shown.is_empty() {
                let mut line = NoMatch::default();
                line.write(model.query());
                let em = s.em(NAME_PX);
                let w = i64::from(text.measure(None, line.as_str(), em));
                let metrics = text.metrics(em);
                let baseline = metrics.baseline(0) + i64::from(sh / 3);
                text.draw_run(
                    &mut canvas,
                    None,
                    line.as_str(),
                    Run::new(em),
                    i64::from(sw / 2) - w / 2,
                    baseline,
                    frame.inks.quiet,
                    scootui::paint::Span { x: 0, width: sw },
                );
            }
            for (i, &look_index) in shown.iter().enumerate() {
                // Device x of the column in the strip buffer.
                let x = s.pxi(g.column_x(i) - i64::from(PAD)) + i64::from(slack);
                // The pane shows the strip from `slack` to `slack + inner`.
                // A column is `slack` wide, so one at x <= 0 ends before the
                // view and one at x >= slack + inner starts after it; every
                // column drawn lies wholly inside the strip (x + slack < sw),
                // and x is positive, so it converts and adds without wrapping.
                if x <= 0 || x >= i64::from(slack) + i64::from(inner) {
                    continue;
                }
                let Ok(x) = u32::try_from(x) else {
                    continue;
                };
                let Some(look) = looks.get(look_index) else {
                    continue;
                };
                let focused = focus == Some(i);
                let col = Rect {
                    x,
                    y: 0,
                    width: slack,
                    height: sh,
                };
                if focused {
                    canvas.fill_rounded_gradient(
                        col,
                        rin + s.px(6),
                        c.foreground,
                        c.foreground,
                        LIFT_ALPHA,
                    );
                    canvas.stroke_rounded(col, rin + s.px(6), s.px(2).max(1), c.accent, 255);
                }
                // The miniature: the focused look over the focused
                // wallpaper, every other look over its own.
                let wears = if focused && model.wall() > 0 {
                    model
                        .wallpaper_look(model.wall())
                        .and_then(|worn| looks.iter().position(|l| l.name == worn.name))
                        .unwrap_or(look_index)
                } else {
                    look_index
                };
                let tx = x + s.px(COL_PAD);
                let ty = s.px(COL_PAD);
                if let Some(px) = thumbs.miniature(looks, look_index, wears) {
                    let corners = self
                        .corners
                        .get(rin.min(thumb_dims.0 / 2).min(thumb_dims.1 / 2));
                    blit_rounded(&mut canvas, tx, ty, thumb_dims, px, corners);
                }
                let thumb_rect = Rect {
                    x: tx,
                    y: ty,
                    width: thumb_dims.0,
                    height: thumb_dims.1,
                };
                canvas.stroke_rounded(
                    thumb_rect,
                    rin,
                    s.px(1).max(1),
                    c.foreground,
                    HAIRLINE_ALPHA,
                );
                let text_x = i64::from(x + s.px(COL_PAD + 4));
                let text_w = slack.saturating_sub(s.px(2 * COL_PAD + 8));
                let name_mid = s.px(g.name_y() - g.strip_y) + s.px(NAME_H) / 2;
                let name_face = if focused && frame.has_bold {
                    Face::BOLD
                } else {
                    Face::BODY
                };
                let name_em = s.em(NAME_PX);
                let clip = scootui::paint::Span {
                    x: x + s.px(COL_PAD),
                    width: slack.saturating_sub(s.px(2 * COL_PAD)),
                };
                draw_line(
                    text,
                    &mut canvas,
                    &look.title,
                    name_em,
                    name_face,
                    text_x,
                    name_mid,
                    c.foreground,
                    clip,
                    text_w,
                    &mut self.cut,
                );
                if original == Some(look.name.as_str()) {
                    let name_w = text.measure(None, &look.title, name_em).min(text_w);
                    let dot = s.px(6).max(2);
                    let dot_x = text_x as u32 + name_w + s.px(8);
                    let tag_em = s.em(super::geometry::KBD_PX);
                    let tag_w = text.measure(None, CURRENT, tag_em);
                    if dot_x + dot + s.px(5) + tag_w <= x + slack {
                        canvas.fill_rounded_gradient(
                            Rect {
                                x: dot_x,
                                y: name_mid - dot / 2,
                                width: dot,
                                height: dot,
                            },
                            dot / 2,
                            c.accent,
                            c.accent,
                            255,
                        );
                        draw_line(
                            text,
                            &mut canvas,
                            CURRENT,
                            tag_em,
                            if frame.has_bold {
                                Face::BOLD
                            } else {
                                Face::BODY
                            },
                            i64::from(dot_x + dot + s.px(5)),
                            name_mid,
                            c.foreground,
                            clip,
                            tag_w,
                            &mut self.cut,
                        );
                    }
                }
                let desc_top = s.px(g.desc_y() - g.strip_y);
                let body_em = s.em(BODY_PX);
                let mut rest = look.description.trim();
                for line in 0..DESC_LINES {
                    if rest.is_empty() {
                        break;
                    }
                    let mid = desc_top + s.px(line * LINE_H) + s.px(LINE_H) / 2;
                    let last = line + 1 == DESC_LINES;
                    let (now, next) = if last {
                        (rest, "")
                    } else {
                        wrap(text, rest, body_em, text_w)
                    };
                    draw_line(
                        text,
                        &mut canvas,
                        now,
                        body_em,
                        Face::BODY,
                        text_x,
                        mid,
                        frame.inks.quiet,
                        clip,
                        text_w,
                        &mut self.cut,
                    );
                    rest = next.trim_start();
                }
                let first = if focused { g.first_row } else { 0 };
                let count = model.wallpaper_count();
                for r in 0..g.rows as usize {
                    let k = first + r;
                    if k >= count {
                        break;
                    }
                    let row_top = s.px(g.row_y(r as u32) - g.strip_y);
                    let row = Rect {
                        x: x + s.px(COL_PAD),
                        y: row_top,
                        width: slack.saturating_sub(s.px(2 * COL_PAD)),
                        height: s.px(ROW_H),
                    };
                    let selected = focused && k == model.wall();
                    if selected {
                        canvas.fill_rounded_gradient(row, rin, frame.inks.sel, frame.inks.sel, 255);
                    }
                    // The k-th wallpaper of this column's look: its own,
                    // then every other's in catalog order.
                    let worn_index = if k == 0 {
                        look_index
                    } else if k - 1 < look_index {
                        k - 1
                    } else {
                        k
                    };
                    let mini_y = row.y + (row.height.saturating_sub(mini_dims.1)) / 2;
                    if let Some(px) = thumbs.mini(looks, worn_index) {
                        let corners = self
                            .corners
                            .get(s.px(5).min(mini_dims.0 / 2).min(mini_dims.1 / 2));
                        blit_rounded(&mut canvas, row.x + s.px(4), mini_y, mini_dims, px, corners);
                    }
                    let label = if k == 0 {
                        OWN_WALLPAPER
                    } else {
                        looks.get(worn_index).map_or("", |l| l.title.as_str())
                    };
                    let label_x = i64::from(row.x + s.px(4) + mini_dims.0 + s.px(10));
                    let label_w = (row.x + row.width).saturating_sub(label_x as u32 + s.px(8));
                    let (ink, face) = if selected {
                        (
                            c.foreground,
                            if frame.has_bold {
                                Face::BOLD
                            } else {
                                Face::BODY
                            },
                        )
                    } else {
                        (frame.inks.quiet, Face::BODY)
                    };
                    draw_line(
                        text,
                        &mut canvas,
                        label,
                        s.em(BODY_PX + 1.0),
                        face,
                        label_x,
                        row.y + row.height / 2,
                        ink,
                        clip,
                        label_w,
                        &mut self.cut,
                    );
                }
            }
        }
        // Copy the strip's middle into the pane, source-over.
        let top = s.px(g.strip_y) as usize;
        let left = s.px(PAD) as usize;
        let row_bytes = inner as usize * 4;
        for y in 0..sh as usize {
            let src_at = (y * sw as usize + slack as usize) * 4;
            let dst_at = ((top + y) * pw as usize + left) * 4;
            let (Some(src), Some(dst)) = (
                self.strip.get(src_at..src_at + row_bytes),
                self.pane.get_mut(dst_at..dst_at + row_bytes),
            ) else {
                continue;
            };
            over(dst, src);
        }
    }

    pub fn pane(&self) -> &[u8] {
        &self.pane
    }
}

/// Draws `words` cut to `width` with an ellipsis, its middle at `mid`.
#[allow(clippy::too_many_arguments)]
fn draw_line(
    text: &mut Text,
    canvas: &mut Canvas<'_>,
    words: &str,
    em: f32,
    face: Face,
    x: i64,
    mid: u32,
    color: Color,
    clip: scootui::paint::Span,
    width: u32,
    buf: &mut [u8; MAX_TEXT],
) {
    let metrics = text.metrics(em);
    let baseline = metrics.baseline(0) + i64::from(mid);
    let run = Run::new(em).with_face(face);
    match cut(text, words, em, width, buf) {
        Cut::Fits => text.draw_run(canvas, None, words, run, x, baseline, color, clip),
        Cut::Blank => {}
        Cut::Shown(shown) => text.draw_run(canvas, None, shown, run, x, baseline, color, clip),
    }
}

/// The longest prefix of `words` that fits `width`, broken at a space,
/// and the rest. A first word wider than `width` is the whole line (the
/// draw cuts it).
fn wrap<'a>(text: &Text, words: &'a str, em: f32, width: u32) -> (&'a str, &'a str) {
    if text.measure(None, words, em) <= width {
        return (words, "");
    }
    let mut fit = None;
    for (at, _) in words.match_indices(' ') {
        if text.measure(None, &words[..at], em) <= width {
            fit = Some(at);
        } else {
            break;
        }
    }
    match fit {
        Some(at) => (&words[..at], &words[at + 1..]),
        None => (words, ""),
    }
}

/// Source-over of premultiplied `src` onto `dst`, pixel for pixel.
fn over(dst: &mut [u8], src: &[u8]) {
    for (d, s) in dst
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(src.as_chunks::<4>().0)
    {
        let a = u32::from(s[3]);
        if a == 0 {
            continue;
        }
        if a == 255 {
            *d = *s;
            continue;
        }
        let keep = 255 - a;
        for k in 0..4 {
            d[k] = (u32::from(s[k]) + (u32::from(d[k]) * keep + 127) / 255).min(255) as u8;
        }
    }
}

/// Copies the opaque image `px` (`dims`) to `(x, y)`, its corners cut by
/// `corners` with the shape's coverage. Clipped to the canvas.
fn blit_rounded(
    canvas: &mut Canvas<'_>,
    x: u32,
    y: u32,
    (w, h): (u32, u32),
    px: &[u8],
    corners: &Corners,
) {
    let r = corners.radius();
    let clip = scootui::paint::Span {
        x: 0,
        width: canvas.width(),
    };
    for (row, line) in px.chunks_exact(w as usize * 4).take(h as usize).enumerate() {
        let row = row as u32;
        let from_edge = row.min(h - 1 - row);
        for (col, p) in line.as_chunks::<4>().0.iter().enumerate() {
            let col = col as u32;
            let from_side = col.min(w - 1 - col);
            let coverage = if from_edge < r && from_side < r {
                corners.coverage_at(from_side, from_edge)
            } else {
                255
            };
            if coverage == 0 {
                continue;
            }
            let pixel = if coverage == 255 {
                *p
            } else {
                p.map(|c| ((u32::from(c) * u32::from(coverage) + 127) / 255) as u8)
            };
            canvas.blend_premultiplied(i64::from(x + col), i64::from(y + row), pixel, clip);
        }
    }
}

/// Clears what lies outside the pane's rounded corners (scaled by the
/// shape's coverage at the edge).
fn mask_corners(pixels: &mut [u8], w: u32, h: u32, corners: &Corners) {
    let r = corners.radius();
    if r == 0 || w == 0 || h == 0 {
        return;
    }
    for y in 0..r.min(h) {
        for x in 0..r.min(w) {
            let coverage = corners.coverage_at(x, y);
            if coverage == 255 {
                continue;
            }
            for (px, py) in [
                (x, y),
                (w - 1 - x, y),
                (x, h - 1 - y),
                (w - 1 - x, h - 1 - y),
            ] {
                let at = (py as usize * w as usize + px as usize) * 4;
                if let Some(p) = pixels.get_mut(at..at + 4) {
                    for c in p.iter_mut() {
                        *c = ((u32::from(*c) * u32::from(coverage) + 127) / 255) as u8;
                    }
                }
            }
        }
    }
}

/// `"3 / 8"`, or `"3 / 5 of 8"` while a filter hides some, written into a
/// fixed buffer.
struct CountText {
    buf: [u8; 64],
    len: usize,
}

impl Default for CountText {
    fn default() -> Self {
        Self {
            buf: [0; 64],
            len: 0,
        }
    }
}

impl CountText {
    fn write(&mut self, focus: usize, shown: usize, total: usize) {
        use std::io::Write as _;
        let mut cursor = std::io::Cursor::new(&mut self.buf[..]);
        let _ = if shown < total {
            write!(cursor, "{focus} / {shown} of {total}")
        } else {
            write!(cursor, "{focus} / {shown}")
        };
        self.len = cursor.position() as usize;
    }

    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

/// `No look matches "QUERY"`, in a fixed buffer (the query is at most 64
/// characters).
struct NoMatch {
    buf: [u8; 384],
    len: usize,
}

impl Default for NoMatch {
    fn default() -> Self {
        Self {
            buf: [0; 384],
            len: 0,
        }
    }
}

impl NoMatch {
    fn write(&mut self, query: &str) {
        use std::io::Write as _;
        let mut cursor = std::io::Cursor::new(&mut self.buf[..]);
        let _ = write!(cursor, "No look matches \u{201c}{query}\u{201d}");
        self.len = cursor.position() as usize;
    }

    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

/// The surface around the pane: transparent, the look's shadow under it,
/// the pane at `(x, 0)`. `dst` is the surface buffer, `sw × sh`.
pub fn present(
    dst: &mut [u8],
    sw: u32,
    sh: u32,
    pane: &[u8],
    (pw, ph): (u32, u32),
    x: u32,
    shadow: Option<(&scootui::paint::Shadow, u32)>,
) {
    let len = sw as usize * sh as usize * 4;
    let Some(dst) = dst.get_mut(..len) else {
        return;
    };
    dst.fill(0);
    if let Some((shadow, radius)) = shadow
        && let Some(mut canvas) = Canvas::new(dst, sw, sh)
    {
        shadow.paint(
            &mut canvas,
            Rect {
                x,
                y: 0,
                width: pw,
                height: ph,
            },
            radius,
            Color { r: 0, g: 0, b: 0 },
        );
    }
    for y in 0..ph.min(sh) as usize {
        let src_at = y * pw as usize * 4;
        let dst_at = (y * sw as usize + x as usize) * 4;
        let n = (pw.min(sw.saturating_sub(x))) as usize * 4;
        let (Some(src), Some(out)) = (
            pane.get(src_at..src_at + n),
            dst.get_mut(dst_at..dst_at + n),
        ) else {
            continue;
        };
        over(out, src);
    }
}

/// The device x of the pane in the surface: the desktop's gap.
pub fn pane_x(scale: Scale) -> u32 {
    scale.px(GAP)
}
