// Snippet gate (phase-1 slice of the docs-bar standard): every fenced code
// block in the docs sources must be at least mechanically sound, so no
// example can rot unnoticed.
//
//   - ```toml blocks must parse (smol-toml).
//   - ```sh blocks must pass `bash -n`.
//   - ```nix blocks are skipped: only `nix build` type-checks them, and
//     that runs in CI's docs-site job via the derivation itself.
//   - ```sh/```bash commands that start with a scoot binary use commands
//     and flags its help names; ```toml blocks name their file, and a
//     scoot file's keys are ones it takes (snippet-names.mjs).
//   - Prose must not say "window manager" (repo wording rules: CLAUDE.md).
//     The color spelling is checked repo-wide by scripts/check-repo-rules.
//
// Covers the whole tree (src/content/docs/**/*.{md,mdx}, nested sections
// included): a page the snippet gate never scans is a page whose examples
// can rot unnoticed.
//
// What this does NOT do yet (recorded in the docs-site ticket as the next
// step): execute snippets against a headless scoot. That needs the Linux
// binary beside the site build; the derivation and the CI job are shaped
// for it (both run this script already).
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { parse as parseToml } from 'smol-toml';
import { checkFences, loadHelp, loadKeys } from './snippet-names.mjs';

const root = new URL('..', import.meta.url).pathname;
const contentDir = join(root, 'src', 'content', 'docs');

const failures = [];
const fail = (file, message) => failures.push(`${file}: ${message}`);

const fence = /```(\w+)[^\n]*\n([\s\S]*?)```/g;
const help = loadHelp();
const keys = loadKeys();

// The whole tree, nested sections included (a moved page the gate never
// scans is a page whose examples can rot unnoticed).
const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return walk(path);
    return entry.name.endsWith('.md') || entry.name.endsWith('.mdx')
      ? [path]
      : [];
  });

for (const file of walk(contentDir)) {
  const text = readFileSync(file, 'utf8');
  if (/\bwindow manager\b/i.test(text)) {
    fail(file, 'says "window manager", say "compositor"');
  }
  for (const problem of checkFences(text, help, keys)) fail(file, problem);
  for (const match of text.matchAll(fence)) {
    const [, language, body] = match;
    if (language === 'toml') {
      try {
        parseToml(body);
      } catch (error) {
        fail(file, `unparseable toml block: ${error.message.split('\n')[0]}`);
      }
    } else if (language === 'sh') {
      try {
        execFileSync('bash', ['-n'], { input: body });
      } catch {
        fail(file, 'sh block fails `bash -n`');
      }
    }
  }
}

if (failures.length > 0) {
  console.error('test-snippets: FAIL');
  for (const failure of failures) console.error(`  - ${failure}`);
  process.exit(1);
}
console.log('test-snippets: ok (toml parses, sh syntax-checks, names are real, wording rules hold)');
