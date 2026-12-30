// Build gate: static/js/page.js runs once for each of its tags, all in one page, so every run after
// the first has to work beside the ones before it. Runs it as a browser does, against a stub page.
import { readFileSync } from 'node:fs';
import { createContext, runInContext } from 'node:vm';

const code = readFileSync(new URL('../static/js/page.js', import.meta.url), 'utf8');
const box = (top) => ({ getBoundingClientRect: () => ({ top }) });
const sidebar = { ...box(50), scrollHeight: 3000, clientHeight: 600, scrollTop: 0, querySelector: () => box(1250) };
const root = { dataset: {} };
const asked = [];
const page = createContext({
  localStorage: { getItem: () => 'light' },
  addEventListener() {},
  document: {
    documentElement: root,
    currentScript: { dataset: {} },
    querySelector: () => sidebar,
    querySelectorAll: (selector) => (asked.push(selector), []),
  },
});
for (const part of ['theme', 'sidebar', 'tabs']) {
  page.document.currentScript.dataset.run = part;
  try {
    runInContext(code, page);
  } catch (error) {
    console.error(`test-page-script: FAIL\n  - ${part}: ${error}`);
    process.exit(1);
  }
}
const failures = [
  [root.dataset.theme === 'light', 'theme: the saved pick is not on the page'],
  [sidebar.scrollTop === 1000, `sidebar: scrolled to ${sidebar.scrollTop}, not 1000`],
  [asked.includes('.tabs'), 'tabs: looked for no .tabs'],
].filter(([ok]) => !ok);
for (const [, text] of failures) console.error(`test-page-script: FAIL\n  - ${text}`);
if (failures.length > 0) process.exit(1);
console.log('test-page-script: ok (theme, sidebar and tabs run in one page)');
