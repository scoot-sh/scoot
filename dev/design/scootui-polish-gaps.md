# scootui and compositor polish: gap analysis

2026-11-28. Where scootui (`crates/scootui`) and the compositor
(`crates/scoot`) fall short of the most polished desktop looks, and how to
close each gap without giving up the CPU tier. Every capability claim was
checked against the working tree on this date and is cited `file:line`.
Inputs: the design-lab inventory and the two research notes behind it
(Rune, Superlogical, Vercel UI SDK, Omarchy, Nuxt UI, Cursor, Linear, the
desktop HIGs). Nothing here is a backlog entry yet. The ids are stable so
entries filed later can name them.

Two rules judge every item here (the user, 2026-11-29; `CLAUDE.md`,
Vision): **the default is the product** (a change is judged on a
full-desktop zero-config screenshot, all surfaces together, not the
component alone) and **lab == native** (the lab and the crates change in
the same PR, and `lab/src/fidelity.ts` names what still differs). Two
pieces now carry the family resemblance and every new surface should use
them rather than numbers of its own: `scootui::surface` (spacing step,
pads, radii, the hover lift, the app wash, the frosted backdrop token) and
`scootui::app_color` (one color per app, from `scoot_look::app_color`).

Constraints every proposal keeps (from `CLAUDE.md`): pixman/software
rendering must keep working and GPU-free operation is a hard requirement;
no heap allocation per frame or per event; damage-limited redraws;
benchmark before and after any hot-path change; `scoot-core` is not
touched. No gap below needs `scoot-core`: all of them are drawing, token or
IPC changes.

## 1. What "polished" needs, and what we have

The research converges on a short list. Most of it is cheap on a CPU:

| What polished desktops do | Source | CPU cost | scoot today |
|---|---|---|---|
| Layered surfaces 1.5–3 L* apart, opaque | Linear, Cursor, Zed, Nuxt | free | one `surface` role (`crates/scoot-look/src/schema.rs:140-154`) |
| Every state is fg at an alpha (0.04 / 0.08 / 0.18 / 0.22 / 0.35) | Omarchy, Nuxt, Cursor | free | 6 opaque roles, hover is a color swap (`crates/scootui/src/theme.rs:17-32`) |
| 1 px hairlines at 5–15 % alpha, inner top highlight | Linear, Cursor, Tahoe | cheap | strokes are opaque only (`crates/scootui/src/paint/rounded.rs:132`) |
| Looks from 3 seeds (bg, fg, accent) in OKLab/LCH with contrast floors | Rune, Linear, Raycast | free (once at load) | hand-set palettes; no OKLab anywhere in `crates/scoot-look/src` |
| Concentric radii, per-corner radii | Tahoe, Rune | free | one radius per shape (`crates/scootui/src/paint.rs:42-67`) |
| Smooth corners on windows | everyone | cheap if precomputed | 1 px staircase (`crates/scoot/src/compositor/rounded.rs:28-37`) |
| Layered soft shadows on floating surfaces only | Linear, niri, Omarchy | moderate, cacheable | 3 presets in shell apps (`crates/scootui/src/effects.rs:40-53`); none on windows (`crates/scoot/src/compositor/decorations.rs:12-17`) |
| Frosted glass | Tahoe, Hyprland | expensive live; cheap prebaked | none; Omarchy itself turns blur off on llvmpipe |
| Tabular digits, kerning, medium/semibold weights | Linear, libadwaita, Windows | moderate | no kerning (`crates/scootui/src/text.rs:1-4`), Regular/Bold only (`text.rs:91`) |
| Short motion with exit < enter, hover tweens, reduced-motion mode | Rune, Fluent, Kirigami | cheap (small damage) | entrance motion in shell apps; hover instant; no reduced motion anywhere |
| Gradient wallpaper with grain; accent tied to wallpaper | Superlogical, Arc, unixporn | free (rendered once) | scootbg does color or image only |

So the gap is not raw rendering power. It is a token system that cannot say
"fg at 8 %", a text stack that cannot do tabular digits or a 510 weight, and
a handful of effects (AA corners, backdrop, window shadows) that need to be
precomputed rather than drawn live.

What is already good and should be kept as the model: analytic AA in every
scootui fill (`crates/scootui/src/paint.rs:88-97`), cached shadow tables
built off the hot path (`crates/scootui/src/paint/depth.rs:138-175`),
per-module damage in the bar (`crates/scootbar/src/render.rs:5-23`), zero
cost when the compositor's animations are off
(`crates/scoot/src/compositor/animation.rs:9-15`).

One renderer fact matters for every compositor item below: only `--tty`
passes a real buffer age; `--headless` and `--nested` pass age 0, so every
frame there repaints the whole output
(`crates/scoot/src/compositor/render.rs:2104-2114`). A compositor effect
must therefore be cheap per *frame*, not just per damage rect, on those
backends, and webtop runs nested.

## 2. Gap table

"Core?" is whether the change touches `scoot-core`. None does.

