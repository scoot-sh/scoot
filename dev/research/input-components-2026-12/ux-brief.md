# Lock screen and greeter: UX brief for the scootui input components

2026-12-01. Research brief for scoot's own lock screen (scootlock, `ext-session-lock-v1`) and
login greeter (scootgreet, greetd). It covers every component, gives three layout directions
with one recommended, records the contested decisions, and lists the exact strings.
References are inspiration only: "inspired by", never "follows".

Ground rules every section holds to (CLAUDE.md, `docs/scootbar/backlog/scoot-lock-and-greeter.md`):
CPU/pixman first, a backdrop computed once, **zero idle wakeups**, a minute-tick clock,
short bounded animations with small damage, no per-frame allocation, built-in defaults on any
look error, fail closed.

**The swaylock look is rejected.** No ring indicator and no banner. The lab's `Lock.vue`
(swaylock-effects mock) is replaced, not restyled.

---

## 0. What the repo already gives us

| Need | Exists today | Where |
|---|---|---|
| Password widget | `PasswordEntry` over a caller-owned buffer, zeroed on clear/Drop, redacted `Debug`, no paste; `paint_password` draws one `MASK_CHAR` (`*`) per char | `crates/scootui/src/entry/line.rs:366`, `entry/paint.rs:149` |
| Focus chain | `FocusChain`: Tab/Shift+Tab, wraps both ways | `crates/scootui/src/entry/focus.rs` |
| Focus ring | 2 px `accent` stroke on the control's own rect | `entry/paint.rs:461` |
| Tabular digits | `Digits::Tabular` (widest digit, centered), tested "a tabular clock keeps its width all day" | `crates/scootui/src/text/tabular/` |
| Surface language | `GAP` 12, `STEP` 8, `PAD` 16, `RADIUS` 8, `ROW_RADIUS` 8, `ROW_INSET` 6, `CONTROL_RADIUS` 7, wash 56/255 over 58 %, `FROSTED` {blur 30, tint 204} | `crates/scootui/src/surface.rs`, twin `lab/src/tokens/surface.ts` |
| State ladder | `StateColors` hover 20, pressed 56, selected 46, hairline 26, highlight 15 (/255) of `foreground` (highlight: white) | `crates/scootui/src/theme.rs:104` |
| Motion | look `effects.motion` (`spring`, ease-out), `motion-duration-ms` 240, bounce 0.15 in both default looks; spring table ζ 0.6 | `scootui/src/motion.rs`, `lab/src/scene/motion.ts` |
| Backdrop | scootbg's per-output blurred picture, ≤320 px long side, ~10 ms at 4K on its worker | `crates/scootbg/src/lockblur.rs`, `dev/design/lock-blur.md` |
| One color per name | `scoot_look::app_color`: OKLCH hue per string, searched to a readable lightness | `lab/LOOKS.md` "One app, one color" |
| Shape language | inputs and status are capsules; content is a rounded rect with concentric radii | `lab/LOOKS.md` "One shape language" |

Missing and needed: a reduced-motion setting (`reduced-motion` in `dev/design/scootui-polish-gaps.md`
§3.6, not built), alpha strokes on the native path (`alpha-strokes`), an optical-size display
face (scootui uses `ab_glyph`, which does not instance variable axes, so `opsz` needs a static
"Inter Display" file), and OpenType features (no `calt` colon raise; place the colon by hand).

Palette roles in the two default looks (contrast measured for this brief, WCAG relative luminance):

| | afterglow (dark) | linen (light) |
|---|---|---|
| `background` / `foreground` | `#141615` / `#f1efea` (15.8:1) | `#f7f2ea` / `#1d2433` (13.9:1) |
| `surface` | `#1b1d1c` | `#fffdf8` |
| `dim` on `surface` | 5.31:1 | 5.26:1 |
| `accent` on `surface` | `#fd8c60` 7.34:1 | `#2f5596` 7.22:1 |
| `accent-fg` on `accent` | 7.87:1 | 7.34:1 |
| `urgent` on `surface` | `#ff5f6d` 5.74:1 | `#c0392b` 5.35:1 |
| field fill (surface + 6 % fg) | `#282a28`: accent 6.26, dim 4.53, urgent 4.90 | `#f1f0ec`: accent 6.44, dim 4.69, urgent 4.77 |

**The backdrop measurement that drives the layout.** Over afterglow's wallpaper, blurred,
`foreground` text has a worst case of **1.60:1** in the top-center region with no scrim. A
`background` scrim baked into the backdrop fixes it: at α 0.45 the worst case is 4.14 (enough
for the large clock, 3:1), at α 0.55 it is 5.35 (enough for the date and messages, 4.5:1).
Linen's paper wallpaper is already 11.8:1 for ink in the clock region and 4.97 in its darker
lower-left. **`accent` and `urgent` fail on the scrimmed backdrop** (afterglow accent worst
1.94, urgent 1.52 at α 0.55): so colored marks must sit on a filled surface (the field,
a button), never directly on the wallpaper. Message text on the backdrop is always
`foreground`.

---

## 1. Components

### 1.1 Backdrop, scrim and glow

