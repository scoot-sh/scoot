// The name gate behind `test-snippets.mjs`: commands, flags and config keys
// in the docs' snippets must be ones the real binaries and files take.
//
// The truth comes from two folders the Rust tests write and pin (so a
// change to a binary's help or a config struct fails its crate's tests
// until the copy here is refreshed, and this check needs no Rust):
//
//   - `cli-help/<binary>.txt`: every help page the binary prints, each
//     under an `@@ page: <command>` line.
//   - `config-keys/<file>.txt`: every key the file takes, one dotted path a
//     line (`*` is a key the user names, `**` anything below).
//
// Shell blocks (```sh, ```bash): each command that starts with a scoot
// binary (after pipes, `$(`, `sudo` and `VAR=value` too) must use long
// flags its help names, and its leading command words (`scoot msg
// windows`) must be commands its parent's help page lists: in a usage line
// after the whole command, or as a row of a command table. Only the words
// before the first flag are commands, and only the ones under a parent in
// NESTED below. What follows `--` (or `spawn`) is another program's. In a
// transcript, only the `$ ` lines are read.
//
// TOML blocks: each names its file in an Expressive Code title. A title in
// config-keys/ (```toml title="config.toml") has every key checked; any
// other title (```toml title="/etc/greetd/config.toml") is someone else's
// file and only parsed.
//
// The way out: the fence attribute `unchecked` (```sh unchecked) skips a
// block that is illustrative on purpose, such as a mistake shown as one.
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { parse as parseToml } from 'smol-toml';

const root = new URL('..', import.meta.url).pathname;

// The command words that take another command word after them. A word not
// here ends the chain, so its arguments (look names, values) are never
// read as commands.
const NESTED = {
  scoot: ['msg', 'look', 'help', 'action', 'target'],
  'scoot-look': [],
  scootbar: ['msg', 'help'],
  scootbg: ['help'],
  scootnotify: ['msg', 'center', 'dnd'],
  scootlaunch: [],
  scootlock: [],
  scootgreet: [],
};

// Words before the command that leave it the same command.
const PREFIXES = new Set(['sudo', 'exec', 'env', 'nohup', 'command', 'time']);

const readDir = (dir, suffix) =>
  new Map(
    readdirSync(dir)
      .filter((name) => name.endsWith(suffix))
      .map((name) => [name.slice(0, -suffix.length), readFileSync(join(dir, name), 'utf8')]),
  );

// The line that opens each page of a help copy, naming its command (the
// Rust side's `scoot_look::site_export::PAGE_MARK`).
const PAGE_MARK = '@@ page: ';

/**
 * One binary's help copy as `{ all, pages }`: the whole text (for flags)
 * and its pages by command (`scoot msg`). A copy with no page marks is one
 * page, the binary's own.
 */
export const parseHelp = (binary, text) => {
  const pages = new Map();
  let command = binary;
  for (const line of text.split('\n')) {
    if (line.startsWith(PAGE_MARK)) {
      command = line.slice(PAGE_MARK.length).trim();
      continue;
    }
    pages.set(command, `${pages.get(command) ?? ''}${line}\n`);
  }
  return { all: text, pages };
};

/** Every binary's help, by binary name (see `parseHelp`). */
export const loadHelp = (dir = join(root, 'cli-help')) =>
  new Map([...readDir(dir, '.txt')].map(([binary, text]) => [binary, parseHelp(binary, text)]));

/** Every config file's key paths, by file name (`config.toml`). */
export const loadKeys = (dir = join(root, 'config-keys')) =>
  new Map([...readDir(dir, '.txt')].map(([file, text]) => [file, text.split('\n').filter(Boolean)]));

/** The fence attributes the gate reads: the title, and the opt-out. */
export const fenceInfo = (meta) => {
  const title = /(?:^|\s)title="([^"]*)"/.exec(meta)?.[1] ?? null;
  const bare = meta.replace(/"[^"]*"/g, '""');
  return { title, unchecked: /(?:^|\s)unchecked(?:\s|$)/.test(bare) };
};

