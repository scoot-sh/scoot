# Docs site outline (mapping record — the move has landed)

> Status 2026-10-05: the maintainer approved this outline (scoot desktop
> as the primary path, three front doors) and PR B (`docs/site-move`)
> executed the move. The sidebar in `site/astro.config.mjs` is the live
> structure; this file stays as the mapping record (which `docs/*.md`
> sections fed each page) and the `dev/` plan for the contributor tree.
> Status 2026-10-08: the contributor half landed (backlogs, `https://linear.app/yackey-labs/document/scoot-milestone-write-ups-9bf77fdee318`
> and `https://linear.app/yackey-labs/document/scoot-roadmap-53e727f0deb7` stay in `docs/` per PR B; benches, spikes, `forks.md`,
> the contributor guide and the research/testing notes moved to `dev/`).
> One deliberate deviation: `scootbar/modules`
> is one searchable page rather than thirteen (see the PR).
> Status 2026-10-14: historical sections below marked as superseded are
> kept as the record; the live structure is the sidebar in
> `site/astro.config.mjs` (nested slugs, all sections live). The moved
> `docs/*.md` files (and `docs/scootbar/cli.md`, `docs/scootbg/cli.md`)
> are short stubs pointing at their `site/` pages;
> `docs/scootbar/README.md` and `docs/scootbg/README.md` are full guides,
> not stubs.

This is the page outline the `docs-site` ticket asked the maintainer to
review. The move has executed: slugs nest under their app
(`/scoot/keybindings/`, twin `/scoot/keybindings.md`) and the sidebar
grouping carries the structure.

Conventions used below: `docs/configuration.md#section` means "that section
moves (rewritten task-first) into the named page". "Stays" means the file
keeps living in the repo but is not published. "Moves to `dev/`" means it
leaves `docs/` for the unpublished contributor tree.

## User-facing page tree (`/`)

Top-level order is the order a new user reads in: start → one app at a
time → fix → look up. Each app is its own sidebar section with its own
subsections, everywhere in the same shape — overview → configure →
reference → troubleshooting — so a reader learns it once. Page slugs
nest under their app (`/scoot/keybindings/`).

### Start (cross-cutting: everyone reads this first)

| Page (slug now → slug at move) | One-line purpose | Fed by (current sections) |
|---|---|---|
| `/` (home) | What scoot is, one screenshot, install hint, links into the tree | `README.md` Why/Get started (shortened); hero art: the logo (`site/public/hero-cat-*`, from `docs/assets/logo.png`), see the brand decision below |
| `/install` | Get a working scoot on your machine, Nix first | `docs/nix.md` Consuming the flake, Prebuilt binaries/Cachix, FlakeHub, Platform notes; `README.md` Get started |
| `/first-session` | Run scoot nested, then full-screen on a console: first terminal, first keybindings (greeter login joins this page in phase 2) | `docs/nix.md` What a greeter login starts, The greeter (opt-in); `docs/configuration.md` Starting a session, Default keybindings (first half); `docs/tty.md` intro (which backend am I on) |
| `/desktop` (hub) and `/desktop/*` | The one-enable full desktop profile (`programs.scoot.desktop`, `look`): the hub holds the flake setup, NixOS, Home Manager, the session units and the slot table; one page per piece (`look`, `idle-lock`, `notifications`, `clipboard`, `launcher`, `screenshots`, `sound`, `night-light`, `auth`, `apps`, `network`, `keys`, `power`, `displays`, `login`, `input-method`; split from one page 2026-10-28). The hub keeps a stub heading per moved section so old `/desktop/#section` links still land | `https://linear.app/yackey-labs/issue/YAC-605` (the design, rewritten user-first) + each `desktop-*` child entry as its slot lands; `docs/nix.md` Home-manager/NixOS modules |

### scoot (the compositor)

