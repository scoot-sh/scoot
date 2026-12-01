# scootlock: visual spec

2026-12-01. What scootlock, scoot's own `ext-session-lock-v1` client, draws: geometry,
tokens, type, every field state's text, the text-fitting rule, the multi-output rule and
the bake. The research and the contested decisions behind it are in the UX brief,
[`dev/research/input-components-2026-12/ux-brief.md`](../research/input-components-2026-12/ux-brief.md)
(directions A, B and C in its §2, the decisions in §3, the strings in §4, the motion in §5).
This file is what the Rust implementation builds from. Where it departs from the brief
it says so, and every departure is listed in [Departures from the brief](#departures-from-the-brief).

The lab mock is `lab/src/scene/lock/`. `layout.ts` holds every number below and
`lab/tests/lock.test.ts` pins the tables here as golden values; `lab.setLock({...})`
draws each state. Until the crate lands the lab lists the design as `gap:scootlock` and
native mode shows the swaylock-effects lock that ships.

The password field will be the shared scootui auth kit (the input-components work, not
yet merged). scootlock places it and does not restyle it; the lab's lock-local
`LockField.vue` takes the kit's props so it can be swapped for it. State names follow
the input-components session (`idle`, `typing`, `checking`, `failed`, `lockout`,
`disabled`). PR #1038 uses other names for two of them (`authenticating` for
`checking`, `error` for `failed`); this spec and the lab follow the input-components
names, and #1038 should map to them.

## Chosen layout: editorial (direction C), hero (B) as its fallback

Four layouts were mocked at 1920x1080 in afterglow and linen: **editorial** (C),
**hero** (B), **card** (A) and **column** (the lock as one full-height column of the
strip). Editorial is the default.

Why editorial:

- **The wallpaper stays the hero.** The text column sits in the third opposite the
  wallpaper's subject, so the subject (afterglow's sun, linen's house) stays vivid under
  a scrim of 0.25 (dark) / 0.10 (light), while the text side gets 0.55 / 0.30. Hero and
  card dim the whole picture to the text's alpha; column covers a third of it with a
  near-opaque panel. Side by side, editorial is the only one where the lock still looks
  like *this look's* desktop.
- **It is scoot's own.** One edge from the date to the message row, like the strip's
  columns, composed against the same `composition` the wallpapers are composed for.
  macOS, GNOME, Windows, hyprlock and Omarchy all center; none composes the lock for the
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
buffer. `margin` = 24: no element comes nearer the top or bottom edge than that.

### Shared sizes

| Element | Size |
|---|---|
| Clock | `H` ≥ 720: `clamp(round(H × 0.15 / 8) × 8, 72, 200)` (160 at 1080, 120 at 800, 112 at 720, 200 from 1334 up). `H` < 720: `max(48, round(H × 0.12 / 8) × 8)` (56 at 480). Line box = clock size |
| Kicker (editorial date, `H` ≥ 720) | 13 px, line 16 |
| Date (centered layouts, `H` ≥ 720) | `round(clock × 0.14)` px (22 at 1080, 17 at 800), line `round(size × 1.3)`, 8 px under the clock's line box |
| Date on the clock's line (`H` < 720) | 16 px, Medium, 16 px after the time, on its baseline: the short form after a middle dot, "· Tue, Dec 1" |
| Avatar | editorial 40; centered 64 (56 when `H` < 900) |
| Name | 20 px, line 24; editorial 12 px right of the avatar, centered 12 px under it; 16 px from the name's line box to the field |
| Field | 360 x 48, radius 24 (a capsule); 320 x 44, radius 22 when `H` < 900 |
| Message row | 14 px, line 20, **two lines reserved** (40 px), 12 px under the field; the field never moves |
| Mask dots | 8 px circles on a 14 px step; caret 2 px wide, `round(field_h × 0.42)` tall, 5 px after the last dot |
| Field padding | 18 px each side; trailing slot glyphs 16 px with 8 px gaps |
| Glow | radius `0.9 ×` the time's ink width, centered on the time horizontally and 40 % down the clock's line box |

### Editorial (default)

