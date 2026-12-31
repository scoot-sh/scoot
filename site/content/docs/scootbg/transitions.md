---
title: Transitions between wallpapers
description: "Animate a wallpaper change on scootbg — bloom, curtain, dawn, dusk, fade, wipe, grow, duration, easing, feather, glow, and the [wallpaper] keys."
url: /scootbg/transitions/
sidebar_label: "Transitions"
order: 6
---

Animate the change from one wallpaper to the next, instead of landing
at once. Seven kinds: **bloom**, **curtain**, **dawn** and **dusk**
read the new picture and arrive along it; **fade**, **wipe** and
**grow** are the plain ones. Each has a duration and an easing curve.
A transition costs memory and CPU only while it runs.

```sh
scootbg set ~/Pictures/dune.jpg --transition bloom --duration-ms 1100 --glow '#fd8c60'
scootbg set ~/Pictures/paper.png --transition curtain --duration-ms 700
scootbg set '#101014' --transition fade --duration-ms 800
scootbg set ~/Pictures/city.png --transition wipe --angle 90 --feather 48
scootbg set ~/Pictures/grid.png --transition grow --position 0,0 --output DP-1
```

![Twelve frames in three rows — fade, wipe left to right, and grow from the center — from red #c03020 to blue #2060d0](/images/scootbg-transition-strip.png)

*Three rows of four frames: fade, wipe (left to right), and grow (from the center), from red to blue.*

Every shipped look sets its own: afterglow blooms from its wallpaper's
subject in its accent, and linen drops a curtain. `scoot
look apply` hands the look's transition to scootbg, so a look change
arrives through it.

While a transition runs, `query` reports it: `"transition":"bloom"`.
`set` returns once the last frame is on screen, and a newer `set`
mid-transition starts from the frame showing then.

With scoot's [`reduce-motion`](../scoot/configure.md#reduced-motion) on,
every transition is skipped and the new wallpaper shows at once, whatever
the flags or keys say. One that is running when you turn it on ends there.

## Options

Each flag has a matching `[wallpaper]` key, so scoot animates its own
changes the same way. Every key reloads live (re-applied on
`scoot msg reload` when the section changed).

| Flag / key | Type | Default | Example | Reloads live |
|---|---|---|---|---|
| `--transition` / `transition` | `none`, `fade`, `wipe`, `grow`, `bloom`, `curtain`, `dawn`, `dusk` | `none` | `--transition bloom` | yes |
| `--duration-ms` / `duration-ms` | integer ms, `0`–`60000` | `500` | `--duration-ms 1100` | yes |
| `--easing` / `easing` | `linear`, `ease-in`, `ease-out`, `ease-in-out`, `smooth` | `ease-out` | `--easing linear` | yes |
| `--angle` / `angle` | degrees as a number (wipe, curtain) | `0` for a wipe, `90` for a curtain | `--angle 90` | yes |
| `--position` / `position` | `X,Y` fractions, each `0`–`1` (grow, bloom) | `0.5,0.5`; a bloom finds its own | `--position 0.83,0.47` | yes |
| `--feather` / `feather` | integer px, `0`–`8192` (wipe, grow); drawn at most 35 % of the sweep | 3 % of the output's shorter side | `--feather 48` | yes |
| `--glow` / `glow` | `#rrggbb` | none | `--glow '#fd8c60'` | yes |

**The feather is capped by the sweep**: a feather wider than 35 % of the
distance the front travels (for a wipe, the output's extent along
`--angle`; for a grow, the distance from `--position` to the farthest
corner) is drawn at 35 %, so one setting works on every output size.

A transition flag without `--transition` is refused (exit 2); with an
explicit `--transition none` the rest are ignored. A flag the kind does
not read (an `--angle` on a fade, a `--feather` on a bloom) is accepted
and ignored. `clear` takes no transition and lands at once: there is
nothing to blend. In TOML the keys are strings:

```toml title="config.toml"
[wallpaper]
image = "/home/me/Pictures/dune.jpg"
transition = "bloom"
duration-ms = "1100"
glow = "#fd8c60"

[wallpaper.output."DP-2"]
image = "/srv/city.png"
transition = "wipe"
angle = "90"
feather = "0"
```

Each table stands alone, as for the wallpaper itself: an output's
change does not take the top level's transition, and an output with no
table follows the top level.

## The kinds

**Bloom** opens the new wallpaper from a point and grows outward, the
front pulled ahead where the new picture is bright, so it follows the
picture's own light: on a city at night it runs along the neon first.
It opens from `--position` when given; otherwise from the new picture's
brightest region (its largest bright mass, not a single hot pixel);
on a picture with no region clearly brighter than the rest, or a solid
color, from the center. A shipped look gives the position of its own
subject (the sun, the crescent, the peak), which scootbg cannot see in
the pixels.

```sh
scootbg set ~/Pictures/dune.jpg --transition bloom --duration-ms 1100 --glow '#fd8c60'
```

**Curtain** drops the new wallpaper in from an edge on a soft front,
lightly textured by the new picture. `--angle` picks the edge with a
wipe's convention; the default, `90`, is from the top:

```sh
scootbg set ~/Pictures/paper.png --transition curtain --duration-ms 700
```

**Dawn** turns the new picture's highlights and its top first; **dusk**
its shadows and its bottom first. Both are paced evenly on any picture
(the same share of the screen turns per unit of time) and follow the
picture's large masses of light rather than small details. They are
slower and read as a double exposure on a drawn wallpaper; they suit a
change of light, such as a day-to-night switch:

```sh
scootbg set ~/Pictures/night.jpg --transition dusk --duration-ms 1400 --easing smooth
```

**Fade** blends every pixel from old to new. It is the most expensive
kind per frame:

```sh
scootbg set '#101014' --transition fade --duration-ms 800 --easing smooth
```

**Wipe** sweeps an edge across at `--angle` degrees, clockwise from the
positive x-axis: `0` brings the new wallpaper in from the left edge,
`90` from the top, `180` from the right, `270` from the bottom. The
edge is `--feather` pixels soft; `--feather 0` is a hard edge:

```sh
scootbg set ~/Pictures/city.png --transition wipe --angle 90 --duration-ms 600
```

**Grow** grows a disc of the new wallpaper from `--position` (fractions
of the width and height; `0.5,0.5` is the center) until it covers the
output, with a `--feather`-pixel soft edge (`0` is hard):

```sh
scootbg set ~/Pictures/grid.png --transition grow --position 0,0
```

**Glow.** `--glow` lights the soft front of a bloom, curtain, dawn,
dusk, or a feathered wipe or grow with a color, strongest in the middle
of the front and gone at both ends. The shipped looks that bloom use
their accent. A fade or a hard wipe or grow has no front to light.

At `t = 0` every pixel is old and at `t = 1` every pixel is new,
exactly, with no stray line of either side.

## How it works

Transitions are drawn on the CPU, paced by the compositor's frame
callbacks. Progress comes from the clock, so a slow frame drops frames
rather than falling behind. Bloom, curtain, dawn, dusk and a feathered
wipe or grow redraw only the front as it moves, costing from a fifth of a
fade per frame to just under one. When the last frame lands the extra
buffers are freed, and an idle daemon costs what a static wallpaper does.
If memory runs out, the transition ends at once at the final wallpaper.

> **Symptom:** *the change lands at once, no animation.*
> No `--transition` on the request (the default is `none`), a zero
> duration, a `clear` (always instant), or scoot's `reduce-motion` is on. With a `[wallpaper]` section,
> check the keys are strings and the table you mean carries them.
>
> **Symptom:** *a bloom opens from the middle of my photo.*
> The photo has no region clearly brighter than the rest. Give it a
> `--position X,Y` (fractions of the width and height).
>
> **Symptom:** *a wipe or grow has a soft edge I did not ask for.*
> A wipe and a grow are soft by default (3 % of the shorter side).
> `--feather 0` gives the hard edge.
>
> **Symptom:** *`set` says `unknown transition` / `bad duration` / ...*
> The value is not one listed above. Durations and feathers are digits
> (`0.5` is not one); angles are plain numbers (`90deg` is not one);
> positions are two fractions with a comma (`0.5, 0.5` with a space is
> not one); a glow is `#rrggbb`.
>
> **Symptom:** *an older scootbg refuses the section.*
> The newer keys and kinds need the scootbg that knows them: update
> scootbg (it ships with scoot), or drop them.

## See also

- [The `[wallpaper]` section](./index.md#the-wallpaper-section) — the
  keys above in scoot's config, and what wins when both change.
- [CLI reference](./cli.md) — when `set` returns with a transition,
  and the `query` output mid-flight.
- [Troubleshooting](./troubleshooting.md) — transitions refused or
  landing at once.