| Page (slug at move) | One-line purpose | Fed by (current sections) |
|---|---|---|
| `/scoot/` (overview) | What the compositor does and how scrolling columns work | `README.md` Why (shortened); `docs/configuration.md` Starting a session |
| `/scoot/configure/*` (one subpage per config section) | The config file: where it lives, reload, then one page each for `layout`, `appearance`, `output`/`outputs`, `binds`, `floating`, `window_rule`, `autostart`, `xwayland`, `renderer`, `tty` | `docs/configuration.md` The config file, Failure semantics, Reloading, per-section headings, Example config |
| `/scoot/keybindings` | Every default binding plus how to rebind — **sample, working now** | `docs/configuration.md` `[binds]`, Moving across outputs, Default keybindings; `nix/modules` live defaults referenced by `docs/nix.md` Reference: live defaults |
| `/scoot/outputs` | Outputs, focus/output movement, hotplug | `docs/configuration.md` Moving across outputs, `[output]`/`[[outputs]]`; `docs/tty.md` Hotplug |
| `/scoot/theming` | Looks: pick one of the eight, the retired names, what each file does, what it costs | `looks/*/look.toml`, `docs/examples/<look>/` desktops + `regreet.css`; `docs/nix.md` Stylix; `docs/configuration.md#appearance` cost notes |
| `/lab/` (not a page) | The design lab, a prebuilt static app (`nix/design-lab.nix`), linked from the Looks sidebar group and Theming; no `.md` twin, not in llms.txt or search | `lab/` |
| `/scoot/protocols` (reference) | Which Wayland protocols work and what each means for your apps | `docs/protocols.md` per-protocol sections (user half; measurement prose moves to `dev/`) |
| `/scoot/troubleshooting` | Compositor symptoms ("black screen", "key not working", "no output") | `docs/tty.md` When nothing works, VT switching; `docs/configuration.md` Failure semantics |

### scoot msg / IPC (agents and scripts)

> Renamed 2026-10-05: `/scootctl/*` → `/msg/*` when the standalone client
> went away (`scoot msg` is the only client).

