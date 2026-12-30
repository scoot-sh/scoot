// What redpen leaves to us, done to `dist/` after `redpen build`:
//
//   - each page's Markdown at `/<slug>.md`, beside redpen's own copy at
//     `/<slug>/index.md`: with the title and description on top, `<kbd>` as
//     backticked keys, and links that lead to the other pages' Markdown;
//   - the per-app llms sets under the names they have always had
//     (`/_llms-txt/scoot.txt`, not `docs-scoot.txt`);
//   - `/llms-small.txt`: every page, condensed (redpen's own holds only their
//     titles and descriptions);
//   - a search that forgives typos (scripts/search-typos.js);
//   - the menu's list of pages on the pages that are no docs;
//   - lazy loading of the pictures in the text;
//   - color in Nix and INI code, a link on each heading, typographic quotes
//     (scripts/polish.mjs);
//   - `<wbr>` and card labels in the HTML (scripts/wbr-code.mjs).
//
// Run it once per build: scripts/build.sh does.
import { existsSync, readFileSync, readdirSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { addTypos } from './patch-search.mjs';
import { highlight, linkHeadings, typeset } from './polish.mjs';
import { insertCardLabels, insertWbr } from './wbr-code.mjs';

const dist = join(new URL('..', import.meta.url).pathname, 'dist');
const edit = (file, change) => {
  const before = readFileSync(file, 'utf8');
  const after = change(before);
  if (after !== before) writeFileSync(file, after);
};
const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory() ? walk(join(dir, entry.name)) : [join(dir, entry.name)],
  );

const pages = JSON.parse(readFileSync(join(dist, 'search-index.json'), 'utf8'));
// The home page is in no search index.
const home = readFileSync(join(dist, '..', 'content/pages/index.md'), 'utf8');
const field = (name) => home.match(new RegExp(`^${name}: "?(.*?)"?$`, 'm'))[1];
pages.push({ url: '/', title: field('title'), description: field('description') });

const twinOf = (url) => (url === '/' ? '/index.md' : `${url.slice(0, -1)}.md`);
const known = new Set(pages.map((page) => page.url).filter((url) => existsSync(join(dist, url, 'index.md'))));

// Fenced code stays as it is.
const outsideFences = (text, change) =>
  text
    .split(/(^ *```[\s\S]*?^ *```$)/m)
    .map((part, i) => (i % 2 ? part : change(part)))
    .join('');
