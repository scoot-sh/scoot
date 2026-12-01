---
title: "Site: verify search ranking in a browser; descriptive preview alts"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
---

# Site: verify search ranking in a browser; descriptive preview alts

Filed 2026-10-22 (W48 docs-site UX pass). Serves **computer use**:
agents reach the docs through search and through the llms.txt sets, so
the top queries must land on the right page.

## The gap

1. Search ranking unverified. Every one of the top 10 queries
   (`install`, `docker`, `config`, `keybindings`, `looks`,
   `wallpaper`, `notifications`, `launcher`, `ipc`, `nix`) matches
   content on the expected page (checked by grep over
   `site/src/content/docs` in W48: `install` → `start/install.mdx`,
   `docker` → install + `agents/webtop.md`, `wallpaper` →
   `scootbg/**`, etc.), and Pagefind builds clean, but ranking was
   never checked in a real browser — W48 had no browser tools, only
   headless Lighthouse. If any query misses, the fix is Pagefind
   `synonyms`/`keywords`, not new prose.
2. Weak alt text (left alone in W48: the look/theming pages belong to
   W47's in-flight edit). `site/src/content/docs/scoot/theming.md`
   uses bare look names as alt (`![ginger-night]`, `![music-desk]`,
   …) while every other preview on the site describes the picture
   (e.g. the Looks strip on `index.md`). Also confirm the hero image
   carries explicit `width`/`height` (it ships `fetchpriority="high"`
   but no dimensions in the markup W48 read — the front page is
   frozen post-#720, so verify first, then decide).

## Progress

- Part 2, done 2026-11-07: the five previews in `scoot/theming.md` now
  carry alts that describe each picture (checked against the images).
  The hero image's `<img>` in the `index.md` frontmatter still has no
  `width`/`height` (the file is 960x640). Left as is: the front page is
  frozen post-#720, and with `.hero-art img { width: auto; max-height:
  42vh }` at desktop widths the change could not be judged without a
  browser. Add `width="960" height="640"` once it can be checked at
  both widths.
- Part 1 (search ranking in a real browser): still open.

## What to do

Drive the built site in a real browser at desktop and phone widths,
type each of the 10 queries into search, and record which page ranks
first. Fix misses with the smallest lever (frontmatter keywords,
a heading that names the thing, Pagefind synonyms). Give the five
theming previews descriptive alts matching the Looks-strip style.
Re-run `pnpm verify` and Lighthouse after.

## Not in this ticket

New search infrastructure or a new JS dependency — Pagefind ships
with Starlight; lightweight is a product value.

## Resolution (2026-12-01, PR #1026)

Part 1: the built site driven with Playwright through Starlight's search
dialog at 1440x900 and on an iPhone 13 profile. Before, `looks` ranked the
home page first (titled by its tagline, 210 words, so Pagefind's
short-page bias won) and `wallpaper` put the scootbg overview 7th. Two
levers: `pagefind: false` on the home page (it duplicates other pages;
the install page carries the same `docker run` line) and the scootbg
overview's title naming wallpapers (`scootbg wallpaper overview`). After,
all ten queries put the expected page first at both widths: install,
docker → `/start/install/`; config → `/scoot/configure/`; keybindings →
`/scoot/keybindings/`; looks → `/looks/`; wallpaper → `/scootbg/`;
notifications → `/desktop/notifications/`; launcher → `/desktop/launcher/`;
ipc → `/msg/`; nix → `/reference/nix/`.

Part 2's hero check: `width="960" height="640"` added. With the hero image
held back 1.5 s, phone CLS went 0.2264 → 0 (three runs each) and desktop
stayed 0.155/0.208 either way (the desktop rule's `width: auto` leaves no box
before load); final boxes and after-load screenshots are identical.
Lighthouse 13.6: 100 in every category before and after; `unsized-images`
0.5 → 1.
