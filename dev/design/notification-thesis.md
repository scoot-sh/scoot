# Notifications in scoot: design thesis

Written 2026-11-29, before the next card (design-push item 2b). It says what a
scoot notification is, the visual baseline every mock starts from, and the
checklist each mock is judged against. The implementation record is in
[scootnotify.md](scootnotify.md); the research behind the card is in
[rune-notify.md](../research/design-push-2026-11/rune-notify.md).

## The thesis

A standalone daemon (Hokum, mako, dunst) knows a notification as a bus
message: a name, some text, an icon. It cannot know where that message came
from on screen, because it is not the thing that put windows on screen.

**scootnotify runs beside the compositor that placed every window, so a scoot
notification is spatial and live.**

- **Spatial.** A card knows which window, and so which column, sent it. A
  click on its body brings that column into view and focuses the window, the
  way a click on a bar's taskbar entry would. An agent or a build script that
  sent `notify-send` from a terminal gets its terminal back, with no default
  action registered and no portal in between. Later: the bar's minimap marks
  the column a card points at, and a card enters from the bell it will
  collapse into.
- **Live.** A card is a view of something still happening. A build or test
  run updates one card in place (progress, then the result), with no restack
  and no second card. The card that said "Compiling 212 of 336" becomes the
  card that says "Build finished". Nothing about this needs a new protocol:
  `replaces_id` and the `value` hint already carry it, and the card is drawn
  to make the update read as the same object changing.
- **Urgency is the compositor's business.** Low urgency never interrupts: it
  goes straight to the center. Normal urgency shows and expires into the
  center. Critical stays until handled and is the only tier allowed color,
  ring and glow at once.
- **Depth and glow come from the look.** The card's shadow, lit edge and
  accent wash are look tokens, the same tokens that draw the bar and the
  windows, so a card belongs to the desktop it lands on instead of floating
  above it in a daemon's own theme.

What stays from Hokum, which the user loves: calm, soft, generous spacing,
a legible header-first hierarchy, quiet dark cards, a per-app color. scoot
takes that further. It does not try to look different from Hokum.

## Visual baseline

Every direction starts from all five:

1. **Hokum's spacing and calm**: 14 to 16 px padding, a 20 px header row, a
   13 px summary at a medium weight (550) over a body in `dim`, and no more
   than two filled surfaces per card.
2. **Per-app color is the primary identity cue**: the OKLCH accent
   (contrast-searched per look) drives the tile, a soft wash at the card's
   top edge and the first button's fill. It never carries meaning alone.
3. **Progress and urgency are first-class**: a progress bar is part of the
   card's anatomy, not an add-on, and critical has its own treatment (ring,
   tile glyph, never expiring).
4. **Relative time, de-duplicated**: "now", "2m", "1h", then the clock
   time. Two cards with the same label show it once.
5. **Depth so panels float**: a contact shadow plus a wider ambient one, and
   a one-pixel lit top edge on dark looks.

## Presentation versus semantics

Web toasts (Sonner, Primer, Red Hat, Maersk) are in-app feedback on the
user's own action. scoot notifications are system notifications. scoot
borrows toast **presentation**: a stack that collapses into a deck,
hover pauses expiry, the number on screen capped at about three with the
rest summarized, motion on the same spring as the rest of the desktop. It
keeps notification **semantics**: nothing is lost on timeout (an expired card
lands in the center), cards come from any app, actions are real
`ActionInvoked` calls, the center groups by app, and do-not-disturb holds
cards and summarizes them.

## Checklist (platform guidelines and UX research)

Every mock and the native card is checked against these. Sources:
GNOME HIG, Notifications
(<https://developer.gnome.org/hig/patterns/feedback/notifications.html>);
Apple HIG, Notifications
(<https://developer.apple.com/design/human-interface-guidelines/notifications>);
Microsoft, Toast content and UX guidance
(<https://learn.microsoft.com/windows/apps/design/shell/tiles-and-notifications/toast-ux-guidance>);
Material 3, Snackbar
(<https://m3.material.io/components/snackbar/guidelines>);
Sonner (<https://sonner.emilkowal.ski/>) and Primer, Toast
(<https://primer.style/>) for presentation; WCAG 2.2 SC 1.4.1, 1.4.3,
2.2.1, 2.3.3, 4.1.3 for accessibility.

| # | Rule | How scoot meets it |
|---|---|---|
| 1 | Ignorable by default: never steal focus or block | The stack is a layer surface with `keyboard_interactivity: none`; it never takes the keyboard. It sits in a corner away from the focused column's content, with `exclusive_zone = 0`. |
| 2 | Urgency tiers with proportionate treatment | Low goes straight to the center (`low_urgency = "center"`, the default). Normal shows and expires into the center. Critical persists (no timeout unless the client set one), has the urgent ring and a "!" tile, and shows through DND (`dnd_allows_critical`). |
| 3 | Clear intent at a glance | Header says who (tile, app) and when; the first content line is the summary at a medium weight; the body is capped; buttons only for real actions. |
| 4 | Predictable click | Body click: the app's `default` action if it has one, else focus the source window, else dismiss. At most four buttons drawn, and the design aims at two. Close and right click always dismiss. |
| 5 | Grouping and coalescing | `replaces_id` updates the card in place (no restack, the morph). The center groups by app. |
| 6 | User control | Per-app clear in the center; rules (`[[rule]]`, `hide`, `urgency`) for mute; DND holds and the center summarizes what it held. |
| 7 | Accessibility | Urgency is never color alone (the "!" tile glyph and the ring width both change); every ink is contrast-checked per look (4.5:1 text, 3:1 tile); motion follows the look's `motion = "none"`; keyboard reach goes through the center and `scootnotify msg` binds; no screen-reader path exists yet on Wayland layer surfaces (stated, not claimed). |

Toast-specific rules, for the deck: pause every card's expiry while the
pointer is anywhere on the stack (WCAG 2.2.1); cap visible cards at three and
summarize the rest; merge repeats (`replaces_id`); never cover the focused
window's primary UI (corner placement, margins from the bar).

## Two tests for every direction

1. **Keeps Hokum's feel**: calm, soft, generous, header-first, quiet dark
   cards.
2. **Could not be mistaken for Hokum**, because it does something only a
   compositor can: it knows the source window, it treats urgency at the
   compositor level, or it draws from the desktop's own look.

## Directions

See the PR for the three lab mocks, their scores against the checklist and
the two tests, and the pick. The pick is recorded in
[scootnotify.md](scootnotify.md#behavior-on-screen) once it ships.

## Not in this round

Filed as backlog entries rather than built here:

- the bar's minimap marking the column a card points at
  (`docs/scootbar/backlog/notify-origin-minimap.md`);
- cards entering from and collapsing into the bar's bell
  (`docs/scootbar/backlog/notify-bell-motion.md`);
- frosted card backdrops over a preblurred wallpaper, sharing one blur path
  with the picker and window glass
  (`docs/scootbar/backlog/notify-frosted-backdrop.md`).
