// Build gate: fails if the llms surface misses a page. Run after
// scripts/build.sh. redpen writes the bundles; scripts/finish.mjs writes the
// per-page `.md` twins and names the per-app sets. This checks, against
// `dist/` and the sources:
//   1. All three bundles exist, and `llms.txt` links the other two and
//      every per-app set.
//   2. Every page (content/**/*.md) appears in `llms-full.txt` AND
//      `llms-small.txt`, by its frontmatter title.
//   3. Every page's `.md` twin exists in `dist/` at its nested path
//      (`scoot/keybindings` -> `dist/scoot/keybindings.md`), opens with the
//      page's title and holds no shortcode tag.
//   4. Every relative `.md` link in a source page names a page in the tree,
//      so it also works in an editor and on GitHub; every root-absolute
//      `.md` or `.txt` link, there and in the bundles, twins and sets, names a file
//      in `dist/`.
//   5. Every per-app set holds at least one page.
import {
  existsSync,
  readFileSync,
  readdirSync,
} from 'node:fs';
import { dirname, join, resolve } from 'node:path';

const root = new URL('..', import.meta.url).pathname;
const dist = join(root, 'dist');
const contentDir = join(root, 'content');

const failures = [];
const fail = (message) => failures.push(message);

const bundles = ['llms.txt', 'llms-full.txt', 'llms-small.txt'];
for (const bundle of bundles) {
  if (!existsSync(join(dist, bundle))) {
    fail(`missing bundle: dist/${bundle}`);
  }
}

const read = (file) =>
  existsSync(join(dist, file)) ? readFileSync(join(dist, file), 'utf8') : '';

const llms = read('llms.txt');
const full = read('llms-full.txt');
const small = read('llms-small.txt');

const sets = readdirSync(join(dist, '_llms-txt')).map((file) => `_llms-txt/${file}`);
for (const file of ['llms-full.txt', 'llms-small.txt', ...sets]) {
  if (llms && !llms.includes(`/${file}`)) {
    fail(`llms.txt does not link /${file}`);
  }
}

// Every page. The slug is the source path under content/docs or
// content/pages, minus `.md` (`scoot/keybindings.md` -> `scoot/keybindings`).
const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return walk(path);
    return entry.name.endsWith('.md') ? [path] : [];
  });

const pages = walk(contentDir).map((file) => {
  const text = readFileSync(file, 'utf8');
  const frontmatter = text.match(/^---\n([\s\S]*?)\n---\n/);
  const title =
    frontmatter?.[1].match(/^title:\s*(.+)$/m)?.[1].trim().replace(/^"(.*)"$/, '$1') ?? file;
  const slug = file.slice(contentDir.length + 1).replace(/^(docs|pages)\//, '').replace(/(.)\/index\.md$/, '$1').replace(/\.md$/, '');
  return { file, slug, title, text };
});

// Absolute `.md` / `.txt` links inside the built bundles and sets must
// resolve to a file in `dist/` (page-relative prose links are covered at
// their source, above, where the base is known).
const checkDistLinks = (name, body) => {
  for (const match of body.matchAll(/\]\((\/[^)]+)\)/g)) {
    const target = match[1].split('#')[0];
    if (target.endsWith('.md') || target.endsWith('.txt')) {
      if (!existsSync(join(dist, target))) {
        fail(`${name} links ${target}, which has no file in dist/`);
      }
    }
  }
};

for (const page of pages) {
  for (const [name, body] of [
    ['llms-full.txt', full],
    ['llms-small.txt', small],
  ]) {
    if (body && !body.includes(`# ${page.title}\n`) && !body.includes(`# [${page.title}](`)) {
      fail(`${name} misses page "${page.title}" (${page.slug})`);
    }
  }
  const twinFile = join(dist, `${page.slug}.md`);
  if (!existsSync(twinFile)) {
    fail(`missing per-page twin: dist/${page.slug}.md`);
  } else {
    const twin = readFileSync(twinFile, 'utf8');
    if (!twin.startsWith(`# ${page.title}\n`)) fail(`dist/${page.slug}.md does not open with its title`);
    if (twin.includes('{{<')) fail(`dist/${page.slug}.md holds a shortcode tag`);
    checkDistLinks(`${page.slug}.md`, twin);
  }
}

// Source-level link check: every `.md` / `.txt` link in every page must
// resolve — page-relative links against the page's own directory (so the
// linked twin exists), root-absolute links against `dist/`. External
// URLs and pure `#anchor` links are skipped.
const isExternal = (target) => /^[a-z][a-z0-9+.-]*:/i.test(target);

for (const page of pages) {
  const dir = dirname(page.file);
  for (const match of page.text.matchAll(/\]\(([^)]+)\)/g)) {
    const raw = match[1].split('#')[0].trim();
    if (!raw || isExternal(raw) || raw.startsWith('#')) continue;
    const base = raw.split('?')[0];
    if (!base.endsWith('.md') && !base.endsWith('.txt')) continue;
    if (base.startsWith('/')) {
      if (!existsSync(join(dist, base))) {
        fail(`${page.slug}: links ${raw}, which has no file in dist/`);
      }
    } else {
      if (!existsSync(resolve(dir, base))) {
        fail(`${page.slug}: links ${match[1]}, which is no page in the tree`);
      }
    }
  }
}

for (const [name, body] of [
  ['llms.txt', llms],
  ['llms-full.txt', full],
  ['llms-small.txt', small],
]) {
  if (body) checkDistLinks(name, body);
}

if (existsSync(join(dist, '_llms-txt'))) {
  for (const file of readdirSync(join(dist, '_llms-txt'))) {
    if (!file.endsWith('.txt')) continue;
    const setBody = readFileSync(join(dist, '_llms-txt', file), 'utf8');
    checkDistLinks(`_llms-txt/${file}`, setBody);
    // A set that holds no pageis a silent lie (wrong `paths`):
    // every set file must carry at least one page heading.
    if (!setBody.match(/^# .+/m)) {
      fail(`_llms-txt/${file} holds no page`);
    }
  }
}

if (failures.length > 0) {
  console.error('check-llms: FAIL');
  for (const failure of failures) console.error(`  - ${failure}`);
  process.exit(1);
}
console.log(
  `check-llms: ok (${pages.length} pages in both bundles with twins: ${pages.map((page) => page.slug).join(', ')})`,
);
