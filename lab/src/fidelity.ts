// The fidelity gate. Every visual effect the lab can draw is either
// `native` (scootui or the compositor draws it today, per the inventory's
// §4.10 "explicitly NOT supported" list) or `gap:<id>` (needs new scootui or
// compositor work). In "scoot-native only" mode the scene draws native
// effects alone, so what you see is what ships; "aspirational" mode draws
// gap effects too and badges them.
//
// CPU cost ratings come from research-b §6 (software rasterizer, pixman or
// scootui, damage-limited, 1080p-4K): free < cheap < moderate < expensive.

export type CpuCost = "free" | "cheap" | "moderate" | "expensive"

export interface GapEffect {
  id: string
  title: string
  /** What scoot would need, and why it is not native today. */
  description: string
  cost: CpuCost
  /** How scoot could get it cheaply (from research-b), when there is a way. */
  cheaperPath?: string
  /** Which lab token(s) switch it on. */
  tokens: string[]
  /** Surfaces it shows on. */
  surfaces: Surface[]
  /** Whether the lab draws it (false: the token model expresses it only). */
  rendered: boolean
}

export type Surface =
  | "wallpaper"
  | "windows"
  | "bar"
  | "popups"
  | "launcher"
  | "notifications"
  | "osd"
  | "lock"
  | "greeter"

