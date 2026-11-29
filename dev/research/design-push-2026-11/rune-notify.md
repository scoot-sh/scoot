# Hokum (anomalyco's Rune notification daemon) vs scootnotify

2026-11-28. Research only; nothing in `/home/user/scoot` was changed.

## 0. What it is and where it is

- **Hokum**, `github.com/anomalyco/hokum`, site `hokum.app`. It describes itself as "a control
  center for Wayland": a freedesktop notification daemon plus Sound (PipeWire) and Bluetooth
  (BlueZ) panels and a tray icon, all in one process. Built on Rune (`rune`, `rune-kit`,
  `rune-theme-opencode` pinned at rune rev `49acd141`).
- Read at commit `e2e31b1` (2026-11-09), crate version 0.1.3, first commit 2026-10-27.
  About 14.7 k lines of Rust in `src/` (28 k counting the Sound/Bluetooth UI).
- Local clone (untrusted data, not built): `<session scratchpad>/dl/hokum-src/hokum/`. Rune clone:
  `<session scratchpad>/dl/rune/` (at `origin/dev` 8618962).
- Not the same thing as `rune/crates/rune-notify`: that crate is a notification **client**
  (apps post to `org.freedesktop.Notifications`, the XDG portal, macOS or Windows). Hokum is the
  server.
- How it was found: `gh api` for org listing/search is blocked in this session (repos are
  bound), `add_repo` was denied, so the web search for "anomalyco rune notification daemon"
  turned up `anomalyco/hokum`, and a public `git clone` worked.

**License: MIT** (`LICENSE`, "Copyright (c) 2026 Anomaly"; Rune is MIT too). We may copy code
or constants as long as we keep the copyright and permission notice for whatever we copy
(the same terms we ship under). Bundled fonts are separate: Inter and IBM Plex Mono are OFL,
and the site's Valkyrie font is not covered by the MIT license, so don't take it. In practice
we only need ideas and numbers, and numbers can't be copyrighted.

Screenshots (in `<session scratchpad>/rune-notify-shots/`):
- `og.png` (1200×630): four Capsule cards in dark mode (Venmo with Pay/Decline buttons,
  two Messages cards with a 44 px avatar, Amazon with a two-line body). This is the clearest
  picture of the flagship look.
- `settings.webp` (2520×1560): the settings window.
- Neither the repo nor hokum.app has a video. The site's hero is an animated HTML story
  (`site/hero.js`, `site/story.js`), not a file.

## 1. Card geometry (source: `themes/*.kdl`, `src/theme.rs:214-233`, `src/template.rs`, `src/card.rs`)

All sizes are logical px. Defaults are the token defaults in `theme.rs`, and **Capsule** is the
default theme (`themes/capsule.kdl`).

