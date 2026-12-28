# scoot docs site

Astro Starlight + pnpm, built reproducibly through the flake
(`nix build .#docs-site`). [OUTLINE.md](OUTLINE.md) maps which page
documents what.

The machine-readable surface is `starlight-llms-txt` (pinned): `/llms.txt`,
`/llms-full.txt`, `/llms-small.txt` and one `customSets` bundle per app at
`/_llms-txt/<set>.txt`. It was chosen over the other llms plugins because it
is Starlight-aware and adds no UI chrome. It has no per-page Markdown, so
`src/pages/[...page].md.ts` serves each page's raw body at `/<slug>.md`.

## Add a page

1. Write `src/content/docs/<section>/<slug>.md` in plain Markdown. The `.md`
   twin serves the raw body, so small raw-HTML accents are allowed only
   where Markdown can't do the job, with real links and alt text. Only
   `start/install.mdx` and `start/compose.mdx` are MDX; there, use only
   `Tabs`/`TabItem`, `Steps`, `Aside` and `LinkCard`/`CardGrid` from
   `@astrojs/starlight/components`, which the twin route converts to plain
   Markdown.
2. Add it to its app's `sidebar` group in `astro.config.mjs`, to `promote`
   if it should sort near the top of the bundles, and to that app's
   `customSets` entry. A new app gets a new group and a new set.
3. Lead with the task. Give options as tables (type, default, live reload,
   example), keep snippets copy-paste correct, write symptoms as
   `> **Symptom:** …`, and link concepts and options both ways.
4. Title every `toml` block with its file: ` ```toml title="config.toml"`
   (or `bar.toml`, `notify.toml`, `launch.toml`, `look.toml`, or another
   program's real path). A block that shows something wrong on purpose
   takes ` ```toml unchecked` or ` ```sh unchecked`.
5. Run `pnpm verify` (build plus the gates) before pushing.

The name checks read `cli-help/` (each binary's command words and its
help pages) and `config-keys/` (each file's keys).
`scripts/check-site-copy BIN_DIR` holds both against the built programs,
and CI runs it with the packages (`scoot-blood-all.tests.site`). After
changing a program's help, write its pages anew with
`scripts/check-site-copy --write result/bin` (after `nix build
.#scoot-blood-all`, on Linux). A new command word or key goes into its
list by hand: the check of the first snippet that uses it asks for it.

## Gates