export const GAPS = [
  {
    id: "backdrop-blur",
    title: "Frosted glass (live, and on the bar and launcher)",
    description:
      "Blur what is live behind the bar, the launcher and the bar's popups. Native frosting is the notification cards and center over the baked, blurred wallpaper (effects.backdrop = \"frosted\"); nothing blurs live content. The launcher's panel and the bar's popups are still flat alpha; the look picker (scootlaunch --looks) is already frosted, from scootbg's blurred lock picture rather than the new scootbg-NAME.backdrop copy.",
    cost: "expensive",
    cheaperPath:
      "The launcher and the bar's popups adopt scootui::frost as the cards did (the same baked wallpaper, a few lines each); live blur of windows stays out on the CPU tier.",
    tokens: ["lab.glass", "lab.glass-blur"],
    surfaces: ["bar", "launcher", "popups"],
    rendered: true,
  },
  {
    id: "wallpaper-preblur",
    title: "Baked glass under the bar",
    description:
      "The bar shows a blurred copy of the wallpaper behind its fill. Exact for a layer-shell bar with an exclusive zone, which only ever covers wallpaper (polish-gaps §3.1). scootbg already blurs each output for the lock screen; this is a higher-resolution second product.",
    cost: "cheap",
    cheaperPath:
      "Baked once per wallpaper set on scootbg's worker (~5-15 ms), mmapped by the bar and painted opaque under its fill: the bar commits Xrgb8888 again, so per frame it costs less than today's flat translucency.",
    tokens: ["lab.glass"],
    surfaces: ["bar"],
    rendered: true,
  },
  {
    id: "continuous-corners",
    title: "Continuous (squircle) corners",
    description:
      "Corners whose curvature eases in, as macOS and iOS draw them, instead of circular arcs. Every scootui rounded fill (bar, launcher, notifications, popups, and the greeter's card and column panels, which scootgreet will draw with scootui) uses circles. Windows differ only in who chooses the curve: the compositor already cuts window corners and their ring on either curve (rounded/mask.rs), from the user's own [appearance] corner_profile = \"continuous\", but a look cannot set it (it is not on scoot-look's look allowlist), so a look with continuous corners still gets circular windows.",
    cost: "cheap",
    cheaperPath:
      "A superellipse profile in the same per-radius coverage tables scootui already builds, as the compositor's window corners already do: zero per frame, same table cost. Windows need only appearance.corner_profile on scoot-look's look allowlist.",
    tokens: ["lab.corners"],
    surfaces: ["windows", "bar", "launcher", "notifications", "popups", "greeter"],
    rendered: true,
  },
  {
    id: "concentric-radii",
    title: "Concentric radii",
    description:
      "Nested shapes take the outer radius minus the inset (launcher field and rows, notification icons), so curves run parallel. scootlaunch uses min(radius, row/2) for its highlight.",
    cost: "free",
    cheaperPath: "region::inner_radius(outer, inset) = outer.saturating_sub(inset) at each nested shape.",
    tokens: ["lab.concentric"],
    surfaces: ["launcher", "notifications"],
    rendered: true,
  },
  {
    id: "notify-header-card",
    title: "Notification card extras",
    description:
      "The Wash card is native (2026-11-29): the tile and its halo, the wash, the 600 title, the 44 px image, the lit edge, the contact shadow, the meta line and the hover lift with its close button. On a touch-capable seat the close box is drawn on every card without hover; the lab models no touch input, so it shows the hover state only. Left: color emoji (gap:color-emoji); the image, a CSS gradient placeholder in the lab and the decoded picture natively; the card motions, which are native but not mocked in the lab (a new card grows out of the bar's bell where the bar reports it on the stack's output and edge, else it enters by its look style; a dismissed card slides to the edge; an expired one shrinks and fades back toward the bell, under its position at the stack's edge, else it glides up); and the bell's flashes, native but not mocked: the badge takes the arriving app's color for 2 s on an arrival, and again when a card lands in the bell (the badge keeps the count while the card flies). The token is kept for old lab files; it changes nothing now.",
    cost: "cheap",
    cheaperPath:
      "The image is one decode per notification and a rounded blit by corner coverage (Corners::coverage_at, blend_premultiplied), about 2k pixels a paint. The lit edge is one row per card. The second shadow layer roughly doubles the shadow's paint (measured 230 µs per stack paint for deep).",
    tokens: ["lab.notify-card"],
    surfaces: ["notifications"],
    rendered: true,
  },
  {
    id: "color-emoji",
    title: "Color emoji",
    description:
      "Emoji drawn in color in notification text (Hokum shows them). scootui rasterizes outlines with ab_glyph: no COLR/CBDT path and no emoji font in the chain.",
    cost: "moderate",
    cheaperPath:
      "Rasterize at notify time only (never per frame) through a COLRv0 layer walk or a CBDT bitmap lookup, cached in the glyph cache; the cost is code size (an emoji font mapping) more than CPU.",
    tokens: ["lab.color-emoji"],
    surfaces: ["notifications"],
    rendered: true,
  },
  {
    id: "wallpaper-parallax",
    title: "Wallpaper parallax (scoot signature)",
    description:
      "The wallpaper slides at a fraction (about 0.15x) of the column scroll, so the strip feels like it moves over a world. The compositor draws scootbg's buffer fixed.",
    cost: "cheap",
    cheaperPath:
      "An integer-offset blit of a wallpaper rendered a little wider than the output (no scaling, no filtering), only while the strip scrolls, which already repaints the output.",
    tokens: ["lab.parallax"],
    surfaces: ["wallpaper"],
    rendered: true,
  },
  {
    id: "notify-origin",
    title: "Source-aware notifications (scoot signature)",
    description:
      "A tiny strip glyph in the card header marks which column the sender's window is in; clicking the card scrolls the strip there. scootnotify does not know window placement.",
    cost: "free",
    cheaperPath:
      "Match the sender (app id or pid) to a window over scoot's IPC once per notification; the glyph is three to six rects; the click is an existing focus-window IPC call.",
    tokens: ["lab.notify-origin"],
    surfaces: ["notifications"],
    rendered: true,
  },
  {
    id: "agent-presence",
    title: "Agent presence (scoot signature)",
    description:
      "While an AI agent drives the desktop over scoot's IPC: a second cursor and a ring in the agent color on the window it acts on, and a bar chip saying what it is doing. Nothing marks agent input today.",
    cost: "cheap",
    cheaperPath:
      "The agent cursor is one more small cursor element; the agent ring reuses the focus-ring strips in another color; the chip is a bar module fed by the IPC session. All appear only while an agent session is live.",
    tokens: ["lab.agent-color"],
    surfaces: ["windows", "bar"],
    rendered: true,
  },
  {
    id: "spotlight-launcher",
    title: "Spotlight-style launcher",
    description:
      "The launcher in the upper third of the output with a large search field (1.4x the row text, a search glyph), rows below. scootlaunch centers the panel and draws the field like a row.",
    cost: "free",
    cheaperPath: "Layout constants in scootlaunch (field height and font size, panel top): no new drawing.",
    tokens: ["lab.launcher-style"],
    surfaces: ["launcher"],
    rendered: true,
  },
  {
    id: "hairline",
    title: "Alpha hairlines",
    description:
      "A 1 px border in foreground at a low alpha (Linear 8%, Cursor 10%). scootui colors are opaque #rrggbb; popup frames are a solid `dim` line.",
    cost: "cheap",
    cheaperPath: "Blend only the perimeter pixels; precompute the mixed color once per surface.",
    tokens: ["lab.hairline"],
    surfaces: ["bar", "popups", "launcher", "notifications"],
    rendered: true,
  },
  {
    id: "top-highlight",
    title: "Top-edge highlight",
    description:
      "A 1 px inner row of white at 6-22% along the top edge of floating surfaces (Tahoe specular edge, Linear stack-low). Needs an inner-edge paint primitive.",
    cost: "cheap",
    cheaperPath: "One row per surface through the existing gradient code, faded at the corners.",
    tokens: ["lab.highlight"],
    surfaces: ["bar", "launcher", "notifications", "popups"],
    rendered: true,
  },
  {
    id: "surface-levels",
    title: "Surface ladder",
    description:
      "Two or three surface steps (bar, cards, launcher, inputs) a few L* apart. The look schema has one `surface` role.",
    cost: "free",
    cheaperPath: "Opaque fills; a schema change in scoot-look and the shell fragments only.",
    tokens: ["lab.surface-2", "lab.surface-3"],
    surfaces: ["launcher", "notifications", "popups"],
    rendered: true,
  },
  {
    id: "alpha-states",
    title: "Alpha state ladder",
    description:
      "Hover, selected and pressed as foreground at an alpha (Omarchy 0.04/0.08/0.18) instead of the accent fill. Config colors carry no alpha.",
    cost: "free",
    cheaperPath: "One blend per state rect; resolve the blended color once at load.",
    tokens: ["lab.state-alpha"],
    surfaces: ["launcher", "popups"],
    rendered: true,
  },
  {
    id: "gradient-ring",
    title: "Gradient focus ring",
    description:
      "A two-color angled gradient on the focused window's ring (Omarchy 33ccff→00ff99 at 45°). Rings are one solid color.",
    cost: "cheap",
    cheaperPath: "Per-pixel lerp on the ring strips only; static, redrawn on focus change.",
    tokens: ["lab.ring-gradient"],
    surfaces: ["windows"],
    rendered: true,
  },
  {
    id: "letter-spacing",
    title: "Tracking",
    description:
      "Negative or positive letter-spacing on shell text. Only the notifier title has `title.spacing`.",
    cost: "free",
    cheaperPath: "A fixed advance delta at layout (draw_tracked already exists).",
    tokens: ["lab.tracking"],
    surfaces: ["bar", "launcher", "notifications"],
    rendered: true,
  },
  {
    id: "tabular-nums",
    title: "Tabular figures",
    description: "Fixed-width digits so the clock and percentages don't jitter. No OpenType features in scootui.",
    cost: "free",
    cheaperPath: "Manual tabular digits: advance every digit by the widest digit and centre it.",
    tokens: ["lab.tabular-nums"],
    surfaces: ["bar"],
    rendered: true,
  },
  {
    id: "display-font",
    title: "Second display face",
    description:
      "A different family for the bar clock or the launcher heading (EB Garamond, Fraunces). The bar has one font chain.",
    cost: "free",
    cheaperPath: "Another cached face per module; the glyph cache already bounds memory.",
    tokens: ["lab.display-font"],
    surfaces: ["bar"],
    rendered: true,
  },
  {
    id: "bar-vertical",
    title: "Vertical rail",
    description: "A bar on the left or right edge. scootbar anchors top or bottom only.",
    cost: "free",
    tokens: ["lab.bar-edge"],
    surfaces: ["bar"],
    rendered: false,
  },
  {
    id: "grain",
    title: "Film grain",
    description: "A faint noise overlay to hide gradient banding. No noise primitive.",
    cost: "cheap",
    cheaperPath: "Bake it into the wallpaper (scootbg) or tile a pre-generated 64x64 texture.",
    tokens: ["lab.grain"],
    surfaces: ["wallpaper"],
    rendered: true,
  },
  {
    id: "procedural-wallpaper",
    title: "Procedural wallpaper",
    description:
      "The wallpaper drawn from a scene spec (lab.wallpaper-scene: layers of primitives colored by palette roles, so it re-themes with the look) or a gradient (lab.wallpaper-gradient). scootbg draws a color or an image today, so natively the spec ships as its rasterized WebP. The shader, terrain3d and scene3d layers are bake-only: the lab draws them with WebGL2 (three.js) into the WebP, and nothing native can draw them (no scene renderer, and no GPU dependency in scootbg). The filter layers (duotone, pixelate, outline) and the flat and line-art layers (fill, emblem, linework) are plain SVG, so they bake into the same WebP; natively they need the same scene renderer, plus feDisplacementMap, feMorphology and feComponentTransfer equivalents.",
    cost: "free",
    cheaperPath:
      "scootbg would rasterize the spec once at wallpaper-set time, on its worker: the flagship scenes are 1-190 KiB of SVG and take 0.3-0.6 s at 1080p and 1-2 s at 4K in Chromium's rasterizer (a tiny-skia or resvg path is the same order), then free per frame. Its real costs are a vector rasterizer in scootbg and blur/turbulence filters, which the spec bounds with a raster budget (8 full-canvas filter passes, a water mirror doubling everything before it). The shader, terrain3d and scene3d layers would need CPU ports of their programs (rain included), heightfield and lit 3D still (a software rasterizer with a shadow pass), of terrain3d's shapes (dunes, mesas, snowfield: their height functions and the strata and snow shading), and of its golden and blue hours (the shadow bake and the lit shading) (https://linear.app/yackey-labs/issue/YAC-429). The filter layers are per-pixel passes over the canvas once (pixelate's sampling and dither, outline's two morphology passes), the same order as a blur.",
    tokens: ["lab.wallpaper-scene", "lab.wallpaper-gradient"],
    surfaces: ["wallpaper"],
    rendered: true,
  },
  {
    id: "window-glass",
    title: "Baked glass under translucent windows",
    description:
      "Translucent terminals and app panels show a blurred copy of the wallpaper instead of the sharp one. Exact for tiled windows, which never overlap and only ever cover wallpaper; a floating window over another falls back to plain alpha. Natively foot's alpha already blends over the sharp wallpaper.",
    cost: "cheap",
    cheaperPath:
      "The same pre-blurred product as wallpaper-preblur (blurred once per wallpaper set on scootbg's worker), composited under each translucent tiled window instead of the sharp wallpaper: the per-frame blend is the one foot's alpha already pays, so it costs nothing extra per frame.",
    tokens: ["lab.window-glass", "lab.window-glass-alpha", "lab.glass-blur"],
    surfaces: ["windows"],
    rendered: true,
  },
  {
    id: "launcher-scrim",
    title: "Scrim behind the launcher",
    description: "Dim the desktop behind an open launcher (Omarchy bg@0.5). scootlaunch is a bare panel.",
    cost: "moderate",
    cheaperPath: "One full-output OVER at open (1-2 ms at 1080p in pixman), static after that.",
    tokens: ["lab.scrim"],
    surfaces: ["launcher"],
    rendered: true,
  },
  {
    id: "launcher-hints",
    title: "Launcher hint footer",
    description:
      "A footer bar with key hints and per-row shortcut chips (Raycast, Linear Cmd-K). Rows are icon + name only.",
    cost: "free",
    tokens: ["lab.launcher-hints"],
    surfaces: ["launcher"],
    rendered: true,
  },
  {
    id: "focus-dim",
    title: "Dim unfocused windows",
    description: "Lower the brightness of unfocused windows. The compositor draws client buffers unmodified.",
    cost: "moderate",
    cheaperPath: "A solid OVER rect per unfocused window, redrawn only on focus change.",
    tokens: ["lab.unfocused-dim"],
    surfaces: ["windows"],
    rendered: true,
  },
  {
    id: "lock-subject-side",
    title: "A photo leaves the lock text on the left",
    description:
      "scootlock's editorial column sits in the third opposite the wallpaper's subject (https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234, \"Where the subject is\"): the look's own [apps.scootlock] text-side, else the composition of the scene beside the worn wallpaper image, else the left. Native resolves that at render time (scoot look apply, scoot_look::scene::text_side) into greet.toml's text-side, so a photo set over the look with scootbg set keeps the look's side; the spec (and the lab with this gap on) gives a photo, whose subject is unknown, the left. Natively there is also one side for every output, the look's, where the spec lets an output with its own wallpaper take its own.",
    cost: "cheap",
    cheaperPath: "scootbg already knows each output's source: one more column in its lockscreen index (the look's own picture or not) for scootlock to read.",
    tokens: [],
    surfaces: ["lock"],
    rendered: true,
  },
  {
    id: "lock-directions",
    title: "Card and column lock directions",
    description:
      "The two directions kept for comparison beside editorial and hero: card (direction A, the user stack on a frosted panel) and column (the lock as one column of the strip). scootlock draws editorial and hero only; natively the lab draws either as editorial.",
    cost: "cheap",
    cheaperPath: "The panel is scootui's rounded fill at the frosted tint over the same baked backdrop; only layout.rs grows.",
    tokens: [],
    surfaces: ["lock"],
    rendered: true,
  },
  {
    id: "hover-transition",
    title: "Hover and press transitions",
    description:
      "Tweened color changes on hover. scootui swaps colors instantly; only surface entrances and the launcher highlight animate.",
    cost: "cheap",
    tokens: ["lab.transitions"],
    surfaces: ["bar", "launcher", "popups"],
    rendered: true,
  },
  {
    id: "transition-from-pointer",
    title: "Grow and bloom from the pointer",
    description:
      "A lab-only mock (lab.transition with an origin in px): a grow or bloom that opens where the pointer rests, so a look picked from the bar's menu opens from the menu. scootbg's grow and bloom take a fixed `position` (fractions of the output); it does not know where the pointer is, so scoot would have to resolve `position = \"pointer\"` when it hands the change over.",
    cost: "cheap",
    cheaperPath: "scoot reads its own pointer once per change and sends it as the position: no per-frame cost.",
    tokens: [],
    surfaces: ["wallpaper"],
    rendered: true,
  },
  {
    id: "greeter",
    title: "Login greeter (scootgreet, lab-only)",
    description:
      "The whole login screen is lab-only: crates/scootgreet has no UI yet (https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a; the greetd client is a separate ticket), so the greeter surface draws in both fidelity modes and nothing of it ships. Its widgets are the auth kit's (src/scene/auth/), the components the lock screen draws: the clock and date, the password field with its message row (also as the visible \"Username\" prompt), the user picker (its menu in the column directions, its avatar row in the centered ones; Other… last), the session chip and the power row with its inline confirm. What each still lacks natively is its own entry (gap:auth-password-field, gap:auth-focus-ring, gap:auth-button-tweens, gap:auth-avatar, gap:auth-picker-motion, gap:auth-power-actions, gap:auth-backdrop, gap:auth-access-settings); this entry names the screen around them. Native effects it needs, with their cost: (1) the backdrop: the look's wallpaper decoded and scaled once per output size (zune-jpeg or the WebP path scootbg has), then the kit's scrim (gap:auth-backdrop: the background at SCRIM_DARK on dark looks and SCRIM_LIGHT on light ones, src/tokens/auth.ts, a horizontal gradient in the editorial direction, flat in the others) and the accent glow (one radial bloom, the kit's: 51/255 dark, 28/255 light, 1.3 times the clock's width) baked into the same persistent buffer: one pass at map time, zero per frame; (2) the scrim solver: raise the text side's alpha in 13/255 steps until foreground reaches 4.5:1 at the worst sample under the text column (cap 204/255, then high contrast's 217/255), once at bake time, the wallpaper-contrast idea run once; (3) frosted panels for the card and column alternates: scootbg's FROSTED blur (30 px, tint 204) of the same image, baked once; the editorial default draws no panel; (4) the clock and the lockout countdown: the kit's clock (scootui's ClockPainter: weight 300 dark / 400 light, tabular digits, the colon's two dots at 70 % placed by hand) drawn in scootui's display face (font::Spec::display: the variable Inter's opsz axis at its maximum, or a collection's Inter Display faces), glyphs rasterized once into an atlas per (face, px), and one CLOCK_REALTIME timerfd with TFD_TIMER_CANCEL_ON_SET at each minute boundary: the only idle wakeup. The lockout is the greeter's own: scootgreet applies a uniform backoff after every auth_error whatever the cause (a wrong password, an unknown user, pam_faillock), on top of PAM, and owns the countdown (an orchestrator decision that supersedes https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a's \"Lockout and rate limits are PAM's job\" in its Security model, and, for a typed username, the verbatim pam_faillock lockout text in https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf §1.5 and §4; the scootgreet crate PR updates the design doc). Uniform means its text never tells whether an account exists. While a lockout is active its countdown wakes once a second when a minute or less is left, and above that at whole minutes measured back from the moment the lockout ends, on its own monotonic timer, not on the clock's minute tick (greet.ts lockoutWakeMs; the text changes exactly at those wakes, pinned by a test). A lockout is not idle: at rest the only wake is still the clock's minute. With 0 s left the lockout is over: the field is live again and the row says \"You can try again now.\" until the next key (the kit's lockoutText, as on the lock screen), never \"Try again in 0 seconds\". Enumeration risk: with a typed username, pam_faillock's own \"too many attempts\" / \"account locked\" text would confirm the account exists, so native shows the greeter's uniform lockout text there in place of faillock's wording. A name is typed when it was typed (no list, or Other… from one), never judged by the list's size; the lab's lockout line is always the greeter's own countdown; (5) the finished steps of a multi-prompt conversation (a checked \"Password\" row before an OTP prompt) as quiet rows above the field, lab-only; (6) the user picker's identity is the raw login (Other… is OTHER_USER, \"\\0other\", which no login can be), the shown name only its bounded display; (7) untrusted text: PAM messages, GECOS full and login names and session names go through the kit's one sanitizer (scene/auth/text.ts boundText, the twin of scootui::bound_text: control, bidi and invisible characters removed, cut at a character boundary with \"…\"); the one exception is the user picker's login line, which strips nothing and draws each such character as a visible ‹U+XXXX› (revealText, the twin of scootui::bound_text::reveal_into, cut after escaping with \"…\"), messages at BOUNDS.greeterMessage (512 bytes), names at BOUNDS.name (128 bytes), and at most GREET_MAX_MESSAGES (4) PAM messages show, the newest, each a MessageLine under the field (https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a's client bounds); no markup is interpreted; (8) everything else is static between keystrokes: damage only, no animation at rest; (9) keyboard focus: the user picker, the session chip and each power button draw the kit's focus ring (2 px of accent 2 px outside, the control's fill in the gap, a 1 px background halo) only when a key moves focus there (the pointer draws none), and the field draws its own ring and bloom. scootgreet is keyboard-driven, so this is the design, not a lab aid. The lab's greeter fields are pictures lab.setGreeter drives (inert, as the lock mock's), so its focus walk reaches the pickers and the power row.",
    cost: "cheap",
    cheaperPath:
      "Everything wide is baked once per output size into one persistent backdrop buffer (wallpaper, scrim, glow, and for the panel alternates the blur); per keystroke only the field's rect repaints; at idle only the clock's rect, once a minute.",
    tokens: [],
    surfaces: ["greeter"],
    rendered: true,
  },
  // The auth kit (src/scene/auth/, the `authkit` surface): the lock
  // screen's and greeter's input components, lab-only until their native
  // scootui widgets land, one PR per group (
  // https://linear.app/yackey-labs/issue/YAC-538). Each native PR removes its entry. They
  // switch on with the surface, not a look token.
  {
    id: "auth-password-field",
    title: "Auth: secure password field",
    description:
      "scootui's FieldPainter draws the capsule, the rest and active fills, the hairline, the crisp ring (accent, urgent on a failure, dim while checking) with its halo, the contact shadow, circle dots with the overflow fade, the solid caret at the entry's caret, the spinner (stepped at 30 fps, static past 10 s), the shake, the lock, failure and ⇪ glyphs, the semibold layout chip, an echoed visible prompt, the prompt label above the field and the row under it (\"Caps Lock is on\" and the 4 s first-focus layout hint), with the tweens between states (the 200 ms reveal on the look's curve, the 150 ms return, the ring's fade and color, the placeholder's fade, the 90 ms dot scale-in, ⇪'s 120 ms fade-out, the disabled dim) on the caller's clock through FieldClock. Left: ⇪ gives way at once when another glyph takes the slot (the lab fades it out beside the new glyph for 120 ms); a row line wider than the field ends in an ellipsis (the lab wraps it onto a second line); a tween reversed mid-way runs its full length from where it was (CSS shortens it); an echo longer than 256 bytes shows its newest end natively (the lab cuts it to its start with an ellipsis); the placeholder and the row draw without the lab's -0.005 em and -0.003 em letter spacing; and the spinner's 3 px stroke (times the text scale, as the glyphs' strokes are in both) rounds to whole device pixels natively. Both, not a difference: an echo wider than the field keeps its newest end in view, so a caret moved into the start that scrolled out is not shown (neither scrolls to it).",
    cost: "cheap",
    cheaperPath:
      "FieldClock::observe returns each frame's damage from what changed: the end dot and the caret's two places for one key, the interior for a paste, Ctrl+U, a selection or an echo edit, the newest dots while they scale, the trailing slot for a spinner step or ⇪'s fade, the row or the label when only they change, and the field with its ring, shadow, lift, shake, label and row for a state change or a frame of the reveal. It wakes the caller only while something moves (the spinner's next step, the hint's end); nothing at idle. Each paint still redraws the whole field, ~0.25 ms at 1x and ~0.9 ms at 2x.",
    tokens: [],
    surfaces: ["lock", "greeter"],
    rendered: true,
  },
  {
    id: "auth-button-tweens",
    title: "Auth: button tweens, the hover tooltip and group opacity",
    description:
      "scootui's ButtonPainter and IconButtonPainter draw the text and icon buttons (every kind and state, busy's bounded spinner, the keyboard-focus label under an icon button) and FocusRing the two-tone ring. Still lab-only: the 80 ms fill fade between rest, hover and pressed and the icon glyph's 80 ms scale to 96 % (native switches at once); the icon button's hover tooltip (the browser's title; the keyboard-focus label is native); and group opacity: a disabled control is 45 % as one layer in the lab, per layer natively (its label is foreground mixed 45 % over its own fill, and a disabled icon button's contact shadow stays full). A busy button's spinner line is rounded to whole device pixels natively, where the lab keeps its fraction (3.75 px against 4 px at 1x with text scale 1.25).",
    cost: "free",
    cheaperPath: "A tween is a few repaints of the control's damage rect (ButtonPainter::damage) over 80 ms; nothing while idle.",
    tokens: [],
    surfaces: ["lock", "greeter"],
    rendered: true,
  },
  {
    id: "auth-focus-ring",
    title: "Auth: the password field's ring bloom",
    description:
      "The two-tone ring itself is native (scootui's FocusRing: 2 px of accent at a 2 px offset with the control's fill in the gap, a 1 px background halo at 60 %, 3 px under high contrast). Still lab-only: the password field's soft 6 px bloom of the ring's color at 35 % outside it (lab.ring-glow), and its fade in and out.",
    cost: "cheap",
    cheaperPath: "The bloom is a small blur of the ring cached per focus change and per scale.",
    tokens: [],
    surfaces: ["lock", "greeter"],
    rendered: true,
  },
  {
    id: "auth-avatar",
    title: "Auth: the avatar's edges",
    description:
      "The avatar is native on the lock screen: scootlock reads the user's AccountsService picture (/var/lib/AccountsService/icons/LOGIN, once, after asking for the lock) and draws it with scootui's AvatarPainter, a circle-cropped picture (scaled and masked once per size by AvatarPicture), else the initials tile in the login's own color (scoot_look::avatar_color: the name hash over ten curated OKLCH hues, none in the yellow-olive band, its lightness searched so the look's background reads 4.5:1 on it), with the contact shadow and hairline. Left: initials take each word's first grapheme by a small rule set (marks, ZWJ sequences, flags, variation selectors, skin tones and tags stay together), not the full UAX #29 segmentation the browser's Intl.Segmenter does; natively the picture is read as PNG or JPEG only (the lab's <img> takes any format the browser does), a JPEG's EXIF orientation is not applied (the browser applies it), and a file over 4 MiB, 4 megapixels (2048 by 2048) or 8192 px a side draws the tile; with no font at all, native draws the tile without initials and without the picture; past 4x scale (scootlock scales to 8x, scootui's avatar painter to 4x) the circle still fills its box, but its contact shadow, hairline and picture detail stay at 4x (a hairline of half a logical px, a 1 px shadow offset, the picture upscaled from a 256 px source). The greeter draws the same avatar wherever its user picker lists users, in every direction: the menu's row and rows (scootui's UserPickerPainter paints them with AvatarPainter) in the editorial and column directions, the avatar row in the hero and card ones; with a typed name (the default) it draws none, so the greeter's badge names this gap only while a list shows.",
    cost: "free",
    cheaperPath: "The picture is decoded once at start-up, then scaled and masked once per size; the tile is one fill and two cached glyphs.",
    tokens: [],
    surfaces: ["lock", "greeter"],
    rendered: true,
  },
  {
    id: "auth-picker-motion",
    title: "Auth: the pickers' motion and the avatar row",
    description:
      "scootui's UserPicker and SessionPicker hold the state (typed or menu, the chosen user, type-ahead, Other… last, the session cycle and its popup, one popup open at a time, routed by AuthChain) and UserPickerPainter and SessionPickerPainter draw them: the user row with its avatar, cut name (over the revealed login line when it looks like another user's, as its menu row; whole where it fits, else the cut line that keeps where it differs from the other flagged logins; a list whose rows would still draw the same line is held back, and the picker shows the typed name) and chevron, the frosted menu of five rows with its 24 px fade masks and check, the session chip (hidden for one session, \"No sessions installed\" for none) and its popup up or down. Still lab-only: a popup's 160 ms open with its 4 px rise and its 100 ms close fade, and the chevron's 160 ms turn (native shows the end state at once); the avatar-row alternative for five or fewer users (native draws the row and menu only); and the menu's own backdrop blur (native relies on the greeter's baked backdrop under it). Left: names draw without the lab's -0.01 em letter spacing; whether a login line fits whole, and so whether two lines draw alike and the list falls back to the typed name, is measured with the browser's text metrics in the lab and scootui's glyph advances natively (UserPicker::prepare_login_lines), so near the edge one can draw whole where the other draws the cut line, or list where the other falls back (the lines and the fallbacks at one em a character are pinned by tests/fixtures/user-rows.json); natively a line is fitted to the narrowest room it draws in at the output's scale, which at fractional scales is the chosen menu row's (each of its pads, avatar, gaps and check rounds to device pixels on its own, so it can be a pixel or two under the closed row's), where the lab's logical CSS pixels give both rows the same room; the typed name natively is the password field's echo under a \"Username\" label, where the lab draws its own input; at most 32 sessions are kept natively.",
    cost: "cheap",
    cheaperPath: "The open and close are a few repaints of the popup's damage rect (UserPickerPainter::menu_damage, SessionPickerPainter::popup_damage) over 160 ms; nothing while idle.",
    tokens: [],
    surfaces: ["greeter"],
    rendered: true,
  },
  {
    id: "auth-power-actions",
    title: "Auth: the power row's cross-fade and its refusal line",
    description:
      "The row and its inline confirm are native: scootui's PowerActions holds the state (Suspend at once; Restart and Shut down arm the confirm with Cancel focused, ignore the action for 400 ms, revert after 10 s with no input, close on Cancel, Escape, a Tab out or the action withdrawn, never act on their own, and leave focus on the button that opened it) and PowerPainter draws it (the three icon buttons 12 px apart from the corner, the lead slot before them, the capsule with the question, a bare Cancel and the danger action, the ring on the confirm's focused button). Still lab-only: the 150 ms cross-fade between the row and the confirm (native swaps at once); the refused-call line under the row (the greeter's logind call, greet-power, https://linear.app/yackey-labs/issue/YAC-506); and where a Tab past either end of the confirm lands: natively on the power button after or before the one that armed it (the chain's next stop, the row back in place), in the lab on the next control after or before the power group.",
    cost: "free",
    cheaperPath: "The swap is one damage rect (PowerPainter::damage); a cross-fade would be a few repaints of it over 150 ms.",
    tokens: [],
    surfaces: ["greeter"],
    rendered: true,
  },
  {
    id: "auth-backdrop",
    title: "Auth: scrim and glow baked into the backdrop",
    description:
      "Over scootbg's blurred picture: a background scrim strongest behind the text column (dark 140/255 to 64/255, light 77/255 to 26/255, held to 36 % across and falling linearly to 72 %) whose text-side alpha a solver raises in 13/255 steps until foreground reads 4.5:1 at the worst sample (cap 204/255, then high contrast's 217/255), and an accent bloom behind the clock (51/255 dark, 28/255 light, 1.3 times the clock's width, a soft shoulder then a long tail). High contrast: a flat 217/255 scrim, no glow. Native on the lock screen: scootlock bakes all of it once per output (crates/scootlock/src/bake.rs, the numbers in scootui::surface::auth). Still lab-only for the greeter, which has no native client yet.",
    cost: "cheap",
    cheaperPath: "One pass over the persistent backdrop buffer at bake time (per wallpaper and output), nothing per frame.",
    tokens: [],
    surfaces: ["greeter"],
    rendered: true,
  },
  {
    id: "auth-access-settings",
    title: "Auth: reduced motion, high contrast, text scale",
    description:
      "Reduced motion (the setting, prefers-reduced-motion, or the lab switch): opacity and color only within 120 ms, no lift, dot scale, shake or spinner. High contrast: 3 px rings, 30 % hairlines, no glow, dim as foreground. Text scale 1.0 to 2.0 multiplies every size and falls back to the centered layout past 1.5. Native scootui's password field, message line, clock, buttons, icon buttons and ring take all three as inputs (reduced_motion, high_contrast, and the text scale folded into their scale). Still lab-only: where the settings come from (scootui reads no reduced-motion, high-contrast or text-scale setting; polish-gaps reduced-motion), the 120 ms opacity fades reduced motion keeps on the buttons and icon buttons (native switches them at once; the password field's FieldClock and the MessageLine keep their fades within 120 ms), and the centered-layout fallback past 1.5 (the screens' layout is lab-only).",
    cost: "free",
    tokens: [],
    surfaces: ["lock", "greeter"],
    rendered: true,
  },
] as const satisfies readonly GapEffect[]

