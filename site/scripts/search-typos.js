// Forgives typos in the search: scripts/finish.mjs puts this after redpen's own
// `search`, which it renames `searchExact`, in the search panel's script and on
// the search page. A word that no page has becomes the nearest word that one
// does have; a query without such a word runs as it always did.
const wordsOf = new WeakMap();

// Every word of the site and how much it says: a title's most, a text's least.
function vocabulary(pages) {
  let words = wordsOf.get(pages);
  if (!words) {
    words = new Map();
    for (const { fields } of pages) {
      for (const [weight, , text] of fields) {
        for (const word of new Set(text.split(/\s+/))) {
          if (word.length > 2) words.set(word, (words.get(word) || 0) + weight);
        }
      }
    }
    wordsOf.set(pages, words);
  }
  return words;
}

// Edits (a letter added, lost, changed, or two swapped) from `typed` to `word`,
// and to the nearest start of `word`, for one who is still typing.
function edits(typed, word) {
  let before;
  let last = Array.from({ length: word.length + 1 }, (_, j) => j);
  for (let i = 1; i <= typed.length; i++) {
    const row = [i];
    for (let j = 1; j <= word.length; j++) {
      const same = typed[i - 1] === word[j - 1];
      row[j] = Math.min(last[j] + 1, row[j - 1] + 1, last[j - 1] + (same ? 0 : 1));
      if (i > 1 && j > 1 && typed[i - 1] === word[j - 2] && typed[i - 2] === word[j - 1]) {
        row[j] = Math.min(row[j], before[j - 2] + 1);
      }
    }
    before = last;
    last = row;
  }
  return [last[word.length], Math.min(...last)];
}

function nearest(typed, words) {
  const allowed = typed.length < 4 ? 0 : typed.length < 8 ? 1 : 2;
  let best = typed;
  let rank = [Infinity];
  if (!allowed) return best;
  for (const [word, weight] of words) {
    if (word.length < typed.length - allowed) continue;
    const [whole, start] = edits(typed, word);
    if (start > allowed) continue;
    // A whole word first, then the fewest edits, then the word that says most.
    // People lose a letter more often than they add one.
    const lost = word.length > typed.length ? 0 : word.length === typed.length ? 0.25 : 0.5;
    const now = [whole <= allowed ? whole + lost : allowed + start + 0.5, -weight];
    if (now[0] < rank[0] || (now[0] === rank[0] && now[1] < rank[1])) [best, rank] = [word, now];
  }
  return best;
}

function search(pages, query) {
  const found = searchExact(pages, query);
  const known = (term) => pages.some(({ fields }) => fields.some(([, , text]) => quality(text, term)));
  if (found.terms.every(known)) return found;
  const words = vocabulary(pages);
  return searchExact(pages, found.terms.map((term) => (known(term) ? term.text : nearest(term.text, words))).join(" "));
}
