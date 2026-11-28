# Lab looks

Twelve looks that live only in the lab (`src/looks/<name>/`), never in the
repository's `looks/`. Each folder holds a `look.toml` that validates
against scoot's schema, the user config around it (`scoot.toml`,
`bar.toml`, `foot.ini`, `launch.toml`, `notify.toml`) and a procedural
wallpaper (`scripts/wallpapers.cjs` builds every one as SVG from a fixed
seed and rasterizes it to a 1920×1080 WebP, 33–423 KiB). Proposed tokens
sit in trailing `# lab.*` comments, so each file is still a valid scoot look.

Every look is designed native-first: the "scoot-native only" render is what
ships today, and it has to stand on its own. Gap effects (listed in
[`src/fidelity.ts`](src/fidelity.ts) with their CPU cost) are polish on top.

## Verdict: what replaces the shipped five

Judged side by side against the shipped looks in the same scene, native
against native (`contact-sheet-old-vs-new-native.png`) and aspirational
against aspirational. The rule: a look that is not clearly better does not
make the cut, and that rule is applied honestly below.

| Shipped look | Replaced by | Verdict | Why |
|---|---|---|---|
| Ginger Night | **Hearth** | Clearly better | Same warm-dark mood with a cleaner palette, Inter UI, capsule bar, hairline rings and a wallpaper of light columns that echoes the strip. Loses the cat. |
| Radial Burst | **Afterglow** | Clearly better | Expressive without noise: one gradient owns the screen and the accent is computed from it. The strongest look here, native and aspirational. |
| Moonrise | **Sumi** | Better, narrowly | An ink-wash landscape of the same kind with a Kanagawa palette and a paper-colored ring; it relies on a 0.9 terminal alpha (a per-frame blend, the same cost class Moonrise pays). Moonrise's illustration is still richer at thumbnail size. |
| Music Desk | Linen | **Not clearly better yet** | Linen is the better-crafted light desktop (hierarchy, hairline rings, cards), but Music Desk's illustration wins at screenshot scale. Keep Music Desk until Linen gets an illustrated or graphic light wallpaper. |
| Vinyl Sunset | Frostline | **Not clearly better yet** | Same dusk palette as a frosted pill bar with nested radii, but Vinyl Sunset's photo-illustration, seen through its translucent terminals, reads richer. Keep Vinyl Sunset until Frostline has an illustrated wallpaper. |

So three of five shipped looks can be retired today (Ginger Night, Radial
Burst, Moonrise); Music Desk and Vinyl Sunset stay until their successors
carry illustrations as strong as theirs.

Kept as alternates, not part of the replacement set: **Matte Ink** (the
cheap-hardware and r/unixporn terminal look) and **Graphite** (a cool
neutral for people who want no warmth at all).

Cut (not clearly better than what they would replace or than a look above):
**Mint Slate** (generic in the scene), **Ember Paper** and **Ember Paper
Light** (the serif clock is the only distinctive part; Hearth and Linen do
warm-dark and warm-light better), **Monolith** (Matte Ink covers cheap
hardware with more character), **Daylight** (Linen is the better light look).
They stay in the lab as presets, because the research asked for them.

Range covered by the set (counting Linen and Frostline as successors in
waiting): dark (Hearth, Sumi, Afterglow, Frostline) and light (Linen); calm (Hearth, Linen) and expressive (Afterglow, Frostline);
illustrated (Sumi) and graphic (Matte Ink's halftone sun, Hearth's light
columns); cheap hardware (Matte Ink: no radius, no shadow, no translucency,
mono text).

## The scoot signature

Elements every flagship shares, so a screenshot reads as scoot without a
logo. Each is cheap because it touches few pixels, or none per frame.

- **Columns of light.** Hearth and Linen's wallpapers are soft vertical
  columns at the strip's own proportions. Baked into the wallpaper: free.
- **Column minimap** (`gap:column-minimap`, free). A slim map of the strip
  in the bar: columns at their widths, the viewport outlined, the focused
  column in the accent. A handful of rects, redrawn only when the strip
  changes.
- **Parallax strip** (`gap:wallpaper-parallax`, cheap). The wallpaper moves
  at 0.15× the column scroll: an integer-offset blit of a slightly wider
  wallpaper, only while the strip already scrolls.
- **Lit ring** (`gap:ring-glow`, cheap). The focus ring plus a 1 px inner
  line and a soft bloom of the ring color. Built into the ring strips on
  focus change, one window at a time.
