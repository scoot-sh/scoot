# scoot design lab

A web recreation of the scoot desktop and its apps, drawn from a look's
tokens, for designing new looks before writing any Rust. It reads the eight
shipped looks straight from `../looks/*/` (`look.toml`, the wallpaper and its
`wallpaper.scene.json`) and their example desktops from `../docs/examples/`,
so those presets are the shipped files (six flagships first). A new
proposal goes in `src/looks/<name>/` with its desktop files beside it, and
ships by moving to `../looks/`. [LOOKS.md](LOOKS.md) describes each look.
The published build runs at [www.scoot.sh/lab/](https://www.scoot.sh/lab/)
(see [Hosted at /lab/](#hosted-at-lab)).

```sh
cd lab
pnpm install
pnpm dev          # http://localhost:5173
pnpm test         # vitest: tokens, derivations, contrast, seeds, layout math
pnpm typecheck
pnpm build        # static site in dist/
chromium=$(nix build --inputs-from .. nixpkgs#chromium --no-link --print-out-paths) &&
  export CHROME=$chromium/bin/chromium
                  # the bake's pinned Chromium (the flake's nixpkgs). In a git
                  # worktree, where nix may not read the flake, build chromium
                  # from the nixpkgs rev in flake.lock instead
node scripts/wallpapers.cjs [name ...] [--sizes DIR]
                  # rasterize ../looks/*/wallpaper.scene.json to wallpaper.webp
                  # at 2560x1440, with its manifest wallpaper.bake.json, and
                  # each variant (but a season one) to wallpaper.<variant>.webp,
                  # and each other shape in the scene's outputs.aspects
                  # to wallpaper.21x9.webp, wallpaper.<variant>.21x9.webp
                  # (--sizes also writes 1080p and 4K and prints sizes)
node scripts/wallpapers.cjs --scenes DIR [scene ...] [--looks afterglow,linen]
                  # bake the scene library (src/scenes/) under each look to
                  # DIR/<scene>-<look>.webp (and .bake.json) at 2560x1440
node scripts/gl-determinism.cjs [scene ...]
                  # render the library scenes three times and fail unless every
                  # GL layer's pixels and every WebP are identical, and unless
                  # each directly composited scene looks like its GL layers
                  # embedded losslessly
NODE_PATH=<dir with playwright> node scripts/transition-strips.cjs OUT_DIR [URL] [--photos DIR]
                  # filmstrips of the wallpaper transitions (lab.transition) against
                  # a running dev server: full-size frames and a 2x2 sheet each
node scripts/verify-bakes.cjs [name ...] [--write]
                  # re-bake the shipped wallpapers and check them against their
                  # manifests (see "Determinism" below)
                  # all three bake scripts take --max-ms N (a job running longer
                  # fails the run) and --max-mb N (a scene whose page buffers
                  # would pass N MB is refused before it draws); a manifest's
                  # memory records the estimate and the measured peak resident
                  # memory of the browser's renderer and GPU processes
NODE_PATH=<dir with playwright> node scripts/grooves-alias.cjs [N] [--seed S]
                  # draw random grooves layers at 720p to 4K and fail unless
                  # every size matches 4K on a 320x180 grid (no moire)
python3 scripts/look-leaves.py [--check] [name ...]
                  # derive each look's apps/ leaves (helix, nvim, btop, starship)
                  # and its docs/examples/ app files (foot, helix, btop, starship,
                  # ReGreet) from its look.toml; --check fails on a stale file
                  # (pnpm test runs it). Needs Python 3.11+.
node scripts/asset-intake.mjs --id ID --source SRC --file PATH --url URL
                  # bring one CC0/MIT mesh into assets/ (see "Assets")
node scripts/check-assets.mjs
                  # the assets/ provenance gate CI runs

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

## Hosted at /lab/

The docs site serves the lab at `/lab/`, built by `nix/design-lab.nix`
(`nix build .#docs-site.lab` builds it alone) and copied into the site by
`nix/docs-site.nix`. `base: "./"` in `vite.config.ts` makes every URL in
the bundle relative, so it works under any path; nothing in it needs the dev
server (the agent bridge, WebMCP, the bitmap cache and the export run in the
page).

The bundle is public. `scripts/check-bundle.mjs DIST LOOKS_DIR...` (run
by the Nix build and the CI `lab` job) fails on any file outside an
allowlist: the page, `THIRD-PARTY-LICENSES.txt`, JS, CSS, fonts, and a
look's or proposal's own wallpaper. A `.md`, a source map, a `reference/`
or `research/` directory, an SVG file, a photo that is no look's wallpaper
or an image inlined as base64 fails it. Keep internal notes, reference
screenshots and third-party images out of `src/` and out of a `public/`
directory. The same script checks the page's origin-trial tokens (see
[The origin trial token](#the-origin-trial-token)). `vite-licenses.ts`
writes `THIRD-PARTY-LICENSES.txt` with the license of every npm package in
the bundle.

To build and check the bundle by hand:

```sh
cd lab
pnpm exec vite build
node scripts/check-bundle.mjs dist ../looks src/looks
```

`tests/bundle.test.ts` pins the gate on planted files. After a change to
`pnpm-lock.yaml`, run `scripts/update-pnpm-deps-hash` (Linux) to update the
pin in `nix/design-lab.nix`.

## What it shows

- **The desktop** at a virtual 1920×1080 or 1280×800 output: scootbg
  wallpaper modes, scrolling columns with the compositor's gaps, focus rings
  (outside the window, clamped to gap/2) with the focused ring's glow
  (`shape.ring-glow`) and staircase corners, scootbar with every module
  kind and its popups, scootlaunch, the Alt+Tab window switcher, a
  scootnotify stack and its notification center, the wob OSD and
  scootlock's lock screen (both modes, its text opposite the wallpaper's
  subject; the card and column directions, and a photo's left side, in
  aspirational mode only). Geometry follows the Rust sources
  (`scoot-core` layout math, `scootlaunch/src/layout.rs`,
  `scootnotify/src/view/layout.rs`, `scootui/src/popup/layout.rs`). The
  **Greeter** surface replaces the desktop with scootgreet's login screen,
  a lab-only mock (`gap:greeter`; see [LOOKS.md](LOOKS.md#the-greeter)).
  [LOOKS.md](LOOKS.md) describes each surface's design.
- **The auth kit** (the **Auth kit** surface): the lock screen's and
  greeter's components ([`src/scene/auth/`](src/scene/auth/), from the
  [UX brief](https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf)):
  a sheet of every component in every state, and live lock and greeter
  previews built only from the kit (type, Tab, Enter; eight characters
  unlock, three failures lock out). It solves the backdrop's scrim on the
  real blurred wallpaper and measures every text against the pixels behind
  it (`lab.authKitReport()`). Its tokens are `src/tokens/auth.ts`, pinned to
  `crates/scootui/src/surface/auth.rs` by `tests/auth.test.ts`; every
  component is a `gap:auth-*` until its native widget lands. Untrusted text
  (PAM's messages, names) goes through one sanitizer, `boundText` in
  `src/scene/auth/text.ts`, the twin of `scootui::bound_text`. The header's
  **Reduced motion** switch (or the page's `prefers-reduced-motion`) shows
  the reduced variants.
- **The editor**: every look leaf with scoot's names, types, ranges and
  fallbacks; per-app keys (`apps.<app>`, the scoot-look allowlist); the
  desktop config around a look (gap, bar geometry, animation), which is
  user config and never exported in look.toml; a three-seed generator
  (base, accent, contrast in OKLCH), which also makes a **New look**; a
  wallpaper generator (the **Generate** tab, see
  [Generating a wallpaper](#generating-a-wallpaper)); a scene JSON editor
  (the **Scene** tab: load, edit, **Validate**, **Apply to A** or **B**,
  **Map this scene** for its ID map); a bar designer (the **Bar** tab, see
  [Designing a bar](#designing-a-bar)); WCAG and APCA contrast per pair,
  with scoot's refusing pairs marked; look.toml import and export; and A/B
  compare. The **Editing** switch in the editor's head picks the slot the
  Look, Contrast, Apps, Gaps and File tabs edit; the Seeds, Generate, Scene
  and Bar tabs name the slot on each action instead. The Gaps tab plays
  wallpaper transitions on slot A.
- **Reference** (the last editor tab): the lab's read-only tools laid out
  for a person, one card each, with a **Copy JSON** of what the tool
  returns.
- **Surface options**: switching on the Greeter, Lock, Notifications, Auth
  kit or Look picker surface adds its options to a row under the header,
  each through the `window.lab` call its tool makes. Switching looks keeps
  your edits to each one (the look menu shows "edited"); Revert drops them.
  A field takes each valid value as you type; a refused value shows its
  reason under the field once you press Enter or leave it.
- **Keyboard** (Alt stands in for Super): Alt+h/l focus column, Alt+j/k
  focus window, Alt+Shift+h/l move column, Alt+1–9 workspace, Alt+r cycle
  width, Alt+Return terminal, Alt+q close, Alt+d launcher, Alt+Shift+t next
  look, Alt+Esc lock, Alt+Shift+p look picker. While the picker is open,
  a key a focused control in the header, editor or key hints handles itself
  stays with that control (`tests/keyboard-chrome.test.ts`); every other
  key drives the picker. Esc backs out of the innermost thing open.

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
`crates/scootui/src/surface.rs`, and `tests/bar-shape.test.ts` reads
`crates/scootbar/src/render/shape.rs` (the bar's shape and chrome numbers)
and the allowlist's `BAR_SHAPES`, `BAR_CHROMES` and `PILL_SHAPES`.

The bar mock draws scootbar's `bar.shape` (`span`, `islands`, `island`),
`bar.chrome` (`none`, `chips`, `separators`) and the workspaces
`pill-shape = "underline"` from the same keys the bar reads: a look's
`[apps.scootbar]` or the desktop's bar.toml (`desktop.bar.shape`,
`desktop.bar.chrome`, `desktop.bar.ws.pillShape`).

Lab tokens never break a look: export writes them as trailing
`# lab.<key> = <json>` comments, which scoot ignores and import reads back.
A `# lab.` comment that is not a lab token, or has a bad value, is skipped
with a warning. When a lab token's effect becomes native, import maps the
old comment onto the look's own key (the look's key wins) instead of
keeping it as a lab token.

## Agent bridge

Two layers, both available from the page (`window.agent`, `window.lab`) and,
in a browser with WebMCP (`document.modelContext`), as tools (see
[WebMCP](#webmcp)):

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
  | `lab.setToken(path, value, slot?)`, `lab.setTokens({...})` | `palette.accent`, `apps.scootbar.bar.padding`, `lab.hairline`, `desktop.layout.gap`; `null` unsets; a refused value returns the reason; a font the lab does not bundle is set with a warning (scoot uses it if fontconfig finds it, the lab draws a fallback) |
  | `await lab.generateFromSeeds({ base, accent, contrast }, slot?)` | repaint from three seeds, keeping fonts, shape and effects; a scene the slot shows is redrawn in the new colors, an image or solid color stays (`wallpaperNote` says which); see [Generating a wallpaper](#generating-a-wallpaper) |
  | `await lab.lookFromImage({ file \| dataUrl, polarity?, name?, base?, slot? })` | a whole look from an image, as `scoot look new NAME --from-image PATH` makes it (see [Looks from an image](#looks-from-an-image)); WebMCP `lab_look_from_image` takes `dataUrl` |
  | `lab.toggleSurface(name, on?)`, `lab.setPopup(kind)` | wallpaper, windows, bar, popup, launcher, switcher, notifications, center, osd, lock, greeter, agent, authkit |
  | `lab.scene(action, index?)`, `lab.setNotifications(n)` | focus-left, focus-right, or workspace 0-3 (0: terminal, music, browser; 1: files, chat, editor; 2: calm; 3: dense); 1-4 notification cards |
  | `lab.setAuthKit({ view?, state?, ... })` | show the auth kit (`view` `"sheet"`, `"lock"` or `"greeter"`) and drive its states; the options merge into its current state. The tool's schema lists them |
  | `lab.authKitReport()` | the auth kit's solved scrim and each text's contrast over the pixels behind it |
  | `lab.setReducedMotion(on)` | the lab's reduced-motion switch |
  | `lab.setNotifyFan(on)` | fan the notification deck out (`lab.notify-direction = "deck"`), as the pointer on it does |
  | `lab.setNotifyHover(index)` | rest the pointer on notification card `index` (0 the newest, -1 none): the lift, "Go to …" and the close button |
  | `lab.setCenter({ open?, variant?, ... })` | the notification center mock: its direction (see [LOOKS.md](LOOKS.md#notifications)), do-not-disturb, collapsed apps, focus, the pointer on an entry, the empty state, `icons` (the sample Power group's app icon on its tile) |
  | `lab.setGreeter({ open?, variant?, scenario?, ... })` | the login greeter mock (lab-only; see [LOOKS.md](LOOKS.md#the-greeter)): its direction, scenario, users, session, power confirm, lockout and PAM messages. A bad key changes nothing. Returns the settings and what they show (`view`) |
  | `lab.describeGreeter()` | the greeter's directions, scenarios, field states, options and bounds; `current` (setGreeter's keys, so it round-trips) and what it shows |
  | `lab.setLock({ open?, variant?, state?, ... })` | the lock screen mock (scootlock; `gap:lock-subject-side` and `gap:lock-directions` aspirational only; see [LOOKS.md](LOOKS.md#lock-screen)): its direction, the field's state, caps lock, layout, a PAM message, the user's display name, login and whether they have a picture, the focused or another output; refused input changes nothing |
  | `lab.setPicker({ open?, query?, focus?, wallpaper? })`, `lab.pickerAction(action)`, `lab.picker()` | the look picker, the twin of `scootlaunch --looks` (see [LOOKS.md](LOOKS.md#the-look-picker)): open, filter and focus it, press a key, read its state with every column's and row's rect. `geometry.ts` and `inks.ts` are ports of `geometry.rs` and `inks.rs`, pinned by `tests/picker.test.ts`; `scripts/picker-shots.mjs` takes screenshots and measures contrast |
  | `lab.describeCatalog()`, `lab.wallpaperSchema()`, `lab.validateWallpaper(spec)` | the wallpaper primitives and style stages (`styleChain`), the scene spec's JSON Schema, a dry-run check: errors (keep-clear included) or the normalized spec with `warnings` (refused in a browser without WebGL2 when the scene has a shader or terrain3d layer or a `style` chain) |
  | `lab.listScenes()` | every scene to start from: each look's own and the [scene library](#the-scene-library)'s, with `gl: true` for one that needs WebGL2, and `webgl`: whether this page has it |
  | `lab.presetScene(name)` | a look's own scene spec, or a library scene's, to read and remix |
  | `lab.composeWallpaper(spec, slot?)`, `lab.generateLook(opts)`, `lab.critique(slot?)`, `lab.wallpaperFile(opts?)` | see [Designing with an agent](#designing-with-an-agent) |
  | `await lab.transition({ kind?, from, to, t?, ... })`, `lab.seekTransition(t)` | play a wallpaper transition on slot A as scootbg draws it (`src/transition/field.ts`, twin `crates/scootbg/src/transition/field.rs`): `fade`, `wipe`, `grow`, `bloom`, `dawn`/`dusk` or `curtain`; without `kind`, the incoming look's own. `t` (eased progress) freezes a frame; without it, it plays. Also in the Gaps tab |
  | `await lab.wallpaperIdMap({ spec?, slot?, width?, view? })` | a scene's [G-buffer](#the-g-buffer) as a PNG (`view: "color"`, the default, or `"raw"`), with every ID, its layer, type, sub-index count, depth span and share of the canvas; WebMCP `lab_wallpaper_id_map` |
  | `await lab.preview({ slot?, width?, layout? })` | the whole desktop (the wallpaper, a default layout's windows, the bar) and the wallpaper alone as small PNGs, in native mode; see [The critique loop](#the-critique-loop) |
  | `await lab.sweep({ spec, seeds? \| param?, width?, images?, layout?, slot?, palette? })` | render a spec at up to 8 seeds, or 8 values of one parameter, and score each variant without applying any; see [The critique loop](#the-critique-loop) |
  | `lab.generateScene({ from \| spec, style?, shape?, hour?, seed?, slot?, pins? })` | the Generate tab's spec, validated and never applied; see [Generating a wallpaper](#generating-a-wallpaper) |
  | `lab.barSchema()`, `lab.validateBar(spec)` | the bar design's JSON Schema; a dry-run check: `errors` (each naming its field), coherence `warnings`, or the clean `design` |
  | `lab.generateBar({ seed, mood?, look? }, slot?)`, `lab.composeBar(spec, slot?)`, `lab.exportBar(slot?)` | a seeded bar design drawn in a slot, a design of your own drawn in a slot, and the slot's composed bar as bar.toml; see [Designing a bar](#designing-a-bar) |
  | `lab.setBadges(on)` | hide the gap badges for a clean capture |
  | `lab.setFidelity("native" \| "aspirational")` | the fidelity gate |
  | `lab.setOutput("1920x1080" \| "1280x800")`, `lab.compare(name \| null)`, `lab.setBarLayout("example" \| "all")` | stage |
  | `lab.snapshot()` | state as data: resolved palette, validation, contrast and APCA failures, gap ids set and drawn; `webmcp`, whether the browser took the tools (see [WebMCP](#webmcp)) |
  | `lab.gaps()` | every gap id with its description and CPU cost |

  With agent-browser: `agent-browser open http://localhost:5173` then
  `agent-browser webmcp invoke lab_snapshot '{}'`, or
  `agent-browser eval "lab.snapshot()"`.

  Every `lab.*` call returns `{ ok: false, error }` for a bad argument
  instead of throwing, in the page and over WebMCP.

## WebMCP

WebMCP lets an agent running in the browser call a page's tools directly.
The lab registers ui-sdk's `snapshot`, `query` and `act`, and a `lab_*`
tool for each `lab` call in the table above except the staging
calls (`setPhoto`, `setOutput`, `compare`, `setBarLayout`, `setPopup`,
`setCenter`, `setBadges`, `seekTransition`) and `getToken`/`setToken`
(use `lab_set_tokens`, and `lab_export_look` to read).

### Turn it on

WebMCP is experimental and only in Chrome (150 and later, through
`document.modelContext`), and only on a secure origin (https, or
`localhost`/`127.0.0.1`).

| Where | What to enable |
|---|---|
| Your own Chrome, any origin | `chrome://flags/#enable-webmcp-testing` set to Enabled, then relaunch Chrome |
| A Chrome you launch (Playwright, scripts) | the `--enable-features=WebMCP` switch |
| agent-browser | nothing: it turns WebMCP on in the Chrome it launches; `--no-webmcp` turns it off |
| www.scoot.sh/lab/ for every visitor | the WebMCP origin trial token, below. **None is set yet**, so visitors need the flag |

### Check that it worked

- `lab.snapshot().webmcp` (also in `lab_snapshot`): `"on"` when the browser
  took every tool, `"absent"` when the browser has no WebMCP,
  `"refused: <tool>: <error>"` when it rejected a registration (or timed
  out), and `"pending"` until the browser answers.
- When it is not `"on"`, the page logs one console warning that says why.
- In the page: `await document.modelContext.getTools()` lists every tool.
- With agent-browser: `agent-browser open <lab url>` names some of the
  page's tools (it cuts a long list), and `agent-browser webmcp list --json`
  lists all of them.

> **Symptom:** `lab.snapshot().webmcp` is `"absent"` on www.scoot.sh/lab/.
> No origin trial token is set yet. Enable the flag above.

### WebMCP or the accessibility tree

agent-browser can drive the lab two ways: through WebMCP
(`agent-browser webmcp invoke lab_generate_look '{...}'`), or through
the accessibility tree like any page (`snapshot`, `click`, `fill`).
Use WebMCP when it is on. One `lab_*` call does a whole step (seeds to a
palette, a scene spec to a wallpaper, a look to `look.toml`), validates
its input and returns the reason for a refusal. Driving the controls takes
many commands per step and can only reach what the editor shows. Use the
accessibility tree when `webmcp` is not `"on"`, or for what only the page
shows, like a screenshot of the stage. `agent-browser eval "lab.…()"`
reaches the same calls without WebMCP.

Tool results come back JSON-encoded (`executeTool` returns a string).
agent-browser refuses its whole WebMCP catalog when one tool's record
(name, description, schema) is over 256 KiB, so keep large schemas in
their own tool, as `lab_wallpaper_schema` does; `tests/webmcp.test.ts`
holds every record under 32 KiB.

### The origin trial token

To turn WebMCP on for every visitor to www.scoot.sh/lab/, the page needs a
token from Chrome's WebMCP origin trial (`trialEnds` in `origin-trial.mjs`
is its end). Getting one
needs a Google account, so a person does it:

1. Register `https://www.scoot.sh` at
   <https://developer.chrome.com/origintrials/#/view_trial/4163014905550602241>.
   If the site moves to another origin, register that one.
2. In `origin-trial.mjs`, set the WebMCP entry's `token` to the token and
   `expires` to its expiry date (`YYYY-MM-DD`).
3. Build (`pnpm build`) and run `node scripts/check-bundle.mjs dist ../looks src/looks`.

`vite.config.ts` writes a `<meta http-equiv="origin-trial">` tag for each
token into `index.html`, and `scripts/check-bundle.mjs` fails the bundle
when a token does not match its `origin-trial.mjs` entry. It warns within
30 days of the expiry. Renew the token before it expires, and at the
trial's end move to whatever Chrome ships.

### The browser check

`scripts/webmcp-check.cjs` runs the built lab in a real Chromium, with and
without WebMCP, and calls a few tools through `executeTool()`. CI's `lab`
job runs it with the flake's Chromium:

```sh
pnpm --dir lab build
CHROME=$(nix build --inputs-from . nixpkgs#chromium --no-link --print-out-paths)/bin/chromium \
  node lab/scripts/webmcp-check.cjs lab/dist
```

Without `CHROME`, it uses a `playwright` package with its own browser.

## Every tool gets a control

Every WebMCP tool the lab registers gets a control in the page that does
the same thing, and both meet the accessibility bar: a name that contains
the visible label, keyboard reach with a visible focus ring, and results
in a live region. A new tool lands with its control and its entry in
[`src/tool-ui.ts`](src/tool-ui.ts) in the same PR.

Each entry in `src/tool-ui.ts` is one of:

- `ui`: the control's role and accessible name, and the steps that show it
  (an editor tab, a surface, a Reference card to open, a `window.lab`
  call). `more` lists the further controls that cover the rest of the
  tool's options. `partial` says what the tool can do that the controls
  cannot yet.
- `reference`: a read-only dump, and the readable panel that shows it
  (`panel`). Without a panel it is pending.
- `missing`: no control yet, and what it needs. Pending.
- `page`: ui-sdk's `snapshot`, `query` and `act`, which work through the
  page's own controls.

`tests/tool-ui.test.ts` (in `pnpm test`) fails when a registered tool has
no entry, an entry names a tool that is not registered, or a tool is
pending (`missing`, or a `reference` without its panel) or `partial`: a new
tool cannot land without its control.

`scripts/a11y-check.cjs` runs the built lab in Chromium and checks three
things:

1. Every `ui` control (and each of its `more`) and `reference` panel
   exists once, is visible, and (for `ui`) is enabled and reachable with
   Tab.
2. axe-core finds no serious or critical violation in any editor tab or on
   any surface with its options. Its exclusions are in the script, each
   with its reason (mainly the look's own colors over its wallpaper, which
   the Contrast tab and `lab.critique()` measure). Where axe cannot decide
   a contrast, the script measures it from the pixels and fails it below
   4.5:1, or 3:1 for large text.
3. Tab reaches every control in each editor tab, the header, each
   surface's options, the bar and its popups, the notifications, the
   center, the greeter and the auth kit's live focus chain, and each
   control changes its own pixels when it takes focus. Every Select opens
   with Enter, moves with the keyboard and closes with Escape back to its
   trigger. The launcher holds the keys, as scootlaunch does: focus stays
   in its search field, Tab moves the selection, Escape returns focus to
   its toggle.

The keyboard pass leaves out, on purpose: a number field's − and + and a
palette swatch's color picker (the field beside each sets the same value),
the look picker's listbox (it holds the keys, as in scoot; check 1 covers
it), the auth kit sheet's fixed-state drawings, and the window switcher,
OSD, lock and agent chip (nothing to press).

```sh
pnpm --dir lab build
CHROME=$(nix build --inputs-from . nixpkgs#chromium --no-link --print-out-paths)/bin/chromium \
  node lab/scripts/a11y-check.cjs lab/dist
```

`--report` runs all three checks instead of stopping at the first failure.
CI's `lab` job runs it.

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
`tests/fixtures/from-image/` holds pixel maps (real wallpapers as
`scootbg sample-image` samples them, plus adversarial ones made in
[`tests/from-image-cases.ts`](tests/from-image-cases.ts)) and the
JSON `scoot-look from-pixels` printed for each. `pnpm test` checks the
port against that JSON; `pnpm parity` re-runs the binary so a stale
fixture fails in CI. After changing the generator, rewrite them:

```sh
cargo build -p scoot-look
SCOOT_LOOK_BIN=../target/debug/scoot-look node scripts/from-image-fixtures.mjs
```

In the page the browser decodes and samples the image, so the same image
can come out a byte or two different from the CLI's. The lab also names the
wallpaper `<name>.<ext>` (an upload named `wallpaper.png` would hide a
preset's own file) and does not model `[state]`, which changes no color.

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
pixels composited behind it (each surface is shot with and without it)
and holds each text color to its bar against the worst backdrop beside its
glyphs: 4.5:1 for `foreground`, 3:1 for the bar's quiet inks, 4.5:1 for
`dim` on the floating surfaces. It fails closed: a missing surface fails,
and so does one that shows too little `foreground` text, since text that
fades into its backdrop stops being found at all.

The same runs measure the one gap. `gap-measure.mjs` prints, in logical
pixels, the bar's inset, the space under it, the gaps between and around
the windows, and the card stack's top and right inset, and exits 1 when
any of them differ:

```sh
node lab/scripts/gap-measure.mjs /tmp/shots/busy
# afterglow: bar top 12, bar left 12, bar right 12, under bar 12, window left 12, ...
```

`GAP=16` on `default-desktop-shot.sh` writes `[layout] gap = 16` to the
run's scoot config, to compare a gap with the default.

## Make your own look with an agent

An agent that drives the page through its accessibility tree (such as
[agent-browser](https://github.com/vercel-labs/agent-browser)) can make a
whole look with the page's own controls: every control the steps below use
has an accessible name.

1. Serve the lab and open it: `pnpm dev` serves `http://localhost:5173`,
   `pnpm build && pnpm preview` serves `http://localhost:4173`. Then
   `agent-browser open http://localhost:5173` (or `:4173`) and
   `agent-browser snapshot -i`.
2. **Colors**: the **Seeds** tab: fill `seed.base` and `seed.accent`,
   set the `seed.contrast` slider (focus it, then the arrow keys), press
   **Apply to A**, and wait for the `Seeds result` status to start with
   `Applied to A`. The look's wallpaper scene is redrawn in the new
   colors, so a look exported now (step 6, from the **File** tab's
   **Download bundle (.zip)**) is already whole.
3. **Other parts**: the **Look** tab names each field by its token path
   (`shape.radius`, `fonts.ui`, `opacity.bar`, `effects.shadow`, ...); the
   **Apps** tab holds the bar, launcher and notification keys
   (`apps.scootbar.bar.padding`, ...) and the desktop config around the
   look (`desktop.layout.gap`, `desktop.bar.height`, ...), which is user
   config and not part of the export.
4. **Wallpaper**: the **Generate** tab (see
   [Generating a wallpaper](#generating-a-wallpaper)): pick
   `Generate start scene` and `Generate style`, press **Generate variants**,
   read each variant's critique, press **Keep variant N**. The variants
   stay while you visit other tabs (step 5 and back).
5. **Name**: the **Look** tab's About section: `name` (`[a-z0-9-]`, the
   folder name), `title` and `description`.
6. **Export**: in the **Generate** tab,
   `agent-browser download <ref of "Download bundle (.zip) of slot A"> NAME.zip`.
   Unzip it beside home.nix ([Use this look with Nix](#use-this-look-with-nix)),
   or check it with `scoot look validate scoot-looks/NAME`.

`scripts/agent-look.mjs` runs these steps end to end with agent-browser
(`AGENT_BROWSER=<binary> node scripts/agent-look.mjs URL OUTDIR [NAME]`;
add `direct` after NAME to skip step 4 and export from the File tab, which
also checks that the zip's wallpaper is not the base look's shipped file),
and `BIN=<dir> sh scripts/agent-look-native.sh OUTDIR/NAME.zip OUTDIR`
validates the export with `scoot look validate` (it stops there if the
look is invalid) and takes scoot's own default-desktop screenshot with it
applied, `OUTDIR/NAME-desktop.png`, to compare with the lab's
`OUTDIR/lab-desktop.png`. `BIN` is the directory holding `scoot`,
`scoot-look`, `scootbg`, `scootbar`, `scootnotify` and `scootlaunch`
(default: the repository's `target/debug`, after `cargo build -p scoot
-p scoot-look -p scootbg -p scootbar -p scootnotify -p scootlaunch`). It
also needs `python3`, `foot`, `busctl` and `dbus-daemon` on `PATH`;
`devenv shell` has them all.

## Designing with an agent

A wallpaper is a scene spec: plain JSON, layers of primitives (sky, ridges,
sun, spires, forest, a lit city skyline, a bridge, a rooftop, aurora, halftone, water, a
fragment shader, 3D terrain, a lit 3D still with props, ...) whose colors are palette
roles (`horizon`, `near`, `accent`, `green`, ...) rather than hex values, so
the same scene re-themes with any look. `lab.presetScene(name)`
(`lab_preset_scene`) returns a preset's scene to read and remix;
`lab.wallpaperSchema()` (`lab_wallpaper_schema`) is the schema and
`lab.describeCatalog()` (`lab_describe_catalog`) the primitives with their
params, ranges and costs. Positions are fractions of the canvas, anchors,
`{ "at": anchor, "d": -1..1 }` (an anchor plus an offset fraction), or a
counterweight (below). Each anchor resolves on both axes:

| Anchor | x | y |
|---|---|---|
| `focus` | the middle of the third the scene's `composition` names | 120 px below the bar at least, 0.2 of the height above the horizon |
| `horizon` | the canvas center | the horizon |
| `bar` | the canvas center | the bottom of the bar band, which should stay calm |
| `open` | the middle of the widest area scoot's default layouts leave uncovered (right of one window at the default 1/2 width) | the middle of the height below the bar |
| `thirds.tl`, `thirds.tr`, `thirds.bl`, `thirds.br` | 1/3 or 2/3 across | 1/3 or 2/3 down |
| `golden.l`, `golden.r` | 0.382 or 0.618 across | 0.382 down |
| `prop:<id>`, `prop:<id>.<anchor>`, `set:window` | where a `scene3d` layer's prop or window lands on screen ([scene3d](#scene3d-a-lit-3d-still)) | the same |

`open` follows the output's aspect and the bar, so it is the same place
relative to the first window on a 16:10 laptop and an ultrawide.

**Counterweight.** `{ "mirror": "subject", "scale": 0..1 }` places a layer at
the scene's subject (its first subject layer: sun, crescent, peak, spires,
building, emblem, skyline, bridge, or a shader with program `grooves`) mirrored across the canvas center on that axis. `scale`
(default 1) is the share of the subject's distance from the center, so 0.5
lands halfway. The subject itself cannot mirror, and a scene without one is
refused. A counterweight moves with the subject when `composition` changes:
`{ "type": "crescent", "x": { "mirror": "subject" }, "y": 0.22 }`.

**Variants and the time preset.** A top-level `time` (`dawn`, `day`,
`dusk` or `night`) shifts the palette by the sun's elevation when the scene
renders: night moves the sky roles toward a night sky and the sun toward
`paper`, dawn and dusk warm the horizon roles toward `sun-low`, and a
`terrain3d` layer with no `hour` of its own takes `golden` or `blue`.
`variants` (at most 8) make one scene a family: each is `{ "name", "when":
{ "scheme"?, "time"?, "season"? }, "patch": { "layers"?: { <layer id>:
params }, "pin"?, "roles"?, "time"? } }`, where a layer is named by its
`id` (a lowercase letter, then up to 31 lowercase letters, digits or
hyphens). Every merged variant must validate as a scene, the base and its
variants share a raster budget of 34 passes, and neither `variants` nor
`id` changes the spec's hash. A variant shows when all its conditions
hold, the heaviest match winning (season 4, time 2, scheme 1), as scootbg
picks natively ([Variant sets](LOOKS.md#variant-sets)). `lab_compose_wallpaper`
and `lab_sweep` take `variant` to draw one; the Scene tab has a variant
choice once the text has variants.

**Output shapes.** `outputs` is `{ "aspects": ["16:9", "21:9", ...],
"fit"?: "horizontal" }`. `aspects` (1 to 8 `W:H` shapes, 16:9 first, no
two of one shape) are the shapes the scene is baked at
([Output shapes](LOOKS.md#output-shapes)); the keep-clear checks run at
each, 1920 wide; what a shape adds to the 16:9 check (a band it reaches, a
window that covers its subject there) starts `at 21:9:`, and a layer the 16:9
check already names is not named again.
`fit` is how a `terrain3d` layer's camera follows the shape: `"vertical"`
(the default) keeps its vertical field of view, so an ultrawide shows more
of the terrain's sides; `"horizontal"` keeps the 16:9 frame's horizontal
one, so a portrait output sees the same width of land. Neither `aspects` nor the default `fit`
changes the spec's hash.

**Keep-clear rules.** The validator places the layers it can box from their
params at the default 1920x1080 output and checks two things:

- **Bar band (an error).** A crisp layer drawn at opacity 0.5 or more whose
  box reaches above the bar's bottom plus a margin is refused. The boxed
  layers are `sun`, `crescent`, `emblem`, `peak`, `spires`, `skyline`,
  `bridge`, `building` and `tree` (on a flat `y`), `birds`, `rings` and a
  `shader` with program `grooves` (its disc: `r` wide, `r` (1 - `tilt`) tall a side). A building or tree on land is
  not checked (its height comes from the land drawn under it), and neither
  are land (ridges, lowpoly, dunes, waves, water, forest, cypresses,
  terrain3d), fields (sky, fill, glow, blob, stars, aurora, columns,
  halftone, pattern, texture, any other shader, linework), `shadowed` and
  filters, nor `rooftop`, which scales its props so it cannot reach the band.
- **One window (a warning).** A subject whose body the one-window layout (a
  1/2 column at the left edge) mostly covers gets a warning in
  `lab.validateWallpaper`'s `warnings`. It never refuses the spec: a
  `"left"` composition is covered by design, and a counterweight whose `x`
  mirrors the subject is not warned about. `lab.critique()` still checks
  the rendered subjects against every layout.

The top-level `keepClear` field tunes the bar rule. It is optional and left
out of the spec's hash when absent:

| Key | Type | Default | Range |
|---|---|---|---|
| `bar` | boolean | `true` | `false` turns the bar-band error off |
| `margin` | number | `0.03` | 0 to 0.1 of the canvas height below the bar (0.03 is 32 px at 1080p) |

```json
{ "version": 1, "keepClear": { "bar": true, "margin": 0.05 }, "layers": [{ "type": "sky" }, { "type": "sun", "x": "open", "y": "thirds.tr" }] }
```

`lab.describeCatalog()` marks each primitive that is a focal subject
(`subject`, or `subjectWhen` for one that is a subject only with a given
param, as a `shader` with `program: "grooves"` is); the keep-clear rules
and counterweights treat every subject alike.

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
layers, 2 water layers, 3 WebGL layers and 3 filter layers (duotone,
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

What the page guarantees:

- **The cost is an upper bound.** No valid spec should draw slower than
  its cost says, measured against canvas-sized blurs.
  `lab/scripts/raster-fuzz.cjs` checks this over random valid specs
  (`TYPES=`, `STYLE=`, `CHAIN=` narrow it to a layer type, the style
  layers or the style chain); run it when you add or reprice a primitive.
  A new primitive is priced at or above what it measures, never below.
- **A hard ceiling backs it.** `lab.composeWallpaper` rasterizes the scene
  before applying it and times the draw. A draw over 2 s changes nothing
  and returns an error with the time it took; until the page reloads,
  `composeWallpaper` and `lab.generateLook` refuse that spec at once. The
  wallpaper on screen is never hidden. Building the markup is guarded
  separately (8 MB or 2.5 s).
- **Reloads draw nothing.** Bitmaps are cached in IndexedDB, keyed by
  scene, palette, size and renderer version, so a reload paints the cached
  bitmap. If IndexedDB is missing, blocked or slow, the page draws
  instead.

A saved scene that is over the budget when the page loads is dropped. A
spec whose crisp layer reaches into the bar band is refused wherever a spec
is checked (a look's `wallpaper.scene.json`, an imported look.toml,
`lab.setToken`, `lab.composeWallpaper`); add `"keepClear": { "bar": false }`
to load it as it is.

### WebGL layers: shader, terrain3d and scene3d

Three layer types are drawn with WebGL2 (three.js) instead of SVG, into a
bitmap the size of the output that the scene embeds in the layer's place.
They compose like any layer: the layers before them show through their
transparent parts (a terrain's sky, a shader band's soft edges), the
layers after them paint on top, a water mirror reflects them, and the grain
covers them. scoot never runs them: the lab bakes them into the WebP.

The bake draws a GL layer straight from its pixels onto the picture,
between the SVG layers below and above it, so one layer's buffers are live
at a time and no bitmap is encoded. The lab's live view embeds each bitmap
in the SVG as a WebP instead. A scene that draws a GL layer again inside
other markup (a water mirror after it, a duotone, pixelate or outline layer,
a `shadowed` layer over it) bakes that way too, and so does any bake smaller
than the 1920x1080 design on both axes (1680x1050, 1366x768), where
Chromium samples an embedded image differently from a canvas. The two paths composite
alike: `scripts/gl-determinism.cjs` holds each directly composited scene
to the same scene with its bitmaps embedded losslessly.

- **`shader`**: a field from a curated program. `warp` (domain-warped
  noise: smoke, silk, marble), `contours` (topographic lines over warped
  noise), `mesh` (a gradient mesh: one soft point per color), `rain`
  (rain on glass, below), `grooves` (the groove sun, below), `sea` (an
  open sea in perspective with a glitter path under the sun, below),
  `clouds` (a lit cloud deck, below), `mist` (a bank of fog between
  ridges, below), `aurora` (curtains of light, below) and `nebula` (a deep
  night sky with stars and a moon, below). `colors` is a ramp of 2 to 5 roles; `scale`,
  `warp`, `octaves`, `angle`, `stretch` and `contrast` shape it, `top`,
  `bottom` and `feather` limit it to a soft-edged band, and `left` and
  `right` clip it with hard edges. Raw GLSL is not accepted (a
  `glsl` key is an unknown param): a shader's cost cannot be known before
  it runs, and a runaway loop stalls the GPU process or
  SwiftShader for seconds. A new effect is a new program in
  [`src/wallpaper/gl/programs.ts`](src/wallpaper/gl/programs.ts), costed
  like any primitive.
- **`rain`** (a `shader` program): seeded still drops on glass, each a
  small lens with a darker rim (the first color), a tinted body (the
  second) and a light highlight (the third; `horizon` by default) on the
  side away from the horizon, since a lens shows the view upside down,
  plus `streaks` trails (0 to 48, default 30) that wobble and fade upward.
  It is transparent between them. `density` (0 to 1, default 0.3) is the
  share of grid cells holding a drop, and `size` (0.4 to 2.5) scales drops
  and streaks. Clip it to a window's glass with `top`, `bottom`, `left`
  and `right`. A scene3d window exports its glass's screen box as
  `set:window.tl` and `set:window.br`, but an anchored edge is priced as
  the whole axis, so give fractions read from those anchors when the
  budget is tight (Night desk does). Draw it before the scene3d layer: the
  wall around the opening then hides everything outside the glass. Its cost
  grows with its rectangle, `density` and `streaks`: a full-canvas rain at
  its maximum costs 7.9, nearly the whole budget.
- **`shader` program `grooves`**: the look's sun or moon as a vinyl record,
  face on or tilted, a focal subject. The disc ramps top to bottom over
  every color but the last, which tints the grooves (`["sun", "sun-low",
  "far"]` is a start). Its own params (`label`, `labelR`, `grooves`,
  `tracks`, `sheen`, `sheenAngle`, plus `x`, `y`, `r` and `tilt`) are
  refused on any other program; `lab.describeCatalog()` gives their ranges.

  Set it into the horizon with `bottom: "horizon"` (the band clips it), or
  paint land or water after it. Grooves finer than about 2 output px fade
  to an even tint, so a fine record does not moire at 1080p: give the disc
  about `r / 4` grooves or fewer to see them at 1080p (48 at `r` 200).
  ```json
  { "type": "shader", "program": "grooves", "x": "focus", "y": "horizon", "r": 210, "tilt": 0.12,
    "colors": ["sun", "sun-low", "far"], "label": "accent", "labelR": 0.32, "grooves": 48,
    "tracks": 4, "sheen": 0.55, "sheenAngle": 35, "bottom": "horizon" }
  ```
- **`terrain3d`**: a heightfield seen from a low camera: seeded land,
  flattened into `plains` near the camera and carved into a
  `valley` that runs toward `valleyAt` (the focus by default). `style` is
  `solid`, `wireframe` (a lit grid over a dim fill) or `contour` (height
  lines). The camera pitches so the flat ground's vanishing line falls at
  `horizon` (the scene's horizon by default), so a sun, glow or water
  anchored there lines up with the land. `low`, `high`, `snow`, `line`,
  `lit` and `fogColor` are roles; set `fogColor` to the sky's color at
  the horizon and the far range melts into it.
  `hour` sets the light. `day` (the default) is one light tinted by
  `lit`, with fog by distance. `golden` lights the land with a warm key
  from `azimuth` and `elevation` that casts long, soft shadows with warm
  edges, a cool fill from the sky and a bounce from the side away from
  the sun, then adds fog that pools in the valleys and glows toward the
  sun. `blue` keeps the sun only on the peaks, so they catch a pink rim
  over a land lit by the sky; give it a blue-hour sky (no sun disc) and a
  violet `fogColor`. Each lit hour presets the light params (`key`,
  `fill`, `bounce`, `keyStrength`, `shadows`, `penumbra`, `keyLine`,
  `fogHeight`, `fogSun`, `sunGlow`), and naming one overrides it;
  `lab.describeCatalog().light` lists each hour's presets. The light
  params are refused with `hour` `day`, and `lit` is unused with `golden`
  or `blue`. Like every optional param, one left out stays out of the
  validated spec, so a scene's hash, baked file name and pixels change
  only when it names the param.

  `shape` sets the land. Every shape takes `plains`, `valley`, the hours,
  their shadows and fog, and every style:

  - `mountains` (the default): ridged noise. `ridged` sets how sharp the
    ridges are.
  - `dunes`: crests across the wind, each a long windward rise and a
    slip face at sand's angle of repose, bent into crescents where they
    run low, with ripples (`octaves` of them) on top. `amp` is the
    tallest crest (left out: 1.8). A dune too tall for its `wavelength`
    cannot keep its slip face at the angle of repose and turns symmetric,
    so keep `wavelength` above about 5 times `amp`.
  - `mesas`: the mountains' land cut flat into caps and stepped into
    terraces with cliffs between them; the cliffs are banded into strata
    colors drawn from `low`, `high` and `line`. `amp` is the height of
    the caps. Low `ridged` (0 to 0.3) and 3 or 4 `octaves` give clean
    buttes; sharp ridged noise gives jagged ones.
  - `snowfield`: smooth, low-gain land stretched along the wind and
    flattened into a plateau. Snow (`snow`, or `high` when `snow` is
    `none`) lies on every gentle slope, the hollows turn partway toward
    `low` (a blue role reads as blue shadow) and steep scarps toward
    `high`. `amp` (left out: 3.5) 2 to 5 keeps it calm; it pairs with
    `hour` `blue`.

  Each shape has its own params (`wind`, `wavelength`, `crest` for
  dunes; `terraces`, `ledge`, `cap`, `strata` for mesas; `wind` for a
  snowfield), refused for a shape that does not use it; left out, `amp` is
  9 for mountains and mesas, 1.8 for dunes and 3.5 for a snowfield. The
  grid cannot hold detail finer than its own spacing, so far away the
  ripples fade out and the rims and terraces round off instead of breaking
  into stair noise. `lab.describeCatalog().shapes` explains the shapes.
- **`scene3d`**: a lit 3D still (below).

**The camera solver** ([`src/wallpaper/solve.ts`](src/wallpaper/solve.ts))
is the closed-form framing a 3D layer uses to land a target on an anchor.
`solveFrame` takes a target's bounding sphere, a screen point in NDC
(`screenToNdc` converts design px), a size (0.18 to 0.45 of the output
height), the pitch (pinned to the horizon with `pitchFor`, so the SVG sky
and the 3D ground agree), the field of view and a viewing bearing, and
returns the camera position and yaw. `solveYaw` aims a camera that cannot
move. Both clamp a request that cannot be met (a non-finite input, a
target with no size, an anchor outside the frame, a target straight above
or behind the camera) and return a finite camera with an error sentence.
`terrain3d` does not use it (its valley is carved toward `valleyAt`
assuming a level camera, close enough to be invisible). A 3D layer calls the solver where it builds its GL job (its
`render` in `gl/prims.ts`), with the anchor's design-px point from
`resolvePos` in [`src/wallpaper/anchors.ts`](src/wallpaper/anchors.ts).

Every `shader` layer also takes these:

- **`blend`**: `normal` (the default) paints over the layers behind.
  `add` adds the layer's light to them instead: its dark parts change
  nothing and its bright parts brighten what is behind (aurora, glints, a
  glow). An `add` layer over a bright sky clips to white; lower its
  `opacity`. A `shadowed` layer cannot follow an `add` layer: the shadow
  takes that layer out of the scene to filter it, so its light would be
  painted instead of added, and the validator refuses it. A water mirror
  and the filter layers (duotone, pixelate, outline) take everything below
  them, so an `add` layer keeps adding there.
- **`resolution`**: `1` (the default), `0.5` or `0.25`. The layer draws
  at that share of the output's width and height, and the scene stretches
  it smoothly over the output. Use it for soft fields such as clouds,
  mist and smoke: the draw costs resolution squared, so `0.5` costs a
  quarter. Fine detail and `contours` lines go soft. Positions, `scale`
  and `feather` keep their meaning, so the field keeps its shape.
- **`sunX`, `sunY`**: where a program that lights its field takes its
  light from. The default, `"sun"`, is the scene's first `sun`,
  `crescent` or `emblem` with `kind: "sun"`, wherever it is in the list,
  so the light lines up with the disc drawn. With none, it is where a default `sun` would
  stand: the focus, 12% of the canvas height above the horizon. Any
  position works, and `{ "at": "sun", "d": 0.05 }` offsets from the sun
  (only these two params take the `sun` anchor, which sits beside the
  composition anchors in [`src/wallpaper/anchors.ts`](src/wallpaper/anchors.ts)). `sea`, `clouds` and
  `mist` read it; the other programs ignore it.

#### A sea with a glitter path: `program: "sea"`

`sea` draws open water from the scene's horizon to `bottom`, seen from a
low eye, with the sun's or moon's reflection broken into a path of glitter
under it. Put a `sun` or `crescent` layer in the scene and the path lines
up under it on its own (`sunX` and `sunY` default to that layer).

```json
{ "type": "shader", "program": "sea",
  "colors": [{ "mix": ["blue", "bg"], "t": 0.55 }, "glow", { "mix": ["magenta", "horizon"], "t": 0.6 }, { "mix": ["sun", "white"], "t": 0.3 }],
  "scale": 6, "octaves": 4, "stretch": 2.5 }
```

- **`colors`**: exactly 4 roles, in this order: the deep water (what you
  see looking down), the sky low (match the `sky` layer's color at the
  horizon, so the far water meets it without a seam), the sky high (what
  the wave faces turned up reflect) and the glint (the path and its
  sparks). Any other count is refused.
- **`top`**: the sea never starts above the horizon; `top` only matters
  below it (for example behind a ridge). A `bottom` above the horizon
  draws nothing.
- **`swell`** (0 to 3, default 1): how steep the waves are. 0 is a mirror
  that shows the sun's reflection as one soft spot; above about 1.5 the
  path breaks up and dims.
- **`scale`**: about how many long swells cross the canvas at the bottom
  edge (6 reads as open sea at desktop size). **`angle`** turns the wind
  (0: crests run along the horizon) and **`stretch`** above 1 lengthens
  the crests across it. **`octaves`** (1 to 6) adds finer chop; each costs.
- **`glint`** (0 to 1, default 0.7): how bright the path and its sparks
  are. 0 leaves the water lit by the sky alone.
- **`shininess`** (20 to 3000, default 400): how tight the sun's
  reflection is. Higher draws a narrower path of finer glints; lower a
  broad, soft one.
- **`haze`** (0 to 1, default 0.5): how far toward the horizon the water
  fades into the sky low (tinted with the glint under the sun).

`swell`, `glint`, `shininess` and `haze` belong to `sea` alone: another
program refuses them.

The path is narrow near the horizon and spreads toward you, as on real
water: a low sun gives a long column, a high one a pool of sparks near the
bottom. The detail is fixed in design px, so a 1080p, 2560 and 4K bake
show the same waves and sparks with the same average light; at 1080p the
nearest sparks read slightly harder, since each pixel samples them once.

#### A lit cloud deck: `program: "clouds"`

`clouds` draws a deck of cloud in perspective, from `top` down to the
scene's horizon: broad overhead, flattening and crowding toward the
horizon, clear sky between them. The side of each cloud toward the sun
takes the lit color, its dense core darkens toward the shadow, and thin
cloud near the sun glows (the silver lining). Put a `sun` or `crescent`
layer in the scene and the light comes from it on its own (`sunX` and
`sunY` default to that layer). Clouds are soft: draw them at
`resolution` 0.5, a quarter of the cost, with no visible loss.

```json
{ "type": "shader", "program": "clouds",
  "colors": [{ "mix": ["blue", "ground"], "t": 0.45 }, { "mix": ["magenta", "sky-mid"], "t": 0.5 }, "glow", { "mix": ["sun", "white"], "t": 0.35 }],
  "top": "bar", "feather": 160, "bottom": "horizon",
  "scale": 2.6, "stretch": 1.8, "octaves": 5, "coverage": 0.45, "resolution": 0.5 }
```

- **`colors`**: exactly 4 roles, in this order: the shadow (dense cores
  and the sides away from the sun), the body (the cloud in its own
  light), the lit side (toward the sun) and the rim (the silver lining).
  Any other count is refused.
- **`top`** and **`feather`**: the deck must leave the bar band clear.
  Its `top` must be at or below the bar's bottom, and it must be fully
  faded in (`top` plus `feather`) no higher than the band's bottom (the
  bar plus the keep-clear margin, about 32 px at 1080p by default). `"top":
  "bar"` with a `feather` of 120 or more is the usual choice. A deck
  that breaks this is refused, unless `keepClear.bar` is false or the
  layer's `opacity` is under 0.5, as for every keep-clear rule.
- **`bottom`**: clouds never draw below the horizon; a lower `bottom`
  stops there.
- **`coverage`** (0 to 1, default 0.4): about the share of the sky the
  deck covers. 0 draws nothing, 1 is overcast. Above about 0.6 the deck
  reads busy behind windows.
- **`softness`** (0.02 to 0.5, default 0.15): how soft the cloud edges
  are.
- **`lining`** (0 to 1, default 0.6): how strongly thin cloud near the sun
  glows in the rim color. 0 turns it off, for a flat look.
- **`thickness`** (0 to 3, default 1): how dense the clouds are. Higher
  darkens the cores and shades the sides away from the sun more; 0 gives
  thin, evenly lit veils.
- **`scale`**: about how many clouds cross the canvas at its top edge.
  **`angle`** turns the wind, **`stretch`** above 1 lengthens the clouds
  along it (above about 2 they read as streaks of cirrus), **`warp`**
  folds them into billows, and **`octaves`** (1 to 6) adds finer detail;
  each costs.

`coverage`, `softness`, `lining` and `thickness` belong to `clouds`
alone: another program refuses them.

Toward the horizon the clouds shrink below a pixel. Detail too fine to
draw is left out and softens the cloud edges instead, so the far deck
blurs into a band of its average coverage rather than flickering, and
the last few pixels over the horizon clear.

#### A bank of fog: `program: "mist"`

`mist` draws a bank of fog lying on a `floor`: opaque there and below it,
thinning upward, its top ragged, clear above. It writes its own coverage,
so the layers behind it show through where it is thin: put it between two
`ridges` layers and the far range rises out of the fog while the near
hills stand in front of it. Thin fog near the sun takes the lit color,
dense fog shades toward the shade color, and the light comes from the
scene's `sun` or `crescent` layer on its own (`sunX`, `sunY`). Mist is
soft: draw it at `resolution` 0.5.

```json
{ "type": "shader", "program": "mist",
  "colors": [{ "mix": ["far", "ground"], "t": 0.35 }, { "mix": ["haze", "sky-mid"], "t": 0.3 }, "glow"],
  "top": { "at": "horizon", "d": -0.28 }, "feather": 120,
  "floor": { "at": "horizon", "d": 0.04 }, "rise": 42, "fog": 6, "wisp": 1.4,
  "scale": 3, "warp": 1, "stretch": 3.5, "octaves": 5, "resolution": 0.5 }
```

- **`colors`**: exactly 3 roles, in this order: the shade (deep in the
  bank), the body (the fog in its own light) and the lit color (thin fog
  toward the sun). Any other count is refused.
- **`floor`** (a y position, default the horizon): where the bank lies.
  It is opaque there and stays so below it, down to the band's `bottom`;
  put the floor just under a far `ridges` layer's line, and a nearer
  `ridges` layer after the mist covers the rest.
- **`rise`** (10 to 400 px at 1080p, default 90): how high the bank
  reaches. Its density falls by e every `rise` above the floor.
- **`fog`** (0.5 to 12, default 4): how thick the bank is, its optical
  depth at the floor. Higher stays opaque further up and shades the
  dense fog more.
- **`wisp`** (0 to 2, default 0.8): how ragged the top is, in heights of
  `rise` per deviation of the noise. 0 is a smooth bank.
- **`top`** and **`feather`**: as for `clouds`, the bank must leave the
  bar band clear, with the same rule and the same waivers. A bank usually
  sits well below the bar: a `top` a quarter of the canvas above the
  horizon is plenty.
- **`scale`**, **`warp`**, **`angle`**, **`stretch`** (above 2, long low
  banks) and **`octaves`** shape the wisps, as for `clouds`.

`floor`, `rise`, `fog` and `wisp` belong to `mist` alone: another program
refuses them.

#### Aurora curtains: `program: "aurora"`

`aurora` draws one to three curtains of light across the sky. Each has a
sharp, bright lower hem that folds in S-bends, its light combed into fine
vertical rays and fading upward from the hem color through the body into
the crown. The curtains behind stand higher and dimmer. It adds light, so
stars and sky show through, and it needs `"blend": "add"` (a layer without
it is refused). Each aurora layer adds at most 0.8 of a color. That caps
the light it adds, not the result: over a pale sky, or with a second aurora
layer, a bright hem still clips toward white, so it is for night scenes.

```json
{ "type": "shader", "program": "aurora", "blend": "add",
  "colors": [{ "mix": ["green", "white"], "t": 0.3 }, "green", { "mix": ["magenta", "blue"], "t": 0.35 }],
  "top": "bar", "feather": 160, "bottom": "horizon",
  "hem": { "at": "horizon", "d": -0.1 }, "curtains": 3, "fold": 0.75,
  "height": 170, "rays": 0.7, "scale": 1.4 }
```

- **`colors`**: exactly 3 roles: the hem, the body and the crown, from the
  hem up. Any other count is refused.
- **`hem`** (a y position, default 20% of the canvas above the horizon):
  the lowest hem's baseline. Nothing is drawn below it.
- **`curtains`** (1 to 3, default 2): each curtain behind the first stands
  70 px higher (at 1080p) and dimmer.
- **`fold`** (0 to 1, default 0.5): how far the hems fold. Each rises up to
  120 px times `fold` above its baseline (at 1080p); 0 is a level hem.
- **`height`** (20 to 600 px at 1080p, default 160): how tall the curtains
  glow. Their light falls by e every `height` above the hem.
- **`rays`** (0 to 1, default 0.6): how strongly the light is combed into
  vertical rays, about 9 px apart; 0 is smooth. Rays are fine detail: draw
  an aurora at full `resolution`.
- **`scale`**: about how many folds cross the canvas.
- **The bar band**: the cover follows the rule for `clouds` (a `top` at
  or below the bar, faded in by the band's bottom), and the hem has its
  own: the highest any hem can reach (`hem`, less 70 px for each curtain
  behind the first, less 120 px times `fold`, at 1080p) must be below the
  band. The message names the lowest `hem` that clears it. Both are waived
  by `keepClear.bar: false` or an `opacity` under 0.5.

`curtains`, `hem`, `fold`, `height` and `rays` belong to `aurora` alone:
another program refuses them.

#### Deep sky: `program: "nebula"`

`nebula` paints a whole night sky over its band, opaque: a faint nebula of
two colors threaded by dark dust lanes, a star field from faint specks to a
few bright stars with a soft cross, and, if you want one, a shaded moon. It
is meant to be very dark and quiet, so it sits well behind dark windows; on
a light look's pale void it reads as a gray day sky. It is refused with
`"blend": "add"`.

```json
{ "type": "shader", "program": "nebula",
  "colors": [{ "mix": ["sky-top", "black"], "t": 0.5 }, { "mix": ["ground", "black"], "t": 0.55 },
             { "mix": ["magenta", "black"], "t": 0.15 }, { "mix": ["blue", "black"], "t": 0.1 }, "paper"],
  "top": "bar", "feather": 90, "bottom": "horizon",
  "x": { "at": "focus", "d": -0.4 }, "y": 0.44, "reach": 170,
  "scale": 2.4, "warp": 1.1, "stretch": 2.2, "angle": 332, "octaves": 4, "dust": 0.7,
  "stars": 0.6, "starSize": 0.8, "bright": 0.2,
  "moon": 30, "moonX": { "at": "focus", "d": 0.06 }, "moonY": 0.24, "phase": 0.16, "maria": 0.6 }
```

- **`colors`**: exactly 5 roles: the void (the sky itself), the dust, two
  emission colors and the stars and moon. Any other count is refused.
- **`x`**, **`y`** (default the focus, 0.35): the nebula's center.
- **`reach`** (0 to 900 px at 1080p, default 220): the glow fades by e at
  `reach` from its center, `sqrt(stretch)` times further along `angle`, and
  stops at about 2.5 times that. 0 leaves only stars and the moon.
- **`scale`**, **`warp`**, **`octaves`**, **`angle`**, **`stretch`**: the
  glow's noise, as for the other programs. `stretch` above 2 lays it out as
  a long band, like the Milky Way.
- **`dust`** (0 to 1, default 0.5): how dark the dust lanes are. They run
  where the two emissions meet, and pass red more than blue.
- **`stars`** (0 to 1, default 0.5): how many stars. Most are faint and a
  few bright; each is tinted a little toward one emission or the other.
- **`starSize`** (0.3 to 1.5 px at 1080p, default 0.8): their size. A
  smaller star is also fainter: one under a pixel spreads its light over
  the pixel. A star keeps its light at any output size, so a 4K bake has
  the same sky.
- **`bright`** (0 to 0.5, default 0.15): the share of the largest stars
  drawn bright, with a soft cross.
- **`moon`** (0 to 160 px at 1080p, default 0: none): the moon's radius,
  at **`moonX`**, **`moonY`** (default the focus, 0.3). **`phase`** (0 to 1,
  default 0.3) lights it: 0 new, 0.25 lit on the right, 0.5 full, 0.75 lit
  on the left. **`maria`** (0 to 1, default 0.5) darkens its seas. Its
  night side keeps a faint earthshine, and a faint halo reaches one radius
  past its edge.
- **The bar band**: a nebula is held to the same rule as clouds, mist and
  aurora, so neither its stars nor its glow sit under the bar. Its `top`
  must be at or below the bar's bottom, and it must be fully faded in
  (`top` plus `feather`) by the band's bottom: `"top": "bar"` with a
  `feather` of 90 does it at the default margin. Put a sky layer in the
  void's color behind it. The moon is a crisp body, and its halo reaches
  one radius past its edge, so its light (`moonY` less twice `moon`, at
  1080p) must be below the band. Each message names the fix. Both rules
  are waived by `keepClear.bar: false` or an `opacity` under 0.5.

`reach`, `dust`, `stars`, `starSize`, `bright`, `moon`, `moonX`, `moonY`,
`phase` and `maria` belong to `nebula` alone, and `x` and `y` to `grooves`
and `nebula`: another program refuses them.

A program writes either opaque color inside its band, as the current
programs do, or a density: premultiplied color with its own coverage, so its
thin parts let the layers behind show through (a mist between two
`ridges` layers). A new program declares which in
[`src/wallpaper/gl/programs.ts`](src/wallpaper/gl/programs.ts)
(`vec3 shade(vec2 p)` for color, `vec4 shadeA(vec2 p)` for density). It
can read the sun and the scene's horizon in design px (`uSun`,
`uHorizon`), and the prelude's `gnoiseD` and `fbmD`, which return the
noise's value and its gradient for normals and lighting without a second
sample, for about the cost of one evaluation.
`scripts/gl-determinism.cjs` checks both gradients against finite
differences, and that a density program's pixels stay valid
premultiplied.

At most 3 GL layers per scene. Each costs 1.4 of the raster budget for
its bitmap, plus its draw; the cost model is `COST` in the validator, and
`lab.describeCatalog()` lists each program's evaluations. What that means
for a design:

- A full-canvas shader with many octaves eats the budget: a warp at 6
  octaves costs 7.5 and leaves room for little else. Three GL layers fit
  only when most are small or drawn below full resolution.
- `resolution` 0.5 cuts a draw to a quarter, 0.25 to a sixteenth; the
  bitmap's 1.4 stays. `blend: "add"` costs 0.65 more.
- `grooves` draws only its disc's box: a disc at `r` 200 costs about 1.5,
  the largest about 2.5. A `sea` costs about 4 to 5. `clouds` cost 8
  evaluations plus 2 per octave over their band, charged as at most the
  canvas above 0.95 (the lowest a horizon goes): about 5.2 at 5 octaves
  over the whole sky, 2.3 at `resolution` 0.5. `mist` costs 5 evaluations
  plus 1.5 per octave over its band: about 2.3 at 5 octaves over a third
  of the canvas, 1.6 at `resolution` 0.5. `aurora` costs 1 evaluation
  plus 7 per curtain over its band, and always the `add` blend's 0.65:
  about 5.4 for three curtains from the bar to a horizon at 0.74.
  `nebula` costs, over its band, 0.5 evaluations, its stars 7.5 plus 4.5
  times `starSize` and its moon 1.5, and over its glow's box 4 plus 3.4
  per octave: about 7.7 for Deep sky's. Each part fits a scene alone at its
  most; all three at their most do not.
- A terrain's cost grows with `detail` (vertices), octaves, the lit hours
  (`golden`, `blue`) and its shadow bake, and with steep land (`amp` large
  for its `scale`), which stands its triangles up toward the camera. Its
  framing gets no discount: every terrain is priced at the costliest
  framing found. With 8 ridged octaves, `detail` 330 costs about 8 and a
  lit hour fits about `detail` 270.

The numbers are calibrated on SwiftShader, WebGL's software renderer, which
is how a box with no GPU runs it. A program's first draw in a page session
also compiles it, outside the estimate and the ceiling.

A layer drawn below full resolution is dithered at its own resolution,
and the stretch smooths that dither away. The scene's `grain` then
dithers the output. Keep `grain` above 0 for a soft gradient drawn at
`resolution` 0.25, or it can band.

The bitmaps are drawn before the raster and count toward the 2 s ceiling.
They are kept in memory by job (the layer's resolved params, colors, seed
and output size), so a scene renders again without drawing again, and
three.js loads with the first GL layer, so a session that never draws one
never downloads it.

The same scene always bakes to the same bytes in one Chromium build on one
machine. [Determinism](#determinism) says how that is checked.
`scripts/terrain-light-check.cjs` draws the golden and blue hours at their
params' extremes under afterglow and linen and fails when a case draws no
land or near-black land (a NaN in the lit shader renders black). In the page
on a real GPU a layer can differ in the last bit of a float from the bake
(`gl-layers-on-a-gpu` in [`src/fidelity.ts`](src/fidelity.ts)).

#### scene3d: a lit 3D still

One GL bitmap holding a whole room: a camera, a set, props from a registry,
one key light with a soft shadow, the window's fill, hemisphere ambient and
baked contact occlusion. Meters, y up; the wall stands behind, toward -z.

- **`camera`**: `{ "kind": "perspective", fov, eye, look }` or
  `{ "kind": "ortho", azimuth, elevation, zoom, look }` (elevation 90 is a
  flat lay; the frame is 1.5 / zoom meters tall). The camera then trucks
  sideways so the subject's center lands on **`anchor`** (`focus` by
  default) in every composition. The rest of the room moves with it, so
  a prop can run off a side in another composition or on a 16:10 screen:
  `lab.validateWallpaper` warns when one leaves the canvas at 1920x1080 or
  1280x800.
- **`set`**: `desk` (`x`, `z`, `w`, `d`, `y`, `thick`, `top`, `edge`,
  `grain`, `legs`), `wall` (`z`, `color`), `floor` (`color`) and `window`
  (`x`, `y`, `w`, `h`, `mullions: [vertical, horizontal]`, `frame`, `sill`,
  `depth`, `glass`). A listed piece is built and an omitted one is absent;
  omit `set` for a desk and a wall. The window needs a wall. Its `glass` is
  `clear`: nothing is drawn there, so the layers before the scene3d layer
  are the view outside. Paint the look's sky and sun first and aim them at
  `"set:window"`.
- **`nodes`** (at most 24): `{ kind, at: [x, y, z], yaw, scale, seed,
  vary, subject, material, params, roles, id }`. `at`'s y is the height
  above the desk's top (the floor with no desk). `subject: true` names
  the node the camera aims at (default: the first). `material` is `lit`,
  `toon` (lit in 3 steps), `flat` (its colors, occlusion only) or
  `emissive` (its colors at full strength). `roles` maps the prop's parts
  to colors. `vary` (0 to 1) is how far the seeded proportions stray.
- **`light`**: `key` (`from: "window"`: from the center of the pane
  nearest the opening's center toward the subject, so a mullion never
  shades it; or `"angle"` with `azimuth` and `elevation`, which is also what
  `"window"` falls back to with no window; `color`,
  `strength`, `softness`), `fill` (the window opening's soft light),
  `ambient` (`sky`, `ground`, `strength`), `lamp` (a point light: `at` in
  world meters, `color`, `strength`, `reach`, and `cone`, its half-angle
  in degrees with a soft edge, 0 for every way; no shadow; `on: "<id>"`
  binds it to a lamp node, which puts it at the bulb pointing along the
  shade and ignores `at`), `ao`, `bands` (0 smooth, or 3
  to 6 poster steps), `warmth` (shadows lean toward `shade`, lights toward
  `tint`), `outside` (the view's color, which metal and vinyl reflect) and
  `shadow` (how dark the key's shadow is).
- **`art`**: five roles the record sleeves' cover art draws from.

The props (`lab.describeCatalog().props` lists each one's params, parts,
anchors and triangles):

| Prop | What |
|---|---|
| `turntable` | Plinth on feet, platter, a 12-inch record whose grooves, track gaps and sheen are shaded from its radius, a printed label, a tonearm |
| `records` | Sleeves with procedural cover art (banded sun, stripes, halftone circles, a big shape, a two-tone split; no text), stacked, leaning, fanned or in a crate |
| `lamp` | A desk lamp whose bulb and shade inside glow: articulated arms and a cone shade, a banker's shade, or a globe |
| `cassette` | Compact cassettes whose reels show through the shell's window, with a label band in sleeve art |
| `tapedeck` | A cassette deck: door, piano keys, two lit VU meters, a power light, knobs |
| `headphones` | Over-ear headphones, flat or on a stand, with a cable that loops once and ends in a plug |
| `mug` | A mug with real wall thickness, a handle and a drink at a seeded level |

A prop's `emissive` parts (a lamp's bulb and inside, a deck's meters and
power light) draw at their color's full strength, unlit, whatever the
node's `material`. Add a `glow` layer at `prop:lamp.bulb` for the halo and
a `wisp` at `prop:mug.steam` for steam.

Each node exports its points to every layer of the scene, before or after
the scene3d layer: `prop:<id>` (its center) and `prop:<id>.<anchor>`, where
`id` defaults to the kind (`records`, then `records-2`), and `set:window`
(the opening's center), `set:window.tl` and `set:window.br` (the top-left
and bottom-right of the box the opening projects to).
Use them as any `x` or `y`, or either half of a point such as the stars'
`pole`, alone or as `{ "at": "prop:turntable.needle", "d": 0.01 }`. A name
no scene3d layer exports is refused, with the names that are. The same
projection math runs in the validator and in the renderer.

The validator refuses, with a path and a reason: a prop reaching the top
7% of the canvas (the bar band) or sitting behind the camera (checked at
1920x1080), more than 200,000 triangles, more than 60 AO proxies, an AO
bake over 1,000,000 vertex-proxy pairs, an unknown prop, param or part, a
duplicate `id`, a window without a wall, `bands` 1 or 2, and a
`light.lamp.on` that names no node that gives light.

A scene3d layer costs 1.4 for its bitmap, 2.2 for its shaded raster, 0.6
for its shadow pass, 1.5e-5 per triangle and 7e-6 per AO vertex-proxy
pair (the occlusion is baked in JS before the draw, and counts toward the
2 s ceiling). The props are original procedural
geometry (no models, textures or fonts); a new prop is one file in
[`src/wallpaper/gl/scene3d/props/`](src/wallpaper/gl/scene3d/props/) with
a test pinning its triangle count and geometry hash.

In a browser without WebGL2 (or with it turned off), `lab.validateWallpaper`,
`lab.composeWallpaper` and `lab.generateLook` refuse a scene with a GL layer
with one sentence saying so, and nothing changes. A GL scene the page would
paint live (a lab token) shows the look's own image or color instead. A layer
whose draw fails (a lost context) is refused the same way for the rest of the
session.

Two small SVG layers go with it. **`wisp`** is a thin wisp of steam or
smoke rising from `x`, `y`: `strands` (1 to 4) tapered ribbons that sway
(`sway` px) as they climb `height` px, fade toward the top and blur
softly (`blur`, 0 for crisp). It costs a gradient over its box plus a blur
over that box. **`building`** with `kind: "tower"` is a flat-roofed block
with a rooftop box or mast and a seeded few lit windows (`detail`); a row
of them makes a skyline, as in Night desk's window. A tower costs two
solid fills over its box.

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

The three filters take only the picture below them and palette roles, the
same contract as a [style chain](#the-style-chain) stage, but they sit at a
place in the stack, so layers after them (stars, an accent sun) stay
unfiltered. All six are SVG, so they bake into the WebP like every other
layer and need no WebGL.

### The style chain

A scene can end with a top-level `style` array: post-process stages that
run over the whole raster after the SVG and its WebGL layers are drawn,
and before the grain. Each stage is a curated GLSL program with typed,
ranged params; a spec never carries GLSL, and an unknown stage or param is
refused. `lab.describeCatalog().styleChain` lists the stages, each with
its class, params, ranges, cost and an example; [Stages](#stages) below
describes them.

```json
{ "version": 1, "seed": 5, "grain": 0, "layers": [{ "type": "sky" }], "style": [{ "type": "<stage>", "mix": 0.8 }] }
```

Every stage also takes:

| Param | Type, range | Default | Does |
|---|---|---|---|
| `mix` | number, 0..1 | 1 | how much of the stage shows over its input; 0 leaves the input unchanged |
| `quiet` | number, 0..1 | 0.6 | how far the stage's high-frequency work (a screen, hatching, grain, a dither) is turned down inside the bar band, so the bar stays calm; it fades out over 24 design px below the band |
| `region` | `{ top, bottom, feather }` | whole canvas | where the stage applies: `top` and `bottom` are positions on the y axis, in any form a layer's position takes (a fraction, an anchor such as `bar`, `horizon`, `focus`, `open` or `thirds.bl`, `{ at, d }`, or `{ mirror: "subject" }`, which needs a subject layer; default 0 and 1), `feather` a soft edge in design px (0..400, default 0). `top` must land above `bottom`: two fractions out of order are refused by the validator, and anchors that land out of order in the scene's composition (`{ "top": "horizon", "bottom": "bar" }`) fail the render with a sentence |
| `layers` | `"solid"`, `"all"`, or a list of layer indices and layer types | everywhere | only where these layers are on top, per pixel from the [G-buffer](#the-g-buffer): `["sun"]`, `[2, "ridges"]`, `"solid"` (every layer that has an ID). `"all"` is the same as leaving it out |
| `exceptLayers` | `"solid"` or a list, as `layers` | none | everywhere except where these layers are on top: `exceptLayers: ["sun"]` keeps the sun clean. A stage takes `layers` or `exceptLayers`, not both |
| `note` | text, up to 200 characters | none | a comment; it changes the scene's hash like any key |

Colors are palette roles and lengths are design px, as in layers, so a
styled scene re-themes with any look and a 2560- and a 3840-wide bake are
the same picture.

The validator enforces these rules and never reorders a chain:

- **Class order.** Each stage has a class: 1 paint, 2 tone, 3 line,
  4 material, 5 lens, 6 print, 7 grain. Stages must appear in that order
  (equal classes in any order). A stage can span classes: a `film` with
  grain runs from lens through grain, and no stage of a class it spans may
  follow it. A stage out of order is refused with the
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

#### The G-buffer

A stage that needs the scene's structure (an outline along layer edges, a
paper shadow under each layer) reads the G-buffer: the scene drawn a second
time in ID mode into one more RGBA8 image, the size of the output. Per pixel:

| Channel | Holds |
|---|---|
| R | the layer's index in `layers` + 1; 0 where no solid layer is |
| G | depth, 0 far to 255 near: the sky is 0; the other solid layers share 1 to 255, each later one a step nearer; a `ridges` or `waves` layer takes one step per band; `terrain3d` and `scene3d` write their true view depth inside their step |
| B | the sub-index inside the layer: a ridge or wave band, a tree of a forest, a spire, a facet, a building's walls, roof and each window |
| A | coverage: 255 where a solid layer is, 0 where none is |

Only solid layers (land, sky, buildings, suns, water and the like) write
an ID; `lab.describeCatalog().styleChain.gbuffer` lists every layer type's
class. A `scene3d` layer's room and props are one ID; its window's glass is
a hole, so the sky and sun seen through it keep theirs. A `fill`, `waves`,
`water`, `terrain3d` or `scene3d` layer under 0.5 opacity is a tint and
writes none. Light and marks (glow, stars, patterns, shaders,
linework) write none, so a faint pattern never claims the canvas, and the
filters leave the IDs below them as they are. In ID mode a solid layer draws flat,
without its light, gradients or anti-aliasing, so an edge pixel holds one
ID; where Chromium anti-aliases a clip path anyway, the blended pixels are
resolved to the nearer layer's ID and the layer is marked `clipped` in the
ID list.

`layers` and `exceptLayers` scope any stage by it, and
`lab.wallpaperIdMap()` (`lab_wallpaper_id_map`) draws it for any scene, as a
false-color view (a hue per layer, lighter nearer, a dark line at every
edge) or as the raw bytes, with every ID and the share of the canvas it
covers. Look at it before scoping a stage.

A chain that reads the G-buffer costs more: 0.8 passes plus
the scene's solid layers priced again by the layer model, without their
light or mirror; a `terrain3d` reuses its mesh and adds a flat `COST.gl`
(1.4) for its ID bitmap. A scene with heavy solid layers can have no room
for one.

> **Symptom:** `style[0].layers[0]: layers[1] is a glow, which writes no ID`.
> A scope names only solid layers. Name the layer under the glow, or use
> `exceptLayers` to leave the solid layers around it out.

#### Stages

**`quantize`** snaps each pixel to a few palette colors, with an optional
ordered dither between the two nearest. Name the colors one of two ways:

- `roles`: 2 to 8 roles; each pixel goes to the nearest in OKLab.
- `ramp` and `steps`: 2 to 6 roles, first to last, and `steps` tones
  evenly along them (mixed in OKLab). A pixel's OKLab lightness picks its
  place: it falls between the two steps whose lightness brackets it, so
  `"ramp": ["ink", "paper"]` reads the scene as tones of ink on paper. This
  needs the ramp's lightness to run one way (dark to light or light to
  dark). A ramp that turns back (`["ink", "paper", "ink"]` under most
  looks) spaces its steps evenly from the first role's lightness to the
  last's instead, and when the two ends have the same lightness (within
  0.02) the whole 0..1 lightness range maps onto the ramp evenly.

```json
{ "type": "quantize", "roles": ["ground", "near", "horizon", "paper"], "dither": "blue", "cell": 2, "spread": 0.8 }
{ "type": "quantize", "ramp": ["ink", "paper"], "steps": 5, "dither": "none" }
```

| Param | Type, range | Default | Does |
|---|---|---|---|
| `roles` | 0 to 8 colors | `[]` | the colors to snap to (2 or more); give this or `ramp`, not both |
| `ramp` | 0 to 6 colors | `[]` | a ramp, first to last (2 or more); give this or `roles` |
| `steps` | integer, 2..16 | 4 | tones along the ramp, its ends included (`ramp` only) |
| `dither` | `none`, `bayer4`, `bayer8`, `ign`, `blue` | `blue` | the threshold map: none (flat bands), a 4x4 or 8x8 Bayer matrix, interleaved gradient noise, or a 64x64 blue-noise map |
| `cell` | number, 0.5..16 | 1 | the dither's cell in design px, rounded to whole output px (at least 1): 1 is fine grain, 2 to 4 a chunky print. Edges stay at full resolution; only the dither pattern is coarser |
| `spread` | number, 0..1 | 1 | how wide the dither is: 1 keeps each area's average color, 0 is the hard split (the same as `none`) |

- **Class depends on `dither`.** With `"dither": "none"` it is a tone
  stage (class 2): flat bands that line and lens stages can follow. With a
  dither it is the chain's print stage (class 6) and adds noise, so it
  needs `"grain": 0` and no other print or noise stage (at `"spread": 0`
  it adds no noise, and grain is allowed).
- **Linear light.** The dither picks between the two nearest colors so
  that an area's average matches the input in linear light: an sRGB 128
  grey dithered in black and white is 21.6% white, the way the eye
  averages it, not 50%. This holds for `roles` and for a ramp whose
  lightness runs one way; a ramp that turns back keeps only its order.
- **`quiet`** narrows the dither inside the bar band the way `spread`
  does, toward flat color.
- **Seeded.** The spec's seed offsets the threshold map, so two scenes do
  not share a pattern.
- A per-layer ramp (`"ramp": "per-layer"`) needs the G-buffer and is not
  available yet; `ramp` takes roles only.

Cost: one point-wise pass, merged with point-wise neighbors; more roles,
more steps and a dither each cost more taps. Four dithered roles cost about
1.85 of the 8.5 passes.

`scripts/quantize-check.cjs` checks the page's output against a CPU model
of the shader (`tests/chain/quantize-model.ts`) for every mode, dither and
cell. The blue-noise map is generated by our own void-and-cluster code
(`src/wallpaper/chain/stages/blue-noise.ts`); `node scripts/blue-noise.mjs`
writes the committed data, and a test regenerates it and compares.

**`paper`** turns the scene into cut paper stacked in a shallow box. Each
solid layer is a sheet of card: it casts a short, soft shadow onto the
sheets behind it, away from the light; a thin highlight catches its cut
edge on the side facing the light; and every sheet, the sky included, has
its own faint fiber and paper tone, so two sheets of one color still
separate. It reads the [G-buffer](#the-g-buffer), so it works on any
scene's solid layers without new geometry.

```json
{ "type": "paper", "light": "focus", "shadow": 0.35, "depth": 14, "softness": 6, "shadowColor": "ink", "edge": 0.4, "fiber": 0.06 }
```

| Param | Type, range | Default | Does |
|---|---|---|---|
| `light` | anchor | `focus` | where the light stands: `focus`, `horizon`, `bar`, `open`, a `thirds.*` or `golden.*` point. Shadows fall away from it |
| `shadow` | number, 0..1 | 0.35 | how dark the shadows are, multiplied toward `shadowColor`; in light looks keep it near 0.25 |
| `depth` | number, 2..40 | 14 | how far a shadow reaches from its casting edge, design px. The light stands in front of the box, so shadows are shorter near it: full length 480 design px away, none at the light |
| `softness` | number, 0..16 | 6 | the shadow's soft edge, design px; it also lays a faint contact shadow just past every cut edge |
| `shadowColor` | color | `ink` | the shadow's color, a role (`ink` or `ground`) |
| `edge` | number, 0..1 | 0.4 | how bright the highlight on each cut edge facing the light is; one design px wide (at least one output px) |
| `fiber` | number, 0..0.2 | 0.06 | the paper's fiber (about 8 by 2 design px, along an angle seeded per sheet, with a fine octave at 3) and each sheet's tone offset |

- **Material, class 4.** It comes after paint, tone and line stages, so
  shadows fall across lines, and before lens, print and grain. It adds no
  noise: a film's grain or a dither may follow it.
- **Light at the sun hides the shadows.** With the light at the `focus`,
  where a scene's sun usually stands, a sun casts no ring and the hills'
  shadows fall behind the hills in front. A light off to a side or above
  (`thirds.tl`) shows the paper cut best, as a lamp over the box would.
- **`quiet`** turns the fiber and the edge highlight down inside the bar
  band. The shadow is low-frequency and stays.
- **`layers`** limits where it draws, not what casts: a sheet outside the
  scope still shadows one inside it.
- **The same picture at every size.** Shadow lengths, the edge and the
  fiber are in design px.
- **Seeded.** Each sheet's fiber angle, fiber and tone come from its layer
  ID and the stage's seed.

Cost: one point-wise pass that merges into the pass before it, plus the
G-buffer: about 3.4 of the 8.5 passes at its defaults over a plain sky,
1.7 with every part at 0 (the G-buffer and the ID raster alone). Its
G-buffer reads at an offset count as two taps each (`FETCH_TAP`). With a
`film` and a scoped `quantize` it still fits over a four-ridge scene.
`scripts/paper-check.cjs` checks it in the bake's browser: each part does
what this table says, every part at 0 leaves the image's bytes as they
were, the picture is the same at two sizes, and it repeats to the byte.

**`film`** finishes the scene as if it were photographed on film.
Highlights over `threshold` bloom softly into the dark around them, a thin
rim tinted toward `halationColor` lights the dark side of the brightest
edges (the warm halo film gets around a bright sun), a vignette darkens the
corners farthest from the composition's `focus`, and a tonal grain sits in
the midtones and fades to nothing in black and white.

```json
{ "type": "film", "bloom": 0.35, "threshold": 0.72, "radius": 0.6, "halation": 0.25, "halationColor": "horizon", "grain": 0.05, "grainSize": 1.2, "vignette": 0.08 }
```

| Param | Type, range | Default | Does |
|---|---|---|---|
| `bloom` | number, 0..1 | 0.35 | how strongly light over the threshold glows into its surroundings |
| `threshold` | number, 0..1 | 0.72 | the luma light must pass to glow; only the part over it glows (a soft knee of 0.1 either side), so a pale sky just over it adds a little haze and a sun well over it a strong glow |
| `radius` | number, 0..1 | 0.6 | how far the glow spreads: about 10 design px at 0, about 150 at 1 |
| `halation` | number, 0..1 | 0.25 | how strongly the tinted rim lights the dark side of bright edges; the bright pixels themselves keep their color |
| `halationColor` | color | `horizon` | the rim's color, a role (`red` or `horizon` read as film) |
| `grain` | number, 0..0.2 | 0.05 | the grain's strength in the midtones |
| `grainSize` | number, 0.5..4 | 1.2 | the grain's cell in design px (the same cells at every output size), with a clumping octave at twice the cell |
| `vignette` | number, 0..0.5 | 0.08 | how far the corner farthest from the focus darkens (squared falloff from the focus, which keeps its color) |

- **Its class is split.** Bloom, halation and the vignette are lens
  (class 5); the grain is grain (class 7). A film with grain runs from
  lens through grain, so no stage after it may sit before grain: a print
  stage after it is refused, with the fix. A dithering `quantize` adds
  noise of its own, so the fix is a film with `"grain": 0` before it (the
  dither is the chain's grain). Before a print that adds no noise, split
  the film instead: one with `"grain": 0` before the print and one with
  only grain (`bloom`, `halation` and `vignette` 0) after it. A film with
  only grain is a grain stage; any other film is lens.
- **One noise source.** Grain over 0 adds noise, so the spec sets
  `"grain": 0` and holds no other noise stage. A film with `"grain": 0`
  adds none and keeps the top-level grain.
- **`quiet`** turns the grain down inside the bar band (1 removes it
  there). Bloom, halation and the vignette are low-frequency and stay as
  they are.
- **The same picture at every size.** The glow's width and the grain's
  cells are in design px: a 1920-, 2560- and 3840-wide render hash the same
  cells. Only an output whose pixel is wider than a cell (under 1600 px
  wide at the default 1.2, such as a small lab preview) shows one cell per
  pixel, so its grain looks coarser there than in the bake.
- **Seeded.** The grain is a hash of each grain cell and the stage's seed.

Cost: with bloom or halation, six passes (a bright pass and a blur at half
scale, a wider blur at quarter scale, the composite at full scale): about
3.5 of the 8.5 passes at its defaults, 4.1 at `radius` 1. Two films with
bloom fill the 12-pass budget. Without bloom and halation it is one
full-scale pass, about 1.0. `scripts/film-check.cjs` checks it in the
bake's browser: each part does what this table says, every part at 0 leaves
the image's bytes as they were, and it repeats to the byte.

**`riso`** prints the scene on a risograph. The picture is separated into
one to three spot inks over a paper, then printed plate by plate. Every
plate after the first is shifted a little and turned a fraction of a
degree, so a sliver of bare paper or a darker overprint line shows along
the edges of shapes. The ink is mottled where the drum starved, each plate
is screened, and the inks overprint subtractively: blue over coral reads
as a deep plum, and blue over yellow as green. The defaults print in the
land's darkest tone and red, so a dark look prints near black and a light
one in its own ink.

```json
{ "type": "riso", "inks": ["blue", "red"], "paper": "paper", "offset": 2.5, "rotate": 0.15, "grain": 0.5, "screen": "grain", "cell": 1.5, "tone": "fit", "mixing": "km" }
```

| Param | Type, range | Default | Does |
|---|---|---|---|
| `inks` | 1 to 3 colors | `["ground", "red"]` | the spot inks, as roles. The first is the key plate, which never moves. One ink is a mono print |
| `paper` | color | `paper` | the paper the inks print on. Inks only darken it, so use a light role |
| `offset` | number, 0..8 | 2.5 | how far each plate after the first is shifted, in design px, in a seeded direction |
| `rotate` | number, 0..1 | 0.15 | how far each plate after the first may turn about the canvas's centre, in degrees. At 0.15, a corner moves up to about 2.9 design px |
| `grain` | number, 0..1 | 0.5 | how much ink the drum starves away, in blotches of about 28 design px with a 1.5 design px paper tooth |
| `screen` | `grain`, `dots` or `none` | `grain` | how each plate's coverage becomes ink. `grain` is a stochastic speck screen, the risograph's own, from a blue-noise map. `dots` is an angled dot screen (15, 75 and 45 degrees). `none` is continuous tone |
| `cell` | number, 1..8 | 1.5 | the screen's cell in design px: the speck's size, or the dot screen's pitch. A speck rounds to whole screen pixels |
| `tone` | `fit` or `exact` | `fit` | `fit` maps the scene's black to the darkest overprint and its white to the paper before separating, so a dark scene keeps its steps. `exact` separates each color as it is, and the inks clip what they cannot reach |
| `mixing` | `km` or `multiply` | `km` | how overprints mix. `km` uses Kubelka-Munk over the colors' spectra (from [spectral.js](https://github.com/rvanwijnen/spectral.js), MIT). `multiply` multiplies in linear light |

- **Separation.** Each pixel becomes the coverages of the inks whose print
  is nearest to it. The print is the area-weighted mix of the paper, each
  ink alone and every overprint. A picture made only of those colors
  separates back to them, unless two of the inks are alike (below). A
  color the inks cannot make prints as the nearest one they can. An ink
  of the paper's own color prints nothing.
- **Alike inks.** An ink that looks the same as an earlier one (within
  0.02 in OKLab) is merged onto its plate. A repeated ink does not print
  darker. Two inks that differ but print alike in linear light (within
  30% of each other, measured against their contrast with the paper:
  two dark inks on white, or two near blues) keep their own plates and
  are pulled toward equal coverage. The split between them then changes
  smoothly from pixel to pixel, and the misregistration draws no seams.
  The pull costs accuracy: such a pair prints more like one ink than
  two, and a pure-ink color can move by up to about 34 levels (linen's
  `blue` alone, printed with its `accent`).
- **Three inks** almost always print a color at least as near as the
  best two of them would. The separation takes a fixed number of steps
  and alike inks are pulled together, so a few colors land on a worse
  answer: over random palettes, nine pixels in ten print within a level
  of the best two inks, and the worst about 23 levels further.
- **Known limitation: dark overprints.** Three distinct inks whose
  overprint is dark (a dark key and two colors, such as hearth's `red`,
  `blue` and `near`) can still print contour seams where the plates are
  misregistered: such a print can make one color two ways, and
  neighbouring pixels can pick different ones. Tracked in
  [YAC-1211](https://linear.app/yackey-labs/issue/YAC-1211).
- **Duotone** is riso with two inks, `offset` 0, `rotate` 0, `grain` 0 and
  `screen` `none`. With `tone` `exact`, it gives back a picture printed in
  two distinct inks. With two alike inks, it moves colors by up to about
  34 levels, as above.
- **Print, class 6.** It comes after every other class except grain. A
  chain takes one print stage, so riso cannot share a chain with a
  dithering `quantize`.
- **Noise.** With a screen or `grain` over 0, riso adds noise. The spec
  then sets `"grain": 0` and holds no film grain. A duotone adds none.
- **`quiet`** turns the screen and the grain down inside the bar band. At
  1, the band prints in continuous tone with even ink. The
  misregistration stays.
- **The same picture at every size.** Offsets, cells and noise are in
  design px. A speck's cell rounds to whole screen pixels, so at sizes
  where it is not a whole number the specks are a little larger or
  smaller.
- **Seeded.** Each plate's direction, turn, grain and specks come from the
  stage's seed.

Cost: two full-scale passes, a separation and a print. A mono print takes
about 1.6 to 2.2 of the 8.5 passes, a duotone 2.9, the defaults 4.0, and
three inks 6.4. `km` costs no more than `multiply`, because the
overprints are mixed once per scene, not per pixel. Riso with `paper` and
a blooming `film` is over budget for most scenes.

`scripts/riso-check.cjs` checks it in the bake's browser:

- the GPU's print matches the CPU mirror in `riso.ts`, with either `tone`;
- a gradient through alike inks, misregistered, prints with no seams;
- the key plate stays put while the others shift and turn by the right
  amount;
- the screens keep each area's average;
- grain mottles, and `quiet` 1 clears the bar band byte for byte;
- the picture is the same at two sizes, and it repeats to the byte.

#### Adding a style stage

1. Write `src/wallpaper/chain/stages/<type>.ts` exporting a `StageDef`
   (`src/wallpaper/chain/types.ts`), and add it to `SHIPPED_STAGES` in
   `src/wallpaper/chain/stages/index.ts`. The registry checks the
   definition at startup.
2. Declare `type` (camelCase), `class` (1 to 7, or a function of the
   params when a param moves it), `help`, `params` (the same `ParamDef`
   kinds as a layer's; colors are roles), `example`, and `addsNoise` if
   it adds grain or a dither. Do not declare `mix`, `quiet`, `region`,
   `layers` or `exceptLayers`: the runner owns them. A rule across params
   (`quantize`: `roles` or `ramp`, not both) goes in `check(params)`,
   which returns an error sentence or null. A stage that splits itself
   across classes (`film`: lens parts at 5, grain at 7) declares
   `lastClass(params)`, where it ends, and `split`: its two parts
   (`early(params)` and `late(params)`) and how an error words a fix,
   `clean(it)` to split it around a stage that belongs between and
   `noisy(it)` to drop its late part when another stage adds noise. The
   validator builds each fix it could offer (a move, or either stage's split
   or drop) as the chain it would give, and offers only the ones that leave
   that chain in order and within the pass budget.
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
   registry refuses a bare name). The pass declares `$mix`, `$quiet`,
   `$region`, `$seed`, `$scope`, `$src`, `$in` and `$p0`, `$p1`... for the
   stage itself, so the registry refuses a `$` name, table or uniform that
   takes one. `uniforms(params, ctx)` returns a value for each `$` uniform
   by its bare name; scale lengths by `ctx.k` and resolve colors with
   `ctx.color`. `$seed` (uint) is the stage's seed: the spec's seed plus
   7919 times its place in the chain plus one. Use the prelude's `sHash`
   for noise, integer pixel coordinates, constant loop bounds, and no
   clock. Fixed data too big for a uniform (a threshold map, a lookup
   table) goes in `tables`: RGBA8 bytes by name, declared in the GLSL as
   `uniform sampler2D $name;` and read with `texelFetch`. The runner
   uploads each once per renderer. Do not put it in a large GLSL `const`
   array: SwiftShader runs one many times slower.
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

### Places: skyline and lit windows

`skyline` draws a city across the lower part of the canvas, standing on
`base`, the shore (the horizon by default). Put a `water` layer after it at
the same height for the reflection (the water's ripples break every lit
window into streaks), or `dunes` for ground. Nocturne's wallpaper is one.
It is a focal subject: the landmark tower stands at `x` (the focus by
default) and the critique checks that tower.

**`archetype` picks one of five invented cities**, none of them a real
place, and none of their towers modeled on a real building:

| Archetype | The city | Its landmark |
|---|---|---|
| `harbor` (default) | a dense core on a bay: set-back towers, water towers, masts | a tower with setbacks from one side and a slanted or flat top |
| `rain` | a rain megacity: tall slabs in 4 bands, heavy mist between them, masts everywhere, cyan and magenta light | a tall slab, a slanted top or a lantern, a needle |
| `desert` | low and warm: flat roofs and small domes, 2 bands | a needle tower with a wide lit deck |
| `riverside` | an old riverside: low stone rows, gables, domes and spires | a domed hall on a drum, with a lantern |
| `alpine` | a small town: steep gables (put mountains behind it) | a slender tower with a steep pyramid roof |

The archetype sets the city's build: its height distribution, setbacks,
roof shapes, window grid and its landmark recipe. The landmark is built
from generic parts (tiers, a crown, a lantern, a needle, a deck), and the
seed picks among them, so each seed gives a different tower. The archetype
also fills `bands`, `count`, `height`, `landmarkHeight`, `windows`,
`clusters`, `mist`, `roof` and `lights` when the layer leaves them out
(`lab.describeCatalog()` marks them "left out: the archetype's value"). **A
param you set always wins**: `{ "archetype": "rain", "bands": 2 }` is a
two-band rain city. The validator leaves those params out of the
normalized spec instead of filling a default.

- **Depth bands** (`bands`, 1 to 4) are drawn far to near, colored from
  `far` through `mid` to `near` and mixed toward `haze` by `mist`, with a
  haze gradient at the foot of every band except the nearest. The band
  behind the nearest is downtown: the tallest towers, gathered around `x`.
  The nearest band is a lower waterfront. With 3 or 4 bands the farthest
  band is a hazy silhouette with only a sprinkle of lights.
- **Towers** (`count` per band, 8 to 120) never overlap within a band. Each
  is a stack of set-back tiers drawn as one polygon. `roof` sets the share
  of towers with a roof shape from the archetype's set: water towers on
  stilts, antenna masts with a `beacons` light, AC boxes, stepped crowns,
  domes, spires and gables.
- **The landmark** (`landmark`, `landmarkHeight` to its tip) is the
  archetype's own tower, with a beacon on its tip. Its windows are lit in
  whole floors, a stronger run than its neighbors. Its `rim` of light falls
  on the side facing the focus, or on both sides when it stands at the
  focus.
- **Windows**: each building takes one color from `lights` (1 to 3 roles;
  the default is `glow`, `sun` and `paper`, because `star` is ink under a
  light look) and a lit share hashed from the building: 10 to 50% at
  `windows` 0.5, double that at 1, none at 0. `clusters` sets how lit
  windows group: 0 scatters them, 1 lights whole floors together. Unlit
  windows keep a trace of light, never pure black.
- **Nothing reaches into the bar band.** Towers, roof shapes, the landmark,
  the beacons' halos and the mist stop 0.03 of the height under it (at
  least 24 px), the validator's default `keepClear` margin, so a skyline is
  never refused by default; under a wider `keepClear.margin` a tall one is,
  with the reason.
  The keep-clear rules box it (the full width, from its tallest possible
  point to its shore) and warn when the one-window layout covers its
  landmark.

Every window and tower edge is snapped to a whole pixel of the output, so
thousands of 2 to 9 px windows stay crisp at 2560x1440 and 4K instead of
shimmering into gray. Because of that snapping its markup depends on the
output size (other SVG layers render the same body at any size). The same
spec renders the same bytes at a given size, and another `seed` builds
another city.

It is cheap: all the lit windows of one color are one path filled by one
gradient, so a band is at most 8 elements however many windows it has. A
harbor skyline with the archetype's values costs about 0.5 of the budget,
the largest about 2.7.

The lit windows come from a helper, not a layer:
[`src/wallpaper/places/lights.ts`](src/wallpaper/places/lights.ts)
(`litWindows`). Give it facades (a rect and a window width, in output
pixels) on one floor grid, the resolved light colors, the density and
`clusters`. It returns one path per color, one shared gradient per color
and one path of unlit windows. Every decision is an integer hash of (seed,
building, floor, column), so the result does not depend on the order the
buildings are drawn in. A new "places" primitive with lit windows uses it.

### Star trails and the observatory

`stars` takes `trails` (0 to 1, default 0): each star becomes an arc around
`pole`, all sweeping the same angle, up to a quarter turn at 1. That is a
long exposure: short arcs near the pole, long ones far from it. At 0 the
layer draws dots, and `pole` and `tints` are ignored.

- `pole` is `[x, y]`, two positions. The default,
  `[{ "at": "focus", "d": 0 }, { "at": "bar", "d": 0.2 }]`, is on the canvas
  in the open third, a fifth of the height under the bar, so whole rings
  circle a center above the subject. A pole off the canvas gives long,
  nearly straight arcs.
- Trails come in three tiers: most faint, some brighter, a bright few. The
  bright ones each take a color from `tints` (1 to 4 roles, default `star`,
  `glow`, `accent`). Each tier is a little wider than the last, all under
  1 px. Each tier and tint is one path, so 600 trails are at most six
  elements.
- Trails stay inside the stars' band, below the bar band when `calm` is on.
  The arcs are cut there exactly, then fade in over the band's first fifth
  and out again toward its bottom, so the top of the screen stays calm and
  the horizon clear.
- Use fewer stars than for dots: 120 to 240.

`building` takes `kind: "observatory"`, 1.4 times the cabin's scale at the
same `size`:

- `trim` is the dome's lit side; its shadow side mixes toward `body`, the
  drum. `rim` (default `horizon`, or `none`) is the sky's light along the
  shadow side's edge.
- `slit` (0 closed, a seam; 1 a fifth of the dome wide) opens the slit onto
  `slitColor`, with the warm `detail` light glowing low inside and rising
  as a faint beam above the dome.
- A door with a lamp in `detail` pools light on the ground.
- It stands on `on`/`line` like the cabin, and its drum reaches down to the
  ground on a slope.

`slit`, `slitColor` and `rim` shape only the observatory: on any other kind
they are refused with the reason, even at their defaults. For depth, put
a `glow` at the horizon before the ridges it stands on.

```json
{ "type": "stars", "count": 240, "trails": 0.42, "size": 1.6 },
{ "type": "glow", "x": "focus", "y": "horizon", "rx": 1500, "ry": 340, "opacity": 0.45 },
{ "type": "ridges", "count": 4, "peakAt": "focus", "peakHeight": 200 },
{ "type": "building", "kind": "observatory", "x": "focus", "on": "land", "line": 0, "size": 1.35, "slit": 0.8 }
```

### Places: `bridge`

`bridge` is a long bridge seen side-on, a focal subject, in SVG:

- **`kind`**: `suspension` (two towers `span` apart: the main one at `x`,
  the second toward the wider side of the canvas; a main cable hanging as a
  catenary between their tops, `sag` 0 to 1 of the way to the deck; side
  cables down to anchorages; `hangers` as a comb), `arch` (one elliptical
  arch `span` wide, its crown `towerHeight` above the deck, with hangers
  where the rib is above the road and spandrel posts where it is below;
  `towerHeight: 0` is a deck arch) or `viaduct` (a flat deck on a wall of
  round arches, each `span` wide, one centered on `x`). `sag` is refused
  on any kind but `suspension`, and `towerHeight` and `hangers` on a
  `viaduct`, where they would draw nothing.
- The deck runs edge to edge at `deck` (default just above the horizon) and
  rises a little over a suspension or arch span. Piers, tower feet and the
  viaduct's wall run to the bottom, so put `water` after the bridge: it
  covers what is under its waterline and mirrors the towers, cables and
  lamps.
- **`lamps`**: a role (default `glow`) or `none`: a dotted lamp line along
  the deck (`lampStep` px apart, a seeded few dark) and beacons on the tower
  tops. **`glow`** is the opacity of one soft halo over the whole lamp
  line: a single blurred stroke whose filter region is the deck's band, so
  it costs a strip, not the canvas.
- Towers, crowns, beacons and the halo stay out of the keep-clear rule's
  bar band (the bar plus `keepClear`'s default 0.03 margin, at least 24 px)
  whatever `towerHeight` says, and a `deck` inside it is lowered out of it,
  so a bridge passes the bar rule at its defaults. The rule boxes the bridge
  as its whole width from the highest beacon down, so a larger
  `keepClear.margin` refuses a bridge that reaches into it. Its main tower
  (or crown, or the arch at `x` for a viaduct) is the subject the
  one-window warning checks and a `{ "mirror": "subject" }` counterweight
  reflects.
- Hangers, posts, towers and piers are drawn in whole output pixels (the
  layer maps its marks to the bake size), so a comb of hangers stays crisp
  lines at 4K: 1 px wide up to 1440p, 2 px at 4K.

The cable curve is a shared helper (`src/wallpaper/places/catenary.ts`:
`catenary(from, to, sag, segments)`), also used by `rooftop`'s string of
bulbs.

### Places: `rooftop`

`rooftop` is a foreground framing layer in SVG: the viewer stands on a roof.
Put it last (before any filter).

- **`edge`**: `auto` (default: the edge beyond the focus, `both` for a
  centered composition; with the default `right` composition that is the
  side scoot's default window layouts leave open),
  `left`, `right` or `both` (two roofs with an opening under the focus).
  **`reach`** (0.15 to 1, default 0.5) is how much of the width the roof
  covers. **`top`** is the roofline (default 0.8, the bottom fifth); it is
  kept in the lower 45% of the canvas whatever it says.
- The parapet runs in one to three seeded steps. On it stand a wooden water
  tower on a steel stand with a conical cap and a ladder (**`watertower`**,
  default true, at **`towerX`**, default 0.95: off the roof it is mirrored
  across the canvas, then moved whole onto the nearest roof), and vents, AC
  boxes and potted trees (**`props`** 0 to 1, default 0.5). Every prop
  stands whole on one parapet run.
- **`bulbs`**: a role (default `glow`) or `none`: two poles on the roof and
  a string of small bulbs hanging between their tops as a catenary
  (`catenary.ts`). **`glow`** is the opacity of one soft halo along the
  string, its filter region the string's box. No tree stands under the
  string, and the tower is never between the poles.
- **`color`** (default `ground`) is the silhouette and **`rim`** (default
  `none`) a thin lit edge along the parapet tops.
- Props are scaled down when the roofline is high, so the water tower (the
  tallest) and the halo stay under the keep-clear rule's bar band at any
  `top` and bar height; the keep-clear rule does not box it for that
  reason. Legs, braces, ladder rungs and poles are drawn in whole output
  pixels.

### The scene library

Wallpapers that belong to no look live in
[`src/scenes/<name>.scene.json`](src/scenes/). They name only roles, so
each re-themes with whatever look applies it. `lab.listScenes()` lists them
after the looks' own scenes, `lab.presetScene(name)` returns one, and the
Generate tab's scene menu offers them. Composing one into a
look and exporting it is how it reaches scoot, as that look's WebP;
`node scripts/wallpapers.cjs --scenes DIR` bakes each under afterglow and
linen. [LOOKS.md](LOOKS.md#the-scene-library) describes each one.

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
expensive gap effects, and the advisory image metrics (see
[The critique loop](#the-critique-loop)). `wallpaper.layouts` checks the subjects against
the layouts scoot's default config gives a workspace (gap 12, new columns at
1/2 width from the left edge, under the look's bar): `empty`, `one-window`
and `two-columns`, each with its `visibleShare` and, per subject, `shown`
(the share of the subject's body nothing covers) and `visible` (half or
more). Each subject in `wallpaper.subjects` lists the layouts that hide it in
`hidden_in`. Two default columns fill the output (`coversAll`), so hiding a
subject there is reported but not an issue. `wallpaper.aspects` repeats
that check at each shape the scene bakes at (its `outputs.aspects`, 1920
wide, under the default bar), with each subject's `hidden_in` there; a
shape that hides a subject 16:9 shows is an issue (`at 9:16: ...`). The
validator's keep-clear rules name such a shape the same way, once. Contrast is
checked twice: palette pairs, and the pairs as the scene draws them in both
fidelity modes (`contrast.drawn.native` and `.aspirational`): bar text over
the wallpaper behind it, the launcher's rows and selected row, popups and
notification cards, with per-app colors and surface opacity applied.
`gaps.costs` counts the CPU cost of what the current mode draws;
`gaps.setCosts` counts every gap effect the look sets.

To see the result, call `lab.preview()` (below), screenshot the stage
(`agent-browser screenshot`, or the `.frame` element), or call
`lab.wallpaperFile({ type: "png", width: 960 })` for the wallpaper alone.

### The critique loop

Render, score, adjust: look at the desktop, read the issues, change the
spec, and search seeds or one parameter instead of shipping the first spec
that validates.

```js
const p = await lab.preview()            // [lab_preview] { desktop, wallpaper }: base64 PNGs, 480 px wide
const c = await lab.critique()           // [lab_critique] c.wallpaper.image: the metrics; c.issues: what to fix
const s = await lab.sweep({ spec, seeds: [1, 2, 3, 4, 5, 6, 7, 8] })   // [lab_sweep] scores and a preview per seed
const t = await lab.sweep({ spec, param: { layer: "sun", key: "r", values: [90, 120, 150] } })
lab.composeWallpaper({ ...spec, seed: 6 })   // apply the one you pick
```

**`lab.preview({ slot?, width?, layout? })`** returns `desktop` and
`wallpaper`, each a base64 PNG in one piece (`mime: "image/png"`), plus
`width`, `height` and `bytes`. Judge the desktop image first: it is the
wallpaper as the stage shows it in native mode, under one of scoot's default
layouts (`layout`: `"empty"`, `"one-window"`, the default, or
`"two-columns"`, which fills the output), with terminal windows and the bar
drawn from the look. `width` is
320 to 640 (default 480); the height follows the output's aspect. The desktop
is drawn from the rects and colors the lab models, not captured from the
stage: text shows as bars of its color (`LAB_APPROXIMATIONS`,
`preview-desktop-model`). The picture has no grain: the scene is drawn at
the preview's size and the bake's grain is left out. The bar and windows
follow the stage's surface toggles and output, read once when the call
starts. A response is kept under 1,000,000 base64 characters: when the two
images together would pass that, `wallpaper` is null and `dropped` says so.

**Image metrics.** `critique()` measures the wallpaper at 480 px wide,
before grain, and reports `wallpaper.image` (null without a browser
canvas). Each metric is advisory, like the bar band's calm, and raises an
issue past its limit (`ADVISORY` in `src/critique/score.ts`):

| Metric | What it measures | Issue when |
|---|---|---|
| `busy[].sobel` | mean 3x3 Sobel magnitude (8-bit luma levels) under the windows of the `one-window` and `two-columns` layouts | over 60 |
| `focal.share` | share of a center-surround salience map (CIELAB, two scales, below the bar band) that falls in the `composition` third; a uniform texture scores about 0.33 | under 0.3, with a subject |
| `thumbnail[].ratio` | each subject's square against the ring around it at 1/8 of the output's scale, as a WCAG ratio | the best subject is under 1.25:1 |
| `banding.run` | the widest flat band in a smooth gradient (stairs of 1 or 2 levels), in output px, with the scene's `grain` | over 64 px and `grain` under 0.02 |
| `palette.drift` | share-weighted mean CIEDE2000 from the 5 dominant colors (seeded k-means in CIELAB) to the nearest palette role or mix of two roles (the point on the OKLab segment between them nearest the color, as `{ mix: [a, b], t }` mixes); `palette.clusters` lists each with its `role` or `mix`. The roles are the look's own: a spec's `pin` is judged against the role it replaces, so pinning away from the palette counts as drift | over 6 |

`lab/scripts/critique-calibrate.cjs` scores every look's scene and the
library against these limits; run it when you change a metric or a limit.

**`lab.sweep({ spec, seeds?, param?, width?, images?, layout?, slot?, palette? })`**
renders `spec` with the slot's look in native mode once per variant and
never applies one. `palette: { base, accent, contrast? }` draws every
variant with the slot's look repainted from those seeds, as
`lab.generateFromSeeds` would repaint it, without changing the slot. Give
one axis:

- `seeds`: 1 to 8 seeds;
- `param: { layer?, key, values }`: 1 to 8 values of one parameter.
  `layer` is a layer index or a layer type (its first layer); without it,
  `key` is a top-level key: `seed`, `grain`, `horizon` or `composition`.

Each variant reports what it set (`seed` or `value`), the validator's
`raster` and `elements`, `ms`, the image `metrics`, the bar band's calm,
each subject's `hidden_in` (the default layouts that hide it), its `issues`,
and `preview`, a base64 PNG of the desktop (`images: false` leaves the
previews out). A variant the validator refuses, or one that cannot draw,
reports `ok: false` with the reason and the sweep goes on. The sweep stops
starting variants after 20 s and reports the rest as `skipped`, and a
variant still drawing when that time runs out is reported as timed out; one
sweep runs at a time. The output and the surface toggles are read once, when
the sweep starts.

The whole response is kept under 1,000,000 base64 characters. Previews stay
in variant order while they fit; the rest are left out, each such variant
marked `previewDropped: true`, and `previews: { dropped, reason }` lists
them. A busy picture fits fewer: to see every variant, sweep four at a
time, or pass `images: false` and preview the ones you pick.

A sweep draws each variant at its own width. For a scene with only SVG
layers its metrics match `critique()`'s exactly; a scene's shader and
terrain3d layers are drawn at that width rather than the output's, so their
metrics can differ a little from `critique()`'s. Compare variants with each
other, and run `critique()` on the one you compose.

### Generating a wallpaper

The editor's **Generate** tab makes a new wallpaper without writing a
scene spec:

1. **Start**: pick a scene (the slot's own, a look's, or a library scene;
   one marked WebGL cannot be picked in a browser without WebGL2) and a
   style. **the scene's own** keeps it as drawn; `flat`, `duotone`,
   `lineart` and `pixel` follow `lab.describeCatalog().styles`' recipes
   (flat keeps the scene's subjects over two flat fills; the other three
   replace the scene's filters with a duotone of ground and glow, an ink
   outline, or a color pixelate). A scene with a `terrain3d` layer also
   takes a **terrain shape** and **terrain hour**. A look's scene can pin
   some roles to that look's hexes (afterglow pins its sky and glow); the
   pins stay only for the scene's own style on its own, unrepainted look,
   so anywhere else every color comes from the palette the variant is
   drawn with. The line under the menus
   shows the raster cost against the budget, or why the spec is refused
   (keep-clear, the raster budget, no WebGL2).
2. **Palette**: the slot (A or B; choosing B turns compare on) and either
   its look or three seeds (base, accent, contrast), as the Seeds tab
   takes them. Seeds draw the variants only; they repaint the slot when
   you keep one. A repaint from seeds (here or in the Seeds tab) leaves no
   color of the base look: the wallpaper's fill, glow and solid color, the
   lab's color tokens and the cursor take the new palette, and a slot that
   shows a scene gets that scene redrawn in the new colors, without its
   pins, as its own `wallpaper-<hash>.webp`. A slot whose wallpaper is an
   image you set (a photo) keeps it, and the export ships that image; a
   solid color stays a solid color. A refused redraw keeps the old
   picture, and the note under the buttons gives the reason.
3. **Variants**: 4 or 8 seeds from the first seed, **Shuffle** for random
   seeds, or **One parameter** (composition, horizon, grain, or a layer's
   numeric or enum param) with its values. **Generate** sweeps them
   (`lab.sweep`, four per call so every preview fits) on the default
   desktop, one window open. Each variant shows its critique (`clean`, or
   its issues as sentences), its raster cost, and a note when it is a
   look's own wallpaper (the same scene and seed); a refused variant shows
   the reason. Shuffle never deals a seed that gives a look's own
   wallpaper back.
4. **Keep** composes the variant into the slot (`lab.generateFromSeeds`
   first with seeds, then `lab.composeWallpaper`). A scene that takes over
   2 s to rasterize is refused with that reason, and the seeds' repaint is
   undone, so a refused keep changes nothing.
5. **Export** saves the slot's bundle (look.toml, look.nix, the scene JSON
   and the 1920-wide WebP, as [Use this look with Nix](#use-this-look-with-nix)
   describes) or the wallpaper alone as WebP or PNG.

Every control is a ui-sdk component with a name (`Generate start scene`,
`Generate style`, `Generate variants`, `Shuffle seeds`, `Keep variant 2`,
`Download bundle (.zip) of slot A`, ...), so `agent.act` and accessibility-tree
tools reach them. An agent building the same spec calls
`lab.generateScene({ from, style?, shape?, hour?, seed?, slot?, pins? })`
(`lab_generate_scene`; `pins: "keep"` or `"drop"`; by default kept only
for style `own` from a `from` scene whose look's palette the slot still
has, and dropped for a `spec`, a restyle or a repainted slot): it returns the validated `spec`, its `raster`
and `elements`, `gl`, `warnings` and `twin` (the look whose own wallpaper
it is, or null), and applies nothing. scoot gets what you keep as the
baked WebP, exactly as the lab drew it; scoot itself does not generate
(`LAB_APPROXIMATIONS`, `generate-in-the-lab`).

`scripts/generate-check.cjs` checks this flow in a real Chromium on the
built lab (`CHROME=<chromium> node lab/scripts/generate-check.cjs lab/dist`,
as for [the WebMCP check](#the-browser-check); CI's `lab` job runs it).

An exported scene is named after the look (its title) and loses the base
scene's description, unless it is a shipped look's own scene exported
under that look's name. The name is part of the scene's hash, so the
exported `wallpaper-<hash>.webp` follows it. The slot itself keeps its
file name.

### The wallpaper file

A composed look names its wallpaper `wallpaper-<hash>.webp`, where the hash
is of the normalized scene with its keys sorted, so the order a spec writes
its keys in never changes the name. That file is
`lab.wallpaperFile({ type: "webp", width: 1920 })`: 1920 wide at the
output's aspect (1920×1080, or 1920×1200 at 1280×800), the scene rendered
with its grain, WebP at quality 0.9 (`exportLook()`'s `wallpaperFile`
reports the same size). In the page the call returns `dataUrl`. Over
WebMCP, `lab_wallpaper_file` returns the base64 bytes in chunks of up to one
million characters: call it with `offset: 0`, then with `offset` set to the
returned `next` until `next` is null, and decode the joined `data`. At the
output's size the WebP reuses the bitmap baked by the last
`composeWallpaper` or `generateLook`, so that export draws nothing; for a
look you have not composed it draws the scene once. Other widths (2560 or 3840 for a larger output) and PNG
draw the scene once more, and a scene whose cost scaled by its pixels
passes the raster budget is refused: at 3840 a scene may cost at most a
quarter of the budget. The encode runs off the main thread.

### Determinism

A scene bakes to the same WebP every time. The checks below tell "our code
changed the picture" (always a failure until you re-bake) from "the browser
or CPU changed the bytes" (judged by eye).

- **Nothing in the generator reads a clock or an unseeded random.** Every
  random draw comes from the scene's seed (`svg.ts` `rng`).
  [`tests/determinism-lint.test.ts`](tests/determinism-lint.test.ts) parses
  `src/wallpaper/`, `src/scenes/` and `src/tokens/color.ts` and fails on any
  read of `Math.random`, `Date`, `performance.now`,
  `crypto.getRandomValues` or `crypto.randomUUID`, however it is spelled
  (`Math["random"]`, `performance?.now`, destructuring, an alias of `Math`).
  The only exceptions are the timing guards it lists, each with its reason.
- **The GL layers' geometry is pinned exactly, in `pnpm test`.**
  [`tests/geometry-golden.test.ts`](tests/geometry-golden.test.ts) hashes the
  terrain mesh (positions, indices, normals, camera pitch) as raw bytes for a
  fixed set of jobs and for every terrain3d layer in the library and the
  looks, and every buffer a scene3d layer builds in JS (positions, normals,
  uvs, colors, baked AO, indices). It reports changed, new and removed jobs separately. Changed means
  the geometry moved; if you meant that, or for a new or removed scene, run
  `SCOOT_LAB_REBASELINE=1 pnpm vitest run tests/geometry-golden.test.ts`,
  commit `tests/fixtures/geometry-golden.json`, and re-bake any shipped
  wallpaper it moves.
- **Each shipped wallpaper has a manifest**,
  `looks/<name>/wallpaper.bake.json`, written by `wallpapers.cjs`
  (`scripts/manifest.cjs` defines it). It records the source (hashes of
  the scene, the palette, the SVG our code makes of them and the code that
  rasterizes and draws it), the bytes (the WebP's and each GL layer's
  hashes) and the environment (Chromium, WebGL renderer, bake flags, CPU
  feature flags). Code is hashed as parsed, so a comment or reformatting
  never changes it. The bake's time and memory are recorded too (`memory`:
  the buffer estimate, the page's JS heap and the peak resident memory of
  the renderer and GPU processes over the job, each summed over its
  processes, so an upper bound), but nothing checks them.

What each check guarantees:

- **On any machine, with no browser** (`pnpm test`, and first in
  `verify-bakes.cjs`): the manifest names the committed WebP, and its source
  matches the tree. Any change to the generator, the palette derivation, the
  color math or the bake's raster code that changes the SVG or the raster
  step for a shipped scene fails here, however small its effect on the
  pixels. An edit that leaves the SVG and the code the same (a comment,
  reformatting, a refactor that writes the same SVG) passes; a code change to
  `rasterize` (or, for a scene with GL layers, `compositeRaster`) or the GL
  bundle fails even if it moves no pixel. A failure means re-bake; if the pixels did not move,
  `verify-bakes.cjs --write` on a machine that reproduces the WebP byte for
  byte records the new source.
- **In the manifest's own environment** (same Chromium, WebGL, flags and CPU
  flags): `verify-bakes.cjs` re-bakes, and the WebP and every GL layer's
  RGBA must match byte for byte.
- **In another environment**: the bytes may differ without anyone changing
  the picture, so the re-bake is compared with the committed WebP by eye
  ([`src/wallpaper/perceptual.ts`](src/wallpaper/perceptual.ts), CIEDE2000):
  no pixel over 2 ΔE00, at most 0.1% of pixels over 1 ΔE00, and the bar
  band's luminance mean and stdev within 0.5% (the band is the default bar's
  height). This tier only covers browser and CPU drift: a Chromium update
  that moves pixels by less than the gates passes here.
- **`verify-bakes.cjs --write`** records a manifest for a committed WebP
  without changing it. If this environment reproduces the file, the
  manifest is a full one. Otherwise, for a file with no manifest yet, it
  has `toolchain: null` and the perceptual comparison it passed (`adopted`),
  and it is always checked by eye; its source is still recorded and still
  checked. It refuses to adopt over a manifest whose source has changed.
- **The bake refuses to run without WebGL2 on SwiftShader**, or with a
  `CHROME` that is not an executable. The scripts check the renderer string
  before any GL job, so a missing context fails loudly instead of baking a
  scene without its GL layers.
- **`scripts/gl-determinism.cjs`** renders every library scene under
  afterglow and linen, twice in one browser and once in a fresh one, at
  1920x1080. Each GL layer's RGBA, its encoded bitmap and the WebP must be
  identical all three times.

The pinned toolchain is nixpkgs' Chromium at the flake's nixpkgs rev,
driven by the lab's locked `playwright-core`; `CHROME` names the binary.
SwiftShader compiles shaders for the CPU it runs on, so a machine with other
CPU features can bake other bytes. That is why the CPU flags are part of the
environment and why the perceptual check exists.

CI's `lab-gl` job runs `gl-determinism.cjs` and `verify-bakes.cjs` with the
pinned Chromium whenever something that decides a wallpaper's pixels
changes.

To re-bake after an intended change, run `node scripts/wallpapers.cjs
<name>` with the pinned `CHROME` and commit the WebP and its manifest
together.

## Designing a bar

A bar design is the bar's structure as data: which modules sit in `left`,
`center` and `right` (from the twelve the built-in default places), `shape`
(`span`, `islands`, `island`), `chrome` (`none`, `chips`, `separators`),
`margin` (`"gap"` or `"flush"`), `radius` (0-14), `padding` (0-24),
`spacing` (0-16), `opacity` (0.5-1), the `workspaces` pill shape and
`titleDot` (the title's app-color dot). Every field is a bar.toml key that
scootbar reads, so the exported file runs as is. `lab.barSchema()` has the
full schema.

In the editor's **Bar** tab: pick a seed, a mood and the look whose palette
judges the chips, then **Generate variants** (up to six distinct designs
from consecutive seeds; nothing is drawn yet). **Use** puts a variant in
the design JSON, where you can edit it. **Validate** checks it: each error
names its field and selects that field in the text when pressed.
**Compose into A** or **B** draws it in that slot's bar (B turns compare on
when it is off). **Export bar.toml** shows the chosen slot's composed bar,
with **Download bar.toml** and **Copy**. The Reference tab's Bar schema
card lists every field.

```js
lab.generateBar({ seed: 1, mood: "calm" })   // [lab_generate_bar] draws it in slot a
lab.composeBar({ ...design, chrome: "separators" })   // [lab_compose_bar] your own edit
lab.exportBar()                              // [lab_export_bar] { toml }: ~/.config/scoot/bar.toml ($XDG_CONFIG_HOME/scoot/bar.toml)
```

- **Moods** set the rules a design is drawn in. `calm` drops the minimap,
  moves the modules that come and go (media, bluetooth, brightness) to the
  right section's inner end and spaces things out. `dense` keeps every
  module and separates them with chips or separators. `floating` draws
  `islands` or one `island` on the gap margin (an island holds only what
  fits: it drops the minimap, media, brightness and the tray). `flush` is
  one square bar edge to edge. Without `mood`, the seed picks one.
- **The best of 24 candidates wins.** Each is scored on the balance between
  the left and right sections, whether its content fits (one island past
  55 % of the output scores zero), how visible chips are on the `look`'s
  palette (the state ladder's hover step against the bar; default look
  `afterglow`), the measured paint cost and how the end padding sits
  against the radius. The result's `critique` has each part and `reasons`
  says why the design is what it is.
- **The same seed, mood and look give the same bar.**
- **Coherence rules hold for every design:** `islands` and `island` need
  `margin = "gap"` (refused otherwise); underlined workspaces never sit in
  chips (a warning in `validateBar`); chips on a square bar are square.
- **The cost** of a design (`composeBar`'s `cost`, the critique's `cost`)
  comes from scootbar's measured paint times
  (`dev/benches/scootbar/bar-shape-chrome/`): a full repaint and a clock
  tick at 1x. A shape and chrome pair that was not measured borrows its
  nearest and says so.
- **The exported file** is the built-in default bar with the design's keys
  over it, so the icons and the notifications bell stay the same.
  `exportBar` refuses once the slot's bar was changed some other way (a
  look applied, a token set): compose again.
- **Applying a design to slot a shows the slot's own bar** (`setBarLayout("example")`). The layout is shared by both slots, so composing into slot b leaves it alone and warns when slot b's bar is not what the stage shows.

## Assets

`assets/` holds small third-party or original meshes (`<id>.glb`) that a
scene can use as set dressing: a rock, a boat hull, a kit piece. The
subject of a scene stays procedural and original; an asset only fills in a
shape the primitives cannot make. Every asset is recolored by role, so its
own materials are dropped. A scene names one as `"asset:<id>"`; the prop
registry (not built yet) resolves it through `src/assets/index.ts`, whose
`assetById(id)` returns the manifest entry and a loader that refuses an
unknown id or a file whose size or sha256 does not match the manifest.

**Sources and licenses.** Only `CC0-1.0` and `MIT` are allowed, and only
from these sources:

| Source | License | Evidence recorded | How to get the file |
| --- | --- | --- | --- |
| `kenney` (kenney.nl) | CC0-1.0 | https://kenney.nl/support | download the kit, pass `--file` |
| `polyhaven` (polyhaven.com) | CC0-1.0 | https://polyhaven.com/license | `--fetch <id>`, or download and pass `--file` |
| `ambientcg` (ambientcg.com) | CC0-1.0 | https://docs.ambientcg.com/license/ | download, pass `--file` |
| `scoot` (original work) | MIT | `LICENSE` | `--file` |

An asset's `url` must be on its source's host: kenney.nl, polyhaven.com or
ambientcg.com, and for `scoot` a github.com page (the commit, PR or
repository the mesh was made in).

None of these sources states the license per asset in an API: Kenney and
ambientCG publish none for models, and Poly Haven's API has no license
field. All three license every asset as CC0 by site policy, so the manifest
records that policy page as `evidence`. Two rules:

- Never use the Kenney logo (Kenney's own terms). Kit meshes are fine.
- Poly Haven's terms forbid scraping, and its API asks for a unique
  User-Agent (the intake sends `scoot-lab-asset-intake`). Fetch one asset
  at a time, by an id you picked on the site; never loop over the
  catalog. Only Poly Haven's assets are CC0: its renders, logos and page
  text are not, so do not commit them.

**Adding one:**

```sh
node scripts/asset-intake.mjs --id kenney-rock-03 --source kenney \
  --file ~/Downloads/nature-kit/Models/GLTF\ format/rock_largeA.glb \
  --url https://kenney.nl/assets/nature-kit
node scripts/asset-intake.mjs --id ph-boulder --source polyhaven --fetch rock_moss_set_01 --node rock_moss_set_01_rock02
```

A `.gltf`'s buffers must sit beside it: a relative path to a regular file
in its directory (no `..`, no absolute path, no symlink, no other URL
scheme) or a base64 `data:` URI. Compressed geometry (Draco, meshopt) is
refused: export it uncompressed. `--fetch` downloads only from
`dl.polyhaven.org` over https and checks Poly Haven's md5 for each file
(which catches a broken download, not a bad source).

The intake reads a `.glb` or `.gltf` (unzip a kit first), bakes the node
transforms, drops materials, textures, normals, UVs and every other
attribute, welds equal vertices, decimates to the triangle cap with
meshoptimizer, normalizes (longest side 1, centered on x and z, base at
y 0) and quantizes positions to int16 (`KHR_mesh_quantization`). It writes
`assets/<id>.glb` and adds the entry to `assets/manifest.json` (sorted by
id) with the sha256, size, triangle count, retrieval date and the
transforms it applied. The same input always gives the same bytes. It
refuses to overwrite an existing `<id>.glb` unless you pass `--replace`.
The loader has no normals to read: compute them, or use a flat-shaded
material.

| Option | Default | Effect |
| --- | --- | --- |
| `--tris N` | 1500 | triangle cap, 1 to 5000 |
| `--ao` | off | keep the occlusion map as a per-vertex `_AO` byte (PNG maps only; Poly Haven's are JPEG) |
| `--node NAME` | whole scene | take one node and its children (one rock from a set) |
| `--license SPDX` | the source's | must be on the allow-list and granted by the source |
| `--author NAME` | Kenney, ambientCG, or Poly Haven's API | required for `scoot` |
| `--url URL` | Poly Haven's asset page | the asset's page on the source's host; required otherwise |
| `--retrieved YYYY-MM-DD` | today (UTC) | the date the source file was taken |
| `--replace` | off | overwrite an existing id |

**Caps:** 200 KiB per asset, 4 MiB for all of them, 5000 triangles each.
A source may have at most 2,000,000 triangles, counted across every node
that instances a mesh (use `--node` to take one part of a larger file), and
no edge may be shared by more than 16 triangles (a fan or badly
non-manifold mesh, which makes decimation very slow). Exact duplicate
triangles are dropped.

**What CI checks** (`node scripts/check-assets.mjs`, in the lab job): every
file in `assets/` is a listed `<id>.glb` whose size and sha256 match its
entry; the license is on the allow-list and the source grants it; the caps
hold; each glb holds only triangles; and every `asset:<id>` a scene names
is in the manifest. `assets/manifest.schema.json` describes an entry for
editors.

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
               (WCAG, APCA, OKLCH), delta-e (CIELAB, CIEDE2000), contrast, seeds, desktop, lab-ext, presets,
               notify (header-first card), app-color (one color per app, twin
               of scoot-look app_color.rs), surface (the shared surface tokens,
               twin of scootui surface.rs), wallpaper (gradient accents),
               (scene/bar/shape.ts: the bar's shape and chrome, twin of
               scootbar render/shape.rs)
               describe (lab.describeTokens, bundled fonts)
src/looks/     proposals not yet shipped: look.toml, desktop config, scene, wallpaper
src/wallpaper/ the wallpaper generator: svg (PRNG, noise, context), prims (drawing),
               palette (roles), catalog (primitives), spec (validator, schema), render,
               grain (baked grain, file names), library (the scene library), styles
               (fill, emblem, linework), emblems (the emblem shapes), filters
               (duotone, pixelate, outline), perceptual (the re-bake's perceptual gates,
               on tokens/delta-e's CIEDE2000);
               places/: buildings, sky effects and architecture in their own modules
               (observatory, trails; lights: the seeded lit-window helper, skyline;
               bridge, catenary: a hanging cable);
               gl/: the WebGL layers (prims: shader and terrain3d, jobs, programs: the
               GLSL, terrain: the heightfield, shapes: dunes, mesas and snowfield, light
               and fog: the golden and blue hours, draw: three.js, bitmaps: the page's cache);
               gl/scene3d/: the scene3d layer (layer and fields: params and checks,
               view: model, camera, anchors, mesh: the geometry builder, set: the room,
               props/: the prop registry, ao: the AO bake, build: the merged buffers,
               shaders and draw: the passes, prim: the catalog entry)
src/scenes/    the scene library: <name>.scene.json
src/design.ts  compose, generate, critique and export (look.toml, scene, look.nix)
src/critique/  the critique loop: metrics and kmeans (the image metrics, pure), score
               (limits, issues), desktop (the preview's windows and bar), picture
               (drawing and reading back in the page), loop (lab.preview, lab.sweep)
src/bar/       the bar design: spec (schema, validator, cost, bar.toml), generate
               (the seeded generator and its critique), apply (the stage, export)
src/look-from-image.ts  lab.lookFromImage: decode, sample, build the look (tokens/from-image.ts: the generator)
scripts/       wallpapers.cjs (rasterize scene specs), bake.cjs (the bake's browser, its
               fingerprint and GL drawing, shared), manifest.cjs (bake manifests),
               verify-bakes.cjs, gl-determinism.cjs, grooves-alias.cjs, raster-fuzz.cjs and
               raster-timing.cjs (the cost model's measurements), critique-calibrate.cjs
               (the image metrics' limits and timings), look-leaves.py (app
               files from a look's palette), check-nix-export.sh/.nix, a11y-check.cjs
               (tool-to-control coverage, axe and the keyboard pass)
src/scene/     Desktop, Wallpaper (+ wallpaper.ts), Strip, Window, clients/ (terminal,
               editor, btop, browser, files, music, chat), bar/, Launcher,
               NotifyStack, Osd, Lock, Badges, greet/ (the greeter mock: Greeter
               and GreetForm, composing auth/'s components); layout.ts and motion.ts (pure);
               drawn.ts (the contrast pairs the scene draws, the launcher's selected row)
src/editor/    the editor sheet and its tabs; reference/ the Reference tab's cards
               (format.ts: their pure helpers, the scene editor's JSON parse)
src/options/   each surface's options in the header (greeter, lock, notifications,
               auth kit, look picker)
src/greet.ts   the greeter mock's scenarios, the field's canonical states and what each shows (pure); tokens/greet.ts its sizes and colors
src/agent.ts   createAgent, window.lab, the WebMCP tool list
src/tool-ui.ts each WebMCP tool's control in the page (see "Every tool gets a control")
src/webmcp.ts  the one WebMCP registration path and its status
origin-trial.mjs  the published page's origin-trial tokens (WebMCP)
src/fidelity.ts  gap ids, descriptions, CPU costs; NATIVE_EFFECTS; LAB_APPROXIMATIONS
               (where the lab draws a native effect slightly differently)
tests/         vitest
```

Icons are Material Design Icons paths (Apache-2.0) for the Nerd Font
codepoints the example bars name; fonts are Noto Sans Mono, Fira Code, Inter,
JetBrains Mono, IBM Plex Sans and Mono, and Fraunces (all OFL). The
notification card is scootnotify's own, inspired by Hokum
(github.com/anomalyco/hokum, MIT).
