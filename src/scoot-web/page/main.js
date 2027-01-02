// Starts scoot in a page: its files, its programs, the screen and the hands.
import { Kernel } from './kernel.js';
import { xkb } from './xkb.js';
import { open } from './apps.js';

const began = performance.now(), screen = document.querySelector('canvas'), paper = screen.getContext('2d', { alpha: false });
const ask = new URLSearchParams(location.search);
export const k = new Kernel();
export const told = { frames: 0, paint: 0, log: [] };
k.onLog = (who, text) => { told.log.push(`${who}: ${text}`); if (ask.has('log')) console.log(`${who}: ${text}`); };
globalThis.scoot = { k, told };

/** A packed file, opened here unless the server's answer was already opened on the way. */
const fetched = async (name) => {
  const r = await fetch(name); if (!r.ok) throw new Error(`${name}: ${r.status}`);
  const b = new Uint8Array(await r.arrayBuffer());
  return b[0] === 0x1f && b[1] === 0x8b ? new Response(b).body.pipeThrough(new DecompressionStream('gzip')) : new Response(b).body;
};
const scale = Math.max(1, Math.min(3, +(ask.get('scale') ?? Math.round(devicePixelRatio)))) || 1;
const size = () => [Math.max(320, Math.floor(innerWidth)) * scale, Math.max(240, Math.floor(innerHeight - (matchMedia('(pointer: coarse)').matches ? 52 : 0))) * scale];

async function start() {
  if (!WebAssembly.Suspending) throw new Error('This browser cannot pause WebAssembly yet (it is called JSPI). Chrome and Edge can from version 137, Firefox from 153 and Safari from 27.');
  const [pack, module] = await Promise.all([
    fetched('files.pack.gz').then((b) => new Response(b).arrayBuffer()),
    fetched('scoot.wasm.gz').then((r) => WebAssembly.compileStreaming(new Response(r, { headers: { 'content-type': 'application/wasm' } }))),
  ]);
  told.loaded = performance.now() - began;
  const n = new DataView(pack).getUint32(0, true), list = JSON.parse(new TextDecoder().decode(new Uint8Array(pack, 4, n)));
  let at = 4 + n;
  for (const [path, bytes] of list) { k.write(path, new Uint8Array(pack, at, bytes)); at += bytes; }
  const font = (family, path, more) => { const f = new FontFace(family, k.files.get(path).data, more); document.fonts.add(f); return f.load(); };
  await Promise.all([font('Inter', '/usr/share/fonts/InterVariable.ttf', { weight: '100 900' }), font('JetBrains Mono', '/usr/share/fonts/JetBrainsMono[wght].ttf', { weight: '100 800' })]);
  // A phone shows one column at a time.
  const narrow = innerWidth < 700 ? '[layout]\ncolumn_widths = [1.0]\n\n' : '';
  k.write('/home/you/.config/scoot/config.toml', `${narrow}[output]\nscale = ${scale}.0\n\n[binds]\n"super+d" = "spawn scootlaunch"\n`);
  for (const d of ['/home/you/.local', '/home/you/.local/state', '/home/you/.local/state/scootbg', '/home/you/Documents']) k.mkdir(d);
  for (const [id, name, say] of [['foot', 'Terminal', 'A pretended shell, real scoot commands'], ['welcome', 'Welcome', 'What this is, and its keys'], ['notes', 'Notes', 'A page to write on']]) k.write(`/usr/share/applications/${id}.desktop`, `[Desktop Entry]\nType=Application\nName=${name}\nComment=${say}\nExec=${id}\n`);

  const env = { XDG_RUNTIME_DIR: '/run', HOME: '/home/you', USER: 'you', LANG: 'C.UTF-8', PATH: '/bin', SCOOT_LOOKS_DIR: '/usr/share/scoot/looks' };
  const inside = { ...env, WAYLAND_DISPLAY: 'wayland-1', SCOOT_SOCKET: '/run/scoot.sock', SCOOT_LOOK_STATE: '/run/scoot-look-wayland-1' };
  const whole = (which) => async (p) => { p.whole = true; await p.load(module, xkb); await p.main('web_main', which); };
  let up, ready = new Promise((r) => { up = r; });
  k.programs.set('scoot', async (p) => {
    if (p.args.length > 1) return whole(2)(p);
    p.sleeps = true; await p.load(module, xkb);
    const [w, h] = size(), s = p.x.web_begin(w, h);
    if (!s) return p.exit(1);
    const tell = (what, number = 0, a = 0, b = 0) => { if (p.over) return; p.x.web_do(s, what, number, a, b); p.waits = null; k.onWork(); };
    p.step = () => { const over = p.x.web_do(s, 0, 0, 0, 0) !== 0; if (!over) show(p, s); return !over; };
    p.running = false; hands(tell); touch(tell); up();
    k.onEnd(p.pid, () => { document.body.classList.add('over'); });
  });
  k.programs.set('scootbar', async (p) => {
    if (p.args.length > 1) return whole(3)(p);
    p.sleeps = true; await p.load(module);
    const b = p.x.bar_begin(); if (!b) return p.exit(1);
    p.step = () => p.x.bar_turn(b) === 0; p.running = false;
  });
  k.programs.set('scootlaunch', whole(0));
  k.programs.set('scootbg', whole(1));
  k.onSpawn = (argv) => { const name = argv[0].slice(argv[0].lastIndexOf('/') + 1); return ['foot', 'welcome', 'notes'].includes(name) ? open(k, name, inside, scale).pid : 0; };
  k.onWork = soon;
  // The pretended windows take the colors of a new look at once.
  k.onLink = (path) => { if (path.endsWith('/look')) for (const p of k.procs) p.redraw?.(); };

  await new Promise((done) => { k.onEnd(k.spawn(['scoot', 'look', 'apply', ask.get('look') ?? 'afterglow', '--no-toolkit', '--no-helix', '--no-btop'], env), done); soon(); });
  k.spawn(['scoot'], env); await ready;
  k.spawn(['scootbar'], inside); open(k, 'welcome', inside, scale); open(k, 'foot', inside, scale); soon();
  told.up = performance.now() - began;
  document.body.classList.add('up');
}

