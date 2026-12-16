//! From modules' views to pixels, per output: measure, lay out, paint, and
//! say what changed. Pure (no Wayland), so every repaint rule is a unit
//! test.
//!
//! ## What is redrawn
//!
//! Each module has a **revision**, bumped when it reports a changed view
//! ([`crate::modules::Update::Changed`]). An output's [`Scene`] holds each
//! module's view as last asked, and the revision it is at; it asks a module
//! for a new view only when its revision moved, or when the output's scale
//! or width changed (everything is measured again then).
//!
//! The layout (each module's [`Span`]) is recomputed after that, and it has
//! a revision of its own, bumped only when a span actually moved: a clock
//! going from `3:07` to `3:08` keeps its width, so its span stays: the
//! numeric modules set their views' digits tabular
//! ([`crate::text::Digits::Tabular`]), which lays every digit out at the
//! font's widest digit's advance, whatever the font.
//!
//! A buffer's pixels are brought up to date from a [`Record`] of what they
//! show: all of it when the frame or the layout differs (a new size, a
//! module that grew), else only the modules whose revision differs. The
//! compositor is told the same way, against the record of what the surface
//! shows: the whole bar, or only the changed modules' spans. The two
//! records differ once there are two buffers: a buffer written two draws
//! ago has missed one draw's changes, and gets them now.

use crate::bar::{Edge, Margin};
use crate::density::{DENOMINATOR, Scale, scaled_length};
use crate::layout::{self, Section};
use crate::modules::{CustomDraw, Measure, OutputView, Placed, View};
use crate::outputs::{Frame, Size};
use crate::paint::{Canvas, Corners, Span};
use crate::text::{Run, Text};
use crate::theme::Theme;
use scootui::effects::{FillStyle, ShadowStyle};
use scootui::motion::Timing;
use scootui::paint::{Pad, Shadow, ShadowSpec};

pub mod shape;
#[cfg(test)]
mod tests;

pub use shape::{BarShape, Chrome};

/// A revision no module has: what a scene or record starts at.
const NEVER: u64 = u64::MAX;

/// How the bar draws modules: colors, text size and gaps, all logical.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub theme: Theme,
    /// The em, in logical pixels.
    pub font_size: u32,
    pub padding: u32,
    pub spacing: u32,
    /// The width of the line drawn between neighbouring modules in a
    /// section, logical pixels; 0 draws none.
    pub separator: u32,
    /// The bar's corner radius, in logical pixels; 0 is square.
    pub radius: u32,
    /// The popup's corner radius, in logical pixels; 0 is square. Unset it
    /// follows the bar's radius (the config defaults it there). Read only
    /// by the popup's paint, which the build without the `popup` feature
    /// has none of.
    pub popup_radius: u32,
    /// The background's alpha, 255 (opaque) down to 0.
    pub opacity: u8,
    /// The depth under the bar and its popups (`bar.shadow`): `none` is the
    /// default and costs nothing (no tables built, nothing painted).
    pub shadow: ShadowStyle,
    /// How the bar and popup fills are laid down (`bar.fill`): solid or a
    /// vertical gradient with the light at the top.
    pub fill: FillStyle,
    /// The popup entrance timing (`bar.motion` + duration + bounce):
    /// [`Timing::NONE`] (the default) opens instantly, exactly as before.
    pub timing: Timing,
    /// The bar's outline (`bar.shape`): one fill, a capsule per section, or
    /// one capsule. [`BarShape::Span`] (the default) paints as before.
    pub shape: BarShape,
    /// What each module carries around it (`bar.chrome`). [`Chrome::None`]
    /// (the default) paints as before.
    pub chrome: Chrome,
}

impl Style {
    /// Whether the buffer needs an alpha channel: a translucent
    /// background, rounded corners, a shadow (which bleeds past the bar's
    /// own rect), or capsules (transparent between and around them).
    /// Otherwise the bar is `XRGB8888`, as it was before any of these
    /// existed.
    pub fn translucent(&self) -> bool {
        self.opacity < u8::MAX
            || self.radius > 0
            || self.shadow != ShadowStyle::None
            || self.shape != BarShape::Span
    }

    /// How far in from each edge the surface is opaque, in logical pixels,
    /// for the opaque region: `Some(0)` all of it, `Some(n)` all but the
    /// corner squares of side `n`, `None` none (a translucent background
    /// or a shadow is blended by the compositor). One more than the radius:
    /// the corner's antialiased edge, at a fractional scale, can round half
    /// a device pixel past it. A shadowed bar is never opaque: its shadow
    /// reaches past the bar's own rect.
    pub fn opaque_inset(&self) -> Option<u32> {
        // Capsules leave the surface transparent between and around them.
        if self.shadow != ShadowStyle::None
            || self.opacity != u8::MAX
            || self.shape != BarShape::Span
        {
            return None;
        }
        Some(match self.radius {
            0 => 0,
            radius => radius.saturating_add(1),
        })
    }

    /// The bar fill's top and bottom colors over the background: the light
    /// at the top whatever the polarity, solid when `fill` is solid.
    pub fn fill_stops(&self) -> (scootui::color::Color, scootui::color::Color) {
        self.fill.stops(self.theme.background)
    }

    /// The shadow geometry for `edge`: `None` for `shadow = "none"`
    /// (nothing built or painted). A bottom bar mirrors a top bar's offset
    /// so its shadow falls upward onto the windows below the bar's
    /// opposite side: `soft`'s `(0, 4)` down becomes `(0, -4)` up, `glow`
    /// (zero offset) is the same either way.
    pub fn shadow_spec(&self, edge: Edge) -> Option<ShadowSpec> {
        let mut spec = self.shadow.spec()?;
        if edge == Edge::Bottom {
            spec.offset_y = -spec.offset_y;
        }
        Some(spec)
    }