export type GapId = (typeof GAPS)[number]["id"]
export type EffectTag = "native" | `gap:${GapId}`

/** The gap list widened to the interface, for iteration. */
export const GAP_LIST: readonly GapEffect[] = GAPS

export const GAP_BY_ID: ReadonlyMap<string, GapEffect> = new Map(GAPS.map((g) => [g.id, g]))

/** Is `id` a known gap? */
export function isGapId(id: string): id is GapId {
  return GAP_BY_ID.has(id)
}

/**
 * What scootui and the compositor draw natively today, as the lab renders
 * it. Kept as data so the fidelity panel can list both sides.
 */
export const NATIVE_EFFECTS = [
  "Solid fills, flat alpha (bar opacity, popup/card/launcher opacity, terminal alpha)",
  "Rounded rects with anti-aliased corners (bar, popups, launcher, cards)",
  "Focus ring outside the window, solid, snaps on focus change; the focused ring's OKLCH hue turns shape.ring-tint of the way toward its window's app hue at the accent's lightness and chroma, a #rrggbbaa accent keeping its alpha (focus_tint.rs tint_toward_app, scoot-look rotate_toward_hue; the lab's tintedRing and rotateTowardHue; tests/fixtures/ring-tint-sweep.json pins the two byte for byte)",
  "Calm focus ring and faint window edge: render_scoot writes the focused ring as focus at shape.ring-chroma of its OKLCH chroma (scoot-look scale_chroma, twin scaleChroma; tests/fixtures/ring-chroma-sweep.json pins the two) and the inactive ring as foreground at shape.ring-edge's alpha, #rrggbbaa, composited over the wallpaper in the gap (tests/parity.test.ts compares the lab's ring colors with scoot-look build for every shipped look)",
  "One gap (scootui surface.rs GAP, scoot [layout] gap): between windows, around them, under the bar, the bar's inset (bar.margin = \"gap\") and the notification stack's (an unset margin_px), so cards line up with the windows' top and right edges",
  "Lit focus ring (shape.ring-glow, focus_ring_glow): a soft bloom of the focused ring's color around its window, the rounded rect grown 1 px and blurred 12 px at 0.55 x the strength (a #rrggbbaa ring at its alpha's share of that, none at alpha 00: the premultiplied ring pixel scaled), under every window so it shows only in the gaps (decorations/glow.rs: nine tiles built once per corner, color, strength and scale)",
  "Rounded window corners, anti-aliased under a painted ring: blended toward the focused ring (rounded/fringe.rs) and toward the unfocused edge over what lies behind the window (rounded/blend.rs); a window with no ring (width 0, or a ring color with alpha 00) keeps the 1 px pixel-center staircase (rounded.rs, the lab's windowCorners)",
  "Vertical 2-stop gradient fill (effects.fill = gradient, ±26/20 shift)",
  "Shadow presets soft / deep / glow per surface, windows included (effects.shadow, scoot's window_shadow, decorations/shadow.rs): every window casts the look's preset, a tiled window's under the strip and a floating window's directly under it (over the strip), never over a tiled neighbor and never through its own body, glow in the focused ring's active color; none for a fullscreen window or a self-decorated one drawn with square corners",
  "Workspace pill / circle / square / dots / underline (workspaces.pill-shape = \"underline\": the active number in the text color over a 2 px accent bar along the pill's bottom row, as wide as the number plus a quarter of the padding each side)",
  "Bar shapes (bar.shape, scootbar render/shape.rs): span (one fill), islands (a capsule per section that shows something, transparent between them, each with the bar's fill, radius, shadow and, with a look's [state], hairline and lit top edge; clicks between them fall through) and island (one capsule as wide as the content, centered; sections in order, 12 px apart)",
  "Module chrome (bar.chrome): chips (a capsule under each module in the state ladder's hover step, selected under the pointer, 4 px in from the bar's top and bottom, corners concentric with the bar's, at least 4 px apart) and separators (the separator line in the ladder's hairline, 1 px unless bar.separator is wider; in one island also between sections)",
  "Column minimap (scootbar `minimap`): blocks at their columns' widths, focused in the accent, the viewport outlined (an empty workspace keeps the capsule's width with nothing drawn in it), and the hovered/focused card's source column lit in its app color. The lab marks the card's modeled column; native marks when the card's source window is its column's focused window (the only window id scoot's `columns` event carries), so a stacked column's other windows mark nothing. Both let the focused column keep its focused fill and mark nothing when the column is clipped out of the plan's drawn blocks; the lab has no minimap `active-color` token, so it draws the focused app/accent where native can use a configured active color.",
  "Popup entrance slide (12 px), launcher scale 0.96 + fade, card slide/fade/scale/drop",
  "Spring and ease-out curves (one baked spring, bounce blend)",
  "Text weights 100-900 in the family's nearest face by CSS's matching rule (scootui text/face.rs): a variable font instanced at the weight, else the Medium/SemiBold/Bold file beside the regular one; the bar's and launcher's text at fonts.ui-weight, the notification summary at title.weight (600), bold runs bold. A real italic face for <i>, else the upright face slanted 14° as a browser synthesizes it. Title tracking in the notifier",
  "scootlock's lock screen, the Nix desktop profile's default locker (scootlock layout.rs, bake.rs, view.rs): the editorial column in the third opposite the wallpaper's subject (the look's [apps.scootlock] text-side, else the worn scene's composition, else the left; both shipped looks on the left) (a capitals date kicker, the clock at 15 % of the output height, the avatar (the user's picture, else the initials tile in the login's color) and name, the 360x48 capsule field and a two-line message row), or the centred hero for a centred subject or on an output narrower than 1.25:1; other outputs the date and clock only. The backdrop is scootbg's ≤320 px blurred picture per output (lockblur.rs) scaled to the output once, baked with the auth kit's scrim and glow (scootui surface/auth.rs, bake.rs): the look's background as a scrim, 140/255 behind the text column to 64/255 over the subject on dark looks (77/255 to 26/255 light), which the solver raises in 13/255 steps until every ink of the column (the time, the full-foreground kicker, the date, the name, the message and the colon) reads over the scrim and glow as composited, capped at 204/255 and then taking high contrast's flat 217/255; and an accent glow on the clock's ink, radius 1.3x the ink's width, 51/255 dark / 28/255 light (none under high contrast). The time is 300 on dark looks and 400 on light, at the display optical size; then only damage. swaylock-effects (its ring and banner) stays one option away and is not drawn in the lab",
  "Frosted notification cards, deck sheets, pill and center (effects.backdrop = \"frosted\", backdrop-tint, backdrop-blur): scootbg's small copy of the wallpaper, blurred once per change by scootnotify (scootui::frost), under the fill at the tint; the wallpaper, never the windows. Off under [accessibility] reduce-transparency (desktop.accessibility.reduceTransparency), which makes the cards, pill and center opaque; the look picker (scootlaunch --looks) does not follow it yet and stays frosted",
  "One color per app (scoot-look app_color.rs, tokens/app-color.ts): notification tile, halo, wash and first button; the center's group tile, halo and block wash; launcher letter tiles and the selected row's wash",
  "Notification center groups as Wash blocks on the one gap (center/layout.rs, NotifyCenter.vue): the panel's fill lifted half a hover step, the app's wash, a lit top edge on dark looks, the card's glowing tile, no hairlines; under the pointer \"Go to app →\" and a dismiss button; a critical row on the urgent tint with its \"!\" badge; a progress bar",
  "The notification center opens centered under the bar's bell on its output, held the stack's margin from the output's sides; without a bell, in its configured corner (center/anchor.rs, tokens/notify.ts centerSideMargin)",
  "A dismissed center row slides 56 px toward the near edge, fading, and the rows under it close the gap once it is half out (center/motion.rs); none with motion = \"none\"",
  "A line break (newline, CR, VT, FF or NEL) in a notification body starts a line, blank lines dropped; one in a summary reads as a space (view/layout.rs wrap_spans and one_line, tokens/notify.ts bodyLines and oneLine)",
  "The daemon's own refused-config card (scootnotify refused.rs; the lab has no such card): the `--check` command opens the body, the error is cut at 80 characters, and the pointer leaves its meta line as it is, with no \"Go to scootnotify\" (view/layout.rs Card.goes, center/layout.rs)",
  "The compositor toast (scootnotify toast.rs, Toast.vue): one line on the [toast] corner, the Wash fill/ring/radius/shadow, a source-colored dot and wash, an optional 4 px value bar, no tile and no history",
  "Shared surface tokens (scootui surface.rs, tokens/surface.ts): 8 px step, 16 px floating pad, 8 px compact pad, radius 8 when the look names none, row radius 8 and inset 6, control radius 7, the 56/255 wash over 58 %",
  "Translucent text surfaces held legible over any wallpaper (scoot-look contrast/wallpaper.rs, tokens/wallpaper-contrast.ts): a translucent bar, terminal or popup measured against the worst wallpaper, foreground 4.5:1 (refusing a shipped look), the quiet inks reported; --from-image raises an opacity only as far as its colors need",
  "A photo in place of the look's wallpaper (scootbg set PHOTO --mode fill; the lab's Photo control and lab.setPhoto)",
  "Wallpaper transitions along an arrival field (scootbg transition/field.rs, transition/field.ts): bloom from the look's subject (`position`) or the picture's brightest region, its front following the light; curtain from an edge; dawn and dusk led by the picture's light; feathered wipe and grow; a glow of the look's accent in the soft front. One field per change from the picture's light (one byte per 8 px cell, made on scootbg's worker), then per frame only the tiles the front crossed",
  "The window switcher (scoot's Alt+Tab, drawn by scootlaunch --switcher; tokens/switcher.ts twins switcher/model.rs and paint.rs): the launcher's panel chrome centered on the output, 136 px cards most recent first with the previous window selected, the app's letter tile, the title cut with an ellipsis, the workspace number and one bar per column with the window's own lit in its app color; the selected card lifted 20/255 toward the ink, washed in its app's color and ringed 2 px in the window's own focus-ring color",
  "The look and wallpaper picker (scootlaunch --looks, src/scene/picker/): columns at geometry.rs's sizes, the launcher's surface tinted to inks.rs's legible opacity over the blurred lock picture, mini desktops in each look's palette, a 150 ms debounced live preview, Esc restoring look and wallpaper",
] as const

