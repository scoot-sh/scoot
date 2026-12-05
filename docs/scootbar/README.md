# scootbar

A status bar for scoot, and for any compositor with `wlr-layer-shell-v1`.
It starts as a clock, gains workspaces, and grows by modules.

> **Status: early.** `scootbar daemon` puts a bar with a clock on every
> output (or the ones you list), reserving its space, across outputs coming and going; the flags
> are in [cli.md](https://www.scoot.sh/scootbar/cli.md). Workspaces are one flag away
> (`--left workspaces`: each output's numbers with the active one
> marked, click to switch). Every module answers the pointer: clicks,
> scrolls and hover run a module action, a command or a request to scoot
> that the config binds ([pointer input](https://www.scoot.sh/scootbar/modules/#pointer-input), M4's
> [first step](https://linear.app/yackey-labs/issue/YAC-1042)), and
> the config can define a `button`, a `push` target for `scootbar msg set`
> and an `exec` module that streams a command's output, with no Rust
> ([how](https://www.scoot.sh/scootbar/modules/#button-push-and-exec-modules)). A module can open a popup
> under itself, drawn from its own state: the volume slider is the first
> and the network list the second
> ([popups](https://www.scoot.sh/scootbar/modules/#popups)), and a module's tooltip is shown under it after
> a hover delay ([tooltips](https://www.scoot.sh/scootbar/modules/#tooltips)). That is M1's
> [skeleton](https://linear.app/yackey-labs/issue/YAC-1069) and its
> [module API and clock](https://linear.app/yackey-labs/issue/YAC-1010),
> and its [Nix package](https://linear.app/yackey-labs/issue/YAC-1022), which
> ships M1's `nix run`: a clock you can run in one command. Its
> [testing and CI](https://linear.app/yackey-labs/issue/YAC-1070) closes M1:
> snapshot, harness and fuzz layers, a CI path of the bar's own, and the
> benchmark script ([testing.md](../../dev/research/scootbar-testing.md)). M0, the
> measuring milestone, is done: the competitor baselines below, and the
> font rasterizer and clock choices, recorded in
> [the dependency record](https://linear.app/yackey-labs/issue/YAC-966). M6
> shipped a system tray (the StatusNotifierItem watcher and host, on
> a hand-rolled D-Bus client: [the module](https://www.scoot.sh/scootbar/modules/#tray), menus included), the media module (what the MPRIS players
> are playing, with play/pause, next and previous:
> [the module](https://www.scoot.sh/scootbar/modules/#media)), and the bluetooth module (the
> adapter's power and the connected devices over BlueZ, on the system bus:
> [the module](https://www.scoot.sh/scootbar/modules/#bluetooth)). The plan, milestone by milestone, is the
> [backlog](https://linear.app/yackey-labs/document/scoot-c973b50a80c4).

```sh
scootbar daemon --font /path/to/DejaVuSans.ttf &            # 3:07 pm, centered
scootbar daemon --clock-format '%a %d %b %H:%M' --right clock &
scootbar daemon --left workspaces --center clock --font /path/to/DejaVuSans.ttf &
                                                            # workspaces on the left, the clock centered
nix run github:scoot-sh/scoot#scootbar-demo                 # with a font, from Nix
```

From Nix, `packages.<system>.scootbar` is the bar with no font in its
closure (give it `--font`), and `scootbar-demo` the same bar with DejaVu
Sans as its default font ([scootbar on the site](https://www.scoot.sh/scootbar/)).
`programs.scootbar` (home-manager and NixOS modules, a restarting user
service, Stylix defaults when Stylix is in use) is documented there too
([programs.scootbar](https://www.scoot.sh/scootbar/)).

Every option lives in `$XDG_CONFIG_HOME/scoot/bar.toml` too (the flags
override it, at start-up and on every reload), and the running bar answers
`scootbar msg query` with each module's state as JSON — the agent hook,
the bar read as data instead of OCR. `msg layout` says where each module
is, `msg invoke` presses one, and `msg subscribe` streams what changes
([the agent interface](https://www.scoot.sh/scootbar/cli.md#the-agent-interface)). The keys, the file and
the commands are in [cli.md](https://www.scoot.sh/scootbar/cli.md#the-config-file).

## What it is for

- **The lowest resource use of any bar at the same scope**, checked at
  every milestone against the last one and against the bars below, in the
  [resource ratchet](https://linear.app/yackey-labs/issue/YAC-515). A loss is a finding to fix.
- **Event-driven, no polling**: one `poll(2)` loop, and idle wakeups are a
  measured row. A minute clock's timer wakes it once a minute (M0's spike
  clock [measured](https://linear.app/yackey-labs/issue/YAC-966)
  it), and each frame it draws brings one `wl_buffer.release` from the
  compositor, so the bar idles at 2 wakeups a minute (the target, [ratified](https://linear.app/yackey-labs/issue/YAC-515)); with no module, 0.
- **Standard protocols first** (`ext-workspace-v1`, layer shell), so it
  runs on other compositors as scootbg does.
- **Interactive at no cost until used**: a module's `on-click` and
  `on-scroll-*` keys run an action or a command, hover repaints one module,
  and a bar with no binding never takes the pointer at all.
- **Configurable without restarting, and readable as data**: the file
  holds every option, `scootbar msg reload` live-applies an edit, and
  `scootbar msg query` reads each module's state as JSON, `layout` and
  `invoke` let an agent press a module with no pixels to hunt, and
  `subscribe` streams changes, one batch a frame at most and nothing with no
  subscriber — for daily driving and for agents alike.
- **GPU-free**: `wl_shm` buffers at the output's real device pixels.

The competitor baselines and scootbar's own measurements are in Linear: [scootbar: baselines and measurements](https://linear.app/yackey-labs/document/scootbar-baselines-and-measurements-730fe8dc5f48).