| id | Blocks | Crate(s) | Current state (verified) | Proposed design | CPU / memory cost | Core? |
|---|---|---|---|---|---|---|
| `state-alpha-ladder` | Omarchy/Nuxt/Linear state language; selection as fg-alpha, not accent; Graphite, Mint Slate, Monolith looks | scoot-look, scootui, all apps | `Theme` is 6 opaque roles (`theme.rs:17-32`); `Color::parse` takes `#rrggbb` only (`crates/scootui/src/color.rs:36-48`); hovered popup row = `dim` fill | Look token `[state] rest/hover/selected/pressed/selection` as alphas (defaults 0.04/0.08/0.18/0.22/0.35) of `foreground` over the surface. Resolve to opaque colors once at theme load with `Color::mix` (`color.rs:70`); only translucent surfaces blend at draw time | Free: same fills, new colors. Translucent surfaces: one blend per state rect (already how `fill_shaped` works) | no |
| `alpha-strokes` | hairlines at 5–15 %, rings that read on any wallpaper | scootui | `stroke_rounded(rect, radius, width, color)` has no alpha (`paint/rounded.rs:132`) | Add `alpha: u8` to `stroke_rounded`/`fill_rounded_edge`, routed through `blend` like `fill_rounded_gradient` | Perimeter pixels only: a 520×282 launcher border is ~1.6 k pixels | no |
| `inner-highlight` | Tahoe/Linear "lit edge", pressed-in buttons | scootui | none | `paint::edge_light(rect, radius, top_alpha, bottom_alpha)`: one row inside the top edge, faded to 0 across the corner arcs with the existing corner coverage; optional bottom shade | One row per surface, painted with the surface (no new damage) | no |
| `per-corner-radius` | bar-attached popups (flat top), tabs, segmented controls, grouped notifications | scootui | `Corners` holds one radius (`paint.rs:42-67`); `fill_rounded_gradient`, `stroke_rounded`, `Shadow::paint` take one `radius` (`paint/rounded.rs:26`, `paint/depth.rs:181`) | `Radii { tl, tr, br, bl }`; each distinct radius looks up the same r×r table (shared, built once per radius). Shadow corners already keyed per radius (`depth.rs:78-82`) | Zero per frame; tables are r² bytes per distinct radius | no |
| `concentric-radii` | Tahoe nesting; launcher highlight that sits right inside the panel | scootui, scootlaunch, scootnotify | each app picks inner radii itself (launcher highlight = `min(radius, row_h/2)`, `crates/scootlaunch/src/layout.rs:213`) | `region::inner_radius(outer, inset) = outer.saturating_sub(inset)` and use it at every nested shape | Free | no |
| `gradient-n-stop` | Omarchy 45° borders, Superlogical ramp, Arc frame, radial highlights | scootui | vertical, 2 stops only (`paint/rounded.rs:26-32`, `row_color` `rounded.rs:294-300`); fill style fixed ±26/20 shift (`effects.rs:83-96`) | `Gradient { axis: Vertical / Horizontal / Angle(deg), stops: [Stop; 4] }` (fixed array, no `Vec`). Vertical keeps the per-row path. Horizontal and angled precompute a 1-D color LUT into a reused scratch buffer sized to the surface, then index per pixel | Vertical free; others ~one LUT read per pixel, the same order as the blend already done. LUT ≤ 4 × long side bytes | no |
| `gradient-dither` | banding on tall gradients, wallpaper ramps, prebaked blur | scootui, scootbg | no dithering anywhere (`grep dither` is empty); 8-bit per-row lerp bands visibly at 26/255 over 300 rows | 4×4 ordered (Bayer) dither added in the row lerp; a 64×64 grain tile for wallpapers, generated once | Free on the fill path (one add per pixel); tile 16 KiB | no |
| `wallpaper-preblur` | Frostline, glass bar/launcher/notifications | scootbg, scootbar, scootui | scootbg already blurs each rendered output for the lock screen, ≤320 px long side, ~10 ms at 4K, on the worker thread (`crates/scootbg/src/lockblur.rs:1-20`, `docs/backlog/resolved/lock-screen-per-output-blur-done.md`) | Bake a higher-resolution backdrop per output at wallpaper-set time, hand it to the bar, which paints it **opaque** under its own fill. See §3.1 | One-time ~5–15 ms per set (estimate from the lock blur's 10 ms); ~2 MB shared at 4K quarter-res. Per frame: less than today, because the bar becomes opaque | no |
| `modal-scrim` | launcher/notification "focus" dim (Omarchy bg@0.5, Nuxt elevated/75) | scootlaunch, scootui `surfaces` | launcher surface is panel-sized only | Optional full-output overlay surface with a 1×1 `wp_single_pixel_buffer` scaled by viewporter (scoot already serves single-pixel buffers, `crates/scoot/src/compositor/single_pixel_buffer.rs`) | Client: no pixels. Compositor: one full-output OVER on open (~1–2 ms at 1080p, research B §6.13), static after; on headless/nested it is paid every frame while open | no |
| `aa-window-corners` | every rounded look; today's staircase is the most visible "cheap" tell | scoot | window cut is a per-row staircase, same on pixman and GLES (`rounded.rs:28-37`); ring arcs painted as solid spans (`rounded.rs:288-320`) | Draw the ring's outer arc with coverage alpha in its strip buffers, and put a small precomputed "fringe" element above each window corner that blends the ring color at `255 − coverage` over the window's edge pixels. See §3.2 | Fringe tables r²·4 bytes per (radius, color), shared; ~4 small composites per rounded window per frame | no |
| `continuous-corners` | Apple-grade looks (macOS and iOS use continuous "squircle" curvature, not circular arcs) | scootui, scoot | every rounded fill and window cut uses circular arcs | Make the corner profile a parameter of the coverage tables `aa-window-corners` and scootui's rounded fills already precompute: a superellipse (n≈5) profile instead of a circle. Same tables, different curve | Zero per frame; table build cost unchanged | no |
| `window-shadows` | depth for floating windows and dialogs (niri, Linear high) | scoot | out of scope by design so far (`decorations.rs:12-17`) | Floating windows only, 9-slice from cached corner and edge tables, never under the opaque window. See §3.5 | Per floating window: perimeter × blur pixels blended (~85 k px for an 800×600 deep shadow at 1×) | no |
| `custom-shadow` | Linear's layered stacks, niri spread, light-mode shadows | scootui, scoot-look | 3 presets, `offset_x` always 0, no spread, one layer (`effects.rs:40-53`); `ShadowSpec` already has `offset_x` (`depth.rs:37-50`) | `effects.shadow` accepts the presets or up to 3 layers `{x, y, blur, spread, alpha}`; spread = grow the rect before `paint` (free). Light polarity defaults to lower alpha | Each layer is one more `Shadow::paint`: measured 90 µs (soft) to 230 µs (deep) per paint on a notification stack (`dev/benches/shell-depth`) | no |
| `focus-ring-gradient` | Omarchy's shared gradient border on window, launcher, notifications, lock | scoot, scootui | ring is solid color per window | Paint the gradient into the rounded ring strips (already per-window `MemoryRenderBuffer`s, `decorations.rs:1047-1270`) at strip-build time; square path keeps `SolidColorBuffer` | Repainted only on resize or focus change, not per frame | no |
| `text-kerning` | every UI string; Inter and similar fonts look loose without pairs | scootui | "no shaping and no kerning" (`text.rs:1-4`); pen rounded per glyph (`text.rs:412`) | At font load, flatten pair kerning for the characters the app uses (Latin-1 first) into a sorted `(u32 pair, i16)` table: legacy `kern` via ab_glyph, GPOS PairPos via ttf-parser if its layout tables are compiled in. Look up per glyph pair at draw. See §3.4 | Per glyph: one binary search; table ≤ tens of KiB; `.text` growth must be measured against the shaping spike's ~250 KiB gate (`dev/spikes/scootbar/text-shaping.md:47`) | no |
| `subpixel-pen` | even spacing at 11–13 px | scootui | glyph origin is `pen.round()` (`text.rs:412`) | Quantize the pen to ¼ px; the glyph cache key gains a 2-bit phase | Up to 4× cache entries for small sizes; cache stays bounded (`MAX_GLYPHS = 512`, `text.rs:75`) | no |
| `tabular-nums` | clock, battery, volume, CPU without jitter; fewer bar relayouts | scootui, scootbar | no `tnum` support; the bar's clock keeps its span "in a font with tabular digits" only (`crates/scootbar/src/render.rs:13-16`), so with proportional digits a minute tick can move the span and force a full-bar redraw | `Text` option: digits 0–9 advance by the widest digit and are centred in it. Computed once per (font, size) | Free per frame, and removes the relayout redraw on proportional-digit fonts | no |
| `font-weights` | Linear's 510/590, Inter Display, italic in notifications | scootui | `Face` is Regular or Bold (`text.rs:91-95`); notifier fakes heavier weights by double-drawing | Variable-font instances chosen at load (ab_glyph's `VariableFont::set_variation`; check it in 0.2.32), a named-instance or static file per requested weight, plus an italic file lookup in `font/family.rs`. See §3.4 | No per-frame cost. A heap-read font is copied per instance; a mapped one shares pages (`font.rs:21-42`) | no |
| `font-fallbacks` | CJK + symbols + emoji outline coverage | scootui | at most 2 fallbacks (`text.rs:73`) | Raise to 4 (the design asked for 4) | Lookup walks one more font only for missing glyphs | no |
| `hover-transitions` | Rune/Nuxt 100–150 ms state tweens | scootui, scootbar, scootlaunch, scootnotify | hover is an instant swap; `Settle` exists for offsets (`crates/scootui/src/motion.rs:148-183`) | A color `Settle` per hovered element (at most two live: the one leaving and the one entering), ease-out, 120 ms, exits faster. Damage is that element's span only | ~8 frames per hover of one module span; idle stays 0 wakeups | no |
| `exit-motion` | windows that disappear abruptly; bar popups with no exit | scoot, scootbar | compositor fade is open-only (`animation.rs:245-252`, pinned by `animation/fade_close_tests.rs`); bar popups have no exit animation (inventory §2.1) | Popups: reuse the entrance timing reversed, no overshoot (`Timing::without_overshoot`, `motion.rs:116`). Windows: keep a copy of the last committed buffer at unmap for the fade's duration, only when `[animation]` is on | Window copy = window size × 4 bytes for ~150 ms; skipped above a size cap | no |
| `reduced-motion` | WCAG 2.3.3; GNOME `enable-animations=false`; CPU-tier default | scoot, scootui, scoot-look, scoot-rt | no reduce option in `scootui/src/motion.rs`, `scoot/src/compositor/animation.rs` or the look schema | One session setting (`[animation] reduce`, mirrored by look token `effects.motion = "reduced"`): spatial travel snaps, opacity and color fade ≤150 ms. `scoot look auto --follow-portal` already reads the desktop's settings (`crates/scootctl/src/look/auto.rs:6,94`); read the portal's reduced-motion key there | Saves frames | no |
| `three-seed-looks` | quick, consistent new looks; light twins; the design lab's generator | scoot-look, scootctl | palettes are hand-set; 5 required roles, 8 derived by copying (`resolved.rs` defaults); no OKLab in `crates/scoot-look/src` | `scoot look new --seed BG,FG,ACCENT [--contrast N]` derives surfaces, dim, border, hover, selection in OKLab with contrast floors from `contrast.rs`. See §3.3 | Free at runtime (resolve time only) | no |
| `surface-levels` | Linear/Cursor ladders; bar vs card vs launcher depth | scoot-look, apps | one `surface` (`schema.rs:140-154`) | `palette.surface-1..3`, defaulted from `three-seed-looks`; bar = 1, cards = 2, launcher/inputs = 3 | Free | no |
| `focus-ring-a11y` | WCAG 2.4.13 (≥3:1 change between focused and unfocused) | scoot-look | contrast checks `focus/background` and `border/background` (`crates/scoot-look/src/contrast.rs:198-228`) but not `focus` against `border`; all shipped looks set inactive width = active width, so focus is color-only | Add a reported `focus/border` ≥3:1 pair; let looks set `ring-inactive-width` < `ring-width`. Existing entry covers the dark inactive ring: [`look-dark-inactive-ring-contrast`](../../docs/backlog/core/look-dark-inactive-ring-contrast.md) | Free | no |
| `high-contrast` | `prefers-contrast`, portal `contrast` | scoot-look, scootctl | none | A derived high-contrast variant of any look (contrast floors raised to 7:1, hairlines to 30 %), switched by the same `--follow-portal` path | Free | no |
| `bar-pill-radius` | floating pill bars (Frostline, unixporn) | scoot-look | the look renderer clamps the bar radius to 14 because a look cannot set the height (`crates/scoot-look/src/render.rs:23-29`) | Accept `radius = "pill"` meaning `height / 2`, resolved by scootbar against its real height | Free | no |
| `procedural-wallpaper` | looks that ship without an image license; gradient + grain backgrounds | scootbg, scoot-look | `wallpaper.color` or `wallpaper.image` only (`schema.rs:258-270`) | `wallpaper.gradient = { stops, angle, grain }` rendered once into the same shared buffer an image uses | One render per set (same path as an image decode); same memory as a color-sized buffer is not possible, so it costs an image-sized buffer | no |
| `icon-strokes` | Lucide/Tabler-style line icons, two-tone status icons | scootui | path icons fill only, one tint (inventory §4.6, `crates/scootui/src/icon/path.rs`) | Stroke by outline expansion at rasterize time (cached bitmap, so never per frame) | Rasterize-time only | no |
| `widget-kit` | toggles, tabs, scrollbars for settings and control-center popups | scootui | popup rows are text, slider, button, ≤16 (`crates/scootui/src/popup/mod.rs`) | Add toggle, segmented, scrollbar as paint + state pairs like `entry` | Free when unused (feature-gated) | no |