/** Copies what changed of the frame: scoot has blue first, a canvas red. */
let words, last = 0;
function show(p, s) {
  words ??= p.x.malloc(37 * 8) >>> 0;
  p.x.web_frame(s, words, 37);
  const [from, w, h, frames, n] = [0, 1, 2, 3, 4].map((i) => p.u64(words + i * 8));
  if (frames === last) return;
  const t = performance.now(), fresh = screen.width !== w || screen.height !== h;
  if (fresh) { screen.width = w; screen.height = h; }
  const skipped = frames !== last + 1; last = frames;
  const all = new Uint32Array(p.x.memory.buffer, from, w * h);
  const rects = fresh || skipped ? [[0, 0, w, h]] : Array.from({ length: n }, (_, i) => [0, 1, 2, 3].map((j) => p.u64(words + (5 + i * 4 + j) * 8)));
  for (const [x0, y0, x1, y1] of rects) {
    const rw = x1 - x0, rh = y1 - y0; if (rw <= 0 || rh <= 0) continue;
    const image = new ImageData(rw, rh), to = new Uint32Array(image.data.buffer); let o = 0;
    for (let y = y0; y < y1; y++) for (let i = y * w + x0, e = i + rw; i < e; i++) { const v = all[i]; to[o++] = 0xff000000 | (v & 0xff00) | ((v & 255) << 16) | ((v >>> 16) & 255); }
    paper.putImageData(image, x0, y0);
  }
  told.frames++; told.paint += performance.now() - t;
}

/** Runs all until nobody has anything to do, and sleeps till then. */
let timer = 0, asked = false; const post = new MessageChannel();
post.port1.onmessage = () => { asked = false; clearTimeout(timer); const next = k.run(8), ms = next - performance.now(); if (ms <= 0) soon(); else if (next < Infinity) timer = setTimeout(soon, Math.min(ms, 2 ** 30)); };
function soon() { if (!asked) { asked = true; post.port2.postMessage(0); } }