    /// The shadow's full room around its shape, in logical pixels, for
    /// `edge`: what it reaches on every side before anything clips it (see
    /// [`Shadow::pad`]). With no margin the surface keeps only the
    /// window-facing side of this (see [`Style::shadow_room`]).
    pub fn shadow_full_pad(&self, edge: Edge) -> Pad {
        let Some(spec) = self.shadow_spec(edge) else {
            return Pad::ZERO;
        };
        Shadow::new(spec).pad()
    }

    /// Room the surface grows for the shadow where `margin` holds it, in
    /// logical pixels, for `edge`: the window-facing side always (that room
    /// overlaps windows, never the margin), and on each other side at most
    /// what the margin holds (`min(shadow side room, margin on that side)`).
    /// A bar with no margin keeps only the window-facing side; a floating
    /// bar grows into its margins so the soft shadow falls off naturally
    /// instead of clipping at the surface edge. The margin on the edge
    /// opposite the bar's does nothing (the protocol says so) and contributes
    /// no room. The exclusive zone stays the bar's height either way.
    pub fn shadow_room(&self, edge: Edge, margin: Margin) -> Pad {
        let full = self.shadow_full_pad(edge);
        if full.is_zero() {
            return Pad::ZERO;
        }
        match edge {
            Edge::Top => Pad {
                top: full.top.min(margin.top),
                right: full.right.min(margin.right),
                bottom: full.bottom,
                left: full.left.min(margin.left),
            },
            Edge::Bottom => Pad {
                top: full.top,
                right: full.right.min(margin.right),
                bottom: full.bottom.min(margin.bottom),
                left: full.left.min(margin.left),
            },
        }
    }

    /// The surface height for a bar `height` logical pixels high on `edge`
    /// where it holds `margin`: the bar plus the room the shadow grows into
    /// it (see [`Style::shadow_room`]). With no margin the surface keeps
    /// only the window-facing shadow room and the width never grows; the
    /// exclusive zone stays `height` either way.
    pub fn surface_height_in(&self, height: u32, edge: Edge, margin: Margin) -> u32 {
        let room = self.shadow_room(edge, margin);
        height.saturating_add(room.top).saturating_add(room.bottom)
    }

    /// The layer-shell margins to send for a bar holding `margin` on `edge`:
    /// each side (and the anchored edge) reduced by the shadow room grown
    /// into it, so the bar's own rect stays at exactly the same screen
    /// position. The window-facing room is new surface in the windows' area,
    /// never from the margin, so that side is untouched. With no margin the
    /// margins go over unchanged.
    pub fn surface_margins(&self, margin: Margin, edge: Edge) -> Margin {
        let room = self.shadow_room(edge, margin);
        match edge {
            Edge::Top => Margin {
                top: margin.top.saturating_sub(room.top),
                right: margin.right.saturating_sub(room.right),
                bottom: margin.bottom,
                left: margin.left.saturating_sub(room.left),
            },
            Edge::Bottom => Margin {
                top: margin.top,
                right: margin.right.saturating_sub(room.right),
                bottom: margin.bottom.saturating_sub(room.bottom),
                left: margin.left.saturating_sub(room.left),
            },
        }
    }

    /// The exclusive zone to send for `bar` on its edge: the bar's height
    /// plus the anchored-edge shadow room grown into the margin, so the
    /// reserved strip (the zone plus the sent anchored margin, which the
    /// compositor adds itself) is exactly height plus margin — windows start
    /// at the same place with and without a shadow. `-1` for a floating bar
    /// (`exclusive = false`), as before.
    pub fn exclusive_zone(&self, bar: &crate::bar::Bar) -> i32 {
        if !bar.exclusive {
            return -1;
        }
        let room = self.shadow_room(bar.edge, bar.margin);
        let anchored = match bar.edge {
            Edge::Top => room.top,
            Edge::Bottom => room.bottom,
        };
        i32::try_from(bar.height.saturating_add(anchored)).unwrap_or(i32::MAX)
    }
}

/// A logical length at `scale`, in device pixels.
/// 0 stays 0 (`scaled_length` makes every other length at least 1).
pub(crate) fn device(length: u32, scale: Scale) -> u32 {
    if length == 0 {
        return 0;
    }
    match scale {
        Scale::Integer(factor) => length.saturating_mul(factor.max(1)),
        Scale::Fractional(v120) => scaled_length(length, v120).unwrap_or(u32::MAX),
    }
}

/// Room a shadow spec needs around its shape, without building tables:
/// the same arithmetic [`Shadow::pad`] uses.
fn pad_of(spec: ShadowSpec) -> Pad {
    let (blur, ox, oy) = (
        i64::from(spec.blur),
        i64::from(spec.offset_x),
        i64::from(spec.offset_y),
    );
    let side = |value: i64| value.max(0) as u32;
    Pad {
        top: side(blur - oy),
        right: side(blur + ox),
        bottom: side(blur + oy),
        left: side(blur - ox),
    }
}

/// A shadow's logical spec at `scale`: the blur and offsets scale, the
/// strength does not. Mirrors `scootnotify`'s `Dev::shadow`.
fn dev_shadow(spec: ShadowSpec, scale: Scale) -> ShadowSpec {
    let offset =
        |logical: i32| i32::try_from(scale.to_device(i64::from(logical))).unwrap_or(logical);
    ShadowSpec {
        offset_x: offset(spec.offset_x),
        offset_y: offset(spec.offset_y),
        blur: device(spec.blur, scale),
        alpha: spec.alpha,
    }
}

