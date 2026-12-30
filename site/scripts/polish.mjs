// What a reader of the HTML gets beyond redpen's pages: color in Nix and INI
// code, a link on each heading, and typographic quotes and dashes in prose.
// scripts/finish.mjs runs it on the pages; the Markdown stays as written.

const NIX = [
  ['comment', /#[^\n]*|\/\*[\s\S]*?\*\//y],
  ['string', /''[\s\S]*?''(?![$'\\])|&quot;(?:\\[\s\S]|(?!&quot;)[\s\S])*&quot;/y],
  ['keyword', /(?:assert|else|if|in|inherit|let|or|rec|then|with)(?![\w'-])/y],
  ['constant', /(?:true|false|null)(?![\w'-])/y],
  ['property', /[A-Za-z_][\w'-]*(?:\.(?:[A-Za-z_][\w'-]*|&quot;[^&\n]*&quot;))*(?=\s*=(?!=))/y],
  // A word is one piece, so that no part of it is taken for a keyword.
  ['', /[A-Za-z_][\w'-]*/y],
  ['number', /\d+(?:\.\d+)?/y],
  ['punctuation', /[{}()[\];,]/y],
  ['operator', /=|\/\/|\+\+/y],
];
const INI = [
  ['comment', /(?<=^|\n)[ \t]*[#;][^\n]*/y],
  ['punctuation', /(?<=^|\n)\[|\](?=\n|$)/y],
  ['property', /(?<=^|\n)[^\s=[\]]+(?=\s*=)/y],
  ['operator', /=/y],
];

const paint = (rules, code) => {
  let out = '';
  for (let at = 0; at < code.length; ) {
    let text = code[at];
    let kind = '';
    for (const [name, rule] of rules) {
      rule.lastIndex = at;
      const match = rule.exec(code);
      if (!match?.[0]) continue;
      [text, kind] = [match[0], name];
      break;
    }
    out += kind ? `<span class="tok tok-${kind}">${text}</span>` : text;
    at += text.length;
  }
  return out;
};

export const highlight = (html) => {
  let count = 0;
  const out = html.replace(/(<code class="language-(nix|ini)">)([^<]*)(?=<\/code>)/g, (_, open, language, code) => {
    count++;
    return open + paint(language === 'nix' ? NIX : INI, code);
  });
  return { html: out, count };
};

// The name is the heading's own, so a screen reader hears where it leads.
export const linkHeadings = (html) => {
  let count = 0;
  const out = html.replace(/<(h[2-6]) id="([^"]+)">([\s\S]*?)<\/\1>/g, (_, tag, id, inner) => {
    count++;
    const name = inner.replace(/<[^>]*>/g, '').replace(/"/g, '&quot;');
    return `<${tag} id="${id}">${inner}<a class="heading-link" href="#${id}" aria-label="Link to ${name}"></a></${tag}>`;
  });
  return { html: out, count };
};

const LITERAL = new Set(['code', 'pre', 'kbd', 'script', 'style', 'svg', 'textarea']);
const APART = /^(?:p|div|li|ul|ol|h[1-6]|t[dhr]|table|figure|figcaption|summary|details|section|nav|a class="docs|br|dd|dt|blockquote|button|option|main|header)\b/;

// Quotes, dashes and ellipses in what is read, never in code.
export const typeset = (html) => {
  const start = html.indexOf('<body');
  const inside = [];
  let before = ' ';
  const body = html.slice(start).split(/(<!--[\s\S]*?-->|<[^>]+>)/).map((part, i) => {
    if (i % 2) {
      const [, close, name] = part.match(/^<(\/?)([a-z][a-z0-9]*)/i) ?? [];
      if (LITERAL.has(name)) {
        if (close) inside.pop();
        else inside.push(name);
      }
      if (APART.test(part.slice(close ? 2 : 1))) before = ' ';
      return part;
    }
    if (!part) return part;
    if (inside.length > 0) {
      before = part.at(-1);
      return part;
    }
    const text = part
      .replaceAll('&quot;', '"')
      .replaceAll('&#39;', "'")
      .replace(/\.\.\./g, '…')
      .replace(/(?<!-)---(?!-)/g, '—')
      .replace(/(?<!-)--(?!-)/g, '–')
      .replace(/["']/g, (mark, at, all) => {
        const opens = /[\s([{–—“‘/]/.test(at ? all[at - 1] : before) && !/[\s.,;)]/.test(all[at + 1] ?? 'a');
        return mark === '"' ? (opens ? '“' : '”') : opens && !/\d/.test(all[at + 1] ?? '') ? '‘' : '’';
      });
    before = text.at(-1);
    return text;
  });
  return html.slice(0, start) + body.join('');
};
