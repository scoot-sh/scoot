//! The user picker, drawn: the lab auth kit's `UserPicker` in its menu
//! mode, in the [`auth`](crate::surface::auth) tokens and the look's
//! colors. (A typed picker is the field's echo:
//! [`FieldPainter::paint_echo`](super::FieldPainter::paint_echo) with the
//! prompt "Username".)
//!
//! - The row: the chosen user's [`AVATAR_SMALL`] avatar (or "Other…"'s
//!   plus tile), the name at 20 px in `foreground` (cut with an ellipsis
//!   past [`NAME_MAX`]) over the login at 12 px in `foreground` (the
//!   backdrop's scrim is solved for it; `dim` falls short) whenever the
//!   menu row shows it (a look-alike), and a quiet chevron at 70 %, which
//!   points up while the menu is open (at once: the lab turns it in
//!   160 ms, and not at all under reduced motion). Keyboard focus rings
//!   the whole row.
//! - The menu, open, [`MENU_GAP`] under the avatar: a
//!   [`FIELD_WIDTH`]-wide panel of the control fill at the frosted tint
//!   with a hairline, the lit top edge on a dark look and a deep shadow
//!   (`0 12px 32px`), inset [`ROW_INSET`]. Rows [`MENU_ROW`] tall at
//!   [`ROW_RADIUS`]: a 32 px avatar, the name at 15 px over the login at
//!   12 px when it is shown, the chosen row on the ladder's selected fill
//!   with an accent check, the cursor's on the hover step. Past the rows
//!   shown, it scrolls with [`LIST_FADE`] fade masks on the edges that
//!   have more beyond them.
//!
//! A login line, on either row, draws as fitted to the narrowest row
//! ([`UserPicker::prepare_login_lines`]): whole where it fits, else its cut
//! line, which keeps where it differs from the other flagged logins.
//! When two would draw alike the picker is typed, and this draws nothing.
//!
//! [`UserPickerPainter::new`] builds the avatars' and the menu's shadow
//! tables and the fade masks' scratch once per look and scale;
//! [`UserPickerPainter::paint`] allocates nothing once the names' glyphs
//! are cached.

use super::avatar::AvatarPainter;
use super::button::{WHITE, contact_shadow, control_alpha, hairline_alpha, reach, shadow_ink};
use super::field::FieldStyle;
use super::icon_glyph::{AuthIcon, draw_icon};
use super::login_line::LINE_SIZE;
use super::maths::grown;
use super::ring::{FocusRing, clamp_scale, px};
use super::user_picker::{OTHER_TITLE, UserPicker};
use crate::class::MAX_TEXT;
use crate::color::Color;
use crate::ellipsis::{Cut, cut_run};
use crate::paint::{Canvas, Shadow, ShadowSpec, Span};
use crate::region::Rect;
use crate::surface::auth::{AVATAR_SMALL, FIELD_WIDTH, ICON_STROKE, LIST_FADE, USER_NAME_MAX};
use crate::surface::{RADIUS, ROW_INSET, ROW_RADIUS};
use crate::text::{Face, Run, Text};
use crate::theme::StateColors;

/// The row's name: size, weight, and its line when the login line
/// stacks under it (the two fit the avatar's 40 px).
const NAME_SIZE: u32 = 20;
const NAME_WEIGHT: u16 = 500;
const NAME_LINE: u32 = 24;
const _: () = assert!(NAME_LINE + SUB_LINE <= AVATAR_SMALL);
/// The row's gaps: avatar to name, name to chevron, and after the chevron.
const ROW_GAP: u32 = 12;
/// The row's padding round the avatar (the lab's `4px` with a `-4px`
/// margin: the ring's box, not the layout's).
const ROW_PAD: u32 = 4;
/// The chevron's size, and its stroke and alpha (the lab's 1.7 and 0.7).
const CHEVRON: u32 = 16;
const CHEVRON_STROKE: f32 = 1.7;
const CHEVRON_ALPHA: u8 = 179;
/// The plus tile's glyph, on the row and in the menu.
const PLUS_ROW: u32 = 18;
const PLUS_MENU: u32 = 16;
/// The widest the row's name draws before its ellipsis: the field's width
/// less the avatar, the chevron, the gaps and the pad.
pub const NAME_MAX: u32 = USER_NAME_MAX;
const _: () =
    assert!(NAME_MAX == FIELD_WIDTH - (AVATAR_SMALL + CHEVRON + 3 * ROW_GAP + 2 * ROW_PAD + 4));
