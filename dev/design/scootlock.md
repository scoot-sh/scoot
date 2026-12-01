# scootlock: visual spec

2026-12-01. What scootlock, scoot's own `ext-session-lock-v1` client, draws: geometry,
tokens, type, every field state's text, the multi-output rule and the bake. The
research and the contested decisions behind it are in the UX brief,
[`dev/research/input-components-2026-12/ux-brief.md`](../research/input-components-2026-12/ux-brief.md)
(directions A, B and C in its §2, the decisions in §3, the strings in §4, the motion in §5).
This file is what the Rust implementation builds from; where it refines the brief it
says so. The lab mock is `lab/src/scene/lock/` (`layout.ts` holds every number below and
is pinned by `lab/tests/lock.test.ts`); `lab.setLock({...})` draws each state. Until the
crate lands the lab lists the design as `gap:scootlock` and native mode shows the
swaylock-effects lock that ships.

The password field and its states are the shared scootui auth field (owned by the input
components work, `lab/src/scene/auth/` in the lab). scootlock places it; it does not
restyle it. The lock's own `LockField.vue` takes the same props so it can be swapped.

## Chosen layout: editorial (direction C), hero (B) as its fallback

Four layouts were mocked at 1920x1080 in afterglow and linen (screenshots listed in the
PR): **editorial** (C), **hero** (B), **card** (A) and **column** (the lock as one
full-height column of the strip). Editorial is the default.

Why editorial:

- **The wallpaper stays the hero.** The text column sits in the third opposite the
  wallpaper's subject, so the subject (afterglow's sun, linen's house) stays vivid under
  a scrim of 0.25 (dark) / 0.10 (light), while the text side gets 0.55 / 0.30. Hero and
  card dim the whole picture to the text's alpha; column covers a third of it with a
  near-opaque panel. Side by side, editorial is the only one where the lock still looks
  like *this look's* desktop.
- **It is scoot's own.** One left edge from the date to the message row, like the strip's
  columns, composed against the same `composition` the wallpapers are composed for. macOS,
  GNOME, Windows, hyprlock and Omarchy all center; nobody composes the lock for the
  picture.
- **Mac users still find what they expect** (a big clock first, an obvious field, a shake
  on failure); Hyprland and Omarchy users get a composed screen instead of a set of
  widgets.
- **It costs what hero costs**: one gradient scrim instead of a flat one in the same bake
  pass, and per interaction only the field's rect.

Card (A) reads as a nice GDM and adds the only filled panel; column is distinctive but
heavy and hides a third of the wallpaper. Both stay in the lab for comparison only.

## Coordinates

Logical px, origin top left. `W`, `H`: the output's logical size. Every element is placed
from the numbers here, rounded to whole px; the output's scale factor only changes the
buffer.

### Shared sizes

| Element | Size |
|---|---|
| Clock | `clock_px = clamp(round(H × 0.15 / 8) × 8, 72, 200)`: 160 at 1080, 120 at 800, 200 from 1334 up. Line box = `clock_px` |
| Kicker (editorial date) | 13 px, line 16 |
| Date (centered layouts) | `round(clock_px × 0.14)` px (22 at 1080, 17 at 800), line `round(size × 1.3)`, 8 px under the clock's line box |
| Avatar | editorial 40; centered 64 (56 when `H` < 900); initial at `round(avatar × 0.44)` |
| Name | 20 px, line 24; 12 px from the avatar |
| Field | 360 x 48, radius 24 (a capsule); 320 x 44, radius 22 when `H` < 900 |
| Message row | 14 px, line 20; 12 px under the field; always reserved, so the field never moves |
| Mask dots | 8 px circles on a 14 px step; caret 2 px wide, `round(field_h × 0.42)` tall, 5 px after the last dot |
| Field padding | 18 px each side; trailing slot glyphs 16 px with 8 px gaps |

### Editorial (default)

The text side is the side opposite the subject: `left` unless the subject is on the left.

