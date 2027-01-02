# scoot design lab

A web recreation of the scoot desktop and its apps, drawn from a look's
tokens, for designing new looks before writing any native code. It reads the
shipped looks straight from `../looks/*/` (`look.toml`, the wallpaper,
a credited photo, and its `credits.json`; a look that wears a scene
would carry its `wallpaper.scene.json` too) and their example desktops from `../docs/examples/`,
so those presets are the shipped files (afterglow and linen first). A new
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
                  # the engine checks' pinned Chromium (the flake's nixpkgs). In
                  # a git worktree, where nix may not read the flake, build
                  # chromium from the nixpkgs rev in flake.lock instead
node scripts/gl-determinism.cjs [scene ...]
                  # render its small test scenes, one or more per layer kind
                  # (scripts/gl-determinism-scenes.ts) three times and fail unless
                  # every GL layer's pixels and every WebP are identical, and
                  # unless each directly composited scene looks like its GL
                  # layers embedded losslessly; --max-ms N fails a render that
                  # runs longer, --max-mb N refuses a scene whose page buffers
                  # would pass N MB before it draws
NODE_PATH=<dir with playwright> node scripts/transition-strips.cjs OUT_DIR [URL] [--photos DIR]
                  # filmstrips of the wallpaper transitions (lab.transition) against
                  # a running dev server: full-size frames and a 2x2 sheet each
NODE_PATH=<dir with playwright> node scripts/grooves-alias.cjs [N] [--seed S]
                  # draw random grooves layers at 720p to 4K and fail unless
                  # every size matches 4K on a 320x180 grid (no moire)
python3 scripts/look-leaves.py [--check] [name ...]
                  # derive each look's apps/ leaves (helix, nvim, btop, starship)
                  # and its docs/examples/ app files (foot, helix, btop, starship)
                  # from its look.toml; --check fails on a stale file
                  # (pnpm test runs it). Needs Python 3.11+.
node scripts/asset-intake.mjs --id ID --source SRC --file PATH --url URL
                  # bring one CC0/MIT mesh into assets/ (see "Assets")
node scripts/check-assets.mjs
                  # the assets/ provenance gate CI runs

# Parity with the real validator (CI runs this):
nix build ..#scoot-look
SCOOT_LOOK_BIN=$PWD/result-scootlook/bin/scoot-look pnpm parity
```

The lab ports `scoot-look validate`'s rules, so a look it calls valid should
validate in scoot too. `pnpm parity` checks that: it runs both over the
shipped looks, any proposals in `src/looks/`, seed-generated looks and a list
of edge cases ([`tests/fixtures.ts`](tests/fixtures.ts)) and fails when their verdicts
differ. A look unlike any of those can still disagree; `scoot-look validate`
is the authority. The lab judges the text alone, so it cannot see what
`scoot-look validate` also checks on disk: that a relative `[wallpaper]
image`, each variant's image, each `aspects` file and an `[apps.scoot]
"wallpaper.image"` are regular files in the look's directory, and the
static leaves. The parity run lays an empty file at each.

## Hosted at /lab/

The docs site serves the lab at `/lab/`, built by `nix/design-lab.nix`
(`nix build .#docs-site.lab` builds it alone) and copied into the site by
`nix/docs-site.nix`. `base: "./"` in `vite.config.ts` makes every URL in
the bundle relative, so it works under any path; nothing in it needs the dev
server (the agent bridge, WebMCP, the bitmap cache and the export run in the
page).

