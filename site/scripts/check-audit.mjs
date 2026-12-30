// Build gate: `redpen audit` (links, fragments, ids, metadata, scripts) over
// `dist/`. redpen lets a page run its own scripts only, so ours (the theme
// picker, the sidebar, the tabs, the home page's tour) and what we add to its
// search are taken out of the copy it reads. A page that lacks one of ours that it
// needs fails, and so does any other script.
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { removeTypos } from './patch-search.mjs';

const root = new URL('..', import.meta.url).pathname;
const dist = join(root, 'dist');
const scriptIn = (file) => readFileSync(join(root, file), 'utf8').match(/<script>[\s\S]*?<\/script>/)[0];
const ours = [
  // [the script, the pages that need it]
  [scriptIn('templates/partials/theme-script.html'), () => true],
  [scriptIn('templates/partials/sidebar-script.html'), (html) => html.includes('class="docs-sidebar"')],
  [scriptIn('templates/partials/tabs-script.html'), (html) => html.includes('class="tabs"')],
  [scriptIn('templates/index.html'), (html) => html.includes('class="home-tour"')],
];
const missing = [];
const used = new Set();

const scratch = mkdtempSync(join(tmpdir(), 'scoot-site-audit-'));
try {
  // The design lab is an app of its own, with its own checks.
  cpSync(dist, scratch, { recursive: true, filter: (path) => path !== join(dist, 'lab') });
  for (const file of readdirSync(scratch, { recursive: true }).filter((name) => name.endsWith('.html'))) {
    const path = join(scratch, file);
    let html = readFileSync(path, 'utf8');
    for (const [script, needs] of ours) {
      if (needs(html)) {
        used.add(script);
        if (!html.includes(script)) missing.push(`${file}: lacks our script ${script.slice(0, 60)}...`);
      }
      html = html.replace(script, '');
    }
    writeFileSync(path, html);
  }
  const search = readdirSync(join(scratch, '_assets')).find((name) => /^search\.\w+\.js$/.test(name));
  for (const file of [join('_assets', search), 'search/index.html']) {
    writeFileSync(join(scratch, file), removeTypos(readFileSync(join(scratch, file), 'utf8')));
  }
  const run = spawnSync(process.env.REDPEN ?? 'redpen', ['audit', root, '-o', scratch, '--json'], { encoding: 'utf8' });
  if (run.error) throw run.error;
  const report = JSON.parse(run.stdout);
  const problems = report.error ? [report.error] : report.problems.filter((text) => !text.endsWith('broken link "/lab/"'));
  problems.push(...missing, ...ours.filter(([script]) => !used.has(script)).map(([script]) => `no page needs our script ${script.slice(0, 60)}...`));
  for (const { message, pages } of report.warnings ?? []) console.log(`check-audit: warning: ${message}: ${pages.slice(0, 5).join(', ')}`);
  if (problems.length > 0) {
    console.error('check-audit: FAIL');
    for (const problem of problems) console.error(`  - ${problem}`);
    process.exitCode = 1;
  } else console.log(`check-audit: ok (${report.files} pages, ${report.links_checked} links)`);
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
