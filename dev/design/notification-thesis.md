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

Inspiration, not a template: Hokum's feel, taken further. What it lends is
a mood (calm, soft, generous spacing, quiet cards, a color per app). What
is scoot's own is everything above: the card leads back to its window,
updates in place, follows the desktop's look and treats urgency as the
compositor's call.

## Principles every direction is held to

Two standing rules from the user (2026-11-29), shared with the rest of the
desktop (`CLAUDE.md`, Vision):

- **The default is the product.** "Out of the box, with zero settings
  touched, the whole desktop — windows, bar, menu/launcher, notifications,
  center, toasts, pickers — must look incredible TOGETHER. Everything stays
  flexible and overridable, but the default is the product." A card is
  judged on a full-desktop default screenshot (windows, the bar, the stack,
  the center, the launcher), not alone.
- **Lab == native.** The lab's mocks and tokens and the native crates
  change in the same PR; `lab/src/fidelity.ts` names any remaining
  difference.

What makes the family read as one: one app color everywhere the app
appears (`scoot_look::app_color`, wrapped by `scootui::app_color`: the
card's tile and wash, the center's groups, the launcher's tiles and
selected row), and one surface language (`scootui::surface`: the 8 px
step, 16 px floating pad, radii, the hover lift, the wash, the frosted
backdrop token).

## Visual baseline

Every direction starts from all five:

1. **Calm spacing**: 16 px padding, a 13 px summary at a medium weight
   (550) over a body in `dim`, and no more than two filled surfaces per
   card. 16 px is two of scoot's 8 px spacing steps (the bar and the
   launcher pad by one): a card is read in a glance from the corner of the
   eye, so it gets the wider step, and 16 px keeps the tile's halo (16 px
   blur pulled in 4 px, so about 12 px past the tile) inside the card. 550
   sits between the body's 400 and the 700 of the bold runs inside a body
   (`<b>` markup): the summary leads the body at a glance, and a bold word
   in the body still reads as emphasis instead of matching the title.
2. **Per-app color is the primary identity cue**: the OKLCH accent
   (contrast-searched per look) drives the tile, a faint wash across the
   card's left and the first button's fill. It never carries meaning alone.
3. **Progress and urgency are first-class**: a progress bar is part of the
   card's anatomy, not an add-on, and critical has its own treatment (ring,
   a "!" on the tile or its badge, never expiring).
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
| 2 | Urgency tiers with proportionate treatment | Low goes straight to the center (`low_urgency = "center"`, the default). Normal shows and expires into the center. Critical persists (no timeout unless the client set one), has the urgent ring and a "!" (the tile, or a badge on its icon), and shows through DND (`dnd_allows_critical`). |
| 3 | Clear intent at a glance | The tile and the app's color say who; the first line is the summary at a medium weight; the body is capped; the meta line says the app and when; buttons only for real actions. |
| 4 | Predictable click | Body click goes: focus the source window, then the app's `default` action, else close. Hover says so ("Go to app →") and shows the close button. At most four buttons drawn, and the design aims at two. Close and right click always dismiss. |
| 5 | Grouping and coalescing | `replaces_id` updates the card in place (no restack, the morph). The center groups by app. |
| 6 | User control | Per-app clear in the center; rules (`[[rule]]`, `hide`, `urgency`) for mute; DND holds and the center summarizes what it held. |
| 7 | Accessibility | Urgency is never color alone: a critical card always shows a "!", as the tile's letter when no icon decodes and as a badge on the icon's corner when one does (the badge disc is checked at 3:1 on the card and the "!" at 4.5:1 on it, per look); its ring changes color to `urgent`, not width; every ink is contrast-checked per look (4.5:1 text, 3:1 tile); motion follows the look's `motion = "none"`; keyboard reach goes through the center and `scootnotify msg` binds; no screen-reader path exists yet on Wayland layer surfaces (stated, not claimed). |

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

## Directions (lab, 2026-11-29)

Three mocks in the lab (`lab.notify-direction`), each in afterglow and
linen, posted beside Hokum's own image, with the samples above (a build
updating in place, a compositor screenshot event, an agent waiting on its
column, a critical battery).

| Direction | Keeps the feel | Not Hokum | Checklist |
|---|---|---|---|
| **List**: the header-first card plus the wash, medium title, image, lit edge, relative de-duplicated times | yes | weak: reads as Hokum with a wash | 1, 3, 7 met; 2 and 5 only through behavior; tall stacks cover more of the screen |
| **Deck**: the list's card, collapsed into a depth stack that fans out on hover; critical breaks out | yes, calmer: one card's worth of screen | partly: the deck is a toast idea, the critical breakout is the compositor's urgency | 1, 2, 3, 6 met; hover pauses every card (WCAG 2.2.1); at most three in the stack |
| **Spatial**: the list's card naming the column its window sits in, a live marker on the updating card | yes | yes: only a compositor knows the column | 3, 4 and 5 met best; busiest header |

