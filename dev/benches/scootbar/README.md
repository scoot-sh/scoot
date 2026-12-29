# scootbar's benchmark runs

Each milestone's run of [`scripts/scootbar-bench`](../../../scripts/scootbar-bench/bench.py),
kept as it came out, so the next milestone has a baseline for the resource
ratchet ([lightest](https://linear.app/yackey-labs/issue/YAC-515)):

```sh
python3 scripts/scootbar-bench/bench.py report dev/benches/scootbar/m1-clock
python3 scripts/scootbar-bench/bench.py compare /tmp/new-run dev/benches/scootbar/m1-clock
```

`report` checks that no competitor is ahead and `compare` that nothing
regressed against the baseline; each exits 1 when its rule fails. A run
directory holds `meta.json` (machine, commit, versions, store paths,
settings, static rows), `runs.jsonl` (every raw run), `table.md` (what
`report` printed) and, from M3 on, `run.log`. Runs are never overwritten. In
the `m3-asahi-*` and `m4-asahi-*` runs, `meta.json`'s `commit` is the
harness tree and `bars.scootbar.source` the tree the binary was built from.
The method is in TESTING.md (`git show rust-final:crates/scootbar/TESTING.md`, "Benchmark").

The current like-for-like baseline on the Asahi M2 is
`m4-asahi-final-main` (with its rerun). Through M4 every row but binary size
held at M3's values (idle 2 wakeups a minute, ~2.1 MiB PSS); the agent
interface added ~260 KB of binary and ~0.1 MiB of idle PSS, and building the
bar at `opt-level = "s"` recovered most of the size at no measured cost.

| Run | Scope | Built from | Where |
|---|---|---|---|
| [`m1-clock`](m1-clock/table.md) | the clock | `3801c12` | a 4-vCPU cloud VM, headless scoot (debug) and sway 1.12 |
| [`m3-asahi-m1-baseline-clock`](m3-asahi-m1-baseline-clock/table.md), [`-rerun`](m3-asahi-m1-baseline-clock-rerun/table.md) | the clock | M1 `3801c12` rebuilt | the Asahi M2 (8 CPUs aarch64), release scootbar, headless scoot (release) and sway 1.12; the like-for-like baseline for M3 |
| [`m3-asahi-clock`](m3-asahi-clock/table.md), [`-rerun`](m3-asahi-clock-rerun/table.md) | the clock | M3 `3211551` | the same; scootbar only |
| [`m3-asahi-clock-workspaces`](m3-asahi-clock-workspaces/table.md) | clock and workspaces | M3 `3211551` | the same; scootbar, yambar (sway only) and Waybar, on scoot and sway |
| [`m3-asahi-clock-bindfix`](m3-asahi-clock-bindfix/table.md) | the clock | `cbbeffd` (M3 plus the unplaced-workspaces bind fix) | the same; scootbar only; one run; the M3 post-fix baseline |
| [`m3-asahi-clock-workspaces-all`](m3-asahi-clock-workspaces-all/table.md) | clock and workspaces | `main` `90a96ca0` (harness `80241e5f`, later rebased to `d13d28d3d`, same `scripts/` tree) | the same; adds ironbar (sway only) and ashell as informational columns |
| [`m4-asahi-clock-main`](m4-asahi-clock-main/table.md), [`-rerun`](m4-asahi-clock-main-rerun/table.md) | the clock | `main` `7a1f9030a` | the same; scoot only; one release `scoot` for every `m4-asahi-clock-*` run; reproduces `m3-asahi-clock-bindfix` |
| [`m4-asahi-clock-pointer-input`](m4-asahi-clock-pointer-input/table.md) | the clock | `47b413a99` (pointer input) | the same; one run |
| [`m4-asahi-clock-button-push-exec`](m4-asahi-clock-button-push-exec/table.md) | the clock | `cdb9936bd` (`button`, `push`, `exec` modules) | the same; one run |
| [`m4-asahi-clock-agent-interface`](m4-asahi-clock-agent-interface/table.md), [`-rerun`](m4-asahi-clock-agent-interface-rerun/table.md) | the clock | `b6dee9710` (the agent interface) | the same; two runs |
| [`m4-asahi-clock-agent-interface-opt-s`](m4-asahi-clock-agent-interface-opt-s/table.md), [`-rerun`](m4-asahi-clock-agent-interface-opt-s-rerun/table.md) | the clock | `b6dee9710` plus `[profile.release.package.scootbar] opt-level = "s"` | an experiment in no branch; two runs |
| [`m4-asahi-clock-both-main`](m4-asahi-clock-both-main/table.md), [`-both-agent-interface`](m4-asahi-clock-both-agent-interface/table.md), [`-both-agent-interface-opt-s`](m4-asahi-clock-both-agent-interface-opt-s/table.md) | the clock | as above | scoot and sway, one run each |
| [`m4-asahi-final-main`](m4-asahi-final-main/table.md), [`-agent-interface`](m4-asahi-final-agent-interface/table.md), [`-main-rerun`](m4-asahi-final-main-rerun/table.md) | the clock | `main` `98c4b7a32`, the agent interface's final tip `d0c4f35d1`, `main` again (A-B-A) | scoot and sway, one run each, a rebuilt pinned `scoot` |
| [`m6-tray-vm`](m6-tray-vm/README.md), [`m6-media-vm`](m6-media-vm/README.md), [`m6-bluetooth-vm`](m6-bluetooth-vm/README.md) | the tray, media and bluetooth modules over D-Bus | see each README | the dev VM; shell scripts against a private `dbus-daemon`, not `scripts/scootbar-bench` |

Every M4 `compare` and the pooled verdicts are in
[`m4-asahi-compares.md`](m4-asahi-compares.md) and
[`m4-asahi-final-compares.md`](m4-asahi-final-compares.md).