**Findings.** GNOME's 3.36 redesign uses the desktop wallpaper blurred (200 px, brightness
55 %) and drops the grey panel so the field shares the lock's background
([GNOME commit](https://lists.gnome.org/archives/commits-list/2020-January/msg10822.html),
[Login and unlock in GNOME Shell 3.36](https://blogs.gnome.org/shell-dev/?p=383),
[aday](https://blogs.gnome.org/aday/?p=2706)). macOS Sonoma shows the wallpaper with a large
clock in the top half and a small avatar and field at the bottom
([MacStories](https://www.macstories.net/stories/macos-sonoma-the-macstories-review/3/)).
iOS 26 lets the clock sit in the scene; its glass numerals reflect the wallpaper
([MacStories iOS 26](https://www.macstories.net/stories/ios-and-ipados-26-the-macstories-review/6)).
hyprlock and Omarchy blur the wallpaper (Omarchy: 3 passes, no animations, a 650×100 square
field, 4 px outline) ([Omarchy hyprlock.conf](https://github.com/basecamp/omarchy/blob/master/config/hypr/hyprlock.conf),
[hyprlock wiki](https://wiki.hypr.land/hypr-ecosystem/user/hyprlock/)).

**scoot.**
- Source: scootbg's per-output blurred picture (already exists; `dev/design/lock-blur.md` says
  why never a live screenshot). Upscaled once to the output size with bilinear + `Repeat::Pad`
  (the fork's pixman fix), into a persistent buffer. Fallback: `background` flat fill.
- **Scrim, baked once into that buffer**: `background` over the blur as a horizontal gradient
  that is strongest behind the text column and lightest over the wallpaper's subject
  (`composition` from `wallpaper.scene.json`). Dark looks α 0.55 → 0.25; light looks α 0.30 →
  0.10 (`background` = paper). Then a contrast check at bake time: sample the text column's
  rect and raise α in 0.05 steps until `foreground` reaches 4.5:1 at the worst sample (cap
  0.8). This is the same solver idea as `wallpaper-contrast.ts`, run once.
- **Glow from the look ("lit from the look")**: one radial bloom of `accent` at 20 % (dark) /
  11 % (light), radius 1.3 × clock width, centered 40 % down the clock's height, baked into the
  same buffer. (Amended 2026-12-01: the scootui auth kit, #1048, supersedes the first 10 % / 6 %
  and 0.9 ×, which were invisible over afterglow; its `GLOW_*` tokens are the source of truth.) In afterglow it reads as the poster sun's light leaking onto the time. Costs a
  single pass over the bloom's bounding box at bake time, nothing after.
- Per frame: **zero** for the backdrop; damage only repaints the dirty rects from the
  persistent buffer.

### 1.2 Big clock and date

**Findings.** iOS 16+ and 26 make the clock the hero: San Francisco, adjustable weight, and in
26 a font "crafted for Liquid Glass, so it can dynamically adjust its weight, width, and
height" ([MacStories iOS 26](https://www.macstories.net/stories/ios-and-ipados-26-the-macstories-review/6),
[MacRumors](https://www.macrumors.com/guide/ios-26-lock-screen/)). Sonoma moved date and
time to the top half of the lock screen ([ghacks](https://www.ghacks.net/2023/06/13/heres-the-new-lock-screen-experience-in-macos-14-sonoma/)).
Segoe UI Variable's optical axis gives "improved outlines at display sizes"
([Microsoft typography](https://learn.microsoft.com/windows/apps/design/signature-experiences/typography)).
Inter 4 ships "Inter Display" designs on an `opsz` axis and `tnum`; it defaults to
proportional figures ([rsms.me/inter](https://rsms.me/inter/)). KDE hides the clock first on
small screens, so user tiles win ([KDE bug 444924](https://bugs.kde.org/show_bug.cgi?id=444924)).
Tabular figures stop a clock from jittering (`dev/research/design-push-2026-11/research-a.md:342`).
r/unixporn rices favor a big clock in display or condensed type (`research-b.md:387`).

**scoot.**
- Face: `fonts.display` (new look key, default "Inter Display", fallback `fonts.ui` = Inter).
  Weight 300 on dark looks, 350→400 on light looks (thin light-on-dark strokes bloom; dark ink
  on paper thins visually, so a step heavier). Tracking −0.02 em. `Digits::Tabular`.
- Size: `clock_px = round_to_step(H × 0.15)` with `H` the output's logical height, clamped
  72..200. 1080 → 160 px; 800 → 120 px; 1440 → 200 (cap).
- Colon: `foreground` at 70 % (alpha via the precomputed mix over the backdrop's average at
  that spot) and raised so its center sits on the digits' center (`cap_height / 2`), since
  scootui has no `calt`. This is the one typographic detail that separates a designed clock
  from a label.
- Format: from `LC_TIME` (session user's for the lock, the system's for the greeter). 24 h
  locales show `14:07`; 12 h locales show `2:07` with **no AM/PM in the hero** (iOS and
  Sonoma do the same); config `clock.format` overrides.
- Date: above the clock in the editorial direction, below it in the centered ones. Weight 500,
  size `round(clock_px × 0.14)` (22 px at 1080), `foreground`, tracking 0, locale long form
  without year: "Tuesday, December 1" / "Dienstag, 1. Dezember".
- Ticks: one `timerfd` on `CLOCK_REALTIME`, `TFD_TIMER_ABSTIME | TFD_TIMER_CANCEL_ON_SET`,
  armed for the next minute boundary; the cancel flag catches resume from suspend, NTP jumps
  and time-zone changes, and the handler re-reads the clock and re-arms. On resume the
  first frame must already carry the right time (draw before the first commit after resume).
- Glyph cache: rasterize `0-9`, `:` and the date's glyph set once per (face, px) at map time
  into a persistent atlas (~11 × 100×130 px coverage, ~150 KB at 1080). A tick blits; damage
  is the clock's rect (and the date's at midnight). Zero allocation per tick.
- Seconds: never (one wakeup a second is not idle).
- Small outputs: below 720 logical px of height the clock drops to `H × 0.12` and the date
  merges onto one line with it ("14:07 · Tue 1 Dec") before anything else shrinks.

### 1.3 Secure password field

**Findings.** Mask by default; NN/g argues masking costs logins and recommends a show toggle,
especially on mobile ([NN/g Stop password masking](https://www.nngroup.com/articles/stop-password-masking/),
[A List Apart](https://alistapart.com/article/the-problem-with-passwords/)); SANS objects on
shoulder-surfing grounds ([SANS](https://sans.org/blog/response-to-nielsen-stop-password-masking));
a CCS 2024 study revisits the trade-off ([Password masking, CCS'24](https://faculty.cc.gatech.edu/~frankli/papers/PasswordMasking_CCS24.pdf)).
hyprlock: dots at 0.25 × field height, centered, `fade_on_empty` after 2 s, rounding −1
(capsule), outline 4, `ignore_empty_input` ([hyprlock wiki](https://wiki.hypr.land/hypr-ecosystem/user/hyprlock/)).
Sonoma's field appears on hover or typing ([MacStories](https://www.macstories.net/stories/macos-sonoma-the-macstories-review/3/));
low-vision users complained about small, moving controls at the bottom
([Apple forums](https://developer.apple.com/forums/thread/738412)). ChromeOS moved from a
carded "pod" to a rounded avatar with a subtle field
([OMG Chrome](https://www.omgchrome.com/?p=8210)). Windows 11 uses a rounded box with a solid
underline ([Windows Central](https://www.windowscentral.com/whats-new-lock-screen-windows-11)).

**scoot.**
- Shape: a capsule (the shape language: inputs are capsules). Height 48 px at 1080 (44 at
  800), width 360 (320 at 800); radius = height / 2.
- Fill: `surface` lifted by the hover step (`lift`, ≈ the 6 % field fill above) at
  `FROSTED.tint` 204/255 over the baked backdrop, composited once per state change.
  Hairline: `foreground` at `HAIRLINE` 26/255 (10 %). Lit top edge: white at `HIGHLIGHT`
  15/255 on dark looks only (linen: none, as on its other surfaces). Contact shadow: the
  look's `shadow` ("soft"), y 2, blur 8, black 25 % (dark) / ink 8 % (light).
- Mask: draw **dots as filled circles**, not the `*` glyph: diameter 8 px (`0.17 × height`),
  step 14 px, `foreground`, centered while they fit, left-aligned and scrolling once they do
  not (the oldest fade out over the first 24 px). Change `MASK_CHAR` paint only; the widget's
  secrecy model stays. Each new dot scales 0.6 → 1 over 90 ms ease-out (8×8 px of damage).
- Caret: a 2 px `accent` bar after the last dot, **solid, no blink** (a blink is two wakeups a
  second). Text selection: Ctrl+A selects all, drawn as today (accent box).
- Placeholder: PAM's prompt with the trailing ": " stripped (see §4), `dim` (4.53/4.69:1 on
  the field fill, passes 4.5).
- Rest and reveal (the first keystroke), all directions:
  - **Rest**: the field is present but quiet: fill at 40 % of its full alpha, no ring,
    placeholder shown, hairline only. Always visible and in the focus chain, so nobody hunts
    for it (Sonoma's hover-to-reveal is the anti-pattern).
  - **First keystroke** (any printable key, or Enter, or a click): the key is inserted
    **before** any animation starts, so nothing is ever dropped. The fill rises to full alpha,
    the 2 px focus ring draws, the field lifts 4 px, and the placeholder cross-fades to the
    first dot. 200 ms, the look's curve (afterglow/linen: spring, bounce 0.15). Damage: the
    field plus its shadow, ≈ 420×90 px, 12 frames at 60 Hz.
  - **Back to rest**: 30 s without input and an empty field, or Escape on an empty field.
    150 ms ease-out, no lift.
  - Reduced motion: opacity and ring only, 120 ms, no lift, no dot scale.
- Enter on an empty field: nothing happens (no PAM call, no failure, no shake).
- Escape with text: clears and zeroes the buffer. Escape on the greeter with an empty field:
  cancels the conversation and returns to the user list.
- No paste (already enforced by the type). No IME into the secret field (a password through
  an input method leaks to the IME process); the layout comes from the compositor's keymap.

### 1.4 Caps Lock and keyboard-layout indicators

**Findings.** Show the Caps Lock warning only while the password field has focus, clear it the
moment Caps Lock turns off or focus leaves ([SitePoint](https://www.sitepoint.com/better-passwords-3-caps-lock-warnings/),
[osu! issue](https://github.com/ppy/osu/issues/2234), [GNOME Web design](https://wiki.gnome.org/Apps/Web/Development/FeatureDesign/CapsLockWarning));
WordPress added a login notice in 2025 and skips it where the platform already shows one
([changeset 60988](https://core.trac.wordpress.org/changeset/60988/)). macOS shows ⇪ at the
field's trailing edge. hyprlock only recolors the outline (`capslock_color`), color alone. KDE
puts the layout switcher beside the avatar ([KDE MR 4534](https://invent.kde.org/plasma/plasma-workspace/-/merge_requests/4534)).

**scoot.**
- Caps Lock: a ⇪ glyph (16 px, `foreground`) inside the field's trailing slot, **and** the line
  "Caps Lock is on" in the message row under the field, `foreground`, weight 500. Icon plus
  text, never color alone. Shown only while the field is focused; state from
  `wl_keyboard.modifiers` (locked mask), so it is correct on the first frame, before any key.
  Appears instantly (it is information, not motion); fades out over 120 ms.
- It is a warning, not an error, so it does **not** use `urgent` (this departs from
  `dev/design/scootgreet.md`'s "in the `urgent` token"; reason: `urgent` is reserved for a
  failed attempt, and `urgent` text fails 3:1 on the backdrop anyway).
- Layout: shown only when the keymap has more than one group, as a short chip in the field's
  trailing slot before ⇪: "EN", "DE", from the group name's language (full name "English (US)"
  in the chip's tooltip and in the greeter's options row). Switching hint ("Alt+Shift") from
  the keymap options shows in the message row for 4 s after the field takes focus, once.
  Clients cannot switch the group (scootgreet.md), so the chip is a display, not a button.
- Num Lock: not shown on the lock screen (no numeric secret is typed there by default). The
  greeter shows "Num" in the chip slot only when an OTP prompt is active.

### 1.5 Failure state: shake and message

**Findings.** macOS shakes the field: community reconstructions use a 0.4–0.6 s keyframe on
x with decaying offsets (20, −20, 20, −10, 10, 0), about three oscillations
([Cocoa-dev](https://lists.apple.com/archives/Cocoa-dev/2007/Nov/msg00548.html),
[CIMGF](https://www.cimgf.com/tag/shake-window/), [gist](https://gist.github.com/coryalder/9346e476337bf051c157)).
KDE's lock shakes the field and then keeps it non-interactive for the PAM delay, which users
report as annoying ([KDE bug 498135](https://bugs.kde.org/show_bug.cgi?id=498135), dup of
489898 "Use PAM failed login timeout"). hyprlock has no shake: it turns the outline
`fail_color`, shows `$FAIL ($ATTEMPTS)`, and resets after `fail_timeout` 2000 ms with a 300 ms
transition ([hyprlock wiki](https://wiki.hypr.land/hypr-ecosystem/user/hyprlock/)). Generic
failure text that does not reveal which part was wrong is OWASP's rule
([OWASP Authentication Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html),
[WSTG account enumeration](https://owasp.org/www-project-web-security-testing-guide/stable/4-Web_Application_Security_Testing/03-Identity_Management_Testing/04-Testing_for_Account_Enumeration_and_Guessable_User_Account.html)).
WCAG 2.3.3: non-essential motion triggered by interaction must be suppressible
([Understanding 2.3.3](https://w3.org/WAI/WCAG21/Understanding/animation-from-interactions)).

**scoot.**
- Order: PAM returns failure → the buffer is zeroed → shake → message.
- Shake: the field only (avatar, name and clock stay still), horizontal,
  `x(t) = A · e^(−3.2 t/T) · sin(6π t/T)`, **A = 10 px, T = 360 ms**: three oscillations,
  peaks ≈ 10, −7, 4.5, −3, 2, settling to 0. Not the spring curve: a shake must not overshoot
  its rest. Damage: field rect + 2A wide ≈ 400×90 px, 22 frames at 60 Hz, then idle.
- During and after the shake: the field's ring turns `urgent` (4.90/4.77:1 on the field
  fill), the ⇪ slot shows a 16 px "!" in `urgent`, and the message row shows the failure text
  in `foreground` (not `urgent`: it fails on the backdrop). Focus stays in the field and the
  field accepts typing immediately: the first new key clears the error state (ring back to
  `accent`, message fades 150 ms). No timeout-based reset (hyprlock's 2 s can expire before
  the user looks).
- Reduced motion: no shake; the ring turns `urgent` and the message appears with a 120 ms
  fade. The failure is never carried by motion alone.
- No attempt counter by default (blame-adjacent noise). PAM's lockout text replaces the
  generic one **only when the account is already known**: on the lock screen, or in the
  greeter when the user was picked from a configured list. With a typed username, the greeter
  shows its own uniform text and owns the backoff and countdown, because pam_faillock's
  "account locked" confirms the account exists (amended 2026-12-01, from the scootgreet review).
- For a typed name, the lockout countdown comes **only** from the greeter's uniform backoff,
  which applies after every `auth_error` whatever its cause (a wrong password, an unknown
  user, a locked account alike). It never comes from detecting PAM's lockout text:
  pam_faillock tallies only existing accounts, so a countdown that appeared only for them
  would confirm the account exists. Whether a name was typed or picked is decided by how the
  user chose it (no list, or Other…, is typed), never by the size of the list (amended
  2026-12-01, PR #1048 review).

### 1.6 Busy state

**Findings.** Nothing under ~1 s; a looped indicator for 2–10 s; a determinate one past 10 s
([NN/g Progress indicators](https://nngroup.com/articles/progress-indicators),
[NN/g response-time limits](https://www.nngroup.com/videos/3-response-time-limits-interaction-design/)).
Delay a spinner ~300 ms so fast results never flash, and once shown keep it up ~200–400 ms
([spin-delay](https://github.com/smeijer/spin-delay), [Epic React pending flash](https://suspense.epicreact.dev/exercise/02/03),
[Productboard](https://www.productboard.com/blog/spinners-versus-skeletons-in-the-battle-of-hasting/)).
pam_unix delays about 2 s on a failure unless `nodelay`, so every wrong password waits; GNOME
tracked the login-attempt delay as a usability problem ([gnome-session #58](https://gitlab.gnome.org/GNOME/gnome-session/-/issues/58)).
hyprlock recolors the outline with `check_color` while waiting.

**scoot.**
- On Enter: the field's ring goes to `dim` at once (the press registered: instant
  acknowledgement, no motion). Typing is held (not dropped) until PAM answers.
- At +300 ms with no answer: a 16 px arc spinner (3 px stroke, `accent`, 270° arc) replaces the
  ⇪ slot, plus "Unlocking…" / "Signing in…" in the message row. Spinner at **30 fps**, one
  revolution per 900 ms: 20×20 px of damage per frame. Minimum on-screen time 400 ms (a failure
  that arrives earlier waits for it, then shakes).
- At +10 s: the spinner stops (static arc) and the text becomes "Still checking…". Animation
  is bounded even when PAM hangs.
- Waits that belong to the user (fingerprint, a security key touch): no spinner. A static glyph
  and PAM's info text ("Place your finger on the reader"); the screen is idle, so it costs
  nothing.
- Success: the lock is destroyed at once (`unlock_and_destroy`); **no exit fade** on the CPU
  tier (a full-output fade is 9+ full-screen blends; snappy wins). The greeter likewise exits
  the moment `start_session` succeeds.
- Reduced motion: no spinner, just the static text.

### 1.7 Focus chain and keyboard-only navigation

**Findings.** WCAG 2.4.7 (AA) needs a visible focus indicator
([Understanding 2.4.7](https://www.w3.org/WAI/WCAG22/Understanding/focus-visible)); 2.4.13
(AAA) asks for an indicator at least as large as a 2 CSS px perimeter of the control with 3:1
between focused and unfocused pixels ([Understanding 2.4.13](https://www.w3.org/WAI/WCAG22/Understanding/focus-appearance),
[Sara Soueidan](https://sarasoueidan.com/blog/focus-indicators/)). 1.4.11 needs 3:1 for UI
component boundaries against adjacent colors ([Understanding 1.4.11](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast)).

**scoot.**
- Ring: **2 px `accent`, offset 2 px outside the control** (a 2 px gap of the control's fill
  between), radius = control radius + 4, concentric. Because `accent` fails 3:1 on the scrimmed
  afterglow backdrop (worst 1.94), the ring gets a **1 px `background` halo at 60 % outside it**
  (a two-tone ring), so it holds 3:1 against any wallpaper. On a control's own fill the ring is
  6.3:1 or better. This meets 2.4.13 (AAA) by construction: the ring is the full 2 px perimeter
  and changes those pixels by far more than 3:1.
- Ring glow (`lab.ring-glow` 0.35, the "lit ring" signature): on the password field only, a
  6 px soft bloom of `accent` at 35 % outside the ring, rendered once per focus change.
- Order: lock: field → (Switch user, when the greeter is reachable) → nothing else. Greeter:
  user list → field → session chip → Suspend → Restart → Shut down → back to the list.
  Initial focus: the field (lock) / the field of the preselected user (greeter).
- Keys: Tab / Shift+Tab move; Up/Down change the user in the list and the session in its
  popup; Enter activates; Escape backs out one level (popup → field → user list); Space
  activates buttons. Type-ahead in the user list: letters jump to the next matching name.
  Any printable key while focus is off the field moves focus to the field and inserts the key
  (greeter: only while a user is chosen).
- When the ring shows: the field is ringed whenever it is active (it is the focus by
  default); buttons show the ring only
  after keyboard navigation (pointer hover uses the `HOVER` state fill instead).
- Hit targets: at least 40×40 px for icon buttons (Fitts on a TV-distance screen, and WCAG 2.5.8
  minimum 24 px is cleared with room).

### 1.8 Buttons and icon buttons

**scoot.** Two kinds only:
- **Icon button** (power, switch user, back): a 40 px circle, `surface` at `FROSTED.tint`,
  hairline 10 %, lit top edge on dark looks, 20 px glyph in `foreground`. Hover: `lift`
  (`HOVER` 20/255). Pressed: `PRESSED` 56/255, glyph scale 0.96 for 80 ms. Label in a tooltip
  and, on keyboard focus, as a text label under the button (no hover-only meaning).
- **Text button** (confirm rows): height 40 px (amended 2026-12-01: the auth kit's `BUTTON_HEIGHT`,
  #1048, supersedes the first 36 px), radius `CONTROL_RADIUS` 7, pad 16 px, label
  weight 500. Default action: `surface` fill. Destructive action: `urgent` fill with
  `accent-fg`-like text chosen for 4.5:1 (afterglow: `#141615` on `#ff5f6d` = 6.2:1; linen
  white on `#c0392b` = 5.4:1).
- No ghost buttons directly on the wallpaper (their glyph contrast would depend on the photo).

### 1.9 User / avatar picker (greeter)

**Findings.** GDM lists users and shows the session gear only after a user is chosen
([GNOME bug 634811](https://bugzilla.gnome.org/show_bug.cgi?id=634811)). ChromeOS shows an
avatar and name above the field, and can hide usernames and photos for a generic sign-in
([Chromebook help](https://support.google.com/chromebook/answer/1059258?hl=en-GB)). KDE: the
user list should always fit the frame ([KDE bug 444924](https://bugs.kde.org/show_bug.cgi?id=444924)).
Sonoma's small moving avatars drew low-vision complaints ([Apple forums](https://developer.apple.com/forums/thread/738412)).

**scoot.**
- Avatar: a circle, 64 px for the chosen user, 40 px in the list. Image from
  `/var/lib/AccountsService/icons/<user>` (scootgreet.md), scaled once, cropped to the circle.
  **Fallback: initials tile** in the user's own OKLCH hue: `app_color(username)` ("one app,
  one color" becomes "one user, one color"), the first grapheme of the full name (two for
  "First Last"), Inter 600 at 0.40 × diameter, text color chosen by `app_color`'s readable
  lightness search for 4.5:1.
- Name: full name (GECOS first field) in `foreground` 500 at 20 px; the username only when
  the full name is empty, or under it in `dim` 13 px when two users share a full name.
- 1 user: no list; the avatar and name sit above the field.
- 2–5 users: a vertical list (editorial direction: in the text column; centered direction: a
  row of 40 px avatars above the name). Row 56 px, `ROW_RADIUS` 8, inset `ROW_INSET` 6; the
  chosen row has the `SELECTED` fill plus the user's hue wash (`WASH_ALPHA` 56 over 58 %), the
  same as the launcher's selected row.
- 6+ users: the list shows 5 rows and scrolls, with 24 px fade masks at the clipped edge, plus
  type-ahead. "Other…" is always the last row (NSS-only users type their name there).
- Last user preselected and the field focused at once, so the common path is: type password,
  Enter.

### 1.10 Session picker (greeter)

**Findings.** GDM hides the session behind a gear at the bottom right, shown only after a user
is selected, and it has a long history of vanishing or not persisting
([Launchpad 2019983](https://bugs.edge.launchpad.net/bugs/2019983), [Launchpad 1876150](https://bugs.launchpad.net/ubuntu/+source/gdm3/+bug/1876150),
[GNOME bug 684516](https://bugzilla.gnome.org/show_bug.cgi?id=684516)). SDDM Breeze puts it in a
row with the keyboard layout ([KDE MR 4534](https://invent.kde.org/plasma/plasma-workspace/-/merge_requests/4534)).

**scoot.**
- A quiet chip directly under the field, left-aligned to it: "scoot ▾" (session `Name`),
  `dim` text 13 px on a `surface` capsule at 60 %, height 28. Shown **only when more than one
  session is installed**; otherwise nothing (no dead control).
- Activating it opens a popup in the bar-popup language (`PAD_COMPACT` 8, rows radius 8 inset
  6, `SELECTED` fill on the current), opening upward if it would cross the power row.
  Up/Down cycles without opening when the chip has focus.
- The choice is remembered per user (scootgreet.md) and does not reset after a wrong password
  (a GDM bug to not repeat).
- "No sessions installed": the chip reads that, in `foreground`, with the searched directories
  in its tooltip; Login falls back as scootgreet.md says.

### 1.11 Power actions and confirm

**Findings.** Default focus goes to the safe option; never make the destructive one the
Enter default ([NN/g confirmation dialogs](https://www.nngroup.com/articles/confirmation-dialog/),
[NN/g proximity of consequential options](https://www.nngroup.com/articles/proximity-consequential-options/),
[Microsoft confirmations](https://learn.microsoft.com/en-ie/Windows/Win32/uxguide/mess-confirm),
[Smashing](https://www.smashingmagazine.com/2024/09/how-manage-dangerous-actions-user-interfaces)).
GNOME's in-session dialog counts down 60 s and then acts ("The system will power off
automatically in 60 seconds") ([Launchpad 1782425](https://bugs.launchpad.net/ubuntu/+source/gnome-settings-daemon/+bug/1782425),
[GNOME design history](https://wiki.gnome.org/Design/OS/SystemStopRestart/History)).
scootbar's power menu arms a row ("Reboot? Click again") and performs on a second click within
5 s (`crates/scootbar/src/modules/power/mod.rs:117,531`).

**scoot.**
- Where: greeter only, bottom-right corner, 3 icon buttons (Suspend, Restart, Shut down),
  `GAP`-aligned 24 px from the edges, 12 px apart. Shown per logind `Can*` (scootgreet.md).
  The lock screen shows **no** power row (see Decisions).
- Suspend: no confirm (harmless, instantly reversible).
- Restart / Shut down: **inline confirm**, no modal. The power row is replaced in place (150 ms
  cross-fade) by: "Shut down now?" [Cancel] [Shut down]. **Cancel has focus.** Escape
  cancels. An activation within 400 ms of arming is ignored (a double click or double Enter
  never carries through). No input for 10 s reverts to the row; it never auto-executes (at a
  login screen nothing is waiting on a countdown, so GNOME's 60 s auto-action buys nothing).
- If logind reports `challenge` or the call fails: the message row says so in plain words (§4).
- Consistency: scootbar says "Reboot"; this brief recommends "Restart" (macOS, Windows and
  GNOME all say Restart). Change both in the same PR, or keep "Reboot" in both; never two words.

### 1.12 Reduced motion, high contrast, text scale

- Reduced motion source: the `reduced-motion` setting from `scootui-polish-gaps.md` §3.6
  (session `[animation] reduce`, look `effects.motion = "reduced"`, the portal key via
  `scoot look auto --follow-portal`). The greeter reads its own config key. Rule, everywhere:
  spatial travel snaps, opacity and color fade ≤ 120–150 ms, no shake, no spinner, no dot scale.
- High contrast (scootgreet.md option): no scrim gradient (flat `background` at 85 %), rings
  3 px, hairlines 30 %, no glow, `dim` replaced by `foreground`.
- `text-scale` 1.0–2.0 multiplies every size here; the layout reflows (the editorial column
  widens to 44 % of the output, then falls back to centered).

---

## 2. Layout directions

All three share the components, sizes and motion above. Measurements are logical px. Costs
are relative: the backdrop is baked once in all three; "per interaction" is damage per frame.

### Direction A: Calm card

A frosted card centered on the output, holding avatar, name and field; clock above it. The
familiar macOS/GDM grammar, done with scoot's surface language.

```
1920×1080
+----------------------------------------------------------------------------------+
|                                                                                  |
|                                     14:07                    (clock 160, y 22%)  |
|                              Tuesday, December 1                                 |
|                                                                                  |
|                    +----------------------------------+                          |
|                    |              ( AR )              |  card 440×300, radius    |
|                    |            Alex Rivera          |  = look radius (16),     |
|                    |   ( ••••••••               ⇪ )   |  FROSTED, hairline,      |
|                    |        Caps Lock is on           |  lit top edge, soft      |
|                    +----------------------------------+  shadow                  |
|                                                                                  |
|                                                              (greeter: power)    |
+----------------------------------------------------------------------------------+
```
- 1280×800: clock 120 at y 18 %, card 400×280.
- Cost: the card is 440×300 = 132 k px composited over the backdrop once; first keystroke
  animates only the field (~38 k px × 12 frames). Highest of the three per state change, still
  small.
- Verdict: safe, readable, familiar. Reads as "nice GDM". Not ahead.

### Direction B: Hero clock

No card. The clock is the hero at the upper-middle; under it the avatar, name and the quiet
field. On the first keystroke the field rises into its full state; nothing else moves (the
clock never moves, so its large rect is never re-damaged by interaction).

```
1920×1080
+----------------------------------------------------------------------------------+
|                                                                                  |
|                               Tuesday, December 1                    (22, y 24%)  |
|                                                                                  |
|                               1 4 : 0 7                (clock 160 Inter Display, |
|                                                         300, glow behind)       |
|                                                                                  |
|                                                                                  |
|                                     ( AR )            (avatar 64, y 64%)         |
|                                  Alex Rivera                                    |
|                          ( ••••••••               ⇪ )  (field 360×48)            |
|                                Caps Lock is on          (message row 20)         |
|                                                                                  |
+----------------------------------------------------------------------------------+
```
- 1280×800: date y 22 %, clock 120, avatar 56 at y 62 %, field 320×44.
- Cost: lowest per interaction (field only, ~38 k px × 12 frames on reveal, 22 frames on a
  failure). Clock tick: one 560×170 rect per minute.
- Verdict: macOS users feel at home (Sonoma/iOS put the clock first); the field being visible
  and centered fixes Sonoma's hidden bottom field. Calm, strong. A scrim that is uniform
  across the center (the text sits in the middle, so the subject gets dimmed too).

### Direction C: Editorial, composition-aware (recommended)

The text column sits in the third opposite the wallpaper's subject (the look's `composition`:
afterglow, linen, hearth = right → text left; frostline, sumi = left → text right; nocturne,
graphite = center/none → falls back to B). The subject stays vivid under a lighter scrim; the
date, clock, user and field stack on one left edge like a magazine cover. This is the lock
screen "composed for the layout", the way `LOOKS.md` composes every wallpaper for the strip.

```
1920×1080 (afterglow: subject right)
+----------------------------------------------------------------------------------+
|                                                                                  |
|                                                          .-""-.                  |
|                                                         ( sun  )  subject third, |
|                                                          '-..-'   scrim α 0.25   |
|                                                                                  |
|   TUESDAY, DECEMBER 1                  (date 13, 600, +0.08em caps, y 46%)        |
|   14:07                                (clock 160, baseline y 62%, glow behind)  |
|                                                                                  |
|   ( AR )  Alex Rivera                 (avatar 40 + name 20, y 70%)              |
|   ( ••••••••                ⇪ )        (field 360×48, y 76%)                     |
|   Caps Lock is on                      (message row, y 82%)                      |
|                                                                                  |
|   x = 152 (8% of width, on the 8 px step)                                        |
+----------------------------------------------------------------------------------+
```
```
1280×800
+------------------------------------------------------------+
|                                                 .-""-.     |
|                                                ( sun  )    |
|  TUESDAY, DECEMBER 1          (y 42%)            '-..-'    |
|  14:07                        (clock 120, base y 58%)      |
|                                                            |
|  ( AR ) Alex Rivera          (y 67%)                      |
|  ( ••••••            ⇪ )      (field 320×44, y 74%)        |
|  Caps Lock is on                                           |
|  x = 104                                                   |
+------------------------------------------------------------+
```
- The date in small caps above the clock is the editorial "kicker"; it is the only place
  letter-spacing opens up (+0.08 em, weight 600, `foreground` at 80 %).
- The scrim gradient runs α 0.55 (text side) → 0.25 (subject side) on dark looks: measured,
  the text column holds 6.0:1 for `foreground` on afterglow at 0.55.
- Portrait or narrow outputs (aspect < 1.25) and `text-scale` > 1.5: fall back to B.
- Cost: same as B per interaction; the bake does one gradient scrim instead of a flat one
  (same single pass). Zero idle.
- Why it is recommended: it is the one direction no reference does (macOS, GNOME, Windows and
  hyprlock all center), it is scoot's own signature (subject in its third, one left edge like
  the strip's columns), it keeps the look's wallpaper as the hero beside the type, and it
  costs nothing more than B. Mac users still find a big clock and an obvious field; Hyprland
  and Omarchy users see a composed screen instead of a config of widgets.
- Risk to check in the lab: on ultrawide (3440) the column at 8 % can feel stranded; cap
  `x` at 240 and widen nothing else.

**How the clock and the field relate (B and C).** One left (or center) axis, one type ramp:
kicker 13 → name 20 → date 22 → clock 160, ratios near 1.6. The field is the only filled
surface on the screen, so the eye lands on it; the clock is the only large element, so it
reads from across the room. The glow sits behind the clock, not the field: light comes from the
time, focus comes from the ring.

### Greeter in the same grammar (recommended direction C)

```
1920×1080
+----------------------------------------------------------------------------------+
|                                                              .-""-.              |
|   TUESDAY, DECEMBER 1                                       ( sun  )             |
|   14:07                                                      '-..-'              |
|                                                                                  |
|   +-------------------------------+   user list, rows 56, radius 8               |
|   | (AR) Alex Rivera          ✓  |   selected: SELECTED fill + user-hue wash    |
|   | (AL) Ada Lovelace             |                                              |
|   | (+)  Other…                   |                                              |
|   +-------------------------------+                                              |
|   ( ••••••••                ⇪ )        field 360×48                              |
|   [ scoot ▾ ]   Caps Lock is on        session chip (only if >1) + message       |
|                                                                                  |
|                                                         ( ⏾ )  ( ↻ )  ( ⏻ )      |
+----------------------------------------------------------------------------------+
```
- One user: no list; the lock's `( AR ) Name` row instead, so lock and greeter look alike.
- Power row bottom-right, 24 px from both edges (in the subject's third on purpose: far from
  the field, Fitts makes it deliberate).
- 1280×800: list max 4 rows visible, clock 120; power row unchanged.

### Multi-output

- **Lock** (`ext-session-lock-v1`, one surface per output): the primary output (config
  `lock.output`, else the output the pointer is on, else the first) carries the full
  composition. Every other output shows its own baked backdrop, scrim and glow, plus the date
  and clock only (same rules, sized from that output's height); no field. A click or key on a
  secondary output moves the field there (one relayout, no animation), so a dead or switched-off
  primary never hides the field.
- **Greeter**: as scootgreet.md: card on one output, others get the backdrop. Recommendation:
  others also get the clock (one extra minute tick per output, a few k px), so a multi-monitor
  login screen does not look broken.
- Every output's clock ticks off the same `timerfd`.

---

## 3. Decisions

| Question | Recommendation | Reason |
|---|---|---|
| Reveal (show password) toggle | **No, on both screens.** No config either in v1 | Lock screens are used in shared spaces where shoulder-surfing is the threat; the user types this password daily (low typo cost, cheap retry); Caps Lock and the layout chip remove the two common typo causes. NN/g's case targets sign-up and mobile entry |
| User picker on the lock screen | **No.** The locked user's avatar and name only; "Switch user" only when a greeter is reachable | The lock unlocks one session; a list implies other users could unlock it |
| Shake on failure | **Yes**, 360 ms, 10 px, three damped oscillations, field only; none under reduced motion | Mac users expect it and it is instant feedback; ring + message carry the meaning so motion is never the only signal |
| Confirm style for power | **Inline confirm**, Cancel focused, no countdown, revert after 10 s; Suspend unconfirmed | No modal stacking on a login screen; safe default; a countdown that acts is wrong when nobody is there |
| Power on the lock screen | **None by default** (config can add Suspend) | Restart from a lock kills the locked user's unsaved work; the hardware button and logind already cover it |
| 12/24 h default | **Follow `LC_TIME`**; 12 h hero clock drops AM/PM | Respect the locale; iOS and Sonoma drop the suffix and the date anchors the day |
| Username or full name | **Full name**; username only when the full name is empty or duplicated | People recognize their name; usernames are system detail |
| Caps Lock placement | **⇪ inside the field's trailing edge + "Caps Lock is on" under it**, focused field only, not `urgent` | Icon and text where the eyes are; `urgent` is for failures and fails contrast on the backdrop |
| Field visible at rest | **Yes, quiet** (40 % fill), full on first key | Sonoma's hidden field is a discoverability and low-vision failure; the quiet state keeps the screen calm |
| Dots vs no length feedback | **Dots** (circles), scrolling when long | Typo feedback; the length leak is small next to the screen already showing the user |
| Exit animation on unlock | **None** on the CPU tier | Snappy beats a full-screen fade; the session is right underneath |
| Entry animation on lock | **None** | Content must be covered on the first frame |
| Clock seconds | **Never** | Zero idle wakeups |
| Caret blink | **Never** (solid caret) | Zero idle wakeups |
| Attempt counter | **Hidden**; PAM lockout text shown only when the account is already known (lock screen, picked user) | Counting failures reads as blame and adds noise |
| Layout direction | **C (editorial, composition-aware)**, B as its fallback | Scoot's own signature at B's cost |

---

## 4. Strings

English v1 (scootgreet.md); PAM's own text arrives localized and is shown verbatim.

| Situation | String |
|---|---|
| Field placeholder (lock and greeter, from PAM "Password: ") | `Password` |
| PAM prompt with another text | PAM's text, trailing `:`/space stripped (`Verification code`) |
| Rest hint under the field on the lock, before any key (dim) | `Type your password to unlock` |
| Auth failure, lock | `That password didn't work. Try again.` |
| Auth failure, greeter (user chosen from the list) | `That password didn't work. Try again.` |
| Auth failure, greeter after "Other…" (typed username) | `That username and password didn't match. Try again.` |
| OTP failure | `That code didn't work. Try again.` |
| Other PAM error with no text | `Couldn't sign in. Try again.` |
| Lockout (pam_faillock, verbatim only when the account is known: lock screen or a picked user) | e.g. `Account temporarily locked due to 3 failed logins (10 minutes left to unlock)` ([pam_faillock(8)](https://man7.org/linux/man-pages/man8/pam_faillock.8.html)) |
| Lockout, when scoot formats it itself (always for a typed username) | `Too many attempts. Try again in 10 minutes.` |
| Caps Lock | `Caps Lock is on` |
| Layout hint (first focus, 4 s) | `Layout: English (US) · Alt+Shift to switch` |
| Busy, lock (after 300 ms) | `Unlocking…` |
| Busy, greeter | `Signing in…` |
| Busy past 10 s | `Still checking…` |
| Fingerprint wait (PAM info, else) | `Place your finger on the reader` |
| Empty Enter | (nothing) |
| Session chip, none installed | `No sessions installed` |
| User list last row | `Other…` |
| Username field placeholder after Other… | `Username` |
| Power, buttons (tooltips and focus labels) | `Suspend`, `Restart`, `Shut down` |
| Restart confirm | `Restart now?` [`Cancel`] [`Restart`] |
| Shut down confirm | `Shut down now?` [`Cancel`] [`Shut down`] |
| Power refused by logind | `Can't shut down right now. Another session is blocking it.` / `Can't restart right now…` |
| Power not offered (tooltip) | `Not available on this system` |
| Switch user (lock, when offered) | `Switch user` |

Wording rules: sentence case, no "error", no "invalid", no "you entered", no exclamation
marks, one sentence plus "Try again." where retry helps.

---

## 5. Motion table

| Event | Duration | Curve | Damage | Reduced motion |
|---|---|---|---|---|
| Field rest → active (first key) | 200 ms | look curve (spring, bounce 0.15) | field + shadow ≈ 420×90 | 120 ms opacity + ring |
| Field active → rest (30 s idle) | 150 ms | ease-out | same | 120 ms opacity |
| New dot | 90 ms | ease-out, scale 0.6→1 | 8×8 | instant |
| Failure shake | 360 ms | damped sine, A 10, 3 osc | ≈ 400×90 | none (ring + message, 120 ms fade) |
| Message in / out | 150 / 120 ms | ease-out, opacity | message row | 120 ms |
| Spinner (after 300 ms, ≤ 10 s) | 900 ms/rev at 30 fps | linear | 20×20 | static text |
| Power row ↔ confirm | 150 ms | ease-out, cross-fade | power row rect | instant |
| Session popup open | 160 ms | look curve, 4 px rise | popup rect | 120 ms opacity |
| Clock tick | — | — | clock rect, once a minute | — |
| Lock in / unlock out | 0 | — | — | — |

Exits are shorter than entries (`polish-gaps` "exit < enter"). Every animation ends; nothing
loops while idle.

---

## 6. What changes in the lab (Lab == native)

- Replace `lab/src/scene/Lock.vue` with direction C (and B as a toggle), drawing the baked
  scrim gradient, the accent glow, the field states (rest, active, Caps Lock, busy, failure),
  and a `lab.setLockState(...)` hook for screenshots; add a `Greet.vue` scene with the user list,
  session chip and power confirm.
- Tokens to add to the twins (`surface.ts` / `surface.rs`): `FIELD_HEIGHT` 48, `FIELD_WIDTH`
  360, `ICON_BUTTON` 40, `AVATAR` 64/40, `SHAKE` {amp 10, ms 360, osc 3}, `BUSY_DELAY_MS` 300,
  `BUSY_MIN_MS` 400, `CLOCK_SCALE` 0.15, scrim α pairs per polarity, a glow alpha per
  polarity (landed as `GLOW_DARK` 51 / `GLOW_LIGHT` 28, superseding the first 26/15; see §1.1).
- `fidelity.ts`: list the display face (`opsz` static file needed), the hand-placed colon, and
  the scrim solver as native items; the lab's CSS blur remains a `LAB_APPROXIMATIONS` entry
  (native uses scootbg's baked image).
- Judge it as the default product: a full-screen default screenshot of lock and greeter in
  afterglow and linen, lab and native side by side, at 1920×1080 and 1280×800.
