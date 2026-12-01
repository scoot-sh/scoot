---
title: "scootgreet: count unsafe with the compiler, not a lexical scan"
status: "open"
area: "scootbar"
priority: "low"
blocked: "greet-headless-login (PR #1043) merged"
---

# scootgreet: count unsafe with the compiler, not a lexical scan

Filed 2026-12-01 from the final security review of #1043 (`greet-headless-login`). Serves
**daily-drive**: scootgreet handles passwords, and its one `unsafe` function (adopting the
`--answers-fd` descriptor, `crates/scootgreet/src/fd.rs`) should stay the only one.

## The gap

`scripts/check-scootgreet-unsafe` counts `allow(unsafe_code)` and `unsafe` blocks by scanning
text. The review found five ways past it, each still compiling under `#![deny(unsafe_code)]`:

1. `"/*"` … `"*/"` in string literals: the comment stripper blanks what lies between them;
2. `let _ = "//"; #[allow(unsafe_code)] unsafe { … }` on one line;
3. a `macro_rules!` that expands to `#[allow($l)]` and `$k { … }`, called as `m!(unsafe_code, unsafe)`;
4. `#[path = "…"] mod` or `include!` of a file outside the crate;
5. any file under a `src/target/` directory (the script skips paths containing `target`).

Each still needs an explicit `allow` in a diff, so review would see it; the gate should too.

## What to do

Count what the compiler sees: build the crate with `RUSTFLAGS="--force-warn unsafe_code"`,
which reports every unsafe use whatever the `allow`, and require exactly the known uses in
`src/fd.rs`. Keep the lexical script only if it adds something, and keep its mutation tests
(add the five above). Run it in scootgreet's CI job.

Also, one doc line in `site/src/content/docs/scootgreet/login.md`: a silent pipe or socket whose
writer stays open holds a PAM attempt open at the prompt, and if the writer then closes with
nothing written the attempt is abandoned and costs a PAM failure (nothing can tell without
blocking). And consider dropping the remaining invisible characters in `clean()` (U+00AD,
U+034F, U+180E, U+2061–2064, variation selectors, tag characters U+E0000–E007F, Hangul
fillers); none reorders text or breaks a line.

## Not in this ticket

The supervisor and the locked secret page (`greet-greetd-client`).