/// The space between the row's avatar and the menu.
pub const MENU_GAP: u32 = 12;
/// A menu row's height, its avatar, its side pad.
pub const MENU_ROW: u32 = 48;
const MENU_AVATAR: u32 = 32;
const MENU_ROW_PAD: u32 = 10;
/// A menu row's title and its login: size, weight, line.
const TITLE_SIZE: u32 = 15;
const TITLE_WEIGHT: u16 = 500;
const TITLE_LINE: u32 = 18;
const SUB_SIZE: u32 = LINE_SIZE;
const SUB_WEIGHT: u16 = 400;
const SUB_LINE: u32 = 15;
/// The check on the chosen row: size and stroke.
const CHECK: u32 = 16;
const CHECK_STROKE: f32 = 1.8;
/// The menu's deep shadow: `0 12px 32px`, black at 35 % on a dark look,
/// `foreground` at 12 % on a light one.
const MENU_SHADOW_Y: u32 = 12;
const MENU_SHADOW_BLUR: u32 = 32;

/// One frame of the picker's row, from the caller's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UserPickerView {
    /// Keyboard focus is on the picker: its ring shows.
    pub focus_visible: bool,
    /// Reduced motion: the chevron stays put while the menu is open.
    pub reduced_motion: bool,
}

/// Draws a menu-mode user picker. Build once per look and scale.
#[derive(Debug, Clone)]
pub struct UserPickerPainter {
    style: FieldStyle,
    scale: f32,
    row_avatar: AvatarPainter,
    menu_avatar: AvatarPainter,
    plus_shadow: Shadow,
    menu_shadow: Shadow,
    /// The fade masks' saved rows: two bands of [`LIST_FADE`] rows of the
    /// menu's list width, sized once here.
    scratch: Vec<u8>,
}

impl UserPickerPainter {
    /// A painter for `style` at `scale` (device pixels per logical, times
    /// the text scale; clamped to 1..=4). Allocates every table and the
    /// fade masks' scratch; [`Self::paint`] does not.
    pub fn new(style: FieldStyle, scale: f32) -> Self {
        let scale = clamp_scale(scale);
        let mut menu_shadow = Shadow::new(ShadowSpec {
            offset_x: 0,
            offset_y: px(MENU_SHADOW_Y, scale) as i32,
            blur: px(MENU_SHADOW_BLUR, scale),
            alpha: if style.dark { 89 } else { 31 },
        });
        let inset = px(ROW_INSET, scale);
        menu_shadow.prepare(
            px(RADIUS, scale) + inset,
            [(px(FIELD_WIDTH, scale), px(MENU_ROW, scale))],
        );
        let side = px(AVATAR_SMALL, scale);
        let mut plus_shadow = contact_shadow(&style, scale);
        plus_shadow.prepare(side / 2, [(side, side)]);
        let list_w = px(FIELD_WIDTH, scale).saturating_sub(2 * inset) as usize;
        let fade = px(LIST_FADE, scale) as usize;
        Self {
            row_avatar: AvatarPainter::new(style, AVATAR_SMALL, scale),
            menu_avatar: AvatarPainter::new(style, MENU_AVATAR, scale),
            style,
            scale,
            plus_shadow,
            menu_shadow,
            scratch: vec![0; list_w * fade * 4 * 2],
        }
    }

    pub fn style(&self) -> &FieldStyle {
        &self.style
    }

    fn px(&self, n: u32) -> u32 {
        px(n, self.scale)
    }

    /// The diameters, in device pixels, the picker draws avatars at: the
    /// row's and the menu's. Prepare each user's picture for both
    /// ([`UserPicker::prepare_pictures`]) when the scale changes.
    pub fn avatar_diameters(&self) -> [u32; 2] {
        [self.row_avatar.diameter(), self.menu_avatar.diameter()]
    }

    fn name_run(&self) -> Run {
        Run::new(self.px(NAME_SIZE) as f32).with_face(Face::weight(NAME_WEIGHT))
    }

    fn sub_run(&self) -> Run {
        Run::new(self.px(SUB_SIZE) as f32).with_face(Face::weight(SUB_WEIGHT))
    }

