---
name: scoot-formal-verification
description: 'Scoot-specific formal verification: pick and run the right tool on scoot code — Lean for unbounded algorithm/spec proofs, Kani for panics and overflow in the real Rust, TLA+ for concurrent protocols — and connect the result to tests and benchmarks. Use whenever asked to prove, verify, model-check, formalize, or find a bug in an algorithm, invariant, state machine, allocator, layout formula, protocol, or hot-path rewrite; whenever someone mentions Lean, Kani, TLA+, TLC, Apalache, refinement, "prove it", "is this always true", "can this overflow", "can two of these run", or "does the new one match the old one"; and before landing an optimization whose equivalence matters. Also use when deciding whether formal methods are worth it at all.'
---

# Formal verification in scoot

The rule this skill encodes: **formal methods are for properties that must
hold for every input, not the ones a test happened to try.** A bounded check
or a model is excellent evidence, never a proof of something larger than it
checked. Say exactly which one you have.

## Quick chooser

| The question | Tool | Signals | Do not use it for |
|---|---|---|---|
| "Is this formula/algorithm right for **every** `n`, including overflow and termination?" | **Lean 4** | pure functions, arithmetic, lists/indices, a contract or refinement, layout math, `scoot-core` | I/O, threads, real floats/`f64` semantics, huge APIs |
| "Can this **real Rust** panic, overflow, wrap, or read/write out of bounds for some input?" | **Kani** | bounded model checking, panics/UB, a function with a small input surface, bounded equivalence | unbounded `n`, symbolic `Vec` lengths, whole compositor state, long wall-clock runs |
| "Can **two processes**, or a crash at the wrong moment, break this protocol?" | **TLA+ / TLC** | concurrency, filesystem/process semantics, lock/bind/rename, multi-step state machines, interleavings | arithmetic-heavy proofs, Rust specifics, performance |
| "Does the new algorithm match the old one on real shapes?" | **Differential + benchmark** | prototype, oracle copy, exhaustive edge corpus, `arrange_cost` | claiming a proof — this is evidence, pair it with Lean/Kani |
| "Is the desktop beautiful?" | **None** | human review, screenshots | formal methods |

A useful default: **Lean proves the contract, Kani checks the implementation,
TLA+ checks the protocol, and the differential test plus the repo's own suite
prove the wiring.** The worked example is `formal/README.md`.

## Workflow

1. **Frame the property as a harm or a contract.** "A window never gets a
   zero-height slot", "a restore never yanks a window the user moved", "one
   daemon per display", "the strip fills the output exactly". If you cannot
   name the user-visible consequence, the model will be busywork.
2. **Choose by the table above.** Prefer the smallest tool that answers the
   question. If the answer needs both a spec and real-code checks, do both —
   they are not alternatives.
3. **Write the smallest model or harness under `formal/`.** Never add a
   `Cargo.toml` member to the workspace; keep prototypes standalone with
   `[workspace]`. Name files for what they model.
   - **Kani:** include the shipping source **by path**, never a copy:
     `#[path = "../../../crates/scoot-core/src/layout.rs"] pub mod layout;`
     Concrete lengths beat symbolic `Vec` lengths (Kani reasons about
     symbolic allocation sizes and explodes).
   - **Lean:** model unbounded integers (`Int`/`Nat`) and state the `i32`
     preconditions explicitly; prove termination separately if the code loops.
     No Mathlib: core Lean, `omega`, `simp`, induction.
   - **TLA+:** finite constants (`Procs`, `MaxEpoch`), uniform value shapes
     (TLC cannot compare a string with a tuple), and an explicit action for
     anything outside the code's control (a deleted lock file, a crash).
4. **Run it and read the raw result.** `formal/lean/run.sh`,
   `formal/kani/run.sh`, `formal/tla/run.sh` (and `formal/tla/run.sh tamper`
   for the boundary config). Keep the exact command and raw output; a summary
   is a claim.
5. **Treat a counterexample as a hypothesis.** Minimise it, reproduce it in
   Rust, then decide: a real bug, or an abstraction the model made that the
   code does not. Fix real bugs in the same branch; write the model artifact
   down in `formal/README.md` and, if it is the protocol's boundary, in the
   module comment too. Do not quietly weaken the model to make it pass.
6. **Close the loop for a landing.** For an algorithm change that ships:
   - Lean proof of the contract (no `sorry` in the theorem you cite);
   - Kani harnesses proving the real function's panics/overflow and, where
     affordable, its contract;
   - a differential test against the old implementation over edge cases and
     wide shapes;
   - the existing randomized/invariant suite;
   - a before/after benchmark of the hot path (`arrange_cost` for layout).
7. **Record it.** Update `formal/README.md` with the use case, tool version,
   command, result, what the model abstracts, and what is still unproved.
   Tools live outside the checkout (`formal/scripts/fetch-tools.sh`); only
   the model, harness, config and report are committed.
