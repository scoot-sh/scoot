// Lockfile gate: `pnpm-lock.yaml` must resolve exactly one version of each
// package below. Two copies of astro's markdown packages mean `.mdx` pages
// (compiled by `@astrojs/mdx`, which Starlight pulls in) render through a
// different markdown pipeline from `.md` pages (compiled by astro itself).
// Runs in `pnpm run verify` and in the nix `docs-site` derivation.
//
// `node ./scripts/check-lockfile.mjs [lockfile]` checks another lockfile,
// which is how a reviewer sees it fail on an old one.
import { readFileSync } from 'node:fs';

const single = ['@astrojs/markdown-satteri', '@astrojs/internal-helpers'];

const path = process.argv[2] ?? new URL('../pnpm-lock.yaml', import.meta.url).pathname;
const lock = readFileSync(path, 'utf8');

const failures = [];
for (const name of single) {
  // Package keys sit two spaces in, under `packages:` and `snapshots:`:
  //   '@astrojs/markdown-satteri@0.4.7':
  //   '@astrojs/mdx@8.1.6(@astrojs/markdown-satteri@0.4.10)(...)':
  // Only the first form names a resolved version of `name`.
  const escaped = name.replace(/[/@.-]/g, (c) => `\\${c}`);
  const key = new RegExp(`^  '${escaped}@([^'(]+)(?:\\([^']*\\))?':$`, 'gm');
  const versions = new Set([...lock.matchAll(key)].map((m) => m[1]));
  if (versions.size === 0) {
    failures.push(`${name}: not in the lockfile (renamed? update this check)`);
  } else if (versions.size > 1) {
    failures.push(`${name}: ${versions.size} versions (${[...versions].sort().join(', ')}); want one`);
  }
}

if (failures.length > 0) {
  console.error(`check-lockfile: FAIL (${path})`);
  for (const f of failures) console.error(`  - ${f}`);
  process.exit(1);
}
console.log(`check-lockfile: ok (${single.join(', ')}: one version each)`);
