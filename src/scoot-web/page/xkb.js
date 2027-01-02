// A US keyboard, in the place of libxkbcommon. Handles are numbers; every state has the one keymap.
const S = { Escape: 0xff1b, BackSpace: 0xff08, Tab: 0xff09, ISO_Left_Tab: 0xfe20, Return: 0xff0d, Control_L: 0xffe3, Control_R: 0xffe4, Shift_L: 0xffe1, Shift_R: 0xffe2, Alt_L: 0xffe9, Alt_R: 0xffea, Super_L: 0xffeb, Super_R: 0xffec, Caps_Lock: 0xffe5, space: 32, Home: 0xff50, Left: 0xff51, Up: 0xff52, Right: 0xff53, Down: 0xff54, Prior: 0xff55, Page_Up: 0xff55, Next: 0xff56, Page_Down: 0xff56, End: 0xff57, Insert: 0xff63, Delete: 0xffff, Print: 0xff61, KP_Enter: 0xff8d, XF86AudioMute: 0x1008ff12, XF86AudioLowerVolume: 0x1008ff11, XF86AudioRaiseVolume: 0x1008ff13, XF86AudioPlay: 0x1008ff14, XF86AudioStop: 0x1008ff15, XF86AudioPrev: 0x1008ff16, XF86AudioNext: 0x1008ff17, XF86AudioMicMute: 0x1008ffb2, XF86MonBrightnessUp: 0x1008ff02, XF86MonBrightnessDown: 0x1008ff03 };
for (let i = 1; i <= 12; i++) S['F' + i] = 0xffbd + i;
const named = { '!': 'exclam', '@': 'at', '#': 'numbersign', $: 'dollar', '%': 'percent', '^': 'asciicircum', '&': 'ampersand', '*': 'asterisk', '(': 'parenleft', ')': 'parenright', '-': 'minus', _: 'underscore', '=': 'equal', '+': 'plus', '[': 'bracketleft', '{': 'braceleft', ']': 'bracketright', '}': 'braceright', ';': 'semicolon', ':': 'colon', "'": 'apostrophe', '"': 'quotedbl', '`': 'grave', '~': 'asciitilde', '\\': 'backslash', '|': 'bar', ',': 'comma', '<': 'less', '.': 'period', '>': 'greater', '/': 'slash', '?': 'question' };
for (const [c, n] of Object.entries(named)) S[n] = c.charCodeAt(0);
for (let c = 33; c < 127; c++) { const s = String.fromCharCode(c); if (/[a-zA-Z0-9]/.test(s)) S[s] = c; }
const names = new Map(Object.entries(S).map(([n, v]) => [v, n]));
const lower = new Map(Object.entries(S).map(([n, v]) => [n.toLowerCase(), v]));

const keys = []; // by evdev number: [plain, shifted]
const row = (from, plain, shifted) => { for (let i = 0; i < plain.length; i++) keys[from + i] = [plain.charCodeAt(i), shifted.charCodeAt(i)]; };
row(2, '1234567890-=', '!@#$%^&*()_+'); row(16, 'qwertyuiop[]', 'QWERTYUIOP{}'); row(30, "asdfghjkl;'`", 'ASDFGHJKL:"~'); row(43, '\\zxcvbnm,./', '|ZXCVBNM<>?');
const one = { 1: 'Escape', 14: 'BackSpace', 28: 'Return', 29: 'Control_L', 97: 'Control_R', 42: 'Shift_L', 54: 'Shift_R', 56: 'Alt_L', 100: 'Alt_R', 125: 'Super_L', 126: 'Super_R', 57: 'space', 58: 'Caps_Lock', 99: 'Print', 102: 'Home', 103: 'Up', 104: 'Prior', 105: 'Left', 106: 'Right', 107: 'End', 108: 'Down', 109: 'Next', 110: 'Insert', 111: 'Delete', 96: 'KP_Enter', 113: 'XF86AudioMute', 114: 'XF86AudioLowerVolume', 115: 'XF86AudioRaiseVolume', 163: 'XF86AudioNext', 164: 'XF86AudioPlay', 165: 'XF86AudioPrev', 224: 'XF86MonBrightnessDown', 225: 'XF86MonBrightnessUp' };
for (const [k, n] of Object.entries(one)) keys[k] = [S[n]];
for (let i = 0; i < 10; i++) keys[59 + i] = [S['F' + (i + 1)]]; 
keys[87] = [S.F11]; keys[88] = [S.F12];
keys[15] = [S.Tab, S.ISO_Left_Tab];
const mod = { 42: 1, 54: 1, 29: 4, 97: 4, 56: 8, 100: 8, 125: 64, 126: 64 };
const LAST = 240, MAP = 7;
const letter = (k) => k && k[0] >= 97 && k[0] <= 122;
/** What a US keyboard gives for a key. */
export const symbol = (key, mods) => { const k = keys[key]; if (!k) return 0; const up = !!(mods & 1) !== !!(mods & 2 && letter(k)); return k[up ? 1 : 0] ?? k[0]; };

