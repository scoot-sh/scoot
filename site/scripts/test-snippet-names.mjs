// Fixture test for the name gate (`snippet-names.mjs`): commands, flags
// and config keys in the docs' snippets must be ones the real binaries and
// config files take. Small in-memory help texts and key lists stand in for
// `cli-help/` and `config-keys/`, so each case says exactly what it pins;
// the last cases plant a wrong flag and a wrong key against the real files.
import { checkFences, checkShell, checkToml, fenceInfo, loadHelp, loadKeys, parseHelp } from './snippet-names.mjs';

const failures = [];
const expect = (name, got, want) => {
  const ok = want.length === got.length && want.every((needle, i) => got[i].includes(needle));
  if (!ok) failures.push(`${name}: expected [${want.join(' | ')}], got [${got.join(' | ')}]`);
};

const help = new Map([
  [
    'scoot',
    `USAGE:
    scoot --headless [OPTIONS] [-- COMMAND...]
    scoot look COMMAND [--json]
    scoot msg REQUEST
COMMANDS:
    apply       render and swap a look (--for SECONDS)
    list        the catalog
REQUESTS:
    windows     every window
    screenshot [--out PATH]
    action NAME
ACTIONS:
    focus-column left|right
`,
  ],
  ['scootnotify', '  scootnotify msg dnd [on|off|toggle|status]\n'],
  ['scoot-look', '  scoot-look validate <dir> [--origin user]\n  scoot-look contrast <dir>\n'],
]);

// Commands and flags.
expect('a known command and flag pass', checkShell('scoot msg screenshot --out /tmp/a.png\n', help), []);
expect('an unknown long flag fails, naming it', checkShell('scoot --headles -- foot\n', help), [
  '`scoot`: no flag `--headles`',
]);
expect('an unknown subcommand fails, naming it', checkShell('scoot look contrast ./dusk\n', help), [
  '`scoot look`: no command `contrast`',
]);
expect('an unknown request fails under msg', checkShell('scoot msg window\n', help), [
  '`scoot msg`: no command `window`',
]);
expect('an action name is a command', checkShell('scoot msg action focus-colum left\n', help), [
  '`scoot msg action`: no command `focus-colum`',
]);
expect('the right binary for the command passes', checkShell('scoot-look contrast ./dusk\n', help), []);
expect('a flag with = keeps only its name', checkShell('scoot look apply x --for=20\n', help), []);
expect(
  'values, placeholders and quoted text are not commands',
  checkShell("scoot look apply afterglow\nscoot msg action focus-column left\nscoot look COMMAND [--json]\nscoot msg screenshot --out \"$dir/a b.png\"\n", help),
  [],
);
expect(
  'what follows `--` is the session command, not scoot\'s',
  checkShell('scoot --headless -- foot --server --bogus\n', help),
  [],
);
expect('comments are not arguments', checkShell('scoot msg windows   # --bogus look\n', help), []);
expect(
  'third-party commands pass, scoot after a pipe or $( is checked',
  checkShell('ffmpeg -f --whatever\nfoot --bogus\nscoot msg windows | jq --raw\nxy=$(scoot msg windos)\n', help),
  ['`scoot msg`: no command `windos`'],
);
expect('sudo and env assignments are skipped', checkShell('FOO=1 sudo scoot --bogus\n', help), [
  '`scoot`: no flag `--bogus`',
]);
expect('a continued line is one command', checkShell('scoot --headless \\\n  --nope\n', help), [
  '`scoot`: no flag `--nope`',
]);
expect('a binary with no help file is not checked', checkShell('scootlock --anything\n', help), []);
expect('a scoot name inside a word is not a command', checkShell('echo scoot --bogus\n./scoot --bogus\n', help), []);

expect('a command among alternatives passes', checkShell('scootnotify msg dnd toggle\n', help), []);
expect('a word outside the alternatives fails', checkShell('scootnotify msg dnd flip\n', help), [
  '`scootnotify msg dnd`: no command `flip`',
]);

