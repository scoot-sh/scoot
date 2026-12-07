# Formal-verification trials

Three small experiments on the `feat/scratch` branch, each chosen because the
code has a property worth knowing *for every input*, not just the ones a test
happens to try. They are evidence and tooling, not production dependencies:
nothing here is invoked by `cargo`, CI, or the Nix build.

| # | Use case | Tool | Result |
|---|----------|------|--------|
| 1 | `scoot-core::layout` arithmetic: water-filling `distribute`, `starts`, `scroll_into_view` | Lean 4.36 | A complete, `sorry`-free proof of the water-filling contract and of its equivalence to the old fixed-point loop, unbounded in the number of entries |
| 2 | The same code as it is compiled | Kani 0.68 | Found two latent overflow panics; both fixed, `column_width` proved total over all `i32` |
| 3 | `scootbg` daemon claim protocol (`lock`, probe, bind, release) | TLA+ 1.7.4 / TLC | Proved one-daemon-per-socket under the intended lock semantics, and found the exact tamper boundary |

Tool versions are pinned in `formal/scripts/fetch-tools.sh`; tools live outside
the checkout. Run `formal/scripts/fetch-tools.sh` once, then the three
`run.sh` scripts.

---

## 1. Lean: the layout's arithmetic

**Why this code.** `distribute` splits a column's usable height among its
windows, honouring minimums and giving every window at least one pixel. It is
pure integer arithmetic, and `World::arrange` runs it for every column of every
workspace on every frame. The old implementation was a fixed-point loop with
five to seven `Vec` allocations per call.

**The model.** `formal/lean/ScootLayout.lean` defines the water-filling
formulation:

- `level total mins` — the highest level every entry can be raised to;
- `atLevel mins level remainder` — raise to the level, then give one extra
  pixel to the first `remainder` entries that were below it (the same
  lowest-index tie-break the loop used);
- `waterfill total mins` — clamp once, fall back to the clamped minimums when
  they do not fit, otherwise `atLevel`.

It also models the old loop (`reference total mins`): the clamped minimums, a
fixed flag per entry, a saturating fixed sum, the share `available / free`, the
mark-entries-above-the-share step, and the final share-plus-remainder pass. The
loop is given an explicit fuel of `mins.length`; each iteration either returns
or fixes at least one free entry, so that budget is enough.

**What is proved** (no `sorry`):

- `levelSum_succ`: raising the level by one costs exactly one pixel per entry
  at or below it. This is the identity the binary search and the remainder
  argument both rest on.
- `level_spec`, `level_fits`, `level_next`: the level is the largest fitting
  one, and if it is not the bound then the next level does not fit.
- `atLevel_length`, `atLevel_sum`, `atLevel_rel`: the output has the same
  length, sums to `levelSum + remainder`, and is pairwise at least its input.
- `waterfill_rel`: every output entry is at least its *clamped* minimum.
- `waterfill_sum_feasible`: when the clamped minimums fit, the output sums to
  `total` exactly — the property `column_heights` relies on.
- `waterfill_sum_infeasible`: otherwise the output is exactly the clamped
  minimums, the documented overflow.
- `loop_feasible`, `loop_infeasible`: the old loop, in the feasible case,
  returns `atLevel` at the level with the loop's remainder; in the infeasible
  case it returns the clamped minimums unchanged.
- `reference_eq_waterfill`: the loop and `waterfill` produce the same list for
  every list length and every `i32` total (the theorem takes the `i32` bounds
  and the `len as i32` cast bound as explicit hypotheses).

```sh
formal/lean/run.sh        # exits 0, no diagnostics beyond style warnings
```

The file has no Mathlib dependency: core Lean, `omega`, `simp`, induction.
`reference_eq_waterfill` is the refinement link between the old loop kept as
`distribute_reference` in `crates/scoot-core/src/layout.rs` and the shipping
`distribute`; the differential Rust test remains a check of the transcription.

## 2. Kani: the same functions in real Rust

Kani runs bounded model checking on the compiled Rust. The harnesses include
`crates/scoot-core/src/layout.rs` **by path**, so there is no transcription to
drift:

```rust
#[path = "../../../crates/scoot-core/src/layout.rs"]
pub mod layout;
```

**Findings.**

1. `column_width` computed `available + gap` with plain `i32` addition. Kani
   produced a counterexample in milliseconds: any `available > i32::MAX - gap`.
   The layout never gets there from a real output (the shell bounds outputs),
   but the function is total and public within the crate. Fixed with
   `saturating_add` / `saturating_sub`; `column_width_never_panics` now verifies
   it over the whole `i32` domain and any `f64` proportion.
2. The old `distribute` summed the fixed minimums with `.sum::<i32>()`. Three
   huge minimums overflow it (`total = i32::MAX`, two minimums above half the
   total, one small one), which panicked in a debug build and wrapped in
   release. The rewrite removes the sum entirely; it accumulates in `i64` and
   emits `i32` only at the end.

**What is verified on the real code** (`formal/kani/run.sh`, seconds):

- `column_width_never_panics` — total over all inputs.
- `starts_one/two/three_columns` — one start per width, monotone,
  non-overlapping, and the final cursor is the strip length (the property
  `fix_view` indexes against).
- `scroll_into_view_clamps_and_reveals` and `..._oversized_span` — the result
  stays in `[0, max(0, strip - view)]`, never moves past the span's left edge,
  and brings a fitting span fully into view.

`formal/kani/slow.rs` holds the full `distribute` contract over every input
shape for 1, 2, and 3 windows. They are opt-in: the old loop's one-window proof
took about nine minutes, and the three-window overflow counterexample about
eleven, because of symbolic `i32` division and `Vec` modelling. They are still
useful as a bounded refinement check when the algorithm changes.

