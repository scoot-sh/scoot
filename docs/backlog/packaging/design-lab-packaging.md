---
title: "Package the design lab (site /lab and/or local app)"
status: "open"
area: "packaging"
priority: "low"
blocked: null
---

# Package the design lab

Filed 2026-11-29 (user request). Queued under "Later" in
`dev/handoff/2026-11-29-design-push.md`, after the unify and windows work so
the lab reflects the new defaults.

## Routes

- **(a) Static build on the docs site** at `/lab`: built in the site's CI
  with its own path filter, no secrets, and doubles as a public "try the looks" page.
- **(b) Packaged web app:** a Nix package, `scootctl lab` serving the static
  build locally, or a PWA, so users can design looks against their own
  config.

The two are not exclusive.

## Recommendation

Do **(a) first**. The lab is already a static Vite app, the site already has
a CI job and a deploy, and \`ci.yml\` already has a \`lab\` path filter and
job. The work is wiring the lab build into \`nix build .#docs-site\`. Offline
use after first load would need a service worker; it is not a requirement
for (a). (b) then reuses the same build output: `scootctl lab` only needs to
serve it and expose the user's look files, which is the part that needs
design (read-only vs writing back).

## Must not be public

Exclude from the build anything that should not ship: internal notes and
third-party reference assets (none are in \`lab/\` today, but comparison
images such as another product's screenshots must never be added to it). Check
`lab/` for such files before the first deploy and add a build-time check
that fails if one is bundled.

## Progress

- 2026-12-01: done in PR #1025 (branch `claude/lab-on-site`, head
  `c8650060`), reviewed clean (four review rounds, verdicts posted on the
  PR), not merged at the deadline: CI on `c8650060` was still queued.
  Next: wait for CI to go green (the Docs site job proves the re-pinned lab
  pnpm hash), rebase if main moved, re-verify, merge. #1025 resolves this
  entry and files `packaging/local-design-lab`.
