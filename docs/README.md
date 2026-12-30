# scoot in Blood

scoot and its apps, written again in [Blood](https://github.com/anomalyco/blood). The packages are the folders of `src/`; the scripts
that measure them, compare them and plant bugs in them are in `bench/`; `workspace.blood`, at the root, names them all. These pages
name a package by its folder, and a file by its place in `src/`: `scoot/request.blood` is `src/scoot/request.blood`.

| To know | Read |
|---|---|
| what is where, what depends on what, the life of a frame, a key and a lock, **how to add something** | `ARCHITECTURE.md` |
| one package | its first lines, or `src/PACKAGE/README.md`: `scoot`, `scootbar`, `scootui`, `scoot-look` and others |
| what a test run proves, how to write a fast test | `TESTS.md` |
| whether something of Rust's is there, or otherwise | `PARITY.md`; what is missing: `GAPS.md` |
| time, memory and size beside Rust's | `SPEED.md` |
| packages, the NixOS switch, CI | `PACKAGE.md`; Debian, Ubuntu, Fedora, openSUSE, Arch, and releases: `DISTRO.md` |
| what ran on real machines, what to try there | `HARDWARE.md` |
| faults found in the Rust programs | `RUST-BUGS.md` |

A report of how each part was made and measured was here until e83e2c775: `git show e83e2c775:blood/PORT.md`, and
some 30 more. A number stays in these pages only with the commit it was measured at.

## Start

Read the guide of the installed Blood first: `blood guide`, or the skill that
comes with it. That belongs to one version of Blood, so it is not copied here;
`sh .claude/skills/find-blood-skill/find-skill` says where it is. Agents start from
the skill `find-blood-skill`.

`nix develop` has the compiler, on Linux and macOS. `scripts/update-blood`
moves the repository to the newest release: it writes the pin, locks the
packages again and checks the code, which takes under a minute. Then run the tests
on Linux. On a Mac scoot is its client alone (`PACKAGE.md`, "On a Mac"), and `scripts/blood-test` runs the tests of that.

That shell and `.#blood-ci` (Linux, smaller) also set what tests need: `TMPDIR=/tmp`,
since a socket's path has 107 bytes at most, and `SCOOT_TEST_FONTS`, a folder with the fonts they
draw with. A test without its font fails and names that variable; `bench/fonts.sh` does the same for scripts.

`scripts/blood-test` runs all tests, in seconds after an edit. `TESTS.md` says what
each command proves and how to write a fast test. For one package, from inside it,
such as `src/scootbar/`:

    blood test . --timeout 120
    blood build scootbar.main --release -o /tmp/scootbar

`scripts/blood-build` builds all programs as they are shipped, or those it is given, such as
`scripts/blood-build scootbar`, into the folder it names: from nothing in about a minute, after
an edit in a second or two, and only what the edit touched. With `--quick` first they are not optimized: built from nothing in a third
of the time, in a folder beside it, slower and twice the size. It is for your desk: what you ship, measure or report is built from
nothing, as for tests (see below). What it keeps takes 2.2 GB for all of them.

`bench/plants [LIST...]` plants the bugs of `bench/planted/` one at a time and tells which test
notices each; `bench/plants --check` only sees that each still fits the code, in a second. A change
that moves such a line moves the bug along with it. `bench/mutants PACKAGE` makes new ones where none lies.

After changing a package's dependencies, run `blood pkg lock`.

## Comparing with the Rust programs

    bench/rust-now.sh ~/rust-now              # all, about 12 minutes
    bench/rust-now.sh ~/rust-now scootbar     # one of them
    bench/rust-now.sh ~/rust-now sources      # the sources, for the scripts that ask for a Rust tree

It builds them, and the probes' Rust halves, from the last commit that has them, which
the tag `rust-final` names (or from the one in `RUST_AT`), one at a time with their default features, and writes the commit into `~/rust-now/COMMIT`.
A comparison names the commit of both sides, and builds both. A file's date does not
say what it was built from, and neither does its name: one `scootbar` that was
compared with had no popups. Rust against itself is the control in each comparison.

## What the skill does not tell you

- Two programs that are built in turns in one store drive each other out: an edit then
  costs 6 to 10 s for each, not 1.5. `scripts/blood-build` keeps a store for each.
- **What Blood keeps lies in `~/.cache/blood`**, or where `BLOOD_CACHE_DIR` says, and is not
  deleted with a worktree. A store of a checkout takes 0.1 to 0.4 GB, and Blood never
  frees one; the compiled code there, which `blood` called by itself shares among all, it keeps below `BLOOD_CACHE_MAX_GB` (10; 2 in
  our shell). `scripts/blood-trim` deletes the stores of checkouts that are gone, then the oldest above
  5 GB (`BLOOD_STORES_GB`; all tests and programs of one checkout take 4.8), Blood's and ours, and leaves those of other projects alone. The shell, `blood-test` and `blood-build` run it. Those
  two keep the compiled code of each run with its store: several `blood` at once disturb each other in one folder (`TESTS.md`). To
  free all of ours: `scripts/blood-trim 0`; what is shared: `blood cache prune --max-gb 0`. A store named by `BLOOD_DB` is
  yours to delete; inside the checkout Blood refuses one.
- A package that uses one with FFI needs `allow_ffi: true` in its `Dep`, and the
  same symbols in its own `package.blood`. Without the first, the error speaks
  of a missing capability.
- `provide { std.sys.Clock.Test }`, not `std.sys.Clock = std.sys.Clock.Test`: since
  0.0.22 only the first lets a test set the clock.
- **0.0.22 could run old code after an edit** that only swaps two things of a kind, `g(A, B)`
  for `g(B, A)`, and then reported a pass that should be a failure. 0.0.24 did not in 160
  edits of 24 kinds (`bench/cache-edits.py`), nor 0.0.23 in 39 of our own code (`bench/cache-own.py`).
  That is no proof, so run what you rely on or ship from nothing:
  `scripts/blood-fresh scripts/blood-test`.
- **"test verdict cache disabled" and "native link inputs could not be proved"**, at a package that links a library or a C file:
  since 0.0.24 Blood asks the C compiler (`clang -v --target=...`) before it keeps such a verdict. A wrapper has to answer that
  and end with 0, as the one in `nix/blood.nix` does; else those tests all run each time. By the same answer a program at `--opt=3`
  is cut in one of two ways: ours in the shell in one, the package's in the other (`PACKAGE.md`). No old code was seen in either.
- **A store belongs to one checkout.** With the `BLOOD_DB` (or `--db`) of checkout `a`, a command in checkout `b` works on the
  sources of `a` as they are now, writes what it built to where `b` asked, and ends with 0. Only a warning on
  stderr says so; it is not old code. To see it (0.0.23):

      for t in a b; do
        mkdir $t; echo 'Package { name: "x", entry: "x.main" }' > $t/package.blood
        printf 'namespace x\n\npub fn main() -> u8 needs { std.sys.Host } {\n    std.sys.Stdio.eprintln("%s")\n    0\n}\n' $t > $t/main.blood
        (cd $t && BLOOD_DB=$PWD/../db blood build -o ../x .); ./x
      done    # a, then a warning and a again

  None of our scripts gives one store to two checkouts, unless its caller names it: `BLOOD_DB` for `blood-build` and `blood-test`,
  which then fail.
- `blood test` can still turn for ever, on two cores, where the code does not compile.
  `blood check PACKAGE` says at once what is wrong.
- Two packages of the workspace cannot define the same name.
- `copy` is a reserved word. A closure that captures nothing can be
  kept as `fn(T) -> R`, any other not.
- A pattern cannot bind by `mut`: to change what an `Option` holds, keep it in a
  `Vec` of one, or take it out and put it back.
- A value bound by a pattern is a view: `.clone()` it to keep it.
- `"${{"` is an error that blames escaped quotes; look for a doubled brace.
- `needs` goes up the whole chain of callers. `provide` belongs in `main` and in
  tests.
- `@budget(max_heap_allocs: 0)` counts the first, cold call too: warm up in a
  function that has no budget.
- A test cannot expect a trap. Test the check that prevents it.
- `assert why == ""` prints both sides when it fails, which is the quickest way to
  see a value.
