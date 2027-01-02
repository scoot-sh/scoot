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

// A small help copy: a command tree, then pages. Only the tree decides
// command words; the pages are for flags.
const help = new Map([
  [
    'scoot',
    parseHelp(
      'scoot',
      `@@ commands: scoot: msg look help
@@ commands: scoot msg: windows screenshot action
@@ commands: scoot msg action: focus-column spawn quit
@@ commands: scoot look: apply list validate target
@@ commands: scoot look target: add
@@ page: scoot
USAGE:
    scoot --headless [OPTIONS] [-- COMMAND...]
    scoot look COMMAND [--json]
    scoot msg REQUEST
    scoot ffmpeg | grep
@@ page: scoot msg
REQUESTS:
    windows     every window
    screenshot [--out PATH]
    action NAME
the daemon answers; apply it again
@@ page: scoot look
COMMANDS:
    apply       render and swap a look (--for SECONDS)
    list        the catalog
`,
    ),
  ],
  [
    'scootnotify',
    parseHelp(
      'scootnotify',
      '@@ commands: scootnotify: daemon msg\n@@ commands: scootnotify msg: dnd list\n@@ commands: scootnotify msg dnd: on off toggle status\n  scootnotify msg dnd [on|off|toggle|status]\n',
    ),
  ],
  ['scoot-look', parseHelp('scoot-look', '@@ commands: scoot-look: validate contrast\n  scoot-look validate <dir> [--origin user]\n')],
  ['scootlock', parseHelp('scootlock', '@@ commands: scootlock:\n  scootlock [--grace SECONDS]\n  --ink-color, --fill-color HEX\n')],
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
  checkShell("scoot look apply afterglow\nscoot msg action focus-column left\nscoot look COMMAND [--json]\nscoot msg screenshot --out \"$dir/a b.png\"\nscoot msg <request>\n", help),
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
// What can stand before a command: each form must reach `scoot msg windos`
// and let `scoot msg windows` through.
for (const [before, after = ''] of [
  ['if ', '; then true; fi'],
  ['if true; then ', '; fi'],
  ['if false; then true; elif ', '; then true; fi'],
  ['if false; then true; else ', '; fi'],
  ['while ', '; do true; done'],
  ['until ', '; do true; done'],
  ['while true; do ', '; done'],
  ['! '],
  ['if ! ', '; then true; fi'],
  ['{ ', '; }'],
  ['sudo -E '],
  ['sudo -u user '],
  ['sudo -Eu user '],
  ['sudo -uuser '],
  ['sudo --user user '],
  ['sudo --user=user -- '],
  ['sudo FOO=1 '],
  ['env -i FOO=1 '],
  ['env -u FOO '],
  ['exec -a name '],
  ['time -p '],
  ['timeout 5 '],
  ['timeout -k 1 -s KILL 5s '],
  ['timeout --kill-after=1 --signal KILL 5 '],
  ['watch -n 1 '],
  ['watch -n1 -d '],
  ['echo a | xargs '],
  ['echo a | xargs -I {} -P4 '],
  ['nice '],
  ['nice -n 10 '],
  ['nice -10 '],
  ['sudo -E timeout 5 nice '],
]) {
  expect(`a command is checked after \`${before}\``, checkShell(`${before}scoot msg windos${after}\n`, help), [
    '`scoot msg`: no command `windos`',
  ]);
  expect(`a right command passes after \`${before}\``, checkShell(`${before}scoot msg windows${after}\n`, help), []);
}
expect(
  'a wrapper\'s own words are not the command',
  checkShell('sudo -u scoot foot --bogus\ntimeout 5 foot scoot --bogus\necho if scoot --bogus\ncommand -v scoot\nsudo\ntimeout -k\n', help),
  [],
);

// A flag before the command word: the walk goes on past one that takes no
// value, and stops at one whose value the next word may be.
expect('a word after a flag with no value is checked', checkShell('scoot look --json aply\n', help), [
  '`scoot look`: no command `aply`',
]);
expect('a word after a flag with its value attached is checked', checkShell('scoot look --for=20 aply\n', help), [
  '`scoot look`: no command `aply`',
]);
expect(
  'a right command after a flag passes, and so does a flag\'s value',
  checkShell('scoot look --json apply linen\nscoot look --for 20 apply\nscoot msg --out shot.png\nscoot-look --origin user\nscootlock --grace five\nscootlock --ink-color ffffff\n', help),
  [],
);
expect('a continued line is one command', checkShell('scoot --headless \\\n  --nope\n', help), [
  '`scoot`: no flag `--nope`',
]);
expect('a binary with no help file is not checked', checkShell('scootbg --anything\n', help), []);
expect('a scoot name inside a word is not a command', checkShell('echo scoot --bogus\n./scoot --bogus\n', help), []);
expect('a command among alternatives passes', checkShell('scootnotify msg dnd toggle\n', help), []);
expect('a word outside the alternatives fails', checkShell('scootnotify msg dnd flip\n', help), [
  '`scootnotify msg dnd`: no command `flip`',
]);
expect('a binary with an empty tree takes no command word', checkShell('scootlock on\n', help), [
  '`scootlock`: no command `on`',
]);

// The tree, not the pages: a word passes only under the command that takes
// it, wherever else it appears (another page, prose, a usage line that
// runs into a pipe).
for (const [line, parent, word] of [
  ['scoot windows', 'scoot', 'windows'],
  ['scoot screenshot --out a.png', 'scoot', 'screenshot'],
  ['scoot focus-column left', 'scoot', 'focus-column'],
  ['scoot msg focus-column left', 'scoot msg', 'focus-column'],
  ['scoot msg quit', 'scoot msg', 'quit'],
  ['scoot msg action windows', 'scoot msg action', 'windows'],
  ['scoot msg validate x', 'scoot msg', 'validate'],
  ['scoot look windows', 'scoot look', 'windows'],
  ['scoot msg apply afterglow', 'scoot msg', 'apply'],
  ['scoot msg the', 'scoot msg', 'the'],
  ['scoot ffmpeg', 'scoot', 'ffmpeg'],
  ['scoot look target remove ./pack', 'scoot look target', 'remove'],
  ['scootnotify msg daemon', 'scootnotify msg', 'daemon'],
  ['scootnotify msg msg', 'scootnotify msg', 'msg'],
]) {
  expect(`a word outside its parent's list fails: ${line}`, checkShell(`${line}\n`, help), [
    `\`${parent}\`: no command \`${word}\``,
  ]);
}
expect(
  'each command passes under its own parent',
  checkShell('scoot msg windows\nscoot look apply linen\nscoot look validate ./x\nscoot look target add ./pack\nscoot msg action focus-column left\nscoot msg action quit\n', help),
  [],
);
expect('a command with no list takes values', checkShell('scoot look apply windows msg\n', help), []);

// Transcripts, quoted values and spawned programs.
expect('a prompted line is checked', checkShell('$ scoot msg windos\n{"windows": []}\n', help), [
  '`scoot msg`: no command `windos`',
]);
expect(
  'a transcript\'s output lines are not commands',
  checkShell('$ scoot msg windows\nscoot --bogus is what it printed\n', help),
  [],
);
expect(
  'the lines before a transcript\'s first prompt are commands',
  checkShell('scoot msg windos\n$ scoot msg windows\n', help),
  ['`scoot msg`: no command `windos`'],
);
expect('a $( inside double quotes is a command', checkShell('echo "$(scoot msg windos)"\necho "`scoot --bogus`"\n', help), [
  '`scoot msg`: no command `windos`',
  '`scoot`: no flag `--bogus`',
]);
expect('a quoted value is not a flag', checkShell('scoot msg screenshot --out "--weird"\n', help), []);
expect('a quoted scoot is a value', checkShell('echo "scoot windows"\nprintf "%s" "scoot msg x"\n', help), []);
expect(
  'what follows spawn is another program\'s',
  checkShell('scoot msg action spawn foot --server\n', help),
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
for (const binary of ['scoot', 'scoot-look', 'scootbar', 'scootbg', 'scootnotify', 'scootlaunch', 'scootlock', 'scootsettings', 'scootgreet']) {
  if (!realHelp.has(binary)) failures.push(`cli-help: no help text for ${binary}`);
}
for (const file of ['config.toml', 'bar.toml', 'notify.toml', 'look.toml']) {
  if (!realKeys.has(file)) failures.push(`config-keys: no key list for ${file}`);
}
expect('real: a planted wrong flag fails', checkShell('scootbar daemon --hieght 32\n', realHelp), [
  '`scootbar`: no flag `--hieght`',
]);
expect('real: a wrong request after --json fails', checkShell('scoot msg --json windos\n', realHelp), [
  '`scoot msg`: no command `windos`',
]);
expect('real: a wrong topic after msg help fails', checkShell('scoot msg help windos\nscoot msg help config\n', realHelp), [
  '`scoot msg help`: no command `windos`',
  '`scoot msg help`: no command `config`',
]);
expect('real: the right topic passes', checkShell('scoot msg help windows\nscoot help config\n', realHelp), []);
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
for (const line of [
  'scoot windows',
  'scoot screenshot --out a.png',
  'scoot type',
  'scoot keyboard',
  'scoot focus-column',
  'scoot msg focus-column left',
  'scoot msg quit',
  'scoot msg action windows',
  'scoot msg action screenshot',
  'scootnotify msg daemon',
  'scootnotify msg msg',
  'scoot ffmpeg',
  'scootgreet answer',
  'scootgreet descriptor N',
  'scootgreet exits',
  'scootlock dies',
  'scootlock on',
  'scootnotify section',
  'scoot help enabled',
  'scootbar msg machine-readable',
]) {
  const got = checkShell(`${line}\n`, realHelp);
  if (got.length !== 1 || !got[0].includes('no command')) {
    failures.push(`real: a wrong-parent or prose word fails: ${line}: got [${got.join(' | ')}]`);
  }
}
expect(
  'real: the corrected commands pass',
  checkShell('scoot msg windows\nscoot msg screenshot --out a.png\nscoot msg action focus-column left\nscoot msg action quit\nscootnotify msg dnd on\nscootgreet login\nscoot-look validate ./x\n', realHelp),
  [],
);

// Brute force over the real trees: under every command the tree lists,
// every word that appears anywhere in that binary's help passes exactly
// when the tree lists it there (the Rust tests check each list against the
// binary's parser).
let tried = 0;
for (const [binary, parsed] of realHelp) {
  const words = new Set(parsed.all.match(/[a-z][a-z0-9-]*/g));
  words.add('zz-not-a-command');
  for (const [path, takes] of parsed.commands) {
    for (const word of words) {
      tried += 1;
      const got = checkShell(`${path} ${word}\n`, realHelp);
      const refused = got.some((p) => p.includes('no command'));
      if (refused === takes.has(word)) {
        failures.push(`real brute force: \`${path} ${word}\` ${refused ? 'refused' : 'passed'}: [${got.join(' | ')}]`);
      }
    }
  }
  if (!parsed.commands.has(binary)) failures.push(`cli-help: ${binary} lists no command tree`);
}
if (tried < 1000) failures.push(`real brute force tried only ${tried} words`);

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
