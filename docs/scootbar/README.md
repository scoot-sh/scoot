# scootbar

A status bar for scoot, and for any compositor with `wlr-layer-shell-v1`.
The user guide is on the site: [scootbar](https://www.scoot.sh/scootbar/),
with [modules](https://www.scoot.sh/scootbar/modules/),
[the CLI and agent interface](https://www.scoot.sh/scootbar/cli/) and
[the config file](https://www.scoot.sh/scootbar/configure/). Testing is in
[TESTING.md](../../crates/scootbar/TESTING.md); the plan is in the
[backlog](https://linear.app/yackey-labs/document/scoot-c973b50a80c4).

```sh
scootbar daemon --font /path/to/DejaVuSans.ttf &            # a clock, centered
scootbar daemon --left workspaces --center clock --font /path/to/DejaVuSans.ttf &
nix run github:scoot-sh/scoot#scootbar-demo                 # with a font, from Nix
```

## What it is for

- **The lowest resource use of any bar at the same scope**, checked at
  every milestone against the last one and against other bars in the
  [resource ratchet](https://linear.app/yackey-labs/issue/YAC-515). A loss
  is a finding to fix.
- **Event-driven, no polling**: one `poll(2)` loop. A minute clock wakes it
  once a minute and each frame brings one `wl_buffer.release`, so the bar
  idles at 2 wakeups a minute; with no module, 0.
- **Standard protocols first** (`ext-workspace-v1`, layer shell), so it
  runs on other compositors as scootbg does.
- **Interactive at no cost until used**: a bar with no pointer binding
  never takes the pointer.
- **Configurable without restarting, and readable as data**:
  `scootbar msg reload` applies an edit live, and `query`, `layout`,
  `invoke` and `subscribe` let an agent read and press modules without
  pixels.
- **GPU-free**: `wl_shm` buffers at the output's real device pixels.

Baselines and measurements:
[scootbar: baselines and measurements](https://linear.app/yackey-labs/document/scootbar-baselines-and-measurements-730fe8dc5f48).