8. **Re-run after the code moves.** The model is code too. A cache keyed by
   commit is the house rule: if the source changed, redo the evidence for
   what it touched.

## Evidence standards

- **Say bounded vs unbounded.** Kani proves "for all inputs in this harness"
  (and its unwind bound); TLC proves "for this finite model"; Lean proves the
  statement you wrote. Never let a bounded result stand in for the larger
  claim in a PR description.
- **No `sorry` in a "proved" claim.** If the proof is partial, commit the
  partial file with `sorry` clearly marked and report the missing lemma. A
  draft PR may carry a partial proof; a ready PR may not.
- **Model drift is the main risk.** Kani's `#[path]` include removes
  transcription drift; Lean and TLA+ abstractions must be listed in the
  report. If a model diverges from the code, say which branch or field it
  abstracts.
- **"It didn't find a bug" is a result.** A complete TLC graph or a Kani
  SUCCESS is evidence of absence *within the model*; report the state count,
  depth, unwind bound and assumptions so the reader can judge it.
- **A plausible crash is as serious as data loss.** A latent `i32` overflow
  in a public pure function is worth fixing even if the shell currently
  bounds the input; `saturating_*` is cheap and the fix is verifiable.
- **Benchmark before and after.** Formal verification does not replace the
  hot-path benchmark; if the rewrite is motivated by allocation or speed,
  measure both (standalone microbenchmark and the whole-`arrange` cost).

## When not to use it

- The property is already held by a type, a `debug_assert` on a hot path, or
  the borrow checker, and a test is enough.
- The question is visual, ergonomic, or preference-driven. Use a screenshot
  review instead.
- The code is about to change shape. A proof of a throwaway model is debt;
  wait for the interface to settle.
- The state space is so large that the model must abstract away the part
  that matters. Write the test or the benchmark instead.
- Wiring it into CI: dozens of states are cheap, Lean/Kani downloads are
  hundreds of MB and the slow harnesses take minutes. A `formal`-path nightly
  job is the likely shape; do not add an always-run job.

## Repo specifics

- `formal/scripts/fetch-tools.sh` pins **Lean 4.36.0**, **Kani 0.68.0**
  (matching `nightly-2026-08-21`), **TLA+ 1.7.4** (`tla2tools.jar`, JDK from
  Nix or `$JAVA`). Tools install under `~/.local/share/scoot-formal`, not in
  the checkout.
- Layout: `formal/lean/ScootLayout.lean`, `formal/kani/src/lib.rs` (fast) and
  `slow.rs` (opt-in full contracts), `formal/tla/ScootBgClaim.tla` +
  `.cfg`, `formal/proto/` for a standalone oracle/benchmark, and the report in
  `formal/README.md`.
- Each worktree builds with its own `CARGO_TARGET_DIR`. The Kani bundle's
  `kani-driver` shells out to `goto-cc`/`cbmc`: its `bin` directory must be on
  `PATH` (`formal/kani/run.sh` does this).
- The repo rules still apply: MIT, no upstream issues/PRs, conventional
  commits, docs in the same PR, benchmark hot paths, independent review
  before merge. A formal result is evidence for the reviewer, not a bypass.

## Tool gotchas that cost time

- **Kani:** symbolic `Vec` length is the main blow-up; use concrete lengths.
  Add `--default-unwind` for the loops. Universal proofs with symbolic `i32`
  division can take ten minutes; keep the fast harness set separate. Float
  operations work but pull in libm's checks (successful, noisy). A failed
  check may be an "unsupported construct" (allocation-error path), not a bug.
- **Lean (core, no Mathlib):** `Nat.findGreatest`, `List.Forall₂`,
  `by_contra`, and generic `max_eq_left` may be absent — use
  `Int.max_eq_left`/`Int.max_eq_right`, `Nat.eq_zero_of_not_pos`, a local
  bounded search, a local list relation. `omega` does not see
  `Int.ofNat (n + 1)` as `Int.ofNat n + 1`; add a `rfl` lemma. `ac_rfl`
  closes associativity/commutativity goals that `omega` refuses. Prefer
  `ite_eq_left`/`ite_true` over the deprecated `if_pos`/`if_true`.
- **TLA+ / TLC:** uniform value shapes (tuples for all states of a variable),
  finite constants, `Cardinality` for counting, no liveness needed for safety.
  Model the external actor explicitly (the deleted lock file, the crash) rather
  than assuming it away; the error trace is the product.

## Reporting template

Give the user: the property, the tool, the command, the raw verdict, the
counterexample or state count, what the model abstracts, what is still
unproved, and the linked files. If the work changes a hot path, add the
before/after numbers. If it found a bug, name the line and the class of
input, say whether it is reachable today, and show the fix and the re-check.
