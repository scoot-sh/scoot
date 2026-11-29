# Research A: design references and tooling for the scoot design-lab

Date: 2026-11-28. Sources are listed with each section. "[repo]" means read directly from a shallow clone in
`scratchpad/dl/`. "[css]" means extracted from the live site's shipped CSS. "[recall]" means it comes from memory
and was not re-checked this session.

Screenshots: `/tmp/claude-0/-home-user-scoot/685cf2f9-5f2f-54de-87d7-71cdbfcaacdb/scratchpad/shots/`
(`superlogical-desktop-{fold,full}.png`, `superlogical-desktop-dark-{fold,full}.png`, `superlogical-mobile-{fold,full}.png`,
`rex-update-{fold,full}.png`, `ab-example.png`).

---

## 1. Rune (anomalyco/rune), from the makers of opencode

**Identity (confirmed by the user):** https://github.com/anomalyco/rune. Anomaly (GitHub `anomalyco`) is the SST / opencode /
OpenTUI company. The README calls Rune "a native GPU-rendered Rust UI framework" for macOS, Windows, Linux and web (iOS is not
wired yet; web is experimental and needs WebGPU). It is MIT, pre-release, about 8.3k stars, and takes issues but no PRs.
Consumers pin a `rev` of `dev`, which "is never rewritten". PLAN.md §11 positions it as "one native stack for every Anomaly
product, themed with OpenCode's design language". OpenCode Desktop is the flagship app it has to recreate.

Key docs in the repo: `README.md`, `ARCHITECTURE.md`, `PLAN.md` (tenets, design language, perf targets), `crates/rune-kit/README.md`,
`research/*.md` (15: motion perception, 16: agent and generative UI, 18: desktop timeline motion).

### Component model [repo]
- Elm-ish retained model. You write a state struct and `fn view(s:&State, cx:&mut Cx<State>) -> El`, and handlers mutate state
  (`.on_press(|s:&mut State| s.on = !s.on)`). Handlers run between frames. The view then re-runs, and the diff *retargets
  property tracks*. Hover and press retarget without re-running the view.
- Builders are `el() row() col() text()` with chained modifiers: `.w_full().h_full().center().gap(16.0).radius().fill()
  .key().focusable(true).motion(motion::SNAPPY)`. Accessibility is built into every element: `.role("switch").label("Lights")
  .checked(on)`. There is no macro DSL. Tenet 4 is "One way to do things".
- **rune-kit** holds generic themable components with the **names, variants, sizes and states of `@opencode/ui`**, so screens port
  from the Solid web app by name. Builders end in `.build(&kit)`, and overlays take `.build(&kit, &mut layer)`
  (content is anchored to its trigger and flips or shifts to stay in the window). `.state(Hover|Pressed|Focus|Disabled)` forces
  a visual state, the equivalent of Storybook's `data-state`. Folders: `controls/` (checkbox, radio, segmented, slider, switch, text_input,
  number_field, color_picker, shortcut_recorder), `containers/` (accordion, badge, card, collapsible, keybind, list, table,
  rolling_text), `overlays/` (combobox, dialog, hover_card, menu, popover, popup_list, select, toast), `shell/` (pane, sidebar,
  split, tab_strip, titlebar, toolbar, reorder), plus diff, markdown, mermaid, syntax, tree, zoom_pan.
- The layering has three parts: `crates/rune` (elements, layout, renderer, `Theme::from_json`), `crates/rune-kit` (token schema plus
  components, no brand), and `themes/opencode` (the only crate that knows about OpenCode). "Another brand writes another theme crate; no
  component changes."

### Rendering [repo]
- One instanced uber-quad pipeline. Primitives are rounded rects with per-corner radius and borders, Gaussian outer and inset
  shadows, linear and radial gradients, dashed rings, images and atlas glyphs. It uses its own Metal backend on macOS and wgpu
  elsewhere. Layout is Taffy (flex, grid, block) with keyed nodes keeping the constraint cache. `rune-light` adds SDF lighting and glass,
  and `rune-fx` adds effects passes.
- Text is Parley, swash outlines and a port of CoreGraphics' glyph rasterizer into a 2048² R8 atlas. Sizes round to whole device pixels.
- Perf tenets: zero allocation per frame (enforced by a counting allocator in tests), "At rest: zero animation ticks and zero GPU
  submissions", event→frame p50 ≤ 8.3 ms at 120 Hz, idle ≤ 50 MiB RSS. Each hard subsystem has a fast path plus a CPU *reference*
  path and is differential-tested against it. This matches scoot's own engineering bar closely.
- **Headless, agent-first:** every app runs headless with a virtual clock. `--snap` renders PNGs, `--tree` dumps the element tree,
  `--script` drives scripted input, and `--trace` records traces. "The agent's view of the app is the same tree as accessibility's." That is the
  same idea scoot's IPC screenshot and tree work aims at.