// Splits shell text into commands (arrays of words), dropping comments and
// quotes. Not a shell: enough to find where each command starts.
const commands = (text) => {
  const result = [];
  let words = [];
  let word = null;
  // Whether the word opened with a quote: a quoted `--x` is a value.
  let quoted = false;
  const endWord = () => {
    if (word !== null) words.push({ text: word, quoted });
    word = null;
    quoted = false;
  };
  const endCommand = () => {
    endWord();
    if (words.length > 0) result.push(words);
    words = [];
  };
  let src = text.replace(/\\\n/g, ' ');
  // A transcript (`$ scoot msg windows` then its output): only the
  // prompted lines are commands.
  if (/^[ \t]*\$ /m.test(src)) {
    src = src
      .split('\n')
      .filter((line) => /^[ \t]*\$ /.test(line))
      .map((line) => line.replace(/^[ \t]*\$ /, ''))
      .join('\n');
  }
  for (let i = 0; i < src.length; i += 1) {
    const c = src[i];
    if ((c === "'" || c === '"') && word === null) quoted = true;
    if (c === "'") {
      const end = src.indexOf("'", i + 1);
      const stop = end === -1 ? src.length : end;
      word = (word ?? '') + src.slice(i + 1, stop);
      i = stop;
    } else if (c === '"') {
      let j = i + 1;
      let inner = '';
      while (j < src.length && src[j] !== '"') {
        if (src[j] === '\\' && j + 1 < src.length) j += 1;
        inner += src[j];
        j += 1;
      }
      word = (word ?? '') + inner;
      i = j;
    } else if (c === '\\' && i + 1 < src.length) {
      word = (word ?? '') + src[i + 1];
      i += 1;
    } else if (c === '#' && word === null) {
      while (i + 1 < src.length && src[i + 1] !== '\n') i += 1;
    } else if (c === '$' && src[i + 1] === '(') {
      endCommand();
      i += 1;
    } else if ('\n;&|()`'.includes(c)) {
      endCommand();
    } else if (c === ' ' || c === '\t') {
      endWord();
    } else {
      word = (word ?? '') + c;
    }
  }
  endCommand();
  return result;
};

const escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

const hasFlag = (helpText, flag) =>
  new RegExp(`(?:^|[^A-Za-z0-9-])${escape(flag)}(?![A-Za-z0-9-])`).test(helpText);

// The page a command word under `chain` is looked up on: the chain's own
// page, else the nearest parent's (`scoot msg action` is on `scoot msg`).
const pageFor = (help, chain) => {
  for (let n = chain.length; n > 0; n -= 1) {
    const page = help.pages.get(chain.slice(0, n).join(' '));
    if (page !== undefined) return page;
  }
  return '';
};

// A command word the page lists: after the whole command in a usage line
// (`scoot msg windows`, `dnd [on|off|toggle]`), or opening a row of a
// command table (`    apply       render ...`, `    windows`,
// `    focus-column|move-column   left|right`, `    target add  ...`
// under `target`). Prose never counts, even
// a line that happens to start with the word: a row sits at most eight
// columns in and the word ends the row or is followed by a wide gap, a
// `|`, a bracket, a placeholder or one more command word.
const hasCommand = (page, chain, word) => {
  const w = escape(word);
  const alts = '(?:[A-Za-z0-9-]+\\s*\\|\\s*)*';
  const usage = new RegExp(
    `(?:^|[^A-Za-z0-9-])${escape(chain.join(' '))}\\s+\\[?${alts}${w}(?![A-Za-z0-9-])`,
  );
  const row = new RegExp(
    `^(?: {0,8}|\\t)(?:${escape(chain[chain.length - 1])}\\s+)?${alts}${w}(?=$|\\s{2,}|\\s*\\||\\s+[[<(A-Z]|\\s+[a-z][A-Za-z0-9-]*(?:\\s{2,}|\\||$))`,
    'm',
  );
  return usage.test(page) || row.test(page);
};

// A word that stands for a value in usage text (`COMMAND`, `<dir>`,
// `[open|close]`), not a command.
const placeholder = (word) => /^[A-Z][A-Z0-9_.-]*$/.test(word) || /[<>[\]{}|$=/~.]/.test(word);

// Command words after which the rest of the line is another program's
// (`scoot msg action spawn foot --server`).
const HANDS_OFF = { scoot: ['spawn'] };

const asHelp = (binary, help) => (typeof help === 'string' ? parseHelp(binary, help) : help);

