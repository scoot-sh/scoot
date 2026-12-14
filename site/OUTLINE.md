# Docs site map

The live structure is the sidebar in `site/astro.config.mjs`; pages live in
`site/src/content/docs/`. One sidebar group per app, each in the same shape
(overview, configure, reference, troubleshooting) so a reader learns it
once. Slugs nest under their app (`/scoot/keybindings/`, with a Markdown
twin at `/scoot/keybindings.md`), and the plugin config has one `llms.txt`
set per group.

## Where a change is documented

| What changed | Page (under `site/src/content/docs/`) |
|---|---|
| Install, first run, composing a desktop | `start/` |
| A compositor config key | `scoot/configure.md` (file, reload, autostart), `layout.md`, `appearance.md`, `outputs.md`, `windows.md`, `xwayland.md`, `backends.md` |
| A keybinding | `scoot/keybindings.md` (and `desktop/keys.md` for the profile keymap) |
| A Wayland protocol | `scoot/protocols.md` |
| An IPC request, action or event | `msg/requests.md`, `msg/actions.md`, `msg/events.md`; socket rules and bounds in `msg/index.md` and `msg/troubleshooting.md` |
| A look, or a look target | `looks/`, `scoot/theming.md`, `reference/look-format.md`, `reference/look-targets.md` |
| A Nix module option of the desktop profile | `desktop/index.md` and the slot's own `desktop/*.md` page |
| A flake output | `reference/nix.md` |
| A scootbar module, key or flag | `scootbar/modules.md`, `scootbar/configure.md`, `scootbar/cli.md` |
| A scootbg command, key or flag | `scootbg/` (`cli.md`, `images.md`, `outputs.md`, `restore.md`, `transitions.md`, `workspaces.md`, `from-url.md`) |
| scootlaunch, scootnotify, scootlock, scootgreet | their own groups |
| Agent and webtop setup | `agents/` |
| A symptom and its fix | the app's `troubleshooting.md`, linked from `troubleshooting/index.md` |
| Releases, versions, packaging, the help contract | `reference/` |

An app gets a group only once it ships. Not published: `dev/` (the
contributor tree), the `docs/*.md` stubs that point at their pages, and the
design guides `docs/scootbar/README.md` and `docs/scootbg/README.md`.

## Brand

The site takes the logo's character (maintainer, 2026-10-06): personality
where people land (the home hero, section intros, the 404), calm reference
pages.

- **Dark only.** No theme picker (`ThemeSelect` renders nothing,
  `ThemeProvider` forces `data-theme="dark"` before first paint), no light
  CSS, code blocks on `starlight-dark`. The brand is a black-ground logo a
  light theme could only invert.
- **Palette:** `night` `#000000`, `paper` `#FFFFFF`, one ginger accent
  `fur` `#CB6F34` (5.86:1 on black), `ash` `#8A8A8A` secondary, `seam`
  `#2A2A2A` hairlines. No gradients, glows, shadows or textures.
- **Type:** League Spartan 900 (OFL 1.1, self-hosted latin subset in
  `src/assets/fonts/`) for the wordmark, hero, titles and headings; system
  stacks for body and code.
- **Art:** the hero is the project logo (`docs/assets/logo.png`) as
  AVIF/WebP sets in `site/public/`; the header logo, favicon and social card
  are crops of the cat's face. Right under the hero, as wide as the content,
  the promo tour plays: a muted video of a real session in the default look
  (`site/public/tour/`, made by `scripts/promo-site-assets.sh`; see
  `dev/promo-shots.md`). It loads and plays on its own only once it scrolls
  into view and when the visitor has not asked for reduced motion, a
  visitor's pause sticks, and its caption credits the wallpaper.
- **Voice:** a little cheeky in the hero, overview intros and 404;
  "compositor", never "window manager" (`test-snippets.mjs` enforces it and
  the "color" spelling).
