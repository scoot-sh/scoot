# Bar shapes and module chrome: evidence

The raw runs behind the PR that adds `[bar] shape`, `[bar] chrome` and the
workspaces `pill-shape = "underline"`
([resolved entry](../../../../docs/scootbar/backlog/resolved/bar-sections-islands-done.md)).
Cloud container, 4 CPUs, no dev VM, so no `--tty` run (the change is a
client's paint and input region; no backend code moved).

## Render cost (`shape_repaint-e54e595.txt`)

`render::tests::shape_bench::shape_repaint_cost` at `e54e595` (review
round 1, rebased on `95471d9`), release, pinned to one CPU, two runs:

```sh
CARGO_TARGET_DIR=... cargo test -p scootbar --release --bin scootbar --no-run
taskset -c 2 cargo test -p scootbar --release --bin scootbar -- --ignored --nocapture shape_repaint
```

Columns: kind (`full`: a paint from an empty record; `tick`: one module's
text changes, the clock's minute), scale, combo, surface pixels, median us,
5th percentile us (best of three passes). The rig is a 1920x36 bar (the
surface grows by the shadow's room), three modules (left, center, right),
radius 14, opacity 0.86 and, unless the row says `noshadow`, the `soft`
shadow. Every module sits at its capsule's end, inside a corner square:
the case where the first round repainted every capsule.

Run 1, median / p5, us (run 2 within 1 us at 1x):

| combo | full 1x | tick 1x | full 2x | tick 2x |
| --- | --- | --- | --- | --- |
| span (today) | 174.3 / 169.3 | 1.3 / 1.2 | 712.0 / 681.3 | 3.4 / 3.2 |
| islands | 70.2 / 64.7 | 6.5 / 6.0 | 248.7 / 224.9 | 16.8 / 16.0 |
| island | 52.1 / 49.4 | 5.8 / 5.6 | 202.3 / 194.9 | 19.6 / 18.0 |
| span + chips | 191.8 / 186.4 | 5.0 / 4.8 | 773.2 / 740.0 | 14.6 / 14.2 |
| islands + chips | 81.4 / 79.4 | 9.4 / 9.1 | 313.0 / 287.5 | 27.2 / 26.5 |
| span + separators | 174.9 / 170.0 | 1.3 / 1.3 | 714.0 / 681.2 | 3.4 / 3.2 |
| span, no shadow | 106.3 / 103.5 | 1.3 / 1.2 | 418.9 / 400.1 | 3.4 / 3.2 |
| islands, no shadow | 39.9 / 38.7 | 6.0 / 5.6 | 130.6 / 121.9 | 16.0 / 15.4 |

A capsule's tick is a slice now in every case but a `[state]` ladder:
6.5 us at 1x against 63 us in the first round (`dff3851`, which repainted
every capsule when a shadowed capsule's end module changed). The slice
blends its columns over a cleared slice (and repaints the shadow cut to
them) where a `span` bar's stores its fill, so it costs ~5 us more than a
`span` tick. The VM ran about 10% slower than for the first round's file
(span full 174 against 158 us at 1x).

## The span path before and after (`depth_repaint-base-3c5fdaf-vs-head.txt`)

The existing `depth_repaint_cost` bench on base `3c5fdaf` (its own
worktree and target dir) and on the branch, alternating base and head.
The first two rounds (head first) read head ~20% slower at 1x and equal at
2x; swapping the order (base first, output below, verbatim) moves the
difference to whichever ran first, so it is the VM's frequency state, not
the code:

```
== base depth 1
full 1x none-solid 69120 49.9 48.3
span 1x none-solid 69120 1.2 1.1
full 1x soft-solid 99840 135.5 130.1
span 1x soft-solid 99840 1.2 1.1
== head depth 1
full 1x none-solid 69120 40.3 40.2
span 1x none-solid 69120 1.0 1.0
full 1x soft-solid 99840 108.5 108.2
span 1x soft-solid 99840 1.0 1.0
== base depth 2
full 1x none-solid 69120 48.4 47.0
span 1x none-solid 69120 1.2 1.1
full 1x soft-solid 99840 130.3 126.5
span 1x soft-solid 99840 1.2 1.1
== head depth 2
full 1x none-solid 69120 48.4 47.0
span 1x none-solid 69120 1.2 1.1
full 1x soft-solid 99840 130.5 126.5
span 1x soft-solid 99840 1.2 1.2
```

## The default bar against `origin/main`

`scripts/default-desktop-shot.sh` (PROFILE=laptop, no user config) for
afterglow and linen, once with base `95471d9`'s `scootbar` and once with
the branch's (`e54e595`; every other binary the branch's), comparing the
top 64 rows:

- afterglow: 60 pixels differ, bbox (1789, 15)-(1799, 25), worst 46
  levels: the bell badge's cutout. Base cut it as an opaque ring of the
  bar's background on a bar at 0.86, a near-black halo; the branch cuts it
  in what is under the badge (`screenshots/badge-ring-afterglow-base-vs-head.png`).
- linen: only the clock (bbox x 1853-1900; 3:08 then 3:09). Linen's bar
  is opaque, so its cutout was already the bar's color.

The first round (code `dff3851`, base `3c5fdaf`) measured these rows
byte-identical, clock included, before the badge fix.

## Clicks between capsules (`clickthrough.sh`)

scoot `--headless` (1600x1000), two foot windows, a floating bar
(`exclusive = false`) with workspaces left and the clock right. Focus on
window 1, then `scoot msg pointer click 1100 27` (over window 2, where a
`span` bar is and capsules are not):

```
after click (1100,27) shape=span: [1]      the bar takes it
after click (1100,27) shape=islands: [2]   window 2 gets it
after click (1100,27) shape=island: [2]    window 2 gets it
```

Idle wakeups, `voluntary + nonvoluntary ctxt_switches` of scootbar over 10 s
with the pointer away, `chrome = "chips"`: 0 for `span`, 0 for `islands`.

## Screenshots (`screenshots/`)

All 1920x1080. `native-*` from `scripts/default-desktop-shot.sh`
(PROFILE=laptop); variants set as the look's own `[apps.scootbar]` keys in
a copy of `looks/` (`LOOKS_DIR`), so the built-in default bar stays and
only the shape changes. `lab-*` from headless Chromium at deviceScaleFactor
1.3079 (the lab's output scaled back to 1:1), native fidelity, the built-in
default bar, the same keys through `lab.setTokens`.

- `native-{afterglow,linen}-default-desktop.png`, `lab-…-default-desktop.png`:
  zero config (only the badge's cutout differs from `origin/main`, above).
- `badge-ring-afterglow-base-vs-head.png`: that cutout, 6x.
- `native-{afterglow,linen}-islands-chips-underline-desktop.png`.
- `bar-{afterglow,linen}-native-vs-lab.png`: the bar strip for `default`,
  `islands`, `island` + `separators`, `islands` + `chips` + underline, and
  `chips`; native above, lab below. The lab draws its sample data (more
  modules; `LAB_APPROXIMATIONS` `default-bar-sample-data`).
