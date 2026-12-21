// The name gate behind `test-snippets.mjs`: commands, flags and config keys
// in the docs' snippets must be ones the real binaries and files take.
//
// The truth comes from two folders the Rust tests write and pin (so a
// change to a binary's help, its parser or a config struct fails its
// crate's tests until the copy here is refreshed, and this check needs no
// Rust):
//
//   - `cli-help/<binary>.txt`: first the binary's command tree, one
//     `@@ commands: <command>: <word> <word>` line for each command that
//     takes a command word (the Rust test checks the parser takes each word
//     listed and refuses any other), then every help page it prints, each
//     under an `@@ page: <command>` line.
//   - `config-keys/<file>.txt`: every key the file takes, one dotted path a
//     line (`*` is a key the user names, `**` anything below).
//
// Shell blocks (```sh, ```bash): each command that starts with a scoot
// binary (after pipes, `$(`, `if`, `!`, `VAR=value` and wrappers such as
// `sudo -E` or `timeout 5` too, and inside a double-quoted `"$(...)"`)
// must use long flags its help names, and its
// leading words must walk its command tree: while the command so far is in
// the tree, the next word must be one of the words listed for it
// (`scoot msg windows`, never `scoot windows` or `scoot msg action
// windows`). A command the tree does not list takes values, so the walk
// stops there, as it does at the first quoted word, number, placeholder
// (`<name>`, `COMMAND`) or flag whose next word may be its value. It goes
// on past `--flag=value` and a flag the help shows with no value
// (`[--json]`). What follows `--` (or `spawn`) is
// another program's. In a transcript, the lines before the first `$ `
// line and the `$ ` lines are commands; what follows a `$ ` line is its
// output.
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

// Shell words a command can follow.
const KEYWORDS = new Set(['if', 'elif', 'then', 'else', 'while', 'until', 'do', '!', '{']);

// Programs that run the command after their own options: the options whose
// value is the next word, and how many words come before the command.
const WRAPPERS = new Map(
  Object.entries({
    sudo: {
      values: '-C -D -g -h -p -R -r -t -T -U -u --close-from --chdir --group --host --prompt --chroot --role --type --command-timeout --other-user --user',
    },
    exec: { values: '-a' },
    env: { values: '-C -u --chdir --unset' },
    nohup: {},
    command: {},
    time: { values: '-f -o --format --output' },
    timeout: { values: '-k -s --kill-after --signal', operands: 1 },
    watch: { values: '-n -q --interval --equexit' },
    xargs: {
      values: '-a -d -E -I -L -n -P -s --arg-file --delimiter --max-lines --max-args --max-procs --max-chars',
    },
    nice: { values: '-n --adjustment' },
  }).map(([name, { values = '', operands = 0 }]) => [
    name,
    { values: new Set(values.split(' ')), operands },
  ]),
);

const readDir = (dir, suffix) =>
  new Map(
    readdirSync(dir)
      .filter((name) => name.endsWith(suffix))
      .map((name) => [name.slice(0, -suffix.length), readFileSync(join(dir, name), 'utf8')]),
  );

// The lines that open each help page and list each command's words (the
// Rust side's `scoot_look::site_export::{PAGE_MARK, COMMANDS_MARK}`).
const PAGE_MARK = '@@ page: ';
const COMMANDS_MARK = '@@ commands: ';

/**
 * One binary's help copy as `{ all, pages, commands }`: the whole text (for
 * flags), its pages by command (`scoot msg`), and its command tree: the
 * words each command takes, by command. A command missing from the tree
 * takes no command word.
 */
