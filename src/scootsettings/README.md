# scootsettings: the settings window

`model` says which rows a page has and how each is set; `ui` is the state behind them, without a screen: what is chosen, open, held and
still to be sent. `frame` lays that out as pieces and as places for the pointer, and `paint` puts on screen only the rows of pixels whose
pieces changed. `app` is the loop between scoot's socket (`link`) and the window. `desk` is where screens go that are dragged, `layouts`
the keyboard layouts that xkb knows, `look` the colors and the font.

- Nothing is saved here. Every change is a `set` on scoot's socket, and what is shown is what scoot then says; so two windows, `scoot msg
  set` and an edited config never disagree with it for long.
- One `set` is on its way at a time. A newer value for the same keys takes the place of one that waits, so a key that is held down sends
  its first and its last place.
- A level is set where it is let go, not on the way.
- A resolution is always tried (`for_ms`). Scoot counts the time and goes back, also when this window is gone.
- Screens that have places of their own get new ones with another size or scale (`desk.grown`): a gap between two would hold the pointer up.
- At rest it waits for its two sockets and draws nothing.
- `app_storm_tests` plays anything in any order and compares with a window painted whole; `bench/planted/settings-window.txt` has the bugs
  that the tests must notice.