// Pages: a command word is looked up on its parent's page only, and only
// as a usage or table row, never in prose.
const paged = new Map([
  [
    'scoot',
    parseHelp(
      'scoot',
      `@@ page: scoot
USAGE:
    scoot look COMMAND
    scoot msg REQUEST
@@ page: scoot msg
REQUESTS:
    windows     every window
    look-apply NAME
    action NAME
ACTIONS:
    focus-column left|right
    spawn CMD
the daemon answers; apply it again
@@ page: scoot look
COMMANDS:
    apply       render and swap a look
    validate    check a directory
    target add  add a pack of targets
                the catalog, in search order
`,
    ),
  ],
]);
for (const [line, parent, word] of [
  ['scoot msg validate x', 'scoot msg', 'validate'],
  ['scoot look windows', 'scoot look', 'windows'],
  ['scoot msg apply afterglow', 'scoot msg', 'apply'],
  ['scoot look focus-column', 'scoot look', 'focus-column'],
  ['scoot msg the', 'scoot msg', 'the'],
  ['scoot look the', 'scoot look', 'the'],
  ['scoot look target remove ./pack', 'scoot look target', 'remove'],
]) {
  expect(`a word from another page or from prose fails: ${line}`, checkShell(`${line}\n`, paged), [
    `\`${parent}\`: no command \`${word}\``,
  ]);
}
expect(
  'each command passes on its own page',
  checkShell('scoot msg windows\nscoot look apply linen\nscoot look validate ./x\nscoot look target add ./pack\nscoot msg action focus-column left\n', paged),
  [],
);

// Transcripts, quoted values and spawned programs.
expect('a prompted line is checked', checkShell('$ scoot msg windos\n{"windows": []}\n', help), [
  '`scoot msg`: no command `windos`',
]);
expect(
  'a transcript\'s output lines are not commands',
  checkShell('$ scoot msg windows\nscoot --bogus is what it printed\n', help),
  [],
);
expect('a quoted value is not a flag', checkShell('scoot msg screenshot --out "--weird"\n', help), []);
expect(
  'what follows spawn is another program\'s',
  checkShell('scoot msg action spawn foot --server\n', paged),
  [],
);

// Config keys.
const keys = new Map([
  [
    'config.toml',
    ['layout', 'layout.gap', 'outputs', 'outputs.name', 'binds', 'binds.*', 'binds.*.**', 'wallpaper', 'wallpaper.**'],
  ],
]);
expect('known keys pass', checkToml('[layout]\ngap = 8\n', 'config.toml', keys), []);
expect('an unknown key fails, naming its dotted path', checkToml('[layout]\ngaps = 8\n', 'config.toml', keys), [
  'config.toml: no key `layout.gaps`',
]);
expect('an unknown table fails', checkToml('[layot]\ngap = 8\n', 'config.toml', keys), [
  'config.toml: no key `layot`',
]);
expect('a user-named key matches `*`', checkToml('[binds]\n"super+q" = "close"\n', 'config.toml', keys), []);
expect(
  'an undeclared value takes any shape under `**`',
  checkToml('[binds]\n"super+q" = { action = "spawn", args = ["foot"] }\n[wallpaper.output."DP-2"]\nimage = "a.png"\n', 'config.toml', keys),
  [],
);
expect('an array of tables adds no segment', checkToml('[[outputs]]\nname = "DP-1"\n', 'config.toml', keys), []);
expect('an array of tables checks its keys', checkToml('[[outputs]]\nnmae = "DP-1"\n', 'config.toml', keys), [
  'config.toml: no key `outputs.nmae`',
]);

// Fence attributes.
const info = (meta) => JSON.stringify(fenceInfo(meta));
if (info(' title="config.toml"') !== JSON.stringify({ title: 'config.toml', unchecked: false })) {
  failures.push(`fenceInfo title: ${info(' title="config.toml"')}`);
}
if (info(' unchecked title="x.toml"') !== JSON.stringify({ title: 'x.toml', unchecked: true })) {
  failures.push(`fenceInfo unchecked: ${info(' unchecked title="x.toml"')}`);
}
if (info(' title="an unchecked file"') !== JSON.stringify({ title: 'an unchecked file', unchecked: false })) {
  failures.push(`fenceInfo: a word inside a title is not the opt-out: ${info(' title="an unchecked file"')}`);
}

