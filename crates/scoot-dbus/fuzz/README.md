# scoot-dbus's fuzz targets

Two `cargo fuzz` targets: `dbus`, over the D-Bus client's wire parsers,
and `atspi`, over the AT-SPI server's answers.

## dbus

The D-Bus client's wire parsers: arbitrary
bytes as D-Bus messages on a stream (the session bus's socket). Framing
must accept, wait or refuse without a panic; every framed message's
header must parse or refuse; the body is walked against its declared
signature and as each shape the tray, the media and the bluetooth modules
read (an item's `GetAll` through `read_item_props`, a player's `GetAll`
and `PropertiesChanged` through `read_player_props` and
`read_properties_changed`, a managed set, added and removed interfaces
and adapter, device and battery dictionaries and changes through
`src/bluez.rs`, the same functions the modules call, pixmap lists, name
lists, owner changes); the writer is round-tripped on input-derived
values. It compiles `src/proto.rs`, `src/mpris.rs`, `src/bluez.rs` and
`src/fuzz.rs` by `#[path]`; the seed corpus is frames in the shapes the
tray's fake bus speaks, plus a `GetAll` and a `PropertiesChanged`
marshalled by sd-bus (`src/fixtures/README.md`). Any panic is a finding:
the bar's release profile is `panic = "abort"`, so a panic there kills
the bar.

What the target checks is written once, in scoot-dbus's `src/fuzz.rs`,
compiled here the same way, so the target is one line. This crate is its
own workspace, with its own `Cargo.lock`: it is never built by
`cargo build --workspace`, nextest, clippy or the flake, and nothing here
reaches any shipped binary.

**In CI**, on every scoot-dbus change (which fans out to the `scootbar`
job, its consumer), that job builds the target and runs it for a fixed
budget: 1,000,000 runs of `dbus` from `-seed=1`, over the seed corpus and
`regressions/` (under a minute). Building it is what keeps the `#[path]`
includes from rotting: a change that compiles in scoot-dbus but not here
fails there. A finding's input is printed in base64 in the job's log.
Before building, the step runs `cargo fetch --locked` on this workspace
(cargo-fuzz has no `--locked` to pass on), so a `Cargo.lock` that no
longer matches `Cargo.toml` fails the job instead of being rewritten.
`scripts/check-fuzz-locks` runs the same check on every fuzz crate in
the repo rules job, within seconds, and `scripts/check-fuzz-locks --fix`
refreshes a stale lock.
**On every `cargo test`**, scoot-dbus's `fuzz::tests` replays the seed
corpus and every file in `regressions/` through the same check on the
stable toolchain.

## atspi

The AT-SPI server that the login screen (scootgreet) and the lock screen
(scootlock) run, minus its connection: arbitrary bytes as two tables of
controls (any roles, names, states and parents, loops and dangling
parents included) and a run of up to 64 calls, each a path, an
interface, a member, a signature and arguments, the names the server
answers and others, well-formed arguments or raw bytes. Every call goes
through `wire::answer_into` with one kept writer, as the bridge's
`reply` does for each call `Serve::work` takes; every return must read
back whole as the signature it claims. The difference between the two
tables goes through `tree::changes`, each change's signal body through
`wire::event_into`, and each must read back as an event's. Last, the
whole input is parsed as one D-Bus message and, when it is a method
call, answered the same way. An entry's text is its name and a password
field's that many mask characters (the screens' two kinds of field),
taken from the table without reading more input, so the seeds still
read as written; each text change's delete and insert must be as long
as they say, and a password field's only masks. It compiles `src/proto.rs` and
`src/atspi/`'s `role.rs`, `state.rs`, `tree.rs`, `wire.rs` and
`fuzz.rs` by `#[path]`, at this crate's root, where their `super::`
paths resolve as under `atspi`. The bridge (`bridge.rs`) needs the
connection's crates and is not compiled here: its own reads of a body
are `proto`'s `Reader`, which `dbus` fuzzes. The seed corpus is the lock
screen's table before and after a refusal, a login screen's user list,
a table of loops, each with a screen reader's calls, and three seeds
that send every member the server answers to the application, the
window and the password field, so the replay checks every answer's
shape. The replay fails a seed that gets no call answered, so a
misencoded one cannot pass by reaching nothing. A seed starts with the
table length less one, one byte. Any panic is a
finding: the login and lock screens' release profiles are
`panic = "abort"`, and a lock screen that aborts leaves the session
locked behind scoot's red screen.

**In CI**, the same job runs it after `dbus`: 1,000,000 runs from
`-seed=1` at `-max_len=4096` (about 90 s). **On every `cargo test`**,
`atspi::fuzz::tests` replays its seed corpus and `regressions/atspi/`,
and sweeps 2,000 generated inputs.

## Running it

The pinned stable toolchain with no sanitizer (`-s none`, as scootbg's);
`cargo-fuzz` comes from the pinned nixpkgs for this command only. From the
repository root:

```sh
devenv shell -- nix shell --inputs-from . nixpkgs#cargo-fuzz --command bash -c '
  cd crates/scoot-dbus &&
  mkdir -p /tmp/scoot-dbus-corpus-dbus &&
  cargo fuzz run -s none dbus /tmp/scoot-dbus-corpus-dbus fuzz/corpus/dbus \
    fuzz/regressions/dbus -- -max_len=70000 -timeout=10 -seed=1 -runs=1000000'
```

For `atspi`, the same with `atspi` for `dbus` throughout and
`-max_len=4096`.

- **`-max_len`**: 70,000 covers the client's 1 MiB cap only in part, on
  purpose: whole capped messages are already in the seed corpus, and the
  budget is for parser breadth, not for discarding megabytes.
- **Give it a scratch corpus first**, as for scootbar: libFuzzer writes
  what it finds into the first directory, and `fuzz/corpus/` is the
  committed seed.
- A crash goes to `fuzz/regressions/dbus/` once fixed, named for what it
  was, so every later run replays it, fuzzing or not.

## Runs

| When | Commit | Target | Runs | Time | Findings |
| --- | --- | --- | --- | --- | --- |
| 2026-10-02 | `crates/` tree `7bc1a04525c8` | `dbus` (`-runs=1000000 -seed=1 -max_len=70000`) | 1,000,000 | 8 s | none |
| 2026-10-02 | `crates/` tree `7bc1a04525c8` | `dbus` (`-max_total_time=600 -max_len=70000`, seed 1) | 34,432,616 | 601 s | none |
| 2026-12-21 | `crates/` tree `5f069113dd06` | `atspi` (`-runs=1000000 -seed=1 -max_len=4096`) | 1,000,000 | 88 s | none |
| 2026-12-21 | `crates/` tree `5f069113dd06` | `atspi` (`-max_total_time=600 -max_len=4096`, seed 2) | 5,587,415 | 601 s | none |
