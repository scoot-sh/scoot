// Build gate: `redpen audit` (links, fragments, ids, metadata, scripts) over
// `dist/`. redpen holds its search to its own bytes, so what we add to that
// is taken out of the copy it reads. Our own scripts are in `allowed_scripts`
// (site.yaml); a page that lacks one that it needs fails here.
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { removeTypos } from './patch-search.mjs';

const root = new URL('..', import.meta.url).pathname;
const dist = join(root, 'dist');
const ours = {
  // Our script: the pages that need it.
  theme: () => true,
  sidebar: (html) => html.includes('class="docs-sidebar"'),
  tabs: (html) => html.includes('class="tabs"'),
  tour: (html) => html.includes('class="home-tour"'),
};
const missing = [];
const used = new Set();

const scratch = mkdtempSync(join(tmpdir(), 'scoot-site-audit-'));
try {
  // The design lab is an app of its own, with its own checks.
  cpSync(dist, scratch, { recursive: true, filter: (path) => path !== join(dist, 'lab') });
  for (const file of readdirSync(scratch, { recursive: true }).filter((name) => name.endsWith('.html'))) {
    const html = readFileSync(join(scratch, file), 'utf8');
    for (const name of Object.keys(ours).filter((key) => ours[key](html))) {
      used.add(name);
      if (!html.includes(`<script src="/js/${name}.js"`)) missing.push(`${file}: does not load js/${name}.js`);
    }
  }
  const search = readdirSync(join(scratch, '_assets')).find((name) => /^search\.\w+\.js$/.test(name));
  for (const file of [join('_assets', search), 'search/index.html']) {
    writeFileSync(join(scratch, file), removeTypos(readFileSync(join(scratch, file), 'utf8')));
  }
  const run = spawnSync(process.env.REDPEN ?? 'redpen', ['audit', root, '-o', scratch, '--json'], { encoding: 'utf8' });
  if (run.error) throw run.error;
  const report = JSON.parse(run.stdout);
  const problems = report.error ? [report.error] : report.problems.filter((text) => !text.endsWith('broken link "/lab/"'));
  problems.push(...missing, ...Object.keys(ours).filter((name) => !used.has(name)).map((name) => `no page needs js/${name}.js`));
  for (const { message, pages } of report.warnings ?? []) console.log(`check-audit: warning: ${message}: ${pages.slice(0, 5).join(', ')}`);
  if (problems.length > 0) {
    console.error('check-audit: FAIL');
    for (const problem of problems) console.error(`  - ${problem}`);
    process.exitCode = 1;
  } else console.log(`check-audit: ok (${report.files} pages, ${report.links_checked} links)`);
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
