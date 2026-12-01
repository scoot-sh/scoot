---
title: "Site: bump Starlight to 0.43 so .mdx uses astro's markdown pipeline"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Site: bump Starlight to 0.43 so .mdx uses astro's markdown pipeline

Filed 2026-12-01 after the astro 7.4.7 bump (#1017). Serves
**daily-drive** (the docs users read): one markdown pipeline is less to
patch and audit.

## The gap

`site/package.json` pins `@astrojs/starlight` 0.42.5, which pulls
`@astrojs/mdx` 8.0.2. In `site/pnpm-lock.yaml`, mdx 8.0.2 pins
`@astrojs/markdown-satteri` 0.4.2 and `@astrojs/internal-helpers` 0.11.0
exactly, while astro 7.4.7 pins 0.4.7 and 0.13.1. The lockfile carries
both versions of each, and `.mdx` pages render through the older
pipeline. The built site is unaffected today.

Starlight 0.43.x depends on `@astrojs/mdx` `^8.0.3`. mdx 8.1.6 takes
`^0.4.10` and `^0.13.2`, which astro 7.4.13 also takes. Earlier 8.1.x
releases pin exact versions newer than astro 7.4.7's (8.1.5: 0.4.9 and
0.13.2), so they would still leave two copies.

## What to do

Bump `@astrojs/starlight` to 0.43.x, and astro if needed (7.4.13), so the
lockfile resolves one `markdown-satteri` and one `internal-helpers`
(`grep -n "markdown-satteri@" site/pnpm-lock.yaml`). Run `pnpm run
verify` in `site/`. Update `pnpmDeps.hash` in `nix/docs-site.nix` in the
same PR (`scripts/update-pnpm-deps-hash` on Linux; `dev/pnpm-deps-hash.md`),
or the Nix site build fails.

## Not in this ticket

Restyling the site (`site-redesign`).
