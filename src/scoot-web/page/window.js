// A window drawn by the page: a Wayland program in JavaScript, as scoot would meet any other. It
// speaks the protocol over the pretended socket and draws into shared memory with a 2D canvas.
import { memory, now } from './kernel.js';
import { symbol } from './xkb.js';

const enc = new TextEncoder(), dec = new TextDecoder();
const pad = (n) => (n + 3) & ~3;

export class Window {
  over = false; waits = null; turns = 0; ms = 0; fds = []; inTurn = false;
  w = 0; h = 0; focused = false; mods = 0; held = null; objects = new Map(); last = 1; dirty = true; free = [];
  #in = new Uint8Array(); #out = []; #fds = [];

  /** `app` has id, title, size [w, h], draw(ctx, w, h, window), and maybe key(symbol, text, mods), wheel(px), click(x, y), resized(). */
  constructor(kernel, app, { display = '/run/wayland-1', scale = 1 } = {}) {
    this.scale = scale;
    this.k = kernel; this.app = app; this.name = app.id; this.pid = kernel.pid(); this.handle = { kind: 'proc', refs: 1 };
    app.window = this;
    this.socket = kernel.connect(display, this.pid); this.socket.refs = 1;
    this.on(1, (op, r) => { if (op === 0) { r.u(); r.u(); this.k.onLog(this.name, r.s()); this.exit(1); } else this.objects.delete(r.u()); });
    const reg = this.make((op, r) => { if (op === 0) this.#found(r.u(), r.s(), r.u()); });
    this.reg = reg; this.have = {};
    this.send(1, 1, reg);
    const done = this.make(() => this.#begin());
    this.send(1, 0, done);
    this.flush();
    kernel.procs.push(this); kernel.onWork();
  }
  on(id, f) { this.objects.set(id, f); }
  make(f) { const id = ++this.last; this.on(id, f); return id; }
  send(id, op, ...args) {
    const parts = []; let n = 8;
    for (const a of args) {
      if (typeof a === 'number') { const b = new Uint8Array(4); new DataView(b.buffer).setInt32(0, a | 0, true); parts.push(b); n += 4; }
      else if (typeof a === 'string') { const s = enc.encode(a), b = new Uint8Array(4 + pad(s.length + 1)); new DataView(b.buffer).setUint32(0, s.length + 1, true); b.set(s, 4); parts.push(b); n += b.length; }
      else this.#fds.push(a);
    }
    const head = new Uint8Array(8), v = new DataView(head.buffer); v.setUint32(0, id, true); v.setUint32(4, (n << 16) | op, true);
    this.#out.push(head, ...parts);
  }
  flush() {
    if (!this.#out.length) return;
    const all = new Uint8Array(this.#out.reduce((n, b) => n + b.length, 0)); let at = 0;
    for (const b of this.#out) { all.set(b, at); at += b.length; }
    this.#out = [];
    const fds = this.#fds; this.#fds = [];
    try { this.k.send(this.socket, all, fds); } catch { this.exit(0); }
    this.k.onWork();
  }
  #found(name, what, version) {
    const want = { wl_compositor: 4, wl_shm: 1, xdg_wm_base: 2, wl_seat: 5, zxdg_decoration_manager_v1: 1 }[what];
    if (!want) return;
    const seat = (op, r) => { if (op !== 0 || this.keys) return; const c = r.u(); if (c & 1) this.send(this.have.wl_seat, 0, this.make((o, q) => this.#mouse(o, q))); if (c & 2) { this.keys = this.make((o, q) => this.#keyboard(o, q)); this.send(this.have.wl_seat, 1, this.keys); } };
    const id = this.make(what === 'xdg_wm_base' ? (_op, r) => this.send(id, 3, r.u()) : what === 'wl_seat' ? seat : () => {});
    this.have[what] = id;
    this.send(this.reg, 0, name, what, Math.min(version, want), id);
  }
  #begin() {
    this.surface = this.make(() => {}); this.send(this.have.wl_compositor, 0, this.surface);
    this.xdg = this.make((_op, r) => { this.send(this.xdg, 4, r.u()); this.#fit(); });
    this.send(this.have.xdg_wm_base, 2, this.xdg, this.surface);
    this.top = this.make((op, r) => { if (op === 0) this.next = [r.i(), r.i()]; else if (op === 1) { this.exit(0); } });
    this.send(this.xdg, 1, this.top);
    // scoot frames it: it has no edge of its own.
    const frame = this.make(() => {}); this.send(this.have.zxdg_decoration_manager_v1, 1, frame, this.top); this.send(frame, 1, 2);
    this.send(this.top, 2, this.app.title); this.send(this.top, 3, this.app.id);
    if (this.scale > 1) this.send(this.surface, 8, this.scale);
    this.send(this.surface, 6);
  }
  title(text) { if (this.top && text !== this.app.title) { this.app.title = text; this.send(this.top, 2, text); this.flush(); } }
  #fit() {
    const w = this.next?.[0] || this.w || this.app.size[0], h = this.next?.[1] || this.h || this.app.size[1];
    if (w !== this.w || h !== this.h) { this.w = w; this.h = h; for (const b of this.free) this.#gone(b); this.free = []; this.app.resized?.(); this.canvas = null; }
    this.dirty = true;
  }
  #gone(b) { this.send(b.id, 0); this.k.drop(b.mem); }
  #buffer() {
    const had = this.free.pop();
    if (had) return had;
    const { w, h } = this, pw = w * this.scale, ph = h * this.scale, mem = memory(pw * ph * 4), b = { w, h, mem };
    mem.refs = 1;
    const pool = this.make(() => {});
    this.send(this.have.wl_shm, 0, pool, mem, pw * ph * 4);
    b.id = this.make(() => { if (b.w === this.w && b.h === this.h) this.free.push(b); else this.#gone(b); });
    this.send(pool, 0, b.id, 0, pw, ph, pw * 4, 0);
    this.send(pool, 1);
    return b;
  }
  redraw() { this.dirty = true; this.waits = null; this.k.onWork(); }
  #draw() {
    const { w, h } = this, pw = w * this.scale, ph = h * this.scale;
    if (!this.canvas) { this.canvas = typeof OffscreenCanvas === 'undefined' ? Object.assign(document.createElement('canvas'), { width: pw, height: ph }) : new OffscreenCanvas(pw, ph); this.ctx = this.canvas.getContext('2d', { willReadFrequently: true }); }
    this.ctx.setTransform(this.scale, 0, 0, this.scale, 0, 0); this.ctx.clearRect(0, 0, w, h);
    this.app.draw(this.ctx, w, h, this);
    const b = this.#buffer(), from = new Uint32Array(this.ctx.getImageData(0, 0, pw, ph).data.buffer), to = new Uint32Array(b.mem.mem.buf.buffer);
    // From straight RGBA to premultiplied BGRA.
    for (let i = 0; i < from.length; i++) {
      const p = from[i], a = p >>> 24;
      if (a === 255) to[i] = (p & 0xff00ff00) | ((p & 255) << 16) | ((p >> 16) & 255);
      else if (a) to[i] = (a << 24) | (((p & 255) * a + 127) / 255 << 16) | ((((p >> 8) & 255) * a + 127) / 255 << 8) | (((p >> 16) & 255) * a + 127) / 255;
      else to[i] = 0;
    }
    b.mem.mem.tell();
    this.send(this.surface, 1, b.id, 0, 0); this.send(this.surface, 9, 0, 0, pw, ph);
    this.ready = false; this.send(this.surface, 3, this.make(() => { this.ready = true; }));
    this.send(this.surface, 6);
    this.dirty = false;
  }
  ready = true;
  #keyboard(op, r) {
    if (op === 1) { this.focused = true; this.dirty = true; } else if (op === 2) { this.focused = false; this.held = null; this.dirty = true; } else if (op === 3) {
      r.u(); r.u(); const key = r.u(), down = r.u();
      if (down) { this.#press(key); this.held = { key, at: now() + 400 }; } else if (this.held?.key === key) this.held = null;
    } else if (op === 4) { r.u(); this.mods = r.u() | r.u() | r.u(); }
  }
  #press(key) { const s = symbol(key, this.mods); if (!s || (s >= 0xffe1 && s <= 0xffec)) { return; } this.app.key?.(s, s >= 32 && s < 127 ? String.fromCharCode(s) : '', this.mods); this.dirty = true; }
  #mouse(op, r) {
    if (op === 0) { r.u(); r.u(); this.x = r.i() / 256; this.y = r.i() / 256; } else if (op === 2) { r.u(); this.x = r.i() / 256; this.y = r.i() / 256; } else if (op === 3) { r.u(); r.u(); const b = r.u(); if (r.u() && b === 272) { this.app.click?.(this.x, this.y); this.dirty = true; } } else if (op === 4) { r.u(); const axis = r.u(), v = r.i() / 256; if (axis === 0) { this.app.wheel?.(v); this.dirty = true; } }
  }
  turn() {
    this.turns++; const t = now();
    this.inTurn = true;
    while (this.socket.q.length) {
      const m = this.socket.q.shift(); for (const f of m.fds) this.k.drop(f);
      const rest = m.at ? m.data.subarray(m.at) : m.data, all = new Uint8Array(this.#in.length + rest.length); all.set(this.#in); all.set(rest, this.#in.length); this.#in = all;
    }
    const v = new DataView(this.#in.buffer, this.#in.byteOffset, this.#in.length); let at = 0;
    while (at + 8 <= v.byteLength && !this.over) {
      const id = v.getUint32(at, true), word = v.getUint32(at + 4, true), n = word >>> 16; if (at + n > v.byteLength) break;
      let p = at + 8;
      this.objects.get(id)?.(word & 0xffff, { u: () => { p += 4; return v.getUint32(p - 4, true); }, i: () => { p += 4; return v.getInt32(p - 4, true); }, s: () => { const l = v.getUint32(p, true), s = dec.decode(this.#in.subarray(p + 4, p + 3 + l)); p += 4 + pad(l); return s; } });
      at += n;
    }
    this.#in = this.#in.slice(at);
    if (!this.over && this.socket.peer.shut) this.exit(0);
    if (!this.over) {
      if (this.held && now() >= this.held.at) { this.#press(this.held.key); this.held.at = now() + 33; }
      const again = this.app.tick?.(now()) ?? Infinity;
      if (this.w && this.dirty && this.ready) this.#draw();
      this.flush();
      this.waits = { all: [[this.socket, 1]], until: Math.min(again, this.held?.at ?? Infinity) };
    }
    this.inTurn = false; this.ms += now() - t;
  }
  exit(code) {
    if (this.over) return;
    this.over = true; this.handle.ended = code << 8; this.k.ended.set(this.pid, this.handle);
    this.k.drop(this.socket); this.k.procs = this.k.procs.filter((p) => p !== this); this.app.ended?.(); this.k.onWork();
  }
}
