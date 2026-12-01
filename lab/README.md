# scoot design lab

A web recreation of the scoot desktop and its apps, drawn from a look's
tokens, for designing new looks before writing any Rust. It reads the eight
shipped looks straight from `../looks/*/` (`look.toml`, the wallpaper and its
`wallpaper.scene.json`) and their example desktops from `../docs/examples/`,
so those presets are the shipped files (six flagships first). A new
proposal goes in `src/looks/<name>/` with its desktop files beside it, and
ships by moving to `../looks/`. [LOOKS.md](LOOKS.md) describes each look.

```sh
cd lab
pnpm install
pnpm dev          # http://localhost:5173
pnpm test         # vitest: tokens, derivations, contrast, seeds, layout math
pnpm typecheck
pnpm build        # static site in dist/
NODE_PATH=<dir with playwright> node scripts/wallpapers.cjs [name ...] [--sizes DIR]
                  # rasterize ../looks/*/wallpaper.scene.json to wallpaper.webp
                  # at 2560x1440 (--sizes also writes 1080p and 4K and prints sizes)
NODE_PATH=<dir with playwright> node scripts/wallpapers.cjs --scenes DIR [scene ...] [--looks afterglow,linen]
                  # bake the scene library (src/scenes/) under each look to
                  # DIR/<scene>-<look>.webp at 2560x1440
NODE_PATH=<dir with playwright> node scripts/gl-determinism.cjs [scene ...]
                  # render the library scenes three times and fail unless every
                  # GL layer's pixels and every WebP are identical
python3 scripts/look-leaves.py [--check] [name ...]
                  # derive each look's apps/ leaves (helix, nvim, btop, starship)
                  # and its docs/examples/ app files (foot, helix, btop, starship,
                  # ReGreet) from its look.toml; --check fails on a stale file
                  # (pnpm test runs it). Needs Python 3.11+.

# Parity with the real validator (CI runs this):
cargo build -p scoot-look
SCOOT_LOOK_BIN=../target/debug/scoot-look pnpm parity
```

The lab ports `scoot-look validate`'s rules, so a look it calls valid should
validate in scoot too. `pnpm parity` checks that: it runs both over the
shipped looks, any proposals in `src/looks/`, seed-generated looks and a list
of edge cases ([`tests/fixtures.ts`](tests/fixtures.ts)) and fails when their verdicts
differ. A look unlike any of those can still disagree; `scoot-look validate`
is the authority.

## What it shows

- **The desktop** at a virtual 1920×1080 or 1280×800 output: scootbg
  wallpaper modes, scrolling columns with the compositor's gaps, focus rings
  (outside the window, clamped to gap/2) and staircase corners, scootbar
  with every module kind and its popups, scootlaunch, a scootnotify stack and
  its notification center (`lab.setCenter({ open, variant, dnd, collapsed,
  focus, empty })`; the bell is placed on the example bar while it is on), the
  wob OSD and the swaylock-effects lock screen. Geometry follows the Rust
  sources (`scoot-core` layout math, `scootlaunch/src/layout.rs`,
  `scootnotify/src/view/layout.rs`, `scootui/src/popup/layout.rs`).
- **The editor**: every look leaf with scoot's names, types, ranges and
  fallbacks; per-app keys (`apps.<app>`, the scoot-look allowlist); the
  desktop config around a look (gap, bar geometry, animation), which is user
  config and never exported in look.toml; a three-seed generator (base,
  accent, contrast in OKLCH); WCAG and APCA contrast per pair, with scoot's
  refusing pairs marked; look.toml import and export; A/B compare.
  Switching looks keeps your edits to each one (the look menu shows
  "edited"); Revert drops them.
- **Keyboard** (Alt stands in for Super): Alt+h/l focus column, Alt+j/k focus
  window, Alt+Shift+h/l move column, Alt+1–9 workspace, Alt+r cycle width,
  Alt+Return terminal, Alt+q close, Alt+d launcher, Alt+Shift+t next look,
  Alt+Esc lock, Esc closes the launcher, popup or lock.

## The fidelity gate

Every effect the lab draws is either **native** (scootui or the compositor
draws it today) or **`gap:<id>`** (needs new work in scoot). Gap effects are
switched on by proposed `lab.*` tokens; `lab.gaps()` lists each with its
description and CPU cost. "scoot-native only" draws
native effects alone, so the picture is what ships; "aspirational" (the
default) also draws gap effects and badges each surface that uses one.

The lab and scoot change together (`CLAUDE.md`, "Lab == native"): a
native design decision lands in the lab's tokens and mocks in the same PR
as the crates, and `LAB_APPROXIMATIONS` in `src/fidelity.ts` names each
place the lab draws a native effect a little differently. The shared
tokens are pinned against their Rust sources: `tests/signature.test.ts`
reads `crates/scoot-look/src/app_color.rs` (the app color) and the
notifier's layout, `tests/surface.test.ts` reads
`crates/scootui/src/surface.rs`.

Lab tokens never break a look: export writes them as trailing
`# lab.<key> = <json>` comments, which scoot ignores and import reads back.
A `# lab.` comment that is not a lab token, or has a bad value, is skipped
with a warning.

## Agent bridge

Two layers, both available from the page (`window.agent`, `window.lab`) and,
in a browser with WebMCP (`document.modelContext`), as tools:

- **ui-sdk's `createAgent()`**: every control is a ui-sdk component named by
  what it sets, so `agent.snapshot()`, `agent.query()` and `agent.act()`
  drive the page. Token fields are labelled with the token path; sections
  disambiguate (`"Palette > palette.accent"`). Over WebMCP these are
  ui-sdk's generic page tools (`snapshot`, `query`, `act`), not part of the
  lab's API: prefer the `lab_*` tools below, which validate their input and
  return the reason for a refusal.

  ```js
  await agent.act({ steps: [
    { ref: "Look", action: "setValue", args: ["Moonrise"] },
    { ref: "Palette > palette.accent", action: "setValue", args: ["#ff7a59"] },
    { ref: "scoot-native only", action: "setChecked", args: [true] },
    { ref: "Surface launcher", action: "setPressed", args: [true] },
  ] })
  ```