Light looks: `music-desk` is already `polarity = "light"`
(`looks/music-desk/look.toml:9`), so a `light-look` gap is not listed. The
real gap is that shadows do not change with polarity (`effects.rs:40-53`),
which `custom-shadow` covers.

## 3. Design sketches for the top six

Ranked by visible impact per unit of cost. Each says where it hooks in, how
it caches, how damage works, what to benchmark and what can go wrong.

### 3.1 `wallpaper-preblur`: a baked backdrop for the bar and panels

**Status (2026-12-01, `feat/frosted-backdrops`).** The producer and the
shared consumer are built, and the notification cards and center use them
(`effects.backdrop = "frosted"`, six of the eight looks). Where the build
departs from the sketch below, and why:

- **Read, not mapped.** The consumer reads the file into its heap
  (`scootui::backdrop`) instead of mapping it: a user-writable file
  truncated in place kills a mapper with `SIGBUS`, the reason
  `scootbg_mem::file` maps fonts only where root alone could do that. At
  480 px on the long side the picture is 506 KiB, read once per change,
  and only for the output an app shows something on.
- **480 px long side, not ¼ resolution.** ¼ at 1080p, ⅛ at 4K, so the
  heap copy is bounded whatever the output; a blur of tens of logical
  pixels erases the detail a larger picture would hold.
