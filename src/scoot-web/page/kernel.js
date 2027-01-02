// The Linux that scoot's programs find in a page: files, sockets, shared memory, timers and
// waiting, for programs that each are a WebAssembly module with a memory of its own. Nothing
// here knows Wayland or scoot. Programs never sleep: each takes one turn when what it last
// waited for has come.

// The numbers Blood's std has for errors on wasm32.
export const E = { NOENT: 2, CHILD: 10, AGAIN: 35, EXIST: 17, NOTDIR: 20, ISDIR: 21, INVAL: 22, NOTTY: 25, PIPE: 32, CONNREFUSED: 61, NOSYS: 78, BADF: 9, PERM: 1, AFNOSUPPORT: 47, NOTEMPTY: 66 };
class Exit { constructor(code) { this.code = code; } }
class Err { constructor(code) { this.code = code; } }
const fail = (code) => { throw new Err(code); };
const IN = 1, OUT = 4, HUP = 16, RDHUP = 0x2000;
const enc = new TextEncoder(), dec = new TextDecoder();
export const now = () => performance.now();

/** An open file, whoever has it open. */
export class Open {
  refs = 0;
  constructor(kind, more) { this.kind = kind; Object.assign(this, more); }
}

export class Kernel {
  files = new Map(); // path: {data} | {dir} | {door}
  procs = [];
  ended = new Map(); // what became of those that are gone
  nextPid = 2;
  inode = 10;
  /** Programs by name: each is given the new process and starts it. */
  programs = new Map();
  /** (argv, parent) => pid, or 0 when there is no such program: for what the page does by itself. */
  onSpawn = () => 0;
  /** Called when somebody ought to call `run` soon. */
  onWork = () => {};
  onLog = (who, text) => console.log(`${who}: ${text}`);
  calls = 0;
  waiting = new Map();
  /** Has `f` called once the program has ended. */
  onEnd(pid, f) { if (this.ended.has(pid)) f(); else this.waiting.set(pid, f); }

  constructor() { for (const d of ['/', '/run', '/tmp', '/proc', '/proc/self', '/home', '/home/you', '/etc']) this.mkdir(d); this.write('/proc/self/mountinfo', '1 0 0:1 / / rw - tmpfs tmpfs rw\n'); this.write('/dev/null', ''); }
  mkdir(p) { this.files.set(p, { dir: true, ino: ++this.inode, at: Date.now() }); }
  write(p, data) {
    const dir = p.slice(0, p.lastIndexOf('/')) || '/';
    if (!this.files.has(dir)) { const parts = dir.split('/').slice(1); let at = ''; for (const x of parts) { at += '/' + x; if (!this.files.has(at)) this.mkdir(at); } }
    this.files.set(p, { data: typeof data === 'string' ? enc.encode(data) : data, ino: ++this.inode, at: Date.now() });
  }
  /** Where a path leads, through its links; `last` says whether also through the last one. */
  real(p, last = true, deep = 0) {
    if (this.links === 0 || deep > 20) return p;
    const parts = p.split('/').slice(1); let at = '';
    for (let i = 0; i < parts.length; i++) {
      const n = this.files.get(`${at}/${parts[i]}`);
      if (n?.link && (last || i < parts.length - 1)) return this.real(norm([n.link.startsWith('/') ? n.link : `${at}/${n.link}`, ...parts.slice(i + 1)].join('/')), last, deep + 1);
      at += '/' + parts[i];
    }
    return p;
  }
  links = 0;
  /** Called when a link came to lead elsewhere. */
  onLink = () => {};
  link(p, to) { this.links++; this.files.set(p, { link: to, ino: ++this.inode, at: Date.now() }); }
  /** What is in a folder, a line each. */
  list(p) {
    if (!this.files.get(p)?.dir) fail(this.files.has(p) ? E.NOTDIR : E.NOENT);
    const head = p === '/' ? '/' : p + '/'; let out = '';
    for (const [q, n] of this.files) if (q.startsWith(head) && q !== '/' && !q.includes('/', head.length)) out += q.slice(head.length) + (n.dir || (n.link && this.files.get(this.real(q))?.dir) ? '/' : '') + '\n';
    return out;
  }
  pid() { return this.nextPid++; }

  /** Starts a program by its name; `files` are what it has open. */
  spawn(argv, env, files = [], parent) {
    const name = argv[0] === '/proc/self/exe' ? parent.name : argv[0].slice(argv[0].lastIndexOf('/') + 1), start = this.programs.get(name);
    if (!start) return this.onSpawn(argv, parent);
    const p = new Proc(this, name, env, { args: argv });
    if (argv.length > 1) p.env.PAGE_ARGS = argv.slice(1).join('\n');
    files.forEach((o, fd) => { if (!o) return; if (p.fds[fd]) p.close(fd); p.fds[fd] = o; o.refs++; });
    p.running = true;
    Promise.resolve(start(p)).catch((e) => { this.onLog(name, `cannot start: ${e.stack ?? e}`); p.exit(127); });
    return p.pid;
  }

