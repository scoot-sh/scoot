# scoot in Blood

scoot and its apps, written again in [Blood](https://github.com/anomalyco/blood).
`PORT.md` has the state, the rules for design and proof, and the measurements.

## Start

Read the guide of the installed Blood first: `blood guide`, or the skill that
comes with it. That belongs to one version of Blood, so it is not copied here;
`sh .claude/skills/find-blood-skill/find-skill` says where it is. Agents start from
the skill `find-blood-skill`.

`nix develop .#blood` has the compiler, on Linux and macOS. `scripts/update-blood`
moves the repository to the newest release: it writes the pin, locks the
packages again and checks the code, which takes under a minute. Then run the tests
on Linux. On a Mac `blood check` works, and tests that need Linux do not.

The shells `.#blood` and `.#blood-ci` (Linux, smaller) also set what tests need: `TMPDIR=/tmp`,
since a socket's path has 107 bytes at most, and `SCOOT_TEST_FONTS`, a folder with the fonts they
draw with. A test without its font fails and names that variable; `bench/fonts.sh` does the same for scripts.

`scripts/blood-test` runs all tests, in seconds after an edit. `TESTS.md` says what
each command proves and how to write a fast test. For one package, from inside it,
such as `scootbar/`:

    blood test . --timeout 120
    blood build scootbar.main --release -o /tmp/scootbar

`DISTRO.md` has the packages for Debian, Ubuntu, Fedora and Arch. `PACKAGE.md` has the Nix packages, the switch that puts them into NixOS, the
login test in a machine of its own, and the CI job.

`bench/plants [LIST...]` plants the bugs of `bench/planted/` one at a time and tells which test
notices each; `bench/plants --check` only sees that each still fits the code, in a second. A change
that moves such a line moves the bug along with it. `bench/mutants PACKAGE` makes new ones where none lies.

After changing a package's dependencies, run `blood pkg lock` in this folder.

## Comparing with the Rust programs

    bench/rust-now.sh CHECKOUT COMMIT ~/rust-now              # all, about 12 minutes
    bench/rust-now.sh CHECKOUT COMMIT ~/rust-now scootbar     # one of them

It builds them, and the probes' Rust halves, from a copy of `CHECKOUT`, one at a
time with their default features, and writes the commit into `~/rust-now/COMMIT`.
A comparison names the commit of both sides, and builds both. A file's date does not
say what it was built from, and neither does its name: one `scootbar` that was
compared with had no popups. Rust against itself is the control in each comparison.

## What the skill does not tell you

- Set `BLOOD_DB` to one folder for all packages of a copy. Without it each package
  keeps a store of its own, 100 to 280 MB. `blood cache prune --max-gb 1` trims
  the cache in `~/.cache/blood`, which nothing else does.
- A package that uses one with FFI needs `allow_ffi: true` in its `Dep`, and the
  same symbols in its own `package.blood`. Without the first, the error speaks
  of a missing capability.
- `provide { std.sys.Clock.Test }`, not `std.sys.Clock = std.sys.Clock.Test`: since
  0.0.22 only the first lets a test set the clock.
- **0.0.22 can run old code after an edit** that only swaps two things of a kind:
  `g(A, B)` and `g(B, A)`, the two sides of an `if`, two called functions. Both
  `.blood` and `~/.cache/blood` do it, and `blood test` then reports a pass that
  should be a failure (`bench/cache-order.sh`). Work as usual, but run what you
  rely on or ship from nothing: `scripts/blood-fresh scripts/blood-test`.
- Two packages of the workspace cannot define the same name.
- `copy` is a reserved word. Closures cannot be kept in locals.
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
