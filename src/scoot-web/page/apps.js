// The windows of the page: pretended programs, so that there is something to arrange.
import { Open, now } from './kernel.js';
import { Window } from './window.js';

const dec = new TextDecoder();
const K = { Enter: 0xff0d, Back: 0xff08, Tab: 0xff09, Up: 0xff52, Down: 0xff54, Left: 0xff51, Right: 0xff53, PageUp: 0xff55, PageDown: 0xff56 };
const LOOK = '/run/scoot-look-wayland-1/look/foot.ini';

/** The colors of a terminal as the look that is on writes them for foot. */
export function theme(k) {
  const t = { bg: '15131a', fg: 'f1efea', alpha: 0.9, c: [] }, text = k.files.get(k.real(LOOK))?.data;
  for (const line of text ? dec.decode(text).split('\n') : []) {
    const [, a, b] = line.match(/^\s*([\w-]+)\s*=\s*(\S+)/) ?? []; let m;
    if (a === 'background') t.bg = b; else if (a === 'foreground') t.fg = b; else if (a === 'alpha') t.alpha = +b; else if ((m = a?.match(/^(regular|bright)([0-7])$/))) t.c[+m[2] + (m[1] === 'bright' ? 8 : 0)] = b;
  }
  return t;
}
const ground = (t) => `rgba(${[0, 2, 4].map((i) => parseInt(t.bg.slice(i, i + 2), 16)).join(',')},${t.alpha})`;

