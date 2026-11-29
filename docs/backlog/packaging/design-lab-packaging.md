---
title: "Package the design lab (site /lab and/or local app)"
status: "open"
area: "packaging"
priority: "low"
blocked: null
---

# Package the design lab

Filed 2026-11-29 (user request). Design push item 7, after the unify and
windows work so the lab reflects the new defaults.

## Routes

- **(a) Static build on the docs site** at `/lab`: built in the site's CI
  with its own path filter, no secrets, works offline once loaded, and
  doubles as a public "try the looks" page.
- **(b) Packaged web app:** a Nix package, `scootctl lab` serving the static
  build locally, or a PWA, so users can design looks against their own
  config.

The two are not exclusive.

## Recommendation

Do **(a) first**. The lab is already a static Vite app, the site already has
a CI job and a deploy, and a path filter keeps it from running on unrelated
changes. (b) then reuses the same build output: `scootctl lab` only needs to
serve it and expose the user's look files, which is the part that needs
design (read-only vs writing back).

## Must not be public

Exclude from the build anything that should not ship: internal notes and
third-party reference assets (for example Hokum's og image used for
side-by-side comparison, and any screenshots of other products). Check
`lab/` for such files before the first deploy and add a build-time check
that fails if one is bundled.