- **Source-aware notifications** (`gap:notify-origin`, free). A tiny strip
  glyph in the card header marks the sender's column; a click scrolls there.
- **Agent presence** (`gap:agent-presence`, cheap). While an AI agent
  drives the desktop: an agent-colored ring and "Agent" tag on the window it
  acts on, a second cursor with a label, and a bar chip saying what it is
  doing. Present only while an agent session is live.
- **One app, one color** (`gap:app-accents`, free). An OKLCH hash of the app
  name colors its launcher tile and its notification badge.
- **One shape language.** Status and inputs are capsules (bar, launcher
  field, notification pill, agent chip); content is a rounded rectangle
  whose nested radii are concentric (`gap:concentric-radii`, free); the
  floating bar sits half a window gap from the top and aligns its sides
  with the windows.

## Flagships

### Hearth

Warm graphite. Near-black warm neutrals, one clay accent (`#d97a54`) used
for the focus ring and the active workspace only, Inter at 14 px in the bar
and 16 px in the launcher and cards, a capsule bar half a gap from the top.

- Palette: background `#1c1b1a`, surface `#262524`, text `#ece8e1`, dim
  `#9a948b`, accent `#d97a54`, agent `#7aa7ff`.
- Native: floating capsule bar (height 36, radius 18, margin 8/16), 1 px
  inactive window rings in `#302e2b`, 2 px clay focus ring, launcher with a
  quiet 2 px border, 1 px notification borders, radius 20 cards, spring
  motion.
- Gap effects: bar-islands (cheap), hairline (cheap), top-highlight (cheap),
  surface-levels and alpha-states (free), continuous-corners (cheap),
  concentric-radii (free), aa-window-corners (moderate: the staircase is the
  most visible tell, and only 4·r² pixels per window are masked),
  font-weights 500 (moderate engineering, zero per frame), tracking and
  tabular-nums (free), launcher-hints (free), launcher-scrim 0.25 (moderate,
  one full-output OVER at open), hover-transition (cheap), the signature
  set, notify-header-card (free), color-emoji (moderate, notify time only).
- A Mac user recognizes: the bar at the top with the clock at the right, a
  centered launcher on ⌘ Space with a large field, notifications top right.
  They gain: scrolling columns with a minimap, the lit ring, agent presence,
  and a desktop that runs smoothly with no GPU.
- A Hyprland/Omarchy user recognizes: tiled windows, tasteful gaps and a 2 px
  ring, one file theming bar, launcher, cards, ring and terminal. They gain:
  columns instead of static tiles, the minimap, source-aware notifications,
  and nothing that needs blur.
- To ship: Inter in the font set; `bar-islands` or keep the span capsule;
  `concentric-radii`, `aa-window-corners`, `notify-header-card`. Ready
  natively today as a look plus the example desktop.

### Linen

The light flagship. Warm white windows on a luminous dawn wallpaper with
columns of daylight, a white capsule bar, 1 px hairline rings on every
window (native: `ring-inactive-width = 1`), a deep clay accent (`#b5502c`,
4.5:1 for white text). Pairs with Hearth for a day/night switch.

- Gap effects: as Hearth, minus the scrim and the top highlight (invisible
  on white), plus window-shadow soft (moderate: light mode needs depth
  between white windows; floating-only in real scoot would be cheaper).
- A Mac user recognizes: a calm light desktop with soft depth. They gain: the
  same columns, minimap and agent presence as Hearth.
- A Hyprland/Omarchy user recognizes: a Flexoki/Rosé Pine Dawn-grade light
  theme. They gain: a light look that is not an afterthought, with the same
  structure as its dark twin.
- To ship: as Hearth, plus `window-shadow` if the depth is wanted.

### Afterglow

The wallpaper owns one gradient, lavender to coral to amber
([`gradient.json`](src/looks/afterglow/gradient.json)), with film grain.
The accent is computed from it (`accentFromGradient`, pinned by a test), so
the ring, the active workspace, launcher matches and the agent's lavender
all belong to the picture. Dark cards float on it with 24 px gaps.