- `x = min(240, round(W × 0.08 / 8) × 8)` from the text side's edge (152 at 1920, 104 at
  1280, 208 at 2560). On the right side every element is mirrored: right-aligned to
  `W − x`.
- Kicker top `round(H × 0.46)`; clock top = kicker top + 16 + `round(clock_px × 0.12)`;
  user row top = clock top + `clock_px` + `round(clock_px × 0.4)`; field top = user row
  top + 40 + 24; message top = field bottom + 12.
- User row: the 40 px avatar at `x`, the name 12 px after it, vertically centered on the
  avatar.
- The dots and placeholder sit at the field's start (one edge for the whole column; the
  brief centers them, which breaks the edge in this layout). Centered layouts center them.

| | 1920x1080 | 1280x800 | 2560x1440 |
|---|---|---|---|
| kicker (x, y) | 152, 497 | 104, 368 | 208, 662 |
| clock (x, y, size) | 152, 532, 160 | 104, 398, 120 | 208, 702, 200 |
| avatar (x, y, size) | 152, 756, 40 | 104, 566, 40 | 208, 982, 40 |
| name (x, y) | 204, 764 | 156, 574 | 260, 990 |
| field (x, y, w x h) | 152, 820, 360 x 48 | 104, 630, 320 x 44 | 208, 1046, 360 x 48 |
| message (x, y) | 152, 880 | 104, 686 | 208, 1106 |
| solver column (x, y, w x h) | 152, 497, 448 x 403 | 104, 368, 336 x 338 | 208, 662, 560 x 464 |

The solver column is the text's bounding box: `max(field_w, clock ink width)` wide (the
clock's ink width is measured from the face natively; the lab estimates 0.62 em a digit,
0.32 em the colon).

### Hero (fallback)

Used when the editorial layout does not fit: the output is narrower than 1.25:1 (portrait,
square), or the subject is centered, or `text-scale` > 1.5 once that setting exists.
Centered on `W / 2`: clock top `round(H × 0.26)`, the date under it, the user stack
(avatar, name, field, message) from `round(H × 0.6)`. At 1080: clock 960, 281; date
y 449; avatar 928, 648; name y 724; field 780, 764; message y 824.

### Card and column (comparison only)

Card: clock top `round(H × 0.16)`; a 440-wide panel (400 under 900 px) at
`round(H × 0.46)`, 32 px padding, the look's radius, holding the user stack. Column: a
panel of `max(440, W / 3)` x `H − 24` at y 12, the look's radius, the clock at
`round(H × 0.2)`, the user stack 48 px above its foot.

## Where the subject is

scootlock decides the text side once at lock time, in this order:

1. `[apps.scootlock] text-side = "left" | "right" | "center"` in the look (a new look
   key; `center` means hero).
2. The look's own scene: when the output shows the look's own wallpaper, its
   `wallpaper.scene.json` `composition` (`right` when absent): text opposite it, hero
   for `center`.
3. Anything else (a photo set with `scootbg set`, `--from-image` before it writes a
   composition, a plain color): text on the left.

For the shipped looks this gives: afterglow, linen, hearth, matte-ink, graphite on the
left; frostline and sumi on the right; nocturne hero. (The brief also sends graphite to
hero for having no subject; the scene schema has no "none", graphite's scene reads as
`right`, and its open dot grid carries the editorial column well, so it stays editorial.
`text-side = "center"` in graphite's look is the switch if review disagrees.)

## Colors

All from the look's resolved palette (`lab/src/tokens/resolve.ts` names; the shell
fragment the other shell apps read), resolved once per look load.