export const parseHelp = (binary, text) => {
  const pages = new Map();
  const tree = new Map();
  let command = binary;
  for (const line of text.split('\n')) {
    if (line.startsWith(COMMANDS_MARK)) {
      const rest = line.slice(COMMANDS_MARK.length);
      const colon = rest.lastIndexOf(':');
      const words = rest.slice(colon + 1).trim().split(/\s+/).filter(Boolean);
      tree.set(rest.slice(0, colon).trim(), new Set(words));
      continue;
    }
    if (line.startsWith(PAGE_MARK)) {
      command = line.slice(PAGE_MARK.length).trim();
      continue;
    }
    pages.set(command, `${pages.get(command) ?? ''}${line}\n`);
  }
  return { all: text, pages, commands: tree };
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

const PROMPT = /^[ \t]*\$ /;

// A transcript (`$ scoot msg windows` then its output): the lines before
// the first prompt are commands too; the lines after a prompt are output.
const unTranscript = (src) => {
  if (!PROMPT.test(src) && !/\n[ \t]*\$ /.test(src)) return src;
  let prompted = false;
  return src
    .split('\n')
    .map((line) => {
      if (PROMPT.test(line)) {
        prompted = true;
        return line.replace(PROMPT, '');
      }
      return prompted ? '' : line;
    })
    .join('\n');
};

// Where the `$(` at `open` (the `$`) closes, counting nested parentheses.
const closing = (src, open) => {
  let depth = 0;
  for (let j = open + 1; j < src.length; j += 1) {
    if (src[j] === '(') depth += 1;
    else if (src[j] === ')') {
      depth -= 1;
      if (depth === 0) return j;
    }
  }
  return src.length;
};

// Splits shell text into commands (arrays of `{ text, quoted }` words),
// dropping comments and quotes. Not a shell: enough to find where each
// command starts. A `$(...)` inside double quotes is its own command.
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
  const src = unTranscript(text.replace(/\\\n/g, ' '));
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
        if (src[j] === '\\' && j + 1 < src.length) {
          j += 1;
        } else if (src[j] === '$' && src[j + 1] === '(') {
          const end = closing(src, j + 1);
          result.push(...commands(src.slice(j + 2, end)));
          inner += '$(…)';
          j = end + 1;
          continue;
        } else if (src[j] === '`') {
          const end = src.indexOf('`', j + 1);
          const stop = end === -1 ? src.length : end;
          result.push(...commands(src.slice(j + 1, stop)));
          inner += '$(…)';
          j = stop + 1;
          continue;
        }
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

// A word that stands for a value in usage text (`COMMAND`, `<dir>`,
// `[open|close]`, `$NAME`), not a command.
const placeholder = (word) => /^[A-Z][A-Z0-9_.-]*$/.test(word) || /[<>[\]{}|$=/~.…]/.test(word);

// Command words after which the rest of the line is another program's
// (`scoot msg action spawn foot --server`).
const HANDS_OFF = { scoot: ['spawn'] };

// The options of `words[0]`, a wrapper, and its operands, dropped.
const unwrap = (words, { values, operands }) => {
  let at = 1;
  while (at < words.length && words[at].text.startsWith('-')) {
    const option = words[at].text;
    at += 1;
    if (option === '--') break;
    if (option.startsWith('--')) {
      if (values.has(option)) at += 1;
      continue;
    }
    // A cluster (`-En`): the first letter that takes a value has the rest
    // of the word as its value, or the next word when nothing is left.
    const letter = [...option.slice(1)].findIndex((c) => values.has(`-${c}`));
    if (letter !== -1 && letter === option.length - 2) at += 1;
  }
  return words.slice(at + operands);
};

// A command's words from its program on: without the keywords, variables
// and wrappers before it.
const program = (words) => {
  let rest = words;
  while (rest.length > 0 && !rest[0].quoted) {
    const { text } = rest[0];
    if (KEYWORDS.has(text) || /^[A-Za-z_][A-Za-z0-9_]*=/.test(text)) rest = rest.slice(1);
    else if (WRAPPERS.has(text)) rest = unwrap(rest, WRAPPERS.get(text));
    else break;
  }
  return rest;
};

// Whether the help shows `flag` with no value: closed by a bracket, a `|`
// or its description's column somewhere, and nowhere followed by a value
// (`--out PATH`, `--renderer cpu|gpu`, `--outputs 1-8`).
const takesNoValue = (helpText, flag) => {
  const name = `(?:^|[^A-Za-z0-9-])${escape(flag)}`;
  return (
    new RegExp(`${name}(?:[\\])|]| {2}|$)`, 'm').test(helpText) &&
    !new RegExp(`${name}[= ](?:[A-Z0-9<]|[a-z0-9-]+\\|)`).test(helpText)
  );
};

const asHelp = (binary, help) => (typeof help === 'string' ? parseHelp(binary, help) : help);

/** What is wrong with the scoot commands in one shell block. */
export const checkShell = (text, helps) => {
  const problems = [];
  for (const words of commands(text).map(program)) {
    const binary = words[0]?.text;
    if (binary === undefined || words[0].quoted || !helps.has(binary)) continue;
    const help = asHelp(binary, helps.get(binary));
    const handsOff = HANDS_OFF[binary] ?? [];
    const chain = [binary];
    let commandsOpen = true;
    for (const { text: word, quoted } of words.slice(1)) {
      if (word === '--' || handsOff.includes(chain[chain.length - 1])) break;
      const flag = quoted ? undefined : /^\[?(--[A-Za-z0-9][A-Za-z0-9-]*)/.exec(word)?.[1];
      if (flag !== undefined) {
        if (!hasFlag(help.all, flag)) {
          problems.push(`\`${binary}\`: no flag \`${flag}\``);
          commandsOpen = false;
        } else if (!word.includes('=') && !takesNoValue(help.all, flag)) {
          commandsOpen = false;
        }
        continue;
      }
      if (!commandsOpen) continue;
      const takes = help.commands.get(chain.join(' '));
      if (takes === undefined || word.startsWith('-') || quoted || placeholder(word) || /^[0-9]/.test(word)) {
        commandsOpen = false;
        continue;
      }
      if (!takes.has(word)) {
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
          'toml block names no file: add title="config.toml" (or bar.toml, notify.toml, launch.toml, lock.toml, look.toml, or the real file\'s name), or mark it `unchecked`',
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