const states = new Map(); let next = 100;
const char = (s) => (s >= 32 && s < 127) || (s >= 160 && s < 256) ? s : s === S.Return || s === S.KP_Enter ? 13 : s === S.Tab ? 9 : s === S.BackSpace ? 8 : s === S.Escape ? 27 : s === S.Delete ? 127 : s > 0x1000000 ? s - 0x1000000 : 0;
const st = (h) => states.get(h) ?? { down: new Map(), mods: 0, locked: 0, latched: 0 };
const eff = (s) => s.mods | s.latched | s.locked;

export const xkb = {
  xkb_context_new() { return 5; }, xkb_context_unref() {}, xkb_context_num_include_paths() { return 0; }, xkb_context_include_path_get() { return 0; }, xkb_context_include_path_append() { return 1; }, xkb_context_set_log_level() {},
  xkb_keymap_new_from_names() { return MAP; }, xkb_keymap_new_from_buffer() { return MAP; }, xkb_keymap_unref() {}, xkb_keymap_get_as_string() { return this.cstr('xkb_keymap { us };'); },
  xkb_keymap_min_keycode() { return 8; }, xkb_keymap_max_keycode() { return LAST + 8; }, xkb_keymap_num_layouts() { return 1; }, xkb_keymap_layout_get_name() { return this.cstr('English (US)'); },
  xkb_keymap_num_levels_for_key(_m, key) { return keys[key - 8]?.length ?? 0; },
  xkb_keymap_key_get_syms_by_level(_m, key, _l, lev, out) { const s = keys[key - 8]?.[lev]; if (!s) return 0; this.syms ??= this.x.malloc(16384) >>> 0; const at = this.syms + key * 8 + lev * 4; this.dv.setUint32(at, s, true); this.put64(out, at); return 1; },
  xkb_keymap_key_get_mods_for_level(_m, key, _l, lev, out) { const k = keys[key - 8]; if (!k) return 0; const ways = letter(k) ? (lev ? [1, 2] : [0, 3]) : [lev]; ways.forEach((w, i) => this.dv.setUint32(out + i * 4, w, true)); return ways.length; },
  xkb_keymap_key_repeats(_m, key) { return mod[key - 8] || key - 8 === 58 ? 0 : 1; },
  xkb_keymap_mod_get_index(_m, name) { return { Shift: 0, Lock: 1, Control: 2, Mod1: 3, Mod2: 4, Mod3: 5, Mod4: 6, Mod5: 7 }[this.str(name)] ?? 0xffffffff; },
  xkb_state_new() { states.set(++next, { down: new Map(), mods: 0, locked: 0, latched: 0 }); return next; }, xkb_state_unref(s) { states.delete(s); }, xkb_state_get_keymap() { return MAP; },
  xkb_state_update_key(h, key, down) { const s = st(h), m = mod[key - 8]; if (key - 8 === 58 && down) s.locked ^= 2; if (m) { if (down) s.down.set(key, m); else s.down.delete(key); s.mods = 0; for (const x of s.down.values()) s.mods |= x; } return 1; },
  xkb_state_update_mask(h, down, latched, locked) { Object.assign(st(h), { mods: down, latched, locked }); return 1; },
  xkb_state_key_get_one_sym(h, key) { return symbol(key - 8, eff(st(h))); },
  xkb_state_key_get_utf32(h, key) { const m = eff(st(h)), c = char(symbol(key - 8, m)); return m & 4 && c >= 64 && c < 127 ? c & 31 : c; },
  xkb_state_serialize_mods(h, which) { const s = st(h); return (which & 1 ? s.mods : 0) | (which & 2 ? s.latched : 0) | (which & 4 ? s.locked : 0) | (which & 8 ? eff(s) : 0); },
  xkb_state_serialize_layout() { return 0; }, xkb_state_led_name_is_active(h, name) { return this.str(name) === 'Caps Lock' && st(h).locked & 2 ? 1 : 0; },
  xkb_keysym_from_name(p, flags) { const n = this.str(p); return S[n] ?? (flags & 1 ? lower.get(n.toLowerCase()) : 0) ?? 0; },
  xkb_keysym_get_name(s, p, n) { const b = new TextEncoder().encode((names.get(s) ?? '0x' + s.toString(16)) + '\0'); this.u8.set(b.subarray(0, n), p); return b.length - 1; },
  xkb_keysym_to_utf32(s) { return char(s); }, xkb_utf32_to_keysym(c) { return c < 256 ? c : 0x1000000 + c; },
  xkb_compose_table_new_from_locale() { return 9; }, xkb_compose_table_new_from_buffer() { return 9; }, xkb_compose_table_unref() {},
  xkb_compose_state_new() { return 11; }, xkb_compose_state_unref() {}, xkb_compose_state_feed() { return 1; }, xkb_compose_state_reset() {}, xkb_compose_state_get_status() { return 0; }, xkb_compose_state_get_one_sym() { return 0; }, xkb_compose_state_get_utf8() { return 0; },
};