The bundle is public. `scripts/check-bundle.mjs DIST LOOKS_DIR...` (run
by the Nix build and the CI `lab` job) fails on any file outside an
allowlist: the page, `THIRD-PARTY-LICENSES.txt`, JS, CSS, fonts, a
look's or proposal's own wallpaper, and the music player's credited record
photos. A `.md`, a source map, a `reference/` or `research/` directory, an
SVG file, a photo that is neither a look's wallpaper nor a credited cover,
or an image inlined as base64 fails it. Keep internal notes, reference
screenshots and third-party images out of `src/` and out of a `public/`
directory. The same script checks the page's origin-trial tokens (see
[The origin trial token](#the-origin-trial-token)). `vite-licenses.ts`
writes `THIRD-PARTY-LICENSES.txt` with the license of every npm package in
the bundle, and credits each cover photo.

The music player's album art crops real photographs of records, taken by
named photographers before 2022. They live in `src/scene/clients/covers/`
as small WebPs (at most twice the size they are drawn at), with
`credits.json` beside them: each file's title, photographer, date taken,
source page, original, licence and the pages that show it (`evidence`),
sha256, size and the crop that made it, which the notices repeat. A
cover ships in the public bundle, so its licence must be free, as for a
shipped look's wallpaper: CC0, the Public Domain Mark or CC BY, never the
Unsplash License, share-alike, non-commercial or no-derivatives. The bundle
gate lets a `record-*` image through only when its bytes match an entry
that checks out, and `tests/music-covers.test.ts` checks every entry
against its file. To add or swap one: crop it to a square, save it as
`record-<name>.webp`, add its entry, and import it in `Music.vue`.

A shipped look whose wallpaper is a third-party photo (afterglow and
linen) carries a `credits.json` of the same shape beside it, one entry
per wallpaper file. The bundle gate checks each entry against its file
(hash, size, licence) and fails on a mismatch, and `vite-licenses.ts`
adds the credit to `THIRD-PARTY-LICENSES.txt`. A shipped look's wallpaper
must be under a free licence (`FREE_WALLPAPER_LICENSES`: CC0, the Public
Domain Mark, CC BY).

An add-on look (`../addons/looks/`, evergreen) wears a photo under a
licence that is not free, the Unsplash License. The lab lists it after the
shipped looks with its tokens and example desktop but without its
wallpaper: it draws the look's fill there (fidelity gap
`addon-wallpaper-fill`). To see the photo locally, run the lab with
`SCOOT_LAB_UNFREE=1 pnpm dev`. Never publish that build: the bundle gate
refuses it.

To build and check the bundle by hand:

```sh
cd lab
pnpm exec vite build
node scripts/check-bundle.mjs dist ../looks src/looks
```

`tests/bundle.test.ts` pins the gate on planted files. After a change to
`pnpm-lock.yaml`, run `scripts/update-pnpm-deps-hash` (x86_64 Linux) to
update the pin in `nix/design-lab.nix`.

## What it shows