### Theming and tokens [repo]
- Semantic token schema (`Kit`): `Palette`, `Elevation`, `Type`, `Radius`, `Motion`, `Glyphs`, plus per-component `metrics`
  overrides (heights, padding, borders). Palette roles include `bg_base/bg_deep/bg_inverse/bg_contrast/bg_accent`,
  `text_base/muted/faint/inverse/contrast/accent`, `icon_*`, `border_muted/base/strong/focus`, `hover/pressed`,
  `surface_base/weak/hover/raised/float/disabled`, `success/warning/danger/info` (StateColors) and `scrim`.
- **Derive a whole theme from 3 seeds:** `Kit::from_palette(PaletteSeed{bg, fg, accent})`. Layers step **OKLab lightness**
  away from `bg`. Borders, hover and press are `fg` at low alpha. Secondary text gets **contrast floors of 4.5:1 (muted) and 3:1
  (faint)**. The focus ring is a neutral blue. This method maps well onto a design-lab "new look from 3 colors" generator.
- Colors are authored in OKLCH/P3, and themes switch at runtime with **every color retargeting on a spring**. A lint fails on raw style
  literals in app code, so components may use only tokens.
- The OpenCode theme (`themes/opencode/assets/theme.json`) is a Radix-style 12-step scale per hue (light, dark and alpha variants),
  `font-size-small/base/large/x-large = 13/14/16/20`, `radius-xs/sm/md/lg/xl = 2/4/6/8/10`, and layered CSS-style shadows
  (for example `shadow-xs-border-focus` = 1px border ring + soft drops + 2px bg gap + 3px blue `#054dfd` ring).

### Typography [repo]
- Fonts are **Inter (variable) for UI and IBM Plex Mono for code** (both OFL).
- Kit type scale: `ui` 13/20 (controls and body), `ui_medium`, `ui_compact` 13/16 (inputs, menu items), `small` 11 (captions,
  caption() = 11/16), `body` 14, `text_small` 13/19.5, `text_xsmall` 12/18, `mono` 12/18. Dense desktop sizing: **13 px is
  the workhorse**.

### Motion [repo: `crates/rune-motion/src/tokens.rs`]
Springs are defined as **(duration s, bounce)** in the SwiftUI way: ω=2π/duration and ζ=1−bounce. They are analytic, so retargets keep exact position and
velocity. Nothing animates on the first frame. Tokens come in enter/exit pairs:

| Token | enter (s, bounce) | exit | Use |
|---|---|---|---|
| INSTANT | 0.10, 0 | 0.10 | pointer-tied |
| SNAP | 0.25, 0 | 0.20 | small controls answering a click |
| SETTLE | 0.30, 0 | 0.24 | default state change, "arrives and stops, no drama" |
| REFLOW | 0.40, 0 | 0.32 | siblings sliding into a gap, containers resizing |
| GLIDE | 0.32, 0 | 0.26 | drawers, sheets, pages |
| MORPH | 0.30, 0.16 | 0.27, 0.08 | chip opening into panel, menu out of button |
| POP | 0.25, 0.15 | 0.20, 0.05 | presses and confirmations only |
| DRIFT | 0.85, 0 | 0.60 | slow reveals, never utility UI |

- CSS fallbacks: enter **150 ms `cubic-bezier(.2,.8,.2,1)`**, exit **110 ms `cubic-bezier(.4,0,1,1)`**. Exits are shorter than enters.
- **Reduced motion:** spatial travel snaps, while opacity, presence and color use a **0.15 s fade**.
- Research 15 adds: sample animations at the *presentation* timestamp, effects channels (opacity, color, blur) never overshoot,
  and frame-time *variance* matters more than mean fps (12 ms of jitter is visible, 4 ms barely).

### What makes it look good (synthesis)
1. A semantic token discipline enforced by lint, so nothing is hand-tuned per screen.
2. OKLab-stepped layers with alpha-ink borders and hover states. Surfaces read as one material and work in light and dark from 3 seeds.
3. Restrained, critically damped motion. Bounce is reserved for MORPH and POP, exits run about 20% faster than enters, and the UI is calm at rest.
4. Layered "real" shadows (multiple soft drops plus a 1px ring) instead of a single blur.
5. Dense desktop type (13/20 Inter, 12/18 Plex Mono) and a small radius scale (2–10).
6. The agent loop as a product (headless snapshot, tree, critique, patch). Research 16 recommends catalog + flat id list + data
   model + streamed patches, which is exactly the json-render shape (see §3).

Sources: https://github.com/anomalyco/rune · README, ARCHITECTURE.md, PLAN.md §2/§7/§8/§11, crates/rune-kit/README.md,
crates/rune-motion/src/tokens.rs, crates/rune-kit/src/tokens/{kit,neutral}.rs, themes/opencode/assets/theme.json, research/15, research/16 ·
secondary: https://braindetox.kr/en/posts/rune_rust_native_gpu_ui_framework.html

