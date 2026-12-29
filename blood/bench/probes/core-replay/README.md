# The Rust half of the scoot-core comparison

`../../rust-now.sh` builds it. `scoot-core.patch` adds a program, `replay`, to `crates/scoot-core` of the tag
`rust-final`: apply it in a copy of that (`rust-now.sh DIR sources`). It reads a script of steps on its
standard input.

- `replay run`: prints all state after each step. `blood/scoot-core` has the
  same program; the two outputs must be equal.
- `replay digest`: makes `scoot-core/fixtures/scripts.txt`.
- `replay time N`: the best of N runs.
