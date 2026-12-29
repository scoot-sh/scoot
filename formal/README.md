# Formal-verification trials

Three small models, from September 2026, each chosen because the
code has a property worth knowing *for every input*, not just the ones a test
happens to try. They are evidence and tooling, not production dependencies:
nothing here is run by CI or by the Nix build.

They were written for scoot in Rust, which is in the history
(`git show rust-final:crates/scoot-core/src/layout.rs`). What they model is as
it was: `blood/scoot-core/layout.blood`, `blood/scoot-core/reconnect.blood` and
`blood/scootbg/daemon.blood` do the same, but that they do is shown by those
packages' tests, not here. A fourth trial, Kani on the Rust source itself, went
with that source (`rust-final:formal/kani`); its two findings are below.

| # | Use case | Tool | Result |
|---|----------|------|--------|
| 1 | `scoot-core::layout` arithmetic: water-filling `distribute`, `starts`, `scroll_into_view` | Lean 4.36 | A complete, `sorry`-free proof of the water-filling contract and of its equivalence to the old fixed-point loop, for every length the Rust `len as i32` cast can represent |
| 3 | `scootbg` daemon claim protocol (`lock`, probe, bind, release) | TLA+ 1.7.4 / TLC | Proved one-daemon-per-socket under the intended lock semantics, and found the exact tamper boundary |
| 4 | `scoot-core` output eviction/restore (`evict_output`, `restore_output`) | TLA+ 1.7.4 / TLC | Found a real hand-move/normalize bug, plus sibling-workspace and chained-adoption cases the per-adoption tag cannot distinguish; tracked as [YAC-1166](https://linear.app/yackey-labs/issue/YAC-1166), not fixed here |

Tool versions are pinned in `formal/scripts/fetch-tools.sh`; tools live outside
the checkout. Run `formal/scripts/fetch-tools.sh` once, then the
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
formal/lean/run.sh        # exits 0, no diagnostics
```

The file has no Mathlib dependency: core Lean, `omega`, `simp`, induction.
`reference_eq_waterfill` is the refinement link between the old loop kept as
`distribute_reference` in the tests and the `distribute` that replaced it.

## 2. Kani: what it found

Kani ran bounded model checking on the compiled Rust.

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

## 4. TLA+: output eviction and restore

**Why this code.** `World::evict_output` takes an output's non-empty
workspaces, hands them to the focused output (`Output::adopt`), records where
the block starts (`adopted_at`), which origin tag it gave them, and where the
adopter was looking (`AdopterView::BeforeBlock(n)` or `Trailing`). When the
same monitor returns, `World::restore_output` pulls back only the windows
still at the adopted path, in the same layer, clamps the snapshot's raw
active index, clears the origin tag even when nothing moves, and refuses to
steal focus from a panel the user is working on. Every step is index
arithmetic over a list whose `normalize` drops inactive empty workspaces, so
a small mistake yanks a window, loses one, or strands an empty workspace.
This is a state machine with interleaved user actions, not an arithmetic
contract: TLA+ fits.

**The model.** `formal/tla/ScootEviction.tla` keeps, per output, a list of
workspaces (a set of tiled windows, a set of floating ones, an origin tag),
the active index and `Output::normalize`; a pending `EvictedOutput` (the
snapshot of non-empty workspaces, its raw active, the adopter, `adopted_at`,
the origin and the view); and a ghost pin recording a window a hand move
took off its adopted *workspace object*. Actions are `AddOutput`, `Evict`
(with or without the focus switch, and switching to any adopted workspace),
`Restore(target, record)`, `HandMoveWithin`, `HandMoveOutput`, `HandFloat`,
`Close` and `SwitchActive`. The index arithmetic of `remove_output` and
`restore_output` is transcribed, including the `dropped_before` shift when
the switch empties a non-trailing active workspace, the `rlen = 0` early
return that still clears the origin, and the second normalize when the
adopter returns to its old view. The phase-1 carry check requires the
workspace at the adopted index to carry the record's origin tag, and the tag
is cleared only after phase 1 -- the `ef88ea0c0` fix. `TagCheck = FALSE` is
the pre-fix variant; the main configs set it true. The switch target is
nondeterministic over the block, which over-approximates the code's "the
workspace holding the focused window".

**What is checked.** 17 named invariants:

- `TypeOK`; `ActiveInRange`; `LastEmpty`; `EmptyOnlyActiveOrLast` -- the tree
  shape `Output::normalize` promises;
- `EveryOpenWindowPlaced`, `NoDuplicates` -- every open window is in exactly
  one place, and no window is in two;
- `NoYank` -- a window a hand move took off its adopted workspace object is
  not moved by a restore of that record. The model's identity is the
  per-adoption tag plus the index; the reviewer found that this misses a
  sibling adopted workspace and regresses chained adoption (see the finding
  below), so the invariant is not a proof of the whole class. The pre-fix
  config catches the untagged case; the tag+index variant is the attempted
  fix, not the shipped code;
- `RestoreOntoAdopterNoop`, `UnknownTargetNoop` -- restoring onto the adopter
  or an unknown output moves no window;
- `RestoredOnTarget`, `RestoreCountHonest` -- everything a restore moves lands
  on the target, and the returned count is the number of windows whose output
  really changed (index-only shifts after a normalize do not count);
- `OriginCleared` -- the adopter's tag is gone after a restore onto another
  output, even when the restore carries nothing;
- `RestoreActiveClamped` -- on a freshly added target the active index is the
  snapshot's, clamped;
- `EvictedAtInRange`, `EvictedBlockPlaced`, `EvictedBlockTagged`,
  `EvictEmptyRecordUntagged` -- `adopted_at` names the block that actually
  moved, it is tagged, and an empty snapshot mints no origin.

**Commands and results.**

```sh
formal/tla/run-eviction.sh small   # two windows, finishes in minutes
formal/tla/run-eviction.sh prefix  # the pre-fix variant; finds the bug
formal/tla/run-eviction.sh         # three windows, longer
```

Two-window tag-check model (`ScootEvictionSmall.cfg`; the attempted fix, not shipped):

```
40057683 states generated, 2834980 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 23.
Finished in 03min 16s
```

Pre-fix config (`ScootEvictionPreFix.cfg`, `TagCheck = FALSE`) -- TLC finds
the hand-move/normalize bug in five states:

```
Error: Invariant NoYank is violated.
State 1: <Initial predicate>   # output 1: [{1}, trailing], output 2: [{2}, trailing]
State 2: <Evict>               # {2} adopted onto output 1 at index 1, tag 1
State 3: <AddOutput>           # output 2 back
State 4: <HandMoveWithin>      # 2 moved into the trailing empty; pin = {<<2, 1>>}
State 5: <Restore>             # returned = 1, yanked = {2}: 2 carried home
2535 states generated, 1220 distinct states found, 1059 states left on queue.
```

The three-window config (`ScootEviction.cfg`) is included, but it was not
exhaustively run on this revision: an earlier exploration passed 28.8M
distinct states and was stopped for memory. The complete check is the
two-window config.

Coverage (`-coverage 1` on the fixed small config) shows every action fires
-- `Evict`, `Restore`, `AddOutput`, `HandMoveWithin`, `HandMoveOutput`,
`HandFloat`, `Close`, `SwitchActive` -- so the checks are not vacuous:
`OriginCleared`'s consequent ran 32,400 times (including the carries-empty
case) and `EvictedBlockPlaced`'s body 1,627 times.

**What the model abstracts.** Columns and window order inside a workspace:
a workspace is two sets, so a same-workspace column reorder is invisible.
The code deliberately *does* carry a same-workspace column reorder back, so
the model pins hand moves that change the output, the workspace index or the
layer. The pin uses the per-adoption tag plus the index; the reviewer showed
that this is not a per-workspace identity, so a hand move into a sibling
adopted workspace that shifts onto the same index is not pinned. That sibling
case is outside the model's `NoYank`; the correct identity is per workspace
([YAC-1166](https://linear.app/yackey-labs/issue/YAC-1166)). The session's
focused window is abstracted: an eviction may or may not switch the adopter,
and may switch to any adopted workspace (the code picks the one holding the
focused window). That over-approximates, which is safe for safety
invariants. `unplaced` never occurs because the model never evicts the last
output. Floating geometry, presets, fullscreen and maximize are out of scope.
The shell's record store holds one record, so a chained two-record adoption
and the earliest-origin rule are not covered; the evicted output must hold at
most two non-empty workspaces, and the configs keep at most two non-empty
workspaces alive. These are real bounds, not a claim about the whole
protocol.

**A real finding: the hand move into the trailing empty.** The pre-fix
variant above reproduces a real alias in `restore_output`. After the eviction,
the adopted workspace is tagged and sits at `adopted_at = 1`. A hand move
takes window 2 out of it into the trailing empty; `normalize` then drops the
emptied adopted workspace, and the (untagged) trailing empty that now holds
window 2 lands on index 1 -- the adopted index, in a different workspace
object. Phase 1 checked only output, workspace index and layer, so it read
window 2 as unmoved, carried it home (`returned = 1`, `yanked = {2}`), and
undid the user's move. That breaks the documented "a hand move stays where it
is" contract.

The per-adoption `origin` tag is not a per-workspace identity. The first
attempt (require the tag at the adopted index, `TagCheck = TRUE`) closes this
untagged case, but a reviewer found two more:

- **Sibling adopted workspace.** Output 2 has `[10]` and `[11]` in two
  adopted workspaces. Hand-moving 10 into 11's workspace and normalizing
  drops 10's workspace; the tag+index check reads 10 as unmoved (the sibling
  carries the same tag) and carries it, while 11's snapshot ordinal no longer
  points at the merged workspace, so 11 is stranded. A hand move is undone
  and an untouched window is left behind.
- **Chained adoption.** A workspace adopted twice keeps the earliest origin.
  A record with the fresh origin refuses that workspace on restore and
  strands a window the old index/layer check carried.

The correct fix needs a per-workspace adoption identity recorded in
`WorkspaceSnapshot` and located by identity, not by index. It is tracked as
[YAC-1166](https://linear.app/yackey-labs/issue/YAC-1166) and is not in this
PR. The `TagCheck = FALSE` config matches the shipped code and reproduces the
untagged case; `TagCheck = TRUE` is the rejected attempt. The model's
`NoYank` uses tag + index, so it does not cover the sibling case either; the
model needs the same identity.

The attempted pin also treats a float then unfloat round trip as not a move:
it ends on the same tagged workspace and layer, so carrying it is intended.
That judgment is independent of the identity gap above.

**Still unproved.** More than one pending record and the two-origin chain;
an eviction whose output holds three separate workspaces; exact column order,
presets and focus inside a workspace; liveness (that a restore happens); and
the shell's connector-identity mapping, which is outside `scoot-core`.

In `blood/scoot-core` a workspace keeps the tag of every adoption whose output is
not back, oldest first, so the chain is found. `model_tests.blood` walks two
pending records to the end (2,639 states) and `invariants_tests.blood` plays more
monitors by lot; the TLA+ model still has one record.

---

## The optimisation the Lean trial motivated

The rewrite (now `distribute` in `blood/scoot-core/layout.blood`): clamp once, binary-search
the level, hand out the remainder, one output allocation.

**Equivalence evidence.**

- `reference_eq_waterfill` in `formal/lean/ScootLayout.lean` proves the old
  loop and the water-filling formulation produce the same list for every `i32`
  total and every length up to the Rust `len as i32` cast bound. The
  theorem models the loop's saturating fixed sum, its `saturating_sub().max(0)`
  available space and its lowest-index remainder.
- `waterfill_matches_the_reference_loop` in `layout.rs` compares the two
  implementations exhaustively over `n = 0..=3` with 16 edge minimums (both
  `i32` extremes) and 15 totals, plus 200,000 random shapes with up to 40
  windows and extreme totals/minimums. All agree.
- The existing randomized world test (`random_sequences_keep_the_tree_consistent`,
  24 seeds × 2,600 steps, including the strip width/place comparison) passes.
- `cargo test -p scoot-core`: 302 passed.

Measured on the Rust one when it landed, medians: a call from 75 to 29 ns and
from 5.7 allocations to 1; `arrange` of 50 windows on two outputs 7 to 23% faster.
What the one in Blood takes: [blood/SPEED.md](../blood/SPEED.md).

## What is not done

- **The eviction/restore identity fix.** Section 4 found a real bug, but the
  per-adoption tag is not a per-workspace identity: the sibling and chained
  cases need a new identity in `WorkspaceSnapshot`, sibling/chained tests, and
  the same identity in the TLA model. Tracked as
  [YAC-1166](https://linear.app/yackey-labs/issue/YAC-1166).
- **The eviction/restore protocol at full size.** The model bounds the shell's
  record store at one record and an eviction at two non-empty workspaces.
  A two-record chain (the earliest-origin rule) and a three-workspace
  snapshot are the next refinement.
- **Floating drawing order.** `drawing_order` is a permutation with a
  parent-before-child property and a loop-drop rule; Lean (lists)
  fits better than TLA+.
- **CI.** Do not wire these in yet: the Lean download is hundreds of MB. A `formal` path filter on a nightly job is
  the likely shape now that the refinement proof has landed.

## Tool pins

| tool | version | note |
|---|---|---|
| Lean | 4.36.0 | `lean-4.36.0-*-aarch64` release tarball, no Mathlib |
| TLA+ | 1.7.4 | `tla2tools.jar`; JDK 21 from Nix or `$JAVA` |

All three trials were run on macOS arm64. The models and harnesses are
platform-independent; only the fetch script's asset names are per-platform.