// Whole pages: which fences are checked, and the way out.
const page = (lang, meta, body) => `Some prose.\n\n\`\`\`${lang}${meta}\n${body}\`\`\`\n`;
expect('a toml block that names no file fails', checkFences(page('toml', '', '[layout]\ngap = 8\n'), help, keys), [
  'toml block names no file',
]);
expect('a toml block titled config.toml is checked', checkFences(page('toml', ' title="config.toml"', '[layout]\ngaps = 8\n'), help, keys), [
  'config.toml: no key `layout.gaps`',
]);
expect('a toml block titled with another file is not key-checked', checkFences(page('toml', ' title="/etc/greetd/config.toml"', '[terminal]\nvt = 1\n'), help, keys), []);
expect('an unchecked toml block is exempt', checkFences(page('toml', ' unchecked', '[layout]\ngaps = 8\n'), help, keys), []);
expect('an sh block is checked', checkFences(page('sh', '', 'scoot --bogus\n'), help, keys), ['`scoot`: no flag `--bogus`']);
expect('a bash block is checked', checkFences(page('bash', '', 'scoot --bogus\n'), help, keys), ['`scoot`: no flag `--bogus`']);
expect('an unchecked sh block is exempt', checkFences(page('sh', ' unchecked', 'scoot --bogus\n'), help, keys), []);
expect('a text block is never checked', checkFences(page('text', '', 'scoot --bogus\n'), help, keys), []);

// The real files: a planted wrong flag and a wrong key fail, their
// corrections pass.
const realHelp = loadHelp();
const realKeys = loadKeys();
for (const binary of ['scoot', 'scoot-look', 'scootbar', 'scootbg', 'scootnotify', 'scootlaunch', 'scootlock', 'scootgreet']) {
  if (!realHelp.has(binary)) failures.push(`cli-help: no help text for ${binary}`);
}
for (const file of ['config.toml', 'bar.toml', 'notify.toml', 'look.toml']) {
  if (!realKeys.has(file)) failures.push(`config-keys: no key list for ${file}`);
}
expect('real: a planted wrong flag fails', checkShell('scootbar daemon --hieght 32\n', realHelp), [
  '`scootbar`: no flag `--hieght`',
]);
expect('real: the right flag passes', checkShell('scootbar daemon --height 32\n', realHelp), []);
expect('real: a request is not a look command', checkShell('scoot look windows\n', realHelp), [
  '`scoot look`: no command `windows`',
]);
expect('real: a look command is not a request', checkShell('scoot msg validate ./x\n', realHelp), [
  '`scoot msg`: no command `validate`',
]);
expect('real: prose is not a command', checkShell('scoot msg the\nscootbar msg daemon\n', realHelp), [
  '`scoot msg`: no command `the`',
  '`scootbar msg`: no command `daemon`',
]);
expect('real: the ticket\'s wrong binary fails', checkShell('scoot look contrast ./dusk\n', realHelp), [
  '`scoot look`: no command `contrast`',
]);
expect('real: a planted wrong key fails', checkToml('[layout]\ngapp = 8\n', 'config.toml', realKeys), [
  'config.toml: no key `layout.gapp`',
]);
expect('real: a planted wrong bar key fails', checkToml('[bar]\nheigth = 32\n', 'bar.toml', realKeys), [
  'bar.toml: no key `bar.heigth`',
]);
expect('real: the right bar key passes', checkToml('[bar]\nheight = 32\n', 'bar.toml', realKeys), []);

if (failures.length > 0) {
  console.error('test-snippet-names: FAIL');
  for (const failure of failures) console.error(`  - ${failure}`);
  process.exit(1);
}
console.log('test-snippet-names: ok (wrong commands, flags and keys fail; real ones, values and opt-outs pass)');