/**
 * Where the lab draws a native effect a little differently from scoot,
 * named so "lab == native" stays an honest claim: each entry says what
 * differs and why it does not change what the picture shows.
 */
export const LAB_APPROXIMATIONS = [
  {
    id: "addon-wallpaper-fill",
    what: "An add-on look (../addons/looks/: evergreen) wears a photo whose licence is not free, so the published lab carries none of its wallpaper files and draws the look over its `[wallpaper] fill` (evergreen: #dfdfdf, the snow's mean grey). Natively, with the add-on installed, scootbg shows the photo. A local run with SCOOT_LAB_UNFREE=1 loads the photo and matches native; the chrome, ring, bar, popups and lock are the same either way, and the lock's scrim solves over the fill instead of the snow, which differ by a few levels of grey. The look picker lists the shipped catalog, as a default install does; natively an installed add-on is listed beside it.",
  },
  {
    id: "toast-size",
    what: "The volume/brightness toast is a fixed 14 em wide in the lab; natively the popup is sized to its text plus the 13 em minimum (close to 14 em for the volume/brightness values, and wider rather than clipped for a muted microphone line). Both draw the same surface, text row and slider widget; the lab positions it from the volume module's measured rect (the bar's right end when the module is not placed), the same anchor the native popup is given.",
  },
  {
    id: "toast-states",
    what: "The lab's toast is always the volume source: it says `Volume`, infers `(muted)` from `osdValue === 0`, and enters with a fixed `translateY(-12px)`. Natively the label comes from the request's `source` (brightness, microphone, or a custom source labelled `Value`), the mute note from its `muted` flag (a muted sink at 49 % says so), and the entrance from the look's motion (`motion = \"none\"` moves nothing). The default Afterglow picture with the volume at 49 % matches; a non-default source or a muted level above zero differs.",
  },
  {
    id: "toast-width",
    what: "The compositor toast is a fixed 14 em wide in the lab; natively the surface is the text plus its 16 px pad and 10 px source dot, never under 14 em and never over 420 px (a longer line is ellipsized at layout). The default 'Screenshot copied' and 'Volume 49%' fit under the floor, so the default picture matches; a long reload warning or a custom source differs.",
  },
  {
    id: "toast-motion",
    what: "The native toast slides in and out by moving its layer surface's margin 12 px toward the edge on the look's motion, and with `motion = \"none\"` it appears at rest and vanishes at the deadline. The lab draws it at rest (the screenshots are of the held state) and does not animate the entrance.",
  },
  {
    id: "keyboard-focus",
    what: "The lab's desktop mock takes keyboard focus where the native surfaces do not: scootbar and scootnotify ask for no keyboard (KeyboardInteractivity::None), so in the lab the bar's workspace and module buttons and the controls on a bar popup, a notification card and the center draw a 2 px outline in their own ink (the volume knob's in the accent), focus inside a notification card lifts it as the pointer would and focus inside the deck fans it, and the look picker's strip is a listbox that holds focus while it is open. The picker's accessibility roles are lab-only. scootlaunch and scootgreet do take the keyboard: the launcher's focus is its own accent field ring, and the greeter's focus ring is part of its design (the greeter gap). Nothing draws until a key moves focus there, so the unfocused mock is unchanged.",
  },
  {
    id: "chrome-fade-lead",
    what: "The lab's chrome cross-fade leads some transitions (the bar fades ahead of a curtain); scoot and scootbar fade the ring and the bar over the wallpaper's whole duration and curve, from the moment scoot reloads the look, so natively the chrome can land slightly before a wallpaper that is still decoding.",
  },
  {
    id: "chrome-fade-surfaces",
    what: "The lab cross-fades the notification surfaces, popups and launcher with the bar; natively the focus ring (active, inactive and app-tinted, and its glow) and scootbar's bar fade; an open bar popup or tooltip, scootnotify and scootlaunch take the new look at once.",
  },
  {
    id: "chrome-fade-paper-precision",
    what: "The lab rounds the mixed background to a hex color at each step of a chrome cross-fade before the ink rule measures contrast against it; scoot and scootbar keep it unrounded. The two pick a different end for an ink only where its two ends read exactly as well on that step's background, which no eye sees.",
  },
  {
    id: "chrome-fade-clients",
    what: "The lab flips client app colors (terminal, editor) once at the transition's midpoint; natively `scoot look apply` signals them at apply time, so they change at the start.",
  },
  {
    id: "chrome-fade-window-shadow",
    what: "The lab's window shadows take the incoming look's [effects] shadow with the clients, at the transition's midpoint; natively scoot swaps the window shadow when it reloads the look, at the start, and does not fade it.",
  },
  {
    id: "center-leaving-row",
    what: "A dismissed center row fades natively by mixing its inks toward the block's color (no layer to composite) and its block drops the tile's halo while it leaves; the lab fades the row with CSS opacity. Over a washed block the native ink lands a few levels off the lab's mid-flight; at rest the two match.",
  },
  {
    id: "capsule-growth",
    what: "The lab draws a progress card as the capsule and the result as the full card, but does not animate between them: natively, with the look's motion on, the pill's ghost fades while the full card fades in at the pill's width and unfolds from the pill's height to its own (downward under a top anchor, upward under a bottom one; nothing is scaled), and with motion = none it snaps. The capsule's one row, ring, buttons, close and source map match; the lab's ring is an SVG arc where native samples an annulus, same shape.",
  },
  {
    id: "center-held-height",
    what: "While rows close a dismissal's gap, scootnotify holds the panel's height and shrinks it in one step once they land (a resize per frame would repaint the shadow every frame); the lab's panel follows its content as the rows move.",
  },
  {
    id: "gl-layers-on-a-gpu",
    what: "A scene's shader, terrain3d and scene3d layers are drawn by the browser's WebGL, and the lab's export bakes its WebP in the browser that exports it, so scootbg shows the pixels that browser drew. A real GPU and SwiftShader (headless Chromium, which the engine's checks draw with) can differ in the last bit of a float (a level here and there; in a scene3d layer a shadow edge or a poster band's edge can move by a pixel; in a rain layer a drop's rim; in a sea one of its sparks a cell over, where a pixel sits on a cell's edge; in a clouds layer a cloud's edge by a level, in a mist layer a wisp's edge by a level, in an aurora layer a ray's edge by a level, in a nebula layer a star's or the moon's edge by a level), which no eye sees. The contours and grooves programs also read screen-space derivatives, which a GPU may take per pixel where SwiftShader takes them per 2x2 quad: their anti-aliased edges can differ by a fraction of a pixel.",
  },
  {
    id: "gl-layers-lossy-in-the-live-view",
    what: "The live lab embeds each shader, terrain3d and scene3d bitmap in the scene's SVG as a WebP at quality 0.95, whose 4:2:0 chroma softens a sharp color edge by a few ΔE00 (up to about 10 on a lit rim or a groove). The lab's export bakes the same embed, so the file scoot loads carries the same softening and lab and native match. The engine's harness can instead draw each layer straight from its read-back pixels (scripts/bake.cjs compositeRaster); scripts/gl-determinism.cjs checks that the two look alike.",
  },
  {
    id: "grooves-at-the-bake-size",
    what: "A grooves layer (the groove sun) fades each groove to its mean where its pitch passes 4 output px, so the lab draws it for the page's own output size. scoot loads the exported file (1920 px wide, or 2560 or 3840 when asked), scaled to the output by scootbg (lanczos3): on an output larger than the file the finest grooves the lab still shows are already an even tint in it, and on a smaller one the scaling averages grooves the lab would have faded. The disc, its label, track gaps and bow-tie sheen match at every size (scripts/grooves-alias.cjs checks it).",
  },
  {
    id: "filter-layers-in-the-browser",
    what: "The duotone, pixelate and outline layers are SVG filters, run by the browser that rasterizes the scene. The exported WebP is baked by the browser that exports it; another browser (Firefox, Safari) can place an outline's anti-aliased edge or a pixel cell's sample a pixel apart. The lab page sizes pixel cells to the stage's output, the export to the file it draws, so the same spec has about the same cells in design px at every size (each cell rounded to whole output pixels, at least 2, which a small preview can make larger than the spec asks).",
  },
  {
    id: "gl-blend-and-stretch",
    what: "A shader layer with blend add is composited with the browser's mix-blend-mode plus-lighter, and one with resolution 0.5 or 0.25 is stretched over the output by the browser's image filter. The shipped WebP is baked in headless Chromium, which the live lab in Chromium matches (scripts/gl-determinism.cjs checks the add composite there); another browser's filter can differ by a level at soft edges, and one without plus-lighter paints an add layer over the scene instead of adding it. A water mirror reflects an add layer with the same blend.",
  },
  {
    id: "style-chain-bake-only",
    what: "A scene's style chain (its top-level `style` stages) runs over the raster only: the live SVG preview omits it, and the raster the lab paints and the baked WebP include it. Like a GL layer, the WebP is baked in headless Chromium's SwiftShader; the lab on a real GPU can differ from it by a level here and there.",
  },
  {
    id: "film-grain-at-preview-size",
    what: "The film style stage's grain is hashed per cell of grainSize design px, the same cells at every output size, so the 2560x1440 bake scootbg loads and a 1920-wide lab view show the same grain. A lab preview whose pixel is wider than a cell (under 1920 / grainSize px wide: 1600 at the default 1.2) cannot draw a cell smaller than a pixel, so it samples one cell per pixel and its grain looks coarser and stronger than the bake's. Bloom, halation and the vignette scale with the output and match.",
  },
  {
    id: "paper-at-preview-size",
    what: "The paper style stage's shadow, cut-edge highlight and fiber are in design px, so the 2560x1440 bake scootbg loads and a 1920-wide lab view show the same paper. A lab preview under 1920 px wide draws a design px smaller than a pixel: its edge highlight is one output px (wider than one design px there) and its fiber, about 2 design px across, is sampled once a pixel, so both look coarser than in the bake. The shadow scales with the output and matches.",
  },
  {
    id: "default-bar-sample-data",
    what: "With the built-in default bar (lab.setBarLayout(\"default\")) the lab draws every module of crates/scootbar/default-bar.toml with sample data: four workspaces, a sample window title, Wi-Fi, volume, battery, a playing track, brightness, three tray items. scootbar drops a module whose source is absent and shows the session's own values, so a headless native shot (PROFILE=laptop) has no volume, media, Bluetooth or tray, a wired network icon and its own title and clock. Layout, spacing, colors and opacity match.",
  },
  {
    id: "picker-instant-preview",
    what: "The lab's look and wallpaper picker (src/scene/picker/control.ts) switches the previewed look and wallpaper at once: a new look or picture ends any lab transition. Natively each preview is a look apply, so scootbg plays the applied look's own wallpaper transition, at its own duration, feather and glow; a borrowed wallpaper's bloom or grow opens from the lending look's position (its picture's subject); with none, a bloom opens from the picture's brightest region and a grow from the center. At rest the two match.",
  },
  {
    id: "frost-blur",
    what: "The lab frosts with CSS blur(σ) over the full-resolution wallpaper; scootui area-averages scootbg's copy to at most 480 px wide and approximates the same Gaussian with three box passes, then samples it bilinearly. The two agree to a few levels on any wallpaper; the native picture is a touch softer at small blurs.",
  },
  {
    id: "frost-in-motion",
    what: "Natively a card in motion and the center during its entrance carry the backdrop of their rest place (painted once into the moving layer, so a frame costs no resampling), so it slides with them by the travel (12 px for the center). The lab paints the backdrop at the rest place too, the same way; the CSS entrance transform moves it identically.",
  },
  {
    id: "photo-resample",
    what: "A dropped-in photo is scaled by the browser (CSS background-size: cover, the browser's own filter); scootbg fills the output with lanczos3. Edges and fine detail can differ by a few levels, never the colors a surface's text is measured over by more than that. The window glass mock keeps showing the look's own wallpaper under a photo.",
  },
  {
    id: "continuous-ring-offset",
    what: "Around a continuous (squircle) corner the lab's ring is the browser's box-shadow spread around corner-shape: squircle, which scales the curve: measured in headless Chromium, a 12 px ring is about 14 px thick across the corner's diagonal. scoot paints the true offset of the window's curve, one thickness all the way round (rounded/mask.rs). At the 1 to 3 px rings the looks use, the difference is about half a pixel at most.",
  },
  {
    id: "window-corner-blend",
    what: "Window corners are anti-aliased in both, blended differently. The lab clips the window with CSS border-radius and draws its ring as a box-shadow spread, which the browser clips out of the same rounded box, so on the corner's edge pixels a little of what lies behind shows between the two: measured in headless Chromium at scale 1, up to 64 levels of 255 under an opaque 2 px ring and about 15 under a 24 % 1 px edge, on a few pixels per corner. scoot blends the window's edge exactly toward the ring, and under a translucent ring toward the ring over what lies behind. One native case stays jagged: on pixman, a client buffer with no alpha channel (Xrgb8888: most opaque wl_shm clients, Xwayland) at full alpha under a translucent ring takes the smooth cut, its edge pixels at least half covered drawn whole and the rest left to the ring (rounded/blend.rs draws_at_alpha); the lab's windows draw as the alpha-channel case. A window with no ring gets the lab's circular staircase, where scoot's follows corner_profile.",
  },
  {
    id: "workspace-pill-advance",
    what: "The workspaces row is each number at 1ch (the font's 0 advance, which tabular digits share), item-gap that many spaces of the bar font, and the active pill the number's advance plus [bar] padding, as scootbar measures them (workspaces/mod.rs pill_geometry). scootbar walks each glyph's own advance, so a font without tabular digits can place a number a pixel apart from the lab.",
  },
  {
    id: "preview-desktop-model",
    what: "lab.preview and lab.sweep draw the desktop over the wallpaper from the rects and colors the lab models, not by capturing the stage: one of scoot's default layouts (terminal windows with their focus ring, corner radius and translucent background, the last opened one focused, and no window shadow: the preview leaves the look's effects.shadow off the windows, which scoot and the stage draw), and the bar's fill, radius, margins and shadow, its shape (one fill, a capsule per section, one centered capsule) and chrome (chips, separators). Text is drawn as bars of its color, the bar's modules as a few marks (four workspace pills, a centered title, three status items), and window corners anti-aliased (also for a window with no ring, which scoot cuts as a 1 px staircase: under a pixel apart at the preview's size). The picture is the stage's in native mode, its SVG drawn at the preview's size (320 to 640 px wide), and it omits a bake's grain: a grain of 0.1, triangular noise of ±10 levels at full size, would still be about 1 level of spread averaged down to 480 px (the photo wallpapers of afterglow and linen carry none).",
  },
  {
    id: "judging-desktop-mirror",
    what: "The judging desktop (the wallpaper-forward layout preset) is mirrored when the look's wallpaper subject sits in the left third: its column flush with the usable area's right edge, the terminal floating one gap left of it. scoot's strip always starts at the output's left edge, and its view never scrolls past the first column, so one column alone on the right is a lab-only arrangement; natively the same picture needs the browser and music player floated. The windows, rings and terminal are drawn exactly as native draws them; only where they sit differs. Its floating terminal, held one gap past the column and smaller on a usable area under 1576 px, is a point and size native can hold (a start-aligned anchor in px; scoot-core world/tree.rs Floating).",
  },
  {
    id: "generate-in-the-lab",
    what: "The Generate tab (and lab.generateScene, lab.sweep's palette) is lab-only: scoot has no generator, and generating natively from a spec is https://linear.app/yackey-labs/issue/YAC-429. Nothing it offers is lab-only in the result: a kept variant ships as the look's baked WebP plus its scene JSON (and seeds as the look's palette), and scootbg shows that file as the lab rendered it. Its variant thumbnails are the preview-desktop-model pictures, without the bake's grain. Seeds (the Seeds tab, lab.generateFromSeeds) redraw a scene wallpaper in the new colors and ship that bake; a wallpaper that is an image (a photo) or a solid color has no scene to redraw: the image keeps its own colors, a solid color takes the new background, and the Seeds note says which.",
  },
  {
    id: "scene-variants",
    what: "A scene's variants (variants) are drawn in the lab only: the lab picks one when asked (the Scene tab's variant, lab_compose_wallpaper's and lab_sweep's variant). The lab's export bakes the base file alone, with no wallpaper.<variant>.webp, so scootbg shows the base at every time of day. A look.toml's [wallpaper.variant.*] that names files of its own still works natively: scootbg follows the clock (dawn 06:00, day 08:00, dusk 18:00, night 20:00, or [wallpaper.times]) and switches through the look's transition. Also lab-only: a season variant (when.season), since scootbg knows no season, and the time palette (a scene's time, the sky darkened or warmed by the sun's elevation), which reaches scoot only as the file the export baked, never live.",
  },
  {
    id: "wallpaper-aspects",
    what: "A look whose [wallpaper] sets aspects (afterglow and linen: 16:9, 16:10, 21:9, 9:16) ships a file per extra shape beside its image (wallpaper.21x9.webp; a variant's beside its own, wallpaper.<variant>.21x9.webp), for those two photo looks cropped from the credited original; scootbg shows each output the file nearest its own shape, and the lab's desktop shows the file nearest the chosen output (1920x1080, 1280x800, 2560x1080), each cover-scaled, so the picture is lab == native at those sizes. What differs: the lab offers no portrait output, so a 9:16 file is shown natively only (and left out of the lab bundle); the lab desktop picks among the base image's aspect files, not a variant's; and a look with no aspects is its one file cover-cropped on both sides. The lab's export bakes no aspect files, so a look whose wallpaper it renders exports without aspects (its one file at the lab output's shape, cover-cropped elsewhere), whatever the scene's outputs.aspects lists. A scene cannot yet change its composition per aspect (no when.aspect): each aspect is the same scene drawn at that size, a terrain keeping its vertical field of view (or, with outputs.fit \"horizontal\", the 16:9 frame's horizontal one).",
  },
  {
    id: "bar-capsule-ladder",
    what: "A capsule bar's hairline and lit top edge (bar.shape islands or island, a look with [state]) are drawn by the lab's own hairline and top-highlight effects (lab.hairline, lab.highlight), not from the look's [state] ladder, as for the bar's popups: the lab does not read [state] yet. Native draws them only from [state], 1 device pixel wide, the lit row faded across the corners.",
  },
  {
    id: "notify-card-ladder",
    what: "A look's [state] ladder reaches the notification cards natively: notify.toml carries the hairline, state-hover and state-selected tints; the card's ring and hover fills paint the hairline and hover tints, and the first button paints the selected alpha over the app color. The lab does not model [state] yet, so its cards draw the default foreground ladder, as the bar's popups do above. No shipped look sets [state], so the default previews match.",
  },
  {
    id: "bell-badge-cutout",
    what: "The bell badge's cutout is a CSS mask on the icon: an ellipse through the outside of a max(1, height/8) ring around the badge pill, so the bar's fill or a chip shows through it as natively (scootbar fills the ring's pill from the pixels under the badge). For one digit the badge is round and the hole is the native ring; for two digits the ellipse runs a little thinner than the native pill's ring at the badge's flat sides.",
  },
  {
    id: "bar-shape-text-metrics",
    what: "Capsule and chip widths follow the browser's text metrics; scootbar measures with ab_glyph at whole device pixels, so a capsule or a chip can be a pixel or two wider or narrower, and one island's centering can sit a pixel off. Insets, gaps, radii and colors match.",
  },
  {
    id: "greeter-css-blur",
    what: "The greeter's card and column alternates frost the wallpaper with CSS backdrop-filter at 30 px; natively the blur is baked once from the decoded wallpaper (scootbg's FROSTED product), so edges and the exact falloff can differ slightly. The editorial default draws no blur.",
  },
  {
    id: "greeter-clock-face",
    what: "The greeter clock draws Inter at 300 (dark looks) or 400 (light), the time in the variable Inter at its display optical size (the kit's Clock; natively scootui's display face, the opsz axis at its maximum). Native scootui draws any weight (text/face.rs) by CSS's nearest-face rule, so 300 draws as 300 only where the family has a Light face; otherwise the nearest lighter face if there is one, else Regular. The clock is the auth kit's Clock, its colon two dots placed by hand as scootui's ClockPainter places them.",
  },
  {
    id: "greeter-scrim-solver",
    what: "The lab bakes the scrim at the brief's fixed alphas; native would also run the scrim solver (raise the text side until foreground reaches 4.5:1 at the worst sample, cap 0.8), so on a bright photo native's scrim can be darker than the lab's.",
  },
  {
    id: "greeter-sample-world",
    what: "The greeter's users, sessions, keymap groups, time and date are fixed samples (src/greet.ts GREET_SAMPLE) so captures are reproducible; natively they come from greet.toml's users, the wayland-sessions directories, the compositor's keymap and the clock.",
  },
  {
    id: "lock-backdrop",
    what: "The lock's backdrop is the browser's CSS blur of the full-size wallpaper (sigma 3.1 % of the output width, as scootbg's 320 px picture scaled up); scootlock scales the small picture scootbg wrote. The scrim solver samples a 320 px canvas copy blurred the same way, so its alpha can differ from native by one 13/255 step at most. The lab's solver judges the inks over the scrim alone; scootlock's also composites the glow under them and samples the measured clock ink, so over a bright accent native can take one step more. A photo the page cannot read (cross-origin) keeps the base alpha.",
  },
  {
    id: "lock-type",
    what: "The lock's clock (300 on dark looks), kicker and initials (600), and name and date (500) use Inter's web-font weights; natively scootlock draws them through scootui's weight matching (text/face.rs): the variable Inter scoot ships instanced at those weights, or the nearest face a static family has. The clock's time is the variable Inter at its display optical size on both sides (the lab's automatic font-optical-sizing at 160 px; natively the opsz axis at its maximum, 32), at the same 300 or 400. A family installed as separate static files (Debian's fonts-inter: InterDisplay-*.otf beside Inter-*.otf) has no opsz axis or collection for scootui to find, so natively its clock draws the text face, at 400 on dark looks too (the nearest static face scootlock loads; it loads no Light), while the lab still draws the display size at 300; a look's fonts.display = \"Inter Display\" points natively at those InterDisplay files. A look's fonts.display names the clock's family on both sides: the lab puts it first in the clock's CSS family list (the UI face behind it), scootlock looks it up in the font directories once at start and draws the time in its display optical size where it has one, else its face nearest the time's weight; a family not installed draws the UI face as above, with a note in the log. Widths the lab measures with the browser's canvas, natively Text::advance: a line can wrap or ellipsize a word apart. The colon's raise and spacing are CSS approximations of the hand placement scootlock does without `calt`.",
  },
  {
    id: "lock-field-motion",
    what: "The lock's password field is the auth kit's on both sides (lab PasswordField, scootlock scootui::entry's FieldPainter, FieldClock and MessagePainter), moving alike: the lift and fill on the look's curve (spring with its motion-bounce, else ease-out), the dot scale-in, the spinner after 300 ms, the failure shake. Reduced motion comes from the look on both sides (motion unset or \"none\"); the lab also honours its Reduced motion switch and the page's prefers-reduced-motion, which scootlock cannot see until scoot has a global reduced-motion setting. The lab tweens with CSS transitions every display frame; scootlock draws a moving field at most every 16 ms, the spinner at its 30 steps a second, and a frame the compositor holds back is drawn at the next frame callback, so a tween can land a frame later. scootlock shows no first-focus layout hint (it knows the layout's short name only). With no font at all scootlock draws a plain, settled field (its capsule, ring and dots, no text); the lab always has its web font.",
  },
  {
    id: "lock-avatar",
    what: "The lab draws the auth kit's sample picture (lab.setLock({ picture: true })) where scootlock reads the user's own AccountsService file, and takes the login from lab.setLock where scootlock takes getpwuid's; the tile's color and initials follow the same rule on both sides (scoot_look::avatar_color of the login, the full name's initials).",
  },
  {
    id: "switcher-sample-history",
    what: "The lab's switcher orders its cards from the scene (the active workspace's focused window, the rest of its strip, then the other workspaces) because the lab has no focus history; scoot orders them by real recency. The selection, sizes, colors and the position strip match. Its letter tile is cut from the window's app key; scootlaunch cuts it from the desktop entry's Name, which starts with the same letter for every app the lab names.",
  },
  {
    id: "notification-text-controls",
    what: "Natively a notification's other control characters (a bell, an escape) are dropped when the notification arrives (bus/notify.rs) and a body's mark-up is parsed into styled runs (markup.rs); the lab hands the browser the sample text as written. The center's lab body is text, so a sample with mark-up in the center would show its tags; the card's body is HTML and draws them as styles. U+2028 and U+2029 are not line breaks in either.",
  },
  {
    id: "notification-theme-icons",
    what: "The lab does no icon-theme or desktop-entry lookup: only a sample card carrying its own drawing (the UPower battery) shows an icon, and the rest draw the app's initial. The notification center's sample Power group draws that drawing on its tile only while lab.setCenter({ icons: true }) is on (off by default, as the default shot installs no icons). scootnotify draws the app's icon, on cards and on the center's group tiles alike, where it finds a PNG (app_icon as a file or theme name, a theme name in image-path with no app_icon, else the desktop entry's Icon=), with the same tile, halo and (on a card) critical badge around it, and the initial where it finds none. It reads a group's icon from the group's newest entry that names one, which the lab's single-entry sample does not tell apart.",
  },
  {
    id: "weight-between-faces",
    what: "The lab's Inter is fontsource's static 400, 500, 600 and 700 files, so a weight between them (510, 550) draws the face CSS's rule picks (600). scootui picks the same face from static files, but instances a variable font (NixOS's InterVariable.ttf) at the exact weight. The shipped looks use 500 and 600 only, which every install has.",
  },
  {
    id: "auth-backdrop-blur",
    what: "The auth kit's backdrop is the look's wallpaper under a CSS blur (28 px over a box 60 px past each edge); natively it is scootbg's blurred copy (at most 320 px on its long side) upscaled once with bilinear and Repeat::Pad. Both are soft enough that no text sits on detail; the scrim solver samples the lab's own blur, so its alpha can differ from the native bake's by a step.",
  },
  {
    id: "auth-clock-digits",
    what: "The auth kit's clock (Clock.vue) is native as scootui's ClockPainter (crates/scootui/src/entry/clock.rs): the kicker, above, below and inline layouts, the hand-placed colon and the minute tick. Its tabular digits differ in kind: the lab asks the font for tnum (Inter's own tabular figures), native centers each digit in the widest digit's advance (Digits::Tabular), so a digit can sit up to a pixel or two apart at 160 px. Both draw the time in Inter's display optical size: the lab through the variable Inter's opsz axis (font-optical-sizing), native through scootui's display face (the variable file's opsz at its maximum, or a collection's Inter Display faces), the date in the text face. The date's names are English natively; the lab formats them with Intl in the Clock's locale prop, en-US by default, which gives the same words.",
  },
  {
    id: "auth-message-wrap",
    what: "The auth kit's MessageLine is native as scootui's MessageLine and MessagePainter (crates/scootui/src/entry/message.rs). Lines break greedily at spaces measured with Text::advance, where the browser's line breaker can also break after a hyphen or a slash, so a long PAM message can wrap a word apart; a word wider than the field breaks between its characters natively, where the lab lets it run under the clip. Native draws without the lab's -0.003 em letter spacing. A line replaced while an older one is still fading out drops that older one at once natively (the lab fades all of them out together). Native draws the text in logical order, one glyph per character, with no bidi reordering or complex shaping, so right-to-left or joined scripts read wrong natively where the browser lays them out. When a quieter line arrives as an error fades out, native sets it after the error and \"Caps Lock is on\" until the fade is over, then moves it up, where the lab's row reflows at once and the leaving error overlaps it; a quieter line leaving as an error arrives fades where it was natively; the lab sets a leaving line at the top of the row (it is absolutely positioned in the flex column), so with Caps Lock off both keep it in place, and with Caps Lock on the lab fades it over the arriving error where native fades it over \"Caps Lock is on\". Natively, a second error arriving while an older error still fades out can move a leaving quieter line up once.",
  },
  {
    id: "auth-chain-page-focus",
    what: "The auth kit's focus chain (scene/auth/chain.ts) is scootui's AuthChain over the DOM, and parks alike: when the focused button goes off, focus is held for it, every key but Tab goes nowhere, and it comes back to the button if the button does. The lab's screens sit in a page, so focus can leave them (a click outside); that forgets the park and puts the screen back as it was, so focus comes back only where the user clicks or tabs. The browser window losing focus (another app, DevTools) is not focus leaving the screen, and the park stays. Natively the lock and greeter hold the keyboard and a park lasts until the button comes back, a Tab or the pointer. While parked, the lab's screen is a group named for the button (\"Restart, unavailable\") for screen readers; scootui has no accessibility tree. A printable key the field cannot take (the field off, or the greeter before a user is chosen) goes nowhere on both sides; in the lab it never reaches the lab's own shortcuts.",
  },
  {
    id: "window-shadow-falloff",
    what: "The windows' shadow is a CSS box-shadow blur (a Gaussian, sigma half the blur); scoot draws the smoothstep fit scootui's shadows use for the same blur (decorations/shadow.rs), measuring the shadow's own corner from a circular arc. The two differ by at most 0.029 of the preset's strength, so by at most 3 levels of 255 for soft and 4 for deep and glow, largest in the faint outer falloff, where the CSS blur also runs a few pixels past scoot's reach (about 3 levels at deep's edge, none past 1.4 times the blur). Natively a window smaller than its two corner tiles plus the offset (twice the corner radius, plus 4 px tall at soft) casts none; the lab's strip never makes one that small.",
  },
  {
    id: "ring-glow-falloff",
    what: "The focused ring's glow is a CSS box-shadow blur (a Gaussian, sigma 6 px); scoot draws the smoothstep fit scootui's shadows use for the same blur, and measures a corner's distance to a circular arc. The two differ by at most 0.03 of the bloom's coverage, so at the shipped strength (0.35) by at most 2 levels of 255, largest at its faint outer end, where the CSS blur also runs a few pixels past scoot's 13 px. A #rrggbbaa ring's glow is its straight RGB at a float alpha here; scoot rounds the premultiplied ring and each shaded pixel to whole bytes, about one level more.",
  },
  {
    id: "wash-gradient",
    what: "Washes are a CSS linear-gradient to transparent at 58 %; scootui's fill_rounded_hfade steps the same line in whole pixels and rounds each blend, so a channel can differ by 1.",
  },
  {
    id: "transition-fixed-point",
    what: "A wallpaper transition blends in floats here; scootbg holds the arrival field in 1/65535ths and the smoothstep in a 256-entry table, and lerps whole bytes. A channel can differ by 1 in the soft front; the field, the feather and the glow are the same math (src/transition/field.ts against crates/scootbg/src/transition/field.rs).",
  },
  {
    id: "transition-hard-edge",
    what: "A wipe or grow with feather 0 is a 1/65535 feather on the cell field here; scootbg's hard wipe and grow test each pixel's exact projection or distance. The edge can sit a pixel apart.",
  },
  {
    id: "transition-half-size-play",
    what: "A playing transition is blended at half size and scaled up (a frozen frame, lab.transition with t, is full size); scootbg draws every frame at the output's size.",
  },
  {
    id: "picker-backdrop",
    what: "The picker's backdrop is the wallpaper under a CSS blur; scootlaunch upscales scootbg's pre-blurred lock picture (a blur made once per wallpaper change, by a different kernel) and draws the plain surface fill, opaque, until that picture exists. Where it exists, both sit under the same tint, which the 4.5:1 rule sizes against the worst pixel of the sharp wallpaper, so the text holds either way; the blur's grain differs.",
  },
  {
    id: "picker-thumbnails",
    what: "A picker thumbnail's wallpaper is the browser's CSS cover scale of the full image; scootlaunch crops and scales a scootbg sample-image (at most 1024 px on a side) bilinearly. Fine detail and edges can differ by a few levels; the mini desktop over it is drawn with the same rectangles and colors.",
  },
  {
    id: "picker-text-wrap",
    what: "A picker description wraps by the browser's text measure; scootlaunch measures with scootui's rasterizer, whose Inter advances run slightly wider, so a line can break one word earlier and a second line end in an ellipsis where the lab's fits (afterglow's at 1920 px). Both cap the description at two lines and use the same font, size and inks.",
  },
] as const