/// The shadow's device room for `edge` at `scale` where the bar holds
/// `margin`: the window-facing room always, the sides and the anchored edge
/// cut to what the margin holds (see [`Style::shadow_room`]). Computed
/// arithmetically, so no tables are built on a repaint path. With no margin
/// it is exactly [`dev_room`].
fn dev_room(style: &Style, scale: Scale, edge: Edge, margin: Margin) -> Pad {
    let Some(logical) = style.shadow_spec(edge) else {
        return Pad::ZERO;
    };
    let full = pad_of(dev_shadow(logical, scale));
    if full.is_zero() {
        return Pad::ZERO;
    }
    // Device pixels: the room is compared in the pixels it is drawn in.
    let margin = Margin {
        top: device(margin.top, scale),
        right: device(margin.right, scale),
        bottom: device(margin.bottom, scale),
        left: device(margin.left, scale),
    };
    match edge {
        Edge::Top => Pad {
            top: full.top.min(margin.top),
            right: full.right.min(margin.right),
            bottom: full.bottom,
            left: full.left.min(margin.left),
        },
        Edge::Bottom => Pad {
            top: full.top,
            right: full.right.min(margin.right),
            bottom: full.bottom.min(margin.bottom),
            left: full.left.min(margin.left),
        },
    }
}

/// The em at `scale`, in device pixels.
pub(crate) fn em(font_size: u32, scale: Scale) -> f32 {
    let factor = match scale {
        Scale::Integer(factor) => factor.max(1) as f32,
        Scale::Fractional(v120) => v120.max(1) as f32 / DENOMINATOR as f32,
    };
    font_size as f32 * factor
}

/// A module an output shows, and the section it goes in there: outputs
/// place the one set of started modules differently (`crate::policy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Member {
    /// Index into the started modules.
    pub module: usize,
    pub section: Section,
    /// Logical pixels of room on each side of it, from the layout.
    pub margin: u32,
    /// Whether it is tinted under the pointer (`Placed::hoverable`).
    pub hover: bool,
    /// Whether the gap before it holds a separator's line: in a section
    /// whose list has no `"|"` mark, every gap but the first; in one with
    /// marks, only the gaps a mark stands in (see `crate::layout`).
    pub separator_before: bool,
}

/// The modules `layout` places, as members, in its order. A module that
/// did not start (unavailable) is skipped, as it takes no space; a
/// [`layout::SEPARATOR`] mark between two modules that do show puts the
/// line in the gap between them, however many unstarted modules stand in
/// between. No heap allocation beyond the returned list (cold path: a
/// settle, a reload).
pub fn members(layout: &layout::Layout, placed: &[Placed]) -> Vec<Member> {
    let mut members = Vec::new();
    for section in Section::ALL {
        let list = layout.section(section);
        let marked = layout.has_markers(section);
        let mut need = false;
        let mut first = true;
        for &id in list {
            if layout::is_separator(id) {
                need = true;
                continue;
            }
            let Some(module) = placed.iter().position(|p| p.id == id) else {
                continue;
            };
            members.push(Member {
                module,
                section,
                margin: layout.margin_of(id),
                hover: placed[module].hoverable(),
                separator_before: if marked { !first && need } else { !first },
            });
            need = false;
            first = false;
        }
    }
    members
}

/// What a scene's [`Shadow`](scootui::paint::Shadow) tables were prepared
/// for: the style, scale, the effective corner radius of each shape it
/// shadows (the bar, or each capsule; 0 for none), the edge and the grown
/// room. The tables depend on the radii, never on the shapes' widths. The
/// style is part of the key (`Soft` and `Glow` pad the same but paint
/// different offset/blur), not just whether a spec exists.
type ShadowCacheKey = (ShadowStyle, Scale, [u32; 3], Edge, Pad);

/// One output's modules as last measured and laid out. Everything here is
/// indexed by member (its place on this output), not by started module.
#[derive(Debug, Default)]
pub struct Scene {
    /// Each member's index into the started modules.
    modules: Vec<usize>,
    views: Vec<View>,
    /// The revision each view is at.
    revisions: Vec<u64>,
    /// Device pixels, padding included; 0 for an empty view.
    widths: Vec<u32>,
    /// Each member's margin, logical pixels (the layout's).
    margins: Vec<u32>,
    /// Each member's margin as last laid out, device pixels.
    margins_device: Vec<u32>,
    spans: Vec<Span>,
    /// The next layout, compared with `spans` before it replaces them.
    next: Vec<Span>,
    /// Which members are tinted under the pointer.
    hoverable: Vec<bool>,
    /// Whether the gap before each member holds a separator's line (see
    /// [`Member::separator_before`]). A module's own repaint never reaches
    /// a gap, so the lines are painted only with the whole bar.
    separators: Vec<bool>,
    /// The pointer's x on this output's bar, device pixels, while it is
    /// over it.
    pointer: Option<u32>,
    /// The member the pointer is over and tints, if any.
    hover: Option<usize>,
    sections: Vec<Section>,
    layout: u64,
    /// The scale, bar width, em and padding everything was measured at: a
    /// changed `font-size` or `padding` re-measures like a new scale or
    /// width does.
    measured: Option<(Scale, u32, u32, u32)>,
    /// The corners' coverage, rebuilt only when their radius changes.
    corners: Corners,
    /// The device shadow room the spans were last arranged with: a margin
    /// reload that changes the room re-arranges even when no width moved.
    room: Pad,
    /// The bar's anchored edge: the shadow falls window-ward from it
    /// (below a top bar, above a bottom bar). Set when the output settles;
    /// tests keep the default top.
    pub edge: Edge,
    /// The bar's layer-shell margins, in logical pixels: where the shadow
    /// grows its side and anchored-edge room. Set when the output settles
    /// (with [`Scene::edge`]); tests keep the default none, which paints
    /// exactly as before.
    pub margin: Margin,
    /// The bar's drop shadow tables (device pixels), if it has one. Built
    /// outside any repaint via [`Shadow::prepare`] and read every frame it
    /// is drawn; `None` for `shadow = "none"` (nothing built or painted).
    /// Rebuilt when the style, scale, radius or bar size changes, cached otherwise.
    shadow: Option<Shadow>,
    /// What `shadow` was prepared for: style, scale, bar size and corner radius.
    shadow_for: Option<ShadowCacheKey>,
    /// Each section's capsule under `bar.shape = "islands"` (`[left,
    /// center, right]`), or the one capsule at `[0]` under `"island"`:
    /// surface x, the bar's own rows; 0 wide where nothing shows, and all
    /// three 0 wide for a `span` bar.
    islands: [Span; 3],
    /// What the spans were last arranged for besides the widths, the bar
    /// and the room: the shape, the chrome, the spacing laid out and the
    /// ends' corner clearance (device pixels). Any of them moves the
    /// arrangement even when no width moved, so a reused scene never keeps
    /// spans laid out for another style.
    arranged: Option<(BarShape, Chrome, u32, u32)>,
}

