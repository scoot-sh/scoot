// Puts scripts/search-typos.js into redpen's search script (scripts/finish.mjs)
// and takes it out again, so that check-audit can hold the rest to redpen's own.
import { readFileSync } from 'node:fs';

const own = 'function search(pages, query)';
const typos = readFileSync(new URL('search-typos.js', import.meta.url), 'utf8').replace(/^\s*\/\/.*\n/gm, '');
const patched = `${typos}\nfunction searchExact(pages, query)`;

const swap = (script, from, to) => {
  const parts = script.split(from);
  if (parts.length !== 2) throw new Error("redpen's search script has another shape: see scripts/search-typos.js");
  return parts.join(to);
};
export const addTypos = (script) => swap(script, own, patched);
export const removeTypos = (script) => swap(script, patched, own);
