# scoot in Blood

scoot and its apps, written again in [Blood](https://github.com/anomalyco/blood).
`PORT.md` has the state, the rules for design and proof, and the measurements.

## Start

The Blood skill comes with the toolchain: `~/.blood/default/share/skill` after
the installer, `share/blood/skill` in the package `nix/blood.nix` makes. Read its `SKILL.md` first;
`std.sig` and `pkg.sig` there list every function. It is not copied here: it
belongs to one version of Blood. For Claude Code, link it once:

    ln -s ~/.blood/default/share/skill ~/.claude/skills/blood

Run tests from inside a package, such as `scootbar/`:

    blood test . --timeout 20
    blood build scootbar.main --release -o /tmp/scootbar

After changing a package's dependencies, run `blood pkg lock` in this folder.

## What the skill does not tell you

- A package that uses one with FFI needs `allow_ffi: true` in its `Dep`, and the
  same symbols in its own `package.blood`. Without the first, the error speaks
  of a missing capability.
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