  pair(a, b, kind = 'stream') {
    const x = new Open('sock', { q: [], pid: a, type: kind }), y = new Open('sock', { q: [], pid: b, type: kind });
    x.peer = y; y.peer = x;
    return [x, y];
  }
  /** A connection from the page itself, or a program of the page's. */
  connect(path, pid) {
    const door = this.files.get(path)?.door;
    if (!door || door.shut) fail(this.files.has(path) ? E.CONNREFUSED : E.NOENT);
    const [ours, theirs] = this.pair(pid, door.pid);
    theirs.refs = 1;
    door.came.push(theirs);
    return ours;
  }
  send(o, data, fds = []) {
    if (!o.peer || o.peer.shut) fail(E.PIPE);
    for (const f of fds) f.refs++;
    o.peer.q.push({ data, fds, at: 0 });
    return data.length;
  }
  drop(o) {
    if (--o.refs > 0) return;
    o.shut = true;
    if (o.kind === 'door') for (const c of o.came) this.drop(c);
    if (o.kind === 'sock') for (const m of o.q) for (const f of m.fds) this.drop(f);
  }

  ready(o) {
    switch (o.kind) {
      case 'sock': { const gone = !o.peer || o.peer.shut; return (o.q.length || gone || o.half ? IN : 0) | OUT | (gone ? HUP | RDHUP : 0); }
      case 'door': return o.came.length ? IN : 0;
      case 'event': return (o.count ? IN : 0) | OUT;
      case 'timer': return o.due && this.ring(o) ? IN : 0;
      case 'proc': return o.ended !== undefined ? IN : 0;
      case 'epoll': { for (const w of o.all.values()) if (this.ready(w.file) & (w.events | HUP)) return IN; return 0; }
      case 'file': case 'mem': return IN | OUT;
      default: return 0;
    }
  }
  ring(t) { const n = t.wall ? Date.now() : now(); return n >= t.due; }
  /** When a wait for it may end by itself, in ms of `now()`. */
  due(o) {
    if (o.kind === 'timer') return o.due ? (o.wall ? now() + o.due - Date.now() : o.due) : Infinity;
    if (o.kind === 'epoll') { let t = Infinity; for (const w of o.all.values()) t = Math.min(t, this.due(w.file)); return t; }
    return Infinity;
  }

  /** Whether what it waits for has come. */
  wakes(p) {
    if (p.over || p.running) return false;
    const w = p.waits;
    if (!w) return true;
    if (now() >= w.until) return true;
    for (const [o, events] of w.all) if (this.ready(o) & (events | HUP)) return true;
    return false;
  }
  /** Lets all take turns until nobody has anything to do; the time of the next that does by itself. */
  run(most = 40) {
    for (let i = 0; i < most; i++) {
      let any = false;
      for (const p of this.procs) if (!p.inTurn && this.wakes(p)) { any = true; p.turn(); }
      if (!any) break;
    }
    let next = Infinity;
    for (const p of this.procs) if (!p.over && !p.running) { if (!p.waits) return now(); next = Math.min(next, p.waits.until); for (const [o] of p.waits.all) next = Math.min(next, this.due(o)); }
    return next;
  }
}

/** What a program may sleep in, where the browser lets WebAssembly wait (JSPI). */
const SLEEPS = new Set(['poll', 'epoll_wait', 'usleep', 'waitpid']);

/** A program: a module, its memory, its files. */
export class Proc {
  fds = [];
  maps = new Map();
  env; cwd = '/';
  waits = null;
  inTurn = false;
  strings = new Map();
  ms = 0; turns = 0;