impl Scene {
    /// A scene showing the first `sections.len()` started modules, each in
    /// its section, with every gap holding a separator (as a section list
    /// with no `"|"` mark does).
    #[cfg(test)]
    pub fn all(sections: &[Section]) -> Self {
        let members: Vec<Member> = sections
            .iter()
            .enumerate()
            .map(|(module, &section)| Member {
                module,
                section,
                margin: 0,
                hover: false,
                separator_before: module > 0 && sections[module - 1] == section,
            })
            .collect();
        Self::with_members(&members)
    }

    /// A scene showing the first `sections.len()` started modules, each in
    /// its section, with the members `hover` lists tinted under the pointer.
    #[cfg(test)]
    pub fn all_hoverable(sections: &[Section], hover: &[bool]) -> Self {
        let members: Vec<Member> = sections
            .iter()
            .zip(hover)
            .enumerate()
            .map(|(module, (&section, &hover))| Member {
                module,
                section,
                margin: 0,
                hover,
                separator_before: module > 0 && sections[module - 1] == section,
            })
            .collect();
        Self::with_members(&members)
    }

    /// A scene for `members`: its vectors are sized once, here.
    pub fn with_members(members: &[Member]) -> Self {
        let count = members.len();
        Self {
            modules: members.iter().map(|m| m.module).collect(),
            views: vec![View::default(); count],
            revisions: vec![NEVER; count],
            widths: vec![0; count],
            margins: members.iter().map(|m| m.margin).collect(),
            margins_device: vec![0; count],
            spans: vec![Span::default(); count],
            next: vec![Span::default(); count],
            hoverable: members.iter().map(|m| m.hover).collect(),
            separators: members.iter().map(|m| m.separator_before).collect(),
            pointer: None,
            hover: None,
            sections: members.iter().map(|m| m.section).collect(),
            layout: 0,
            measured: None,
            corners: Corners::NONE,
            room: Pad::ZERO,
            edge: Edge::Top,
            margin: Margin::default(),
            shadow: None,
            shadow_for: None,
            islands: [Span::default(); 3],
            arranged: None,
        }
    }

    /// Whether some module this scene shows changed since `shown` was
    /// drawn.
    pub fn stale(&self, placed: &[Placed], shown: &Record) -> bool {
        self.hover != shown.hover
            || self
                .modules
                .iter()
                .zip(&shown.revisions)
                .any(|(&module, &shown)| placed.get(module).is_some_and(|p| p.revision != shown))
    }

    /// The pointer is at `x` device pixels on this output's bar, or (`None`)
    /// not over it. The hovered member follows, and is drawn at the next
    /// draw ([`Scene::stale`] says so).
    pub fn set_pointer(&mut self, x: Option<u32>) {
        self.pointer = x;
        self.resolve_hover();
    }

    /// The member whose span holds device pixel `x` (an empty span holds
    /// none): where a press goes.
    pub fn member_at(&self, x: u32) -> Option<usize> {
        self.spans
            .iter()
            .position(|span| span.width > 0 && x >= span.x && x < span.end())
    }

    fn resolve_hover(&mut self) {
        self.hover = self
            .pointer
            .and_then(|x| self.member_at(x))
            .filter(|&member| self.hoverable.get(member).copied().unwrap_or(false));
    }