const forAgents = (text) =>
  outsideFences(text, (prose) =>
    prose
      .replace(/<kbd>(.*?)<\/kbd>/g, '`$1`')
      .replace(/\]\((\/[^)#\s]*)(#[^)\s]*)?\)/g, (link, url, hash = '') =>
        known.has(url) ? `](${twinOf(url)}${hash})` : link,
      ),
  );

// A page for a small context: its words, code and tables, no pictures, link
// addresses, HTML tags, table padding or blank lines. Code keeps its text.
const condense = (text) =>
  outsideFences(text, (prose) =>
    prose
      .replace(/<!--[\s\S]*?-->/g, '')
      .replace(/(`+)[\s\S]*?\1|!\[[^\]]*\]\([^)]*\)|<\/?[a-z][^<>]*>/g, (all, code) => (code ? all : ''))
      .replace(/\[((?:`[^`]*`|[^[\]`])+)\]\([^)\s]*\)/g, '$1')
      .replace(/^\|.*\|$/gm, (row) => row.replace(/ *(?<!\\)\| */g, '|').replace(/-{3,}/g, '-'))
      .replace(/[ \t]+$/gm, '')
      .replace(/\n{2,}/g, '\n'),
  );

const small = [];
for (const { url, title, description } of pages) {
  if (!known.has(url)) continue;
  const copy = join(dist, url, 'index.md');
  const text = `# ${title}\n\n${description}\n\n${forAgents(readFileSync(copy, 'utf8')).trim()}\n`;
  writeFileSync(copy, text);
  writeFileSync(join(dist, twinOf(url)), text);
  small.push(condense(text));
}
const siteName = readFileSync(join(dist, 'llms.txt'), 'utf8').match(/^# (.*)$/m)[1];
writeFileSync(
  join(dist, 'llms-small.txt'),
  `# ${siteName}, condensed\n\nEvery page without its pictures and link addresses. Those are in /llms-full.txt.\n\n${small.join('\n')}`,
);

// Where a set's name was made from its label and that is not the folder's.
const SET_NAMES = { desktop: 'the-scoot-desktop', msg: 'scoot-msg--ipc', agents: 'agents--webtop' };
const setName = (slug) => SET_NAMES[slug] ?? slug;
const sets = join(dist, '_llms-txt');
for (const file of readdirSync(sets)) {
  const slug = file.match(/^docs-(.*)\.txt$/)?.[1];
  if (!slug) continue;
  edit(join(sets, file), forAgents);
  renameSync(join(sets, file), join(sets, `${setName(slug)}.txt`));
}
// The home page stands first in the sidebar's first group, so in its set too.
edit(join(sets, 'start.txt'), (text) => `${text.trimEnd()}\n\n${readFileSync(join(dist, 'index.md'), 'utf8')}`);
edit(join(dist, 'llms-full.txt'), forAgents);
for (const file of ['llms.txt', 'llms-full.txt']) {
  edit(join(dist, file), (text) =>
    text
      .replace(/_llms-txt\/docs-([\w-]+)\.txt/g, (_, slug) => `_llms-txt/${setName(slug)}.txt`)
      .replace(/^## Posts\n\n(?:- )?No posts yet\.\n\n/m, ''),
  );
}

const counts = { menus: 0, images: 0, code: 0, headings: 0, spans: 0, tables: 0 };
// Pictures below the header load as they come near, unless they say otherwise. redpen writes their
// sizes, but for some files (a PNG with an eXIf chunk, an SVG without one) and some tags (a class).
const lazyImages = (html) => {
  let count = 0;
  const text = html.indexOf('</header>');
  const out = html.slice(text).replace(/<img (?![^>]* fetchpriority=)[^>]*>/g, (tag) => {
    count++;
    if (!/ width="?\d/.test(tag) || !/ height="?\d/.test(tag)) throw new Error(`finish: no width and height, so write them: ${tag}`);
    const lacks = ['loading="lazy"', 'decoding="async"'].filter((text) => !tag.includes(` ${text.split('=')[0]}=`));
    return tag.replace('<img', ['<img', ...lacks].join(' '));
  });
  return { html: html.slice(0, text) + out, count };
};

// The menu as it is on the list of all pages, which is in none of its groups. The home page is
// "What is scoot", in the first one.
const MENU = /<nav class="docs-nav"[^>]*>([\s\S]*?)<\/nav>/;
const menu = readFileSync(join(dist, 'docs/index.html'), 'utf8').match(MENU)[0];
const homeMenu = menu.replace('<details class="docs-nav-section">', '<details class="docs-nav-section" open>').replace('href="/">', 'href="/" aria-current="page">');
if (!homeMenu.includes('open>') || !homeMenu.includes('aria-current')) throw new Error('finish: the home page is not found in its menu');
const fillMenu = (html, file) => {
  let count = 0;
  const out = html.replace(MENU, (nav, list) => {
    if (list.trim()) return nav;
    count++;
    return file === join(dist, 'index.html') ? homeMenu : menu;
  });
  return { html: out, count };
};

edit(join(dist, 'search/index.html'), addTypos);
// It keeps redpen's name for it, which `redpen audit` holds every page to.
// GitHub Pages lets a browser keep a file for minutes, so none goes stale.
const assets = join(dist, '_assets');
edit(join(assets, readdirSync(assets).find((name) => /^search\.\w+\.js$/.test(name))), addTypos);

const step = (name, { html, count }) => {
  counts[name] += count;
  return html;
};
for (const file of walk(dist).filter((path) => path.endsWith('.html'))) {
  edit(file, (page) => {
    let html = step('menus', fillMenu(page, file));
    html = step('images', lazyImages(html));
    html = step('code', highlight(html));
    html = step('headings', linkHeadings(html));
    html = step('spans', insertWbr(typeset(html)));
    return step('tables', insertCardLabels(html));
  });
}
// A step that finds nothing no longer fits the HTML that redpen writes.
for (const [name, count] of Object.entries(counts)) if (count === 0) throw new Error(`finish: no ${name} found in dist/`);
console.log(`finish: ${known.size} pages as Markdown; ${Object.entries(counts).map(([name, count]) => `${count} ${name}`).join(', ')}`);