  constructor(kernel, name, env, more = {}) {
    Object.assign(this, { k: kernel, name, env: { ...env }, pid: kernel.pid(), args: [], handle: new Open('proc', {}) }, more);
    for (let i = 0; i < 3; i++) this.open(new Open('file', { node: { data: new Uint8Array() }, at: 0, log: i > 0 }));
    kernel.procs.push(this);
  }
  async load(module, extra = {}) {
    const env = {};
    for (const i of WebAssembly.Module.imports(module)) env[i.name] = this.bind(i.name, extra);
    this.x = (await WebAssembly.instantiate(module, { env })).exports;
    this.x.__wasm_call_ctors?.();
    this.errno = this.x.malloc(16) >>> 0;
    return this;
  }
  /** `name$params_result`; i is 32 bits, j is 64. */
  bind(name, extra) {
    const [base, shape = '_'] = name.split('$');
    const [params, result] = shape.split('_').length > 1 ? shape.split('_') : ['', ''];
    const f = extra[base.replace(/^scoot_/, '')] ?? calls[base.replace(/^scoot_/, '')];
    const wide = params.includes('j');
    const back = result === 'j' ? (x) => BigInt(x ?? 0) : (x) => x ?? 0;
    const self = this;
    if (!f) { let said = false; return () => { if (!said) { said = true; self.k.onLog(self.name, `(no ${name} here)`); } self.setErrno(E.NOSYS); return back(-1); }; }
    const answer = (...a) => {
      self.k.calls++;
      if (self.k.trace) self.k.trace(self, base, a);
      if (wide) for (let i = 0; i < a.length; i++) if (params[i] === 'j') a[i] = Number(a[i]);
      const bad = (e) => { if (!(e instanceof Err)) throw e; self.setErrno(e.code); return back(-1); };
      try { const r = f.apply(self, a); return r instanceof Promise ? r.then(back, bad) : back(r); } catch (e) { return bad(e); }
    };
    return this.whole && SLEEPS.has(base.replace(/^scoot_/, '')) ? new WebAssembly.Suspending(answer) : answer;
  }
  setErrno(code) { if (this.errno) this.dv.setInt32(this.errno, code, true); }
  get u8() { if (this._u8?.buffer !== this.x.memory.buffer) { this._u8 = new Uint8Array(this.x.memory.buffer); this._dv = new DataView(this.x.memory.buffer); } return this._u8; }
  get dv() { this.u8; return this._dv; }
  str(p, n) { const m = this.u8; p >>>= 0; if (n === undefined) { n = 0; while (m[p + n]) n++; } return dec.decode(m.slice(p, p + n)); }
  path(p, last = true) { const s = this.str(p); return this.k.real(norm(s.startsWith('/') ? s : `${this.cwd}/${s}`), last); }
  cstr(text) { let p = this.strings.get(text); if (!p) { const b = enc.encode(text); p = this.x.malloc(b.length + 1) >>> 0; this.u8.set(b, p); this.u8[p + b.length] = 0; this.strings.set(text, p); } return p; }
  u64(p) { return Number(this.dv.getBigUint64(p, true)); }
  put64(p, v) { this.dv.setBigInt64(p, BigInt(Math.trunc(v)), true); }

  open(o, from = 0) { let fd = from; while (this.fds[fd]) fd++; this.fds[fd] = o; o.refs++; return fd; }
  file(fd, kind) { const o = this.fds[fd]; if (!o) fail(E.BADF); if (kind && o.kind !== kind) fail(E.INVAL); return o; }
  close(fd) { const o = this.file(fd); this.fds[fd] = undefined; this.k.drop(o); for (const e of this.fds) if (e?.kind === 'epoll' && e.all.get(fd)?.file === o && !this.fds.includes(o)) e.all.delete(fd); }

  /** Runs an export from start to end, which sleeps where it likes. */
  async main(name, ...a) {
    this.running = true;
    let code = 134;
    try { code = await WebAssembly.promising(this.x[name])(...a); } catch (e) { if (e instanceof Exit) code = e.code; else this.k.onLog(this.name, `died: ${e.stack ?? e}`); }
    this.running = false;
    this.exit(code);
    this.k.onWork();
  }
  turn() {
    if (this.resume) { const go = this.resume; this.resume = null; this.waits = null; this.running = true; this.turns++; go(); return; }
    this.inTurn = true; this.waits = null; this.turns++;
    const t = now();
    try { if (this.step() === false) this.exit(0); } catch (e) { this.k.onLog(this.name, `died: ${e.stack ?? e}`); this.died = e; this.exit(134); }
    this.ms += now() - t;
    this.inTurn = false;
  }
  exit(code) {
    if (this.over) return;
    this.over = true;
    this.handle.ended = code << 8;
    this.k.ended.set(this.pid, this.handle);
    for (let i = 0; i < this.fds.length; i++) if (this.fds[i]) { this.k.drop(this.fds[i]); this.fds[i] = undefined; }
    for (const m of this.maps.values()) m.mem?.maps.delete(m);
    this.k.procs = this.k.procs.filter((p) => p !== this);
    this.k.waiting.get(this.pid)?.(code); this.k.waiting.delete(this.pid);
  }