    /// Brings the views, widths and spans up to date for a bar `extent`
    /// device pixels big at `scale`. `extent` is the whole surface (the bar
    /// plus the shadow's room where the margin holds it); the bar's own rect
    /// is the surface less that room on every side, using [`Scene::edge`]
    /// and [`Scene::margin`]. Spans are in surface coordinates (offset by the
    /// bar's origin), so paint, damage and hit-testing all read them as
    /// before.
    pub fn update(
        &mut self,
        placed: &[Placed],
        output: &OutputView<'_>,
        text: Option<&Text>,
        style: &Style,
        scale: Scale,
        extent: Size,
    ) {
        let edge = self.edge;
        // The bar's own size inside the surface: the shadow owns the room
        // where the margin holds it (the window-facing strip always, the
        // sides and the anchored edge where there is a margin), the bar the rest.
        let room = dev_room(style, scale, edge, self.margin);
        let bar_width = extent
            .width
            .saturating_sub(room.left)
            .saturating_sub(room.right)
            .max(1);
        let bar_height = extent
            .height
            .saturating_sub(room.top)
            .saturating_sub(room.bottom)
            .max(1);
        let bar_size = Size {
            width: bar_width,
            height: bar_height,
        };
        // Corners cut back to what the bar holds, not the whole surface:
        // a shadowed bar's radius never reaches into its shadow.
        let radius = device(style.radius, scale)
            .min(bar_size.width / 2)
            .min(bar_size.height / 2);
        if radius != self.corners.radius() {
            self.corners = Corners::new(radius);
        }
        // The bar's shadow tables, before the layout: a `span` bar's one
        // shape is the bar itself. The capsules' are prepared after the
        // layout below, which sizes them.
        if style.shape == BarShape::Span {
            self.prepare_shadow(
                style,
                scale,
                room,
                radius,
                [
                    bar_size,
                    Size {
                        width: 0,
                        height: 0,
                    },
                    Size {
                        width: 0,
                        height: 0,
                    },
                ],
            );
        }
        let width = bar_size.width;
        let all = self.measured != Some((scale, width, style.font_size, style.padding));
        self.measured = Some((scale, width, style.font_size, style.padding));
        let em = em(style.font_size, scale);
        let padding = device(style.padding, scale).saturating_mul(2);
        let entries = self
            .modules
            .iter()
            .zip(&mut self.views)
            .zip(&mut self.revisions)
            .zip(&mut self.widths);
        let mut resized = all;
        for (((&module, view), revision), measured) in entries {
            let Some(placed) = placed.get(module) else {
                continue;
            };
            if !all && *revision == placed.revision {
                continue;
            }
            view.clear();
            placed.module.view(output, view);
            *revision = placed.revision;
            let width = match text {
                Some(text) if !view.is_empty() => {
                    let content = content_width(text, view, em);
                    // A module with a maximum width (the window title's
                    // `max-width`) never measures past it, so it yields
                    // the bar to the other modules; longer text is cut to
                    // the span, which the module draws (an ellipsis).
                    let capped = match placed.module.max_width() {
                        Some(max) => content.min(device(max, scale)),
                        None => content,
                    };
                    let natural = capped.saturating_add(padding).max(1);
                    natural.saturating_add(placed.module.span_extra(&Measure {
                        output: *output,
                        view,
                        text,
                        em,
                        scale,
                        height: bar_size.height,
                    }))
                }
                // An icon-only module (the tray: its view holds no text,
                // its icons are drawn by `custom_draw` and sized by
                // `span_extra`) still takes room for its icons. Empty in
                // every other way is still no space: `span_extra` is 0
                // with nothing shown.
                Some(text) => {
                    let extra = placed.module.span_extra(&Measure {
                        output: *output,
                        view,
                        text,
                        em,
                        scale,
                        height: bar_size.height,
                    });
                    if extra == 0 {
                        0
                    } else {
                        padding.saturating_add(extra).max(1)
                    }
                }
                _ => 0,
            };
            resized |= width != *measured;
            *measured = width;
        }
        // The layout is recomputed only when a width, the bar, or the grown
        // room changed (a margin reload moves the bar's origin inside a new
        // surface even when every module measures the same).
        let spacing = device(
            shape::spacing(style.spacing, style.separator, style.chrome),
            scale,
        );
        // Clear the corners: the first module's padding starts at the
        // radius (its pill, which reaches half a padding out, stays past
        // it), so nothing is drawn in a corner square.
        let clear = radius.saturating_sub(padding / 4);
        let arranged = Some((style.shape, style.chrome, spacing, clear));
        if !resized && room == self.room && arranged == self.arranged && !self.spans.is_empty() {
            // The layout stands, but the capsules' shadow tables still
            // follow the style (a soft-to-glow or radius change on a reused
            // scene): checking the key builds nothing when it holds.
            if style.shape != BarShape::Span {
                let islands = self.islands.map(|island| Size {
                    width: island.width,
                    height: bar_size.height,
                });
                self.prepare_shadow(style, scale, room, radius, islands);
            }
            return;
        }
        self.arranged = arranged;
        for (device_margin, &margin) in self.margins_device.iter_mut().zip(&self.margins) {
            *device_margin = device(margin, scale);
        }
        // A `span` bar clears its two ends; capsules start at the bar's
        // ends and pad their own (each capsule has its own corners).
        let mut islands = [Span::default(); 3];
        match style.shape {
            BarShape::Span => layout::arrange(
                &self.sections,
                &self.widths,
                &self.margins_device,
                spacing,
                clear,
                width,
                &mut self.next,
            ),
            BarShape::Islands => {
                islands = layout::arrange_padded(
                    &self.sections,
                    &self.widths,
                    &self.margins_device,
                    spacing,
                    0,
                    clear,
                    width,
                    &mut self.next,
                );
            }
            BarShape::Island => {
                islands[0] = layout::arrange_island(
                    &self.sections,
                    &self.widths,
                    &self.margins_device,
                    spacing,
                    clear,
                    device(shape::SECTION_GAP, scale),
                    width,
                    &mut self.next,
                );
            }
        }
        // Spans are arranged bar-local; the surface reads them offset by the
        // bar's origin, so paint, damage and hit-testing all stay in surface
        // coordinates. With no margin the origin is 0 and this is a no-op.
        if room.left > 0 {
            for span in self.next.iter_mut().chain(&mut islands) {
                span.x = span.x.saturating_add(room.left);
            }
        }
        self.room = room;
        if style.shape != BarShape::Span {
            let size = |island: Span| Size {
                width: island.width,
                height: bar_size.height,
            };
            self.prepare_shadow(style, scale, room, radius, islands.map(size));
        }
        if self.next != self.spans || islands != self.islands {
            self.islands = islands;
            std::mem::swap(&mut self.next, &mut self.spans);
            self.layout = self.layout.wrapping_add(1);
            // What is under the pointer moved with the layout.
            self.resolve_hover();
        }
    }

    /// Each module's span, in the order the modules were placed: the hit
    /// test routes a pointer press by it.
    pub fn spans(&self) -> &[Span] {
        &self.spans
    }

    /// The capsules as last laid out (see [`Scene::islands`]): surface x,
    /// device pixels; 0 wide where none is drawn. All 0 wide for a `span`
    /// bar. The input region follows them.
    pub fn islands(&self) -> &[Span; 3] {
        &self.islands
    }

    /// The capsule `span` lies in, if any.
    fn island_of(&self, span: Span) -> Option<Span> {
        self.islands
            .iter()
            .copied()
            .find(|island| island.width > 0 && span.x >= island.x && span.end() <= island.end())
    }