The text side is the side opposite the subject (see [Where the subject is](#where-the-subject-is)).

- `x = min(240, round(W × 0.08 / 8) × 8)` from the text side's edge (152 at 1920, 104 at
  1280, 208 at 2560, 48 at 640). On the right side every element is mirrored: right-aligned
  to `W − x`. The field's dots and placeholder stay left-aligned for left-to-right input
  on either side.
- Column width `colW = max(field_w, min(max(field_w + 80, time ink width), W / 2 − x))`:
  448 at 1920, 400 at 1280, 560 at 2560, 320 at 640. The message row and the name take
  the column's width (the name less the avatar and its 12 px gap); the field keeps its own.
- Column, from its top: the kicker (16) and `round(clock × 0.12)`; the clock; `round(clock
  × 0.4)`; the user row (40); 24; the field; 12; the message row (40). Below 720 px there is
  no kicker (the date is on the clock's line).
- **Top** = `max(margin, min(round(H × 0.46), H − margin − column height))`: at 46 % of
  the height, raised as far as a short output needs (at 640x480 the message row ends at
  456, the margin).
- The dots and placeholder sit at the field's start (one edge for the whole column).
  Centered layouts center them.

| | 1920x1080 | 1280x800 | 2560x1440 |
|---|---|---|---|
| kicker (x, y) | 152, 497 | 104, 368 | 208, 662 |
| clock (x, y, size) | 152, 532, 160 | 104, 398, 120 | 208, 702, 200 |
| avatar (x, y, size) | 152, 756, 40 | 104, 566, 40 | 208, 982, 40 |
| name (x, y) | 204, 764 | 156, 574 | 260, 990 |
| field (x, y, w x h) | 152, 820, 360 x 48 | 104, 630, 320 x 44 | 208, 1046, 360 x 48 |
| message (x, y, w x h) | 152, 880, 448 x 40 | 104, 686, 400 x 40 | 208, 1106, 560 x 40 |
| solver column (x, y, w x h) | 152, 497, 448 x 423 | 104, 368, 400 x 358 | 208, 662, 560 x 484 |

At 640x480: the clock at 48, 218, 56 px, with the date on its line at x 221; avatar 48,
296; field 48, 360, 320 x 44; message 48, 416, 320 x 40 (ending at 456, the margin).

The solver column is the text's bounding box. The time's ink width is measured from the
face natively; the lab estimates 0.62 em a digit and 0.32 em the colon.

### Hero (fallback)

Used when editorial does not fit the picture or the output: the output is narrower than
1.25:1 (portrait, square), or the subject is centered, or `text-scale` > 1.5 once that
setting exists. Centered on `W / 2`, message row `min(field_w + 80, W − 2 × margin)` wide:

- user stack top = `max(margin, min(round(H × 0.6), H − margin − stack height))`;
- clock top = `max(margin, min(round(H × 0.26), user top − 32 − clock block))`, the date
  under it (on its line below 720 px, the whole line centered).

| | 1920x1080 | 1280x800 | 2560x1440 |
|---|---|---|---|
| clock (x, y, size) | 960, 281, 160 | 640, 208, 120 | 1280, 374, 200 |
| date (x, y) | 960, 449 | 640, 336 | 1280, 582 |
| avatar (x, y, size) | 928, 648, 64 | 612, 480, 56 | 1248, 864, 64 |
| name (x, y) | 960, 724 | 640, 548 | 1280, 940 |
| field (x, y, w x h) | 780, 764, 360 x 48 | 480, 588, 320 x 44 | 1100, 980, 360 x 48 |
| message (x, y, w x h) | 740, 824, 440 x 40 | 440, 644, 400 x 40 | 1060, 1040, 440 x 40 |

### Card and column (comparison only)

Card: clock top `round(H × 0.16)`; a 440-wide panel (400 under 900 px) at
`round(H × 0.46)`, 32 px padding, the look's radius, holding the user stack. Column: a
panel of `max(440, W / 3)` x `H − 24` at y 12, the look's radius, the clock at
`round(H × 0.2)`, the user stack 48 px above its foot. Both raise their blocks by the
same margin rule.

## Where the subject is

scootlock decides the text side once at lock time, per output, in this order:

1. `[apps.scootlock] text-side = "left" | "right" | "center"` in the look (a new look
   key; `center` means hero).
2. The look's own scene: when the output shows the look's own wallpaper, its
   `wallpaper.scene.json` `composition` (`right` when absent): text opposite it, hero
   for `center`.
3. Anything else (a photo set with `scootbg set`, `--from-image` before it writes a
   composition, a plain color): text on the left.

For the shipped looks: afterglow, linen, hearth, matte-ink and graphite on the left;
frostline and sumi on the right; nocturne (composed right since #1029) on the left.

## Where the picture comes from

scootbg keeps one blurred picture per output in `$XDG_RUNTIME_DIR/scootbg-NAME.lockscreen/`
(`NAME` from `$WAYLAND_DISPLAY`, `crates/scootbg/src/paths.rs`), listed in its `index`:
one line per output, the `wl_output` name, a tab, the PNG's path
(`crates/scootbg/src/lockscreen.rs`). Files are replaced atomically, so a read gets a whole
picture. scootlock reads the index at lock time and again on an output change, matches
lines to its outputs by name, and uses the `background` fill for an output with no line
or a picture that does not decode.

Scaling the ≤320 px picture to the output is **new bilinear code in scootlock**, on the
CPU, edge pixels clamped (no pixman: scootlock is a client and draws into its own SHM
buffer), with the scrim and the glow folded into the same pass.

## Colors

All from the look's resolved palette (`lab/src/tokens/resolve.ts` names; the shell
fragment the other shell apps read), resolved once per look load.

| Element | Token |
|---|---|
| Backdrop | scootbg's blurred picture for the output; `background` flat when there is none |
| Scrim | `background` at the alphas below |
| Clock digits | `foreground` |
| Clock colon | `foreground` at 70 %, blended over the backdrop under it |
| Kicker | `foreground` at 80 % (blended the same way) |
| Date, name, message row | `foreground` |
| Glow | `accent` at 10 % (dark looks) / 6 % (light) |
| Avatar picture | AccountsService's picture, cropped to the circle |
| Initials tile / initials | `app_color(username)` against `background` and `foreground`: its fill and the ink its lightness search picks for 4.5:1; a 1 px ring of `foreground` at 26/255 |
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
60 % of the way to the subject alpha at 0.55, the subject alpha from 0.72; linear between.

**Solver**, once at bake. Samples: the small picture's pixels under the solver column,
each with its x across the output (a few thousand). Inks, each `foreground` at an alpha
blended over the scrimmed sample, with the ratio it needs:

| Ink | Alpha | Ratio |
|---|---|---|
| Kicker (editorial only; the dimmest small text) | 0.8 | 4.5 |
| Colon (large text) | 0.7 | 3 |
| Everything else (date, name, message) | 1 | 4.5 |

Each sample is judged at the profile's own alpha at its x, so where the column reaches
the ramp (a narrower output) that part is judged on the ramp. The whole profile is raised
in 0.05 steps until every ink passes over every sample, no point above 0.8. The column's
text then reads at those ratios over the pixels under it; text outside the column (none
today) is not covered.

Measured in the lab (the same small picture, `lab/src/scene/lock/sample.ts`; editorial,
idle):

| | Raise |
|---|---|
| Every shipped look over its own wallpaper, 1920x1080 | 0 |
| afterglow at 1280x800 | 0.05 (its column reaches 39 %, past the ramp's start) |
| afterglow over the test photos (bright, saturated; dark, busy, foggy, portrait) | 0.10, 0.15; 0 |
| linen over the test photos | 0.30 to 0.40 |

## Type

The look's UI face (Inter in the shipped looks: scoot ships the variable
`InterVariable.ttf`). scootui has Regular, Bold and `Face::Medium` (weight 550: the
variable font's `wght` axis set by `font.rs` `load_weighted`, or a Medium/SemiBold file
beside a static family). The clock's light weight and the kicker's and initials' 600 need
`load_weighted` generalized from `MEDIUM_WEIGHT` to any `wght` (and `opsz` 32, Inter
Display, where the file has that axis): one more instanced face each, no new files. Until
then the clock draws Regular and the kicker and initials Medium.

| Element | Face, weight | Tracking | Figures |
|---|---|---|---|
| Clock | `fonts.display` (new key, default "Inter Display", fallback `fonts.ui`), 300 on dark looks, 400 on light | −0.02 em (`draw_tracked`) | tabular (`Digits::Tabular`) |
| Colon | the same, placed by hand: raised 0.05 em so its center sits on the digits' center, 0.04 em tighter each side | | |
| Kicker | `fonts.ui` 600, capitals ("TUESDAY, DECEMBER 1") | +0.08 em | |
| Date (below or on the clock's line) | Medium | 0 | |
| Name | Medium (the brief's 500; scootui's medium is 550) | 0 | |
| Initials | 600 at `0.40 ×` the avatar's diameter | 0 | |
| Placeholder, rest hint, busy text | Regular | 0 | |
| Caps line, failure, lockout | Medium | 0 | |
| Layout chip | 600, 11 px, capitals | +0.06 em | |

Time format follows `LC_TIME`: `14:07` in 24 h locales; `2:07` in 12 h ones, with no
AM/PM in the clock. Date: the locale's long form without year ("Tuesday, December 1");
below 720 px the short form ("Tue, Dec 1") after a middle dot on the clock's line.

## The user

- **Display name**: the GECOS full name (its first comma-separated field); the username
  when that is empty.
- **Avatar**: AccountsService's picture when the user has one. Path rule:
  `/var/lib/AccountsService/users/<username>`, key `Icon=` in `[User]` when it names an
  absolute path, else `/var/lib/AccountsService/icons/<username>`. Used only when it is a
  regular file opened without following a symlink (`O_NOFOLLOW`), owned by root, at most
  1 MiB, decoding as PNG or JPEG at most 1024 px a side; decoded once at lock time, scaled
  to the diameter and cropped to the circle. Anything else, and every error, falls back
  to the tile silently (logged once).
- **Initials tile**: a circle in `app_color(username)` ("one app, one color" becomes "one
  user, one color"), the first grapheme of the name's first word and of its last word
  ("Alex Rivera" → "AR"; one word, one letter; no letter, "?"), upper-cased.

## Text fitting: one rule for the name and every message

The display name, PAM's text and every message are untrusted. One rule for all of them:

1. Control characters (C0, C1), line and paragraph separators, and bidi controls (U+200E,
   U+200F, U+061C, U+202A–U+202E, U+2066–U+2069) become a space; whitespace runs collapse
   to one space; the ends are trimmed. Empty after that: nothing is drawn (a name falls
   back to the username).
2. At most 512 grapheme clusters are kept before measuring (a bound on work no real text
   reaches).
3. Measured in its own face and size with `Text::advance`, never counted in code points.
   - **Name**: one line, the column's width less the avatar (editorial) or the message
     row's width (centered); past it, whole graphemes and an ellipsis.
   - **Message row**: wrapped at spaces into **two lines** of the row's width; a word wider
     than a line breaks between graphemes; past the second line, whole graphemes and an
     ellipsis. The brief's `pam_faillock` text ("Account temporarily locked due to 3 failed
     logins (10 minutes left to unlock)") fits whole on two lines at every size from 640x480
     up (pinned by a test).

## States

The field's states and props are the auth kit's: `state` (`idle`, `typing`, `checking`,
`failed`, `lockout`, `disabled`), `chars` (mask count), `message?` (plain untrusted
text, fitted as above), `caps`, `layout` (shown only when the keymap has more than one
group), `lockoutSeconds`.

| State | Field | Trailing slot | Message row |
|---|---|---|---|
| idle (empty, at rest) | fill 40 %, no ring, caret, "Password" | layout, ⇪ | "Type your password to unlock" (Regular), or "Caps Lock is on" (Medium) |
| typing | full fill, accent ring + halo + glow, dots, caret | layout, ⇪ | "Caps Lock is on" when on, else empty |
| checking, < 300 ms | full fill, ring `dim` at once, dots, no caret; **keys dropped** | layout | caps line if on, else empty |
| checking, ≥ 300 ms | as above | spinner (16 px, 3 px stroke, 270° arc, 30 fps, one turn per 900 ms) | "Unlocking…" (Regular) |
| checking, ≥ 10 s | as above | spinner stopped | "Still checking…" |
| failed | buffer zeroed first; full fill, `urgent` ring, caret, "Password"; one shake | layout, ⇪ if on, "!" | `message` or "That password didn't work. Try again." (Medium) |
| lockout | fill 40 %, no ring, no caret, "Password"; keys dropped | layout | `message` (PAM's text, verbatim) or "Too many attempts. Try again in N seconds." / "… N minutes." (Medium), counting down once a second |
| disabled | fill 40 %, no ring, no caret; keys dropped | layout | `message` if any |

Keys during `checking` are **dropped**, not held: this matches PR #1040's
`set_disabled`, which the field enters for the PAM call. The first key after a failure
returns to typing (ring back to accent). Enter on an empty field does nothing. No reveal
toggle, no attempt counter, no user picker, no power buttons (the brief's §3). Caps lock
shows only on the output with the field.

**Mask longer than the field**: the dots fill the field from its start, the newest at the
caret; once there are more characters than dots fit (23 in a 360 px field with nothing in
the slot), the oldest scroll out of the leading edge, which fades to transparent over
24 px. Centered layouts center the dots only while they fit.

**Shake**: the field only, `x(t) = 10 · e^(−3.2 t/T) · sin(6π t/T)`, T = 360 ms
(peaks 7.7, −4.5, 2.6, …, 0 at both ends). Reduced motion: no shake, no spinner; the ring
and message change in a 120 ms fade.

**Lock and unlock**: no fade in either direction. The first frame is complete (content
must be covered on the first frame), and a successful unlock destroys the lock at once.

## Multiple outputs

One lock surface per output, as `ext-session-lock-v1` requires. The field starts on:

1. the lock surface that gets `wl_keyboard.enter`;
2. else the output named by `scootlock --output NAME` (a CLI flag for now, so the session
   can pass it; a look or config key can come later);
3. else the first output.

After that it **follows the pointer**: a pointer motion, click or key on another output's
surface moves the field there (one relayout of both outputs, no animation). A dead or
switched-off output never hides the field.

The output with the field carries the full composition. **Every other output** draws its
own backdrop, scrim and glow, and the date and clock only, laid out by the same rules from
its own size and its own wallpaper's subject (so each output can take a different side).
Every output's clock ticks off the same `timerfd`.

## Cost

- **Bake, once per output per lock** (and on an output or wallpaper change while
  locked): scale the ≤320 px picture to the output (bilinear, new code, see above),
  folding the scrim gradient and the glow into the same pass, into one persistent buffer
  (~6–10 ms at 1080p on the CPU tier). The solver reads only the small picture.
- **Glyphs**: `0-9`, `:` and the date's glyphs rasterized once per (face, px) into a
  persistent atlas (~150 KB at 1080).
- **Per interaction** (damage only, restored from the persistent buffer): a key repaints
  the field (≈420 x 90 px with its ring and shadow); a failure 22 frames of the field
  plus the shake's 20 px; the spinner a 20 x 20 px rect at 30 fps, only between 300 ms and
  10 s of a check; a lockout line once a second.
- **Idle**: one wakeup a minute for the clock (a `timerfd` on `CLOCK_REALTIME`,
  `TFD_TIMER_ABSTIME | TFD_TIMER_CANCEL_ON_SET`, so suspend, NTP and zone changes redraw
  at once); no caret blink, no seconds. No per-frame allocation anywhere.

## Departures from the brief

| Brief | This spec | Why |
|---|---|---|
| Graphite (no subject) → hero | Graphite → editorial, text left | The scene schema has no "none"; graphite's scene reads as `right`, and its open dot grid carries the column. `text-side = "center"` in graphite's look switches it. |
| Dots centered in the field | Editorial: at the field's start; centered layouts: centered while they fit | One edge for the whole editorial column. |
| Message row one line | Two lines reserved, column-wide in editorial | PAM's lockout text did not fit one 360 px line. |
| Typing held during the PAM call | Keys dropped while checking | Matches #1040's `set_disabled`; a held key would land in a zeroed buffer after a failure. |
| Name weight 500 | Medium (550) | scootui's one intermediate face. |
| Date weight 500, kicker 600 (static) | Date Medium; kicker 600 from a generalized `load_weighted` | Same face machinery as the clock. |
| `H` < 720: date merged, clock `H × 0.12` | Same, clock at least 48, plus the column raised to keep a 24 px margin | 640x480 overflowed by the rule alone. |
| Field output: config `lock.output`, else pointer, else first | `wl_keyboard.enter`, else `--output NAME`, else first; then the pointer | The compositor already decides keyboard focus; a CLI flag needs no new config schema yet. |
| Scrim raised until `foreground` reaches 4.5:1 | Until every ink passes, the 80 % kicker included, at the profile's alpha at each sample | The kicker is the dimmest small text; a narrower output puts part of the column on the ramp. |
| Avatar in the list at 40, chosen at 64 | Editorial 40 beside the name, centered 64 (56 under 900 px) | The lock has no list; the editorial row keeps one edge. |

## What scootui needs (gap:scootlock)

Everything above uses primitives scootui draws today (capsule and rounded fills, alpha,
hairlines, the lit edge, the soft shadow, tabular and tracked text, `Face::Medium`),
except:

- `load_weighted` generalized to any `wght` (and `opsz`) for the clock (300) and the
  kicker and initials (600);
- the bilinear scale with the radial glow and the gradient scrim folded into it (a
  bake-time loop, no frame-time primitive);
- the two new look keys, `fonts.display` and `[apps.scootlock] text-side`;
- the client itself (`ext-session-lock-v1`, PAM, the auth kit, the AccountsService read).