---

## 2. Superlogical / Rex landing page ("super logical")

**Identity (confirmed by the user):** https://www.superlogical.com/. Superlogical is Mitchell Hashimoto's company (Ghostty, HashiCorp),
with Jack Pearkes, **Alasdair Monk (ex-VP Design at Vercel)** and Hector Simpson. **Rex** is their product: "a drop-in replacement for
whichever terminal you use today", a terminal multiplexer with persistent sessions, remote connections, program activity status and
a self-hosted server. Public testing started 5 Oct 2026 (macOS first). It is free and needs no account. There is no standalone Rex page:
`/rex` redirects with a 307, and the Rex detail lives at https://www.superlogical.com/updates/public-testing-beginning.
The site is SvelteKit plus Tailwind v4.3.3.

### Information architecture (top→bottom, single column)
1. Wordmark only. There is **no nav bar** (right-click the logo for the press kit).
2. **Hero, one sentence:** "We are building the multiplexer for **all work.**" The last phrase is a 3D *drum/slot-machine wheel* that cycles
   through `local development / remote access / coding agents / background jobs / production applications / live debugging / sandboxes /
   shared terminals / incident response / humans and machines / operational history / multiplayer work / all work`. You can drag it (`cursor: grab`).
3. **Product pill:** Rex app icon, "Rex is now in beta.", then "Learn more & join the waitlist" in accent orange (radius 28px, 1px rule border).
4. **Problem → thesis prose** (4 short paragraphs): work is fragmented, AI exposes this, and the missing layer is "a durable session around the work".
5. **"What we're building"**: muted label, then a 3-step numbered plan (1 Build an incredible multiplexer / 2 Make everything composable /
   3 Make it safe and operable in production), then why a terminal multiplexer comes first.
6. **"Who we are"**: 4 bios with square headshots (image column at x=64, text at x=216).
7. **"Superlogical is funded by:"**: 3-column name grid.
8. Waitlist: a single underline email field with a return-arrow submit.
9. Footer in mono: `Press kit ———— Privacy @superlogical` (a hairline rule fills the gap).

Why it reads as logical: it is an argument in order (claim → problem → plan → people → backing → action). Every section has the same
anatomy (a muted small label, then ink body). There is one column, one type size, one accent and no competing CTAs. The numbered plan
makes the strategy literally ordinal. The rotating wheel turns the one claim ("all work") into a demonstrated list instead of a feature grid.

### Layout grid [measured at 1440 px]
- 2-pane split. Content column on the left: **64 px** left margin, **~762 px wide** (text `max-width: 60–72ch`, pill `72ch`).
  Right side: a **sticky color field** (rounded `14px` on the left, inset about 12 px from the viewport edges), `lg:w-[calc(66.6667%+2rem)]`
  for content with `lg:pr-[calc(var(--field)+4rem)]`. The field stays fixed while the prose scrolls.
- Hero has `margin-top: 11rem; margin-bottom: 4rem`. Sections are separated by generous whitespace (about 96–128 px), not rules.
- The funders grid uses `sm:grid-cols-2 lg:grid-cols-3 gap-x-12 gap-y-1`. Mobile (390 px) collapses to one column and the field becomes a band.

### Type scale [css]
- Fonts: **Suisse Intl** (sans, weight **300 Light** for body, 500 for names) and **GT Mechanik Mono** (dates, footer, captions).
- **Essentially one size.** `--text-small: min(calc(.3*1.2vw + 1rem), 1.54rem)` is 21.18 px at 1440, line height 1.3em, tracking −0.01em.
  Body, labels, list items and names all use it. Hierarchy comes from **color (ink vs muted) and weight**, not size.
- `--text-h1: max(text-small*1.4, min(1.25*1.2vw + .5rem, 2.75rem))`, line height 1.15em, tracking −0.02em (the update-page title).
- `--text-caption: .9375rem` (15 px), line height 1.4em, **tracking +0.04em**, mono uppercase (for example "5 OCTOBER 2026").
- Fluid sizing through clamp-style `min()/max()` on `vw`.

### Color [css]
| token | light | dark |
|---|---|---|
| `--color-paper` (bg) | `#f5f5f4` | `#10120f` |
| `--color-ink` (text) | `#181d16` (green-tinted near black) | `#ececea` |
| `--color-muted` (labels) | `#b3b3b3` | `#737b6f` |
| `--color-rule` | `#181d161f` (ink at 12%) | `#ececea24` (14%) |

- The only chroma is the **gradient field**: lavender `~#d4b5ff` → coral `~#ff8a5c` → amber `~#e8c870`, with a pixelated noise **grain**
  overlay (`mix-blend-mode: overlay`). The accent text ("all work.", the pill CTA) is `.gradient-text` with `background-size: 100% 100vh` and
  `background-clip: text`, so **accent text samples the same ramp as the field at its vertical position**. Accent and field are one system.