export class Terminal {
  title = 'Terminal'; id = 'foot'; size = [620, 420]; lines = ['']; text = ''; past = []; at = 0; back = 0; cwd = '/home/you'; busy = 0;
  constructor(k, env, first) { this.k = k; this.env = env; this.say('\x1b[90mA pretended terminal. The commands `scoot msg` and `scoot look` are the real ones; try `help`.\x1b[0m\n'); this.prompt(); for (const c of first ?? []) this.run(c); }
  prompt() { this.say(`\x1b[33m${this.cwd.replace('/home/you', '~')}\x1b[0m $ `); }
  say(text) {
    for (const [i, part] of text.replace(/\r/g, '').split('\n').entries()) { if (i) this.lines.push(''); this.lines[this.lines.length - 1] += part; }
    if (this.lines.length > 2000) this.lines.splice(0, this.lines.length - 2000);
    this.back = 0; this.window?.redraw();
  }
  key(s, text, mods) {
    if (mods & 4) { if (text === 'c') { if (this.busy) { this.k.procs.find((p) => p.pid === this.busy)?.exit(2); } else { this.say(this.text + '^C\n'); this.text = ''; this.prompt(); } } else if (text === 'l') { this.lines = ['']; this.prompt(); } else if (text === 'u') this.text = ''; else if (text === 'd' && !this.text) this.window.exit(0); return; }
    if (s === K.PageUp) this.back += 10; else if (s === K.PageDown) this.back = Math.max(0, this.back - 10);
    if (this.busy) return;
    if (s === K.Enter) { const c = this.text; this.text = ''; this.say(c + '\n'); if (c.trim()) this.past.push(c); this.at = this.past.length; this.command(c); } else if (s === K.Back) this.text = this.text.slice(0, -1);
    else if (s === K.Up || s === K.Down) { this.at = Math.min(this.past.length, Math.max(0, this.at + (s === K.Up ? -1 : 1))); this.text = this.past[this.at] ?? ''; } else if (s === K.Tab) { const all = ['help', 'scoot msg windows', 'scoot msg outputs', 'scoot msg action', 'scoot look list', 'scoot look apply linen', 'scoot look apply afterglow', 'scootlaunch', 'clear', 'exit']; const c = all.filter((x) => x.startsWith(this.text)); if (c.length === 1) this.text = c[0]; } else this.text += text;
  }
  wheel(v) { this.back = Math.max(0, Math.min(this.lines.length - 1, this.back - Math.round(v / 8))); }
  run(c) { this.say(c + '\n'); this.command(c); }
  where(p = '') { const out = []; for (const x of (p.startsWith('/') ? p : p.startsWith('~') ? '/home/you' + p.slice(1) : `${this.cwd}/${p}`).split('/')) if (x === '..') out.pop(); else if (x && x !== '.') out.push(x); return this.k.real('/' + out.join('/')); }
  command(line) {
    const [name, ...a] = (line.match(/"[^"]*"|'[^']*'|\S+/g) ?? []).map((w) => w.replace(/^(["'])(.*)\1$/, '$2')), k = this.k;
    const done = (text = '') => { this.say(text && !text.endsWith('\n') ? text + '\n' : text); this.prompt(); };
    switch (name) {
      case undefined: return done();
      case 'help': return done('scoot msg windows         what is open, from the compositor itself\nscoot msg action focus-column left\nscoot look list           the looks there are\nscoot look apply linen    another look, live\nscootlaunch               the launcher\nps, ls, cd, cat, echo, date, clear, exit\n');
      case 'clear': this.lines = ['']; return this.prompt();
      case 'exit': return this.window.exit(0);
      case 'echo': return done(a.join(' '));
      case 'date': return done(new Date().toString());
      case 'pwd': return done(this.cwd);
      case 'whoami': return done('you');
      case 'uname': return done('WebAssembly, pretending to be Linux');
      case 'ps': return done(' PID   MEMORY   TURNS  NAME\n' + k.procs.map((p) => `${String(p.pid).padStart(4)} ${p.x ? String((p.x.memory.buffer.byteLength / 1048576).toFixed(1)).padStart(6) + 'MB' : '    page'} ${String(p.turns).padStart(7)}  ${p.name}${p.x ? '' : ' (pretended)'}`).join('\n'));
      case 'cd': { const p = this.where(a[0] ?? '~'); if (!k.files.get(p)?.dir) return done(`cd: ${a[0]}: no such folder`); this.cwd = p; return done(); }
      case 'ls': { const p = this.where(a.find((x) => !x.startsWith('-'))); try { return done(k.list(p).trim().split('\n').sort().map((x) => (x.endsWith('/') ? `\x1b[34m${x}\x1b[0m` : x)).join('  ')); } catch { return done(`ls: ${a[0] ?? p}: no such folder`); } }
      case 'cat': { const d = k.files.get(this.where(a[0]))?.data; return done(d ? dec.decode(d.subarray(0, 20000)) : `cat: ${a[0] ?? ''}: no such file`); }
      default: {
        if (!k.programs.has(name)) return done(`${name}: not in this page. Try \`help\`.`);
        const out = new Open('file', { node: { data: new Uint8Array() }, tell: (b) => this.say(dec.decode(b)) });
        const pid = k.spawn([name, ...a], { ...this.env, PATH: '/bin' }, [null, out, out], this);
        if (name !== 'scoot') return done();
        this.busy = pid;
        this.then = () => { if (k.procs.some((p) => p.pid === pid)) return; this.busy = 0; this.then = null; this.prompt(); };
        k.onEnd(pid, () => { this.then?.(); this.window?.redraw(); });
      }
    }
  }
  draw(c, w, h) {
    const t = (this.t = theme(this.k)), size = 13.5, high = 20, left = 14, top = 12;
    c.fillStyle = ground(t); c.fillRect(0, 0, w, h);
    c.font = `${size}px "JetBrains Mono", monospace`; c.textBaseline = 'middle';
    const wide = c.measureText('M').width, cols = Math.max(8, Math.floor((w - 2 * left) / wide)), rows = Math.max(1, Math.floor((h - 2 * top) / high));
    const all = [], last = this.lines.length - 1;
    const from = Math.max(0, last - rows - this.back - 40);
    for (let i = from; i <= last; i++) {
      const row = []; let ink = '#' + t.fg, line = this.lines[i] + (i === last && !this.busy ? this.text : ''), n = 0;
      let cells = [];
      for (const p of line.split(/(\x1b\[[\d;]*m)/)) { const m = p.match(/^\x1b\[([\d;]*)m$/); if (m) { const v = +m[1].split(';').pop(); ink = '#' + (v >= 30 && v < 38 ? t.c[v - 30] : v >= 90 && v < 98 ? t.c[v - 82] : t.fg); if (ink === '#undefined') ink = '#' + t.fg; } else for (const ch of p) { if (n === cols) { all.push(cells); cells = []; n = 0; } cells.push([ch, ink]); n++; } }
      all.push(cells);
    }
    const end = Math.max(rows, all.length - this.back), show = all.slice(Math.max(0, end - rows), end);
    show.forEach((cells, y) => { let i = 0; while (i < cells.length) { let j = i, s = ''; while (j < cells.length && cells[j][1] === cells[i][1]) s += cells[j++][0]; c.fillStyle = cells[i][1]; c.fillText(s, left + i * wide, top + (y + 0.5) * high); i = j; } });
    if (!this.back && !this.busy) { const y = show.length - 1, x = show[y].length; c.fillStyle = '#' + (t.c[3] ?? t.fg); if (this.window.focused) c.fillRect(left + x * wide, top + y * high + 2, wide, high - 4); else { c.strokeStyle = c.fillStyle; c.strokeRect(left + x * wide + 0.5, top + y * high + 2.5, wide - 1, high - 5); } }
  }
}

/** Text to read, or to write in. */
export class Page {
  size = [560, 420]; top = 0;
  constructor(k, id, title, text, write) { Object.assign(this, { k, id, title, text, write }); }
  key(s, text) { if (s === K.Down) this.top += 24; else if (s === K.Up) this.top -= 24; else if (this.write) { if (s === K.Back) this.text = this.text.slice(0, -1); else if (s === K.Enter) this.text += '\n'; else this.text += text; } }
  wheel(v) { this.top += v * 2; }
  draw(c, w, h) {
    const t = theme(this.k), left = 26; c.fillStyle = ground({ ...t, alpha: 1 }); c.fillRect(0, 0, w, h); c.textBaseline = 'alphabetic';
    const rows = []; let y = 24;
    for (const line of this.text.split('\n')) {
      const head = line.startsWith('# '), key = line.match(/^- (.+?): (.*)$/), font = head ? '600 21px Inter, sans-serif' : '14.5px Inter, sans-serif', high = head ? 32 : 22, x = left + (key ? 170 : 0);
      c.font = font;
      if (key) { c.font = '13px "JetBrains Mono", monospace'; rows.push([key[1], left, y + high - 6, c.font, '#' + (t.c[3] ?? t.fg)]); c.font = font; }
      let now = '';
      for (const word of (head ? line.slice(2) : key ? key[2] : line).split(' ')) { if (now && c.measureText(now + ' ' + word).width > w - left - x) { rows.push([now, x, y + high - 6, font]); y += high; now = word; } else now = now ? now + ' ' + word : word; }
      rows.push([now, x, y + high - 6, font]); y += high;
    }
    this.top = Math.max(0, Math.min(this.top, y + 20 - h));
    for (const [s, x, at, font, ink] of rows) { c.font = font; c.fillStyle = ink ?? '#' + t.fg; c.fillText(s, x, at - this.top); }
    if (this.write && this.window.focused) { const [s, x, at, font] = rows.at(-1); c.font = font; c.fillStyle = '#' + (t.c[3] ?? t.fg); c.fillRect(x + c.measureText(s).width + 1, at - this.top - 14, 2, 18); }
  }
}

const WELCOME = `# scoot, in this tab
This is the real compositor, bar, launcher and wallpaper, built as WebAssembly. There is no virtual machine and no server: scoot draws every pixel with the processor.

# Keys
Alt stands in for Super, which browsers keep to themselves.
- Alt Enter: another terminal
- Alt D: the launcher
- Alt H, Alt L: go between columns
- Alt Shift H, L: move a column
- Alt R: another width
- Alt F: fullscreen
- Alt Q: close the window
- Alt Shift T: the other look

# What is pretended
The Linux under it: files, sockets and shared memory are a few hundred lines of JavaScript. So are these windows, which speak to scoot as any Wayland program does.`;

export function open(k, name, env, scale) {
  const app = name === 'foot' ? new Terminal(k, env) : name === 'welcome' ? new Page(k, 'welcome', 'Welcome', WELCOME) : new Page(k, 'notes', 'Notes', 'Type here. ', true);
  return new Window(k, app, { scale });
}
