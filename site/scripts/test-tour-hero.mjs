// Build gate: the homepage's promo tour (the figure right under the cat
// hero) is served the way the site promises. Run after `astro build`
// (`pnpm verify`, the nix `docs-site` derivation, and CI). The assets come from
// `scripts/promo-site-assets.sh` (dev/promo-shots.md).
//
// It checks the built `dist/index.html`:
//   - the page holds one `<video>`, in one tour figure
//     (`figure.home-tour`) after the hero: muted, looping, inline, with
//     native controls, a poster, a fixed size and `preload="none"`, and no
//     `autoplay` attribute (the inline script starts it only when the
//     visitor has not asked for reduced motion, so no-JS and
//     reduced-motion visitors get the poster and a play control, and
//     nobody downloads it before scrolling to it);
//   - its sources are WebM first, then MP4, and both files exist;
//   - the videos and the poster stay within their size budgets;
//   - its inline script, run under node:vm against a stub video,
//     `matchMedia` and IntersectionObserver (MOTION_CASES), plays only
//     without reduced motion and once the tour is in view, pauses when
//     reduced motion turns on, and when it turns off plays again only if
//     the script paused it, never after the visitor's own pause;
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

// Runs the tour's inline script against a stub video, `matchMedia` and
// (optionally) IntersectionObserver, then walks a list of steps. The stub
// behaves like a browser: `play()` and `pause()` change `paused` at once
// but fire their `play`/`pause` events later (a queued task), so the steps
// flush events between actions, and a step can flush before or after the
// next one to try both orders. Returns what went wrong, so a negated
// condition, an unconditional `play()` or a replay after the visitor's
// pause all fail.
//
// Steps: 'flush' (deliver queued events), 'visitorPause', 'visitorPlay'
// (the native controls), 'reduceOn', 'reduceOff' (the OS setting changes),
// 'intoView' (the tour scrolls into the viewport).
export function runMotionScript(source, { reduce, observer = false, steps = [] }) {
  const problems = [];
  const calls = [];
  const queue = [];
  const handlers = { play: [], pause: [] };
  const video = {
    paused: true,
    play() {
      calls.push('play');
      if (video.paused) {
        video.paused = false;
        queue.push('play');
      }
      return Promise.resolve();
    },
    pause() {
      calls.push('pause');
      if (!video.paused) {
        video.paused = true;
        queue.push('pause');
      }
    },
    addEventListener(type, fn) {
      if (handlers[type]) handlers[type].push(fn);
    },
  };
  // Queued work: a media event name, or a function (an observer callback).
  const flush = () => {
    while (queue.length > 0) {
      const item = queue.shift();
      if (typeof item === 'function') item();
      else for (const fn of handlers[item]) fn({ type: item });
    }
  };
  const listeners = [];
  const query = {
    matches: reduce,
    media: '(prefers-reduced-motion: reduce)',
    addEventListener: (type, fn) => type === 'change' && listeners.push(fn),
    addListener: (fn) => listeners.push(fn),
  };
  const observers = [];
  const context = {
    document: { querySelector: (selector) => (selector.includes('video') ? video : null) },
    matchMedia: (media) => {
      if (media !== '(prefers-reduced-motion: reduce)') {
        problems.push(`asked matchMedia for "${media}"`);
      }
      return query;
    },
  };
  if (observer) {
    context.IntersectionObserver = class {
      constructor(callback) {
        this.callback = callback;
        this.targets = [];
        observers.push(this);
      }
      // Browsers call back once, soon after observe(), with the target's
      // current state: here out of view, as the tour is below the fold on
      // a desktop. A script that plays on that first callback fails.
      observe(target) {
        this.targets.push(target);
        queue.push(() => {
          if (this.targets.includes(target)) {
            this.callback([{ target, isIntersecting: false }], this);
          }
        });
      }
      disconnect() {
        this.targets = [];
      }
    };
  }
  try {
    vm.runInNewContext(source, context, { timeout: 1000 });
  } catch (error) {
    problems.push(`threw: ${error.message}`);
    return { problems, calls, paused: video.paused };
  }
  flush();
  const atLoad = calls.splice(0);
  const setReduce = (matches) => {
    query.matches = matches;
    if (listeners.length === 0) problems.push('listens for no change to the preference');
    for (const fn of listeners) fn({ matches, media: query.media });
  };
  for (const step of steps) {
    if (step === 'flush') flush();
    else if (step === 'visitorPause') {
      video.paused = true;
      queue.push('pause');
    } else if (step === 'visitorPlay') {
      video.paused = false;
      queue.push('play');
    } else if (step === 'reduceOn') setReduce(true);
    else if (step === 'reduceOff') setReduce(false);
    else if (step === 'intoView') {
      for (const o of observers) {
        if (o.targets.length > 0) {
          o.callback(o.targets.map((target) => ({ target, isIntersecting: true })), o);
        }
      }
    } else throw new Error(`unknown step ${step}`);
  }
  flush();
  return { problems, atLoad, calls, paused: video.paused, observed: observers.length > 0 };
}

