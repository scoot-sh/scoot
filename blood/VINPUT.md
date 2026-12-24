# Remote control in the Blood compositor

`zwlr_virtual_pointer_manager_v1` 2 and `zwp_virtual_keyboard_manager_v1` 1, with
`[virtual_input] enabled` and `binds`: what wayvnc, wtype and wlrctl need. Off unless asked for,
as in Rust. All of it ran headless; a real keyboard or mouse beside a virtual one was never tried.

| Files in `scoot/` | What |
| --- | --- |
| `grip` | who holds which key and button. Pure |
| `far` | the two protocols: what a client asks for becomes a list of deeds. No effects |
| `chart` | a stranger's keymap, and which key of ours gives the same symbol |
| `remote` | one way in for hands, the control socket and devices; does the deeds |
| `pass` | an input method's own keyboard, which goes around its grab |

## What is proven, and how

- **Real programs** (`bench/far-tools.sh`): a VNC client through wayvnc, then wtype and wlrctl,
  type, click, drag and scroll into foot. 12 steps, 293 bytes out of the terminal and the picture the
  VNC client sees are the same in Rust and Blood, and in Rust twice.
- **Every event** (`bench/compositor-talk.py`): @SCENES@ The 21 new scenes cover offers, motion,
  buttons, wheels, wrong requests, keymaps, keys held by several, bindings on and off, the switcher,
  the lock, outputs that go, reload, idleness and input methods. What differs on purpose is printed
  with "but", and is below.
- **Who holds what**: `pkg/verify` walks every order in which a hand and two devices press, let go and
  vanish. A thing is down exactly as long as somebody holds it, and clients are told once.
- **Hostile keymaps** (`bench/far-hostile.py`, and in the tests): too long, cut short, pipes, sockets,
  devices, folders, 260 KB of includes, 300 damaged ones. Blood lives through all. @HOSTILE@
- **No memory** is taken to move the pointer, press a key or turn the wheel from afar
  (`@budget(max_heap_allocs: 0)`), and no descriptor stays open.
- **@TESTS@ tests** in `scoot/`, 25 of them new. **32 planted bugs** (`far-bugs.txt`): 25 were noticed
  at first. Six gaps got tests, one turned out to be needless code, which is gone; another bug took its
  place in the list. All 32 are noticed.

## What it costs

@LOAD@ Processor time of the compositor for one, in microseconds, medians of 5 (`bench/far-cost.py`):

| | Rust | Blood |
| --- | --- | --- |
@COST@
| Build from nothing | 132 s (known, not measured again) | 34 s, 208 MB of cache |
| Build after an edit | about 91 s (the same) | 6 s |

The builds were timed once, at a load of 22, before X11 was merged. **No win:** a new keymap costs
the same or a little more here. Both spend that time in libxkbcommon.

## What Blood made better

- **Safer:** a keymap is copied from the file, never mapped. Rust maps as many bytes as the client says,
  so a file of 100 bytes that says 8 KB ends the Rust compositor with SIGBUS and every program with it.
- **Shorter:** 342 lines of code against 853 in `virtual_input.rs`; both leave out comments, blank
  lines and tests, and Rust's rest on Smithay for the held keys.
- One set of who holds what replaces a list of held keys per device, two sets of swallowed keys and a
  button mask. "Let go of everything" is one loop, for a client that crashes, a lock and a terminal
  switch.
- A null from libxkbcommon ended the program before: a keymap that did not compile was enough. The tests
  found it.

## What Blood made different

- **Limits Rust does not have:** a keymap has at most 512 KB and names 64 parts, and must be a plain file
  on a local disk or in memory. A client has at most 64 virtual devices. More is ignored, or for
  devices is the client's end.
- Keys an input method gives back reach the application. In Rust they go back to the input method.
- When a device goes, clients are not told again that no modifier is down.
- The file's refusal at a reload has the same words, but for the parser's own.

## Bugs found in Rust

Seen in both programs side by side:
1. The cut keymap above: SIGBUS.
2. A device presses a key, brings another keymap, lets go: the key stays down until the device is gone.
3. While the control socket holds a button, a device's click presses it again and lifts it.
4. An input method's own keyboard types into its own grab, so its keys never reach the application.
5. 260 KB of includes stop everything for @STALL@.

Both have this one, as clients only ever get the compositor's keymap: `wtype Hello` types `hello`.
A symbol finds its key, but shift is not pressed for it. A VNC client presses shift itself and is fine.

## Still shaped like Rust or missing

- That last one: Blood follows Rust until Rust is fixed.
- `bench/compositor-talk.py` differs in `hotplug` only, as the Rust release build has no way to plug
  an output in for a test.