- Note: muted `#b3b3b3` on `#f5f5f4` is about 1.9:1, below WCAG for text. It works as decorative labels only because the content repeats below.
  Don't copy it for functional desktop labels.

### Motion [css]
- Line-stagger reveal: `--stagger-dur: .6s`, `--stagger-ease: cubic-bezier(.22,1,.36,1)` (ease-out-quint-ish), `--stagger-stagger: 40ms`,
  from `translateX(12px)` plus `blur(3px)` plus opacity 0. Hiding is a 200 ms opacity fade.
- The drum wheel is CSS 3D (`perspective`, `rotateX(i*step) translateZ(r)`) with a gradient mask window. Inactive rows are `color-mix(muted 60%, paper)`.
- UI transitions run 150/200/300 ms with Tailwind's default `cubic-bezier(.4,0,.2,1)`.
- **`prefers-reduced-motion`**: stagger transitions are removed (`transition:none!important`), and the wheel's departing animation is disabled.
- The Rex icon gets a layered drop-shadow (`0 10px 12px #00000013, 0 1px 1px #0000001a, 0 0 1px #00000026`), heavier in dark mode.

### The Rex app itself (rex-update screenshot), directly relevant to a compositor
A macOS window with a **tab strip of sessions** (each tab: app glyph, title, cwd, `rex-snake · Mac Studio` host label) and split panes, each
with a small header (icon, title, path, split/maximize/close glyphs). Panes are white cards with a subtle radius on a tinted backdrop. The same
gradient field sits behind the app shot. These are good cues for scoot's column headers and bar.

### Takeaways for scoot looks
One type size plus weight and muted color for hierarchy. One accent derived from one ramp (wallpaper ↔ accent coupling: scootbg could own
the ramp and scootbar sample it). Paper and ink with a slight hue tint instead of pure gray. Mono for metadata. Grain to keep gradients from banding.
No chrome that doesn't earn its place.

Sources: https://www.superlogical.com/ · https://www.superlogical.com/updates/public-testing-beginning · CSS under
https://www.superlogical.com/_app/immutable/assets/ (0.CKRMCTpS.css, 5.TAHhJhbN.css, GradientText.D9kuY7Ub.css, NoiseGradient.CvaUJCDD.css) ·
computed styles via Playwright (`scratchpad/tools/shot.js`).

---

## 3. "UI SDK from Vercel" for Vue, later agent-driven

There are three real candidates, and they are complementary rather than competing:

| | **Vercel UI SDK** (`vercel-labs/ui`) | **json-render** (`vercel-labs/json-render`) | **AI SDK UI** (`@ai-sdk/vue`) |
|---|---|---|---|
| What | Headless *behaviors* (focus, roving, typeahead, popup, selection, reorder, resize, virtualizer…) with 50+ unstyled components, plus an **agent bridge** | Generative UI: AI → JSON spec → render from *your* component catalog | Chat, completion and object-streaming composables |
| Launched | Public beta, 12–13 Nov 2026 | Jan 2026 | long-standing |
| Vue pkg | **`@ui-sdk/vue` 0.1.0-beta.17** (latest; `beta` tag .19), peer `vue >=3.5`, optional Nuxt 4/5 module (`@ui-sdk/vue/nuxt`) | **`@json-render/vue` 0.23.2** (+`@json-render/core` 0.23.2), peers `vue ^3.5`, `zod ^4`; `@json-render/devtools-vue` | `@ai-sdk/vue` 4.0.184 / `ai` 7.0.184 |
| License | Apache-2.0 (plus Vercel beta terms) | Apache-2.0 | Apache-2.0 |
| Agent story | `createAgent()` → `snapshot()`, `query()`, `act({steps})`; `registerTools()` exposes them via **WebMCP**; an `allow(step)` gate; change callbacks see `source:"agent"` | `catalog.prompt()` builds the system prompt; agent emits a spec or **JSONL RFC 6902 patches** (SpecStream); `useUIStream` / `useChatUI` in Vue; `@json-render/mcp` | transport for messages and tools |

The user said "UI SDK from Vercel", which is literally the product name **Vercel UI SDK** (https://ui-sdk.dev). It was released two weeks ago
and is "a library of behaviors for agents to build and drive the next generation of user interfaces".

### Recommendation
**Use Vercel UI SDK (`@ui-sdk/vue`) as the component/behavior layer for the design-lab's simulated desktop**, and **add json-render later
for "agent generates a new look/layout"**.
- UI SDK is the right base for *recreating* a desktop. Desktop surfaces are keyboard-first and focus-heavy (bar menus, launcher listbox
  with typeahead, notification stack, workspace overview with roving focus, drag-reorder columns, resize). Those are exactly its behaviors, and
  it is unstyled, so the lab's token system owns the look. Its agent bridge lets an agent *drive* the mock desktop semantically (snapshot,
  query, act) without screenshots, and agent-browser can call the WebMCP tools it registers (`agent-browser webmcp list/invoke`, see §4).