/** What is wrong with the scoot commands in one shell block. */
export const checkShell = (text, helps) => {
  const problems = [];
  for (let words of commands(text)) {
    while (
      words.length > 0 &&
      (/^[A-Za-z_][A-Za-z0-9_]*=/.test(words[0].text) || PREFIXES.has(words[0].text))
    ) {
      words = words.slice(1);
    }
    const binary = words[0]?.text;
    if (binary === undefined || !helps.has(binary)) continue;
    const help = asHelp(binary, helps.get(binary));
    const nested = NESTED[binary] ?? [];
    const handsOff = HANDS_OFF[binary] ?? [];
    const chain = [binary];
    let commandsOpen = true;
    for (const { text: word, quoted } of words.slice(1)) {
      if (word === '--' || handsOff.includes(chain[chain.length - 1])) break;
      const flag = quoted ? undefined : /^\[?(--[A-Za-z0-9][A-Za-z0-9-]*)/.exec(word)?.[1];
      if (flag !== undefined) {
        commandsOpen = false;
        if (!hasFlag(help.all, flag)) problems.push(`\`${binary}\`: no flag \`${flag}\``);
        continue;
      }
      if (word.startsWith('-') || quoted) {
        commandsOpen = false;
        continue;
      }
      if (!commandsOpen) continue;
      const parent = chain[chain.length - 1];
      if (chain.length > 1 && !nested.includes(parent)) {
        commandsOpen = false;
        continue;
      }
      if (placeholder(word) || /^[0-9]/.test(word)) {
        commandsOpen = false;
        continue;
      }
      if (!hasCommand(pageFor(help, chain), chain, word)) {
        problems.push(`\`${chain.join(' ')}\`: no command \`${word}\``);
        commandsOpen = false;
        continue;
      }
      chain.push(word);
    }
  }
  return problems;
};

// smol-toml builds tables with no prototype; dates and arrays have one.
const isTable = (value) => {
  if (value === null || typeof value !== 'object') return false;
  const proto = Object.getPrototypeOf(value);
  return proto === null || proto === Object.prototype;
};

// Every key path in a parsed document: tables and leaves, arrays of tables
// adding no segment (as `config-keys/` writes them).
const paths = (table, prefix = []) =>
  Object.entries(table).flatMap(([key, value]) => {
    const path = [...prefix, key];
    if (isTable(value)) return [path, ...paths(value, path)];
    if (Array.isArray(value) && value.length > 0 && value.every(isTable)) {
      return [path, ...value.flatMap((entry) => paths(entry, path))];
    }
    return [path];
  });

const matches = (pattern, path) => {
  for (let i = 0; i < pattern.length; i += 1) {
    if (pattern[i] === '**') return true;
    if (i >= path.length || (pattern[i] !== '*' && pattern[i] !== path[i])) return false;
  }
  return pattern.length === path.length;
};

/** What is wrong with the keys in one TOML block written for `file`. */
export const checkToml = (text, file, keys) => {
  const patterns = (keys.get(file) ?? []).map((line) => line.split('.'));
  const seen = new Set();
  const problems = [];
  for (const path of paths(parseToml(text))) {
    const dotted = path.join('.');
    if (seen.has(dotted)) continue;
    seen.add(dotted);
    // A table already refused covers everything under it.
    if (path.slice(0, -1).some((_, i) => !patterns.some((p) => matches(p, path.slice(0, i + 1))))) continue;
    if (!patterns.some((pattern) => matches(pattern, path))) {
      problems.push(`${file}: no key \`${dotted}\``);
    }
  }
  return problems;
};

const fence = /```(\w+)([^\n]*)\n([\s\S]*?)```/g;

/** What is wrong with the names in one page's fenced blocks. */
export const checkFences = (page, help, keys) => {
  const problems = [];
  for (const [, language, meta, body] of page.matchAll(fence)) {
    const { title, unchecked } = fenceInfo(meta);
    if (unchecked) continue;
    if (language === 'sh' || language === 'bash') {
      problems.push(...checkShell(body, help));
    } else if (language === 'toml') {
      if (title === null) {
        problems.push(
          'toml block names no file: add title="config.toml" (or bar.toml, notify.toml, launch.toml, look.toml, or the real file\'s name), or mark it `unchecked`',
        );
      } else if (keys.has(title)) {
        try {
          problems.push(...checkToml(body, title, keys));
        } catch {
          // Unparseable: test-snippets.mjs reports it.
        }
      }
    }
  }
  return problems;
};
