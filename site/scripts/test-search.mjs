// Build gate: the search forgives a typo and changes nothing for a query
// without one. Runs the built search script (scripts/search-typos.js is in it)
// on the built index. Run after scripts/build.sh.
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import vm from 'node:vm';

const dist = join(new URL('..', import.meta.url).pathname, 'dist');
const assets = join(dist, '_assets');
const panel = readFileSync(join(assets, readdirSync(assets).find((name) => /^search\.\w+\.js$/.test(name))), 'utf8');
const page = readFileSync(join(dist, 'search/index.html'), 'utf8');
const pages = JSON.parse(readFileSync(join(dist, 'search-index.json'), 'utf8'));

const failures = [];
if (!page.includes('function searchExact(')) failures.push('the search page has no typo search');

const run = vm.runInNewContext(`${panel.replace('export default', 'const panel =')}
;(pages) => { const all = pages.map(prepare); return { fixed: (q) => search(all, q), exact: (q) => searchExact(all, q) }; }`)(pages);
const top = (result) => result.hits.slice(0, 5).map((hit) => hit.item.url);

// [typed, a page that must be among the first five]
for (const [typed, want] of [
  ['notificatons', '/desktop/notifications/'],
  ['keybidnings', '/scoot/keybindings/'],
  ['walpaper', '/scootbg/'],
  ['screnshot', '/desktop/screenshots/'],
  ['bluetoth', '/desktop/network/'],
  ['trobleshooting', '/scoot/troubleshooting/'],
  ['clipbord history', '/desktop/clipboard/'],
  ['thme', '/scoot/theming/'],
  ['keybidn', '/scoot/keybindings/'],
]) {
  if (run.exact(typed).hits.length > 0 && !run.exact(typed).partial) failures.push(`"${typed}" is no typo: some page has it`);
  const got = top(run.fixed(typed));
  if (!got.includes(want)) failures.push(`"${typed}" finds ${got.join(', ') || 'nothing'}, not ${want}`);
}
for (const query of ['install', 'focus ring color', 'scoot msg', 'dp-2', 'wifi']) {
  if (String(top(run.fixed(query))) !== String(top(run.exact(query)))) failures.push(`"${query}" has other results than redpen's own search`);
}
if (String(top(run.fixed('focus-follows-mose'))) !== String(top(run.exact('focus-follows-mouse')))) failures.push('"mose" is not taken for "mouse"');
if (run.fixed('qqqqxxxxzzzz').hits.length > 0) failures.push('nonsense finds pages');

if (failures.length > 0) {
  console.error('test-search: FAIL');
  for (const failure of failures) console.error(`  - ${failure}`);
  process.exit(1);
}
console.log('test-search: ok (typos find their page, other queries as before)');