- json-render is the right tool for *generating* looks and layouts: define a catalog (`Bar`, `BarModule`, `Launcher`, `Toast`, `Column`,
  `Window`, `Wallpaper`, `ThemeTokens`…) with zod props, and the agent writes a guardrailed JSON spec that the Vue renderer draws.
  Rune's own research (16) independently concludes this catalog + flat id map + state + patch-stream shape is where generative UI converged.
- Caveat: UI SDK is beta (APIs may change before GA, and 17+ betas shipped in about 2 weeks). Pin an exact version.
- AI SDK UI is only needed if the lab embeds a chat panel to talk to the agent. It is not a UI kit.

### Minimal Vue sketch (UI SDK + agent bridge)
```ts
// npm i @ui-sdk/vue @ui-sdk/core   (pin: 0.1.0-beta.17)
// src/agent.ts — import before mounting so the bridge sees components as they are created
import { createAgent, registerTools } from "@ui-sdk/vue/agent"
export const agent = createAgent()
Object.assign(window, { agent })                       // console / agent-browser `eval`
registerTools(agent, { allow: (s) => s.action !== "press" || confirm(`Press ${s.args[0]}?`) }) // WebMCP
```
```vue
<!-- Launcher.vue: a custom primitive built from behaviors, rendered via createParts -->
<script setup lang="ts">
import { createParts } from "@ui-sdk/vue/primitive"
import { searchField } from "./search-field"            // definePrimitive({...}) from @ui-sdk/core (see README example)
const parts = createParts(searchField, { input: "input", clear: "button" })
const Root = parts.Root, Input = parts.Input, Clear = parts.Clear
</script>
<template>
  <Root class="launcher"><Input placeholder="Run…" /><Clear>×</Clear></Root>
</template>
```
Then from an agent: `agent.snapshot()` → `[{component:"select", label:"Region", value, actions, ref}]`,
`await agent.query({within:"Region", text:"Asia"})`, `await agent.act({steps:[{ref:"Region", action:"setValue", args:["north-america"]}]})`.
Ready-made parts are imported per subpath (`@ui-sdk/vue/select`, `/menu`, `/tabs`, `/tree`, `/field`…).

### Minimal Vue sketch (json-render, for generated looks)
```ts
// npm i @json-render/core @json-render/vue zod
import { defineCatalog } from "@json-render/core"; import { schema } from "@json-render/vue/schema"; import { z } from "zod"
export const catalog = defineCatalog(schema, {
  components: {
    Bar:    { props: z.object({ position: z.enum(["top","bottom"]), height: z.number() }), slots: ["default","left","center","right"], description: "Desktop panel" },
    Clock:  { props: z.object({ format: z.string() }), description: "Bar clock module" },
    Toast:  { props: z.object({ title: z.string(), body: z.string().nullable() }), description: "Notification" },
  },
  actions: { applyTheme: { description: "Apply token set" } },
})
// registry: defineRegistry(catalog, { components: { Bar: ({props, slots}) => h("div", {class:"bar"}, [slots.left?.(), slots.center?.(), slots.right?.()]), ... }, actions: {...} })
// system prompt for the agent: catalog.prompt()
```
```vue
<StateProvider :initial-state="{ theme: {} }"><ActionProvider :handlers="{ applyTheme }">
  <Renderer :spec="spec" :registry="registry" />   <!-- spec = { root, elements:{id:{type,props,children,slots,visible}} } -->
</ActionProvider></StateProvider>
```
Streaming: `createSpecStreamCompiler()` / `useUIStream` consume JSONL RFC 6902 patches. Dynamic props: `{"$state":"/path"}`, `{"$cond":…}`,
`{"$bindState":"/path"}`. Built-in actions: `setState`, `pushState`, `removeState`, `validateForm`.

Sources: https://github.com/vercel-labs/ui (README; apps/docs/content/docs/agents/connect-an-agent/guide.mdx; packages/vue/src/agent.ts) ·
https://ui-sdk.dev/docs · https://infoq.com/news/2026/11/vercel-ui-sdk · https://www.marktechpost.com/2026/11/13/vercel-ui-sdk-agent-ui-behaviors/ ·
https://github.com/vercel-labs/json-render (packages/vue/README.md, packages/core/README.md, research in Rune repo) ·
https://www.npmjs.com/package/@json-render/vue · https://www.infoq.com/news/2026/03/vercel-json-render · https://elements.ai-sdk.dev/docs/ai-sdk-ui ·
npm registry queried 2026-11-28 (`npm view`).