| Page (slug at move) | One-line purpose | Fed by (current sections) |
|---|---|---|
| `/msg/` (overview) | Drive scoot from an agent or script: socket, rules, resource bounds | `docs/ipc.md` socket, Rules an agent needs, Resource bounds |
| `/msg/requests` | The request grammar and replies | `docs/ipc.md` Requests, Replies |
| `/msg/actions` | Every action, with arguments | `docs/ipc.md` Actions |
| `/msg/events` | Subscribing to compositor events | `docs/ipc.md` Events |
| `/msg/screenshots` | Capturing outputs reproducibly (the same path the docs' own screenshots use) | `docs/ipc.md` screenshots (plus the site screenshot script) |
| `/msg/troubleshooting` | Agent symptoms ("socket not there", "action refused", "screenshot blank") | `docs/ipc.md` failure modes |

### scootbar (phase 2)

| Page (slug at move) | One-line purpose | Fed by (current sections) |
|---|---|---|
| `/scootbar/` (overview) | What the bar does, enable it, one annotated config | `docs/nix.md` The status bar; `docs/scootbar/cli.md` The config file, Layout |
| `/scootbar/configure` | Layout, popups, fonts, colors, layers, outputs, hiding, margins | `docs/scootbar/cli.md` Layout, Popups, Tooltips, Fonts, Colors, Layers and the zone, Outputs, Hiding the bar, Margins, Spacing, Shape and opacity; `docs/scootbar/icons.md` |
| `/scootbar/modules` (one searchable page, not one per module) | clock, workspaces, window title, volume, microphone, brightness, battery, network, bluetooth, media, tray, power, button/push/exec | `docs/scootbar/cli.md` Modules + per-module sections (condensed to the daily-use subset each) |
| `/scootbar/theming` | Theme the bar from a look | Look pipeline + `docs/scootbar/cli.md` Colors, Fonts |
| `/scootbar/cli` (reference) | Complete flags, `scootbar msg`, agent interface, `--check` | `docs/scootbar/cli.md` Commands, `daemon` flags, `scootbar msg`, The agent interface, `--check` |
| `/scootbar/troubleshooting` | Bar symptoms ("bar missing on second monitor") with diagnosing commands | `docs/scootbar/cli.md` `--check`; `docs/nix.md` Settings failure modes |

### scootbg (phase 2)

| Page (slug at move) | One-line purpose | Fed by (current sections) |
|---|---|---|
| `/scootbg/` (overview) | Solid color vs image, daemon and socket, what it costs | `docs/nix.md` The wallpaper; `docs/scootbg/cli.md` Commands, The daemon and its socket, What it costs |
| `/scootbg/images` | Images and colors, scaling | `docs/scootbg/cli.md` Colors and images, Scale |
| `/scootbg/outputs` | One output or every output | `docs/scootbg/cli.md` One output or every output |
| `/scootbg/from-url` | From a link and the cache | `crates/scootbg/src/fetch.rs`; `site/src/content/docs/scootbg/from-url.md` |
| `/scootbg/restore` | Restore on login (`apply-config` and `query` live in `/cli`) | `docs/scootbg/cli.md` Restore; `site/src/content/docs/scootbg/restore.md` |
| `/scootbg/transitions` | Transitions between wallpapers | `site/src/content/docs/scootbg/transitions.md` |
| `/scootbg/workspaces` | A wallpaper per workspace | `site/src/content/docs/scootbg/workspaces.md` |
| `/scootbg/cli` (reference) | Complete flags and exit statuses | `docs/scootbg/cli.md` Commands, When a command returns |
| `/scootbg/troubleshooting` | Wallpaper symptoms ("image not filling", "restore lost it") | `docs/scootbg/cli.md` failure modes |

### Troubleshooting (cross-cutting: symptom order, links both ways)

`/troubleshooting` stays one page: "black screen / no output / key not
working" fixes in symptom order, each linking into its app's
troubleshooting page and back. Fed by `docs/tty.md` When nothing works,
Hotplug, VT switching; `docs/configuration.md` Failure semantics;
`docs/nix.md` Settings failure modes; `docs/scootbar/cli.md` `--check`.

### Coming apps (sections only once they ship; named here so the structure never changes shape)

- `scootnotify` (notification daemon; pointer ticket `https://linear.app/yackey-labs/issue/YAC-530`) → `/scootnotify/` section, live: overview (with the conformance table), configure (placement, timeouts, limits, history, do-not-disturb, rules, the look layer) and CLI reference (daemon, `--check`, `msg` list/history/dnd/restore/dismiss/invoke/reload/subscribe/wait, the control socket and JSON views). Landed since: the control socket (#684), then do-not-disturb, the history ring with restore and `[[rule]]` with exec (#685, control protocol 1→2). The bar feed (`notify-bar-feed`) landed with it (#689).
- `scootlock` (screen locker; `https://linear.app/yackey-labs/issue/YAC-526`) → `/scootlock/`, one page: what it does, PAM service setup, use, options, exit status, crash recovery, the backdrop and look, troubleshooting. Idle lock through `desktop.idle.lock.daemon = "scootlock"` is on the page; the lock bind and `scoot msg lock` come with a follow-up.
- `scootlaunch` (launcher; `https://linear.app/yackey-labs/issue/YAC-514`, `https://linear.app/yackey-labs/issue/YAC-602`) → `/scootlaunch/` section, live: overview (index, ranked search, agent JSON schema, install, Nix), the panel (keys, icons, config, launch semantics, theming), the look picker (`looks`: `--looks`, `--looks-msg`, `scoot look pick`) and CLI reference (panel flags, `--list`, `--query`, `--run-id`, `--dmenu`, `--run`, `--windows`, `--switcher`, `--looks`, per-invocation colors, ranking). Landed since: the panel (#674), spawn (#676), dmenu/run (#678), agent JSON (`--run-id`, #680), icon-theme lookup (#679), the Nix module (#681) and deb/rpm/Arch packaging plus `install.sh --launch` (#682). The default flip is still to come.
- `scootgreet` (login greeter, planned 2026-10-12; design `https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a`, epic `https://linear.app/yackey-labs/issue/YAC-527`) → `/scootgreet/` section, live since `greet-headless-login`: overview and `scootgreet login` (the headless greetd login, its flags, answers, retry delay, exit statuses and symptoms). The graphical greeter's pages (configure, troubleshooting) join it when it ships; until then the login screen stays in `/desktop/login`.
- Remote desktop (`scootremote` / `scootview`; research `https://linear.app/yackey-labs/issue/YAC-470`, `https://linear.app/yackey-labs/issue/YAC-482`, `https://linear.app/yackey-labs/issue/YAC-906`) → a remote section only once the research becomes an app; until then it lives in `dev/`.

Deliberately **not** pages: `dev/benches/benchmarks.md` (dated measurements →
`dev/benches`), `dev/forks.md` (→ `dev/`, linked from the site footer
colophon at most), `dev/README.md` (→ `dev/` contributor guide),
`https://linear.app/yackey-labs/document/scoot-roadmap-53e727f0deb7` (stays, linked from `dev/`).

## Contributor tree (`dev/`, unpublished)

`dev/` is built from the same repo but **never deployed**: no link from the
site nav, `exclude`d from every `llms*.txt` bundle, `robots: noindex` if it
ever renders. Proposed root:

```text
dev/
  README.md            # "you are a contributor; start here" (from docs/development.md)
  backlog/             # https://linear.app/yackey-labs/document/scoot-c973b50a80c4** verbatim (open + resolved archive)
  scootbar-backlog/    # https://linear.app/yackey-labs/document/scoot-c973b50a80c4** (kept separate: separate README index)
  scootbg-backlog/     # https://linear.app/yackey-labs/document/scoot-c973b50a80c4**
  roadmap/             # https://linear.app/yackey-labs/document/scoot-milestone-write-ups-9bf77fdee318** verbatim
  benches/             # docs/benchmarks.md + docs/scootbar/bench + docs/scootbg/bench
  spikes/              # docs/scootbar/spikes/**
  forks.md             # docs/forks.md verbatim
  ratchet/             # https://linear.app/yackey-labs/issue/YAC-515 history + resource prose
  research/            # docs/scootbar/research.md + docs/scootbar/testing.md + docs/scootbg/testing.md
```

What moves, exactly:

- `https://linear.app/yackey-labs/document/scoot-c973b50a80c4**` (all areas + `resolved/` + `claims/`) → `dev/backlog/`
- `https://linear.app/yackey-labs/document/scoot-c973b50a80c4**`, `https://linear.app/yackey-labs/document/scoot-c973b50a80c4**` → `dev/scootbar-backlog/`, `dev/scootbg-backlog/`
- `https://linear.app/yackey-labs/document/scoot-milestone-write-ups-9bf77fdee318**` → `dev/roadmap/`
- `docs/benchmarks.md`, `docs/scootbar/bench/**`, `docs/scootbg/bench/**` → `dev/benches/`
- `docs/scootbar/spikes/**` → `https://github.com/scoot-sh/scoot/tree/a91b2e36b362b65218b4a4c77db632dcd2346fc1/dev/spikes`
- `docs/forks.md` → `dev/forks.md`
- `https://linear.app/yackey-labs/issue/YAC-515`, `docs/scootbar/research.md`, `docs/scootbar/testing.md`, `docs/scootbg/testing.md`, `docs/development.md` → `dev/ratchet/`, `dev/research/`, `dev/README.md`
- Stays in `docs/` as moved stubs pointing at the site (rewritten in place, then published): `configuration.md`, `ipc.md`, `nix.md`, `tty.md`, `protocols.md`, `scootbar/cli.md`, `scootbar/icons.md`, `scootbg/cli.md`, `examples/**`, `assets/**`. `docs/scootbar/README.md` and `docs/scootbg/README.md` stay as full guides, not stubs.

## Every place that hard-codes those paths

The move PR must update all of these (this list is the audit; agents cannot
edit `.claude/*`, so those two are flagged for the maintainer):

1. `CLAUDE.md` — "Backlog" section (`https://linear.app/yackey-labs/document/scoot-c973b50a80c4`, `https://linear.app/yackey-labs/document/scoot-c973b50a80c4`, `https://linear.app/yackey-labs/document/scoot-c973b50a80c4`), "Commits and CI" (`https://linear.app/yackey-labs/issue/YAC-669`, `paths-ignore` note naming `docs/`), Smithay-fork note (`https://linear.app/yackey-labs/issue/YAC-885`, `https://linear.app/yackey-labs/issue/YAC-449`, `dev/forks.md` ×2), protocol inventory (`https://github.com/scoot-sh/scoot/tree/a91b2e36b362b65218b4a4c77db632dcd2346fc1/docs/backlog/protocols`), roadmap worked example (`https://linear.app/yackey-labs/document/milestone-5b-vt-switch-back-eperm-e61fb9e6e673`), per-feature-cycle docs rule (restate to target the user pages).
2. `.claude/agents/scoot-implementer.md` — "Update the docs" paragraph (names `docs/` files: `configuration.md`, `ipc.md`, `protocols.md`, `tty.md`, `scootbg/cli.md`). **Maintainer edit (protected path).**
3. `.claude/agents/scoot-reviewer.md` — "User-facing documentation" paragraph (names the same `docs/` references). **Maintainer edit (protected path).**
4. `.claude/skills/backlog/SKILL.md` — every `scripts/backlog` example path (`https://linear.app/yackey-labs/document/scoot-c973b50a80c4`, `https://linear.app/yackey-labs/document/scoot-c973b50a80c4`, `https://linear.app/yackey-labs/document/scoot-c973b50a80c4`, README links). Either the skill moves with the tool or the tool learns `dev/` roots. **Maintainer edit (protected path).**
5. `scripts/backlog` — `BACKLOGS` map (lines 38–46), `RESOLVED` (47–52), `INDEXES` (53–58), `CLAIMS_DIR = "https://github.com/scoot-sh/scoot/tree/a91b2e36b362b65218b4a4c77db632dcd2346fc1/docs/backlog/claims"` (line 177), the `ls-tree` paths in claim (278–279). Mechanical: repoint roots at `dev/`.
6. `.github/workflows/ci.yml` — `paths-ignore` (`**.md`, `docs/**`), classify `*.md | docs/*)` case + its long comment, backlog comment (`https://github.com/scoot-sh/scoot/tree/a91b2e36b362b65218b4a4c77db632dcd2346fc1/docs/backlog/claims`, `crates/scootbar/TESTING.md` ×2). The site job added in phase 1 (`site/*` → `docs-site`) gains `docs/*` once docs feed the site.
7. `https://linear.app/yackey-labs/document/scoot-c973b50a80c4`, `https://linear.app/yackey-labs/document/scoot-c973b50a80c4`, `https://linear.app/yackey-labs/document/scoot-c973b50a80c4` — index links per entry (move with the entries; re-verify with `scripts/backlog check` + the `git diff origin/main...HEAD` line-count check from the brief).
8. In-prose links: `docs/nix.md` ↔ `docs/scootbar/cli.md#fonts`, `docs/configuration.md` ↔ `docs/scootbg/README.md`, example READMEs (`../../nix.md`, `../../configuration.md`, `../../tty.md`, `../../scootbg/README.md`, `../../scootbar/backlog/lightest.md`), `NOTICE` (names `docs/assets/` previews), `README.md` Documentation section, `https://linear.app/yackey-labs/document/scoot-roadmap-53e727f0deb7` (links backlog entries throughout).
9. `flake.nix` comments naming `docs/` (nix.md, `https://linear.app/yackey-labs/issue/YAC-761`, `https://linear.app/yackey-labs/issue/YAC-1095`) — comments only, but fix them in the move PR so they don't rot.
10. `vm/configuration.nix:150` (`https://linear.app/yackey-labs/issue/YAC-763`) and `nix/tests.nix:53` (`https://linear.app/yackey-labs/issue/YAC-1022`) — comment-only references, fixed in the move PR. (`nix/scootbar-tests.nix` has none; verified 2026-10-05.)

## Phase-1 scaffold (historical: what `site/` held at proposal time)

- `astro.config.mjs` — Starlight + `starlight-llms-txt` (pinned; see `site/README.md` "Why starlight-llms-txt"), sidebar in the per-app shape above (all sections live now; the proposal-time note about `Start` + `scoot` landing first with the rest commented is superseded). Slugs nest under their app.
- `src/content/docs/` — the proposal-time scaffold proved the shape with 4 adapted pages (`index.md`, `install.md`, `first-session.md`, `keybindings.md`); the tree now holds every section and the `docs/` originals are stubs.
- `src/styles/custom.css` — scoot theme in the logo's colors (true-black
  ground `#000000`, white type, the one ginger accent `#CB6F34`; dark
  only since 2026-10-06); system font stack (see below).
- `src/pages/[...page].md.ts` — per-page Markdown twins at stable `/<slug>.md` URLs (the plugin covers the aggregates; this covers the per-page requirement).
- Per-app `customSets` in the plugin config (one set per sidebar section with pages, served at `/_llms-txt/<set>.txt` and linked from `llms.txt`). Paths match Starlight's extensionless page ids (`<app>/**`).
- `scripts/check-llms.mjs` — build gate: fails if `llms.txt` misses a page, a `.md` twin, or a linked bundle 404s (bundles and `_llms-txt/` sets alike).
- Fonts: **one display face is bundled.** League Spartan 900 (OFL 1.1,
  The League Spartan Project Authors — Micah Rich and Tyler Finck,
  self-hosted latin-subset woff2,
  `src/assets/fonts/league-spartan-latin-900.woff2`, 12,648 bytes) for
  the header wordmark, the hero title, page titles and headings — the
  closest OFL match to the logo wordmark (compared side by side at
  matched t-height against Montserrat 900, Poppins 900, Outfit 900,
  Urbanist 900, Lexend 900 and the previous Archivo Black; see the
  fix-round report and `brand.font-compare.png`). Body and code
  stay on the system stacks. The bar's Nerd Fonts stay out for the
  same reason as before.

## Brand decision (2026-10-06: the site takes the logo's character)

The maintainer (2026-10-05): "the character of the site and that of the
logo are very different. Ornery cat to chill vibes." — then: the site
takes on the cat's character; the cat is not tamed. Personality lives
where people first land (home hero, section intros, the 404); the
reference pages stay calm and fast to read.

- **Hero:** the project logo itself (`docs/assets/logo.png`), optimized
  to AVIF/WebP sets in `site/public/` (`hero-cat-1440.*`,
  `hero-cat-960.*`, ~50–89 KB against the 486 KB PNG it replaces). The
  art's pure-black ground melts into the page's true-black ground.
  Tagline states what scoot does in the logo's voice ("scoot knocks your
  windows sideways"). A Looks strip below the fold shows one 480-wide
  WebP thumb per shipped look (`site/public/looks/`), so the desktop's
  beauty is still shown.
- **Palette:** `night` `#000000` (measured logo ground), `paper`
  `#FFFFFF`, one ginger accent `fur` `#CB6F34` (brightest readable
  member of the lit-fur cluster, forehead box (1075,300)-(1175,380);
  5.86:1 on black, AA for body text), `ash` `#8A8A8A` secondary,
  `seam` `#2A2A2A` hairlines, decorative only. No gradients, glows,
  shadows or textures. The terminal-dot motif appears exactly once (the
  404 chrome); motion lines nowhere.
  (2026-10-06: the retired light theme's `ember` `#8A4A1E` — fur
  darkened to hold AA on white — went with it; see dark-only below.)
- **Type:** League Spartan 900 for wordmark, hero, page titles and
  headings (see Fonts above); system stacks elsewhere.
- **Header/surface:** Starlight `logo` is the cat's face in a black
  circle (`src/assets/cat-head.png`, face box (985,235)-(1315,565))
  beside real-text "scoot"; favicon and social card from the same crop
  (`cat-favicon-32.png`, `apple-touch-icon.png`, `og-cat.jpg`).
- **Voice:** a little cheeky in the hero, the section-overview intros,
  and the custom 404 (`src/content/docs/404.md`); reference prose
  unchanged. "compositor", never "window manager"; "color", never the
  British spelling (both enforced by `test-snippets.mjs`).
- **Dark only (maintainer, 2026-10-06).** The site renders the dark
  theme always: no Auto/Light/Dark picker (Starlight's `ThemeSelect`
  overridden to render nothing), `data-theme="dark"` forced before
  first paint with any stale `starlight-theme` stored choice dropped
  (`ThemeProvider` override), the `:root[data-theme='light']` block
  removed from `custom.css`, and code blocks on the dark theme alone
  (`expressiveCode.themes: ['starlight-dark']`). Why: the brand *is* a
  black-ground logo — a light theme could never carry it, only invert
  it (the hero had to stay a black panel on a white page, and the ember
  accent existed solely to hold contrast there). One theme halves every
  visual check and drops the picker script plus the light CSS from every
  page.
