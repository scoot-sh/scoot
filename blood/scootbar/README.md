# scootbar: the bar

Modules are an enum (`module.blood`); each place that tells them apart is a `match`. `modules` holds what runs, `painter`
draws it, `hands` and `pointer` say what was hit, `answers` and `report` speak on the control socket. `flags.blood` has
each setting once: flag, key in `bar.toml`, value, default and help.

| About | Files |
|---|---|
| Popups | `sheet` (rows of words, a face, what a press does), `sheets` (which module has which), `sheet_plan`, `sheet_hand`, `sheet_paint`, `slide`, `pops` (the surfaces), `popups` |
| Tooltips and toasts | `tip`, `toast`: the same kind of surface as a popup, with one enum of states. A toast is a subsurface of the bar, which needs no answer from the compositor, where that gives the same pixels (`Order.beside`, `Screen.free`), and else a popup |
| D-Bus | `buses` is the only file with sockets: one session bus for media and tray, one system bus for bluetooth. `asking` says when to ask a program again, `gate` how often to draw |
| Tray | `tray`, `tray_serve` (being the watcher), `tray_menu`, `tray_menus`, `tray_icon`, `tray_theme` |
| Looks | `worn`, `fade`, `letters`, `looks` (the module). A look starts nothing anew: an open popup stays and wears it |

## Otherwise than Rust, on purpose

- Some pixels by 1 of 255, and the shadow goes on around a popup's round corners. Scrolls act at once, not after 16 ms.
- An `exec` whose icon alone changed keeps its command through a reload.
- A popup that changes keeps its surface, and its lit row and pressed button by their words (a tray item's by its number too): Rust's by their number, so
  that Enter may join another network than the one lit, and not at all when its size changes.
- A menu too tall for the screen is cut to it and scrolls. Rust's runs past the edge, and its last rows cannot be seen.
- A tray item that needs attention and names no icon for it keeps its own. Icon files may be links that stay in the icon's
  directory or end in the Nix store. At most 1024 rows in a menu and 64 hosts.
- `daemon --check` does not start the modules, so it lacks their "note:" lines. Config and JSON errors are worded otherwise.

## Could be better

- `tray` has three flags (`keeping`, `keeper`, `listing`) and `pops` three (`ready`, `waits`, `dirty`) where one enum each
  could say which go together.
- `popups` is written on the whole bar; a core that says what opens and closes would let its orders be walked.
- Under sway no key reaches a menu. The bar would have to ask for the keyboard, and each way to do that was tried: on demand
  works only if it is asked for before the press, and then, as exclusive does, takes the keys from a password prompt on
  another monitor. When the menu closes the window has them, not the prompt; when the bar is killed, nobody.
- A picture icon is held twice, up to 4 MB each. A changed `font-size` restarts the modules when there is an `[output]` table.
- A reload with a module missing starts all modules anew, to try that one again, as in Rust.
