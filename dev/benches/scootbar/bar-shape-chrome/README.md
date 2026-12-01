# Bar shapes and module chrome: evidence

The raw runs behind the PR that adds `[bar] shape`, `[bar] chrome` and the
workspaces `pill-shape = "underline"`
([resolved entry](../../../../docs/scootbar/backlog/resolved/bar-sections-islands-done.md)).
Cloud container, 4 CPUs, no dev VM, so no `--tty` run (the change is a
client's paint and input region; no backend code moved).

## Render cost (`shape_repaint-dff3851.txt`)

`render::tests::shape_bench::shape_repaint_cost` at `dff3851`, release,
pinned to one CPU, two runs:

```sh
CARGO_TARGET_DIR=... cargo test -p scootbar --release --bin scootbar --no-run
taskset -c 2 cargo test -p scootbar --release --bin scootbar -- --ignored --nocapture shape_repaint
```

Columns: kind (`full`: a paint from an empty record; `tick`: one module's
text changes, the clock's minute), scale, combo, surface pixels, median us,
5th percentile us (best of three passes). The rig is a 1920x36 bar (the
surface grows by the shadow's room), three modules (left, center, right),
radius 14, opacity 0.86 and, unless the row says `noshadow`, the `soft`
shadow. Every module sits at its capsule's end, so with a shadow a
capsule's tick repaints the capsules whole (`Scene::slices_hold`); the
`noshadow` rows time the slice path.

Run 1, median / p5, us:

| combo | full 1x | tick 1x | full 2x | tick 2x |
| --- | --- | --- | --- | --- |
| span (today) | 157.7 / 155.7 | 2.0 / 1.9 | 851.9 / 652.3 | 8.8 / 6.7 |
| islands | 63.9 / 62.3 | 63.3 / 60.3 | 295.0 / 228.0 | 294.5 / 226.5 |
| island | 47.4 / 46.1 | 46.5 / 46.2 | 247.9 / 228.4 | 245.4 / 224.4 |
| span + chips | 173.4 / 171.3 | 4.5 / 4.4 | 923.2 / 861.5 | 17.4 / 15.9 |
| islands + chips | 78.6 / 75.4 | 75.9 / 75.5 | 368.2 / 289.0 | 355.4 / 276.5 |
| span + separators | 158.0 / 157.3 | 1.2 / 1.1 | 858.1 / 651.1 | 4.0 / 3.0 |
| span, no shadow | 95.9 / 95.5 | 2.0 / 2.0 | 497.9 / 380.8 | 8.8 / 6.7 |
| islands, no shadow | 36.2 / 35.8 | 1.3 / 1.3 | 156.2 / 114.1 | 4.6 / 3.5 |

Run 2 is in the file (the 2x medians of run 1 carry VM noise; run 2's 2x
span full is 650.0 / 624.7). Capsules fill and shadow fewer pixels than
one span, so their whole paint costs less than a span's. A capsule's tick
next to a shadow costs its whole paint (~64 us at 1x, ~230 us at 2x): one
a minute for the clock. Chips add one rounded blend per module.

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

## The default is unchanged

`scripts/default-desktop-shot.sh` (PROFILE=laptop, no user config) for
afterglow and linen, once with base `3c5fdaf`'s `scootbar` and once with
the branch's (every other binary the branch's): the top 64 rows (the bar,
clock included, same minute) are byte-identical for both looks
(`PIL.ImageChops.difference(...).getbbox()` is `None`).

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
  zero config, unchanged.
- `native-{afterglow,linen}-islands-chips-underline-desktop.png`.
- `bar-{afterglow,linen}-native-vs-lab.png`: the bar strip for `default`,
  `islands`, `island` + `separators`, `islands` + `chips` + underline, and
  `chips`; native above, lab below. The lab draws its sample data (more
  modules; `LAB_APPROXIMATIONS` `default-bar-sample-data`).