- **The desktop** at a virtual 1920×1080 or 1280×800 output: scootbg
  wallpaper modes, scrolling columns with the compositor's gaps, floating
  windows over them (which never move a column), focus rings
  (outside the window, clamped to gap/2) with the focused ring's glow
  (`shape.ring-glow`), its calmer chroma (`shape.ring-chroma`), the
  unfocused windows' translucent edge (`shape.ring-edge`), window corners
  anti-aliased under a ring and stepped with none, scootbar with every module
  kind and its popups, scootlaunch, the Alt+Tab window switcher, a
  scootnotify stack and its notification center, the wob OSD, the question
  before a key quits scoot and scootlock's lock screen (both modes, its text opposite the wallpaper's
  subject; the card and column directions, and a photo's left side, in
  aspirational mode only). Geometry follows the native sources
  in `../src/` (`scoot-core/layout.blood`, `scootlaunch/layout.blood`,
  `scootnotify/stack.blood`, `scootbar/popups.blood`). The
  **Greeter** surface replaces the desktop with scootgreet's login screen:
  in scoot-native mode the one that ships (the card and the power row), in
  lab mode a fuller design
  (`gap:greeter`; see [LOOKS.md](LOOKS.md#the-greeter)).
  [LOOKS.md](LOOKS.md) describes each surface's design.
- **The auth kit** (the **Auth kit** surface): the lock screen's and
  greeter's components ([`src/scene/auth/`](src/scene/auth/), from the
  [UX brief](https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf)):
  a sheet of every component in every state, and live lock and greeter
  previews built only from the kit (type, Tab, Enter; eight characters
  unlock, three failures lock out). It solves the backdrop's scrim on the
  real blurred wallpaper and measures every text against the pixels behind
  it (`lab.authKitReport()`). Its tokens are `src/tokens/auth.ts`, pinned to
  `src/scootui/draw/shape.blood` by `tests/auth.test.ts`; every
  component is a `gap:auth-*` until its native widget lands. Untrusted text
  (PAM's messages, names) goes through one sanitizer, `boundText` in
  `src/scene/auth/text.ts`, the twin of `scootui::bound_text`. The header's
  **Reduced motion** switch (or the page's `prefers-reduced-motion`) shows
  the reduced variants. The switch, like
  `desktop.accessibility.reduceMotion` (scoot's `[accessibility]
  reduce-motion`), also stills the windows, the bar's popups, the
  launcher, the notification cards and the center, and has
  `lab.transition()` go to its end at once (a frame asked for by `t` is
  still drawn).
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

Each gap is one file, `src/fidelity/gaps/<id>.ts`, and one line of
`src/fidelity/gap-ids.ts`, which sets the order and the `GapId` type, so a
misspelled id fails the typecheck. `gap-ids.ts` merges by union
(`.gitattributes`): two PRs that each add a gap don't conflict, and
`tests/fidelity-list.test.ts` fails on an id listed twice or listed with no
file. After such a merge, delete any id in `gap-ids.ts` whose file is gone:
two PRs that each remove one of two adjacent ids bring both back.

The lab and scoot change together (`CLAUDE.md`, "Lab == native"): a
native design decision lands in the lab's tokens and mocks in the same PR
as the programs, and an entry in `src/fidelity/approximations/` names each
place the lab draws a native effect a little differently. The shared
tokens are pinned against their native sources: `tests/signature.test.ts`
reads `src/scootkit/hue.blood` (the app color) and the
notifier's layout, `tests/surface.test.ts` reads
`src/scootui/draw/measure.blood`, and `tests/bar-shape.test.ts` reads
`src/scootbar/chrome.blood` (the bar's shape and chrome numbers)
and the allowlist's `BAR_SHAPES`, `BAR_CHROMES` and `PILL_SHAPES`.

Where a comment names a `.rs` file, a number or a rule came from scoot's
first programs, which were in Rust (`git show rust-final:crates/...`).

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
  | `lab.toggleSurface(name, on?)`, `lab.setPopup(kind)` | wallpaper, windows, bar, popup, launcher, switcher, notifications, center, osd, quit, lock, greeter, agent, activities, authkit |
  | `lab.setLayoutPreset(preset)` | rebuild the workspaces from a layout preset and show the first: `"wallpaper-forward"` (the default and the look-review desktop: one half-width column, a browser over a music player, and a floating terminal beside it, about half the output left to the wallpaper; mirrored, the column on the right, when the look's wallpaper subject sits on the left) or `"classic"` (a terminal over a music player beside a browser, two thirds covered) or `"settings"` (scootsettings open over the default's windows; its pages answer a click); the header's **Layout** control |
  | `lab.scene(action, index?)`, `lab.setNotifications(n)` | focus-left, focus-right, or workspace 0-3 (0: the layout preset's; 1: files, chat, editor; 2: calm; 3: dense); 1-4 notification cards |
  | `lab.setAuthKit({ view?, state?, ... })` | show the auth kit (`view` `"sheet"`, `"lock"` or `"greeter"`) and drive its states; the options merge into its current state. The tool's schema lists them |
  | `lab.authKitReport()` | the auth kit's solved scrim and each text's contrast over the pixels behind it |
  | `lab.setReducedMotion(on)` | the lab's reduced-motion switch: the auth kit, windows, bar popups, launcher, cards, center and a played transition stand still |
  | `lab.setNotifyFan(on)` | fan the notification deck out (`lab.notify-direction = "deck"`), as the pointer on it does |
  | `lab.setNotifyHover(index)` | rest the pointer on notification card `index` (0 the newest, -1 none): the lift, "Go to …" and the close button |
  | `lab.setCenter({ open?, variant?, ... })` | the notification center mock: its direction (see [LOOKS.md](LOOKS.md#notifications)), do-not-disturb, collapsed apps, focus, the pointer on an entry, the empty state, `icons` (the sample Power group's app icon on its tile) |
  | `lab.setGreeter({ open?, variant?, scenario?, ... })` | the login screen (see [LOOKS.md](LOOKS.md#the-greeter); in scoot-native mode only the scenario, the user, Caps Lock, lockout and PAM messages show; a listed user stands for the one the native screen picks itself): its direction, scenario, users, session, power confirm, lockout and PAM messages. A bad key changes nothing. Returns the settings and what they show (`view`) |
  | `lab.describeGreeter()` | the greeter's directions, scenarios, field states, options and bounds; `current` (setGreeter's keys, so it round-trips) and what it shows |
  | `lab.setLock({ open?, variant?, state?, ... })` | the lock screen mock (scootlock; `gap:lock-subject-side` and `gap:lock-directions` aspirational only; see [LOOKS.md](LOOKS.md#lock-screen)): its direction, the field's state, caps lock, layout, a PAM message, the user's display name, login and whether they have a picture, the focused or another output; refused input changes nothing |
  | `lab.setPicker({ open?, query?, focus?, wallpaper? })`, `lab.pickerAction(action)`, `lab.picker()` | the look picker, the twin of `scootlaunch --looks` (see [LOOKS.md](LOOKS.md#the-look-picker)): open, filter and focus it, press a key, read its state with every column's and row's rect. `geometry.ts` and `inks.ts` are ports of `geometry.rs` and `inks.rs`, pinned by `tests/picker.test.ts`; `scripts/picker-shots.mjs` takes screenshots and measures contrast |
  | `lab.describeCatalog()`, `lab.wallpaperSchema()`, `lab.validateWallpaper(spec)` | the wallpaper primitives and style stages (`styleChain`), the scene spec's JSON Schema, a dry-run check: errors (keep-clear included) or the normalized spec with `warnings` (refused in a browser without WebGL2 when the scene has a shader or terrain3d layer or a `style` chain) |
  | `lab.listScenes()` | each catalog look's own scene (the lab ships no [scene library](LOOKS.md#the-scene-library)), with `gl: true` for one that needs WebGL2, and `webgl`: whether this page has it |
  | `lab.presetScene(name)` | a look's own scene spec, to read and remix |
  | `lab.composeWallpaper(spec, slot?)`, `lab.generateLook(opts)`, `lab.critique(slot?)`, `lab.wallpaperFile(opts?)` | see [Designing with an agent](#designing-with-an-agent) |
  | `await lab.transition({ kind?, from, to, t?, ... })`, `lab.seekTransition(t)` | play a wallpaper transition on slot A as scootbg draws it (`src/transition/field.ts`, twin `src/scootbg/field.blood`): `fade`, `wipe`, `grow`, `bloom`, `dawn`/`dusk` or `curtain`; without `kind`, the incoming look's own. `t` (eased progress) freezes a frame; without it, it plays. Also in the Gaps tab |
  | `await lab.wallpaperIdMap({ spec?, slot?, width?, view? })` | a scene's [G-buffer](../dev/lab-wallpaper-engine.md#the-g-buffer) as a PNG (`view: "color"`, the default, or `"raw"`), with every ID, its layer, type, sub-index count, depth span and share of the canvas; WebMCP `lab_wallpaper_id_map` |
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
   4.5:1, or 3:1 for large text, when three readings in a row are below.
   One that was low only at first is listed as `unsteady`.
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
OSD, quit question, lock and agent chip (nothing to press).

```sh
pnpm --dir lab build
CHROME=$(nix build --inputs-from . nixpkgs#chromium --no-link --print-out-paths)/bin/chromium \
  node lab/scripts/a11y-check.cjs lab/dist
```

The three run beside each other, and all are told when one fails. `--report`
also lists each contrast that was measured. CI's `lab` job runs it.

### The auth field check

`scripts/auth-field-check.cjs` measures two things in the auth kit's
password field that only a browser shows:

- The placeholder's fade. It samples the placeholder's opacity every
  frame: the first key fades it out over the reveal, and the last erase
  fades it back in. A CSS rule or inline style that stops the fade fails.
- The strokes under text scale. At text scales 1.5 and 2, the ⇪ glyph's
  and the spinner's ink must grow by about the scale squared, since both
  their size and their stroke scale. A stroke that stays at its scale-1
  width grows the ink by only about the scale, and fails.

```sh
pnpm --dir lab build
CHROME=$(nix build --inputs-from . nixpkgs#chromium --no-link --print-out-paths)/bin/chromium \
  node lab/scripts/auth-field-check.cjs lab/dist
```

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
[`src/look-from-image.ts`](src/look-from-image.ts), `from_picture.blood`
in scoot-look): a palette color becomes the new role, a gray between background
and foreground stays a gray at the same place, anything else takes the
role whose base color it is closest to. A translucent surface's opacity is raised only as far as the new
text needs over any wallpaper (`floors` in
[`src/tokens/wallpaper-contrast.ts`](src/tokens/wallpaper-contrast.ts)). Unset, it starts
from afterglow for a dark image and linen for a light one, as the CLI does;
`base: null` (the menu's **none**, like `--no-base`) makes a complete look
with scoot's default structure. The port is
[`src/tokens/from-image.ts`](src/tokens/from-image.ts); the native one is
`src/scoot-look/picture.blood`. Change both together.

Given the same pixels, the two produce the same palette.
`tests/fixtures/from-image/` holds pixel maps (real wallpapers as
`scootbg sample-image` samples them, plus adversarial ones made in
[`tests/from-image-cases.ts`](tests/from-image-cases.ts)) and the
JSON `scoot-look from-pixels` printed for each. `pnpm test` checks the
port against that JSON; `pnpm parity` re-runs the binary so a stale
fixture fails in CI. After changing the generator, rewrite them:

```sh
nix build ..#scoot-look
SCOOT_LOOK_BIN=$PWD/result-scootlook/bin/scoot-look node scripts/from-image-fixtures.mjs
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
(from `nix build ..#scoot` and the others, their `bin` folders
linked into one). It
also needs `python3`, `foot`, `busctl` and `dbus-daemon` on `PATH`;
`devenv shell` has them all.

## Designing with an agent

A wallpaper is a scene spec: plain JSON, layers of primitives (sky, ridges,
sun, spires, forest, a lit city skyline, a bridge, a rooftop, aurora,
halftone, water, a fragment shader, 3D terrain, a lit 3D still with props,
...) whose colors are palette roles (`horizon`, `near`, `accent`, `green`,
...) rather than hex values, so the same scene re-themes with any look.

### The scene format

The format's reference is its JSON Schema,
[`src/wallpaper/scene.schema.json`](src/wallpaper/scene.schema.json). Every
key in it has a `description`: what it does, its units, how it works with
other keys, what it costs and what the validator refuses. Defaults and
ranges are the schema's own `default`, `minimum`, `maximum` and `enum`.

| Where in the schema | What it covers |
|---|---|
| the root `description` | positions and anchors, colors, design px, the limits, the raster budget and the 2 s ceiling |
| `properties.layers` | how layers stack, the WebGL and filter layers, the focal subject |
| `properties.layers.items.oneOf` | one branch per layer type: its `description` says what it draws and costs, its `properties` are its params. A param that only some programs or kinds take says `(only when program is sea)`, and the branch's `allOf` refuses it elsewhere |
| `properties.style` | the style chain: its rules and costs, then one branch per stage |
| `keepClear`, `composition`, `time`, `variants`, `outputs`, `pin` | the other top-level keys |

The same schema is `lab.wallpaperSchema()` (WebMCP `lab_wallpaper_schema`),
and the Reference tab's **Scene schema** card lists its top-level keys and
layer types. `lab.describeCatalog()` (`lab_describe_catalog`) gives the same
params with a worked example for each primitive, shader program and style
stage, plus the props, the style recipes and each terrain hour's light.
`lab.presetScene(name)` (`lab_preset_scene`) returns a look's own scene to
read and remix. To look one param up from a shell:

```sh
jq '.properties.layers.items.oneOf[] | select(.properties.type.const == "shader") | .properties.swell.description' lab/src/wallpaper/scene.schema.json
```

How the engine draws, prices and checks a scene, and how to add a
primitive, program, prop or style stage, is in
[`dev/lab-wallpaper-engine.md`](../dev/lab-wallpaper-engine.md).

**What composing drops.** A new picture drops the look's
`[apps.scootlock] text-side`, `credits` and `license`, as `extends` does for
a child look that sets `[wallpaper]`: they described the old picture
(afterglow credits ESO's photo, CC BY 4.0), and a generated scene has no
photographer. The lock text and the mirrored judging desktop then follow
the scene's `composition`. The result's `textSide.dropped` and `credits`
name what went. A new picture is a composed scene (unless it replaces the
look's own scene with its subject in the same third), a kept Generate
variant, `lab.generateLook`, a photo uploaded in the Look tab, a wallpaper
color or image set there or with `lab.setTokens`, or a look made from an
image. A `license` set since the last picture change (in the Look tab or
with `lab.setToken(s)`, even in the same `setTokens` call as the new
wallpaper, and even when a later token in it is refused) belongs to the new
picture and stays. When a typed license is carried onto a new picture, the
Look tab says so with an **Edit license** button. Composing over a solid
color drops nothing (a clean start keeps its seeded `MIT`), and a Seeds
repaint keeps the picture and both.

The lab ships no scene library: scoot's wallpapers are human-made only.
`lab.listScenes()` lists the catalog looks' own scenes and
`lab.presetScene(name)` returns one; any other name is refused with
"compose a scene into the slot first" ([LOOKS.md](LOOKS.md#the-scene-library)).

A typical session (WebMCP tool names in brackets):

```js
lab.describeTokens()                     // [lab_describe_tokens] every token path, palette roles, bundled fonts
lab.describeCatalog()                    // [lab_describe_catalog] primitives, params, ranges, costs, examples
lab.presetScene(lookName)                // [lab_preset_scene] a look's own scene to remix, if it wears one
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
tokens and desktop config, listing what it kept in `inherited`. `from: null`
starts clean: scoot's default fonts and shape, no gap effects, the default
desktop, and no wallpaper unless you pass one. The look menu shows the new
look's title.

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

`critique()` lists every problem as a sentence in `issues`: invalid
tokens, WCAG and APCA failures (palette pairs, and the pairs as the scene
draws them: bar text over the wallpaper, launcher rows, popups,
notification cards), a busy bar band, each subject that is covered,
off-screen or hidden by one of scoot's default layouts (`empty`,
`one-window`, `two-columns`) or at another shape in `outputs.aspects`,
expensive gap effects, and advisory image metrics (busyness under the
windows, salience in the composition's third, each subject's thumbnail
contrast, banding, drift from the palette). `lab.preview()` draws the
desktop as it ships, under a default layout, as a small PNG; judge it
first (or screenshot the stage, `agent-browser screenshot` or the `.frame`
element; `lab.wallpaperFile({ type: "png", width: 960 })` is the wallpaper
alone). `lab.sweep()` renders one spec at up to 8 seeds or 8 values of one
parameter and scores each without applying any. Each WebMCP tool's
description (`lab_critique`, `lab_preview`, `lab_sweep`) gives every field,
limit and size cap.

### Generating a wallpaper

The editor's **Generate** tab makes variants of the slot's own scene
without editing its spec. Compose a scene into the slot first (the Scene
tab, or `lab.composeWallpaper`); with none, the tab says so, and a scene
marked WebGL cannot be picked in a browser without WebGL2.

1. **Start**: a style. **the scene's own** keeps it as drawn; `flat`,
   `duotone`, `lineart` and `pixel` follow `lab.describeCatalog().styles`
   (flat keeps the subjects over two flat fills; the others replace the
   scene's filters with a duotone of ground and glow, an ink outline, or a
   color pixelate). A `terrain3d` scene also takes a **terrain shape** and
   **terrain hour**. Pinned roles are dropped, so every color comes from
   the palette. The line under the menus shows the raster cost, or why the
   spec is refused (keep-clear, the raster budget, no WebGL2).
2. **Palette**: the slot (choosing B turns compare on) and either its look
   or three seeds (base, accent, contrast). Seeds draw the variants only
   and repaint the slot when you keep one. A repaint from seeds (here or in
   the Seeds tab) leaves no color of the base look: the wallpaper's fill,
   glow and solid color, the color tokens and the cursor take the new
   palette, and a scene is redrawn in the new colors without its pins, as
   its own `wallpaper-<hash>.webp`. A photo stays (and the export ships
   it), a solid color stays a solid color, and a refused redraw keeps the
   old picture with the reason under the buttons.
3. **Variants**: 4 or 8 seeds from the first seed, **Shuffle** for distinct
   random seeds, or **One parameter** (composition, horizon, grain, or a
   layer's numeric or enum param). **Generate** sweeps them four per call
   on the default desktop, one window open; each variant shows its
   critique (`clean`, or its issues) and raster cost, or why it is refused.
4. **Keep** composes the variant into the slot (`lab.generateFromSeeds`
   first with seeds, then `lab.composeWallpaper`). A scene over the 2 s
   ceiling is refused and the repaint undone, so a refused keep changes
   nothing.
5. **Export** saves the slot's bundle (look.toml, look.nix, the scene JSON
   and the 1920-wide WebP; see [Use this look with Nix](#use-this-look-with-nix))
   or the wallpaper alone as WebP or PNG. The exported scene is named after
   the look's title and loses the base scene's description; the name is
   part of the hash, so the file name follows it. The slot keeps its own.

Every control has an accessible name (`Generate start scene`, `Generate
style`, `Generate variants`, `Shuffle seeds`, `Keep variant 2`, `Download
bundle (.zip) of slot A`, ...), so `agent.act` and accessibility-tree tools
reach them. `lab.generateScene({ from, style?, shape?, hour?, seed?, slot?,
pins? })` (`lab_generate_scene`; `pins` is `"drop"` by default, or
`"keep"`) builds the same spec and applies nothing. scoot gets the baked
WebP you keep; it does not generate (`LAB_APPROXIMATIONS`,
`generate-in-the-lab`).

### The wallpaper file

A composed look names its wallpaper `wallpaper-<hash>.webp`, after the
normalized scene. `lab.wallpaperFile({ type: "webp", width: 1920 })` is
that file: 1920 wide at the output's aspect, with the scene's grain, WebP
at quality 0.9. Over WebMCP, `lab_wallpaper_file` returns it as base64 in
chunks; its description says how to page through them and what other
widths cost.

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
               of scootkit/hue.blood), surface (the shared surface tokens,
               twin of scootui/draw/measure.blood), wallpaper (gradient accents),
               (scene/bar/shape.ts: the bar's shape and chrome, twin of
               scootbar/chrome.blood)
               describe (lab.describeTokens, bundled fonts)
src/looks/     proposals not yet shipped: look.toml, desktop config, scene, wallpaper
src/wallpaper/ the wallpaper generator: svg (PRNG, noise, context), prims (drawing),
               palette (roles), catalog (primitives), spec (validator, schema), render,
               grain (baked grain, file names), styles
               (fill, emblem, linework), emblems (the emblem shapes), filters
               (duotone, pixelate, outline), perceptual (the perceptual gates,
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
src/design.ts  compose, generate, critique and export (look.toml, scene, look.nix)
src/critique/  the critique loop: metrics and kmeans (the image metrics, pure), score
               (limits, issues), desktop (the preview's windows and bar), picture
               (drawing and reading back in the page), loop (lab.preview, lab.sweep)
src/bar/       the bar design: spec (schema, validator, cost, bar.toml), generate
               (the seeded generator and its critique), apply (the stage, export)
src/look-from-image.ts  lab.lookFromImage: decode, sample, build the look (tokens/from-image.ts: the generator)
scripts/       bake.cjs (the engine checks' headless browser, its toolchain and GL
               drawing, shared), gl-determinism.cjs (+ gl-determinism-scenes.ts, its
               default scenes), grooves-alias.cjs, raster-fuzz.cjs and
               raster-timing.cjs (the cost model's measurements), critique-calibrate.cjs
               (the image metrics' limits and timings), look-leaves.py (app
               files from a look's palette), check-nix-export.sh/.nix, a11y-check.cjs
               (tool-to-control coverage, axe and the keyboard pass)
src/scene/     Desktop, Wallpaper (+ wallpaper.ts), Strip, Window, clients/ (terminal,
               editor, btop, browser, files, music, chat, settings; covers/ the music
               player's credited record photos), bar/, Launcher,
               NotifyStack, Osd, Lock, Badges (+ badges.ts: where each gap
               badge sits and what it names, pure), greet/ (the greeter:
               login.ts, the screen that ships, drawn by lock/'s LockScreen, pure;
               Greeter and GreetForm, the fuller design; direction.ts:
               the direction it draws, which the badges read too, pure);
               layout.ts and motion.ts (pure);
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
src/fidelity.ts  the fidelity gate: GAPS, NATIVE_EFFECTS, LAB_APPROXIMATIONS, gathered from
               fidelity/: gaps/<id>.ts (one gap each: description, CPU cost), gap-ids.ts
               (their order and the GapId type), approximations/<id>.ts (where the lab
               draws a native effect slightly differently), types.ts (the entries'
               types), gather.ts (collects the files and names what is wrong, pure)
tests/         vitest
```

Icons are Material Design Icons paths (Apache-2.0) for the Nerd Font
codepoints the example bars name; fonts are Noto Sans Mono, Fira Code, Inter,
JetBrains Mono, IBM Plex Sans and Mono, and Fraunces (all OFL). The
notification card is scootnotify's own, inspired by Hokum
(github.com/anomalyco/hokum, MIT).
