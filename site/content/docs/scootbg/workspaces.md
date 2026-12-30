---
title: A wallpaper per workspace
description: "Show a different wallpaper on each workspace with scootbg — set --workspace, switching, preloading, and what it costs."
url: /scootbg/workspaces/
sidebar_label: "A wallpaper per workspace"
order: 7
---

A different wallpaper on each workspace: while workspace 2 is active,
the outputs show one image; on workspace 1, another. It works on any
compositor with the `ext-workspace-v1` protocol, not only scoot, and
costs nothing when no mapping exists.

```sh
scootbg set '#1e1e2e'                              # the base, every output
scootbg set ~/Pictures/focus.jpg --workspace 2     # while workspace 2 is active
scootbg set ~/Pictures/code.jpg --workspace 2 --output DP-1  # ... on one output
scootbg clear --workspace 2                        # take that mapping back off
scootbg query                                      # actives and mappings, one JSON line
```

Workspaces are named by the compositor: `"1"`, `"2"`, ... on scoot (the
1-based position, as `query` lists it per output under `"workspace"`).
Other compositors announce their own names (`"web"`, `"code"`); the
mapping keys on that string either way. On scoot the names are
positions, not identities: closing the last window on workspace 3 drops
it and renumbers what follows, and a mapping for `"3"` follows position
3. A mapping for a workspace that does not exist yet waits for it.

## How switching works

Switch workspaces as usual (keybinding, bar, `scoot msg action
focus-workspace-index 1`): the output fades — or lands at once —
through the transition the mapping was set with (`--transition fade`
beside `--workspace`, as [`set` takes them](./cli.md#commands)). `query`
reports the switch the same way it does a `set`: `"shows"` is what is
on screen, and `"workspace"` names the active one.

```sh
scootbg set ~/Pictures/calm.jpg --workspace 1 --transition fade --duration-ms 800
scootbg set ~/Pictures/loud.jpg --workspace 2 --transition wipe --angle 90
```

Each output switches on its own: on two outputs, workspace 2 on the
left screen never disturbs the right one's. A mapping without
`--output` covers every output; one with `--output` covers only that
connector (kept by name, so it survives unplug and replug). Where both
cover an output, and where the base `set` covers it too, the newest
change wins — one timeline: a `set` newer than a `set --workspace`
covers it until a still newer `set --workspace`. `clear --workspace`
takes one mapping off (that output falls back to its own wallpaper);
`clear` without it leaves the mappings in place under the newer clear.

## What it costs

Mapped images are decoded and scaled in the background when they are set,
and kept ready, so a switch is instant. That holds one output-sized
buffer per mapped image per output size: about 33 MB at 4K, shared
between outputs of one size. Four workspaces with four 4K images hold
about 132 MB; mapping the same file twice holds it twice. Colors cost
nothing, and `clear --workspace` frees its image at once. Past 64 live
mappings a `set --workspace` is refused naming the cap — clear one first.

## Animated images

A mapped animated image shows its first frame, like any image, under
the same caps (64 frames, 64 MiB of frames), checked when the mapping is
set; `--no-animate` stills it:

```sh
scootbg set ~/Pictures/anim.gif --workspace 2                # first frame, caps checked
scootbg set ~/Pictures/anim.gif --workspace 2 --no-animate   # first frame, caps skipped
```

A `--no-animate` still is not saved: after a restart the caps are
checked again. The `[wallpaper]` workspace tables have no `animate` key,
so map a still or a smaller file there. A slideshow cannot be mapped per
workspace (usage error, exit 2).

Without the compositor's workspace protocol (sway has none), mappings
are recorded and saved all the same, and the base wallpaper shows; the
daemon says so once on stderr.

## Saved and restored

Every `set --workspace` and `clear --workspace` is saved in the
profile's state file like any choice, and restored at the next start,
transition included.

Scoot's `[wallpaper]` section manages the same mappings: `[wallpaper.workspace."2"]`
for every output, `[wallpaper.output."DP-1".workspace."2"]` for one output
alone, each with the same image/color keys plus transition keys as any
other table, each standing alone. An empty workspace table takes that
mapping back off; a workspace table you remove from the section leaves its
live mapping alone. Whichever you changed last wins: a `set --workspace`
made since keeps showing until the section itself changes — see [the
section](./index.md#the-wallpaper-section).

> **Symptom:** *the workspace wallpaper never appears; the base stays.*
> The compositor has no `ext-workspace-v1` (the daemon says so once on
> stderr), the workspace name does not match what the compositor
> announces (`query`'s `"workspace"` shows the exact string to map), or
> a newer `set` covers the older mapping. `query`'s `"workspaces"` lists
> what is mapped.
>
> **Symptom:** *switching shows the old wallpaper for a moment first.*
> The image was not ready yet (set before its output had a size, or the
> output just resized). The next switch is instant; if it persists,
> `draw_error` in `query` says why the draw failed.
>
> **Symptom:** *`set --workspace` says too many workspace wallpapers are
> mapped.*
> Past 64 mappings: `scootbg query` lists them under `"workspaces"`;
> `scootbg clear --workspace NAME [--output NAME]` frees one.

## See also

- [CLI reference](./cli.md#commands) — when `set --workspace`
  returns, and its exit statuses.
- [Transitions](./transitions.md) — the kinds a switch animates
  through.
- [Restore](./restore.md) — profiles, the state file, and what
  `--no-restore` skips.