// Every case the script must get right: the start (reduced motion or not,
// in view or not) and the full matrix of how the video came to be paused or
// playing (the visitor, reduced motion, or playing) by each change to the
// setting. `paused` is where the video must end; `never` is a call it must
// not make after load.
export const MOTION_CASES = [
  { name: 'without reduced motion it plays at load', reduce: false, steps: [], paused: false, atLoad: 'play' },
  { name: 'with reduced motion it does not play at load', reduce: true, steps: [], paused: true, never: 'play' },
  // Playing on its own.
  { name: 'playing, then reduced motion turns on: it pauses', reduce: false, steps: ['reduceOn'], paused: true, never: 'play' },
  { name: 'playing, then reduced motion turns off: it keeps playing', reduce: false, steps: ['reduceOff'], paused: false, never: 'pause' },
  // Playing because the visitor pressed play under reduced motion.
  { name: "the visitor's play under reduced motion, then it turns off: it keeps playing", reduce: true, steps: ['visitorPlay', 'flush', 'reduceOff'], paused: false, never: 'pause' },
  { name: "the visitor's play, then reduced motion turns on: it pauses", reduce: false, steps: ['visitorPause', 'flush', 'visitorPlay', 'flush', 'reduceOn'], paused: true, never: 'play' },
  // Paused by reduced motion.
  { name: 'paused by reduced motion at load, then it turns off: it plays', reduce: true, steps: ['reduceOff'], paused: false },
  { name: 'paused by reduced motion mid-play, then it turns off: it plays', reduce: false, steps: ['reduceOn', 'flush', 'reduceOff'], paused: false },
  { name: 'paused by reduced motion, before its pause event, it turns off: it plays', reduce: false, steps: ['reduceOn', 'reduceOff'], paused: false },
  { name: 'paused by reduced motion, then it turns on again: it stays paused', reduce: true, steps: ['reduceOn'], paused: true, never: 'play' },
  // Paused by the visitor.
  { name: "the visitor's pause, then reduced motion turns on: it stays paused", reduce: false, steps: ['visitorPause', 'flush', 'reduceOn'], paused: true, never: 'play' },
  { name: "the visitor's pause, then reduced motion turns on and off: it stays paused", reduce: false, steps: ['visitorPause', 'flush', 'reduceOn', 'flush', 'reduceOff'], paused: true, never: 'play' },
  { name: "the visitor's pause, then reduced motion turns on and off before any event: it stays paused", reduce: false, steps: ['visitorPause', 'flush', 'reduceOn', 'reduceOff'], paused: true, never: 'play' },
  { name: "the visitor's play and pause under reduced motion, then it turns off: it stays paused", reduce: true, steps: ['visitorPlay', 'flush', 'visitorPause', 'flush', 'reduceOff'], paused: true, never: 'play' },
  { name: "paused and resumed by reduced motion, then the visitor's pause, then reduced motion turns on and off: it stays paused", reduce: false, steps: ['reduceOn', 'flush', 'reduceOff', 'flush', 'visitorPause', 'flush', 'reduceOn', 'flush', 'reduceOff'], paused: true },
  { name: "the visitor's pause, then a spurious change with no reduced motion: it stays paused", reduce: false, steps: ['visitorPause', 'flush', 'reduceOff'], paused: true, never: 'play' },
  // Started from an IntersectionObserver, so a visitor who never scrolls
  // to the tour never loads it.
  { name: 'out of view at load it does not play, after the first observer callback either', reduce: false, observer: true, steps: ['flush'], paused: true, never: 'play', atLoad: 'none' },
  { name: 'scrolled into view it plays', reduce: false, observer: true, steps: ['intoView'], paused: false },
  { name: 'scrolled into view under reduced motion it does not play', reduce: true, observer: true, steps: ['intoView'], paused: true, never: 'play' },
  { name: 'reduced motion turns off before the tour is in view: it waits', reduce: true, observer: true, steps: ['reduceOff'], paused: true, never: 'play' },
  { name: 'reduced motion turns off before the tour is in view: it plays once it is', reduce: true, observer: true, steps: ['reduceOff', 'intoView'], paused: false },
  { name: "the visitor's pause before the tour scrolled in stays", reduce: false, observer: true, steps: ['visitorPlay', 'flush', 'visitorPause', 'flush', 'intoView'], paused: true, never: 'play' },
];

export function checkMotionScript(source) {
  const problems = [];
  for (const c of MOTION_CASES) {
    const result = runMotionScript(source, c);
    for (const problem of result.problems) problems.push(`${c.name}: ${problem}`);
    if (result.paused !== c.paused) {
      problems.push(`${c.name}: ended ${result.paused ? 'paused' : 'playing'} (calls after load [${result.calls}])`);
    }
    if (c.never && result.calls.includes(c.never)) {
      problems.push(`${c.name}: called ${c.never}() after load [${result.calls}]`);
    }
    if (c.atLoad === 'play' && result.atLoad?.at(-1) !== 'play') {
      problems.push(`${c.name}: at load did [${result.atLoad}]`);
    }
    if (c.atLoad === 'none' && result.atLoad?.length) {
      problems.push(`${c.name}: at load did [${result.atLoad}]`);
    }
    if (c.observer && !result.observed) {
      problems.push(`${c.name}: never made an IntersectionObserver`);
    }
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
// The poster shows and nothing else loads until the visitor scrolls to
// the tour (the inline script starts it from an IntersectionObserver).
const preload = attrs.match(/preload="([^"]*)"/)?.[1];
if (preload !== 'none') fail(`tour video: preload must be "none", found "${preload ?? ''}"`);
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
