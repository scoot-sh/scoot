// Build gate: `redpen audit` (links, fragments, ids, metadata, scripts) over
// `dist/`. Our own scripts are in `allowed_scripts`
// (site.yaml); a page that lacks one that it needs fails here.
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const root = new URL('..', import.meta.url).pathname;
const dist = join(root, 'dist');
const needed = {
  // What a page must hold: the pages that need it. The tag of a script of ours stands here whole, as
  // `defer` would let the page show first.
  '<script src="/js/page.js" data-run="theme"></script>': () => true,
  '<script src="/js/page.js" data-run="menu"></script>': () => true,
  '<script src="/js/page.js" data-run="tabs"></script>': (html) => html.includes('class="tabs"'),
  // What that script looks for in redpen's tabs.
  '<div class="tab"><input type="radio"': (html) => html.includes('class="tabs"'),
  // The home page's own place in the menu.
  '<a class="docs-nav-link" href="/" aria-current="page">': (html) => html.includes('class="home-tour"'),
  '<details class="docs-nav-section" open>': (html) => html.includes('class="home-tour"'),
  '<script src="/js/tour.js" defer></script>': (html) => html.includes('class="home-tour"'),
};
const missing = [];
const used = new Set();

const scratch = mkdtempSync(join(tmpdir(), 'scoot-site-audit-'));
try {
  // The design lab is an app of its own, with its own checks.
  cpSync(dist, scratch, { recursive: true, filter: (path) => path !== join(dist, 'lab') });
  for (const file of readdirSync(scratch, { recursive: true }).filter((name) => name.endsWith('.html'))) {
    const html = readFileSync(join(scratch, file), 'utf8');
    for (const tag of Object.keys(needed).filter((key) => needed[key](html))) {
      used.add(tag);
      if (!html.includes(tag)) missing.push(`${file}: lacks ${tag}`);
    }
    for (const [, id] of html.matchAll(/ popovertarget="([^"]*)"/g)) {
      if (!new RegExp(`<[^>]* id="${id}"[^>]* popover[ >]`).test(html)) missing.push(`${file}: a button opens #${id}, which is no popover here`);
    }
    if (html.split('class="docs-nav-link"').length < 50) missing.push(`${file}: its menu lacks pages`);
    if (/<small><\/small>|aria-hidden="true"><\/svg>/.test(html)) missing.push(`${file}: an app in the menu has no hint (section_hint) or icon (partials/menu-icon.html)`);
  }
  const run = spawnSync(process.env.REDPEN ?? 'redpen', ['audit', root, '-o', scratch, '--json'], { encoding: 'utf8' });
  if (run.error) throw run.error;
  const report = JSON.parse(run.stdout);
  const problems = report.error ? [report.error] : report.problems.filter((text) => !text.endsWith('broken link "/lab/"'));
  problems.push(...missing, ...Object.keys(needed).filter((tag) => !used.has(tag)).map((tag) => `no page needs ${tag}`));
  for (const { message, pages } of report.warnings ?? []) console.log(`check-audit: warning: ${message}: ${pages.slice(0, 5).join(', ')}`);
  if (problems.length > 0) {
    console.error('check-audit: FAIL');
    for (const problem of problems) console.error(`  - ${problem}`);
    process.exitCode = 1;
  } else console.log(`check-audit: ok (${report.files} pages, ${report.links_checked} links)`);
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