const codes = { Escape: 1, Minus: 12, Equal: 13, Backspace: 14, Tab: 15, BracketLeft: 26, BracketRight: 27, Enter: 28, ControlLeft: 29, Semicolon: 39, Quote: 40, Backquote: 41, ShiftLeft: 42, Backslash: 43, Comma: 51, Period: 52, Slash: 53, ShiftRight: 54, AltLeft: 125, MetaLeft: 125, MetaRight: 125, AltRight: 56, Space: 57, CapsLock: 58, NumpadEnter: 28, ControlRight: 97, Home: 102, ArrowUp: 103, PageUp: 104, ArrowLeft: 105, ArrowRight: 106, End: 107, ArrowDown: 108, PageDown: 109, Insert: 110, Delete: 111 };
[['1234567890', 2], ['QWERTYUIOP', 16], ['ASDFGHJKL', 30], ['ZXCVBNM', 44]].forEach(([s, n]) => [...s].forEach((c, i) => { codes[(c < 'A' ? 'Digit' : 'Key') + c] = n + i; }));
for (let i = 1; i <= 10; i++) codes['F' + i] = 58 + i;

function hands(tell) {
  const key = (e, down) => { const c = codes[e.code]; if (!c || e.code === 'F5') return; e.preventDefault(); if (!e.repeat) tell(1, c, down); };
  addEventListener('keydown', (e) => key(e, 1)); addEventListener('keyup', (e) => key(e, 0));
  addEventListener('blur', () => tell(2));
  const at = (e) => { const r = screen.getBoundingClientRect(); tell(3, 0, (e.clientX - r.left), (e.clientY - r.top)); };
  screen.addEventListener('pointermove', at);
  const button = (e, down) => { e.preventDefault(); at(e); const b = { 0: 0x110, 1: 0x112, 2: 0x111 }[e.button]; if (b) tell(4, b, down); if (down) { screen.setPointerCapture(e.pointerId); focus(); } };
  screen.addEventListener('pointerdown', (e) => button(e, 1)); screen.addEventListener('pointerup', (e) => button(e, 0));
  screen.addEventListener('contextmenu', (e) => e.preventDefault());
  screen.addEventListener('wheel', (e) => { e.preventDefault(); const f = e.deltaMode ? 40 : 1.2; tell(5, 0, Math.round(e.deltaY * f), Math.round(e.deltaX * f)); }, { passive: false });
  addEventListener('resize', () => tell(6, 0, ...size()));
}

/** Where there is no keyboard: buttons for the main keys, and a field that brings the screen's own. */
function touch(tell) {
  if (!matchMedia('(pointer: coarse)').matches) return;
  const bar = document.querySelector('nav'), field = document.querySelector('input'); bar.hidden = false; screen.classList.add('short');
  const press = (...c) => { for (const x of c) tell(1, x, 1); for (const x of c.reverse()) tell(1, x, 0); };
  const does = { launcher: () => { press(125, 32); field.focus(); }, left: () => press(125, 35), right: () => press(125, 38), look: () => press(125, 42, 20), close: () => press(125, 16), keys: () => field.focus() };
  for (const b of bar.querySelectorAll('button')) { b.addEventListener('pointerdown', (e) => e.preventDefault()); b.addEventListener('click', () => does[b.name]()); }
  const plain = { ' ': 57, '-': 12, '=': 13, '.': 52, ',': 51, '/': 53, "'": 40, ';': 39 };
  field.addEventListener('beforeinput', (e) => {
    e.preventDefault();
    if (e.inputType.startsWith('delete')) return press(14);
    if (e.inputType === 'insertLineBreak') return press(28);
    for (const c of e.data ?? '') { const n = plain[c] ?? codes['Key' + c.toUpperCase()] ?? codes['Digit' + c]; if (n) c >= 'A' && c <= 'Z' ? press(42, n) : press(n); }
  });
  field.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); press(28); } else if (!codes[e.code] || e.key === 'Unidentified') e.stopPropagation(); });
}

start().catch((e) => { document.body.classList.add('over'); document.querySelector('p').textContent = e.message; console.error(e); });
