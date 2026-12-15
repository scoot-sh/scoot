// The name gate behind `test-snippets.mjs`: commands, flags and config keys
// in the docs' snippets must be ones the real binaries and files take.
//
// The truth comes from two folders the Rust tests write and pin (so a
// change to a binary's help or a config struct fails its crate's tests
// until the copy here is refreshed, and this check needs no Rust):
//
//   - `cli-help/<binary>.txt`: every help page the binary prints.
//   - `config-keys/<file>.txt`: every key the file takes, one dotted path a
//     line (`*` is a key the user names, `**` anything below).
//
// Shell blocks (```sh, ```bash): each command that starts with a scoot
// binary (after pipes, `$(`, `sudo` and `VAR=value` too) must use long
// flags its help names, and its leading command words (`scoot msg
// windows`) must be commands the help lists: a word that opens a line of
// the help, or follows its parent there (`look apply`). Only the words
// before the first flag are commands, and only the ones under a parent in
// NESTED below. What follows `--` is the session's command, not scoot's.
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

/** Every binary's help text, by binary name. */
export const loadHelp = (dir = join(root, 'cli-help')) => readDir(dir, '.txt');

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
  const endWord = () => {
    if (word !== null) words.push(word);
    word = null;
  };
  const endCommand = () => {
    endWord();
    if (words.length > 0) result.push(words);
    words = [];
  };
  const src = text.replace(/\\\n/g, ' ');
  for (let i = 0; i < src.length; i += 1) {
    const c = src[i];
    if (c === "'") {
      const end = src.indexOf("'", i + 1);
      const stop = end === -1 ? src.length : end;
      word = (word ?? '') + src.slice(i + 1, stop);
      i = stop;
    } else if (c === '"') {
      let j = i + 1;
      let quoted = '';
      while (j < src.length && src[j] !== '"') {
        if (src[j] === '\\' && j + 1 < src.length) j += 1;
        quoted += src[j];
        j += 1;
      }
      word = (word ?? '') + quoted;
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

// A command word the help lists: one that opens a line, or follows its
// parent (`look apply`, `scoot msg windows`), alone or among alternatives
// (`dnd [on|off|toggle]`).
const hasCommand = (helpText, parent, word) => {
  const w = escape(word);
  return (
    new RegExp(`^\\s*${w}(?![A-Za-z0-9-])`, 'm').test(helpText) ||
    new RegExp(`(?:^|[^A-Za-z0-9-])${escape(parent)}\\s+\\[?(?:[A-Za-z0-9-]+\\|)*${w}(?![A-Za-z0-9-])`).test(helpText)
  );
};

// A word that stands for a value in usage text (`COMMAND`, `<dir>`,
// `[open|close]`), not a command.
const placeholder = (word) => /^[A-Z][A-Z0-9_.-]*$/.test(word) || /[<>[\]{}|$=/~.]/.test(word);

/** What is wrong with the scoot commands in one shell block. */
export const checkShell = (text, help) => {
  const problems = [];
  for (let words of commands(text)) {
    while (words.length > 0 && (/^[A-Za-z_][A-Za-z0-9_]*=/.test(words[0]) || PREFIXES.has(words[0]))) {
      words = words.slice(1);
    }
    const binary = words[0];
    const helpText = help.get(binary);
    if (helpText === undefined) continue;
    const nested = NESTED[binary] ?? [];
    const chain = [binary];
    let commandsOpen = true;
    for (const word of words.slice(1)) {
      if (word === '--') break;
      const flag = /^\[?(--[A-Za-z0-9][A-Za-z0-9-]*)/.exec(word)?.[1];
      if (flag !== undefined) {
        commandsOpen = false;
        if (!hasFlag(helpText, flag)) problems.push(`\`${binary}\`: no flag \`${flag}\``);
        continue;
      }
      if (word.startsWith('-')) {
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
      if (!hasCommand(helpText, parent, word)) {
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
          'toml block names no file: add title="config.toml" (or bar.toml, notify.toml, look.toml, or the real file\'s name), or mark it `unchecked`',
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