## 3. TLA+: the daemon claim protocol

`scootbg` ensures one daemon per display: take an exclusive `flock`, probe any
socket at the path (a live one refuses; a stale one is replaced), bind, and on
release remove the socket *then* drop the lock. `formal/tla/ScootBgClaim.tla`
models two daemons as phases (`down`, `starting`, `bound`, `releasing`), the
socket (`none`, `stale`, `live(p)`), and the lock epoch so a deleted lock file
can be represented.

**Normal config** (`formal/tla/run.sh`): TLC explores the complete state graph
(10 distinct states, depth 5) and finds no violation of:

- `OneDaemon` — at most one daemon is out of `down`;
- `LiveImpliesLock` — a live socket's owner still holds a lock;
- `StaleHasNoOwner`, `LivePhase`.

**Tamper config** (`formal/tla/run.sh tamper`): if an external actor deletes
the lock file *between* a daemon's `flock` and its `bind`, the path moves to a
new inode, the daemon's flock stays on the orphaned one, and a second daemon can
take the new lock and start. TLC finds it in four states:

```
TakeLock(a)  -> phase[a] = "starting", lockEpoch[a] = 1
DeleteLock   -> epoch = 2
TakeLock(b)  -> phase[b] = "starting", lockEpoch[b] = 2
Invariant OneDaemon is violated
```

This is the boundary the module comment already names ("someone deleted the lock
file under it"): a *live* socket still refuses to be stolen, because the probe
answers. The uncovered window is the unbound daemon. Impact is two daemon
processes on one display, the second bind unlinking the first socket; both are
the same user, who could `kill` the daemon anyway. Worth a sentence in the
comment, not a redesign.

A more product-specific TLA+ target is the output eviction/restore state
machine (`World::evict_output` / `restore_output`): it has more index arithmetic
and a deliberate "never yank a window the user moved" bias. That is the next
model, not this trial.

---

## The optimisation the Lean trial motivated

The rewrite is in `crates/scoot-core/src/layout.rs`: clamp once, binary-search
the level, hand out the remainder, one output allocation. The old loop is kept
in the test module as `distribute_reference`.

**Equivalence evidence.**

- `reference_eq_waterfill` in `formal/lean/ScootLayout.lean` proves the old
  loop and the water-filling formulation produce the same list for every list
  length and every `i32` total, with no bound on the number of entries. The
  theorem models the loop's saturating fixed sum, its `saturating_sub().max(0)`
  available space and its lowest-index remainder.
- `waterfill_matches_the_reference_loop` in `layout.rs` compares the two
  implementations exhaustively over `n = 0..=3` with 16 edge minimums (both
  `i32` extremes) and 15 totals, plus 200,000 random shapes with up to 40
  windows and extreme totals/minimums. All agree.
- The existing randomized world test (`random_sequences_keep_the_tree_consistent`,
  24 seeds × 2,600 steps, including the strip width/place comparison) passes.
- `cargo test -p scoot-core`: 300 passed.

**Microbenchmark** (standalone, `formal/proto`, 9.6M calls over realistic
column shapes, release):

| | time/call | allocations/call |
|---|---|---|
| loop | 75 ns | 5.73 |
| water-filling | 29 ns | 1.00 |

**Whole-layout benchmark** (`cargo test --release -p scoot-core arrange_cost --
--ignored --nocapture`, medians of 5 × 20,000 runs, 50 windows, two outputs,
three workspaces):

| scene | before | after | change |
|---|---|---|---|
| tiled arrange | 2.87 µs | 2.22 µs | −23% |
| tiled focus-step + arrange | 2.74 µs | 2.31 µs | −16% |
| fullscreen arrange | 2.56 µs | 2.07 µs | −19% |
| floating arrange | 2.71 µs | 2.25 µs | −17% |
| floating dialogs arrange | 2.82 µs | 2.29 µs | −19% |
| 250 dialogs arrange | 38.2 µs | 33.3 µs | −13% |
| 1000 dialogs arrange | 150.7 µs | 125.7 µs | −17% |
| floating chain of 64 | 5.26 µs | 4.91 µs | −7% |
| floating chain of 1000 | 53.7 µs | 54.2 µs | noise |

Wall-clock medians, not guarantees; the 1000-chain scene is dominated by the
floating drawing order, not `distribute`.

Run the prototype yourself:

```sh
CARGO_TARGET_DIR=/tmp/scoot-layout-proto \
  cargo run --release --manifest-path formal/proto/Cargo.toml
```

## What is not done

- **`column_heights`' `gap * (len - 1)`.** Kani did not target it; like the two
  fixed expressions it can overflow only with an absurd column or gap, but a
  `saturating_mul` there would close the family.
- **The eviction/restore protocol.** The higher-value TLA+ model: 2 outputs,
  3 workspaces, 3 windows, and the "user moved it by hand" bias, checking
  exactly-once placement, active-index clamping, and origin clearing.
- **Floating drawing order.** `drawing_order` is a permutation with a
  parent-before-child property and a loop-drop rule; Lean (lists) or Kani
  (bounded) both fit better than TLA+.
- **CI.** Do not wire these in yet: Lean/Kani downloads are hundreds of MB and
  the slow harnesses take minutes. A `formal` path filter on a nightly job is
  the likely shape now that the refinement proof has landed.

## Tool pins

| tool | version | note |
|---|---|---|
| Lean | 4.36.0 | `lean-4.36.0-*-aarch64` release tarball, no Mathlib |
| Kani | 0.68.0 | bundle + matching `nightly-2026-08-21` toolchain |
| TLA+ | 1.7.4 | `tla2tools.jar`; JDK 21 from Nix or `$JAVA` |

All three trials were run on macOS arm64. The models and harnesses are
platform-independent; only the fetch script's asset names are per-platform.