- **Unblurred, each app blurs at its own radius.** scootbg publishes the
  area average only; `scootui::backdrop::Picture::blur` blurs once per
  change at the app's `backdrop-blur` (about a millisecond). One product
  then serves every radius, a user's per-app override costs scootbg
  nothing, and scootbg never learns a look's or an app's settings.
- **The bar is not frosted yet**, nor the launcher and the bar's popups:
  the bar needs the overlay-over-fullscreen fallback the risks below name,
  and the other two adopt `scootui::frost` the way the cards did.
- **Where a layer surface sits** comes from scoot's `outputs` reply (the
  usable area), asked when a surface appears and on a reload, since
  Wayland tells a client nothing about its surface's position.

**Why it is exact for the bar.** The bar is a `top`-layer surface with an
exclusive zone, so tiled and floating windows are laid out outside it, and
fullscreen hides the `top` layer (inventory §1.2). What is under the bar is
the wallpaper and nothing else. A blur baked from the wallpaper is the
correct backdrop, not an approximation.

**It also makes the bar cheaper.** Today a translucent bar is composited
`OVER` at 2.3–4.4× the cost of its opaque blit on pixman
(`docs/scootbar/backlog/resolved/bar-translucent-compositor-cost-done.md:102-107`).
With the blurred backdrop painted into the bar's own buffer, the bar can
commit `Xrgb8888` with a full opaque region again: the glass look costs
less per frame than today's flat translucency.

