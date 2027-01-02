---
title: Protocols
description: "Which Wayland protocols work and what each means for your apps."
url: /scoot/protocols/
sidebar_label: "Protocols"
order: 12
---

Which Wayland protocols scoot speaks, and what each means for your apps,
bars, launchers and lockers.

**Trust model.** Every global listed here is available to every client.
scoot has no security-context support to tell a privileged client from any
other, so an allow-list would be theatre. **A same-uid process is inside the
trust boundary**: anything that can reach scoot's Wayland socket can read your
screen, read your clipboard and take over an abandoned session lock. It could
read your files anyway.

## What is implemented

| Protocol | Version | State |
| --- | --- | --- |
| `xdg-shell` | 7 | Windows and popups. A window is a column, told it is [tiled](#tiled-windows), or a [floating](#floating-windows) window; [`set_fullscreen`](#fullscreen) and [`set_maximized`](#maximized) work. |
| `xdg-dialog-v1` | 1 | A modal toplevel, or a dialog object on a window with a parent, [floats](#floating-windows). An unparented, non-modal dialog object (what GTK 4 attaches to every toplevel) tiles. |
| `xdg-decoration-v1` | 1 | Server-side decorations, so a client stops drawing its own titlebar; see [`prefer_no_csd`](./appearance.md). scoot draws a focus ring, never a titlebar. |
| `wlr-layer-shell-v1` | 5 | [Bars, docks, wallpapers, launchers](#layer-shell-bars-wallpapers-launchers). |
| `ext-workspace-v1` | 1 | [Workspaces](#workspaces-ext-workspace-v1). |
| `ext-foreign-toplevel-list-v1` | 1 | [Window lists](#window-lists-two-protocols), enumeration only. |
| `wlr-foreign-toplevel-management-v1` | 3 | [Window lists](#window-lists-two-protocols), with `activate`, `close`, fullscreen and maximize. |
| `wlr-output-management-v1` | 4 | [Display information](#display-information-wlr-output-management-v1), read-only. |
| `ext-image-copy-capture-v1` | 1 | [Screen capture](#screen-capture-ext-image-copy-capture-v1), of an output or of one window. |
| `ext-image-capture-source-v1` | 1 | Output sources, and window sources from a handle of `ext-foreign-toplevel-list-v1`. |
| `zwp_linux_dmabuf_v1` | 6 | [GPU-rendering clients](#gpu-rendering-clients-zwp_linux_dmabuf_v1): real dmabuf import, formats from the active renderer. |
| `linux-drm-syncobj-v1` | 1 | [Explicit sync](#explicit-sync-linux-drm-syncobj-v1), **only on the `--tty` GPU scanout tier** and only where the DRM device supports syncobj timelines. |
| `ext-session-lock-v1` | 1 | [Screen locking](#screen-locking-ext-session-lock-v1). |
| `ext-idle-notify-v1` | 2 | [Idle detection](#idle-detection). |
| `idle-inhibit-v1` | 1 | [Idle inhibitors](#idle-detection). |
| `wlr-output-power-management-v1` | 1 | [Screen power](#screen-power). |
| `wlr-data-control-v1` | 2 | [Clipboard managers](#clipboard-and-primary-selection). |
| `ext-data-control-v1` | 1 | Clipboard managers, successor protocol. |
| `primary-selection-v1` | 1 | Middle-click paste, focus-gated. |
| `wlr-gamma-control-v1` | 1 | [Night light](#night-light-wlr-gamma-control-v1). |
| `wp-cursor-shape-v1` | 2 | [Cursor shapes](#cursor-shapes-wp-cursor-shape-v1) from the installed theme. |
| `xdg-activation-v1` | 1 | [Focus handoff](#focus-handoff-xdg-activation-v1). |
| `xdg-toplevel-icon-v1` | 1 | [Window icons](#window-icons-xdg-toplevel-icon-v1). |
| `text-input-v3` | 1 | [Input methods](#input-methods-text-input-v3-input-method-v2). |
| `input-method-v2` | 1 | Input methods. |
| `wp-fractional-scale-v1` | 1 | [Output scaling](#output-scaling). |
| `wp-viewporter` | 1 | Output scaling, and single-pixel buffer scaling. |
| `wp-single-pixel-buffer-v1` | 1 | [Single-pixel buffers](#single-pixel-buffers). |
| `relative-pointer-v1` | 1 | [Relative pointer](#relative-pointer-and-pointer-constraints). |
| `pointer-constraints-v1` | 1 | Pointer lock and confinement. |
| `zwp_pointer_gestures_v1` | 3 | Touchpad pinch, hold and swipe for the window under the pointer. Opt-in: [`[gestures] client_gestures`](./configure.md#gestures), read at startup. |
| `tablet-v2` | 1 | [Drawing tablets](#drawing-tablets-tablet-v2): tools only, no pads. |
| `wp-presentation-time` | 2 | [Presentation feedback](#presentation-time-feedback-wp_presentation). |
| `wp-alpha-modifier-v1` | 1 | [Whole-surface opacity](#rendering-hints). |
| `wp-content-type-v1` | 1 | Accepted, [no effect](#rendering-hints). |
| `xwayland_shell_v1` | 1 | [XWayland (opt-in)](#xwayland-opt-in); offered to XWayland's own client only. |
| `zwp_xwayland_keyboard_grab_manager_v1` | 1 | [XWayland (opt-in)](#xwayland-opt-in): no grab is ever granted; an X client's keyboard grab stays inside the X server. |
| `zwlr_virtual_pointer_manager_v1` | 2 | [Remote desktop](./remote-desktop.md), opt-in. |
| `zwp_virtual_keyboard_manager_v1` | 1 | [Remote desktop](./remote-desktop.md), opt-in. |

**Not implemented:**

- **XIM.** X input methods are not provided (see
  [Clipboard, drag-and-drop and input methods](#clipboard-drag-and-drop-and-input-methods)).
- **`wlr-screencopy-v1`.** Capture tools use the `ext-` protocol instead:
  `grim` 1.5.0 and quickshell 0.3.1 (the base of DMS and Noctalia) both do.
- **`hyprland-toplevel-export-v1`.** A shell that wants a picture of one
  window uses the `ext-` protocols instead: see
  [Screen capture](#screen-capture-ext-image-copy-capture-v1).
- **Minimized windows.** scoot has no minimized state, so a taskbar's
  minimize button does nothing. The `xdg_toplevel` `wm_capabilities` event
  still lists `minimize`, so a client may show that button anyway.

## Per-client limits on what scoot keeps

scoot bounds what one client can make it hold, so a buggy or hostile client
cannot exhaust the compositor. Real clients are far below every limit: a
`foot` window keeps 2 fds, a GPU client a few per window, a Vulkan window 16
timelines. An fd counts for as long as it is really open, so a buffer a
surface still shows keeps counting after the client destroys it.

| What one client holds | Limit | Past it |
| --- | --- | --- |
| File descriptors: shm pools, dma-buf planes (and the renderer's copy of each, where the GPU driver keeps one), sync timelines | 512 | Request refused; the client is disconnected with a protocol error naming the limit |
| The same, while scoot's own fd table is nearly full (fewer than 128 free) | 128 | Same. A client under 128 is never refused for someone else's use |
| fds sent but not yet used by any request | 1024 (128 where the hard fd limit is 1024) | Disconnected: `too many file descriptors queued` |
| Live `wl_buffer`s | 512 | Disconnected |
| Live `wl_shm_pool`s | 128 | Disconnected |
| dma-buf planes added but not yet made into a buffer | 32 | Disconnected (`no_memory`) |
| Imported sync timelines / commits waiting on an acquire point | 128 / 64 | Disconnected |
| Live `xdg_toplevel`s | 128 | Disconnected (`no_memory`) |
| Live `xdg_popup`s (input-method popups and X menus not counted) | 128 | Disconnected (`no_memory`) |
| Managed X windows, per X client | 128 | The new window is never mapped; nothing is disconnected, the refusal is logged |
| X menus and tooltips (override-redirect windows), per X client | 128 | The new menu is never drawn; 64 past the limit, that X client's connection is killed |

None of these is configurable. One client at a limit never stops another.

**Drawing time is limited too, but nobody is disconnected for it.** scoot
estimates how long one client's surfaces on an output take to draw. Past
about 0.1 s a frame at 1920×1080 without a GPU, it leaves out the client's
lowest surfaces there, hidden ones first, until the client shows less. One
large surface may go past the limit, so a frame can take up to twice that. The
limit is some 160 see-through layers as large as the output, or about 10 that have
to be scaled, and fewer when their buffers are many times larger than what is
shown. All X apps together have four times that. All other clients on an output
together have twice what one has. Each can have an even part of that, and what
one does not need goes to the others. So a program that needs little is drawn
whole whatever others pile up, but a costly one, such as a stretched video, may
be left out. Without a GPU, windows side by
side never reach it. With one, what counts most is the size of the
client's `wl_shm` buffers in sight, which scoot copies to it: about 512 MB, or
more on a large output.

**The XWayland server has bigger limits than any one app.** Every X app's
windows reach scoot through the X server's one connection, and each mapped X
window costs it 2 fds and 2 buffers. Its fd and buffer limit is a sixteenth
of scoot's fd table: **4096** normally, 512 where the hard fd limit is 1024.
Past it (about 2048 X windows, or 1024 on the `--tty` GPU tier) the X server
is disconnected and every X window closes at once: scoot logs `Xwayland
disconnected`, and X comes back only with a restart.

> **Symptom:** one X app's windows all vanish at once and it exits, while
> other X apps stay up. scoot logs `killed a runaway X11 client past the
> override-redirect reclaim tolerance` (find it with `journalctl --user -u
> scoot`). The app held more than 192 menus or tooltips open at once, which
> is a leak in the app; restart it, and report the leak to the app if it
> recurs.

**scoot raises its own fd limit at startup** (the soft `RLIMIT_NOFILE` to
the hard limit, capped at 65536; logged), and **every program it starts gets
the original limit back**, so a program that uses `select()` is not handed
fds it cannot watch. Where the hard limit is 1024 (some containers), nothing
is raised, the log says so, and the smaller figures above apply. Raise the
hard limit (for example `--ulimit nofile=1024:65536`) to get the full ones.

## Tiled windows

Every window in the scrolling layout is sent all four `xdg_toplevel` tiled
states, from its first configure on. Being told it is tiled is what makes a
client fill its slot exactly: a client that believes it floats may size
itself (`foot` rounds a floating window down to whole character cells), and
GTK trims the shadow it draws around a tiled window. A fullscreen window is
told `fullscreen` instead, a [floating window](#floating-windows) neither,
and a client bound to `xdg_wm_base` below version 2 none.

Some clients draw less than their slot: a fixed-size dialog keeps its size,
and `mpv` keeps its video's. scoot rounds the corners and draws the focus
ring around what such a window actually draws, and reports that area as its
`rect` over IPC ([what the replies carry](../msg/requests.md#what-the-replies-carry)).
A window that never negotiated server-side decorations (GTK never does) gets
a ring-colored backdrop under it, so its own rounded corners read as the
ring hugging its curve. A window drawn translucent as a whole, by
`wp_alpha_modifier_v1` or while it fades in, gets none, so its corners show
what is behind it.

## Floating windows

Dialogs, file pickers and anything a [window rule](./windows.md#window-rules)
picks float above the scrolling strip instead of taking a column. Placement,
stacking and the float toggle are in [Windows](./windows.md); this is what
the client sees.

**What floats is decided once, at the window's first commit**, in this
order:

1. a modal `xdg_dialog_v1`, or a dialog object on a window that names a
   parent (GTK 4's `zenity` dialogs and file chooser);
2. a parent (`xdg_toplevel.set_parent`; GTK 3's dialogs);
3. a fixed size: equal, non-zero minimum and maximum size on both axes.

`[floating] auto = false` turns all three off; then window rules have the
last word (`float = false` keeps a dialog in the strip). A parent or title
that changes later re-decides nothing.

**What the window is told.** A floating window chooses its own size (a rule's
`size` sets one instead), and is sent no size afterwards unless it draws
itself larger than the output's usable area. Floating a tiled window clears
its tiled states and lets it choose again; un-floating sends its column's
size and the tiled states back.

**Where it draws.** Above every tiled window on its output and below `top`
and `overlay` layer surfaces; the pointer follows the same order, and a lock
screen covers it. The most recently focused floating window is on top,
except that a window's own dialogs always draw above it. A menu opened from
a tiled window draws below any floating window it runs under. When the
output changes size, or the window moves to another output because its own
went away, it is re-centered on its parent or the output.

**A covering dialog takes the focus.** A floating dialog that is fullscreen,
or maximized over a parent that is not fullscreen, covers its parent, so
focus never stays on the parent. Whenever a dialog comes to cover the
focused window, whatever caused it, focus moves on to the dialog: focus
landing on the parent (`focus-window`, IPC, the switcher, a focus step, a
workspace or output switch, focus coming back after a close or an unplug),
the dialog going fullscreen or maximized, or the parent leaving fullscreen
or being floated (which ends its fullscreen) under a maximized dialog. It
does not matter who asked: a keybinding, an IPC action, a taskbar or the
app itself. This is the one exception to every request here that says it
does not move focus. Keys,
the close bind and the bar's title then belong to the window on screen,
never to an app hidden behind its own modal dialog. Of several, the dialog
drawn on top takes it. Each output does this with its own focus, so an
output you are not on shows the dialog too. No focus step lands on a covered
window only to bounce back: cycling the floating layer skips it, and from a
dialog covering the strip's focused window, a left or right step goes on to
the neighbouring column and an up or down step to the window above or below
in its column, when there is one (past the column's end it cycles the
floating layer). So the opposite step leads back to the dialog. Toggling to
the strip from that dialog comes straight back to it.

**Moving and resizing.** A client-side titlebar or border drag
(`xdg_toplevel.move`/`.resize`, GTK's headerbar) works on a floating window,
only while the mouse button that started it is held. A request from a tiled
or fullscreen window, from touch, or while locked is ignored.
`[floating] modifier` (Super) with the left button moves a floating window
from anywhere on it, and with the right button resizes it from the nearest
edge or corner; those presses never reach the client. A resize respects the
window's minimum and maximum size and stops at the usable area's edge, and
the edge not being dragged stays put. X11 titlebar drags follow the same
rules ([below](#x-windows-in-the-layout)).

## Fullscreen

A client's fullscreen button works (`xdg_toplevel.set_fullscreen`), and so
do a taskbar's `set_fullscreen`, the `Super+f` bind and IPC
`toggle-fullscreen` / `set-fullscreen ID on|off`
([actions](../msg/actions.md#actions)). A window that asks before its first
frame (`foot --fullscreen`) starts fullscreen. A window that unmaps comes
back tiled.

**What it covers.** While its column is the focused one on its output's
active workspace, a fullscreen window covers that output edge to edge: gaps,
focus ring and a bar's exclusive zone included, with no rounded corners. On
that output:

- the **`top` layer is hidden**: not drawn, not clickable and given no
  keyboard. A launcher on `top` that maps meanwhile waits until the output
  is uncovered (`overlay` launchers, such as fuzzel's default, are
  unaffected). mako draws on `top` by default, so its notifications are
  hidden under a fullscreen window unless you set `layer=overlay`;
- **focus goes to the fullscreen window** when it starts covering, taking
  the keyboard from a `top`-layer launcher; the launcher gets it back when
  the output is uncovered;
- the **`overlay` layer stays above it**, so notifications and OSDs there
  still show and take input;
- its own **floating dialogs stay above it**. A fullscreen one covers it and
  [takes its focus](#floating-windows);
- a **lock screen** covers everything.

Other outputs are untouched.

On the GPU scanout tier (`--tty --renderer gpu`), an opaque fullscreen
window can be shown straight from the client's buffer, with no compositing.
Anything drawn over it, a translucent window, a lock screen or a capture
client makes those frames composite instead; nothing changes on screen
either way. See [Backends](./backends.md#which-renderer-draws-the-frames).

**What it keeps.** The window keeps its column. Focus another column and the
view scrolls there as usual; the fullscreen window sits in the strip at its
fullscreen width, and the `top` layer is drawn again. Focus back and it
covers again. Other windows stacked in its column are hidden meanwhile.
Fullscreen ends when you focus one of those, move the window to another
workspace or output, or consume or expel it. Only a column's focused window
can go fullscreen.

**The output hint.** `set_fullscreen(output)` moves the window to that
output only if it is the focused window and the session is unlocked;
otherwise the window goes fullscreen where it is.

**While locked**, a window's own request is honored; requests on your
behalf (a taskbar, the bind, IPC) are refused like every other action.

**Floating windows** can go fullscreen too; leaving puts the window back
where it floated. While it has focus it covers the output and hides the
other floating windows, except its own dialogs, which stay above it; a
fullscreen dialog covers it and takes its focus. While another floating window
on its workspace has focus (its dialog, or any other), the topmost floating
fullscreen window there stays in place, full size: the strip and the
floating windows drawn below it are hidden, and every one drawn above it
shows, fullscreen and maximized ones included, and the focused one too. A
floating maximized window stacked above it takes its place, and it hides
with the rest (see [Maximized](#maximized)). While the strip has focus, a
floating fullscreen window is hidden: one that is a dialog of the focused
window has taken the focus instead.

## Maximized

A client's maximize button works (`xdg_toplevel.set_maximized`), and so do a
taskbar's `set_maximized`, the `Super+m` bind and IPC `toggle-maximize` /
`set-maximized ID on|off` ([actions](../msg/actions.md#actions)).

While its column is focused, a maximized window fills its output's usable
area (the output minus bars' exclusive zones, inside the gaps), keeping its
focus ring and rounded corners. Unlike fullscreen it never covers a bar:
the `top` layer stays drawn and clickable above it.

- **Fullscreen wins while both hold**; leaving fullscreen returns the
  window to maximized.
- **What ends it:** unmaximize, and the events that end fullscreen (moving
  the window, consume or expel, focusing a window stacked in its column),
  or floating or un-floating it. Column-width actions do nothing while the
  focused window is maximized.
- **Floating windows** can be maximized too, over the usable area. While
  one has focus it hides the strip and the other floating windows,
  fullscreen ones included, except its own dialogs, which stay above it; a
  fullscreen or maximized dialog covers it and takes its focus. While another
  floating
  window on its workspace has focus, the topmost floating maximized window
  there stays in place at the usable size, as a floating fullscreen window
  does: the strip and the floating windows drawn below it are hidden, and
  every one drawn above it shows, the focused one included. When a floating
  fullscreen window would show this way too, only the higher of the two in
  the stack does. A maximized dialog covers its parent and takes its focus
  ([floating windows](#floating-windows)), unless the parent is fullscreen:
  then it shows above the parent, which keeps the focus until it leaves
  fullscreen or is floated: then the dialog covers it and takes the focus. While the strip has
  focus a floating maximized window is hidden. Moving or resizing one does
  nothing.
- **While locked**, as for fullscreen.

## XWayland (opt-in)

`--xwayland` or `[xwayland] enabled = true` starts an XWayland server inside
the session and exports `DISPLAY` to everything the session spawns, so
X11-only applications run. It is off by default. Without an `Xwayland`
binary, the session logs a warning and runs Wayland-only; it
never fails to start over X. Settings are on [XWayland](./xwayland.md).

**Trust model: running one X client extends full trust to it.** X11 clients
can keylog and snoop on each other *by design*. Any X client can read what is
typed into another X client while one of them has the keyboard, capture any
X window's contents, and synthesize input into them. Every program the
session spawns is told `DISPLAY`, so any of them can connect and read the
clipboard whenever an X window has the keyboard. An X menu or tooltip is
drawn above **every** window, fullscreen Wayland ones included, and takes the
pointer there, so any X client can cover the screen with a transparent window
and swallow clicks or draw a fake prompt. Treat an X client like a program
with your whole desktop in reach. Starting the server is harmless; connecting
your first X client is the trust decision.

What X clients do not get: keystrokes aimed at Wayland windows, anything
drawn under the session lock, the clipboard while no X window is focused
(except for 10 seconds after an agent's
[input to that app](../msg/requests.md#input-for-one-window)),
and the keyboard focus of a Wayland window by asking (with the launch
exceptions [below](#focus-x-windows-ask-scoot-decides)).

### X windows in the layout

- **A normal X window is a column**, placed by the layout; the position it
  asks for is ignored. Its app id is its `WM_CLASS` class (`XTerm` for
  `xterm`, what `.desktop` files' `StartupWMClass` names), and its title
  `_NET_WM_NAME` or `WM_NAME`. Both show in `scoot msg windows`, both
  window lists and window rules.
- **Dialogs float**, as for Wayland windows: a transient
  (`WM_TRANSIENT_FOR`), a window typed anything but
  `_NET_WM_WINDOW_TYPE_NORMAL`, `_NET_WM_STATE_MODAL`, or a fixed size. A
  transient is centered on its parent. A floating X window keeps the
  position it asked for when it fits inside one output's usable area, and is
  centered otherwise; its later size requests are honored as resizes.
- **Fullscreen** is `_NET_WM_STATE_FULLSCREEN` and **maximized** is
  `_NET_WM_STATE_MAXIMIZED_HORZ` with `_VERT`, both ways: an X app's own
  button works, and the properties follow changes made by a bind, a taskbar
  or IPC.
- **Menus, tooltips and drop-downs** (override-redirect windows) never enter
  the layout: they draw where they put themselves, above every window and
  below the `top` and `overlay` layers. Clicking one focuses nothing.
- **Decorations.** X windows get the focus ring and rounded corners. Motif
  decoration hints are ignored.
- **Titlebar and border drags** (`_NET_WM_MOVERESIZE`, from a GTK headerbar,
  Chromium or Electron) move or resize a floating X window while the button
  that started them is held on that app's own window, and are ignored on a
  tiled, fullscreen or maximized one. The app can end the drag before the
  button is released. A window menu's keyboard "Move" is not supported; move
  the window with the bindings or `scoot msg`. If you remap mouse buttons
  inside X (`xmodmap`), titlebar drags stop working; remap them in scoot's
  input config instead.
- **Closing** sends `WM_DELETE_WINDOW`; a client that does not speak it has
  its window destroyed.
- **The session lock** blanks X windows and their menus and refuses them
  input; the X server keeps running. An X menu open at lock reappears at
  unlock.
- **Screenshots and screen capture** see X windows and open X menus like any
  other window, and under the lock see none.
- **Scaled outputs.** At an output scale above 1, X apps are drawn at
  `ceil(scale)`: sharp at an integer scale, and drawn at the integer above
  and scaled down at a fractional one. `[xwayland] fractional = "light"`
  draws at `floor(scale)` instead: blurrier, at about a quarter of the
  memory (see [XWayland](./xwayland.md)). X has one scale for every screen,
  so the largest output's applies. X positions top out at 32767, so a very
  wide layout falls back to a smaller integer scale, logged.

  Toolkits are told the scale over XSETTINGS (`Gdk/WindowScalingFactor`,
  `Xft/DPI`, `Gdk/UnscaledDPI`). GTK 3 draws at the right size and follows a
  reload live; Qt 6 and Java read these too, untested with scoot; Qt 5 gets
  scaled fonts only. An XSETTINGS daemon you run (`xsettingsd`,
  `gsd-xsettings`) replaces scoot's settings, so set the scale there. An X
  app that reads none of them (`xterm`'s bitmap fonts, `xclock`, Wine,
  Steam's own UI) comes out sharp but small. The `Xft.dpi` X resource is not
  written; for an app that reads only that, run `xrdb -merge` with
  `Xft.dpi: 192` at scale 2.

  Coordinates stay logical everywhere scoot speaks them (`scoot msg
  windows`, `pointer click`, rules). A reload or output change that moves
  the X scale re-tells the X server; an app that read the scale only at
  startup draws at its old scale until restarted.
- **Window icons:** `_NET_WM_ICON` is not read, so an X window reads as
  having no icon. Bars find X icons from the app id through `.desktop`
  files.

### Focus: X windows ask, scoot decides

X11 cannot say which input event caused a request, so an X window mapping,
or an X client sending `_NET_ACTIVE_WINDOW` (`xdotool windowactivate`), is a
request. It takes focus only when:

1. **no window has focus**; or
2. **the focused window belongs to the same X process**, so an app's file
   chooser takes the keyboard without a click; or
3. **scoot launched it and the launch is fresh.** Every program scoot starts
   gets an activation token, also as `DESKTOP_STARTUP_ID` for X toolkits.
   It redeems only for that process or its descendants, once, within 30
   seconds. A token a Wayland launcher minted from a real click redeems for
   any X window that names it.

A refused window still appears in the layout, on the taskbar and in `scoot
msg windows`; click it, or focus it from a keybinding or IPC. Nothing takes
focus by asking while the session is locked.

Two kinds of launch can open behind the window you were typing in: a
single-instance app whose second launch hands over to the running instance
and exits, and an app that forks into the background. Their window takes
focus only if it asks within a second of the launched process exiting.

"The same process" is the boundary because it is the only one X11 has:
inside the X server one X client can move another's focus anyway. One gap
remains: an X client watching for new windows can copy a Wayland launcher's
token and take focus once with it, within 30 seconds of the launch. Tokens
scoot minted for its own launches cannot be raced that way.

### Clipboard, drag-and-drop and input methods

**The clipboard and primary selection cross both ways.** Copy in an X app and
paste in a Wayland app, or the reverse; `xclip`/`xsel` and
`wl-copy`/`wl-paste` see each other's selections, large ones included.
Clipboard managers see X selections and can set one for X apps.

**Only while an X window has the keyboard.** An X client may set or read a
selection only while an X window is focused, and never while locked. So
while you type in a Wayland window, no X client can read your clipboard:
`xclip -o` fails with `target STRING not available`. A selection an X client
sets while a Wayland window is focused stays X-side until the next copy.

**Transfers are streamed and bounded**, so a slow or stuck reader stops its
own paste, not the compositor. A paste past the in-flight bounds is refused
at once rather than queued, and a transfer stalled for 30 seconds, or whose X
app quit, is ended. A paste from X is served only if the selection has not
changed hands since the copy, which makes tampering harder but not
impossible: X11 offers no way to close that.

**Drag-and-drop works in every direction**: X to Wayland, Wayland to X, X to
X, and within one X app. An X drag starts only from a real, recent mouse
press on that app's own window, never from touch and never while locked. A
Wayland drag onto an X window drops if the window takes drops (`XdndAware`,
as toolkit text fields and file views do); otherwise it ends with nothing
dropped.

One limit is GTK's own, on any X server: a release sent together with the
motion that brings the pointer onto the target (an agent sending `pointer
move` and the release back to back) drops nothing. Let the move settle
before the release.

**Input methods: XIM is not provided.** XWayland does not speak
`text-input-v3`, so a Wayland input method (fcitx5, an on-screen keyboard)
cannot compose into an X window. An input method's keyboard grab still
takes keys from an X window like any other.

## Layer shell (bars, wallpapers, launchers)

`wlr-layer-shell-unstable-v1` version 5, what `waybar`, `swaybg`, `mako`,
`wofi`, `fuzzel` and `yambar` use. Start one like anything else inside the
session:

```sh
swaybg -c '#123456' &     # a wallpaper, on the background layer
waybar &                  # a bar, on the top layer
fuzzel                    # a launcher, on the overlay layer
```

- **All four layers.** `background` and `bottom` draw behind windows and
  the focus ring; `top` and `overlay` draw in front.
- **Anchors, margins and sizing** follow the protocol.
- **Exclusive zones.** A bar that reserves its height shrinks the area
  windows tile within, and gives it back when it exits. Surfaces reserving
  the same edge stack; `-1` reserves nothing. `scoot msg outputs` reports
  the result as `usable`.
- **Pointer input** over a layer surface goes to it, and clicking a bar
  does not move window focus.

### More than one output

- A bar reserves the edge of the output it is on, and no other's.
- A surface that names an output appears there; one that names none appears
  on the output under the pointer.
- With `exclusive` surfaces on two screens, the one you type in keeps the
  keyboard when the pointer moves to the other screen. Another takes it when
  you press on it, or when it is new, or asks for the keyboard anew, and is
  the front-most on the pointer's screen or on that of the one you type in.
  Any of them outranks every window.

### Keyboard focus

Following the protocol's `keyboard_interactivity`, except under a fullscreen
window, where the `top` layer is hidden ([Fullscreen](#fullscreen)):

- `none` (bars, wallpapers, notifications) never takes the keyboard.
- `exclusive` on `top` or `overlay` takes the keyboard as soon as the
  surface maps and holds it until it unmaps, what a launcher needs. The
  front-most wins, and the keyboard falls back to the next one down.
- A click elsewhere does not take the keyboard from an `exclusive` surface,
  with one exception: a surface whose namespace is `scootlaunch` or
  `scootnotify-center` is closed by any button press outside it and its
  popups, on any output. The press still reaches what is under it.
- `on_demand` is click-to-focus, like a window. `exclusive` on `bottom` or
  `background` behaves the same. **A keybinding does not take the keyboard
  from an `on_demand` surface**, so a hotkey pressed while you type in a
  panel's search field keeps typing there. An IPC focus action, a taskbar's
  `activate`, a workspace switch from a bar or an activation token does
  hand the keyboard to the window.
- A surface that gave the keyboard back (by committing `none` or unmapping)
  waits for a fresh click to get it again.

**Keybindings always win.** They are matched before anything reaches a
client, so `Super+Shift+E` (quit, then `Enter`) and, on `--tty`, `Ctrl+Alt+F1`..`F12`
still work while a layer surface holds every keystroke. That is the escape
hatch if one wedges.

**A layer-shell "lock screen" is not a security boundary.** The quit binding
and VT switches keep working while it is up, and everything behind it is
still drawn and capturable. Use a real `ext-session-lock-v1` locker.

### Popup menus (`xdg_popup`)

Application menus, combo boxes and a bar's own dropdowns map, draw, take
clicks and take the keyboard.

- **A grab routes input into the menu.** While a menu holds an
  `xdg_popup.grab`, Escape, arrow keys and typeahead reach it; clicking
  outside dismisses it. Submenus nest, and closing one returns to its parent.
- **A bar's own dropdowns work** (`zwlr_layer_surface_v1.get_popup`).
- **A menu is kept on its screen.** A popup that lets the compositor adjust
  it (GTK's context menus do) is flipped, slid or resized to fit its
  window's output: a window's menu within the area below a bar's zone, since
  a menu under a `top` bar would be hidden; a fullscreen window's menu or a
  bar's dropdown within the whole output. A `reactive` popup is re-fitted
  when its window scrolls or the output changes.
- **Limits.** Popups nest at most 64 deep and one client may hold 128. A
  client that goes past either, or breaks the protocol's rules on parenting
  and closing order, is disconnected with a protocol error and logged as a
  `warn`. Closing menus innermost first, as GTK does, is fine.
- **A grab must follow a real key, button or focus event the client
  received**; otherwise the menu is dismissed and the refusal logged. A
  popup without a grab (a tooltip) never takes the keyboard.

**A grab loses to the compositor's own focus rules**, in this order: the
session lock dismisses menus; an `exclusive` layer surface on `top` or
`overlay` dismisses a menu it opens over; an input method holding the
keyboard dismisses or refuses a grab. Otherwise the menu wins, including
over the bar that opened it. Keybindings still win over a grab, so a client
cannot wedge the session by holding a menu open. For agents, see
[the rules an agent needs](../msg/index.md#rules-an-agent-needs).

### Subsurfaces (`wl_subsurface`)

Subsurfaces work as the core protocol says, nested at most 64 levels below
a surface tree's root. A `get_subsurface` that could put any surface deeper
is refused with `wl_subcompositor.bad_parent`, and one that would make a
surface its own ancestor with `bad_surface`. The check errs toward refusing,
never the other way; real clients use a level or two.

## Workspaces (`ext-workspace-v1`)

`ext_workspace_manager_v1`, so a panel's workspace module can list
workspaces, follow which one is active and switch.

- **One workspace group per output**, with its own active workspace.
- **One handle per workspace**, named `"1"`, `"2"`, … in layout order, with
  matching `coordinates`. Sort by coordinates, not name (`"10"` sorts before
  `"2"`). A workspace adopted from an unplugged monitor carries its monitor's
  name (`"2 DP-1"`) until the monitor returns or it empties. The active one
  has the `active` state.
- **Changes arrive in batches closed by `done`.** Draw on `done`: a switch is
  two `state` events, and the list is inconsistent between them.
- **To switch, send `activate` on a handle and then `commit` on the
  manager.** Without `commit`, nothing happens. An `activate` on another
  output's group switches that output and moves focus there. `deactivate`,
  `remove`, `assign` and `create_workspace` are ignored and not advertised.
- **Workspaces are positions, not identities, and no `id` event is sent.**
  The list grows into the trailing empty workspace and shrinks when one
  empties, renumbering what follows. Redraw from the last `done` rather than
  remembering a handle.
- **One client may hold at most 8 binds** across this manager, both window
  lists and the display manager; a ninth is answered `finished`.

From a script, `scoot msg action focus-workspace-index N [--output ID]` does
the same as `activate`.

## Window lists (two protocols)

scoot publishes its window list through **two** protocols, describing the
same windows as `scoot msg windows`, live:

- **`ext-foreign-toplevel-list-v1`**: the standard successor, enumeration
  only.
- **`wlr-foreign-toplevel-management-unstable-v1`** (version 3): the older
  protocol, which Quickshell-based shells (DMS, Noctalia) bind; it also lets
  a taskbar act on windows.

Both send a handle per window, including every window that already exists
when you bind, and batch changes with `done`. A window is announced before
its toolkit sends a title, so its first batch usually carries empty strings.
`closed` ends a handle; `stop` is answered with `finished`. Both lists stay
live while the session is locked. Each bind counts against the same 8-bind
budget as workspaces.

### `ext-foreign-toplevel-list-v1`

Each handle carries `identifier`, `title` and `app_id`. **The identifier is
`<generation>-<window id>`**, for example `a3e689a2-1`: per-session
randomness, then the window id `scoot msg windows` reports. This protocol
has no requests, so to act on a window, send `scoot msg action
focus-window-id N` with the number after the dash. Identifiers are never
reused.

### `wlr-foreign-toplevel-management-unstable-v1`

Each handle carries `title`, `app_id`, `output_enter`/`output_leave` for the
screen it is on, and `state` with `activated`, `fullscreen` (version 2 and
up) and `maximized`. `parent` is never sent.

What a client can ask for:

- **`activate`** focuses the window, as a click on it would, handing the
  keyboard on from a panel that took it. A quickshell `ShellRoot` with no
  window and no input has no seat to send, so nothing happens; test with a
  real window and a real click.
- **`close`** asks the window to close; `closed` follows if it does.
- **`set_fullscreen`/`unset_fullscreen` and `set_maximized`/`unset_maximized`**
  work by the same rules as the window's own request, without moving focus,
  except when the change makes a dialog cover its focused parent: then focus
  moves to the dialog ([covering dialogs](#floating-windows)).
- **`set_minimized`, `unset_minimized` and `set_rectangle`** are accepted
  and do nothing.

All requests are refused while the session is locked.

## Display information (`wlr-output-management-v1`)

`zwlr_output_manager_v1` version 4, what `wlr-randr`, `kanshi` and a shell's
display settings read modes, position, scale and transform from.

**It is read-only: `apply` and `test` always answer `failed`.** Each
output's scale and mode come from the config file
([`[[outputs]]`](./outputs.md)), and `scoot msg reload` re-applies them.
`wlr-randr --output <name> --scale 2` prints `failed to apply configuration`.

- One head per output, with its connector `name` (`HDMI-A-1` under `--tty`,
  `headless`, `headless-2`, … otherwise), make, model, position, transform
  and scale. `adaptive_sync` is always `disabled`.
- **The refresh rate is always 60 Hz**, even on a faster panel.
- **No physical size and no serial number** are sent.
- **The mode list only grows**: each distinct size the display has been at
  stays listed.

## Screen capture (`ext-image-copy-capture-v1`)

What `grim`, a screen recorder, a screen-share or a shell's live preview
use. `grim` works with no flags:

```sh
grim /tmp/screen.png          # the whole output
grim -t ppm - | ...           # or to stdout
```

`scoot msg screenshot` is the separate, owner-only IPC path an agent uses.
To record video, use [`scoot record`](./backends.md#recording-a-headless-session),
which keeps one capture session open and writes 60 fps.

- **An output or one window.** An output is captured as it is shown. A
  window comes from a source that
  `ext_foreign_toplevel_image_capture_source_manager_v1` makes of its handle
  in the [window list](#window-lists-two-protocols). It is drawn by itself:
  without what lies over it, its border, shadow and rounded corners, and also
  when it is scrolled away or on another workspace. Its popups are not in it.
  The size is the window's, in pixels of the output it is on, and at most
  that output's. The pointer is never in it: `paint_cursors` counts for
  outputs only, and a pointer session of a window is `stopped` at once. A
  window that takes too much to draw (more than 256 parts in sight, or
  eight screens' worth of pixels) fails with `unknown`.
- **`wl_shm` buffers only, `Xrgb8888` or `Argb8888`.** `Xrgb8888` forces the
  image opaque even when `[appearance] background_color` is translucent;
  `Argb8888` keeps the alpha.
- **The buffer size follows the output.** After a resize every session is
  told the new size, and a capture into a too-small buffer fails with
  `buffer_constraints` so the client reallocates.
- **The first capture is served on the next frame; later ones wait for the
  screen to change**, so a live preview of a still desktop costs nothing.
- **`presentation_time` under `--headless` is the frame's 60 Hz grid
  time**, so consecutive frames are exactly 1/60 s apart. Elsewhere it is
  the time of the copy.
- **Captures show rounded corners** when `[appearance] corner_radius` is set.
- **Per client: one outstanding capture per session, 16 frame objects, 32
  sessions.** A 33rd session is created stopped (destroy one and the next is
  served); at 64 the client is disconnected.

  > **Symptom:** a recorder or remote-desktop server works for a while, then
  > every new session comes back `stopped`. It is leaking sessions (often on
  > reconnect); restart it.
- **While locked, a capture of an output sees the lock screen**, and one of a
  window waits until the screen is unlocked.
- **On the GPU scanout tier a capture never sees a stale frame**, even under
  a fullscreen window shown directly: a capturing client keeps the output
  composited until about a second after its last capture.
- **The pointer is in a capture only if asked for** (`grim -c`), on every
  backend, drawn as the screen draws it, on the output it is on. See
  [captures and the pointer](./backends.md#captures-and-the-pointer).
- **Pointer cursor sessions** hand a client the pointer's image and
  position separately; wayvnc uses this to send a cursor shape to a VNC
  viewer. The image is `Argb8888`, at most 512 × 512.

### GPU-rendering clients (`zwp_linux_dmabuf_v1`)

GPU-rendering clients work under either renderer, with no
`LIBGL_ALWAYS_SOFTWARE=1`. Under `--renderer cpu`, scoot maps the client's
dma-buf and composites it on the CPU; under `--renderer gpu` the buffer goes
to the GPU driver.

scoot advertises **only what the active renderer can import**, since a
client that allocates a format the compositor then cannot import is killed:

- **CPU:** `Xrgb8888` and `Argb8888`, `LINEAR`, single-plane.
- **GPU:** every format and modifier the driver imports, including native
  tiled and compressed layouts and multi-plane YUV (`NV12`, `P010`, …)
  straight from a video decoder.

The startup log says what was advertised (`dmabuf feedback: advertising the
renderer's importable formats`; the whole table at `RUST_LOG=scoot=debug`).
If the renderer can import nothing, no dmabuf global is advertised: GL
clients fall back to `wl_shm` and render in software, and scoot logs
`reported no dma-buf format it can be trusted to import`. Use `--renderer
cpu` on such a machine. See
[which renderer draws the frames](./backends.md#which-renderer-draws-the-frames).

quickshell creates no capture context until it has seen dmabuf feedback, so
without this global every quickshell `ScreencopyView` stays blank.

Each dma-buf plane is one fd against the client's
[limits](#per-client-limits-on-what-scoot-keeps).

#### Per-surface feedback: the scanout tranche

On the GPU scanout tier only, the fullscreen window covering an output is
sent dmabuf feedback with a first tranche flagged `scanout`: the layouts the
display can show directly. A client that reallocates into one of them (Mesa
GL clients such as mpv do) can then be shown from its own buffer with no
compositing. The tranche is sent only while the output can go direct
(unlocked, no capture, the window opaque or over a black background), and
withdrawn once the window stops covering the output. Every other surface
gets the default feedback.

## Explicit sync (`linux-drm-syncobj-v1`)

Lets a GPU client hand over a buffer with GPU sync points instead of relying
on implicit fencing. NVIDIA's driver effectively requires it; Mesa's Vulkan
uses it where offered. Only Mesa drivers have been verified, not NVIDIA.

**Offered only on the GPU scanout tier** (`--tty --renderer gpu`), and only
when a DRM device supports syncobj timelines with eventfd. The startup log
says which: `drm: explicit sync (wp_linux_drm_syncobj_manager_v1) offered`,
or `… is not offered`. Everywhere else the global does not exist and clients
use implicit sync, as on any compositor without it.

- A commit waits for its acquire point without blocking anything else: the
  surface keeps showing its previous buffer.
- A buffer's release point is signaled once scoot has finished reading it.
- Per-client bounds are in [Per-client limits](#per-client-limits-on-what-scoot-keeps).

## Screen locking (`ext-session-lock-v1`)

A real locker (`swaylock` 1.7+, `gtklock`, `hyprlock`, `waylock`) locks the
session with the compositor enforcing it.

**While the session is locked:**

- **Nothing but the lock client's surfaces is drawn**: no windows, no layer
  surfaces (`overlay` included), no focus ring. A screenshot reads the same.
- **Only the lock surface receives input.** Focus moves to it the instant
  the lock is requested, and any open menu's grab is dropped, so a password
  typed at the lock screen never reaches a window.
- **Keybindings don't fire**, except `Ctrl+Alt+F1`..`F12` on `--tty` (the
  other VT has its own login), `spawn` binds flagged `allow_when_locked`
  ([the bind grammar](./keybindings.md#the-bind-grammar)), so volume,
  brightness and media keys work, and binds that
  [switch the keyboard layout](./keybindings.md#switch-keyboard-layouts). The `lock` bind (`Super+Escape`) fires
  only over a dead locker's red screen, to start the locker again.
- **`scoot msg action ...` is refused**, `spawn` included, except `lock`,
  which answers `ok`: it does nothing over a live locker, and over a dead
  one's red screen it starts the `[lock] command` to take the lock over. Injected keyboard and pointer input still works, and
  reaches only the lock screen.
- **Ordinary clients get no frame callbacks**, so they stop drawing.

**If the lock client dies, the session stays locked.** The screen turns
**solid red**, so you can tell a crashed locker from one showing black. Run a
locker again and it takes over; unlock with it. `Super+Escape` or `scoot msg
lock` runs the [`[lock] command`](./configure.md#lock) for that. The same holds for a locker
that gives up without dying.

**What is *not* guaranteed:**

- **A same-uid process is inside the boundary.** Anything that can reach
  scoot's Wayland socket can take over a dead locker's lock and unlock.
  Anything that can reach the IPC socket can screenshot the lock screen and
  type into it (that is how an agent drives one). Both sockets are
  owner-only. The lock keeps out someone at the keyboard, not a process
  already running as you.
- **`scoot msg windows` and both window lists still list your windows**,
  titles included.
- **Up to one frame of the unlocked screen can still show** between the lock
  request and the first blanked frame. Input is already captured then.
  scoot blanks at once rather than waiting for the locker to draw. `locked`
  is sent only once every output shows its blanked frame; if a lock surface
  never draws, `locked` never comes (kill the locker and the screens go
  red).
- **One lock surface per output.** The keyboard goes to the one on the
  output under the pointer, and follows the pointer to another output while
  locked. An output that is off never takes it from one that is on: the
  keyboard then stays where it was, or goes to the first output that is on.
  Powering an output off or on, unplugging one or moving one under the
  pointer while locked moves the keyboard the same way.

## Idle detection

`ext_idle_notifier_v1`, so a `swayidle`-style daemon can dim, lock or
suspend after a quiet spell. Every input source resets the timers, including
injected input (`scoot msg type`, `key`, `pointer`), so an agent's activity
does not look like idleness.

`zwp_idle_inhibit_manager_v1` is the reverse: a video player holds an
inhibitor on a surface and idling waits until it goes. An inhibitor counts
while its surface is alive, visible or not. The input-only watch
(`get_input_idle_notification`) ignores inhibitors, by design.

scoot locks on idle itself with [`[lock] idle_timeout`](./configure.md#lock),
which honors inhibitors the same way. Dimming, screens off and suspend are
the daemon's config ([Screens off](./configure.md#screens-off)).

## Screen power

`zwlr_output_power_manager_v1`, so an idle daemon can turn panels off and
on: `swayidle timeout 900 'wlopm --off *' resume 'wlopm --on *'`. Any client
may set a mode; the last one wins.

Off means off: nothing is rendered for that output and its windows get no
frame callbacks, while the pointer and keyboard keep working. **Input never
turns a screen back on by itself**; that is the daemon's `resume` job. The
IPC `output-power` request ([requests](../msg/requests.md#requests)) does
the same, and every power object hears the change. Only `--tty` powers real
hardware; elsewhere the mode is tracked and a screenshot of an off output is
refused. Locking leaves dark screens dark, and a replugged monitor comes
back on. With [`[lock] idle_timeout`](./configure.md#lock) on, switching the
last lit screen off runs the lock command, and the screen stays on (its
`mode` event waits too) until the lock is in place or the locker exits, for
at most 10 seconds.

## Clipboard and primary selection

- **`zwlr_data_control_manager_v1`** and its successor
  **`ext_data_control_manager_v1`**: clipboard managers (`cliphist`,
  `clipman`). Both are offered; a manager can set the clipboard without
  focus and read anything any client copies.
- **`zwp_primary_selection_device_manager_v1`**: middle-click paste.
  Focus-gated: only the client holding the keyboard can set it or is offered
  it. A background client setting it is silently ignored.

## Night light (`wlr-gamma-control-v1`)

`gammastep` and `wlsunset` work. One control per output: a second client
takes over and the first gets `failed`. Destroying the control restores the
normal ramp. Gamma keeps working while locked.

- **Under `--tty`** the ramp goes to the display's gamma table, or, where
  there is none but a color matrix (Apple DCP on Asahi), to the matrix. The
  screen really warms; screenshots do not show it.
- **Under `--headless`/`--nested`** the ramp is accepted and changes
  nothing.

See [Night light](../desktop/night-light.md) for setting it up.

## Cursor shapes (`wp-cursor-shape-v1`)

A client can name the cursor it wants (`text`, `ew-resize`) instead of
uploading its own; GTK 4, Qt 6 and `foot` prefer this. scoot draws the shape
from **the installed cursor theme**: `[appearance] cursor_theme`, else
`$XCURSOR_THEME`, else `default`, at `cursor_size`. With no theme installed
(a minimal container), it falls back to [the built-in
cursors](./appearance.md#the-built-in-cursors). scoot also exports
`XCURSOR_THEME` and `XCURSOR_SIZE`, so a client that loads its own cursor
picks the same theme. Cursors are drawn only under `--tty`; `--nested` shows
the host's.

## Focus handoff (`xdg-activation-v1`)

A launcher can hand focus to the app it started, and a notification daemon
to the app its popup came from. So that this cannot steal focus, a token is
honored only if:

- **it was made from a real key or button event** that went to the client
  asking, within the last 10 seconds. A focus event does not count, so a
  launcher that mints its token from one (fuzzel, when you pick with the
  mouse) gets no activation;
- **it is redeemed within 30 seconds**, and only once;
- **the session is unlocked.**

A program scoot starts (a keybinding, `scoot msg action spawn`) gets a token
in `$XDG_ACTIVATION_TOKEN` (and `$DESKTOP_STARTUP_ID` while XWayland runs),
so a slow-starting app can still take focus when its window appears.

A refused token is invisible for a fresh launch, since a new window is
focused anyway, unless an agent's
[input](../msg/requests.md#input-for-one-window) opened it. It matters for an
app already running (Firefox, Chromium, any `GApplication` re-invoked from a
launcher): nothing maps, so it is not raised. Activation scrolls the window's column into view; scoot has no
urgency state to show instead when it refuses.

## Window icons (`xdg-toplevel-icon-v1`)

A client can name its window's icon. scoot draws no icons itself; a bar,
the window switcher or an agent reads the name from `scoot msg windows`'
`icon` field. An icon given as raw pixels instead of a name, and every X
window's icon, reads as no icon; bars find those from the app id through
`.desktop` files. Pixel buffers must be square and `wl_shm`.

## Input methods (`text-input-v3`, `input-method-v2`)

The two halves of IME support: an app binds `text-input-v3` to say there is
a text field, and an input method (fcitx5, ibus, an on-screen keyboard)
binds `input-method-v2` to compose into it. Without them `foot` logs "IME
will be disabled".

The focused text field follows keyboard focus, so it works in a layer
surface's search field too. The input method's candidate window follows the
text cursor. It never gets to a lock screen's password field, whose text would
pass through it. An input method
can grab the keyboard and type into the focused client, and there is no
client filter (see the trust model at the top). See
[Input method](../desktop/input-method.md) for setting one up.

## Output scaling

`[output] scale` sets the scale for every output, and an
[`[[outputs]]`](./outputs.md) entry sets one output's own. Each scale is
sent three ways:

- **`wl_output.scale`**: `ceil(scale)`, what an integer-only client draws
  at (`1.5` is sent as `2`).
- **`wp_fractional_scale_v1`**: the exact scale, to the nearest 1/120th,
  with `wp_viewporter` so the client can submit a matching buffer.
- **`wl_surface.preferred_buffer_scale`** (client `wl_compositor` v6 and
  up): the integer, alongside the fractional value.

Limits:

- **One scale per surface**: the scale of the output its window is placed
  on, re-sent when it moves. `scoot msg reload` re-applies scales live.
- **X apps** draw at one scale for every screen; see
  [X windows in the layout](#x-windows-in-the-layout).
- **`--nested` is scale 1 only.** The host owns the window's scale, so scoot
  warns and ignores `scale` and every `[[outputs]]` entry there.
- **Screenshots are physical pixels; layout coordinates are logical.** See
  [the rules an agent needs](../msg/index.md#rules-an-agent-needs).

## Single-pixel buffers

`wp_single_pixel_buffer_manager_v1`: a client can make a solid-color 1×1
buffer and scale it with `wp_viewporter`, instead of allocating memory for
it. These buffers count against the 512-buffer limit but use no fds.

## Pointer scrolling

Scrolls reach clients as their source sent them: a touchpad as finger
scrolling with continuous values and a stop at the end of the gesture, a
wheel with its detents, and [natural scrolling](./configure.md#touchpad) as the
scroll's direction. Clients that treat wheel and touchpad differently (Chrome does)
see what a bare compositor would send. Injected `pointer scroll` is a wheel;
see [requests](../msg/requests.md#requests).

## Relative pointer and pointer constraints

What games and 3D apps expect: the client locks or confines the pointer to
its surface and reads raw relative motion.

- **The surface under the pointer gets relative motion**, locked or not.
  Under `--tty`, unaccelerated deltas are libinput's raw ones; other sources
  apply no acceleration. Deltas are not clipped at a screen edge or a lock.
- **A lock holds the cursor still; a confinement keeps it on the surface.**
  A lock taken while the surface is unfocused waits until it is focused.
- **The session lock releases them**, and they come back when you unlock.
- **XWayland gets no relative motion for the move that leaves an X window**,
  so a click right after moving between two X apps lands where you aimed.
  X apps reading raw motion miss that one delta.

An agent moving the pointer during a game sees `ok` replies with a frozen
cursor; see [the rules an agent needs](../msg/index.md#rules-an-agent-needs).

## Drawing tablets (`tablet-v2`)

On `--tty`, tablet-aware clients (Krita, Xournal++) get pen pressure, tilt,
rotation, slider, wheel and barrel buttons. Every other client gets a pen
that moves the cursor and clicks: a tip tap is a left click. A tap on the
lock screen reaches the locker. **Pads, strips, rings and dials are not
supported.**

## Presentation-time feedback (`wp_presentation`)

A client learns when each frame reached the screen, or that it was
superseded first.

- **The timestamp is when the frame was handed off**: rendered under
  `--headless`, committed to the host under `--nested`, and the page flip
  issued under `--tty` (flagged `vsync`), up to one vblank before it shows.
- **`zero_copy`** marks a fullscreen window shown directly from its buffer
  on the GPU scanout tier.
- **`refresh` is always 60 Hz**, so a client pacing frames should trust the
  timestamps. **`seq` is zero** except under `--tty`.
- Only surfaces shown on that frame are stamped; while locked, only the lock
  surfaces.

## Rendering hints

- **`wp_alpha_modifier_v1` works**: a client sets an opacity multiplier on
  its surface and scoot blends it, for windows, layer surfaces, lock
  surfaces and cursors.
- **`wp_content_type_v1` is accepted and has no effect**: the `photo`,
  `video` or `game` label changes nothing.