| Token | Default (Soft-like) | Capsule (shipped default) |
|---|---|---|
| width | 360 | **420** |
| radius | 16 | **24** |
| padding | 12 | **16** |
| gap (between the template's top-level rows) | 6 | **8** |
| spacing (between cards) | 10 | **12** |
| badge-radius | 7 | **10** |
| icon-size | 20 | 20 |
| border | `1 "border"` (hairline) | **none** |
| shadow | soft | **deep** |
| mark | icon | icon |

The other themes, as width/radius/padding/spacing: Crisp 320/4/10/8 (flat, dot), Ribbon
360/10/12/10 (3 px stripe), Terminal mono 12 px/3/9×12/6, Bubble 390/22/4/12 (38 px icon,
transparent fill), Signal 380/18/16/10 (the whole card in the app color, white text), Pill
340/999/7 14 7 8/8.

Card layout (`themes/default.kdl`, the one every theme falls back to):

```
row gap=8 center:   badge(20×20, r=badge-radius) · "{source}" 11px w550 muted 1 line grow · "{time}" 11px faint · close
row gap=10:         col gap=2 grow { summary 13px w550 "title" · body 13px muted ≤8 lines · progress }  ·  image 44×44 r8
actions
```

- **Header first.** Icon, app name and time sit in a small 11 px header with the close button,
  and the summary comes below it. That puts the content first and the source second.
- **Close** (`template.rs:419-436`): a 22×22 hit box, a 14 px glyph (0.64×), radius
  `min(badge-radius, 6)`, color faint. A negative right margin of (22−14)/2 = 4 px lines the
  glyph up with the padding edge. It gets a hover wash.
- **Image** (avatar or album art): 44×44, radius 8, on the right, scaled to fill. It is hidden
  when it is just the app's icon again.
- **Progress** (`template.rs:339-371`): 6 px tall, radius 3, the track is text at 16 %, the bar
  is the muted color. The value moves on a 150 ms critically damped spring.
- **Actions** (`template.rs:376-411`): auto-width buttons that wrap, gap 4, height 26, x-pad
  10, label at font-size − 1 (12 px) weight 550, radius `radius×0.6` clamped to 2–8 (8 on
  Capsule). The **first button is filled** with text at 8 % and a text-colored label; the rest
  have no fill and a muted label. All get hover (`#ffffff0f` dark, `#0000000a` light) and
  press states.
- **Badge fallback** (`template.rs:186-224`): the app's first letter, white, weight 650 at
  0.55× the tile, on the accent tile.
- **Card hover**: a 2 % white wash in dark mode, none in light. Pointer cursor.
- Stripe mark: a 3 px bar with radius 1.5, gap 9, and the card's left padding cut to `pl−4`.

## 2. Typography

- Family: **Inter** (`font "sans"`) or IBM Plex Mono. Other names fall back to Inter.
- Sizes: body and title 13, meta 11, buttons 12, "N more" pill 11 (weight 530).
- Weights: title **550**, meta 550, buttons 550, body 400, letter badge 650. Medium weights
  are a big part of the look.
- Line height (`template.rs:78`): `round(size×1.5/2)×2`, which gives 13 → **20** and 11 → **16**.
- The desktop's text scale (GNOME text-scaling-factor, Plasma, Omarchy) multiplies every size
  live. At larger scales the line caps shrink (`fewer_lines`).
- Color emoji are drawn.

## 3. Palette and theming

The palette comes from `rune/themes/opencode/assets/theme.json`, mapped in `hokum/src/theme.rs:113-131`:

| Role | Dark | Light |
|---|---|---|
| card fill `layer` (layer_01) | `#242424` | `#fafafa` |
| `layer-2` | `#2e2e2e` | `#f2f2f2` |
| base / deep | `#161616` / `#080808` | `#ffffff` / `#fafafa` |
| text | `#fafafa` | `#161616` |
| muted | `#aeaeae` | `#5c5c5c` |
| faint | `#808080` | `#808080` |
| border (border_muted) | `#ffffff14` (8 %) | `#00000014` |
| hover | `#ffffff0f` (6 %) | `#0000000a` (4 %) |
| danger | `#f17471` | `#b82d35` |

- **Accent** defaults to `"app"`, a stable color per sender (`card.rs:140-145`): FNV-1a hash of
  the app name, then `oklch(0.64, 0.13, hash % 360)`. `accent-deep` / `accent-deeper` darken it
  until white text on it reaches 4.5:1.
- Light and dark: `appearance system|light|dark`. A theme can carry `tokens "light"` and
  `tokens "dark"` overrides, and palette names follow the appearance by themselves.
- Colors accept `name/NN` opacity (`"accent/30"`), mixed in sRGB like CSS. Rune blends in
  linear light, so `Kit::alpha` re-solves the alpha to look the way the browser value does.
- **Shadows** (`card.rs:148-176`, the kit's `v2-elevation-overlay`):
  - soft, dark: `#ffffff0f 0 -0.5 0 0` (a lit top edge), `#ffffff29 0 0 0 0.5` (a 16 % white
    hairline ring), `#0000004d 0 8 16`, `#0000004d 0 16 32`
  - soft, light: `#0000001f 0 0 0 0.5` ring, `#00000014 0 8 16`, `#0000000a 0 16 32`
  - **deep** = soft plus `0 14 36` black at 45 % (dark) or 16 % (light)
  - glow = the accent at 45 % blur 28, plus the accent at 35 % blur 6
  - The overlay leaves room for the shadow's reach (1.5 × blur + |x| + spread) on the side away
    from the screen edge.

## 4. Stacking, behavior and actions (`src/cards.rs`)

- One click-through layer-shell overlay: `OverlayInput::Regions`, so only cards take input. It
  is placed at an edge with `GUTTER = 18`, it is 820 tall, and it shows on the output focused
  when the first card arrives. It hides 900 ms after the last card leaves, so the exit animation
  can finish.
- Newest card nearest the anchored edge. Top stacks grow down and bottom stacks grow up.
  There are six positions (corners plus top and bottom center).
- `show-at-most` defaults to 5, and cards are also cut to what fits, using their **measured
  heights** (`fitting`). The rest wait behind an **"N more · Clear all"** pill: height 28,
  x-pad 12, gap 8, fully round, layer fill, 1 px border_muted. It enters with opacity and
  scale 0.9.
- In-place replacement: a replacing id, `x-dunst-stack-tag` or
  `x-canonical-private-synchronous` keeps the card's `slot` key, so the content updates without
  an exit and a new entry.
- Timers: a card stays 6 s by default, critical cards stay until dismissed, and hovering
  anywhere over the stack (gaps included) pauses every timer.
- Pointer: click runs the default action and passes an **XDG activation token**. Right-click
  dismisses. Buttons run their actions.
- `hokum dismiss|invoke|dnd` over `app.hokum.Daemon` (`Dismiss`, `Invoke`, `SetDoNotDisturb`,
  plus a `DoNotDisturb` property with change signals).
- Extras: a Rhai script hook, per-app rules (mute, timeout, interrupt DND, sound), opt-in
  sounds (the `sound-file`, `sound-name` and `suppress-sound` hints count), Volume and
  Brightness OSD cards, Bluetooth cards, a self-update card.
- No grouping by app. Stacking is flat with the overflow pill.

## 5. Motion (`src/card.rs:255-298`, `src/theme.rs:233`)

- One spring for everything: **`motion 0.38 0.12`**, which is Rune's `Spring::new(duration,
  bounce)` with SwiftUI semantics (perceptual period 0.38 s, bounce 0.12, so a slight
  overshoot). `motion 0 0` turns animation off, and the stack then uses `instant_changes`.
- **Slide** (default): enter from the side the stack sits on with offset 48 px, opacity 0→1 and
  scale 0.97→1. Exit `move_edge` to that side plus a fade. A centered stack enters with
  dy ±40 and leaves with a short dy ±24 glide, so it doesn't sweep across its neighbors.
- Fade: opacity both ways. Scale: enter 0.9, exit 0.95. Drop: enter dy −24 plus fade, exit
  dy −12 plus fade.
- Restack: the cards' layout positions animate on the same spring (Rune's keyed layout
  motion).
- The progress value springs over 150 ms.
- Other themes' springs: Terminal 0.18/0, Bubble 0.45/0.28, Signal 0.36/0.22, Pill 0.34/0.2,
  Ember example 0.32/0.18. Kit control motion is 0.2 s, critically damped.

## 6. Urgency

- Critical: before any rule runs, the card gets a **1 px danger border and a danger accent**.
  The icon or letter badge becomes a **white warning glyph on the danger tile** (0.6× the
  tile), and the card never expires. Signal sets the border back to none because its card is
  already red.
- Low: no special treatment found.
- Do not disturb lets critical cards and apps with `interrupt` through.

## 7. Protocols and footprint

- `org.freedesktop.Notifications` (zbus 5, D-Bus activated through
  `packaging/app.hokum.Notifications.service`), its own `app.hokum.Daemon` interface,
  `zwlr_layer_shell_v1` (it refuses to run on GNOME), XDG activation tokens, StatusNotifier
  tray, PipeWire, BlueZ agent. Hints handled: `value`, `image-data`/`image-path` (strict
  decode, no `/proc`, `/sys` or `/dev`, thumbnails decoded off the bus thread), the stack tags,
  `desktop-entry`, the sound hints.
- Icons: the full freedesktop icon-theme lookup (theme from the portal, kdeglobals or GTK
  settings, then hicolor and Adwaita), with app matching by `app_icon` → desktop-entry →
  Flatpak, Snap, systemd scope or AppImage → name / `StartupWMClass` / `Name=`.
- **Resource footprint: not stated anywhere** (README, hokum.app, docs/releases). Rune renders
  with **wgpu** (Vulkan on Linux, `rune/ARCHITECTURE.md:128`), and nothing says it has a CPU
  fallback. The one process also holds PipeWire, BlueZ and the tray. Expect tens of MB, not
  3 MB. That is an inference: nothing was measured.

## 8. scootnotify today (from `crates/scootnotify`, inventory §2.4)

360 wide, a **2 px border colored by urgency** (focus/border/urgent), radius from the look else 8,
PAD 10, a **48 px icon slot on the left**, **summary first (bold 700)**, then the meta line `app · age`
(dim, relative age frozen at layout), body ≤5 lines, a square 6 px progress bar in `selection`,
up to 4 **equal-width buttons with a 1 px square outline**, gap 8, margin 12. Shadow and motion are
off by default (look effects can turn them on: soft/deep/glow; slide/fade/scale/drop, 250 ms).
There is no close button. Named theme icons fall back to a letter tile (`look.icon_theme` is
parsed but not used for lookup: only `look.rs` and the tests read it). Faces are Regular and Bold
only, with no kerning and no color emoji. The idle budget holds because the surface exists only
while a card shows (measured idle RSS 3,140 kB in `dev/design/scootnotify.md`).

The visible difference is mostly **hierarchy and restraint**, not rendering power. Hokum uses a
hairline or no border, a large radius, roomy padding, an 11 px header with a small icon, a 550
title, quiet auto-width buttons with only the first filled, and a soft layered shadow.
scootnotify reads as a boxed terminal widget: a heavy 2 px colored border, square buttons, and a
bold summary competing with the body.

## 9. Changes that would close the gap

Costs are for the CPU-only (pixman/wl_shm) path. They are estimates unless marked measured.
"Idle" is unaffected by every item below, because the surface does not exist with no cards, so
the ≤3 MB idle budget is safe throughout. The risk is to the ≤3 ms notify-to-pixel budget and to
RSS while cards are showing.

| # | Change | CPU / memory | scootui today? |
|---|---|---|---|
| 1 | **Drop the 2 px urgency border.** Normal and low cards get no border, or a 1 px hairline of fg mixed 8 % into the fill. Critical gets 1 px `urgent` plus the urgent accent | Fewer pixels than today | **Today.** For an opaque card, resolve the hairline once with `Color::mix`. A translucent 1 px ring outside the card needs `fill_shaped(alpha)` on a rect 1 px larger, which exists (`paint.rs:486`) |
| 2 | **Header row**: 20 px icon (radius 6) · app name 11/16 dim · time 11/16 faint · close (22 box, 14 glyph). Summary and body below it. The 48 px left slot goes, and text gets the full width | Layout only, runs at notify time. Smaller icon decode (40 px device at 2×: 6.4 KB vs 37 KB for 96²) | **Today** (path icons for the close glyph, `scootui/src/icon/path.rs`) |
| 3 | **Absolute time** (`19:54`) instead of a frozen relative age. "now" never goes stale, and it needs no tick, which matches the no-wakeup rule | Free | Today. Tabular digits are nicer: `tabular-nums` gap (minor) |
| 4 | **Radius 20–24, padding 16, card spacing 12, edge gutter 18, width 400** | A larger surface while cards show (§10). Fill cost is about linear in area: negligible (<0.1 ms per card) | **Today** (`radius`, `width_px`. PAD/GAP are constants in `view/layout.rs:21-32`; make them look tokens) |
| 5 | **Title weight 550, button labels 550** (a semibold face, not double-struck bold) | No per-frame cost. One more font instance: a mapped variable font shares pages, a heap-read font copies the file (cap at 3 instances) | **Needs `font-weights`.** Interim: regular body and real Bold title at 13 px reads close; never the 701+ double strike |
| 6 | **Quiet buttons**: auto width, wrap, h 26, x-pad 10, radius 8, gap 4. The first is filled with fg at 8 %, the others have no fill and a dim label. Hover is fg at 6 %, pressed fg at 10 % | Fewer pixels than today's outlines | **Today** as precomputed `Color::mix` over the opaque card. As look tokens, it needs `state-alpha-ladder` |
| 7 | **Rounded progress**: 6 px, radius 3, track fg 16 % mixed, fill dim (not `selection`). The value springs over 150 ms on replace | Spring: about 9 frames × one bar span (~400×6 px). Tiny | Today (`fill_pill`, `Settle`) |
| 8 | **Image on the right**, 44×44 radius 8 (avatars, album art). The app icon stays in the header | One decode per notification at 88 px device at 2× = 31 KB. A rounded blit by corner coverage costs ~2 k px per paint | **Today with a small helper**: `Corners::coverage_at` plus `blend_premultiplied` (`paint.rs:76,566`). Not a listed gap |
| 9 | **Shadow**: one layer y12 blur32, black 40 % dark / 14 % light, plus the hairline from #1 | **Measured**: a deep paint on a notification stack takes 230 µs (soft 90 µs, `dev/benches/shell-depth`, cited by the gaps doc). It fits in 3 ms. Surface margin grows ~48 px on the free side | **Today** (adjust the `Deep` preset's numbers or add a preset). Hokum's exact 3–4 layers (ring + y8b16 + y16b32 + y14b36) **need `custom-shadow`**, at about 3–4× the cost (~0.7–0.9 ms per stack paint), which is still under budget but means an animation frame repaints it too |
| 10 | **Lit top edge** in dark mode: one row of fg at 6 % inside the top edge, faded through the corners | One row per card | **Needs `inner-highlight`** |
| 11 | **Motion on by default** where it is affordable: slide 48 px from the anchored side, fade, scale 0.97→1, a spring of ~380 ms with slight overshoot (~2 %). Exit to the edge plus fade at ~0.75× the duration, no overshoot. Restack on the same spring | About 23 frames per arrival at 60 Hz, each repainting the moving cards and their shadows (~0.3–1 ms), so **~7–20 ms of CPU per notification**, 0 at idle. On `--nested`/`--headless` the compositor recomposites the whole output every frame (age 0), so in webtop that costs 23 full-output composites | **Today** (`card.enter/exit`, `view/motion.rs`: slide is 40 px, scale 0.88. Retune to 48 / 0.97). Default it on only with `reduced-motion` as the escape hatch, which **needs `reduced-motion`**. Keep it off on the CPU tier unless measured |
| 12 | **Hover tweens** (120 ms) on buttons, close and the card wash | ~8 frames × one button span | **Needs `hover-transitions`**. An instant hover is acceptable meanwhile |
| 13 | **"N more · Clear all" pill**: h 28, x-pad 12, fully round, 1 px hairline, 11 px. Clear all is clickable. Fit cards by measured height as well as `max_visible` | Free | Today (`fill_pill`). Making the pill clickable is a scootnotify input change |
| 14 | **Critical treatment**: a white warning glyph on an urgent tile in place of the icon, a 1 px urgent border, no timeout | Free | Today (a path icon) |
| 15 | **Real icon-theme lookup** (`app_icon` name → theme → hicolor; desktop-entry; Flatpak/scope), PNG only | A one-off directory scan per new app name; cache decoded 40 px icons (~6 KB each, bound to N). SVG would need resvg (large `.text`), so prefer PNG sizes and the letter tile otherwise | scootnotify work, not scootui. `look.icon_theme` already exists unused |
| 16 | **Kerning** at 11–13 px with Inter | One binary search per glyph pair; table tens of KiB | **Needs `text-kerning`** (and ideally `subpixel-pen`) |
| 17 | **Color emoji** (Hokum shows them in the Venmo card) | Large: a COLR/CBDT path plus an emoji font mapping | **Not in the gaps doc.** Treat it as a new gap, or as a declared loss |
| 18 | **Per-app hashed accent in OKLCH** (L 0.64, C 0.13) instead of HSL plus contrast darkening | Free, computed once per app | Today (scootnotify already hashes per app. Changing to OKLCH is a local function. `three-seed-looks` would bring OKLab to scoot-look) |

Biggest visible win per unit of cost, in order: #1, #2, #6, #4, #9, #3, #13. All of them work in
scootui today, none is on a per-frame path, and together they account for most of the
og.png look. #5 (550 weight) is the most visible item that needs a gap.

## 10. Proposed flagship scootnotify card spec

Logical px at scale 1. "fg@N%" means foreground mixed N % into the card fill, resolved once at
look load (an opaque card, so no per-pixel alpha).

**Surface and stack**
- Card width **400**. Edge gutter **18** from the anchored edges. Card spacing **12**.
- Newest card at the anchored edge. `max_visible` **5**, also cut by measured height.
- Overflow pill **"N more · Clear all"**: h **28**, x-pad **12**, gap **8**, fully round, fill
  = card fill, 1 px hairline fg@8 %, text **11/16**. "N more" is dim, "Clear all" is fg.
- Overlay width = 400 + 18 + shadow reach (**48**) = **466**, sized to the stack's height. While
  5 cards show (~134 px each, plus gaps and the pill ≈ 750 px) the buffer is 466 × 750 × 4 ≈
  **1.4 MB per buffer at 1×** (×4 at 2×). It is freed when the last card leaves, so the
  idle budget is unaffected.

**Card**
- Radius **20**. Padding **16** on all sides. Gap between rows **8**.
- Fill: `surface-2` (dark ≈ `#242424`-equivalent, one L-step above the bar. Light ≈ `#fafafa`).
  Today, with one `surface` role, use `surface`.
- Border: none for normal and low. A **1 px hairline fg@8 %** drawn just outside the card, so
  it separates the card from any wallpaper.
- Dark-mode top highlight: 1 px fg@6 % (needs `inner-highlight`, otherwise skip).
- Shadow: **one layer, y 12, blur 32, black 40 % (dark) / 14 % (light)**. Later, with
  `custom-shadow`: y8 b16 30 % + y16 b32 30 % (dark).
- Hover: card wash fg@2 % (dark only), pointer cursor. Hovering anywhere over the stack pauses
  expiry (already the case).

**Header row** (height 20, gap **8**, items centered)
- App icon **20×20**, radius **6**. Without an icon: the app's initial, white, at 11 px
  (0.55×) in the bold face on the OKLCH app accent (L 0.64, C 0.13, hue = FNV-1a(app) % 360).
- App name: **11 px / 16**, weight medium (Bold until `font-weights` lands, else Regular),
  `dim`, one line with an ellipsis, grows.
- Time: **11 px / 16**, `faint` (a new derived role, about 3:1; until then `dim`), absolute
  `HH:MM` following the 12/24 h locale, tabular digits once `tabular-nums` lands.
- Close: **22×22** hit box, **14 px** glyph, `faint`, radius 6, hover fg@6 %, overhanging the
  padding by **4 px**.

**Content row** (gap **10**)
- Text column (gap **2**):
  - summary **13 px / 20**, weight **550** (Bold fallback), `fg`, at most 2 lines
  - body **13 px / 20**, Regular, `dim`, at most **6** lines plus an ellipsis, with markup
    b/i/u as today
  - progress: **6 px** tall, radius **3**, track fg@16 %, bar `dim`. A replaced value springs
    over **150 ms** with no overshoot. Leave **4 px** above it.
- Image on the right: **44×44**, radius **8**, cover-scaled, shown only when the image is not the
  app icon.

**Actions** (below the content, gap **4**, wrap)
- Button height **26**, x-pad **10**, radius **8**, label **12 px / 18** weight 550 (Bold
  fallback).
- The first button is filled fg@8 % with an `fg` label. The others have no fill and a `dim`
  label. Hover fg@6 %, pressed fg@10 % (120 ms tween once `hover-transitions` lands).
- At most 4 buttons, as today.

**Urgency**
- Low: same as normal, default timeout 5 s.
- Normal: timeout 10 s (keep scoot's defaults. Hokum uses 6 s).
- Critical: **1 px `urgent` border** (in place of the hairline), and the accent becomes `urgent`.
  The header icon is replaced by a **white warning glyph (12 px) on a 20 px `urgent` tile**. It
  never expires.

**Motion** (enter on by default only where measured cheap. Always off under reduced motion)
- Enter: slide **48 px** from the anchored side (centered stacks ±40 vertically) + opacity
  0→1 + scale **0.97**→1, spring **380 ms**, overshoot ≈2 % (Hokum's bounce 0.12).
- Exit: toward the anchored edge + fade, **285 ms** (0.75×), no overshoot. Centered stacks use
  a 24 px glide.
- Restack: the same spring as enter.
- Reduced motion: opacity only, **150 ms**.
- Overflow pill: opacity + scale 0.9, same spring.

**Budget check.** Layout plus a first paint of one card with one shadow layer: text for ~4 lines
plus ~0.23 ms of shadow (measured preset) plus fills well under 0.1 ms. That is well inside
3 ms notify-to-pixel, with no new per-frame allocation (shadow tables cached, colors resolved at
load). Motion adds ~23 short repaints per arrival and nothing at idle.

## Sources

- https://github.com/anomalyco/hokum (README.md, docs/theming.md, docs/themes.md, themes/*.kdl,
  src/card.rs, src/cards.rs, src/template.rs, src/theme.rs, LICENSE)
- https://hokum.app
- https://github.com/anomalyco/rune (themes/opencode/assets/theme.json, themes/opencode/src/lib.rs,
  crates/rune-motion/src/spring.rs, crates/rune-notify/README.md, ARCHITECTURE.md)
- https://github.com/anomalyco/rune/issues/334 and /issues/2500 (rune-notify client on Linux)
- scoot: crates/scootnotify/src/view/{layout,render,motion}.rs, src/look/style.rs, src/look.rs,
  crates/scootui/src/{effects,paint,color}.rs, dev/design/scootui-polish-gaps.md,
  dev/design/scootnotify.md, scratchpad/inventory.md §2.4
