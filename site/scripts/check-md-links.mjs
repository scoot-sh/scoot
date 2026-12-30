// Build gate: no built HTML page may link to a raw `.md` twin, and every
// page link must resolve to a page in `dist/`. Run after scripts/build.sh.
//
// The sources write relative `.md` links (good for editors and GitHub) and
// redpen turns them into page addresses in the HTML; the twins and llms.txt
// keep `.md` links for agents. On the HTML side:
//   1. No `href` in any built page ends in `.md` or `.md#…`, but for the
//      `<link rel="alternate">` that names the page's own twin.
//   2. Every page link, relative or from the top of the site, resolves to a
//      page in `dist/` (`/scoot/theming/` -> `dist/scoot/theming/index.html`).
//   3. Every `#fragment` (on a page link, or a bare in-page `#x`) names an
//      `id` in the target page's built HTML, so nothing here derives slugs.
//
// External links and assets (a file extension in the last path segment) are
// out of scope. `/lab/` is checked only in a build that holds the lab.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';

const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return walk(path);
    return entry.name.endsWith('.html') ? [path] : [];
  });

const isExternal = (target) => /^[a-z][a-z0-9+.-]*:/i.test(target);

// Every `id="…"` in a page. A fragment may also match a `name=` anchor in
// browsers, but nothing here emits one, so ids are the whole contract.
const idCache = new Map();
const idsOf = (file) => {
  let ids = idCache.get(file);
  if (!ids) {
    ids = new Set();
    for (const m of readFileSync(file, 'utf8').matchAll(/\sid=(?:"([^"]*)"|'([^']*)')/g)) {
      ids.add(m[1] ?? m[2]);
    }
    idCache.set(file, ids);
  }
  return ids;
};

const decode = (fragment) => {
  try {
    return decodeURIComponent(fragment);
  } catch {
    return fragment;
  }
};

// Returns `{ failures, pages, fragments }` for a built `dist/` tree.
export function checkLinks(dist) {
  const failures = [];
  const fail = (message) => failures.push(message);
  idCache.clear();
  let pages = 0;
  let fragments = 0;
  const checkFragment = (rel, raw, page, fragment) => {
    // `#` and `#top` always scroll to the top of the page.
    if (fragment === '' || fragment === 'top') return;
    fragments += 1;
    if (!idsOf(page).has(decode(fragment))) {
      fail(`${rel}: links ${raw}, but ${page.replace(`${dist}${sep}`, '')} has no #${fragment} anchor`);
    }
  };
  for (const file of walk(dist)) {
    const html = readFileSync(file, 'utf8').replace(/<link rel="alternate"[^>]*>/g, '');
    const dir = dirname(file);
    const rel = file.replace(`${dist}${sep}`, '');
    for (const match of html.matchAll(/href="([^"]*)"/g)) {
      const raw = match[1];
      if (raw.startsWith('#')) {
        checkFragment(rel, raw, file, raw.slice(1));
        continue;
      }
      if (!raw || raw.startsWith('//')) continue;
      if (raw === '/lab/' && !existsSync(join(dist, 'lab'))) continue;
      if (isExternal(raw)) continue;
      const [beforeHash, fragment = ''] = raw.split(/#(.*)/s);
      const pathPart = beforeHash.split('?')[0];
      if (pathPart.endsWith('.md')) {
        fail(`${rel}: links ${raw}, a raw Markdown twin instead of a page`);
        continue;
      }
      // Asset hrefs carry a file extension in the last segment; page links
      // do not (they end in `/`, or are `./`, `../`, `..`).
      const last = pathPart.split('/').pop();
      if (last !== '' && last !== '.' && last !== '..' && last.includes('.')) continue;
      const resolved = pathPart.startsWith('/') ? join(dist, pathPart) : resolve(dir, pathPart || '.');
      const page =
        existsSync(resolved) && statSync(resolved).isDirectory()
          ? join(resolved, 'index.html')
          : `${resolved}.html`;
      if (!existsSync(page)) {
        fail(`${rel}: links ${raw}, which is no page in dist/`);
        continue;
      }
      pages += 1;
      checkFragment(rel, raw, page, fragment);
    }
  }
  return { failures, pages, fragments };
}

// Imported by test-check-md-links.mjs: only run the CLI on a direct run.
if (import.meta.url === `file://${process.argv[1]}`) {
  const dist = join(new URL('..', import.meta.url).pathname, 'dist');
  if (!existsSync(dist)) {
    console.error('check-md-links: FAIL\n  - no dist/ directory (run scripts/build.sh first)');
    process.exit(1);
  }
  const { failures, pages, fragments } = checkLinks(dist);
  if (failures.length > 0) {
    console.error('check-md-links: FAIL');
    for (const failure of failures) console.error(`  - ${failure}`);
    process.exit(1);
  }
  console.log(
    `check-md-links: ok (no .md hrefs in built HTML, ${pages} page links resolve, ${fragments} fragments match an id)`,
  );
}