**Producer (scootbg).** Next to `lockblur::blurred_png`, on the same
worker thread and at the same moment (right after an output's buffer is
drawn, `crates/scootbg/src/lockblur.rs:12-16`), make a second product:

- area-average the rendered buffer to ¼ resolution (480×270 at 1080p,
  960×540 at 4K), three box passes at the look's blur radius (the lock
  blur's code with a different `SIGMA_PERMILLE`), then add the grain tile
  (`gradient-dither`);
- write it raw (BGRA, premultiplied, no PNG) into a memfd per output, and
  publish it the way the lock pictures are published: a file per output
  plus an `index` under `$XDG_RUNTIME_DIR/scootbg-NAME.backdrop/`, each
  replaced atomically (the lock directory's contract, already reviewed).
  A raw file lets the bar `mmap` it read-only instead of decoding.

It follows the output's choice, not transition frames, exactly as the lock
picture does, so a workspace switch with preloaded wallpapers repoints it
with no new work.

**Consumer (scootbar, later scootnotify and scootlaunch).** A new
`scootui::backdrop` module:

```rust
pub struct Backdrop {
    map: Option<Mapped>,      // read-only mapping of one output's file
    size: (u32, u32),         // ¼-res dimensions
    generation: u64,          // from the index line
}
impl Backdrop {
    /// Paints the region of the output under `rect` (output-local device
    /// px) into `canvas`, bilinear-upscaled. Allocates nothing.
    pub fn paint(&self, canvas: &mut Canvas<'_>, rect: Rect, output: (u32, u32));
}
```

The bar paints `Backdrop::paint` first, then its surface fill at the look's
`opacity.bar` alpha over it (a tint, which is what macOS-style glass is),
then the modules. A popup or the launcher that floats over windows cannot
use it honestly: those keep flat translucency unless a look opts into
`glass = "wallpaper"` for them, which is documented as showing the
wallpaper, not the windows.

**Change notification.** scootbg's control protocol has no subscribe
(`crates/scootbg/src/protocol.rs:674-772` lists the request types). Use an
inotify watch on the directory in the bar's poll loop (one fd, wakes only
on a wallpaper change), or add a `subscribe` request to scootbg. The inotify
route needs no protocol change.

**Damage.** The backdrop changes only on a wallpaper change. On a change
the bar repaints whole (it already does on frame or layout change,
`crates/scootbar/src/render.rs:18-23`). Module redraws repaint the
backdrop under their own span only, so per-module damage stays.

**Benchmark.** Before/after with the existing
`translucent_strip_blend_cost` (`crates/scoot/src/compositor/headless/bench.rs:833`)
and the bar's whole-redraw timing (0.17–0.23 ms today, inventory §5);
scootbg `set` latency on 1080p and 4K (the lock blur moved it from 203 to
208 ms median, the target is under +10 ms more); bar RSS against the
`lightest` ratchet ([`docs/scootbar/backlog/lightest.md`](../../docs/scootbar/backlog/lightest.md)).

**Risks.** The bar on the `overlay` layer covers fullscreen windows, where
the backdrop would be wrong: fall back to flat translucency there. A bar
with `margin` floats; the pixels around its rounded corners are still the
wallpaper, which is what the backdrop shows, so that stays correct. A
missing or stale file must degrade to the flat fill, never a blank bar. The
bar must not map a file another user can write (same ownership checks as
the font mapping, `crates/scootui/src/font.rs:29-42`).

### 3.2 `aa-window-corners`: smooth corners without a mask

**Why the staircase exists.** A per-pixel mask cannot be expressed through
Smithay's renderer-agnostic `draw` on pixman; damage rects are the only
clip (`crates/scoot/src/compositor/rounded.rs:28-37`). That stays true. The
proposal does not mask the window. It overpaints the fringe.

**Mechanism.** Rings are drawn under windows
(`crates/scoot/src/compositor/render/elements.rs:71-78`), and with a ring
the color outside the window's corner is known: it is the ring color.

1. Cut the window only where coverage is 0, not at the pixel-center rule,
   so the fringe pixels of the window are drawn.
2. Above each rounded window, add four small corner elements (r×r device
   px each) holding the ring color premultiplied by `255 − coverage`, using
   the same analytic coverage scootui uses (`crates/scootui/src/paint.rs:88-97`).
   Composited `OVER`, that gives `window·cov + ring·(1 − cov)` on the edge:
   an anti-aliased edge, with no mask, on both pixman and GLES.
3. In `paint_ring` (`rounded.rs:288-320`), write the outer arc with coverage
   alpha instead of solid spans, so the ring's outer edge against the gap
   is smooth too. The strips are already `MemoryRenderBuffer`s with alpha.

**Caching.** Fringe buffers are keyed by (physical radius, ring color,
corner). A session has two ring colors and one radius per scale, so a
handful of buffers of a few KiB each, built once and shared by every
window (`MemoryRenderBuffer` clones share storage). Rebuilt on look reload
or scale change only. The element `Id` stays stable per window and corner,
so the damage tracker treats them like the ring strips
(`decorations.rs:65-95`).

**Damage.** On `--tty` the tracker redraws the fringe whenever the window's
corner is damaged, because the fringe intersects that damage. On
`--headless`/`--nested` everything is redrawn anyway (age 0).

**Where it does not apply.** A ring width of 0 (or an inactive width of 0)
leaves the outside color unknown (wallpaper, another window). Keep the
staircase there and say so in the option's docs. CSD windows already get a
ring-colored backdrop under their corners (`decorations.rs:34-63`), so the
fringe composes with it.