- **`lab`**, for whole-look work (also registered as WebMCP `lab_*` tools):

  | Call | Does |
  |---|---|
  | `lab.listLooks()` | shipped looks, and what slots a and b show |
  | `lab.applyLook(name, slot?, { fresh? })` | apply a shipped look to slot `a` or `b`; slot `a` keeps its edits as a draft and gets them back next time, `fresh: true` loads the shipped file |
  | `lab.revertLook()` | drop slot `a`'s edits |
  | `lab.setPhoto(photo)` | show the look over a photo: a test-set id (`busy`, `bright`, `dark`, `saturated`, `foggy`, `portrait`), an http(s) or `data:image/` link, or `null` for its own wallpaper |
  | `lab.exportLook(slot?)` | `{ toml, scene, nix, wallpaper, wallpaperFile }`: look.toml, the wallpaper scene JSON, look.nix (see [Use this look with Nix](#use-this-look-with-nix)), the wallpaper's file name and how to get its bytes |
  | `lab.importLook(toml, slot?)` | look.toml in; returns `errors` (refused) and `warnings` |
  | `lab.describeTokens()` | every settable path (look leaves, `apps.<app>.<key>`, `lab.*`, `desktop.*`) with its type, range or options and fallback; the palette roles and what each falls back to; the bundled fonts |
  | `lab.setToken(path, value, slot?)`, `lab.setTokens({...})` | `palette.accent`, `apps.scootbar.bar.padding`, `lab.hairline`, `desktop.layout.gap`; `null` unsets; refused values return the reason; a font the lab does not bundle is set but returns a warning (scoot uses it if fontconfig finds it, the lab draws a fallback) |
  | `lab.generateFromSeeds({ base, accent, contrast }, slot?)` | repaint from three seeds, keeping fonts, shape and wallpaper |
  | `await lab.lookFromImage({ file \| dataUrl, polarity?, name?, base?, slot? })` | a whole look from an image, as `scoot look new NAME --from-image PATH` makes it (see [Looks from an image](#looks-from-an-image)); WebMCP `lab_look_from_image` takes `dataUrl` |
  | `lab.toggleSurface(name, on?)`, `lab.setPopup(kind)` | wallpaper, windows, bar, popup, launcher, notifications, osd, lock, agent |
  | `lab.scene(action, index?)`, `lab.setNotifications(n)` | focus-left, focus-right, or workspace 0-3 (0: terminal, music, browser; 1: files, chat, editor; 2: calm; 3: dense); 1-4 notification cards |
  | `lab.setNotifyFan(on)` | fan the notification deck out (`lab.notify-direction = "deck"`), as the pointer on it does |
  | `lab.setNotifyHover(index)` | rest the pointer on notification card `index` (0 the newest, -1 none): the lift, "Go to …" and the close button |
  | `lab.setCenter({ open?, variant?, dnd?, collapsed?, focus?, empty? })` | the notification center mock: open it, `"sheet"` (native) or `"cards"`, do-not-disturb, collapsed apps, the focused row (an entry key, an app, `"clear"` or null), the empty state |
  | `lab.describeCatalog()`, `lab.wallpaperSchema()`, `lab.validateWallpaper(spec)` | the wallpaper primitives and style stages (`styleChain`), the scene spec's JSON Schema, a dry-run check (refused in a browser without WebGL2 when the scene has a shader or terrain3d layer or a `style` chain) |
  | `lab.listScenes()` | every scene to start from: each look's own and the [scene library](#the-scene-library)'s, with `gl: true` for one that needs WebGL2, and `webgl`: whether this page has it |
  | `lab.presetScene(name)` | a look's own scene spec, or a library scene's, to read and remix |
  | `lab.composeWallpaper(spec, slot?)`, `lab.generateLook(opts)`, `lab.critique(slot?)`, `lab.wallpaperFile(opts?)` | see [Designing with an agent](#designing-with-an-agent) |
  | `await lab.wallpaperIdMap({ spec?, slot?, width?, view? })` | a scene's [G-buffer](#the-g-buffer) as a PNG (`view: "color"`, the default, or `"raw"`), with every ID, its layer, type, sub-index count, depth span and share of the canvas; WebMCP `lab_wallpaper_id_map` |
  | `lab.setBadges(on)` | hide the gap badges for a clean capture |
  | `lab.setFidelity("native" \| "aspirational")` | the fidelity gate |
  | `lab.setOutput("1920x1080" \| "1280x800")`, `lab.compare(name \| null)`, `lab.setBarLayout("example" \| "all")` | stage |
  | `lab.snapshot()` | state as data: resolved palette, validation, contrast and APCA failures, gap ids set and drawn |
  | `lab.gaps()` | every gap id with its description and CPU cost |

  With agent-browser: `agent-browser open http://localhost:5173` then
  `agent-browser eval "lab.snapshot()"`.

  Every `lab.*` call returns `{ ok: false, error }` for a bad argument
  instead of throwing, in the page and over WebMCP.

## Looks from an image

The Look tab's **Make a look from an image…** button, `lab.lookFromImage`
and the `lab_look_from_image` tool build a look from a picture with the
same generator as `scoot look new NAME --from-image PATH`: palette, sixteen
terminal colors and the image as the wallpaper, every scoot contrast pair
passing, and a warning when the image is busy behind the bar. `base` (or
`from`, generateLook's name for it; the Look tab's **base** menu) names any
preset, shipped or lab, to start from, like `--base`: the look keeps that
look's fonts, bar shape and spacing, radii, effects, per-app keys, gap
tokens and desktop config, and only its palette (all thirteen roles),
terminal colors, wallpaper and per-app colors change. The base's colors
carry over by what they are (`carry` in
[`src/look-from-image.ts`](src/look-from-image.ts), `base.rs` in the
Rust): a palette color becomes the new role, a gray between background
and foreground stays a gray at the same place, anything else takes the
role whose base color it is closest to. A translucent surface's opacity is raised only as far as the new
text needs over any wallpaper (`floors` in
[`src/tokens/wallpaper-contrast.ts`](src/tokens/wallpaper-contrast.ts)). Unset, it starts
from afterglow for a dark image and linen for a light one, as the CLI does;
`base: null` (the menu's **none**, like `--no-base`) makes a complete look
with scoot's default structure. The port is
[`src/tokens/from-image.ts`](src/tokens/from-image.ts); the Rust is
`crates/scoot-look/src/from_image.rs`. Change both together.

Given the same pixels, the two produce the same palette.
`tests/fixtures/from-image/` holds pixel maps (the wallpapers of three
looks retired in 0.8 and afterglow's, as `scootbg sample-image` samples them, plus adversarial ones
made in [`tests/from-image-cases.ts`](tests/from-image-cases.ts)) and the
JSON `scoot-look from-pixels` printed for each. `pnpm test` checks the
port against that JSON; `pnpm parity` re-runs the binary so a stale
fixture fails in CI. After changing the generator, rewrite them:

```sh
cargo build -p scoot-look
SCOOT_LOOK_BIN=../target/debug/scoot-look node scripts/from-image-fixtures.mjs
```

In the page the browser decodes and samples the image (to at most 256 px a
side, area-averaged as scootbg does), so the same image can come out a
byte or two different from the CLI's. Two other differences: the lab names
the wallpaper `<name>.<ext>` (an upload named `wallpaper.png` would hide a
preset's own file), and the lab does not model `[state]`, which the CLI's
`look.toml` turns on (it changes no color: the generator holds the ladder's
pairs either way).

The export bundles the image's own bytes. The zip (File tab) and
`Download wallpaper` read an uploaded or preset image back as it is,
never re-encoded, so a JPEG stays a JPEG at full size. Uploads last one
page session; after a reload, upload the image again before exporting.

## Photo wallpapers

The **Photo** control (and `lab.setPhoto(idOrLink | null)`) shows the look
over a photo instead of its own wallpaper, as `scootbg set PHOTO` does:
one of the test set below, a file of your own, or an image link. Nothing
is uploaded; a file is read by the browser and shown from an object URL,
and only PNG, JPEG, GIF and WebP are taken.

The test set is six Unsplash photos chosen to stress the desktop:

| id | What it tests | Photo |
|---|---|---|
| `busy` | detail everywhere, neon on black | [Shibuya at night](https://unsplash.com/photos/busy-city-street-at-night-with-bright-neon-signs-wCRIiWd88wY) by [Janice Kwong](https://unsplash.com/@aobbj) |
| `bright` | a near-white sky behind the bar | [a white-sand cove](https://unsplash.com/photos/white-sand-beach-under-white-sky-pl0cB5CYpks) by [Itchy Feet](https://unsplash.com/@boredbanker) |
| `dark` | a dark, nearly colorless image | [snowy peaks under stars](https://unsplash.com/photos/snowy-mountains-under-a-starry-night-sky-SumjjLhysZM) by [Marek Piwnicki](https://unsplash.com/@marekpiwnicki) |
| `saturated` | vivid hues on white | [paint swirls in a glass orb](https://unsplash.com/photos/abstract-colorful-swirls-of-paint-in-a-glass-orb-u0GrQ-ir6Wo) by [Susan Wilkinson](https://unsplash.com/@susan_wilkinson) |
| `foggy` | low contrast, pale top, dark bottom | [evergreens in fog](https://unsplash.com/photos/a-foggy-forest-filled-with-lots-of-trees-tssW6xa6v1A) by [Cody Chan](https://unsplash.com/@cceee) |
| `portrait` | a portrait image cropped to fill a landscape screen | [a dark waterfall](https://unsplash.com/photos/photography-of-waterfalls-IwNtnIB8P3w) by [Annie Spratt](https://unsplash.com/@anniespratt) |

All six are under the [Unsplash License](https://unsplash.com/license)
(free use, no attribution required; credited here anyway). They are test
examples only: [`photos.json`](photos.json) pins each one's URL and
SHA-256, and nothing ships them (not `looks/`, not a release artifact,
not a Nix output, never a default). The lab loads them from Unsplash's
CDN when picked; `scripts/photo-wallpapers.sh` fetches them into
`~/.cache/scoot-lab/photos/<id>/photo.jpg`, each in its own fresh
directory, checked against its pin.

To see the zero-config desktop over each, and measure its text:

```sh
sh scripts/photo-wallpapers.sh
for id in busy bright dark saturated foggy portrait; do
  for look in afterglow linen from-image; do
    WALLPAPER=~/.cache/scoot-lab/photos/$id/photo.jpg MEASURE=1 \
      sh scripts/default-desktop-shot.sh $look /tmp/shots/$id
  done
done
node lab/scripts/photo-contrast.mjs /tmp/shots/*      # exits 1 on any failing ink or missing text
```

`photo-contrast.mjs` ([`src/photo/measure.ts`](src/photo/measure.ts))
measures each surface (bar, windows, cards, launcher, center) against the
pixels composited behind it: every surface is shot once with it and once
without, a per-tile fit of one against the other gives the backdrop under
each glyph (and the surface's real opacity), and each text color is held
to its bar (4.5:1 for `foreground`, 3:1 for the bar's quiet inks, 4.5:1
for `dim` on the floating surfaces) against the worst backdrop beside its
glyphs. It fails closed: a surface the run should have but does not (no bar,
an empty diff for the cards or the launcher, no center) fails, and so does a
surface that shows too little `foreground` text (at least 4 marks on the
bar, 20 on a window or the cards, 10 on the launcher and the center), since
text that fades into its backdrop stops being found at all. On a gradient (a card's app wash) the tile fit reads the backdrop
to within about 0.05 of a ratio.

The same runs measure the one gap. `gap-measure.mjs` prints, in logical
pixels, the bar's inset, the space under it, the gaps between and around
the windows, and the card stack's top and right inset (found on pixels:
the cards' own fill and hairline, never their shadow), and exits 1 when
any of them differ (the cards by more than 1 px: over a dark photo their
hairline and their shadow can read alike):

```sh
node lab/scripts/gap-measure.mjs /tmp/shots/busy
# afterglow: bar top 12, bar left 12, bar right 12, under bar 12, window left 12, ...
```

`GAP=16` on `default-desktop-shot.sh` writes `[layout] gap = 16` to the
run's scoot config, to compare a gap with the default.

## Designing with an agent

A wallpaper is a scene spec: plain JSON, layers of primitives (sky, ridges,
sun, spires, forest, aurora, halftone, water, a fragment shader, 3D
terrain, ...) whose colors are palette
roles (`horizon`, `near`, `accent`, `green`, ...) rather than hex values, so
the same scene re-themes with any look. `lab.presetScene(name)`
(`lab_preset_scene`) returns a preset's scene to read and remix;
`lab.wallpaperSchema()` (`lab_wallpaper_schema`) is the schema and
`lab.describeCatalog()` (`lab_describe_catalog`) the primitives with their
params, ranges and costs. Positions are fractions of the canvas or anchors:
`focus` (the middle of the third the scene's `composition` names),
`horizon`, and `bar` (the bottom of the bar band, which should stay calm).

`composition` is a top-level field: `"right"` (the default), `"left"` or
`"center"`, the third of the output the focal subject sits in. scoot opens
new columns from the left edge, so a right-third subject still shows with one
window open, a left-third subject shows on an empty workspace and is covered
by the first window, and a centered one is half covered by it. Put the
subject at `x: "focus"` and mirror the rest of the scene around it, so the
side the first window leaves open still has something to look at.

```json
{ "version": 1, "seed": 7, "composition": "left", "layers": [{ "type": "sky" }, { "type": "sun", "x": "focus" }] }
```

Limits keep a spec from stalling the page: at most 24 layers, 12 blurred
layers, 2 water layers, 2 WebGL layers and 3 filter layers (duotone,
pixelate, outline), an estimated 40,000 elements, and a raster cost
of 8.5 full-canvas filter passes (one Gaussian blur over the whole 1920x1080
canvas is one pass; eight canvas-sized blurs fit). Every layer costs what it
paints: each fill, gradient, pattern, mask and filter costs the share of the
canvas it covers. Blurs, drop shadows and noise textures cost most, then
masks (a pattern's fade and a sun's bands each mask the whole canvas), then
gradients and patterns over the whole canvas. A water layer's mirror
doubles the whole total before it. `lab.validateWallpaper` reports a spec's
`elements` and `raster`. Past a limit, the spec is refused with the reason,
and nothing changes.

What the page guarantees, measured in headless Chromium's software
rasterizer at 1080p on a 4 vCPU machine:

- **The cost is an upper bound.** Across 300 random valid specs and the
  worst cases found earlier, no spec took longer per pass than eight
  canvas-sized blobs (about 600 ms) do, within 1.08x; the slowest took
  0.95x their time. `lab/scripts/raster-fuzz.cjs` measures this. With
  shader and terrain3d layers on SwiftShader, on an 8 vCPU box at a load
  of 1.6 to 3.4, the worst found is about 1.18x, under the fuzz's 1.25
  bound: moderate steepness (`amp / scale` 2 to 3) at the highest
  `detail` the budget allows, under a low camera (amp 20 over scale 8,
  detail 212, height 0.1, fov 20, depth 200 measured 1.00 to 1.18x over 7
  runs). Shader layers at their most expensive measured 0.66 to 0.92x. A
  joint random search over the terrain's framing (camera height, depth,
  fov, horizon, plains, style, scale) checks this; the 2 s ceiling below is
  the backstop. SwiftShader spreads a draw over
  every core and the reference blur does not, so on a busy machine GL
  layers take relatively longer: at a load of 5 to 10 GL cases measured
  up to 1.4x and one sample 1.69x. The hard ceiling below holds either
  way. The flat, line-art and filter layers (fill, emblem, linework,
  duotone, pixelate, outline) were fitted the same way, on a 4 vCPU box at
  a load of 1 to 2.6: 200 random specs holding one or two of them
  (`STYLE=only`, two runs) measured at most 1.04x (a 12 px outline), and
  their costliest fixed cases (a 4 px pixelate with a full blur and dither,
  a 12 px outline, three filters stacked, hatched linework at 8 px) 0.15 to
  0.89x.
- **A hard ceiling backs it.** `lab.composeWallpaper` rasterizes the scene
  before applying it and times the draw. A draw over 2 s changes nothing
  and returns an error with the time it took; until the page reloads,
  `composeWallpaper` and `lab.generateLook` refuse that spec at once. The
  wallpaper on screen is never hidden: a slow raster while painting just
  finishes.
- **Reloads draw nothing.** Bitmaps are cached in the browser (IndexedDB),
  keyed by scene, palette, size and renderer version, so a reload paints the
  cached bitmap. With eight blobs saved, a reload showed the bitmap in
  0.8 s, against 1.6 s when it rasterized. The page draws a scene once, so
  switching workspaces does not redraw it. If IndexedDB is missing, blocked
  or does not answer within 0.3 s, the page stops using it for the session
  and draws instead.

A saved scene that is over the budget when the page loads (saved by an
older build) is dropped. Building the markup is guarded separately (8 MB or
2.5 s).

### WebGL layers: shader and terrain3d

Two layer types are drawn with WebGL2 (three.js) instead of SVG, into a
bitmap the size of the output that the scene embeds in the layer's place.
They compose like any layer: the layers before them show through their
transparent parts (a terrain's sky, a shader band's soft edges), the
layers after them paint on top, a water mirror reflects them, and the grain
covers them. scoot never runs them: the lab bakes them into the WebP.

- **`shader`**: a field from a curated program. `warp` (domain-warped
  noise: smoke, silk, marble), `contours` (topographic lines over warped
  noise) and `mesh` (a gradient mesh: one soft point per color).
  `colors` is a ramp of 2 to 5 roles; `scale`, `warp`, `octaves`,
  `angle`, `stretch` and `contrast` shape it, and `top`, `bottom` and
  `feather` limit it to a soft-edged band. Raw GLSL is not accepted (a
  `glsl` key is an unknown param): a shader's cost cannot be known before
  it runs, and a runaway loop stalls the GPU process or
  SwiftShader for seconds. A new effect is a new program in
  [`src/wallpaper/gl/programs.ts`](src/wallpaper/gl/programs.ts), costed
  like any primitive.
- **`terrain3d`**: a heightfield seen from a low camera: seeded ridged
  noise, flattened into `plains` near the camera and carved into a
  `valley` that runs toward `valleyAt` (the focus by default). `style` is
  `solid`, `wireframe` (a lit grid over a dim fill) or `contour` (height
  lines). The camera pitches so the flat ground's vanishing line falls at
  `horizon` (the scene's horizon by default), so a sun, glow or water
  anchored there lines up with the land. `low`, `high`, `snow`, `line`,
  `lit` and `fogColor` are roles; set `fogColor` to the sky's color at
  the horizon and the far range melts into it.

At most 2 GL layers per scene. Each costs, in the raster budget's
full-canvas passes: 1.4 for its bitmap (sizing the GL canvas, the readback
that forces the draw, painting it over the canvas), plus its draw. A shader
costs 0.22 per noise evaluation per pixel: its program's fixed shading
(warp 9, contours 10, mesh 6 evaluations) over the canvas and its octaves
(3 evaluations each for warp and contours, 2 for mesh) over the band it
covers, so a full-canvas warp at 6 octaves costs 7.5 and leaves room for
little else. A terrain costs 2 for its raster plus
3.2e-5 per vertex and 5e-7 per vertex and octave (twice with ridged noise),
times its overdraw: steep land (`amp` large for its `scale`) stands its
triangles up toward the camera, so the draw grows by 0.45 per unit of
`amp / scale` past 0.7 (the price is deliberately above what was measured:
at amp 40 over scale 2 it charges about 9.7 times the default's draw,
where one measurement drew about 6.5 times). A wireframe costs 1.2 times. The framing (camera height,
`horizon`, `depth`, `fov`, `plains`) gets no discount: measured together
with steep land, a framing that is cheap in one setting (a low horizon, a
shallow view) cost three times as much in another, so every terrain is
priced at the costliest framing found. With 8 ridged octaves, `detail` 330
(109,561 vertices) costs 8.0 and `detail` 400 is over the budget. `lab.describeCatalog()` lists each program's evaluations. The numbers
are measured in headless Chromium on SwiftShader, WebGL's software
renderer, which is how a box with no GPU runs it; on a GPU the same draws
take a few milliseconds. A program's first draw in a page session also
compiles it (0.1 to 0.4 s on SwiftShader), outside the estimate and the
ceiling.

The bitmaps are drawn before the raster and count toward the 2 s ceiling.
They are kept in memory by job (the layer's resolved params, colors, seed
and output size), so a scene renders again without drawing again, and
three.js loads with the first GL layer (a separate 534 kB chunk, 134 kB
gzipped), so a session that never draws one never downloads it.

The same scene always bakes to the same bytes in one Chromium build on one
machine (SwiftShader compiles shaders for the CPU it runs on, so another
machine or Chromium version can differ in the last bit):
`scripts/wallpapers.cjs` forces WebGL onto SwiftShader (and keeps the 2D
canvas on the CPU rasterizer, which leaves every shipped WebP's bytes
unchanged), the programs take no time or random input, and
`scripts/gl-determinism.cjs` checks it. In the page on a real GPU a layer
can differ in the last bit of a float from the bake (`gl-layers-on-a-gpu`
in [`src/fidelity.ts`](src/fidelity.ts)).

In a browser without WebGL2 (or with it turned off), `lab.validateWallpaper`,
`lab.composeWallpaper` and `lab.generateLook` refuse a scene with a GL layer
with one sentence saying so, and nothing changes. A GL scene the page would
paint live (a lab token) shows the look's own image or color instead. A layer
whose draw fails (a lost context) is refused the same way for the rest of the
session.

### Flat, duotone, line-art and pixel-art layers

Three layer types draw something new:

- **`fill`**: a flat field of one role over the canvas or a band of it
  (`top`, `bottom`). The saturated roles (`accent`, `accent-2`, `blue`,
  `red`, ...) make a bold flat ground; a second fill makes a ground band.
- **`emblem`**: one iconic subject in flat fills (`kind`: `sun`, `planet`,
  `peak`, `arch`, `wave`, `tree`, `sprout`), `size` design px, a `body`, a
  `detail` (the ring, snowcap, trunk, ...), a flat `highlight` and a hard
  `shadow` offset by `dx`, `dy` (no blur). It defaults to `x: "focus"`, so
  it lands in the third the `composition` names, and critique checks it as
  a subject.
- **`linework`**: the ridgelines of the nearest `ridges`, `lowpoly` or
  `dunes` layer before it as strokes, each with `hatch` fading parallel
  lines below it. With a `ground` role it first covers everything below in
  that color, and each nearer line hides the hatching behind it (an
  engraving); with `ground: "none"` it strokes over the picture. Widths are
  design px, so they scale with the output.

Three are filters: each transforms every layer listed before it (WebGL
layers included) the way a water mirror copies them, and the layers after
it draw on top unchanged. At most 3 per scene; they nest.

- **`duotone`**: the luma of everything below through a ramp of 2 to 4
  roles (two: a duotone; three or four: a tritone or more), `amount` mixing
  it with the picture.
- **`pixelate`**: square cells of about `cell` design px, rounded to whole
  output pixels (12 is 16 px on a 2560-wide output), so cells stay sharp and
  even at every size. `mode: "ramp"` quantizes each cell's luma to 2 to 8
  roles with a 4x4 Bayer `dither`; `mode: "color"` keeps each cell's color.
  `smooth` averages a cell before sampling it.
- **`outline`**: the edges between shapes (lightness and hue) as lines
  `weight` design px wide in the `line` role, on a flat `ground` role or,
  with `ground: "none"`, over the picture. Soft gradients under `threshold`
  draw nothing.

A ramp (duotone, pixelate) is ordered dark to light by each look's own
lightness when it renders, so a scene keeps its tones when a look flips
polarity (`invert` turns it over). `low` and `high` pick the luma range the
ramp spans; the validator refuses a `high` less than 0.05 above `low` (the
JSON Schema cannot say this). To make a duotone or pixel scene look the same under every
look, draw its picture in grays (`{ "mix": ["black", "white"], "t": ... }`)
and let only the filter's ramp name look roles: the library's Duotone
range and Pixel dusk do. `lab.describeCatalog()` lists a recipe per style
(`styles`) and the filters' costs (`filters`).

The three filters are separable steps by design: each takes only the
picture below it and palette roles, never a particular layer type, so they
map onto the post-process [style chain](#the-style-chain) (the top-level
`style` array) as steps, with these layers as presets of it. Two differences to
carry over: a filter here sits at a place in the stack, so layers after it
(stars, an accent sun) stay unfiltered, which a chain at the end of the
scene needs a scope or an "after" list to express; and the outline step's
params are named `line` and `weight` here.

All six are SVG (filters in sRGB, plain `feColorMatrix`,
`feComponentTransfer`, `feMorphology`, `feDisplacementMap`, floods and a
small BMP strip for pixelate's sampling map), so they bake into the WebP
like every other layer and need no WebGL. `scripts/gl-determinism.cjs`
checks every library scene, these included, bakes to the same bytes.

### The style chain

A scene can end with a top-level `style` array: post-process stages that
run over the whole raster after the SVG and its WebGL layers are drawn,
and before the grain. Each stage is a curated GLSL program with typed,
ranged params; a spec never carries GLSL, and an unknown stage or param is
refused. The runner is in place; no stage ships yet. Stages follow in
separate changes, and `lab.describeCatalog().styleChain` lists the ones
there are, each with its class, params, ranges, cost and an example.

```json
{ "version": 1, "seed": 5, "grain": 0, "layers": [{ "type": "sky" }], "style": [{ "type": "<stage>", "mix": 0.8 }] }
```

Every stage also takes:

| Param | Type, range | Default | Does |
|---|---|---|---|
| `mix` | number, 0..1 | 1 | how much of the stage shows over its input; 0 leaves the input unchanged |
| `quiet` | number, 0..1 | 0.6 | how far the stage's high-frequency work (a screen, hatching, grain, a dither) is turned down inside the bar band, so the bar stays calm; it fades out over 24 design px below the band |
| `region` | `{ top, bottom, feather }` | whole canvas | where the stage applies: `top` and `bottom` are positions (fractions or the `bar`, `horizon`, `focus` anchors, default 0 and 1), `feather` a soft edge in design px (0..400, default 0) |
| `layers` | `"solid"`, `"all"`, or a list of layer indices and layer types | everywhere | only where these layers are on top, per pixel from the [G-buffer](#the-g-buffer): `["sun"]`, `[2, "ridges"]`, `"solid"` (every layer that has an ID). `"all"` is the same as leaving it out |
| `exceptLayers` | `"solid"` or a list, as `layers` | none | everywhere except where these layers are on top: `exceptLayers: ["sun"]` keeps the sun clean. A stage takes `layers` or `exceptLayers`, not both |
| `note` | text, up to 200 characters | none | a comment; it changes the scene's hash like any key |

Colors are palette roles and lengths are design px, as in layers, so a
styled scene re-themes with any look and a 2560- and a 3840-wide bake are
the same picture.

The validator enforces these rules and never reorders a chain:

- **Class order.** Each stage has a class: 1 paint, 2 tone, 3 line,
  4 material, 5 lens, 6 print, 7 grain. Stages must appear in that order
  (equal classes in any order). A stage out of order is refused with the
  fix, for example ``style[2]: `outline` (line) comes after style[1] `film`
  (lens): the order is paint, tone, line, material, lens, print, grain;
  move `outline` before `film` ``.
- **One print stage** (class 6): two screens moiré.
- **One noise source.** At most one stage that adds noise (film grain, a
  dither), and none while the spec's top-level `grain` is over 0. `grain`
  defaults to 0.04, so a chain with a noise stage sets `"grain": 0`.
- **Size.** At most 6 stages and 12 shader passes. Consecutive point-wise
  stages share one pass, and point-wise stages right after a convolution
  stage join its last pass, so passes are usually fewer than stages.
- **Cost.** The chain counts toward the 8.5-pass raster budget: 0.45 for
  reading the raster and writing it back, plus 0.07 per texture tap per
  pixel over the canvas (each pass adds 2 taps for its draw; a pass at half
  scale costs a quarter). `lab.validateWallpaper` reports the total in
  `raster`, and an over-budget error says how much of it is the chain. A
  kernel in design px takes more taps at a larger output, so a 3840-wide
  export of a chain with a wide kernel can be refused where the 1920-wide
  one is not.

A styled scene needs WebGL2: it runs on the same three.js renderer as the
WebGL layers. Without WebGL2, `lab.validateWallpaper`,
`lab.composeWallpaper` and `lab.generateLook` refuse it with one sentence
and nothing changes. The live SVG preview does not show the chain; the
raster the lab paints and the baked WebP do (`style-chain-bake-only` in
[`src/fidelity.ts`](src/fidelity.ts)). The chain's time counts toward the
2 s ceiling, and the bitmap cache key includes the chain. A spec without
`style`, or with an empty one, keeps its hash, file name and bytes. A stage
whose shader fails to compile in this browser fails the raster with a
sentence naming the stage; nothing is painted, cached or baked.

Measured on SwiftShader (4 vCPU, headless Chromium, `scripts/style-check.cjs`),
the GPU part of a chain alone: one merged point-wise pass 25 to 28 ms at
1920x1080 and 95 to 113 ms at 3840x2160; a two-pass 7-tap box blur 94 ms
and 601 ms. Reading the canvas and writing it back adds about 10 ms at
1080p and 30 ms at 4K. At 4K one run raises the browser's peak memory by
196 MB (one point-wise pass) to 261 MB (four stages, three passes), against
33 MB for reading the canvas and writing it back alone; ten runs in a row
add 65 MB more in each case, less than the 95 MB the canvas round trip
alone adds over ten runs, so targets are reused rather than leaked.

#### The G-buffer

A stage that needs the scene's structure (an outline along layer edges, a
paper shadow under each layer) reads the G-buffer: the scene drawn a second
time in ID mode into one more RGBA8 image, the size of the output. Per pixel:

| Channel | Holds |
|---|---|
| R | the layer's index in `layers` + 1; 0 where no solid layer is |
| G | depth, 0 far to 255 near: the sky is 0; each later solid layer is a step nearer; a `ridges` or `waves` layer takes one step per band; `terrain3d` writes its true view depth inside its step |
| B | the sub-index inside the layer: a ridge or wave band, a tree of a forest, a spire, a facet, a building's walls, roof and each window |
| A | coverage: 255 where a solid layer is, 0 where none is |

Only solid layers write an ID: `sky`, `fill`, `ridges`, `lowpoly`, `peak`,
`spires`, `dunes`, `forest`, `cypresses`, `tree`, `building`, `emblem`,
`sun`, `crescent`, `water`, `waves` and `terrain3d`. A `fill` or `waves`
layer under 0.5 opacity is a tint and writes none. Light and marks write
none (`glow`, `blob`, `stars`, `birds`, `halftone`, `columns`, `aurora`,
`rings`, `pattern`, `texture`, `shader`, `shadowed`, `linework`), so a faint
pattern never claims the canvas, and the filters (`duotone`, `pixelate`,
`outline`) leave the IDs below them as they are. In ID mode a solid layer
draws flat: its light is off (a sun's halo and print dots, a ridge's mist,
a spire's rim, a cabin's window glow, a water layer's mirror), gradients,
opacity and filters are gone, and nothing is anti-aliased, so an edge pixel
holds one ID, never a blend of two. `lab.describeCatalog().styleChain.gbuffer`
lists every layer type's class.

`layers` and `exceptLayers` scope any stage by it, and
`lab.wallpaperIdMap()` (`lab_wallpaper_id_map`) draws it for any scene, as a
false-color view (a hue per layer, lighter nearer, a dark line at every
edge) or as the raw bytes, with every ID and the share of the canvas it
covers. Look at it before scoping a stage.

A chain that reads the G-buffer costs more: 0.8 passes plus
the scene's solid layers priced again by the layer model, without their
light or mirror; a `terrain3d` reuses its mesh and costs its fixed part
and its raster. A scene with heavy solid layers can have no room for one.

Measured on SwiftShader (4 vCPU shared with other browsers, load 3 to 5,
`scripts/gbuffer-check.cjs`): the G-buffer adds 32 to 78 ms to a chain at
1920x1080 (about 40 ms for most scenes; drawing, reading and resolving the ID
raster is 22 to 52 ms of it) and 133 to 282 ms at 3840x2160. A `terrain3d`'s
ID draw takes 30 to 57 ms with its mesh kept. At 4K it raises the browser's
peak memory by about 100 MB (295 MB against 195 MB for the same chain
without it).

> **Symptom:** `style[0].layers[0]: layers[1] is a glow, which writes no ID`.
> A scope names only solid layers. Name the layer under the glow, or use
> `exceptLayers` to leave the solid layers around it out.

#### Adding a style stage

1. Write `src/wallpaper/chain/stages/<type>.ts` exporting a `StageDef`
   (`src/wallpaper/chain/types.ts`), and add it to `SHIPPED_STAGES` in
   `src/wallpaper/chain/stages/index.ts`. The registry checks the
   definition at startup.
2. Declare `type` (camelCase), `class` (1 to 7, or a function of the
   params when a param moves it), `help`, `params` (the same `ParamDef`
   kinds as a layer's; colors are roles), `example`, and `addsNoise` if
   it adds grain or a dither. Do not declare `mix`, `quiet`, `region`,
   `layers` or `exceptLayers`: the runner owns them.
3. A **point-wise** stage (`kind: "point"`) gives `taps(params, k)` and
   GLSL that defines `vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf)`:
   `c` is the color so far (sRGB 0..1), `p` the pixel in design px, `ip`
   the output pixel, `hf` the quiet weight. Multiply every high-frequency
   term by `hf`. A **convolution** stage (`kind: "convolution"`) gives
   `passes(params, k)`: each pass a `scale` (1, 0.5 or 0.25; the last at
   1), its `taps`, the earlier passes it `reads`, and GLSL defining
   `vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf)` that samples `$src`,
   `$in` or `$p0`... with `tap()` (exact) or `tapUv()` (bilinear). Taps
   may grow with `k`; the number of passes must not (the planner refuses a
   stage whose pass count changes with the output size).
4. Prefix every top-level name the stage declares with `$`: uniforms,
   helper functions, constants (the runner renames them per pass, so two
   stages, or one stage twice, share a pass without colliding; the
   registry refuses a bare name). `uniforms(params, ctx)` returns a value for each `$` uniform
   by its bare name; scale lengths by `ctx.k` and resolve colors with
   `ctx.color`. `$seed` (uint) is the stage's seed: the spec's seed plus
   7919 times its place in the chain plus one. Use the prelude's `sHash`
   for noise, integer pixel coordinates, constant loop bounds, and no
   clock.
5. A stage that reads the [G-buffer](#the-g-buffer) declares `gbuffer:
   true`, and its GLSL gets these from the prelude, each at a
   full-resolution pixel (a pass at another scale converts its `uv` with
   `gAt(uv)`): `gId(ip)` (the ID, R decoded by rounding), `gDepth(ip)`
   (0 far to 1 near), `gSub(ip)`, `gCover(ip)`, `gKey(ip)` (ID and
   sub-index in one int), `gEdge(ip, r)` (1 where a pixel `r` px away in
   any of 8 directions holds another layer or sub-index) and
   `gLayerEdge(ip, r)` (another layer only), and `gTexel(ip)` for the raw
   texel. A G-buffer read counts as a tap. The G-buffer comes from the
   scene, never from a stage's output: a stage that moves color (a print's
   misregistration) does not move it.
6. Declare honest `taps`: they price the stage. Run
   `CHAIN=only scripts/raster-fuzz.cjs`: its random chains draw from every
   registered stage with params across their ranges (`CHAIN=ids` for a
   stage that reads the G-buffer). Add the stage's costliest settings as
   `fuzz` (named `style` arrays; the fuzz runs each over a plain sky as the
   fixed case `<type>:<name>`). Run `scripts/gl-determinism.cjs` on a scene
   that uses it.
7. Test it in its own file under `tests/` (the fixture stages in
   `tests/chain/fixture-stages.ts` show the shapes), and run
   `scripts/style-check.cjs` (it compiles every registered stage twice in
   one chain), and `scripts/gbuffer-check.cjs` for a stage that reads the
   G-buffer.

### The scene library

Wallpapers that belong to no look live in
[`src/scenes/<name>.scene.json`](src/scenes/). They name only roles, so
each re-themes with whatever look applies it. `lab.listScenes()` lists them
after the looks' own scenes, `lab.presetScene(name)` returns one, and the
File tab's **Generate wallpaper** menu offers them. Composing one into a
look and exporting it is how it reaches scoot, as that look's WebP;
`node scripts/wallpapers.cjs --scenes DIR` bakes each under afterglow and
linen. [LOOKS.md](LOOKS.md#the-scene-library) describes the nine there today.

A typical session (WebMCP tool names in brackets):

```js
lab.describeTokens()                     // [lab_describe_tokens] every token path, palette roles, bundled fonts
lab.describeCatalog()                    // [lab_describe_catalog] primitives, params, ranges, costs, examples
lab.presetScene("hearth")                // [lab_preset_scene] a worked example to remix
lab.generateLook({                       // [lab_generate_look] a whole look in slot a
  seeds: { base: "#14161c", accent: "#e0a458", contrast: 65 },
  name: "harbor", title: "Harbor",
  wallpaperSpec: {
    version: 1, seed: 12, grain: 0.04, horizon: 0.7,
    layers: [
      { type: "sky", stops: [[0, "sky-top"], [0.6, "sky-mid"], [1, "horizon"]] },
      { type: "stars", count: 160, top: "bar", bottom: 0.5 },
      { type: "sun", x: "focus", y: { at: "horizon", d: -0.14 }, r: 150, bands: 5 },
      { type: "ridges", count: 4, amp: 110, roughness: 0.5, mist: 0.4 },
      { type: "water", y: "horizon", mirror: 0.4 },
    ],
  },
})
await lab.critique()                     // [lab_critique] everything to fix, as sentences in `issues`
lab.composeWallpaper({ ...spec, seed: 13 })  // [lab_compose_wallpaper] iterate on the scene
lab.setFidelity("native")                // [lab_set_fidelity] what ships today
lab.exportLook()                         // [lab_export_look] look.toml + scene JSON + look.nix
```

`generateLook` starts from a preset (`from`, default `afterglow` for dark
seeds and `linen` for light) and keeps its fonts, shape, effects, gap-effect
tokens and desktop config; its result lists what it kept in `inherited`.
`from: null` starts clean: scoot's default fonts and shape, no gap effects,
the default desktop, and no wallpaper unless you pass one. The look menu
shows the new look's title.

`critique()` lists every problem as a sentence in `issues`: invalid tokens,
WCAG and APCA failures, a busy bar band (luminance spread over 0.05), each
subject that is covered or off-screen, each subject a default layout hides,
and expensive gap effects. `wallpaper.layouts` checks the subjects against
the layouts scoot's default config gives a workspace (gap 12, new columns at
1/2 width from the left edge, under the look's bar): `empty`, `one-window`
and `two-columns`, each with its `visibleShare` and, per subject, `shown`
(the share of the subject's body nothing covers) and `visible` (half or
more). Each subject in `wallpaper.subjects` lists the layouts that hide it in
`hidden_in`. Two default columns fill the output (`coversAll`), so hiding a
subject there is reported but not an issue. Contrast is
checked twice: palette pairs, and the pairs as the scene draws them in both
fidelity modes (`contrast.drawn.native` and `.aspirational`): bar text over
the wallpaper behind it, the launcher's rows and selected row, popups and
notification cards, with per-app colors and surface opacity applied.
`gaps.costs` counts the CPU cost of what the current mode draws;
`gaps.setCosts` counts every gap effect the look sets.

To see the result, screenshot the stage (`agent-browser screenshot`, or the
`.frame` element), or call `lab.wallpaperFile({ type: "png", width: 960 })`
for the wallpaper alone.

### The wallpaper file

A composed look names its wallpaper `wallpaper-<hash>.webp`. That file is
`lab.wallpaperFile({ type: "webp", width: 1920 })` at the 1920×1080 output:
the scene rendered with its grain, WebP at quality 0.9 (`exportLook()`'s
`wallpaperFile` says the same). In the page the call returns `dataUrl`. Over
WebMCP, `lab_wallpaper_file` returns the base64 bytes in chunks of up to one
million characters: call it with `offset: 0`, then with `offset` set to the
returned `next` until `next` is null, and decode the joined `data`. At the
output's size the WebP reuses the bitmap baked by the last
`composeWallpaper` or `generateLook`, so that export draws nothing; for a
look you have not composed it draws the scene once. Other widths (2560 or 3840 for a larger output) and PNG
draw the scene once more, and a scene whose cost scaled by its pixels
passes the raster budget is refused: at 3840 a scene may cost at most a
quarter of the budget. The encode runs off the main thread.

## Use this look with Nix

The File tab's "Download bundle" writes `<name>.zip`, which holds
`scoot-looks/<name>/` with `look.toml`, the wallpaper, `wallpaper.scene.json`
and `look.nix`. Unzip it in the folder that holds your `home.nix`:

```sh
unzip ~/Downloads/<name>.zip -d ~/.config/home-manager
```

and import the module:

```nix
imports = [ ./scoot-looks/<name>/look.nix ];
```

`look.nix` turns on scoot and its desktop profile (`programs.scoot.enable`
and `programs.scoot.desktop.enable`: the bar, launcher and notifications),
adds the folder to `programs.scoot.looks`, makes it the default
(`programs.scoot.look`), and sets the desktop config the look was designed
with on the real options: `programs.scoot.settings.layout` and
`.animation`, `programs.scootbar.settings`, `programs.scootlaunch.settings`
and `programs.scootnotify.settings`. Every value is a `lib.mkDefault`, so
anything you set yourself wins: set `programs.scoot.desktop.enable = false`
to keep the look without the profile, and a list you set (bar modules,
column widths) replaces the look's instead of adding to it. Setting `looks`
replaces the default list, so add the shipped names you want to keep. foot's
alpha and the lab's proposed tokens are comments: they have no scoot option.

`scripts/check-nix-export.sh` checks exported bundles against the
repository's own modules (a parse, then a module evaluation with the stubs
`nix/tests.nix` uses, once alone and once under a user module that sets the
same keys); `NIX_EXPORT_CHECK=1 pnpm test` runs it on three looks.

## Layout

```
src/tokens/    schema (leaves, allowlist), grammar, validate, toml, resolve, color
               (WCAG, APCA, OKLCH), contrast, seeds, desktop, lab-ext, presets,
               notify (header-first card), app-color (one color per app, twin
               of scoot-look app_color.rs), surface (the shared surface tokens,
               twin of scootui surface.rs), wallpaper (gradient accents),
               describe (lab.describeTokens, bundled fonts)
src/looks/     proposals not yet shipped (none today): look.toml, desktop config, scene, wallpaper
src/wallpaper/ the wallpaper generator: svg (PRNG, noise, context), prims (drawing),
               palette (roles), catalog (primitives), spec (validator, schema), render,
               grain (baked grain, file names), library (the scene library), styles
               (fill, emblem, linework), emblems (the emblem shapes), filters
               (duotone, pixelate, outline);
               gl/: the WebGL layers (prims: shader and terrain3d, jobs, programs: the
               GLSL, terrain: the heightfield, draw: three.js, bitmaps: the page's cache)
src/scenes/    the scene library: <name>.scene.json
src/design.ts  compose, generate, critique and export (look.toml, scene, look.nix)
src/look-from-image.ts  lab.lookFromImage: decode, sample, build the look (tokens/from-image.ts: the generator)
scripts/       wallpapers.cjs (rasterize scene specs), bake.cjs (the bake's browser and
               GL drawing, shared), gl-determinism.cjs, raster-fuzz.cjs and
               raster-timing.cjs (the cost model's measurements), look-leaves.py (app
               files from a look's palette), check-nix-export.sh/.nix
src/scene/     Desktop, Wallpaper (+ wallpaper.ts), Strip, Window, clients/ (terminal,
               editor, btop, browser, files, music, chat), bar/, Launcher,
               NotifyStack, Osd, Lock, Badges; layout.ts and motion.ts (pure);
               drawn.ts (the contrast pairs the scene draws, the launcher's selected row)
src/editor/    the editor sheet and its tabs
src/agent.ts   createAgent, WebMCP, window.lab
src/fidelity.ts  gap ids, descriptions, CPU costs; NATIVE_EFFECTS; LAB_APPROXIMATIONS
               (where the lab draws a native effect slightly differently)
tests/         vitest
```

Icons are Material Design Icons paths (Apache-2.0) for the Nerd Font
codepoints the example bars name; fonts are Noto Sans Mono, Fira Code, Inter,
JetBrains Mono, IBM Plex Sans and Mono, and Fraunces (all OFL). The
notification card is scootnotify's own, inspired by Hokum
(github.com/anomalyco/hokum, MIT).