| Element | Token |
|---|---|
| Backdrop | scootbg's blurred picture for the output; `background` flat when there is none |
| Scrim | `background` at the alphas below |
| Clock digits | `foreground` |
| Clock colon | `foreground` at 70 %, mixed once over the scrimmed backdrop's average under it |
| Kicker | `foreground` at 80 % (mixed the same way) |
| Date, name, message row | `foreground` |
| Glow | `accent` at 10 % (dark looks) / 6 % (light) |
| Avatar disc / initial | `accent` / `accent-fg`; a 1 px ring of `foreground` at 26/255 |
| Field fill | `lift(surface, foreground)` (surface + half the hover step, 10/255) at 204/255 (`FROSTED.tint`); at rest 40 % of that |
| Field hairline | `foreground` at 26/255 (`HAIRLINE`) |
| Lit top edge (dark looks only) | white at 15/255 (`HIGHLIGHT`) |
| Contact shadow | y 2, blur 8, black 25 % (dark) / `foreground` 8 % (light) |
| Dots | `foreground` |
| Placeholder, layout chip | `dim` |
| Caret, active ring, spinner | `accent` |
| Ring halo | `background` at 60 %, 1 px outside the ring |
| Ring glow | `accent` at 35 %, 6 px |
| Checking ring | `dim` |
| Failure ring and "!" | `urgent` |
| Caps glyph ⇪ | `foreground` |

Message text is always `foreground`: `accent` and `urgent` fail contrast on the scrimmed
backdrop (the brief's §0 measurement). Colored marks only sit on the field's fill.

### Scrim

Text side → subject side, as a horizontal gradient for editorial and flat for the others:

| Layout | Dark looks | Light looks |
|---|---|---|
| editorial | 0.55 → 0.25 | 0.30 → 0.10 |
| hero | 0.55 flat | 0.30 flat |
| card | 0.45 flat | 0.20 flat |
| column | 0.30 flat | 0.12 flat |

Editorial's gradient, as a fraction of `W` from the text side: the text alpha to 0.38,
60 % of the way to the subject alpha at 0.55, the subject alpha from 0.72.

**Solver**, once at bake: take the blurred picture's pixels under the solver column (the
small image, not the scaled one: a few thousand pixels), and raise the text-side alpha in
0.05 steps until `foreground` reaches 4.5:1 over every one of them, capped at 0.8. The
subject side rises by the same amount (never above the text side). Measured in the lab
(the same small picture, `lab/src/scene/lock/sample.ts`): every shipped look keeps its
base alpha over its own wallpaper; linen over the lab's test photos rises to 0.40 (dark),
0.50 (bright) and 0.55 (busy).

## Type

The look's UI face (Inter in the shipped looks). Weights scootui has today are Regular and
Bold; the light weights below need static files (`gap:font-weights`), and draw Regular
and Bold until they ship.

| Element | Face, weight | Tracking | Figures |
|---|---|---|---|
| Clock | `fonts.display` (new key, default "Inter Display", fallback `fonts.ui`), 300 on dark looks, 400 on light | −0.02 em (`draw_tracked`) | tabular (`Digits::Tabular`) |
| Colon | the same, placed by hand: raised 0.05 em so its center sits on the digits' center, 0.04 em tighter each side | | |
| Kicker | `fonts.ui` 600, capitals ("TUESDAY, DECEMBER 1") | +0.08 em | |
| Date | 500 | 0 | |
| Name | 600 | 0 | |
| Initial | 600 | 0 | |
| Placeholder, rest hint, busy text | 400 | 0 | |
| Caps line, failure, lockout | 500 | 0 | |
| Layout chip | 600, 11 px, capitals | +0.06 em | |

Time format follows `LC_TIME`: `14:07` in 24 h locales; `2:07` in 12 h ones, with no
AM/PM in the clock. Date: the locale's long form without year ("Tuesday, December 1").

## States

The field's states and props are the shared auth field's: `state` (`idle`, `typing`,
`checking`, `failed`, `lockout`, `disabled`), `chars` (mask count), `message?` (plain
untrusted text: one line, control and bidi-override characters replaced by a space,
capped at 120 characters with an ellipsis), `caps`, `layout` (shown only when the keymap
has more than one group), `lockoutSeconds`.

