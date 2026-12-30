// Build gate: `redpen audit` (links, fragments, ids, metadata, scripts) over
// `dist/`. redpen lets a page run its own scripts only, so our three, the
// theme picker, the tabs and the home page's tour, and what we add to its search are taken
// out of the copy it reads; any other script still fails.
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { removeTypos } from './patch-search.mjs';

const root = new URL('..', import.meta.url).pathname;
const dist = join(root, 'dist');
const scriptIn = (file) => readFileSync(join(root, file), 'utf8').match(/<script>[\s\S]*?<\/script>/)[0];
const ours = [scriptIn('templates/partials/theme-script.html'), scriptIn('templates/partials/tabs-script.html'), scriptIn('templates/index.html')];

const scratch = mkdtempSync(join(tmpdir(), 'scoot-site-audit-'));
try {
  // The design lab is an app of its own, with its own checks.
  cpSync(dist, scratch, { recursive: true, filter: (path) => path !== join(dist, 'lab') });
  for (const file of readdirSync(scratch, { recursive: true }).filter((name) => name.endsWith('.html'))) {
    const path = join(scratch, file);
    writeFileSync(path, ours.reduce((html, script) => html.replace(script, ''), readFileSync(path, 'utf8')));
  }
  const search = readdirSync(join(scratch, '_assets')).find((name) => /^search\.\w+\.js$/.test(name));
  for (const file of [join('_assets', search), 'search/index.html']) {
    writeFileSync(join(scratch, file), removeTypos(readFileSync(join(scratch, file), 'utf8')));
  }
  const run = spawnSync(process.env.REDPEN ?? 'redpen', ['audit', root, '-o', scratch, '--json'], { encoding: 'utf8' });
  if (run.error) throw run.error;
  const report = JSON.parse(run.stdout);
  const problems = report.error ? [report.error] : report.problems.filter((text) => !text.endsWith('broken link "/lab/"'));
  for (const { message, pages } of report.warnings ?? []) console.log(`check-audit: warning: ${message}: ${pages.slice(0, 5).join(', ')}`);
  if (problems.length > 0) {
    console.error('check-audit: FAIL');
    for (const problem of problems) console.error(`  - ${problem}`);
    process.exitCode = 1;
  } else console.log(`check-audit: ok (${report.files} pages, ${report.links_checked} links)`);
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