---

## 4. vercel-labs/agent-browser

- **What:** "Browser automation CLI for AI agents" (https://github.com/vercel-labs/agent-browser). It is a fast native CLI (2 npm packages) that
  drives Chrome over CDP. It gives an accessibility-tree snapshot with **`@eN` refs** for deterministic clicks, plus screenshots, sessions, auth
  profiles, network, traces, React devtools, **WebMCP** (`webmcp list|invoke`) and bundled version-matched skills (`agent-browser skills get core`).
- **Install:** `npm i agent-browser` (or `-g`). Version **0.45.0** (2026-11-25). `agent-browser install [--with-deps]` downloads its Chrome.
- **Existing Chromium: yes.** Use `--executable-path <path>` or `AGENT_BROWSER_EXECUTABLE_PATH`. You can also `connect <port|url>` over CDP or use `--auto-connect`.

### Smoke test run in this sandbox (worked; network allowed)
```
$ cd scratchpad/ab && npm init -y && npm i agent-browser
added 2 packages, and audited 3 packages in 1s
$ npx agent-browser --version
agent-browser 0.45.0
$ export AGENT_BROWSER_EXECUTABLE_PATH=/opt/pw-browsers/chromium-1243/chrome-linux64/chrome
$ npx agent-browser open https://example.com
⚠ Chrome 158.0.8127.36 is behind the current stable release 158.0.8127.88, which fixes 1 CVEs (CVE-2026-134401). ...
[agent-browser] launched browser
✓ Example Domain
  https://example.com/
$ npx agent-browser snapshot -i          # interactive elements only
- link "Learn more" [ref=e1]
$ npx agent-browser snapshot             # full tree (paragraph/StaticText ..., then)  - link "Learn more" [ref=e1]
$ npx agent-browser screenshot ../shots/ab-example.png
✓ Screenshot saved to ../shots/ab-example.png
$ npx agent-browser get title
Example Domain
$ npx agent-browser click @e1
✓ Done
$ npx agent-browser get url
https://www.iana.org/help/example-domains
$ npx agent-browser set viewport 1440 900 ; npx agent-browser close
✓ Done / ✓ Browser closed
```
The browser daemon persists between commands (one session), so each command is a cheap round trip.

### Core commands cheat sheet
`open <url>` · `snapshot [-i]` · `click|dblclick|hover|focus <sel|@ref>` · `fill|type <sel> <text>` · `press <key>` · `keyboard type <t>` ·
`scroll <dir> [px]` · `wait <sel|ms>` · `screenshot [sel] [path] [--full] [--if-changed]` · `eval <js>` · `get text|html|value|title|url|box|styles` ·
`find role|text|label|testid … <action>` · `set viewport W H` · `--session <name>` · `webmcp list|invoke <tool> <json>` · `close [--all]`.

**Design-lab fit:** an agent can open the Vue lab, `snapshot -i` to get refs, `click @eN`, `screenshot --if-changed` to critique a look, and,
if the lab calls UI SDK `registerTools`, use `webmcp invoke act '{"steps":[…]}'` to drive components semantically.

---

## 5. Desktop-environment UI/UX best practices (with numbers)

### Hit targets and density
| Source | Number |
|---|---|
| WCAG 2.2 SC 2.5.8 Target Size (Min, AA) | **24×24 CSS px** (or 24 px spacing circle) [recall, SC text] |
| WCAG 2.5.5 (AAA) | 44×44 |
| Apple HIG | iOS 44×44 pt; **visionOS 60 pt**; macOS controls are smaller (regular button height about 20–22 pt, about 28 pt min clickable recommended) [recall] |
| KDE Kirigami units (source `units.cpp`) | **gridUnit 18 px**, spacing **4 / 6 / 8 px** (small/medium/large) [repo] |
| GNOME/libadwaita | 6 px toolbar spacing and margins; button radius **9 px**, card **12 px**, popover 15 px, window 15 px [repo `_common.scss`] |
| Fluent (Windows 11) | radius **4 px** controls and bars, **8 px** windows, flyouts and dialogs, **0** when snapped or maximized [learn.microsoft.com] |

Bar and panel heuristics: 24–32 px tall for a top bar on desktop (GNOME's top bar is about 32 px at 1×, macOS menu bar 24 pt, 37 pt on notched Macs) [recall].
Make the full bar height clickable for each module (Fitts: screen edges are infinite-depth targets, so the topmost pixel row must activate the item).
Hot corners and edges work for the same reason.

### Typography
- **Windows 11 ramp (epx):** Caption 12/16, Body 14/20, Body Strong 14/20 semibold, Body Large 18/24, Subtitle 20/28, Title 28/36,
  Title Large 40/52, Display 68/92. Minimums **12 px Regular / 14 px Semibold**. Sentence case. 50–60 chars/line. [learn.microsoft.com]
- **libadwaita:** base 11 pt (Adwaita Sans), `.title-1` 181% w800, `.title-2` 136% w800, `.title-3` 136% w700, `.title-4` 118% w700,
  `.heading` w700, `.caption` 82% lh 140%, `.numeric` = tabular figures. [repo `_labels.scss`]
- **macOS:** body 13 pt (SF Pro), small 11 pt, mini 9 pt [recall]. **Rune/opencode:** 13/20 UI, 11/16 caption, 12/18 mono.
- Desktop rule: 13–14 px body for chrome. Use **tabular numerals** for clocks, battery and CPU in bars so text doesn't jitter. Use a mono for metadata.

### Contrast (WCAG 2.x and APCA)
- WCAG 1.4.3: **4.5:1** text, **3:1** large text (≥24 px or ≥18.66 px bold). 1.4.11 non-text (icons, borders that identify controls, focus): **3:1**.
  AAA 1.4.6: 7:1.
- **Focus (WCAG 2.4.13, AAA):** indicator area ≥ a **2 CSS px perimeter** of the component, with **≥3:1** change between focused and unfocused pixels
  [w3.org]. 2.4.7 (AA): focus must be visible. 2.4.11 (AA): the focused item must not be fully hidden by sticky bars or overlays. That matters for
  notifications and panels covering a focused window.
- **APCA (WCAG 3 draft) Lc targets** [recall, Myndex]: **Lc 90** preferred body, **Lc 75** minimum body (≥18 px/400), **Lc 60** content text
  (≥24 px or 16 px/700), **Lc 45** large headlines and big icons, **Lc 30** placeholder, disabled and incidental text, **Lc 15** absolute floor for
  non-text dividers. APCA is polarity-aware: dark mode needs *more* weight or size for the same Lc.
- Practice (Rune): derive muted and faint text with floors of **4.5:1 and 3:1**. libadwaita dims with `--dim-opacity: 55%` (90% in high contrast)
  and switches the focus ring color under `prefers-contrast: more`. Don't rely on color alone (GNOME HIG): pair it with shape or text.

### Focus indication (window manager level)
- The focused window must be identifiable **without color alone** and at a glance. Use a border or ring **≥2 px** with ≥3:1 against both the wallpaper and
  the unfocused state. Optionally dim unfocused windows slightly (niri's focus ring is 4 px by default; Hyprland and sway use 1–2 px borders [recall]).
- Use a separate *keyboard-focus* ring inside apps (libadwaita: 2 px outline, animates outline-offset over 200 ms with ease-out-quad `cubic-bezier(.25,.46,.45,.94)`).
- Focus should follow intent predictably. Never steal focus from a typing user: show a notification or urgency hint instead (GNOME and KDE both treat
  focus-stealing prevention as a must) [recall].

### Bars and panels
- Information hierarchy: left = where am I (workspace, app), center = time (or the focused title), right = system status and tray. Keep it **glanceable**.
  Show state changes, not constant motion. Update numbers in place with tabular figures.
- Status icons: one size (16 px at 1×, Kirigami iconSizes.small), monochrome symbolic icons, with color used only for alerts (low battery, recording, mic live).
- Everything in the bar should be reachable by keyboard (a bar focus shortcut, then arrows) and should expose names for accessibility tools.

### Launchers and command palettes
- Open in **<100 ms** perceived time (Nielsen: 0.1 s feels instantaneous, 1 s keeps flow, 10 s loses attention [recall, NN/g]). Results must update per keystroke
  within 1 frame of typing where possible. Never let a slow source block fast ones (stream results in).
- Keyboard-first: type immediately with no click, ↑/↓ and Ctrl-N/P to move, Enter to run, Esc to close, Tab for actions. Fuzzy matching with highlighted matches.
  Rank by frecency. Show a keybind hint on each row (Rune kit `Keybind`, height 16).
- 8–10 visible rows, row height 32–40 px, input 40–48 px. Center it or put it in the upper third, so the eye stays near where it already is.

### Notifications
- freedesktop Notifications spec: `expire_timeout` −1 = server default, 0 = never. Urgency **low/normal/critical**. Critical should not auto-expire [recall, spec].
  Typical defaults are 5–10 s (mako 5 s, dunst 10 s) [recall]. Pause the timeout on hover. Batch and stack, with a cap of about 3 visible.
- Place them consistently (top-right or top-center), never over the focused text caret. Respect do-not-disturb, and fullscreen-inhibit for non-critical.
- Entry about 200–250 ms decelerate. Exit 150–200 ms accelerate or fade. Anchor slides to the screen edge they come from.

### OSDs (volume, brightness, layout switch)
- Small, centered or lower-center, non-interactive, no focus. Show for about **1.5–2 s** after the last change, then fade about 150–200 ms. Retarget (don't
  restack) on repeated key presses. Show the numeric value as well as the bar for accessibility.

### Workspaces and overview
- Make spatial model consistent: scrolling columns (niri) means horizontal motion = within workspace, vertical = across workspaces. Animate along the
  same axis as the keybind direction so the mental map is reinforced.
- Overview: zoom-out with live thumbnails, type-to-search immediately (GNOME). Keyboard navigation with a visible selection ring. Selecting zooms back into
  the chosen window (continuity). Keep the zoom transition at about 250–350 ms (Rune REFLOW 0.40 s / GLIDE 0.32 s).

### Motion: durations and curves
| Source | Values |
|---|---|
| Fluent (WinUI) | **83 / 167 / 250 ms** (Faster / Fast / Normal); enter `cubic-bezier(0,0,0,1)`, exit `cubic-bezier(1,0,1,1)` [learn.microsoft.com] |
| KDE Kirigami | **50 / 100 / 200 / 400 ms** (veryShort/short/long/veryLong) [repo] |
| libadwaita | 200 ms ease-out-quad for buttons and focus [repo] |
| Rune | springs 0.10–0.40 s, critically damped by default, exits about 20% shorter; CSS 150 ms enter / 110 ms exit |
| Material [recall] | 100–200 ms small, 250–300 ms medium, 300–500 ms large/full-screen; standard `cubic-bezier(.2,0,0,1)` |

Rules: user-initiated feedback should start within 1 frame (no delay before motion). Exits should be faster than entries. Spatial travel scales with distance but
caps around 400–500 ms. Interruptible and retargetable (springs keep velocity). Effects channels (opacity, color) never overshoot. Zero ticks at rest (CPU and battery).
Pointer-tied motion (drag, scroll) is 1:1 with no easing lag.
**Reduced motion** (`prefers-reduced-motion`, GNOME `enable-animations=false`, macOS Reduce Motion): replace travel and zoom with a **~150 ms crossfade** (Rune)
or none. Keep state-change cues (color, opacity) so meaning isn't lost. Never animate parallax or large zooms. WCAG 2.3.3 (AAA): motion from interaction
can be disabled. 2.3.1: no more than 3 flashes per second.

### Keyboard-first flows
- Every action reachable by keyboard and discoverable: a cheat-sheet overlay (niri `Mod+Shift+/`, GNOME `Super+?`-style) and keybind hints in launcher rows and menus.
- Consistent modifier grammar: Mod+key = focus or navigate, Mod+Shift+key = move, Mod+Ctrl = resize or monitor. Esc always backs out of transient UI.
- Type-to-search in every list and overview (Rune kit's Combobox loops ↑/↓ and Ctrl-N/P, ignores keys during IME composition, Esc closes).

### Information hierarchy and visual system (synthesis from Superlogical, Rune and the HIGs)
- Use few type sizes (1–3 in the shell chrome) and get hierarchy from weight and **ink vs muted** color (Superlogical uses one size for the whole page).
- Derive layers from 3 seeds (bg, fg, accent) by stepping OKLab lightness. Borders and hover are fg at 8–14% alpha (Superlogical rule: ink at 12% light, 14% dark).
- Use one accent and spend it only on state: focus, selection, urgency, and the primary CTA. Couple the accent to the wallpaper ramp for a cohesive "look" (Superlogical's gradient-text trick).
- Use a small radius scale (2/4/6/8/10 opencode; 4/8 Fluent; 9/12/15 GNOME). Nested radius = outer − padding.
- Use real layered shadows only on floating surfaces (menus, launcher, notifications). Tiled windows read better flat with a focus ring.
- Grain or dither large gradients to avoid banding. This is cheap on CPU (pixman) if precomputed once, which suits scoot's GPU-free tier.

Sources: https://learn.microsoft.com/en-us/windows/apps/design/motion/timing-and-easing ·
https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography ·
https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/geometry ·
https://invent.kde.org/frameworks/kirigami/-/raw/master/src/platform/units.cpp · https://develop.kde.org/hig/ ·
https://gitlab.gnome.org/GNOME/libadwaita (src/stylesheet/_common.scss, _drawing.scss, _colors.scss, widgets/_labels.scss) ·
https://developer.gnome.org/hig/guidelines/ui-styling.html · https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/style-classes.html ·
https://developer.apple.com/design/human-interface-guidelines/accessibility (page body not retrievable; numbers marked [recall]) ·
https://www.w3.org/WAI/WCAG22/Understanding/focus-appearance.html · https://www.w3.org/TR/WCAG22/ · https://git.apcacontrast.com/documentation/APCA_in_a_Nutshell [recall] ·
https://specifications.freedesktop.org/notification-spec/latest/ [recall] · https://www.nngroup.com/articles/response-times-3-important-limits/ [recall] ·
https://m3.material.io/styles/motion/easing-and-duration [recall] · Rune research/15 (motion perception).