    /// Whether a capsule bar's changed modules can be repainted as slices
    /// of their capsules (see [`paint`]): no state-ladder edges (a slice
    /// would erase the hairline and the lit row), and every changed module
    /// inside a capsule. A slice clears its columns and paints the shadows,
    /// the capsule's fill (gradient included) and the module there, exactly
    /// as the whole paint does, corners and narrow capsules included.
    fn slices_hold(&self, style: &Style, record: &Record) -> bool {
        style.theme.state.is_none()
            && (0..self.views.len()).all(|index| {
                let span = self.spans[index];
                !record.differs(self, index) || span.width == 0 || self.island_of(span).is_some()
            })
    }

    /// Prepares the shadow tables for `shapes` (each 0 wide for none),
    /// each rounded by `radius` cut back to what it holds, when that set
    /// of radii, the style, scale, edge or grown room changed: no
    /// allocation once warm (a capsule growing with its content keeps its
    /// radius, so its tables). `shadow = "none"` builds nothing.
    fn prepare_shadow(
        &mut self,
        style: &Style,
        scale: Scale,
        room: Pad,
        radius: u32,
        shapes: [Size; 3],
    ) {
        let edge = self.edge;
        // The distinct radii, sorted, zeros (no shape) first: which capsule
        // has which radius, and which shows nothing, builds no table.
        let mut radii = shapes.map(|shape| {
            if shape.width == 0 || shape.height == 0 {
                0
            } else {
                scootui::region::effective_radius(radius, shape.width, shape.height)
            }
        });
        radii.sort_unstable();
        if radii[1] == radii[2] {
            radii[2] = 0;
        }
        if radii[0] == radii[1] {
            radii[1] = 0;
        }
        radii.sort_unstable();
        let key = style
            .shadow_spec(edge)
            .map(|_| (style.shadow, scale, radii, edge, room));
        if key == self.shadow_for {
            return;
        }
        self.shadow_for = key;
        self.shadow = style.shadow_spec(edge).map(|logical| {
            let mut shadow = Shadow::new(dev_shadow(logical, scale));
            shadow.prepare(
                radius,
                shapes
                    .into_iter()
                    .filter(|shape| shape.width > 0 && shape.height > 0)
                    .map(|shape| (shape.width, shape.height)),
            );
            shadow
        });
    }

    /// Each module's view as last asked.
    #[cfg(test)]
    pub fn views(&self) -> &[View] {
        &self.views
    }

    /// The section started module `module` is in on this output, if it
    /// shows it.
    pub fn section_of(&self, module: usize) -> Option<Section> {
        let member = self.modules.iter().position(|&m| m == module)?;
        self.sections.get(member).copied()
    }

    /// The started module that member `index` is, for the click routing.
    pub fn module(&self, index: usize) -> Option<usize> {
        self.modules.get(index).copied()
    }

    /// One member's view as last asked, for the click routing.
    pub fn view(&self, index: usize) -> Option<&View> {
        self.views.get(index)
    }
}

/// What a buffer, or the surface, shows: the frame and layout it was drawn
/// at, and each module's revision in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    at: Option<(Frame, u64)>,
    revisions: Vec<u64>,
    /// The member drawn tinted under the pointer.
    hover: Option<usize>,
}

impl Record {
    /// A record of nothing drawn, for `count` modules.
    pub fn new(count: usize) -> Self {
        Self {
            at: None,
            revisions: vec![NEVER; count],
            hover: None,
        }
    }

    /// Forgets what is shown: the next draw is whole.
    pub fn reset(&mut self) {
        self.at = None;
        self.revisions.fill(NEVER);
        self.hover = None;
    }

    /// Makes this record say what `scene` shows at `frame`.
    fn set(&mut self, scene: &Scene, frame: Frame) {
        self.at = Some((frame, scene.layout));
        self.revisions.copy_from_slice(&scene.revisions);
        self.hover = scene.hover;
    }

    /// Whether member `index` must be painted again: its view changed, or
    /// it entered or left the pointer since this record's pixels were drawn.
    fn differs(&self, scene: &Scene, index: usize) -> bool {
        scene.revisions.get(index) != self.revisions.get(index)
            || (scene.hover == Some(index)) != (self.hover == Some(index))
    }
}

