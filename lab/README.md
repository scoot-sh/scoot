# scoot design lab

A web recreation of the scoot desktop and its apps, drawn from a look's
tokens, for designing new looks before writing any Rust. It reads the shipped
looks straight from `../looks/*/look.toml` and their example desktops from
`../docs/examples/`, so those presets are the shipped files. It also lists
twelve lab-only looks from `src/looks/` (three flagships first); they never
ship from here. [LOOKS.md](LOOKS.md) describes each one, which shipped look
it would replace, and what scoot needs before it could ship.

```sh
cd lab
pnpm install
pnpm dev          # http://localhost:5173
pnpm test         # vitest: tokens, derivations, contrast, seeds, layout math
pnpm typecheck
pnpm build        # static site in dist/
NODE_PATH=<dir with playwright> node scripts/wallpapers.cjs [name ...]
                  # rebuild the lab looks' procedural wallpapers

# Parity with the real validator (CI runs this):
cargo build -p scoot-look
SCOOT_LOOK_BIN=../target/debug/scoot-look pnpm parity
```

The lab ports `scoot-look validate`'s rules, so a look it calls valid should
validate in scoot too. `pnpm parity` checks that: it runs both over the
shipped looks, the lab looks in `src/looks/`, seed-generated looks and a list
of edge cases ([`tests/fixtures.ts`](tests/fixtures.ts)) and fails when their verdicts
differ. A look unlike any of those can still disagree; `scoot-look validate`
is the authority.

## What it shows

- **The desktop** at a virtual 1920×1080 or 1280×800 output: scootbg
  wallpaper modes, scrolling columns with the compositor's gaps, focus rings
  (outside the window, clamped to gap/2) and staircase corners, scootbar
  with every module kind and its popups, scootlaunch, a scootnotify stack, the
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
  Alt+Return terminal, Alt+q close, Alt+d or Alt+Space launcher, Alt+Shift+t next look,
  Alt+Esc lock, Esc closes the launcher, popup or lock.

## The fidelity gate

Every effect the lab draws is either **native** (scootui or the compositor
draws it today) or **`gap:<id>`** (needs new work in scoot). Gap effects are
switched on by proposed `lab.*` tokens, listed with descriptions and CPU
costs in [`src/fidelity.ts`](src/fidelity.ts). "scoot-native only" draws
native effects alone, so the picture is what ships; "aspirational" (the
default) also draws gap effects and badges each surface that uses one.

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
  disambiguate (`"Palette > palette.accent"`).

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
  | `lab.exportLook(slot?)` / `lab.importLook(toml, slot?)` | look.toml out and in; import returns `errors` (refused) and `warnings` |
  | `lab.setToken(path, value, slot?)`, `lab.setTokens({...})` | `palette.accent`, `apps.scootbar.bar.padding`, `lab.hairline`, `desktop.layout.gap` (the `desktop.*` paths are listed in `DESKTOP_LEAVES`, [`src/tokens/desktop.ts`](src/tokens/desktop.ts)); `null` unsets; refused values return the reason |
  | `lab.generateFromSeeds({ base, accent, contrast }, slot?)` | repaint from three seeds, keeping fonts, shape and wallpaper |
  | `lab.toggleSurface(name, on?)`, `lab.setPopup(kind)` | wallpaper, windows, bar, popup, launcher, notifications, osd, lock, agent |
  | `lab.setBadges(on)` | hide the gap badges for a clean capture |
  | `lab.setFidelity("native" \| "aspirational")` | the fidelity gate |
  | `lab.setOutput("1920x1080" \| "1280x800")`, `lab.compare(name \| null)`, `lab.setBarLayout("example" \| "all")` | stage |
  | `lab.snapshot()` | state as data: resolved palette, validation, contrast and APCA failures, gap ids set and drawn |
  | `lab.gaps()` | every gap id with its description and CPU cost |

  With agent-browser: `agent-browser open http://localhost:5173` then
  `agent-browser eval "lab.snapshot()"`.

## Layout

```
src/tokens/    schema (leaves, allowlist), grammar, validate, toml, resolve, color
               (WCAG, APCA, OKLCH), contrast, seeds, desktop, lab-ext, presets,
               notify (header-first card), wallpaper (gradient accents)
src/looks/     lab-only looks: look.toml, desktop config, wallpaper.webp
scripts/       wallpapers.cjs (procedural wallpapers)
src/scene/     Desktop, Wallpaper, Strip, Window, clients/, bar/, Launcher,
               NotifyStack, Osd, Lock, Badges; layout.ts and motion.ts (pure)
src/editor/    the editor sheet and its tabs
src/agent.ts   createAgent, WebMCP, window.lab
src/fidelity.ts  gap ids, descriptions, CPU costs
tests/         vitest
```

Icons are Material Design Icons paths (Apache-2.0) for the Nerd Font
codepoints the example bars name; fonts are Noto Sans Mono, Fira Code, Inter,
JetBrains Mono, IBM Plex Sans and Mono, and Fraunces (all OFL). The header
notification card follows Hokum (github.com/anomalyco/hokum, MIT).
