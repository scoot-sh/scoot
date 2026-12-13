// Build gate: the homepage's promo tour (the figure right under the cat
// hero) is served the way the site promises. Run after `astro build`
// (`pnpm verify`, the nix `docs-site` derivation, and CI). The assets come from
// `scripts/promo-site-assets.sh` (dev/promo-shots.md).
//
// It checks the built `dist/index.html`:
//   - the page holds one `<video>`, in one tour figure
//     (`figure.home-tour`) after the hero: muted, looping, inline, with
//     native controls, a poster and a fixed size, and no `autoplay` attribute
//     (the inline script turns autoplay on only when the visitor has not
//     asked for reduced motion, so no-JS and reduced-motion visitors get
//     the poster and a play control);
//   - its sources are WebM first, then MP4, and both files exist;
//   - the videos and the poster stay within their size budgets;
//   - its inline script, run under node:vm against a stub video and
//     `matchMedia`, plays at load only without reduced motion, pauses
//     when reduced motion turns on, and plays when it turns off;
//   - the figure's caption credits the wallpaper (ESO/M. Kornmesser,
//     CC BY 4.0) and links the commit `tour/tour.json` records.
import { existsSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import vm from 'node:vm';

const root = new URL('..', import.meta.url).pathname;
const dist = join(root, 'dist');

// Budgets (bytes). The refresh script refuses to write past the video
// budget too; keep the two in step.
export const MAX_VIDEO_BYTES = 3_000_000;
export const MAX_POSTER_BYTES = 250_000;

const failures = [];
const fail = (message) => failures.push(message);

// Runs the tour's inline script once per case: the visitor's reduced-motion
// preference at load (`reduce`), then optionally a change to `later`.
// Returns what went wrong, so a negated condition or an unconditional
// `play()` both fail.
export function checkMotionScript(source) {
  const problems = [];
  const run = (reduce, later) => {
    const calls = [];
    const video = {
      play() {
        calls.push('play');
        return Promise.resolve();
      },
      pause() {
        calls.push('pause');
      },
    };
    const listeners = [];
    const query = {
      matches: reduce,
      media: '(prefers-reduced-motion: reduce)',
      addEventListener: (type, fn) => type === 'change' && listeners.push(fn),
      addListener: (fn) => listeners.push(fn),
    };
    const context = {
      document: { querySelector: (selector) => (selector.includes('video') ? video : null) },
      matchMedia: (media) => {
        if (media !== '(prefers-reduced-motion: reduce)') {
          problems.push(`asked matchMedia for "${media}"`);
        }
        return query;
      },
    };
    try {
      vm.runInNewContext(source, context, { timeout: 1000 });
    } catch (error) {
      problems.push(`threw: ${error.message}`);
      return { atLoad: calls, afterChange: [] };
    }
    const atLoad = calls.splice(0);
    if (later !== undefined) {
      query.matches = later;
      if (listeners.length === 0) problems.push('listens for no change to the preference');
      for (const fn of listeners) fn({ matches: later, media: query.media });
    }
    return { atLoad, afterChange: calls };
  };
  const last = (list) => list.at(-1);

  const motionOk = run(false);
  if (last(motionOk.atLoad) !== 'play') {
    problems.push(`without reduced motion it must play at load, did [${motionOk.atLoad}]`);
  }
  const reduced = run(true);
  if (reduced.atLoad.includes('play')) {
    problems.push(`with reduced motion it must not play at load, did [${reduced.atLoad}]`);
  }
  const turnsOn = run(false, true);
  if (last(turnsOn.afterChange) !== 'pause' || turnsOn.afterChange.includes('play')) {
    problems.push(`turning reduced motion on mid-play must pause, did [${turnsOn.afterChange}]`);
  }
  const turnsOff = run(true, false);
  if (last(turnsOff.afterChange) !== 'play') {
    problems.push(`turning reduced motion off must play, did [${turnsOff.afterChange}]`);
  }
  return problems;
}

const html = readFileSync(join(dist, 'index.html'), 'utf8');
const manifest = JSON.parse(readFileSync(join(dist, 'tour', 'tour.json'), 'utf8'));

const figures = [...html.matchAll(/<figure class="home-tour">[\s\S]*?<\/figure>/g)];
if (figures.length !== 1) fail(`page: expected one tour figure, found ${figures.length}`);
const tour = figures[0]?.[0] ?? '';
const heroAt = html.indexOf('<div class="hero');
if (heroAt === -1 || (figures[0] && figures[0].index < heroAt)) {
  fail('page: the tour must come after the hero');
}
const pageVideos = (html.match(/<video\b/g) ?? []).length;
if (pageVideos !== 1) fail(`page: expected one <video> (the tour), found ${pageVideos}`);
const videos = [...tour.matchAll(/<video\b([^>]*)>([\s\S]*?)<\/video>/g)];
if (videos.length !== 1) fail(`tour figure: expected one <video>, found ${videos.length}`);
const [, attrs = '', inner = ''] = videos[0] ?? [];

const hasAttr = (name) => new RegExp(`(?:^|\\s)${name}(?:\\s|=|$)`).test(attrs);
for (const name of ['muted', 'loop', 'playsinline', 'controls', 'poster', 'width', 'height']) {
  if (!hasAttr(name)) fail(`tour video: missing the ${name} attribute`);
}
if (hasAttr('autoplay')) {
  fail('tour video: an `autoplay` attribute plays it for reduced-motion and no-JS visitors too');
}

// Resolves a page URL (`./x`, `/x`) to its file in dist/.
const fileOf = (url) => join(dist, url.replace(/^\.?\//, ''));

const sources = [...inner.matchAll(/<source\b[^>]*src="([^"]+)"[^>]*type="([^"]+)"/g)].map(
  ([, src, type]) => ({ src, type }),
);
const types = sources.map((source) => source.type).join(', ');
if (types !== 'video/webm, video/mp4') {
  fail(`tour video: sources must be WebM then MP4, found [${types}]`);
}
for (const { src } of sources) {
  const file = fileOf(src);
  if (!existsSync(file)) fail(`tour video: ${src} is not in dist/`);
  else if (statSync(file).size > MAX_VIDEO_BYTES) {
    fail(`tour video: ${src} is ${statSync(file).size} bytes, over the ${MAX_VIDEO_BYTES} budget`);
  }
}
const poster = attrs.match(/poster="([^"]+)"/)?.[1];
if (poster) {
  const file = fileOf(poster);
  if (!existsSync(file)) fail(`tour video: poster ${poster} is not in dist/`);
  else if (statSync(file).size > MAX_POSTER_BYTES) {
    fail(`tour video: poster is ${statSync(file).size} bytes, over the ${MAX_POSTER_BYTES} budget`);
  }
}

// The inline script's behaviour, not its text: run it in a VM against a
// stub video and a stub `matchMedia`, for each starting preference and
// each later change, and check what it did to the video.
const script = html.match(/<script>([^<]*prefers-reduced-motion[^<]*)<\/script>/)?.[1] ?? '';
if (!script) fail('tour video: no inline script reads prefers-reduced-motion');
else {
  for (const failure of checkMotionScript(script)) fail(`tour video script: ${failure}`);
}

const caption = tour.match(/<figcaption[^>]*>([\s\S]*?)<\/figcaption>/)?.[1] ?? '';
for (const needle of ['ESO/M. Kornmesser', 'CC BY 4.0']) {
  if (!caption.includes(needle)) fail(`tour caption: missing "${needle}"`);
}
const sha = manifest.built_from ?? '';
if (!/^[0-9a-f]{40}$/.test(sha)) fail(`tour.json: built_from "${sha}" is not a full commit`);
else if (!caption.includes(`https://github.com/scoot-sh/scoot/commit/${sha}`)) {
  fail(`tour caption: does not link the commit tour.json records (${sha.slice(0, 8)})`);
}

if (failures.length > 0) {
  console.error('test-tour-hero: FAIL');
  for (const failure of failures) console.error(`  - ${failure}`);
  process.exit(1);
}
console.log(`test-tour-hero: ok (tour from ${sha.slice(0, 8)}, ${sources.length} sources)`);