/// Paints `scene` at `frame` into `canvas`, whose pixels `record` says it
/// shows, and updates `record`. Only what differs is painted. The shadow
/// falls window-ward from [`Scene::edge`] (below a top bar, above a bottom
/// bar), the input region covers the bar's own rect and never the shadow,
/// and the exclusive zone stays the bar's height either way.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    canvas: &mut Canvas<'_>,
    record: &mut Record,
    scene: &Scene,
    placed: &[Placed],
    text: Option<&mut Text>,
    style: &Style,
    frame: Frame,
    output: &OutputView<'_>,
) {
    let edge = scene.edge;
    // The bar's own rect inside the surface (device pixels): the shadow
    // owns the room where the margin holds it, the bar the rest.
    let room = dev_room(style, frame.scale, edge, scene.margin);
    let bar_y = room.top.min(canvas.height());
    let bar_h = canvas
        .height()
        .saturating_sub(room.top)
        .saturating_sub(room.bottom)
        .max(1);
    let bar_rect = scootui::region::Rect {
        x: room.left.min(canvas.width()),
        y: bar_y,
        width: canvas
            .width()
            .saturating_sub(room.left)
            .saturating_sub(room.right),
        height: bar_h,
    };
    let radius = device(style.radius, frame.scale)
        .min(bar_rect.width / 2)
        .min(bar_rect.height / 2);
    let capsules = style.shape != BarShape::Span;
    // A gradient `span` bar repaints whole on any module change: a partial
    // span's rounded slice would need outer-only corners, so the whole fill
    // goes instead (still no allocation, just more pixels on clock ticks).
    // A capsule's slice redraws its columns exactly (see below), so only
    // what a slice cannot redraw takes the whole paint there: the state
    // ladder's edges, or a module outside every capsule.
    let any_differs = (0..scene.views.len()).any(|i| record.differs(scene, i));
    let mut whole = record.at != Some((frame, scene.layout));
    let slices = if capsules {
        scene.slices_hold(style, record)
    } else {
        style.fill == FillStyle::Solid
    };
    if !whole && any_differs && !slices {
        whole = true;
    }
    let (top_fill, bottom_fill) = style.fill_stops();
    if whole {
        // A shadowed, rounded or capsule bar needs an alpha channel: clear
        // to transparent first, so the corners and the shadow's falloff
        // blend correctly. A square opaque bar overwrites every pixel below.
        if style.shadow != ShadowStyle::None || style.translucent() {
            canvas.clear();
        }
        let tint = shape::shadow_tint(style.shadow, &style.theme);
        if capsules {
            // Every shadow first, then every fill: a capsule's shadow never
            // falls over its neighbour's fill.
            let rects = scene.islands.map(|island| island_rect(island, bar_rect));
            if let Some(shadow) = scene.shadow.as_ref() {
                for rect in rects.iter().filter(|rect| rect.width > 0) {
                    shadow.paint(canvas, *rect, radius, tint);
                }
            }
            for rect in rects.iter().filter(|rect| rect.width > 0) {
                canvas.fill_rounded_gradient(*rect, radius, top_fill, bottom_fill, style.opacity);
                shape::paint_ladder_edges(
                    canvas,
                    &style.theme,
                    *rect,
                    radius,
                    device(1, frame.scale),
                );
            }
        } else {
            if let Some(shadow) = scene.shadow.as_ref() {
                shadow.paint(canvas, bar_rect, radius, tint);
            }
            // `fill_rounded_gradient` with equal stops is the solid fill.
            canvas.fill_rounded_gradient(bar_rect, radius, top_fill, bottom_fill, style.opacity);
        }
        let mut bar_view = canvas.window(bar_y, bar_h);
        separators(&mut bar_view, scene, style, frame.scale);
    }
    let Some(text) = text else {
        // No font: no module has any width, so nothing but the background.
        record.set(scene, frame);
        return;
    };
    let em = em(style.font_size, frame.scale);
    let padding = device(style.padding, frame.scale);
    // Text centers in the bar, not the whole surface: a shadowed bar's
    // shadow never moves its modules. `baseline()` returns the row within
    // a `bar_h`-tall surface; module draws go into the bar view (whose
    // y=0 is the bar's top), so they use that bar-local baseline.
    let metrics = text.metrics(em);
    let baseline_bar = metrics.baseline(bar_h);
    // The chips' rows and corners, and their tints at rest and under the
    // pointer: one computation a paint, nothing per module.
    let chips = (style.chrome == Chrome::Chips).then(|| {
        let line = (metrics.ascent - metrics.descent).ceil().max(0.0) as u32;
        let rows = shape::chip_rows(bar_h, line, frame.scale);
        let ladder = shape::ladder(&style.theme);
        let corner = scootui::surface::inner_radius(radius, rows.0);
        (rows, corner, ladder.hover, ladder.selected)
    });
    for (index, view) in scene.views.iter().enumerate() {
        let span = scene.spans[index];
        if !whole && !record.differs(scene, index) {
            continue;
        }
        if !whole {
            if capsules {
                // The capsule's slice, as the whole paint makes those
                // pixels: cleared, every capsule's shadow, then the
                // capsule's fill, all cut to the module's columns in the
                // bar's rows (the shadow outside them is untouched by any
                // module). Corner pixels blend over their shadow again.
                if let Some(island) = scene.island_of(span) {
                    let clip = scootui::region::Rect {
                        x: span.x,
                        y: bar_y,
                        width: span.width,
                        height: bar_h,
                    };
                    canvas.window(bar_y, bar_h).fill_shaped(
                        span,
                        style.theme.background,
                        0,
                        &Corners::NONE,
                    );
                    if let Some(shadow) = scene.shadow.as_ref() {
                        let tint = shape::shadow_tint(style.shadow, &style.theme);
                        for other in scene.islands.iter().filter(|other| other.width > 0) {
                            shadow.paint_within(
                                canvas,
                                island_rect(*other, bar_rect),
                                radius,
                                tint,
                                clip,
                            );
                        }
                    }
                    canvas.fill_rounded_gradient_within(
                        island_rect(island, bar_rect),
                        radius,
                        top_fill,
                        bottom_fill,
                        style.opacity,
                        span,
                    );
                }
            } else if scene.shadow.is_some() {
                // Solid-only partial under a shadow: the bar is not the
                // whole surface (the shadow's room sits beside or below
                // it, and only a shadow makes that room), so its corners
                // are not the surface's. Redraw the module's columns the
                // whole paint's way, as a capsule's slice does with the bar
                // as its one capsule: cleared, the shadow, then the rounded
                // fill, all cut to the columns.
                let clip = scootui::region::Rect {
                    x: span.x,
                    y: bar_y,
                    width: span.width,
                    height: bar_h,
                };
                canvas.window(bar_y, bar_h).fill_shaped(
                    span,
                    style.theme.background,
                    0,
                    &Corners::NONE,
                );
                if let Some(shadow) = scene.shadow.as_ref() {
                    let tint = shape::shadow_tint(style.shadow, &style.theme);
                    shadow.paint_within(canvas, bar_rect, radius, tint, clip);
                }
                canvas.fill_rounded_gradient_within(
                    bar_rect,
                    radius,
                    top_fill,
                    bottom_fill,
                    style.opacity,
                    span,
                );
            } else {
                // Solid-only partial: the module's own background slice of
                // the bar, rounded like the whole bar (which is the whole
                // surface here). Gradient bars never reach here (they
                // force `whole` above).
                let mut bar_view = canvas.window(bar_y, bar_h);
                bar_view.fill_shaped(span, style.theme.background, style.opacity, &scene.corners);
            }
        }
        if span.width == 0 {
            continue;
        }
        // Modules draw into the bar's own rect only, never the shadow.
        let mut bar_view = canvas.window(bar_y, bar_h);
        let hovered = scene.hover == Some(index);
        if let Some((rows, corner, rest, lit)) = chips {
            shape::paint_chip(
                &mut bar_view,
                span,
                rows,
                corner,
                if hovered { lit } else { rest },
            );
        }
        let mut custom = false;
        if let Some(placed) = scene.modules.get(index).and_then(|&m| placed.get(m)) {
            custom = placed.module.custom_draw(&mut CustomDraw {
                output: *output,
                view,
                canvas: &mut bar_view,
                text: &mut *text,
                span,
                em,
                baseline: baseline_bar,
                padding,
                hovered,
                scale: frame.scale,
                theme: &style.theme,
            });
        }
        if !custom {
            let color = if hovered {
                style.theme.hover
            } else {
                style.theme.class(view.class())
            };
            let mut x = i64::from(span.x) + i64::from(padding);
            if let Some(art) = view.art() {
                text.draw_art(&mut bar_view, art, em, x, color, span);
                x += i64::from(art_extent(text, view, em));
            }
            text.draw_run(
                &mut bar_view,
                view.icon(),
                view.text(),
                run(view, em),
                x,
                baseline_bar,
                color,
                span,
            );
        }
    }
    record.set(scene, frame);
}

