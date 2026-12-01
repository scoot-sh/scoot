# scootgreet's fuzz targets

Two `cargo fuzz` targets over what scootgreet reads from greetd or builds
for it. Test tooling only: never part of the shipped binary, and never a
member of the repository's workspace (the `[workspace]` table in
`Cargo.toml` makes this its own), so `cargo build --workspace`, nextest,
clippy and the flake's builds never compile it. The CI job runs both for
a fixed budget from a fixed seed; by hand:

```sh
nix shell --inputs-from . nixpkgs#cargo-fuzz --command \
  cargo fuzz run -s none frame fuzz/corpus/frame fuzz/regressions/frame
```

## What each target checks

- **`frame`**: arbitrary bytes as what greetd's socket delivers, a
  native-endian length header and then a body. A header past the 64 KiB
  cap is refused before anything is sized from it; a body decodes into a
  response or is refused, never a panic; a decoded response's strings are
  no longer than the body. Compiles `src/greetd/frame.rs` by `#[path]`.
- **`answer`**: arbitrary bytes as an answer to a PAM prompt. The
  hand-built `post_auth_message_response` frame is refused (too long, not
  UTF-8) or is a frame whose header names its body exactly, whose JSON is
  greetd's request with exactly `type` and `response`, and whose
  `response` is the answer byte for byte. A slice one byte too short is
  refused with nothing written, and the non-secret escaper agrees on the
  length. Compiles `src/greetd/frame.rs` and `src/greetd/secret.rs` by
  `#[path]`.

The `frame` seeds are the responses a real greetd 0.10.3 sent during the
PR that added this crate (a prompt, an info message, `auth_error`,
"a session is already being configured", the cancel error after a
refusal), plus an oversized header and an unknown message kind. Past
findings live in `regressions/`.