| State | Field | Trailing slot | Message row |
|---|---|---|---|
| idle (empty, at rest) | fill 40 %, no ring, caret, "Password" | layout, ⇪ | "Type your password to unlock" (400), or "Caps Lock is on" (500) |
| typing | full fill, accent ring + halo + glow, dots, caret | layout, ⇪ | "Caps Lock is on" when on, else empty |
| checking, < 300 ms | full fill, ring `dim` at once, dots, no caret | layout | caps line if on, else empty |
| checking, ≥ 300 ms | as above | spinner (16 px, 3 px stroke, 270° arc, 30 fps, one turn per 900 ms) | "Unlocking…" (400) |
| checking, ≥ 10 s | as above | spinner stopped | "Still checking…" |
| failed | buffer zeroed first; full fill, `urgent` ring, caret, "Password"; one shake | layout, ⇪ if on, "!" | `message` or "That password didn't work. Try again." (500) |
| lockout | fill 40 %, no ring, no caret, "Password" | layout | `message` (PAM's text, verbatim) or "Too many attempts. Try again in N seconds." / "… N minutes." (500), counting down once a second |
| disabled | fill 40 %, no ring, no caret | layout | `message` if any |

The first key after a failure returns to typing (ring back to accent). Enter on an empty
field does nothing. No reveal toggle, no attempt counter, no user picker, no power
buttons (the brief's §3). Caps lock shows only on the output with the field.

**Shake**: the field only, `x(t) = 10 · e^(−3.2 t/T) · sin(6π t/T)`, T = 360 ms
(peaks 7.7, −4.5, 2.6, …, 0 at both ends). Reduced motion: no shake, no spinner; the ring
and message change in a 120 ms fade.

**Lock and unlock**: no fade in either direction. The first frame is complete (content
must be covered on the first frame), and a successful unlock destroys the lock at once.

## Multiple outputs

One lock surface per output, as `ext-session-lock-v1` requires. The **focused output**
(config `lock.output`, else the output under the pointer, else the first) carries the
full composition. **Every other output** draws its own backdrop, scrim and glow, and the
date and clock only, laid out by the same rules from its own size and its own wallpaper's
subject (so each output can take a different side). No avatar, name, field or message.

A pointer motion, click or key on another output moves the field there: one relayout of
both outputs, no animation. A dead or switched-off output never hides the field. Every
output's clock ticks off the same `timerfd`.

## Cost

- **Bake, once per output per lock** (and on an output or wallpaper change while
  locked): scale the ≤320 px picture to the output (bilinear, `Repeat::Pad`), folding the
  scrim gradient and the glow into the same pass, into one persistent buffer (~6–10 ms at
  1080p on the CPU tier). The solver reads only the small picture.
- **Glyphs**: `0-9`, `:` and the date's glyphs rasterized once per (face, px) into a
  persistent atlas (~150 KB at 1080).
- **Per interaction** (damage only, restored from the persistent buffer): a key repaints
  the field (≈420 x 90 px with its ring and shadow); a failure 22 frames of the field
  plus the shake's 20 px; the spinner a 20 x 20 px rect at 30 fps, only between 300 ms and
  10 s of a check; a lockout line once a second.
- **Idle**: one wakeup a minute for the clock (a `timerfd` on `CLOCK_REALTIME`,
  `TFD_TIMER_ABSTIME | TFD_TIMER_CANCEL_ON_SET`, so suspend, NTP and zone changes redraw
  at once); no caret blink, no seconds. No per-frame allocation anywhere.

## What scootui needs (gap:scootlock)

Everything above uses primitives scootui draws today (capsule and rounded fills, alpha,
hairlines, the lit edge, the soft shadow, tabular and tracked text), except:

- static light and semibold font files for the clock (300/400), kicker, name and initial
  (600) (`gap:font-weights`); Regular and Bold until then;
- the radial glow and the gradient scrim folded into the backdrop scale pass (a bake-time
  loop, no new paint primitive at frame time);
- the two new look keys, `fonts.display` and `[apps.scootlock] text-side`;
- the client itself (`ext-session-lock-v1`, PAM, the auth field).
