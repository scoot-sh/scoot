// Build gate: static/js/page.js runs once for each of its tags, all in one page, so every run after
// the first has to work beside the ones before it. Runs it as a browser does, against a stub page.
import { readFileSync } from 'node:fs';
import { createContext, runInContext } from 'node:vm';

const code = readFileSync(new URL('../static/js/page.js', import.meta.url), 'utf8');
const box = (top, more) => ({ getBoundingClientRect: () => ({ top }), ...more });
// The list starts at 50; the current page is 1200 below that, 300 into its app.
const here = box(1250, { closest: () => box(950) });
const list = box(50, { clientHeight: 600, scrollTop: 0, querySelector: () => here });
const heard = {};
const search = { addEventListener: (_, run) => (heard.search = run) };
let searched = false;
const menu = { querySelector: (selector) => (selector === 'nav' ? list : search), addEventListener: (name, run) => (heard[name] = run), matches: () => menu.open, hidePopover: () => (menu.open = false), open: false };
let click;
const button = { dataset: {}, parentNode: { hidden: true }, addEventListener: (_, run) => (click = () => run({ currentTarget: button })) };
const root = { dataset: {} };
const saved = { 'starlight-theme': 'light', 'starlight-synced-tabs__distro': 'Any Linux' };
const tab = (name) => ({ labels: [{ textContent: name }], addEventListener: (_, run) => (heard[name] = run) });
const tabs = [tab('NixOS'), tab('Any Linux')];
const page = createContext({
  localStorage: { getItem: (key) => saved[key] ?? null, setItem: (key, value) => (saved[key] = value) },
  matchMedia: () => ({ matches: true, addEventListener: (_, run) => (heard.wide = run) }),
  addEventListener: (name, run) => (name === 'DOMContentLoaded' ? run() : (heard[name] = run)),
  document: {
    addEventListener: (name, run) => (heard[name] = run),
    documentElement: root,
    currentScript: { dataset: {} },
    querySelector: (selector) => ({ click: () => (searched = selector === '.search-open' && !menu.open) }),
    getElementById: (id) => (id === 'menu' ? menu : button),
    querySelectorAll: (selector) => (selector === '.tab > input' ? tabs : []),
  },
});
for (const part of ['theme', 'menu', 'tabs']) {
  page.document.currentScript.dataset.run = part;
  try {
    runInContext(code, page);
  } catch (error) {
    console.error(`test-page-script: FAIL\n  - ${part}: ${error}`);
    process.exit(1);
  }
}
const themes = [root.dataset.theme];
const picks = [];
for (let i = 0; i < 2; i++) {
  click();
  themes.push(root.dataset.theme);
  picks.push(saved['starlight-theme']);
}
const beside = list.scrollTop;
list.scrollTop = 0;
menu.open = true;
heard.toggle({ target: menu });
const panel = list.scrollTop;
const outside = { target: { closest: () => null } };
const closes = ['focusin', 'wide', 'pagehide'].filter((name) => {
  menu.open = true;
  heard[name](outside);
  return !menu.open;
});
menu.open = true;
heard.search({ preventDefault() {} });
heard.NixOS();
const failures = [
  [searched, 'menu: its search does not close it and open the header\'s'],
  // On a dark system: the saved light, then the system's own (nothing to keep), then light again.
  [String(themes) === 'light,,light', `theme: the page wore ${themes}`],
  [String(picks) === ',light', `theme: saved ${picks}`],
  [!button.parentNode.hidden, 'theme: the switch stays hidden'],
  [beside === 1000, `menu: beside the text it scrolled to ${beside}, not 1000`],
  [panel === 900, `menu: as a panel it scrolled to ${panel}, not to its app at 900`],
  [closes.length === 3, `menu: only ${closes} closed the panel`],
  [tabs[1].checked && !tabs[0].checked, 'tabs: the last pick is not open'],
  [saved['starlight-synced-tabs__distro'] === 'NixOS', 'tabs: a pick is not kept'],
].filter(([ok]) => !ok);
for (const [, text] of failures) console.error(`test-page-script: FAIL\n  - ${text}`);
if (failures.length > 0) process.exit(1);
console.log('test-page-script: ok (theme, menu and tabs run in one page)');