  /** What it drew into shared memory reaches all who have that mapped. */
  share() { for (const m of this.maps.values()) if (m.writes && m.mem) m.mem.bring(m); }
  /**
   * The one wait of a turn is where it would sleep: it goes on at once, and is called again when
   * there is news. Any other is in the middle of something, such as a first talk with the
   * compositor: then the others are given turns until the answer is there.
   */
  wait(all, ms) {
    const ready = () => all.some(([o, events]) => this.k.ready(o) & (events | HUP));
    if (ms === 0 || ready()) return;
    const until = ms < 0 ? Infinity : now() + ms;
    if (this.whole) { this.share(); this.running = false; this.waits = { all, until }; this.k.onWork(); return new Promise((go) => { this.resume = go; }); }
    if (this.sleeps && this.inTurn && !this.waits) { this.waits = { all, until }; return; }
    for (let i = 0; i < 50 && !ready(); i++) { let any = false; for (const p of this.k.procs) if (p !== this && !p.inTurn && this.k.wakes(p)) { any = true; p.turn(); } if (!any) return; }
  }
}

const norm = (p) => { const out = []; for (const x of p.split('/')) if (x === '..') out.pop(); else if (x && x !== '.') out.push(x); return '/' + out.join('/'); };

/** Shared memory: the bytes, and where programs have them. */
export class Mem {
  maps = new Set(); seals = 0;
  constructor(size = 0) { this.buf = new Uint8Array(size); }
  resize(n) { if (n === this.buf.length) return; const b = new Uint8Array(n); b.set(this.buf.subarray(0, n)); this.buf = b; }
  /** What `from` wrote goes into the file, and from there to who only reads. */
  bring(from) {
    const src = from.proc.u8.subarray(from.at, from.at + Math.min(from.n, this.buf.length));
    this.buf.set(src);
    for (const m of this.maps) if (m !== from) m.proc.u8.set(this.buf.subarray(0, Math.min(m.n, this.buf.length)), m.at);
  }
  /** The page drew into `buf`. */
  tell(a = 0, b = this.buf.length) { for (const m of this.maps) { const e = Math.min(m.n, b); if (e > a) m.proc.u8.set(this.buf.subarray(a, e), m.at + a); } }
}
export const memory = (size) => { const m = new Mem(size); return new Open('mem', { mem: m }); };

function stat(p, at, node, o) {
  const kind = node?.link ? 0o120777 : node?.dir ? 0o040755 : node?.door || o?.kind === 'sock' ? 0o140600 : 0o100644;
  const size = node?.data?.length ?? o?.mem?.buf.length ?? 0, t = Math.floor((node?.at ?? 0) / 1000);
  const w = [1, node?.ino ?? 1, 1, kind + 1000 * 2 ** 32, 1000, 0, size, 4096, Math.ceil(size / 512), t, 0, t, 0, t, 0, 0, 0, 0];
  for (let i = 0; i < 18; i++) p.put64(at + i * 8, w[i]);
  return 0;
}
function readFrom(p, o, at, n, peek) {
  if (o.kind === 'file' || o.kind === 'mem') { o.at ??= 0; const s = (o.mem?.buf ?? o.node.data).subarray(o.at, o.at + n); p.u8.set(s, at); o.at += s.length; return [s.length, []]; }
  if (o.kind === 'sock') {
    if (!o.q.length) { if (!o.peer || o.peer.shut || o.half) return [0, []]; fail(E.AGAIN); }
    let got = 0; const fds = [];
    let i = 0;
    while (i < o.q.length && got < n) {
      const m = o.q[i];
      if (m.fds.length && got) break;
      const s = m.data.subarray(m.at, m.at + n - got);
      p.u8.set(s, at + got); got += s.length;
      const whole = m.at + s.length === m.data.length;
      const had = m.fds;
      fds.push(...m.fds);
      if (peek) { if (!whole || had.length) break; i++; continue; }
      m.fds = [];
      if (whole || o.type === 'packet') o.q.shift(); else m.at += s.length;
      if (!whole || had.length || o.type === 'packet') break;
    }
    return [got, fds];
  }
  if (o.kind === 'event') { if (!o.count) fail(E.AGAIN); p.put64(at, o.count); o.count = 0; return [8, []]; }
  if (o.kind === 'timer') {
    if (!o.due || !p.k.ring(o)) fail(E.AGAIN);
    p.put64(at, 1); o.due = o.every ? now() + o.every : 0; return [8, []];
  }
  fail(E.AGAIN);
}
function writeTo(p, o, at, n) {
  const s = p.u8.slice(at, at + n);
  if (o.tell) { o.tell(s); return n; }
  if (o.log) { o.held = (o.held ?? '') + dec.decode(s); let i; while ((i = o.held.indexOf('\n')) >= 0) { p.k.onLog(p.name, o.held.slice(0, i)); o.held = o.held.slice(i + 1); } return n; }
  if (o.kind === 'file') { const d = new Uint8Array(Math.max(o.node.data.length, o.at + n)); d.set(o.node.data); d.set(s, o.at); o.node.data = d; o.at += n; return n; }
  if (o.kind === 'mem') { const e = (o.at ?? 0) + n; if (e > o.mem.buf.length) o.mem.resize(e); o.mem.buf.set(s, o.at ?? 0); o.at = e; return n; }
  if (o.kind === 'sock') return p.k.send(o, s);
  if (o.kind === 'event') { o.count += p.u64(at); return 8; }
  fail(E.INVAL);
}
function openAt(p, path, flags) {
  const bsd = (flags & 0x1080000) === 0x1000000, create = bsd ? flags & 512 : flags & 64, trunc = bsd ? flags & 1024 : flags & 512, excl = bsd ? flags & 2048 : flags & 128;
  if (path.startsWith('/.list/')) return p.open(new Open('file', { node: { data: enc.encode(p.k.list(p.k.real(path.slice(6)))) }, at: 0 }));
  let node = p.k.files.get(path);
  if (!node) { if (!create) fail(E.NOENT); p.k.write(path, ''); node = p.k.files.get(path); } else if (create && excl) fail(E.EXIST);
  if (node.door) fail(E.INVAL);
  if (trunc && node.data) node.data = new Uint8Array();
  return p.open(new Open('file', { node, path, at: 0 }));
}
const at = (p, dir, path, last = true) => { const s = p.str(path); return s.startsWith('/') || dir < 0 || !p.fds[dir]?.path ? p.path(path, last) : p.k.real(norm(`${p.fds[dir].path}/${s}`), last); };