### Decision: Wash (the user, 2026-11-29)

After the three lab mocks and a review of the native frames, the user
chose a fourth direction, **Wash**, from a sketch of five more ideas
(wash, tether, capsules, frost, deck):

- **No header row and no hairline.** The header row was the part that read
  most like Hokum.
- **App identity is color first**: a 36 px tile at the left with a soft
  halo of the app's color (16 px blur pulled in 4 px, 75%; quieter on light
  looks), and a faint wash of that color across the card's left (22% at
  the edge, gone 58% across). The wash stays faint so many apps at once do
  not turn the stack into confetti; every ink is contrast-checked against
  the washed fill in every shipped look. Hues must read apart: common apps
  have hand-picked hues (foot pink, scoot violet, claude orange; a hash
  alone put those three within 30° of each other), all on twelve 30° steps
  (15°, 45°, ... 345°). Unknown apps land on the same steps, so an unknown
  app shares a listed app's exact color or sits 30° or more from it, never
  a near miss. Chroma 0.14.
- **An image takes its own column** at the right of the text (summary to
  buttons): the buttons follow the body by the usual gap with or without
  one, and the card is as tall as the taller of the two.
- **Order: title, body, then one quiet meta line**, "app · now".
- **Generous spacing**: 16 px padding, 12 px between cards, 400 px wide.
- **Go versus dismiss is obvious**: under the pointer the card lifts, the
  meta line becomes "Go to app →", and a close button with its own hit box
  appears top-right. A body click focuses the source window (the strip
  glides to it) and runs the default action if there is one; the window
  being gone is no error. `msg go` and `msg dismiss` are the keyboard's
  Enter and Delete, through binds, since a card never takes focus.
- **No "column N" on the card.** Where a card came from shows through the
  click, and `msg list`'s `source` for agents.
- **Leaving says why**: dismissed slides out to the edge, expired glides up
  toward the bar (put away in the center, not gone).
- **The list is the presentation.** The deck stays as `stack = "deck"`,
  since it was already built and cheap to keep.

Why Wash passes the two tests: it keeps Hokum's calm (quiet card, title
then body, roomy), and it is not Hokum: identity is the app's color rather
than a header label, the click goes to the window (only a compositor knows
which), and the exit shows whether a card was dismissed or put away.

Tether (a column map on each card) and capsules (in-progress work as a
pill with a ring) were liked and filed for later
(`notify-tether`, `notify-capsules`); frost waits on the shared blur path
(`frosted-backdrops`).

## The center (design-push 2c, 2026-11-30)

The user's call: carry Wash into the center's groups. Three lab mocks
(`lab.setCenter({ variant })`), each in afterglow and linen, judged on the
same two tests:

| Direction | Keeps the feel | Adds what Hokum lacks | Cost and risk |
|---|---|---|---|
| **wash** (chosen): one panel, each app a block (the fill lifted half a hover step, the app's wash, a lit top edge), the card's glowing tile, no hairlines | yes: quiet, roomy, the list reads top to bottom | identity by color, go versus dismiss under the pointer, urgency tint, the slide-out | one surface, one shadow; a block is two alpha fills and a fade |
| **islands**: no panel, each group its own floating card | yes, it is the card | the same | a shadow per group, a transparent surface between them, contrast at the mercy of the wallpaper under each island; reads as a second toast stack |
| **rail**: one plain panel, a spine in the app's color down each group | calmest | weakest identity | the spine reads as a hairline, which the Wash decision dropped |

What is scoot's own: the click on an entry goes to the window it came
from (only the compositor knows which), the urgency tint and badge come
from the look's `urgent`, the rows leave the way a dismissed card does,
and groups keep their places while the panel is open (a dismissal never
moves a group from under the pointer). The meta line under a group says
the time alone: the head line beside the tile already names the app once,
and "foot · now" repeated on every row of a group of three was noise.

## Not in this round

Filed as backlog entries rather than built here:

- the bar's minimap marking the column a card points at
  (`docs/scootbar/backlog/notify-origin-minimap.md`);
- tether and capsules (`notify-tether`, `notify-capsules`);
- the cards' hit rectangles over IPC and touch input on the stack
  (`notify-stack-targets-and-touch`);
- cards entering from and collapsing into the bar's bell
  (`docs/scootbar/backlog/notify-bell-motion.md`);
- frosted card backdrops over a preblurred wallpaper, sharing one blur path
  with the picker and window glass
  (`docs/backlog/core/frosted-backdrops.md`).
