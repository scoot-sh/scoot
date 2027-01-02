// Makes the folder a page is served from: node pack.mjs WASM FONTS OUT, where FONTS is a folder
// with InterVariable.ttf, JetBrainsMono[wght].ttf and DejaVuSans.ttf.
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';

const [wasm, fonts, out] = process.argv.slice(2), here = import.meta.dirname, list = [], parts = [];
const add = (to, from) => { const b = fs.readFileSync(from); list.push([to, b.length]); parts.push(b); };
const walk = (d, to) => { for (const f of fs.readdirSync(d, { withFileTypes: true })) { const p = path.join(d, f.name); if (f.isDirectory()) walk(p, `${to}/${f.name}`); else add(`${to}/${f.name}`, p); } };
walk(path.join(here, '../../looks'), '/usr/share/scoot/looks');
for (const f of ['InterVariable.ttf', 'JetBrainsMono[wght].ttf']) add(`/usr/share/fonts/${f}`, path.join(fonts, f));
add('/usr/share/fonts/dejavu/DejaVuSans.ttf', path.join(fonts, 'DejaVuSans.ttf'));
const head = Buffer.from(JSON.stringify(list)), n = Buffer.alloc(4); n.writeUInt32LE(head.length);
fs.mkdirSync(out, { recursive: true });
const put = (name, b) => { const z = zlib.gzipSync(b, { level: 9 }); fs.writeFileSync(path.join(out, name), z); console.log(name, b.length, 'bytes,', z.length, 'gzipped'); };
put('files.pack.gz', Buffer.concat([n, head, ...parts]));
put('scoot.wasm.gz', fs.readFileSync(wasm));
for (const f of fs.readdirSync(path.join(here, 'page'))) fs.copyFileSync(path.join(here, 'page', f), path.join(out, f));