// By name, whatever the shape: pointers and sizes come as numbers, `this` is the program.
const calls = {
  __errno_location() { return this.errno; },
  __wasi_clock_time_get(id, _precision, out) { this.dv.setBigUint64(out, BigInt(Math.round((id === 0 ? performance.timeOrigin + now() : now()) * 1e6)), true); return 0; },
  clock_gettime(id, out) { const t = id === 0 ? performance.timeOrigin + now() : now(); this.put64(out, t / 1000); this.put64(out + 8, (t % 1000) * 1e6); return 0; },
  getentropy(p, n) { crypto.getRandomValues(this.u8.subarray(p, p + n)); return 0; },
  getenv(p) { const v = this.env[this.str(p)]; return v === undefined ? 0 : this.cstr(v); },
  setenv(n, v) { this.env[this.str(n)] = this.str(v); return 0; },
  unsetenv(n) { delete this.env[this.str(n)]; return 0; },
  getcwd(p, n) { const b = enc.encode(this.cwd + '\0'); this.u8.set(b, p); return p; },
  chdir(p) { this.cwd = this.path(p); return 0; },
  getpid() { return this.pid; }, getppid() { return 1; }, getuid() { return 1000; },
  prctl() { return 0; }, madvise() { return 0; }, mprotect() { return 0; }, mallopt() { return 1; }, signal() { return 0; }, sigaction() { return 0; }, sigprocmask() { return 0; }, setpgid() { return 0; }, setsid() { return this.pid; },
  getrlimit(_w, p) { this.put64(p, 1024); this.put64(p + 8, 4096); return 0; }, setrlimit() { return 0; }, getauxval() { return 65536; }, kill(pid, signal) { const p = this.k.procs.find((x) => x.pid === Math.abs(pid)); if (!p) fail(3); if (signal && p !== this) { p.exit(signal); } return 0; },
  _exit(code) { throw new Exit(code); }, exit(code) { throw new Exit(code); }, mlock() { return 0; }, munlock() { return 0; },
  usleep(us) { return this.wait([], us / 1000)?.then(() => 0) ?? 0; },
  dlopen() { return 0; }, dlsym() { return 0; },

  memcpy(to, from, n) { this.u8.copyWithin(to, from, from + n); return to; },
  memmove(to, from, n) { this.u8.copyWithin(to, from, from + n); return to; },

  open(p, flags, more) {
    const mode = flags > 0x7c000003 && flags < 0x7c000010 ? this.dv.getUint32(more, true) : 0;
    const path = this.path(p);
    if (flags === 0x7c000001) return this.open(this.k.connect(path, this.pid));
    if (flags === 0x7c000002) { if (this.k.files.has(path)) fail(48); const door = new Open('door', { came: [], pid: this.pid }); this.k.files.set(path, { door, ino: ++this.k.inode, at: Date.now() }); return this.open(door); }
    if (flags === 0x7c000003) return openAt(this, path, 64);
    if (flags === 0x7c000004) return calls.accept4.call(this, mode);
    if (flags === 0x7c000005) { const [a] = this.k.pair(this.pid, this.pid); return this.open(a); }
    if (flags === 0x7c000006) return this.open(this.file(mode, 'sock').peer);
    return openAt(this, path, flags);
  },
  openat(dir, p, flags) { return openAt(this, at(this, dir, p), flags); },
  syscall(nr, dir, p, how) { if (nr !== 437) fail(E.NOSYS); return openAt(this, at(this, dir, p), this.u64(how)); },
  close(fd) { this.close(fd); return 0; },
  close_range() { return 0; },
  dup2(a, b) { if (a === b) return b; const o = this.file(a); if (this.fds[b]) this.close(b); this.fds[b] = o; o.refs++; return b; },
  dup3(a, b) { return calls.dup2.call(this, a, b); },
  dup(a) { return this.open(this.file(a)); },
  read(fd, p, n) { return readFrom(this, this.file(fd), p, n)[0]; },
  write(fd, p, n) { return writeTo(this, this.file(fd), p, n); },
  pread(fd, p, n, from) { const o = this.file(fd); const d = o.mem?.buf ?? o.node?.data ?? fail(E.INVAL); const s = d.subarray(from, from + n); this.u8.set(s, p); return s.length; },
  pwrite(fd, p, n, to) { const o = this.file(fd), s = this.u8.slice(p, p + n); if (o.mem) { if (to + n > o.mem.buf.length) o.mem.resize(to + n); o.mem.buf.set(s, to); o.mem.tell(to, to + n); } else { const d = new Uint8Array(Math.max(o.node.data.length, to + n)); d.set(o.node.data); d.set(s, to); o.node.data = d; } return n; },
  fsync() { return 0; }, fdatasync() { return 0; }, flock() { return 0; }, chmod() { return 0; }, fchmod() { return 0; },
  lseek(fd, to, how) { const o = this.file(fd); o.at = how === 0 ? to : how === 1 ? o.at + to : o.node.data.length + to; return o.at; },
  fstat(fd, p) { const o = this.file(fd); return stat(this, p, o.node, o); },
  lstat(p, out) { const n = this.k.files.get(this.path(p, false)); if (!n) fail(E.NOENT); return stat(this, out, n); },
  stat(p, out) { const n = this.k.files.get(this.path(p)); if (!n) fail(E.NOENT); return stat(this, out, n); },
  fstatat(dir, p, out, flags) { const n = this.k.files.get(at(this, dir, p, !(flags & 0x120))); if (!n) fail(E.NOENT); return stat(this, out, n); },
  fstatfs(_fd, p) { this.u8.fill(0, p, p + 120); this.put64(p, 0x01021994); return 0; },
  fstatvfs(_fd, p) { this.u8.fill(0, p, p + 112); return 0; },
  access(p) { if (!this.k.files.has(this.path(p))) fail(E.NOENT); return 0; },
  mkdirat(dir, p) { const s = at(this, dir, p); if (this.k.files.has(s)) fail(E.EXIST); this.k.mkdir(s); return 0; },
  mkdir(p) { const s = this.path(p); if (this.k.files.has(s)) fail(E.EXIST); this.k.mkdir(s); return 0; },
  rmdir(p) { const s = this.path(p, false); if (!this.k.files.delete(s)) fail(E.NOENT); return 0; },
  unlink(p) { if (!this.k.files.delete(this.path(p, false))) fail(E.NOENT); return 0; },
  unlinkat(dir, p) { if (!this.k.files.delete(at(this, dir, p, false))) fail(E.NOENT); return 0; },
  rename(a, b) {
    const s = this.path(a, false), to = this.path(b, false), n = this.k.files.get(s);
    if (!n) fail(E.NOENT);
    this.k.files.delete(s);
    if (to.startsWith('/.link/')) { this.k.link(to.slice(6), dec.decode(n.data)); return 0; } this.k.files.set(to, n);
    if (n.link) this.k.onLink(to);
    if (n.dir) for (const [q, m] of [...this.k.files]) if (q.startsWith(s + '/')) { this.k.files.delete(q); this.k.files.set(to + q.slice(s.length), m); }
    return 0;
  },
  readlink(p, out, n) { const s = this.path(p, false), l = this.k.files.get(s)?.link; if (l) { const b = enc.encode(l).subarray(0, n); this.u8.set(b, out); return b.length; } if (s !== '/proc/self/exe') fail(this.k.files.has(s) ? E.INVAL : E.NOENT); const b = enc.encode(`/bin/${this.name}`).subarray(0, n); this.u8.set(b, out); return b.length; },

  fcntl(fd, what, arg) {
    const o = this.file(fd);
    switch (what) {
      case 3: return o.flags ?? 2;
      case 4: o.flags = arg; return 0;
      case 1: case 2: if (what === 2) return 0;
      case 0: case 1030: case 67: return this.open(o, arg);
      case 1033: if (!o.mem) fail(E.INVAL); o.mem.seals |= arg; return 0;
      case 1034: if (!o.mem) fail(E.INVAL); return o.mem.seals;
      default: fail(E.INVAL);
    }
  },
  ioctl() { fail(E.NOTTY); },
  memfd_create() { return this.open(memory(0)); },
  ftruncate(fd, n) { const o = this.file(fd); if (o.mem) o.mem.resize(n); else { const d = new Uint8Array(n); d.set(o.node.data.subarray(0, n)); o.node.data = d; } return 0; },
  mmap(_at, n, prot, flags, fd, _off) {
    const o = fd >= 0 && !(flags & 0x20) ? this.file(fd) : null;
    const size = Math.max(n, 16), p = this.x.malloc(size) >>> 0;
    if (!p) fail(12);
    this.u8.fill(0, p, p + size);
    const m = { proc: this, at: p, n: size, writes: !!(prot & 2) && !!(flags & 1), mem: o?.mem };
    if (o) this.u8.set((o.mem?.buf ?? o.node.data).subarray(0, n), p);
    o?.mem?.maps.add(m);
    this.maps.set(p, m);
    return p;
  },
  munmap(p) { const m = this.maps.get(p >>> 0); if (!m) return 0; if (m.writes && m.mem) m.mem.bring(m); m.mem?.maps.delete(m); this.maps.delete(m.at); this.x.free(m.at); return 0; },

  socket(domain) { if (domain !== 1) fail(E.AFNOSUPPORT); return this.open(new Open('sock', { q: [], pid: this.pid })); },
  socketpair(_d, type, _p, out) { const [a, b] = this.k.pair(this.pid, this.pid, (type & 15) === 1 ? 'stream' : 'packet'); this.dv.setInt32(out, this.open(a), true); this.dv.setInt32(out + 4, this.open(b), true); return 0; },
  pipe2(out) { return calls.socketpair.call(this, 1, 1, 0, out); },
  accept4(fd) { const o = this.file(fd, 'door'); if (!o.came.length) fail(E.AGAIN); const c = o.came.shift(); const n = this.open(c); c.refs--; return n; },
  accept(fd) { return calls.accept4.call(this, fd); },
  listen() { return 0; }, setsockopt() { return 0; },
  getsockopt(fd, level, name, v, n) { const o = this.file(fd); if (level === 1 && name === 17) { this.dv.setInt32(v, o.peer?.pid ?? o.pid, true); this.dv.setInt32(v + 4, 1000, true); this.dv.setInt32(v + 8, 1000, true); this.dv.setInt32(n, 12, true); return 0; } this.dv.setInt32(v, 0, true); return 0; },
  shutdown(fd, how) { const o = this.file(fd); if (how > 0 && o.peer) o.peer.half = true; return 0; },
  send(fd, p, n) { return this.k.send(this.file(fd, 'sock'), this.u8.slice(p, p + n)); },
  recv(fd, p, n, flags) { const [got, fds] = readFrom(this, this.file(fd, 'sock'), p, n, flags & 2); if (!(flags & 2)) for (const f of fds) this.k.drop(f); return got; },
  // struct msghdr, iovec and cmsghdr as 64-bit Linux has them: scoot writes them itself.
  sendmsg(fd, h) {
    const o = this.file(fd, 'sock'), iov = this.u64(h + 16), cn = this.u64(h + 40), c = this.u64(h + 32), fds = [];
    if (cn >= 16) for (let i = c + 16; i < c + this.u64(c); i += 4) fds.push(this.file(this.dv.getInt32(i, true)));
    this.share();
    const p = this.u64(iov);
    return this.k.send(o, this.u8.slice(p, p + this.u64(iov + 8)), fds);
  },
  recvmsg(fd, h, flags) {
    const o = this.file(fd, 'sock'), iov = this.u64(h + 16), c = this.u64(h + 32), room = this.u64(h + 40);
    const [got, fds] = readFrom(this, o, this.u64(iov), this.u64(iov + 8), flags & 2);
    this.put64(h + 40, 0); this.dv.setInt32(h + 48, 0, true);
    if (fds.length && flags & 2) { this.dv.setInt32(h + 48, 8, true); return got; }
    if (fds.length) {
      if (room < 16 + fds.length * 4) { for (const f of fds) this.k.drop(f); this.dv.setInt32(h + 48, 8, true); return got; }
      this.put64(c, 16 + fds.length * 4); this.dv.setInt32(c + 8, 1, true); this.dv.setInt32(c + 12, 1, true);
      fds.forEach((f, i) => { this.dv.setInt32(c + 16 + i * 4, this.open(f), true); f.refs--; });
      this.put64(h + 40, 16 + Math.ceil(fds.length / 2) * 8);
    }
    return got;
  },

  eventfd(n) { return this.open(new Open('event', { count: n })); },
  signalfd() { return this.open(new Open('never')); },
  inotify_init1() { return this.open(new Open('never')); }, inotify_add_watch() { return 1; },
  timerfd_create(clock) { return this.open(new Open('timer', { wall: clock === 0, due: 0, every: 0 })); },
  timerfd_settime(fd, flags, p) {
    const t = this.file(fd, 'timer'), ms = (q) => this.u64(q) * 1000 + this.u64(q + 8) / 1e6, v = ms(p + 16);
    t.every = ms(p); t.due = v === 0 ? 0 : flags & 1 ? v : v + (t.wall ? Date.now() : now());
    return 0;
  },
  epoll_create1() { return this.open(new Open('epoll', { all: new Map() })); },
  epoll_ctl(ep, op, fd, ev) {
    const e = this.file(ep, 'epoll');
    if (op === 2) { if (!e.all.delete(fd)) fail(E.NOENT); return 0; }
    if (op === 1 && e.all.has(fd)) fail(E.EXIST);
    if (op === 3 && !e.all.has(fd)) fail(E.NOENT);
    e.all.set(fd, { file: this.file(fd), events: this.dv.getUint32(ev, true), data: this.dv.getBigUint64(ev + 8, true) });
    return 0;
  },
  epoll_wait(ep, out, most, ms) {
    const e = this.file(ep, 'epoll');
    const told = () => {
    let n = 0;
    for (const w of e.all.values()) {
      const r = this.k.ready(w.file) & (w.events | HUP);
      if (!r || n >= most) continue;
      this.dv.setUint32(out + n * 16, r, true); this.dv.setUint32(out + n * 16 + 4, 0, true); this.dv.setBigUint64(out + n * 16 + 8, w.data, true); n++;
    }
    return n;
    };
    return this.wait([[e, IN]], ms)?.then(told) ?? told();
  },
  poll(p, n, ms) {
    const all = [];
    for (let i = 0; i < n; i++) { const o = this.fds[this.dv.getInt32(p + i * 8, true)]; if (o) all.push([o, this.dv.getInt16(p + i * 8 + 4, true)]); }
    const told = () => {
    let got = 0;
    for (let i = 0; i < n; i++) {
      const fd = this.dv.getInt32(p + i * 8, true), o = this.fds[fd], r = o ? this.k.ready(o) & (this.dv.getInt16(p + i * 8 + 4, true) | HUP) & 0xffff : fd >= 0 ? 32 : 0;
      this.dv.setInt16(p + i * 8 + 6, r, true); if (r) got++;
    }
    return got;
    };
    return this.wait(all, ms)?.then(told) ?? told();
  },

  posix_spawnp(out, path, _actions, _attrs, argv, envp) {
    const list = (q) => { const words = []; for (let i = q; this.u64(i); i += 8) words.push(this.str(this.u64(i))); return words; };
    const files = [0, 1, 2].map((i) => this.fds[i]);
    for (const [to, o] of this.actions ?? []) files[to] = o;
    // Blood's std lists no variables on wasm32, so `envp` has only what was added.
    const env = Object.assign({ ...this.env }, Object.fromEntries(list(envp).map((w) => [w.slice(0, w.indexOf('=')), w.slice(w.indexOf('=') + 1)])));
    delete env.PAGE_ARGS;
    const pid = this.k.spawn(list(argv), env, files, this);
    if (!pid) return E.NOENT;
    this.dv.setInt32(out, pid, true); return 0;
  },
  posix_spawn_file_actions_init() { this.actions = []; return 0; }, posix_spawn_file_actions_destroy() { this.actions = []; return 0; },
  posix_spawn_file_actions_adddup2(_a, from, to) { this.actions.push([to, this.fds[from]]); return 0; },
  posix_spawn_file_actions_addopen(_a, to) { this.actions.push([to, new Open('file', { node: { data: new Uint8Array() }, at: 0 })]); return 0; }, posix_spawn_file_actions_addchdir_np() { return 0; },
  posix_spawnattr_init() { return 0; }, posix_spawnattr_destroy() { return 0; }, posix_spawnattr_setflags() { return 0; }, posix_spawnattr_setsigdefault() { return 0; }, posix_spawnattr_setsigmask() { return 0; },
  clone() { fail(E.NOSYS); }, execvp() { fail(E.NOENT); }, execve() { fail(E.NOENT); },
waitpid(pid, out, how) {
    const p = this.k.procs.find((x) => x.pid === pid), o = this.k.ended.get(pid) ?? p?.handle;
    if (!o) fail(E.CHILD);
    const told = () => { if (o.ended === undefined) return 0; if (out) this.dv.setInt32(out, o.ended, true); return pid; };
    if (o.ended !== undefined || how & 1) return told();
    return this.wait([[o, IN]], -1)?.then(told) ?? told();
  },
  pidfd_open(pid) { const p = this.k.procs.find((x) => x.pid === pid); return this.open(p?.handle ?? this.k.ended.get(pid) ?? new Open('proc', { ended: 0 })); },
};