| Command | Fails when |
|---|---|
| `pnpm check` | `llms.txt` misses a page, a `.md` twin is missing or empty, a linked bundle 404s, or an `.mdx` twin keeps JSX, an unclosed wrapper or an unterminated fence |
| `pnpm check-lockfile` | `pnpm-lock.yaml` resolves more than one `@astrojs/markdown-satteri` or `@astrojs/internal-helpers`, so `.mdx` pages would render through a different markdown pipeline from `.md` pages (the `@astrojs/mdx` override in `pnpm-workspace.yaml` says why it is pinned) |
| `pnpm check-md-links` | a built HTML page links a raw `.md` twin, a page link resolves to no page, or a `#fragment` names no `id`. The `.md` → page rewrite runs on `*.html` only, so twins and bundles keep `.md` links for agents |
| `pnpm check-assets` | a CSS `url()` or an HTML `src`/`href`/`srcset`/`poster` names an asset (image, video, font, CSS/JS) missing from `dist/` (Vite exits 0 on a missing font or image, so nothing else catches it) |
| `pnpm test-snippets` | a `toml` block doesn't parse, an `sh` block fails `bash -n`, a scoot command in an `sh` block uses a command word its parent command doesn't take or a long flag its help doesn't list (`cli-help/`), a `toml` block names no file, a `config.toml`, `bar.toml`, `notify.toml`, `launch.toml`, `lock.toml` or `look.toml` block uses a key that file doesn't take (`config-keys/`), or the "color"/"compositor" wording rules break |
| `pnpm test-snippet-names` | the command, flag and key checks regress against their fixtures |
| `pnpm test-mdx-twin` | the MDX-to-Markdown converter regresses against its fixtures |
| `pnpm test-nix` | a `nix` block doesn't parse, or isn't titled with the file it goes in (`flake.nix`, `configuration.nix`, `home.nix`, or `"configuration.nix and home.nix"`) |
| `pnpm test-tour-hero` | the homepage tour (under the hero) stops being a muted, looping, inline video with controls and a poster, gains an `autoplay` attribute (reduced-motion visitors must not get autoplay) or loses `preload="none"`, its inline script plays under reduced motion, before the tour is in view, or after the visitor paused it, loses its WebM-then-MP4 sources, outgrows its size budget (3 MB per video, 250 KB for the poster), or its caption drops the wallpaper credit or the commit in `public/tour/tour.json`. Refresh the tour with `scripts/promo-site-assets.sh` ([how](../dev/promo-shots.md#the-site-and-readme-tour)) |
| `pnpm test-install` | `public/install.sh` (served at `/install.sh`) misbehaves against a fake release tree |

That the documented NixOS and Home Manager configs evaluate is tested in
`nix/tests.nix` ("the documented install configs"); keep it in step with
`start/install.mdx` and the top of `desktop/index.md`.

## Look screenshots

The Theming table (`src/assets/LOOK-preview.webp`, 1280x720), the home
page's look strip (`public/looks/LOOK-480.webp`, 480x270) and the afterglow
desktop shot (`src/assets/afterglow-desktop.webp`, 1920x1080)
are native captures from `scripts/look-preview-shot.sh`. When a look's
wallpaper or the desktop chrome changes, re-shoot both looks and the desktop
shot so they stay consistent. Inside the dev shell (it provides foot,
busctl and dbus-daemon):

```sh
devenv shell -- cargo build -p scoot -p scoot-look -p scootbg -p scootbar -p scootnotify
for look in afterglow linen; do
  SYMBOLS_FONT=/path/to/SymbolsNerdFont-Regular.ttf devenv shell -- sh scripts/look-preview-shot.sh "$look" /tmp/shots
done
```

Encode the previews at WebP q82 and the thumbnails at q80 (the script's
header has the Pillow lines). Encode the desktop shot from
`/tmp/shots/afterglow.png` with `cwebp -q 90 -m 6 -sns 0 -f 0 -segments 2`
and copy it to both paths: Pillow's defaults smear its palette swatches.
Check each alt text in `scoot/theming.md`, `index.md` and `README.md`
against the new picture.

## Nix build

`nix/docs-site.nix` builds offline from the hash-pinned `pnpm-lock.yaml`
and runs the gates. The design lab is built separately
(`nix/design-lab.nix`, so a docs-only change reuses it) and copied to
`dist/lab/`; Pagefind and llms.txt never see it. `pnpm verify` builds
without the lab, so `/lab/` is a dead link under `pnpm preview`; use the
Nix build to see both. The lab's own gates are in
[`lab/README.md`](../lab/README.md#hosted-at-lab).

The package declares MIT, the shipped looks' wallpaper licences and the
Unsplash License of the evergreen screenshots (`NOTICE`), so nixpkgs
counts it unfree. The flake builds it from a package set that allows that
one licence (`nix/lib/allow-unsplash-only.nix`), so `nix build .#docs-site`
needs no `allowUnfree`; any other unfree licence is still refused.

## The domain

`DEPLOY_TARGET` in `astro.config.mjs` sets `site` and `base` together:
`'www'` (today) serves `https://www.scoot.sh/`, `'apex'` the bare domain.
Cloudflare DNS has `www.scoot.sh` as a DNS-only CNAME to
`scoot-sh.github.io`, and the Pages custom domain is `www.scoot.sh`
(`gh api -X PUT repos/scoot-sh/scoot/pages -f cname=www.scoot.sh`).

### Moving to scoot.sh

The bare `scoot.sh` is proxied by Cloudflare, not served by Pages. To
redirect it to `www`, add a Cloudflare redirect rule `scoot.sh/*` →
`https://www.scoot.sh/$1`, or point the apex at GitHub Pages too (GitHub
redirects it to the custom domain); nothing changes here. To serve the site
at the apex instead, switch `DEPLOY_TARGET` to `'apex'` and set the Pages
custom domain to `scoot.sh` with the same `gh api` call. Moving to
Cloudflare Pages later changes only the deploy job and the DNS target.
