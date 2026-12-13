// Build gate: the homepage hero is the promo tour, served the way the
// site promises. Run after `astro build` (`pnpm verify`, the nix
// `docs-site` derivation, and CI). The assets come from
// `scripts/promo-site-assets.sh` (dev/promo-shots.md).
//
// It checks the built `dist/index.html`:
//   - the hero holds one `<video>`: muted, looping, inline, with native
//     controls, a poster and a fixed size, and no `autoplay` attribute
//     (the inline script turns autoplay on only when the visitor has not
//     asked for reduced motion, so no-JS and reduced-motion visitors get
//     the poster and a play control);
//   - its sources are WebM first, then MP4, and both files exist;
//   - the videos and the poster stay within their size budgets;
//   - the figure's caption credits the wallpaper (ESO/M. Kornmesser,
//     CC BY 4.0) and links the commit `tour/tour.json` records.
import { existsSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

const root = new URL('..', import.meta.url).pathname;
const dist = join(root, 'dist');

// Budgets (bytes). The refresh script refuses to write past the video
// budget too; keep the two in step.
export const MAX_VIDEO_BYTES = 3_000_000;
export const MAX_POSTER_BYTES = 250_000;

const failures = [];
const fail = (message) => failures.push(message);

const html = readFileSync(join(dist, 'index.html'), 'utf8');
const manifest = JSON.parse(readFileSync(join(dist, 'tour', 'tour.json'), 'utf8'));

const hero = html.match(/<div class="hero[^"]*"[\s\S]*?<\/figure>/)?.[0] ?? '';
const videos = [...hero.matchAll(/<video\b([^>]*)>([\s\S]*?)<\/video>/g)];
if (videos.length !== 1) fail(`hero: expected one <video>, found ${videos.length}`);
const [, attrs = '', inner = ''] = videos[0] ?? [];

const hasAttr = (name) => new RegExp(`(?:^|\\s)${name}(?:\\s|=|$)`).test(attrs);
for (const name of ['muted', 'loop', 'playsinline', 'controls', 'poster', 'width', 'height']) {
  if (!hasAttr(name)) fail(`hero video: missing the ${name} attribute`);
}
if (hasAttr('autoplay')) {
  fail('hero video: an `autoplay` attribute plays it for reduced-motion and no-JS visitors too');
}

// Resolves a page URL (`./x`, `/x`) to its file in dist/.
const fileOf = (url) => join(dist, url.replace(/^\.?\//, ''));

const sources = [...inner.matchAll(/<source\b[^>]*src="([^"]+)"[^>]*type="([^"]+)"/g)].map(
  ([, src, type]) => ({ src, type }),
);
const types = sources.map((source) => source.type).join(', ');
if (types !== 'video/webm, video/mp4') {
  fail(`hero video: sources must be WebM then MP4, found [${types}]`);
}
for (const { src } of sources) {
  const file = fileOf(src);
  if (!existsSync(file)) fail(`hero video: ${src} is not in dist/`);
  else if (statSync(file).size > MAX_VIDEO_BYTES) {
    fail(`hero video: ${src} is ${statSync(file).size} bytes, over the ${MAX_VIDEO_BYTES} budget`);
  }
}
const poster = attrs.match(/poster="([^"]+)"/)?.[1];
if (poster) {
  const file = fileOf(poster);
  if (!existsSync(file)) fail(`hero video: poster ${poster} is not in dist/`);
  else if (statSync(file).size > MAX_POSTER_BYTES) {
    fail(`hero video: poster is ${statSync(file).size} bytes, over the ${MAX_POSTER_BYTES} budget`);
  }
}

const script = html.match(/<script>([^<]*prefers-reduced-motion[^<]*)<\/script>/)?.[1] ?? '';
if (!script.includes('(prefers-reduced-motion: reduce)') || !script.includes('.play()')) {
  fail('hero video: no inline script that plays it only without reduced motion');
}

const caption = hero.match(/<figcaption[^>]*>([\s\S]*?)<\/figcaption>/)?.[1] ?? '';
for (const needle of ['ESO/M. Kornmesser', 'CC BY 4.0']) {
  if (!caption.includes(needle)) fail(`hero caption: missing "${needle}"`);
}
const sha = manifest.built_from ?? '';
if (!/^[0-9a-f]{40}$/.test(sha)) fail(`tour.json: built_from "${sha}" is not a full commit`);
else if (!caption.includes(`https://github.com/scoot-sh/scoot/commit/${sha}`)) {
  fail(`hero caption: does not link the commit tour.json records (${sha.slice(0, 8)})`);
}

if (failures.length > 0) {
  console.error('test-tour-hero: FAIL');
  for (const failure of failures) console.error(`  - ${failure}`);
  process.exit(1);
}
console.log(`test-tour-hero: ok (tour from ${sha.slice(0, 8)}, ${sources.length} sources)`);