/// A capsule's rect: its columns, the bar's own rows. 0 wide for none.
fn island_rect(island: Span, bar: scootui::region::Rect) -> scootui::region::Rect {
    scootui::region::Rect {
        x: island.x,
        y: bar.y,
        width: island.width,
        height: bar.height,
    }
}

/// What a path or image icon takes before the text: its square, and the
/// gap after it when text follows; 0 for a view with none.
pub(crate) fn art_extent(text: &Text, view: &View, em: f32) -> u32 {
    // An icon past `icon::MAX_SIDE` is not drawn, so it takes no room
    // either (a blank gap of that size would be worse than none).
    if view.art().is_none() || Text::art_side(em) > crate::icon::MAX_SIDE {
        return 0;
    }
    let gap = if view.text().is_empty() {
        0
    } else {
        text.art_gap(em)
    };
    Text::art_side(em).saturating_add(gap)
}

/// A view's width in device pixels, padding not included: the icon (a
/// glyph, or a path or image square), a gap, then the text.
fn content_width(text: &Text, view: &View, em: f32) -> u32 {
    text.measure_run(view.icon(), view.text(), run(view, em))
        .saturating_add(art_extent(text, view, em))
}

/// How a plain-text view is set at `em`: its own digits, measured and
/// drawn alike.
fn run(view: &View, em: f32) -> Run {
    Run::new(em).with_digits(view.digits())
}

/// The lines between neighbouring modules in a section: `dim` and
/// `style.separator` wide, or with `chrome = "separators"` the state
/// ladder's hairline, at least 1 px (see [`shape::separator_line`]). One
/// is centered in each gap that asks for one (every gap in a section whose
/// list has no `"|"` mark; only the marked gaps in one with any), and in
/// one `island` with `chrome = "separators"` also between the sections,
/// which sit side by side there;
/// cut back to the gap, so a line never touches a module's span, which the
/// module's own repaint would overwrite; from a quarter of the bar's height
/// down to three quarters. A mark beside a module that shows nothing still
/// counts: the line goes between the modules around it that do. Painted
/// only with the whole bar: no module's repaint reaches a gap.
fn separators(canvas: &mut Canvas<'_>, scene: &Scene, style: &Style, scale: Scale) {
    let (line, tint) = shape::separator_line(style.separator, style.chrome, &style.theme);
    let width = device(line, scale);
    if width == 0 {
        return;
    }
    // Between two sections only in one island, and only for the chrome's
    // hairlines: `bar.separator`'s own lines keep their rule (never between
    // sections), and the sections' 12 px gap groups them without a line.
    let one_island = style.shape == BarShape::Island && style.chrome == Chrome::Separators;
    let height = canvas.height();
    let (top, bottom) = (height / 4, height - height / 4);
    let mut previous: Option<(Section, u32)> = None;
    let mut marked = false;
    for ((&span, &section), &before) in scene
        .spans
        .iter()
        .zip(&scene.sections)
        .zip(&scene.separators)
    {
        if span.width == 0 {
            marked |= before;
            continue;
        }
        marked |= before;
        if let Some((was, end)) = previous {
            let gap = span.x.saturating_sub(end);
            let wanted = if was == section { marked } else { one_island };
            if gap > 0 && wanted {
                let line = width.min(gap);
                let x = end + (gap - line) / 2;
                shape::paint_line(canvas, Span { x, width: line }, top, bottom, tint);
            }
        }
        previous = Some((section, span.end()));
        marked = false;
    }
}

/// The spans to damage on a surface showing `shown` so it shows `scene` at
/// `frame`, into `damage` (cleared first); `true` for the whole surface.
/// Updates `shown` to match.
pub fn damage(shown: &mut Record, scene: &Scene, frame: Frame, damage: &mut Vec<Span>) -> bool {
    damage.clear();
    let whole = shown.at != Some((frame, scene.layout));
    if !whole {
        for (index, &span) in scene.spans.iter().enumerate() {
            if shown.differs(scene, index) && span.width > 0 {
                damage.push(span);
            }
        }
    }
    shown.set(scene, frame);
    whole
}