    /// A menu row's text room, in device pixels, for a row `width` wide:
    /// less its pads, the avatar and its gap, and on the chosen row the
    /// check and its gap. Each term rounds to pixels on its own, as the
    /// paint places them.
    fn menu_text_room(&self, width: u32, chosen: bool) -> u32 {
        let pad = self.px(MENU_ROW_PAD);
        let fixed = 2 * pad + self.menu_avatar.diameter() + self.px(ROW_GAP);
        let check = if chosen {
            self.px(CHECK) + self.px(ROW_GAP)
        } else {
            0
        };
        width.saturating_sub(fixed + check)
    }

    /// The narrowest room a login line draws in, in device pixels: the
    /// closed row's name room or the chosen menu row's, whichever is
    /// less at this scale (rounding can make either the smaller).
    pub(super) fn login_line_room(&self) -> u32 {
        let list = self.px(FIELD_WIDTH).saturating_sub(2 * self.px(ROW_INSET));
        self.px(NAME_MAX).min(self.menu_text_room(list, true))
    }

    /// The row's text as drawn: the chosen user's title, or "Other…", and
    /// its fitted login line (empty when it shows none).
    fn row_text<'p>(&self, picker: &'p UserPicker) -> (&'p str, &'p str) {
        picker
            .chosen_user()
            .map_or((OTHER_TITLE, ""), |u| (u.title(), u.line()))
    }

    /// The row's text width: the wider of the title and its login line,
    /// at most [`NAME_MAX`].
    fn name_width(&self, text: &Text, picker: &UserPicker) -> u32 {
        let (name, sub) = self.row_text(picker);
        let mut wide = text.measure_run(None, name, self.name_run());
        if !sub.is_empty() {
            wide = wide.max(text.measure_run(None, sub, self.sub_run()));
        }
        wide.min(self.px(NAME_MAX))
    }

    /// The row's box with its avatar's top-left at `(x, y)`, in device
    /// pixels: what the focus ring goes round, [`ROW_PAD`] outside the
    /// avatar. Its top-left can sit above and left of `(x, y)`.
    pub fn row_rect(&self, text: &Text, picker: &UserPicker, x: u32, y: u32) -> Rect {
        let pad = self.px(ROW_PAD);
        let width = pad
            + self.row_avatar.diameter()
            + self.px(ROW_GAP)
            + self.name_width(text, picker)
            + self.px(ROW_GAP)
            + self.px(CHEVRON)
            + self.px(ROW_GAP);
        Rect {
            x: x.saturating_sub(pad),
            y: y.saturating_sub(pad),
            width,
            height: self.row_avatar.diameter() + 2 * pad,
        }
    }

    /// What a change to the row repaints (another user chosen, focus, the
    /// menu opening): the row's box with its ring, and its avatar's shadow.
    /// Spans the widest name, so a change of name is inside it too.
    pub fn row_damage(&self, x: u32, y: u32) -> Rect {
        let pad = self.px(ROW_PAD);
        let width = pad
            + self.row_avatar.diameter()
            + 3 * self.px(ROW_GAP)
            + self.px(NAME_MAX)
            + self.px(CHEVRON);
        let rect = Rect {
            x: x.saturating_sub(pad),
            y: y.saturating_sub(pad),
            width,
            height: self.row_avatar.diameter() + 2 * pad,
        };
        grown(rect, reach(self.scale))
    }

    /// The open menu's panel for a row whose avatar sits at `(x, y)`.
    pub fn menu_rect(&self, picker: &UserPicker, x: u32, y: u32) -> Rect {
        let shown = picker.rows_shown().min(picker.entries()) as u32;
        Rect {
            x,
            y: y.saturating_add(self.row_avatar.diameter() + self.px(MENU_GAP)),
            width: self.px(FIELD_WIDTH),
            height: 2 * self.px(ROW_INSET) + shown * self.px(MENU_ROW),
        }
    }

    /// What opening, closing or moving in the menu repaints: its panel and
    /// shadow.
    pub fn menu_damage(&self, picker: &UserPicker, x: u32, y: u32) -> Rect {
        let rect = self.menu_rect(picker, x, y);
        let pad = self.menu_shadow.pad();
        grown(rect, (pad.left, pad.top, pad.right, pad.bottom))
    }

    /// The entry under the point `(px, py)` in the open menu of a row at
    /// `(x, y)`: a pointer's hover and click. `None` outside its rows or
    /// with the menu closed.
    pub fn entry_at(
        &self,
        picker: &UserPicker,
        x: u32,
        y: u32,
        (at_x, at_y): (u32, u32),
    ) -> Option<usize> {
        if !picker.is_open() {
            return None;
        }
        let list = self.list_rect(picker, x, y);
        if !(list.x..list.x.saturating_add(list.width)).contains(&at_x)
            || !(list.y..list.y.saturating_add(list.height)).contains(&at_y)
        {
            return None;
        }
        let (first, count) = picker.window();
        let k = ((at_y - list.y) / self.px(MENU_ROW).max(1)) as usize;
        (k < count).then_some(first + k)
    }

    fn list_rect(&self, picker: &UserPicker, x: u32, y: u32) -> Rect {
        let menu = self.menu_rect(picker, x, y);
        let inset = self.px(ROW_INSET);
        Rect {
            x: menu.x.saturating_add(inset),
            y: menu.y.saturating_add(inset),
            width: menu.width.saturating_sub(2 * inset),
            height: menu.height.saturating_sub(2 * inset),
        }
    }

    /// Draws a menu-mode `picker` (nothing for a typed one) with its row's
    /// avatar at `(x, y)`, and its menu under it when open, over what the
    /// canvas holds. Clipped to the canvas; allocates nothing once the
    /// names' glyphs are cached.
    pub fn paint(
        &mut self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        picker: &UserPicker,
        view: &UserPickerView,
        x: u32,
        y: u32,
    ) {
        if picker.mode() != super::user_picker::PickerMode::Menu
            || x >= canvas.width()
            || y >= canvas.height()
        {
            return;
        }
        self.paint_row(canvas, text, picker, view, x, y);
        if picker.is_open() {
            self.paint_menu(canvas, text, picker, x, y);
        }
    }

    /// "Other…"'s tile: a circle with a hairline, filled when `fill`, and
    /// a plus.
    #[allow(clippy::too_many_arguments)]
    fn paint_plus(
        &self,
        canvas: &mut Canvas<'_>,
        side: u32,
        glyph: u32,
        fill: bool,
        x: u32,
        y: u32,
    ) {
        let s = &self.style;
        let rect = Rect {
            x,
            y,
            width: side,
            height: side,
        };
        if fill {
            canvas.fill_rounded_gradient(rect, side / 2, s.surface, s.surface, control_alpha(s));
        }
        let line = self.px(1).max(1);
        canvas.stroke_rounded(rect, side / 2, line, s.foreground, hairline_alpha(s));
        let g = self.px(glyph).min(side) as f32;
        let at = |o: u32| o as f32 + (side as f32 - g) / 2.0;
        draw_icon(
            canvas,
            AuthIcon::Plus,
            at(x),
            at(y),
            g,
            ICON_STROKE * self.scale,
            s.foreground,
            255,
        );
    }

    fn paint_row(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        picker: &UserPicker,
        view: &UserPickerView,
        x: u32,
        y: u32,
    ) {
        let s = &self.style;
        let d = self.row_avatar.diameter();
        match picker.chosen_user() {
            Some(user) => self.row_avatar.paint(canvas, text, user.avatar(), x, y),
            None => {
                let rect = Rect {
                    x,
                    y,
                    width: d,
                    height: d,
                };
                self.plus_shadow.paint(canvas, rect, d / 2, shadow_ink(s));
                self.paint_plus(canvas, d, PLUS_ROW, true, x, y);
            }
        }
        let (name, sub) = self.row_text(picker);
        let run = self.name_run();
        let left = x.saturating_add(d + self.px(ROW_GAP));
        let room = self.px(NAME_MAX);
        let clip = Span {
            x: left,
            width: room,
        };
        let mut buf = [0u8; MAX_TEXT];
        let shown = match cut_run(text, name, run, room, &mut buf) {
            Cut::Fits => name,
            Cut::Blank => "",
            Cut::Shown(cut) => cut,
        };
        // Alone, the name centres on the avatar; with the login line, the
        // two lines centre as a block.
        let (nl, sl) = (self.px(NAME_LINE), self.px(SUB_LINE));
        let baseline = if sub.is_empty() {
            i64::from(y) + text.metrics(run.em).baseline(d)
        } else {
            let top = y + d.saturating_sub(nl + sl) / 2;
            i64::from(top) + text.metrics(run.em).baseline(nl)
        };
        text.draw_run(
            canvas,
            None,
            shown,
            run,
            i64::from(left),
            baseline,
            s.foreground,
            clip,
        );
        if !sub.is_empty() {
            let sub_run = self.sub_run();
            let mut buf = [0u8; MAX_TEXT];
            let shown = match cut_run(text, sub, sub_run, room, &mut buf) {
                Cut::Fits => sub,
                Cut::Blank => "",
                Cut::Shown(cut) => cut,
            };
            // In `foreground`, not the menu's `dim`: the row sits on the
            // backdrop, whose scrim is solved for `foreground` alone.
            let top = y + d.saturating_sub(nl + sl) / 2 + nl;
            let baseline = i64::from(top) + text.metrics(sub_run.em).baseline(sl);
            text.draw_run(
                canvas,
                None,
                shown,
                sub_run,
                i64::from(left),
                baseline,
                s.foreground,
                clip,
            );
        }
        let name_w = self.name_width(text, picker);
        let chevron = self.px(CHEVRON);
        let cx = left.saturating_add(name_w + self.px(ROW_GAP));
        let cy = y.saturating_add(d.saturating_sub(chevron) / 2);
        let icon = if picker.is_open() && !view.reduced_motion {
            AuthIcon::ChevronUp
        } else {
            AuthIcon::Chevron
        };
        draw_icon(
            canvas,
            icon,
            cx as f32,
            cy as f32,
            chevron as f32,
            CHEVRON_STROKE * self.scale,
            s.foreground,
            CHEVRON_ALPHA,
        );
        if view.focus_visible {
            let rect = self.row_rect(text, picker, x, y);
            let ring = FocusRing {
                tone: s.accent,
                gap: s.surface,
                gap_alpha: 0,
            };
            ring.paint(canvas, rect, rect.height / 2, s, self.scale);
        }
    }

    fn paint_menu(
        &mut self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        picker: &UserPicker,
        x: u32,
        y: u32,
    ) {
        let s = self.style;
        let menu = self.menu_rect(picker, x, y);
        if menu.y >= canvas.height() {
            return;
        }
        let inset = self.px(ROW_INSET);
        let radius = self.px(RADIUS) + inset;
        let ink = if s.dark {
            super::button::BLACK
        } else {
            s.foreground
        };
        self.menu_shadow.paint(canvas, menu, radius, ink);
        canvas.fill_rounded_gradient(menu, radius, s.surface, s.surface, control_alpha(&s));
        let line = self.px(1).max(1);
        canvas.stroke_rounded(menu, radius, line, s.foreground, hairline_alpha(&s));
        if s.dark && !s.high_contrast {
            canvas.edge_light(menu, radius, WHITE, StateColors::HIGHLIGHT);
        }

        let list = self.list_rect(picker, x, y);
        let span = Span {
            x: list.x,
            width: list.width,
        };
        let (first, count) = picker.window();
        let fade = self.px(LIST_FADE).min(list.height / 2);
        let fade_top = first > 0;
        let fade_bottom = first + count < picker.entries();
        let band = list.width as usize * 4;
        // Taken for the paint (no allocation) so the rows can borrow `self`.
        let mut scratch = std::mem::take(&mut self.scratch);
        let half = scratch.len() / 2;
        let (top_saved, bottom_saved) = scratch.split_at_mut(half);
        for j in 0..fade {
            let (top, bottom) = (list.y + j, list.y + list.height - fade + j);
            let at = j as usize * band;
            if fade_top && let Some(out) = top_saved.get_mut(at..at + band) {
                canvas.save_row(top, span, out);
            }
            if fade_bottom && let Some(out) = bottom_saved.get_mut(at..at + band) {
                canvas.save_row(bottom, span, out);
            }
        }

        let row_h = self.px(MENU_ROW);
        for k in 0..count {
            let index = first + k;
            let row = Rect {
                x: list.x,
                y: list.y + k as u32 * row_h,
                width: list.width,
                height: row_h,
            };
            self.paint_menu_row(canvas, text, picker, index, row);
        }

        for j in 0..fade {
            let at = j as usize * band;
            // Each band's keep is measured at its row's centre.
            let keep = |t: u32| {
                ((t as f32 + 0.5) / fade as f32 * 255.0)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            if fade_top && let Some(saved) = top_saved.get(at..at + band) {
                canvas.fade_row_toward(list.y + j, span, saved, keep(j));
            }
            if fade_bottom && let Some(saved) = bottom_saved.get(at..at + band) {
                canvas.fade_row_toward(
                    list.y + list.height - fade + j,
                    span,
                    saved,
                    keep(fade - 1 - j),
                );
            }
        }
        self.scratch = scratch;
    }

    fn paint_menu_row(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        picker: &UserPicker,
        index: usize,
        row: Rect,
    ) {
        let s = &self.style;
        let chosen = index == picker.chosen();
        let fill: Option<Color> = if chosen {
            Some(s.surface.mix(s.foreground, StateColors::SELECTED))
        } else if index == picker.cursor() {
            Some(s.surface.mix(s.foreground, StateColors::HOVER))
        } else {
            None
        };
        if let Some(fill) = fill {
            canvas.fill_rounded_gradient(row, self.px(ROW_RADIUS), fill, fill, 255);
        }
        let pad = self.px(MENU_ROW_PAD);
        let d = self.menu_avatar.diameter();
        let ax = row.x + pad;
        let ay = row.y + row.height.saturating_sub(d) / 2;
        let user = picker.users().get(index);
        match user {
            Some(user) => self.menu_avatar.paint(canvas, text, user.avatar(), ax, ay),
            None => self.paint_plus(canvas, d, PLUS_MENU, false, ax, ay),
        }
        let check = self.px(CHECK);
        let right = row.x + row.width.saturating_sub(pad);
        if chosen {
            let cx = right.saturating_sub(check);
            let cy = row.y + row.height.saturating_sub(check) / 2;
            draw_icon(
                canvas,
                AuthIcon::Check,
                cx as f32,
                cy as f32,
                check as f32,
                CHECK_STROKE * self.scale,
                s.accent,
                255,
            );
        }
        let left = ax + d + self.px(ROW_GAP);
        let room = self.menu_text_room(row.width, chosen);
        let (title, sub) = match user {
            Some(u) => (u.title(), u.line()),
            None => (OTHER_TITLE, ""),
        };
        let title_run = Run::new(self.px(TITLE_SIZE) as f32).with_face(Face::weight(TITLE_WEIGHT));
        let sub_run = self.sub_run();
        let (tl, sl) = (self.px(TITLE_LINE), self.px(SUB_LINE));
        let block = if sub.is_empty() { tl } else { tl + sl };
        let top = row.y + row.height.saturating_sub(block) / 2;
        let clip = Span {
            x: left,
            width: room,
        };
        let mut buf = [0u8; MAX_TEXT];
        let shown = match cut_run(text, title, title_run, room, &mut buf) {
            Cut::Fits => title,
            Cut::Blank => "",
            Cut::Shown(cut) => cut,
        };
        let baseline = i64::from(top) + text.metrics(title_run.em).baseline(tl);
        text.draw_run(
            canvas,
            None,
            shown,
            title_run,
            i64::from(left),
            baseline,
            s.foreground,
            clip,
        );
        if !sub.is_empty() {
            // Dim, unless the row's fill takes it under 4.5:1.
            let ink = match fill {
                Some(f) if s.dim().contrast_ratio(f) < 4.5 => s.foreground,
                _ => s.dim(),
            };
            let mut buf = [0u8; MAX_TEXT];
            let shown = match cut_run(text, sub, sub_run, room, &mut buf) {
                Cut::Fits => sub,
                Cut::Blank => "",
                Cut::Shown(cut) => cut,
            };
            let baseline = i64::from(top + tl) + text.metrics(sub_run.em).baseline(sl);
            text.draw_run(
                canvas,
                None,
                shown,
                sub_run,
                i64::from(left),
                baseline,
                ink,
                clip,
            );
        }
    }
}

impl UserPicker {
    /// Scales every user's picture for `painter`'s avatars (allocates;
    /// run when the list or the scale changes, never per frame).
    pub fn prepare_pictures(&mut self, painter: &UserPickerPainter) {
        for d in painter.avatar_diameters() {
            for user in self.users_mut() {
                user.avatar_mut().prepare(d);
            }
        }
    }

    /// Fits every login line to the narrowest room it draws in (the
    /// closed row's [`NAME_MAX`] or the chosen menu row's) as
    /// `text` draws it for `painter` ([`UserPicker::fit_login_lines`]):
    /// the paint then draws each as fixed here, and a list whose rows
    /// would draw alike falls back to the typed name. Allocates; run when
    /// the list, the look or the scale changes, never per frame.
    pub fn prepare_login_lines(&mut self, painter: &UserPickerPainter, text: &Text) {
        let run = painter.sub_run();
        self.fit_login_lines(painter.login_line_room(), |line| {
            text.measure_run(None, line, run)
        });
    }
}
