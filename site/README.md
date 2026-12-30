# scoot docs site

Markdown built by [redpen](https://use-redpen.dev/docs/), a static site
generator in one binary, reproducibly through the flake
(`nix build .#docs-site`). [OUTLINE.md](OUTLINE.md) maps which page
documents what.

| Where | What |
|---|---|
| `content/docs/` | the pages, one folder per app |
| `content/pages/index.md` | the home page |
| `static/` | served as it is: pictures, fonts, the tour, `install.sh`, the styles |
| `templates/` | the HTML around a page |
| `site.yaml` | the title, the address and what redpen turns on |
| `scripts/build.sh` | the build, and with `--check` every gate |

## Build it

`nix/redpen.nix` pins the redpen release. With it, Node, Python 3.11+, bash
and nix on `PATH`:

```sh
export REDPEN="$(nix build --no-link --print-out-paths .#docs-site.redpen)/bin/redpen"
site/scripts/build.sh --check     # writes site/dist/, then runs the gates
"$REDPEN" serve site              # a preview that reloads as you write
```

The preview has the pages as redpen writes them, without what
`scripts/finish.mjs` adds afterwards: the `/<slug>.md` twins, lazy loading of
the pictures, the phone layout of the wide tables, and the INI colors,
heading links and quotes. The pictures have no sizes there either, as redpen writes
those in a build only. There is no design lab, so `/lab/` is a dead link
there: the Nix build has both.

redpen writes `/llms.txt`, `/llms-full.txt` and one set per app; `finish.mjs`
condenses every page into `/llms-small.txt` and keeps the sets at
`/_llms-txt/<set>.txt` and each page's Markdown at `/<slug>.md`, the addresses
that agents already use. It also colors INI code, and gives headings their
links and prose its typographic quotes (`scripts/polish.mjs`).

## Add a page

1. Write `content/docs/<section>/<slug>.md` in plain Markdown, with this
   front matter:

   ```yaml
   title: Configure scoot
   description: "One sentence, for search results and llms.txt."
   url: /scoot/configure/
   sidebar_label: "Configure"
   order: 2
   ```

   The sidebar, which is also the menu on phones and the home page, is built
   from it: a folder is a group and `order` the place
   in it. A folder's `index.md` also names the group (`section_title`) and
   places it (`section_order`), and says in a few words what it is
   (`section_hint`). A `section_group` there starts a new heading in the menu.
   A new group also needs an icon in `templates/partials/menu-icon.html`.
   The Markdown twin serves the text, so small
   raw-HTML accents are allowed only where Markdown can't do the job, with
   real links and alt text; of the shortcodes use only `steps`, `details`,
   `callout`, `link-card` and `tabs`, which become plain Markdown for agents.
   `tabs` goes around a run of `tab`s. The site remembers the title of the
   reader's pick (`static/js/page.js`). Put no heading in a tab: a link to it
   shows its tab beside the picked one.
2. For a new app, give its folder a name in `SET_NAMES` in
   `scripts/finish.mjs` if its llms set should not have the folder's.
3. Lead with the task. Give options as tables (type, default, live reload,
   example), keep snippets copy-paste correct, write symptoms as
   `> **Symptom:** …`, and link concepts and options both ways.
4. Title every `toml` block with its file: ` ```toml title="config.toml"`
   (or `bar.toml`, `notify.toml`, `launch.toml`, `look.toml`, or another
   program's real path). A block that shows something wrong on purpose
   takes ` ```toml unchecked` or ` ```sh unchecked`.
5. Run `scripts/build.sh --check` before pushing.

Link other pages by file (`../scoot/configure.md#lock`): it works in an
editor, on GitHub and on the site. The home page links by address
(`/scoot/configure/`).

The name checks read `cli-help/` (each binary's command words and its
help pages) and `config-keys/` (each file's keys).
`scripts/check-site-copy BIN_DIR` holds both against the built programs,
and CI runs it with the packages (`scoot-blood-all.tests.site`). After
changing a program's help, write its pages anew with
`scripts/check-site-copy --write result/bin` (after `nix build
.#scoot-blood-all`, on Linux). A new command word or key goes into its
list by hand: the check of the first snippet that uses it asks for it.

## Gates

`scripts/build.sh --check` runs these over `dist/`; the last two run on their
own in CI's docs-site job.

| Script | Fails when |
|---|---|
| `check-audit` | `redpen audit` finds a dead link, a missing fragment, a repeated `id`, a page without its metadata, or a script that is neither redpen's nor in `allowed_scripts` (`site.yaml`), or a page lacks one of ours (`static/js/`) that it needs |
| `check-llms` | `llms.txt` misses a page or a set, a `.md` twin is missing, empty or keeps a shortcode, or a linked bundle 404s |
| `check-md-links` | a built HTML page links a raw `.md` twin, a page link resolves to no page, or a `#fragment` names no `id`. Twins and bundles keep `.md` links for agents |
| `check-assets` | a CSS `url()` or an HTML `src`/`href`/`srcset`/`poster` names an asset (image, video, font, CSS/JS) missing from `dist/`, the lab's included |
| `test-snippets` | a `toml` block doesn't parse, an `sh` block fails `bash -n`, a scoot command in an `sh` block uses a command word its parent command doesn't take or a long flag its help doesn't list (`cli-help/`), a `toml` block names no file, a `config.toml`, `bar.toml`, `notify.toml`, `launch.toml`, `lock.toml` or `look.toml` block uses a key that file doesn't take (`config-keys/`), or the "color"/"compositor" wording rules break |
| `test-snippet-names` | the command, flag and key checks regress against their fixtures |
| `check-nix` | a `nix` block doesn't parse, or isn't titled with the file it goes in (`flake.nix`, `configuration.nix`, `home.nix`, or `"configuration.nix and home.nix"`) |
| `test-tour-hero` | the homepage tour (under the hero) stops being a muted, looping, inline video with controls and a poster, gains an `autoplay` attribute (reduced-motion visitors must not get autoplay) or loses `preload="none"`, its script plays under reduced motion, before the tour is in view, or after the visitor paused it, loses its WebM-then-MP4 sources, outgrows its size budget (3 MB per video, 250 KB for the poster), or its caption drops the wallpaper credit or the commit in `static/tour/tour.json`. Refresh the tour with `scripts/promo-site-assets.sh` ([how](../dev/promo-shots.md#the-site-and-readme-tour)) |
| `test-search` | a typo doesn't find its page, or a word that some page has is taken for a typo |
| `test-polish` | the coloring, heading links or quotes regress |
| `test-page-script` | `static/js/page.js` fails on one of the runs that a page gives it |
| `test-install` | `static/install.sh` (served at `/install.sh`) misbehaves against a fake release tree |
| `look-tokens.py --check`, `test-look-tokens.py` | the colors are not the looks' (see [Brand](OUTLINE.md#brand)) |

That the documented NixOS and Home Manager configs evaluate is tested in
`nix/tests.nix` ("the documented install configs"); keep it in step with
`start/install.md` and the top of `desktop/index.md`.

## Pictures

A `.webp` beside a `.png` of the same name in `static/images/` is what
browsers get; the page names the PNG. After replacing a PNG, write its WebP
again (`cwebp -q 80`) or delete it.

## Look screenshots

The Theming table (`static/images/LOOK-preview.webp`, 1280x720), the home
page's look strip (`static/looks/LOOK-480.webp`, 480x270) and the afterglow
desktop shot (`static/images/afterglow-desktop.webp`, 1920x1080)
are native captures from `scripts/look-preview-shot.sh`. When a look's
wallpaper or the desktop chrome changes, re-shoot both looks and the desktop
shot so they stay consistent. Inside the dev shell (it provides foot,
busctl and dbus-daemon):

```sh
nix build .#scoot-blood-all   # result/bin, which the script takes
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

`nix/docs-site.nix` runs `scripts/build.sh --check` offline. The design lab is
built separately (`nix/design-lab.nix`, so a docs-only change reuses it) and
copied to `dist/lab/` after redpen has run: neither the search nor llms.txt
sees it. The lab's own gates are in
[`lab/README.md`](../lab/README.md#hosted-at-lab).

The package declares MIT, the shipped looks' wallpaper licences and the
Unsplash License of the evergreen screenshots (`NOTICE`), so nixpkgs
counts it unfree. The flake builds it from a package set that allows that
one licence (`nix/lib/allow-unsplash-only.nix`), so `nix build .#docs-site`
needs no `allowUnfree`; any other unfree licence is still refused.

## Update redpen

Change `version` and `hash` in `nix/redpen.nix`, then read what changed in
redpen's theme with `"$REDPEN" update-theme site --diff --all`. Don't
`--apply` it: redpen 0.15 gave its theme a new look, and `static/style.css`
stays at 0.14's, which `static/site.css` builds scoot's look on. Take over by
hand what we need.

## The domain

`base_url` in `site.yaml` is the address the site is served at, today
`https://www.scoot.sh`.
Cloudflare DNS has `www.scoot.sh` as a DNS-only CNAME to
`scoot-sh.github.io`, and the Pages custom domain is `www.scoot.sh`
(`gh api -X PUT repos/scoot-sh/scoot/pages -f cname=www.scoot.sh`).

### Moving to scoot.sh

The bare `scoot.sh` is proxied by Cloudflare, not served by Pages. To
redirect it to `www`, add a Cloudflare redirect rule `scoot.sh/*` →
`https://www.scoot.sh/$1`, or point the apex at GitHub Pages too (GitHub
redirects it to the custom domain); nothing changes here. To serve the site
at the apex instead, change `base_url` to `https://scoot.sh` and set the Pages
custom domain to `scoot.sh` with the same `gh api` call. Moving to
Cloudflare Pages later changes only the deploy job and the DNS target.
