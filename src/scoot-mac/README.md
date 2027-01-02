# scoot on a Mac

A trial: scoot's columns and workspaces for the windows of a Mac, by Apple's public calls alone. No system setting or
protection is turned off. It is no part of a release yet.

## Try it

It needs Apple silicon, macOS 15 or later, and Xcode's command line tools.

    scripts/mac-build                                   # makes build/Scoot.app
    build/Scoot.app/Contents/MacOS/scoot-mac            # Control-C ends it

macOS asks once whether it may move windows: in System Settings, Privacy & Security, "Accessibility", which macOS 27.3
calls "System & App Protection Override". There you can allow it for some programs only; then only those are tiled.
Started from a terminal, it is the terminal that is asked about. `open build/Scoot.app` has macOS ask about scoot itself.

| Keys, with Control and Option | |
|---|---|
| H and L, or the arrows left and right | the column to the left or right; with Shift, move this one there |
| J and K, or the arrows down and up | the window below or above; with Shift, move this one there |
| [ and ] | into the column beside it, or out of its own |
| Page Down and Page Up | the next or last workspace; with Shift, take the window along |
| 1 to 9 | that workspace; with Shift, take the window along |
| R, M | the next width; as large as the screen |
| comma and period | the screen to the left or right |
| Shift E | end it: every window comes back into view |

`--app com.apple.TextEdit` tiles that program only, and may be given more than once. `--no-bar` and `--no-keys` leave those out.
Was it killed? `scoot-mac rescue` brings back what it had hidden; so does starting it again.
For scripts it reads words of `scoot msg`, one command a line, on standard input (`focus-column left`), and answers `windows`. It knows
those that the keys above stand for. `focus-workspace-index` counts from 0, where the key for the first one is 1.

## How it works

`scoot-tiler` holds every rule: news in, orders out, on top of `scoot-core`, and no name of any platform. It is tested on Linux
with all else, against a Mac that is pretended in `pretend_mac.blood`: late news, sizes that programs refuse, windows that come back.
What is here only asks the Mac and does as it is told: `mac.m` makes the calls, `main.blood` passes news and orders on.
Linux has a rim of its own, the compositor, and uses none of this. Another system would need another rim, not another tiler.

- **A hidden window is parked** in a lower corner of its screen with one point showing, as macOS pulls back what shows none.
  It is not resized, since that takes its program ten times as long as a move.
- **Each program has a queue of its own**, so one that hangs holds up no other, and a window goes straight to the newest place asked for.
- **Nothing is polled** but the mouse button, while one is held on a window that moves. With no news it does not wake.

`live/live.py` plays with it on a real Mac, and asks the window server what came of it. Only the CI job "Mac" runs it, when someone starts it: no change waits for a Mac.
On 2027-01-02, on one of GitHub's with macOS 26.7.3 and five windows: in place 25 to 118 ms after a command (three runs), 10 MB of memory, at most 10 ms of processor time in 10 idle seconds.

## Known limits

- It knows nothing of the Mac's own Spaces: use one for each screen, and scoot's workspaces in it.
- A window that macOS shows in full screen leaves the columns, and comes back in a new one.
- Control and Option are VoiceOver's keys too: with VoiceOver, use `--no-keys`.
- The tabs that macOS itself puts on a window may be taken for windows when you switch between them.