- Native: a full-width capsule bar at opacity 0.8 (flat translucency, the
  shipped default's cost class).
- Gap effects: wallpaper-preblur (cheap: a pre-blurred wallpaper under the
  bar, exact because the bar only covers wallpaper, and cheaper per frame
  than flat translucency), plus Hearth's set.
- A Mac user recognizes: a vivid wallpaper behind calm dark windows. They
  gain: an accent that follows the wallpaper, columns, minimap.
- A Hyprland/Omarchy user recognizes: a hero-wallpaper look with the palette
  pulled from the picture. They gain: the derivation is exact and tested, not
  pywal guesswork, and the bar glass costs nothing at runtime.
- To ship: `procedural-wallpaper` or the WebP, `wallpaper-preblur`, the
  signature set.

## Alternates and concepts

| Look | Mood | Palette | Gap effects (cost) | To ship |
|---|---|---|---|---|
| **Sumi** | Ink wash, wabi-sabi | `#1f1f28`, paper `#dcd7ba`, gold `#c0a36e`, hanko `#c34043` | display-font (free), continuous-corners (cheap), signature set; `bar-vertical` named but not drawn | Native today (terminal alpha 0.9 is a per-frame blend); the rail needs `bar-vertical` |
| **Frostline** | Airy dusk glass | navy `#151b2e`, `#f4f6fb`, `#8fb8ff` | wallpaper-preblur (cheap), hairline 14% and top-highlight 22% (cheap), continuous-corners, concentric, scrim (moderate), signature set | `wallpaper-preblur`, `inner-highlight` |
| **Matte Ink** | Stealth, mono, square | `#121212`, `#bebebe`, amber `#e68e0d` | scrim 0.5 (moderate), hints (free), minimap, notify-origin | Native today; the cheapest look with character |
| **Graphite** | Linear-grade neutral | `#0f1011`, `#f7f8f8`, indigo `#7170ff` | surface-levels, hairline, top-highlight, alpha-states, workspace-underline, font-weights 510, tracking, tabular, hints, minimap, ring-glow | Inter; `font-weights` for the 510 weight |
| Ember Paper | Editorial warm dark | `#14120b`, `#edecec`, `#f54e00` | bar-island (free), display-font Fraunces (free), hairline | Cut |
| Ember Paper Light | Its light twin | `#f7f7f4`, `#26251e`, `#c93f00` | as Ember Paper | Cut |
| Mint Slate | Nuxt docs clean | slate `#0f172b`, `#e2e8f0`, `#00dc82` | surface-levels, hairline, alpha-states, font-weights, hints | Cut |
| Monolith | One slab | `#181818`, `#d6d6dd`, caret blue `#228df2` | surface-levels, hairline | Cut |
| Daylight | Flexoki paper | `#fffcf0`, `#100f0f`, `#205ea6` | hairline, surface-levels, alpha-states | Cut |

For r/unixporn: **Matte Ink** is the terminal-heavy, tiled, crisp-border
look (2 px amber ring shared with the launcher and cards, 6 px gaps, mono
everywhere, a halftone sun); **Sumi** is the Omarchy-palette homage
(Kanagawa) with the scoot signature on top. Hyprland users recognize both
grammars; they gain columns, the minimap and agent presence, and neither
look needs blur, shadows under tiles or animations to look finished.

## Notifications

Every lab look uses Hokum's header-first card (`gap:notify-header-card`,
spec in `src/tokens/notify.ts`, after github.com/anomalyco/hokum, MIT): 400
wide, radius 20 (the look's own radius when smaller, so Matte Ink stays
square), padding 16, a 20 px header (app badge, name, absolute time, close),
a 13/20 title at weight 550 (Bold natively), quiet 26 px buttons, a 1 px
hairline (1 px urgent for critical, with a warning tile), one shadow layer,
per-app OKLCH accents and a "N more · Clear all" pill. Natively the same
looks set `width_px = 400`, `border_px = 1` and radius 20, so today's card
already moves toward it.

## Honest gaps to the bar

- The scene is terminal-heavy; what makes a desktop beautiful in daily use
  (real app content, icons) is outside a look's control.
- Opaque terminals are a deliberate CPU choice. The shipped looks show their
  art through translucent terminals; the new ones show it in the gaps, which
  is less dramatic in a dense workspace.
- Continuous corners, AA window corners, medium weights and kerning are the
  biggest remaining quality tells, and all need scootui or compositor work.
- Launcher icons are letter tiles in the lab; real scootlaunch draws icon
  theme icons, which would change the launcher's character more than any
  token here.
- The capture machine has no color emoji font, so the `gap:color-emoji`
  sample (☕ in the build card) renders as a small monochrome glyph in the
  screenshots.
- A three-seed repaint (for example Tokyo Night's `#1a1b26` / `#7aa2f7` on
  Hearth) recolors every surface at once, but keeps Hearth's ember
  wallpaper, which then clashes; a seeded look needs its own wallpaper.