**Benchmark.** `rounded_corners_cost` and `look_rounded_corners_cost_windows`
(`crates/scoot/src/compositor/headless/bench.rs:547,762`), before/after, at
1× and 2×, 1 and 8 windows. Expect +4 small composites per window per
frame; the gate is that the rounded tier stays within its measured budget.

**Risks.** Pixman and GLES blend premultiplied sources with slightly
different rounding, so the "byte-identical on both renderers" property in
`rounded.rs:31-33` becomes "within ±1": update the tests to say that rather
than drop the cross-renderer check. A client that draws its own
translucent corner (CSD) shows the ring color through the fringe, which is
the current CSD behavior anyway.

### 3.3 `three-seed-looks` with `surface-levels` and `state-alpha-ladder`

These three are one design: a look is three seeds plus overrides, and
everything else is derived once.

**Derivation (pure, in `scoot-look`, new module `derive.rs`).**

- Convert the seeds to OKLab (a small closed-form sRGB↔OKLab; no
  dependency).
- `surface-0` = background; `surface-1..3` step L by ±0.015–0.025 toward the
  foreground (Linear's 1.5–2 L* ladder), keeping the background's hue and
  capping chroma at 0.02 so the accent does not tint the neutrals (Linear's
  lesson, research B §6.3).
- `dim` = foreground mixed toward background in OKLab until it reaches 4.5:1
  on `surface-1`; a `faint` text step at 3:1 (Rune's floors, research A §1).
- `border` = foreground at the ladder's hairline alpha, resolved against
  `surface-0`, raised until it clears 3:1 where it marks a control
  (`focus-ring-a11y`).
- `hover`/`selected`/`pressed`/`selection` = foreground at the ladder
  alphas (0.08 / 0.18 / 0.22 / 0.35 by default) over each surface.
- `accent-fg` = black or white, whichever clears 4.5:1 on the accent.

Every derived value is a default under the existing `extends` and explicit
tokens, so the five shipped looks render exactly as now unless they opt in.
The contrast module (`crates/scoot-look/src/contrast.rs`) validates the
result like any hand-set look.

**Where it reaches the apps.** The 13 roles already flow to scootbar,
scootnotify and scootlaunch fragments (`render.rs` `render_bar`,
`render_shell_fragment`). Add the surface levels and the ladder as new
fragment keys; scootui's `Theme` gains `surfaces: [Color; 4]` and
`state: StateColors`, resolved at load. Apps never compute a color per
frame.

**Translucent surfaces.** On an opaque surface the ladder is a precomputed
color. On a translucent bar it must stay an alpha: paint with
`fill_shaped(span, fg, alpha, corners)`, which already exists
(`crates/scootui/src/paint.rs:486`).

**Benchmark.** None on a hot path (resolve time only). Measure
`scoot look apply` wall time before/after; pin derived palettes with
golden tests in `crates/scoot-look/tests/shipped.rs`.

**Risks.** A derived palette that passes contrast but looks muddy: the
generator needs the design lab's visual review, not only the validator.
Token sprawl: keep the new public tokens to `surface-1..3` and `[state]`.

### 3.4 Text: `tabular-nums`, `text-kerning`, `font-weights`

Polished UI text is mostly spacing and weight, not shaping. The rustybuzz
spike was NO-GO on size (343.4 KiB `.text` against ~250 KiB,
`docs/scootbar/backlog/resolved/scootui-text-shaping-spike-done.md:49-51`),
so the plan gets the three visible wins without a shaper.

**Tabular digits (do first).** In `Text`, store per (font, em) the widest
advance of `0`–`9`. A `tabular: bool` field on the draw style makes each
digit advance by that width and offsets the glyph by half the difference.
Measure and draw share it, so ellipsis and layout stay consistent. The bar
turns it on for clock, battery, volume, brightness and any module whose
text is mostly digits. Besides the look, it stops a proportional-digit font
from moving the clock's span every minute, which today forces a full-bar
relayout (`crates/scootbar/src/render.rs:13-23`).

**Kerning.** At `Text` construction (start or reload, never per frame),
build a sorted `Vec<(u32, i16)>` of kerning pairs for codepoints below
U+0250 (Latin, Latin-1, Latin Extended): from the legacy `kern` table, and
from GPOS PairPos where the font only has GPOS (Inter does). ab_glyph wraps
ttf-parser 0.25 (`Cargo.lock`); whether GPOS parsing is compiled in depends
on the features it enables, so check that first and measure the `.text`
delta against the same 250 KiB gate. If GPOS is not reachable without a
size hit, ship `kern`-table pairs only and document the limit. Per draw, one
binary search per adjacent pair, added to `pen`. The table is bounded (a
cap of 16 k pairs is 96 KiB).

**Subpixel pen.** Quantize `pen` to ¼ px and add the phase to the glyph
cache key (`text.rs:443`). Small text then spaces evenly instead of drifting
by up to half a pixel per glyph. Gate it behind sizes under ~20 px, where it
is visible, to keep cache pressure down.

**Weights.** Replace `Face::{Regular, Bold}` (`text.rs:91-95`) with a weight
(100–900) resolved at load to the closest available face: a variable font
instanced with `set_variation("wght", w)` (verify ab_glyph 0.2.32 exposes
`VariableFont` on the font types scootui uses), or a static sibling file
(`Family-Medium`, `Family-SemiBold`) found by `font/family.rs`. Each weight
gets its own index in the cache key (the key has room: font index is a
shifted `u64`, `text.rs:443`). Add `Family-Italic` lookup so the
notifier's `<i>` gets a real face.

Memory: on a read-only mapped font each instance is a parser struct over
shared pages; on a heap-read font (the non-Nix path, `font.rs:36-42`) each
`FontVec` instance copies the file, so cap instances at 3 (regular,
medium/semibold, bold) and say so.

**Benchmark.** `crates/scootui/src/text/tests.rs` timings and the bar's
whole-redraw and clock-tick numbers in the `lightest` ratchet; stripped
binary size of scootbar (1.77–1.9 MB today, inventory §5) before/after.

**Risks.** Kerning with fallback fonts: only kern pairs inside one font.
Tabular digits in a font whose digits are already tabular: no change, by
construction. Variable instancing cost at load for large CJK fallbacks:
never instance fallbacks.

### 3.5 `window-shadows`: floating windows only, 9-slice

**Scope.** Floating windows (dialogs, transients, user-floated windows)
only. Tiled columns sit in gaps of 12–20 px where a 28 px shadow would land
on the neighbor, and Omarchy and niri's defaults both keep tiled windows
flat. Never on fullscreen or maximized windows.

**Elements.** Per shadow spec (from the look's `custom-shadow`, so the
compositor and the shell apps share one definition) build once:

- four corner tables of `(r + blur)²` premultiplied pixels, from the same
  falloff math as `scootui::paint::depth` (`depth.rs:155-175`), as
  `MemoryRenderBuffer`s;
- four edge strips of `blur × 1` pixels, drawn stretched to the window's
  side length (Smithay elements take a destination size; the pixman path
  already scales, see `crates/scoot/src/compositor/pixman_upscale.rs`).

These are shared by every floating window with the same physical radius,
so memory is a few hundred KiB at most, independent of window count.
Element order: under the floating window, over the strip, like the
floating ring (`render/elements.rs:76-78`). The opaque region of each
element is empty; the window keeps its own opaque region, so nothing below
the window body is composited.

**Damage.** Shadow elements move with the window and get damage like the
ring. They are rebuilt only on look reload or scale change.

**Benchmark.** `render_frame_cost` (`headless/bench.rs:229`) with 1 and 4
floating windows, shadow on and off, at 1× and 2×, pixman. Gate: a floating
window with a deep shadow adds under 0.3 ms per frame at 1080p (the shell
apps' deep shadow measured 230 µs p5, `dev/benches/shell-depth`).

**Risks.** Stretched edge strips sampled with bilinear filtering bleed at
the strip ends: clamp to edge (the fork's `Repeat::Pad` fix exists for this
class of bug, `CLAUDE.md` Smithay note). Client-side shadows (GTK) double
up: skip the compositor shadow when the window is CSD, the same rule that
gives CSD windows the corner backdrop (`decorations.rs:34-63`).

### 3.6 `hover-transitions` with `reduced-motion`

**State.** In scootui, a `Fade` of a color between two state colors, built on
`Settle` (`motion.rs:148-183`): `{ from: Color, to: Color, start: Instant }`,
`Copy`, no allocation. An app keeps at most two live per surface: the
element being left and the element being entered. Hover enter 120 ms
ease-out, leave 90 ms (exits shorter, research A §1); a press is instant.

**Hook.** scootbar's per-module revision already decides what to repaint
(`render.rs:5-23`): a module with a live fade bumps its revision each frame
until the fade settles, so only its span is redrawn and the compositor is
told only that span. The frame callback drives it; no timer. The same
helper serves the launcher rows and notification buttons.

**Reduced motion.** One flag in scoot-rt next to the easing curves
(`crates/scoot-rt/src/easing.rs`): when set, every spatial animation
(compositor slides, workspace slide, popup and card entrances, launcher
scale) resolves to `None`, and color/opacity fades are capped at 150 ms. It
comes from `[animation] reduce` in the compositor config and from the look
fragment for the shell apps, and `scoot look auto --follow-portal` can set
it from the desktop setting.

**Benchmark.** Bar: wakeups per minute idle must stay 2 with a clock and 0
without (the `lightest` ratchet); a hover costs at most ~8 span repaints.
`dev/benches/shell-motion` for the shell apps.

**Risks.** A hover fade still running when the module's content changes:
the content change repaints with the fade's current color, so both compose.
A pointer moving fast across many modules: the two-slot limit drops the
oldest fade to its end color, never queues.

## 4. Agent-drivability gaps

The Vercel UI SDK gives an agent `snapshot()` (an element list with role,
label, value, actions and a ref), `query()` and `act()`. Rune makes the
agent's tree the same as the accessibility tree. Here is what scoot offers
today and what is missing for an agent to drive and inspect the real
desktop the same way.

**What exists.**

- Compositor IPC (`crates/scoot-ipc/src/request.rs`): `windows` with id,
  app id, title, icon, output, workspace, rect, visible, focused,
  fullscreen, maximized, floating (`crates/scoot-ipc/src/response.rs:107-238`);
  `action`, pointer and key injection, `type`, `wait-idle`, whole-output
  `screenshot` (`request.rs:88-93`), `subscribe`, `look-apply` with a
  timed `for_ms` (`request.rs:322-326`) and `looks`.
- scootbar: `query` (every module's text, class, icon, tooltip, value),
  `layout` (bar and module rects in global logical px, as last drawn) and
  `invoke` (the same action a click runs) (`crates/scootbar/src/daemon/agent.rs:1-25`).
  This is the closest thing to a snapshot/query/act already in the tree.
- scootnotify: `list` and `invoke` by id (`crates/scootnotify/src/control/protocol.rs:1-20`),
  without card rects.
- scootlaunch: headless `--list`, `--query`, `--run-id` (`crates/scootlaunch/src/agent.rs:1-14`);
  the open panel's socket only accepts `close` (`crates/scootlaunch/src/socket.rs:1-5`).
- Looks: `scoot look show --json`, `export`, `save`, `preview`, `apply --for`
  (`crates/scootctl/src/look/mod.rs:171-183`).

**What is missing.**

| id | Gap | Design | Serves |
|---|---|---|---|
| `ui-tree` | No shared element schema. Each app answers in its own shape, and only the bar gives rects | A `scootui::agent::Node { id, role, label, value, states, rect, actions }` written into a bounded, reused reply buffer (the bar's `MAX_REPLY` pattern, `agent.rs:48`). Roles from a fixed set (`button`, `slider`, `list`, `listitem`, `textbox`, `menu`, `menuitem`, `status`, `alert`). Each app's control socket answers `tree` and `act {ref, action, args}` | computer use |
| `launcher-live-query` | An agent cannot read the open launcher's rows, selection or query | Extend the panel socket with `tree` (rows, selection, query text, rects) and `act` (set query, select, run) | computer use |
| `notify-rects` | `list` has no geometry | Add each card's and button's rect to `list` through `ui-tree` | computer use |
| `layer-surfaces-ipc` | `windows` lists toplevels only; the bar, launcher, notifications and lock are invisible to `scoot msg` | A `layers` request: namespace, layer, output, rect, keyboard interactivity, client pid. With it a client tool can map a `tree` from an app onto the screen without trusting the app's own coordinates | computer use |
| `desktop-tree` | No single snapshot of the desktop | Aggregate client-side in `scootctl` (`scoot msg tree`): compositor windows and layers plus each running app's `tree`, joined by namespace. The compositor never parses app protocols, and `scoot-core` stays out of it | computer use |
| `screenshot-region` | `screenshot` captures a whole output only (`request.rs:88-93`) | Optional `rect` (logical px) and `window` id; crop from the framebuffer view the capture path already reads (`render.rs:654-670`), no extra render | computer use |
| `force-state` | Goldens cannot show hover or pressed without moving the pointer | A `state` override per element through `act` (Rune's `.state(Hover)`), honored until the next real input | both |
| `look-inline` | A look must exist as a directory to be applied | `look-apply` taking an inline token table (validated by the same `scoot-look` path, never written to the catalog unless `save` is called), so a design-lab agent can try a generated look and screenshot it | both |
| `atspi-bridge` | No accessibility tree for screen readers | Later: map `ui-tree` onto AT-SPI through `scoot-dbus`. The tree comes first and serves both | daily-drive |

Input targeting already has a research entry:
[`targeted-input-injection`](../../docs/backlog/ipc/targeted-input-injection.md).
Look swaps over IPC are covered by the live-looks epic
([`live-looks`](../../docs/backlog/core/live-looks.md)); `look-inline` is a
follow-up to it, not a duplicate.

## 5. Recommended order

Cheap, high-visibility items first; anything that touches the compositor's
render path after the shell-app items that prove the same technique.

| # | id(s) | Serves | Why here |
|---|---|---|---|
| 1 | `tabular-nums` | daily-drive | Free, visible every minute, and removes a relayout redraw |
| 2 | `state-alpha-ladder`, `alpha-strokes`, `inner-highlight` | daily-drive | Free or perimeter-only; unlocks the Graphite/Monolith/Mint looks |
| 3 | `three-seed-looks`, `surface-levels`, `focus-ring-a11y` | daily-drive (and computer use: the lab's look generator) | Resolve-time only; builds on 2 |
| 4 | `ui-tree`, `layer-surfaces-ipc`, `screenshot-region` | computer use | The bar's agent interface is the model; small, mostly new requests |
| 5 | `aa-window-corners` | daily-drive | The most visible tell of a cheap compositor; measured by an existing bench |
| 6 | `wallpaper-preblur` | daily-drive | The glass look, and it makes the translucent bar cheaper |
| 7 | `reduced-motion`, `hover-transitions`, `exit-motion` (popups) | daily-drive | Small damage, frame-callback driven |
| 8 | `text-kerning`, `font-weights`, `subpixel-pen` | daily-drive | Needs a size measurement first; gate on the 250 KiB `.text` budget |
| 9 | `custom-shadow`, `window-shadows` | daily-drive | Shell apps first (already have shadows), then floating windows |
| 10 | `desktop-tree`, `launcher-live-query`, `notify-rects`, `force-state`, `look-inline` | computer use | Builds on 4 |
| 11 | `per-corner-radius`, `concentric-radii`, `gradient-n-stop`, `gradient-dither`, `focus-ring-gradient`, `bar-pill-radius`, `procedural-wallpaper`, `modal-scrim` | daily-drive | Per-look needs; take as a look asks for them |
| 12 | `font-fallbacks`, `icon-strokes`, `widget-kit`, `high-contrast`, `exit-motion` (windows), `atspi-bridge` | daily-drive | Larger or less visible |

Items 1–3 and 7 change no compositor code. Items 5, 6 and 9 each need a
before/after run of the named benchmark on pixman at 1× and 2×, and a
nested-mode run, since nested repaints every frame.
