# scoot-ipc and scootctl in Blood

`blood/scoot-ipc` is the messages between scoot and its clients, their JSON and
a client for the socket. `blood/scootctl` is the program behind `scoot msg` and
`scoot look`. The Rust crates are untouched.

## Plan

| Order | What | Needs | State |
|---|---|---|---|
| 1 | `scoot-ipc`: messages, JSON, client | the socket | done |
| 2 | `version outputs windows keyboard locked switcher binds looks shortcuts` | 1 | done |
| 2 | `action` (36 kinds), `reload`, `look-apply`, `key`, `type`, `pointer`, `wait-idle` | 1 | done |
| 2 | `output-power`, `output-scale`, `screenshot`, `toast`, `shortcut-register`, `-unregister`, `-bind` | 1 | done |
| 2 | `subscribe`, `lock --wait` | 1, a clock | done |
| 2 | `help`, `help TOPIC`, `help VERB`, `help --json` | nothing | done |
| 3 | `look`: its command line and help | nothing | done |
| 4 | `look`: `list current show validate build wiring apply next prev random sync toolkit new save export auto pick preview` | `scoot-look`, files, systemd | done, `LOOKS.md` |
| 4 | `look watch`, `install`, `target add`, `preview --capture` | downloads, a compositor | **refused** |
| 5 | `scoot` itself: help page, version, `record`, the compositor | much more | not here |

A `look` command that is not here ends with `` `look X` is not ported to Blood
yet: use the Rust scoot `` and exit 1; wrong ones are refused as Rust refuses them. Turning messages into `scoot-core` types (Rust's `core`
feature) is not done either: the compositor will need it.

## Proven

- **Codec against Rust's**: 320,000 random messages, half requests and half
  replies, some left whole, some reshaped, some with damaged bytes. None was
  taken by one and refused by the other, apart from 6 of the third difference
  below; none was read differently, apart from the second.
- **Command lines against a recording socket**: 4,500 random `msg` lines, right
  and wrong: same exit code, output, errors, bytes sent and picture written,
  except for the wordings below. 3,000 `look` lines against the Rust parser
  alone, since the real program would change the machine: no difference.
- **Against one live headless scoot** with two windows and two outputs: 126
  lines with every request and every action but `close`, run as Rust, Blood,
  Rust. No difference. `quit` was run from Blood only. A subscriber of each heard the same events and ended alike.
- **Control**: 1,500 lines of Rust against itself, no difference.
- **Shell cases**: no variables, no socket, a full disk, closed output, a
  reader that has gone. Same, except for the sixth difference.
- **Tests**: 48, among them a walk through all 223 states of a session that
  locks, unlocks and answers while `lock --wait` listens; streams cut anywhere;
  30,000 damaged messages; no allocation in a warm encoder, in warm line
  splitting, or in decoding a pointer request.
- **Planted bugs**: 67, one at a time, all caught. The first round missed 11 of
  64; one of those lines was needless and went, the others got tests.

Not tested: `lock --wait` against a real locker that locks (only the ten second
timeout ran live); a compositor of another version; x86.

## Differences from Rust

1. What is no JSON is refused in other words, and of two faults the other may
   be named.
2. Long decimals: Rust's reader rounds some to a neighboring number. Blood
   reads them right.
3. A number too large for a float in a member nobody reads: Rust refuses the
   message, Blood does not look.
4. A picture that is no base64 is refused in other words.
5. A reply that does not fit is shown as JSON, not as Rust prints a value.
6. A word that is not UTF-8 is refused with exit 2; Rust panics. A socket path
   that is not UTF-8 is refused, too.

## Measured

Shared VM, aarch64, 6 cores, load 17 to 30: read the times as rough. "Edit" is
a new constant in `scoot-ipc`. The Rust program built here is the probe, with
`scoot-ipc`, `scootctl` and the `scoot-look` it needs, which Blood does not have
yet: part of the gap is that.

| Wall time (CPU) | Blood | Rust |
|---|---|---|
| release, clean | 24 to 45 s (48) | 217 s (287) |
| release, after an edit | 1.1 to 7.4 s (3) | 167 to 174 s (153) |
| dev, clean | 11 to 41 s (28) | 82 s (105) |
| dev, after an edit | 1.4 to 3.7 s (2.4) | 5 s (4.8) |
| tests, clean | 66 s (43) | 197 s (242), 659 tests, most of them of looks |
| tests, after an edit | 6 to 9 s (6) | 47 to 61 s (45), the same |
| most memory while testing | 650 MB | 1,040 MB |

| Running | Blood | Rust |
|---|---|---|
| `msg help --json`, median of 300 | 1.5 to 4.1 ms | 9.1 to 10.1 ms |
| a subscriber's own memory | 192 kB | 988 kB |
| 200,000 mixed messages, CPU | 0.42 to 0.43 s | 0.48 to 0.61 s |
| size | 0.8 MB | 11.4 MB, the compositor included |

Name the tests by folder. `blood test ipc` spends about 30 s and 1 GB on finding
what that reaches; `blood test scoot-ipc` does not.

## What Blood made better

- **`lock --wait` is a value and two functions** (`locking.blood`): a message in,
  what to do out, no socket and no clock. So every order can be walked, and it
  is. In Rust it is one function around two sockets.
- **Lines are split apart from the socket** (`lines.blood`), so tests cut a stream
  anywhere. A warm subscriber splits without allocating.
- **What to do with an answer is one of five jobs, not three flags**:
  `subscribe` cannot have `--json`, nor `lock --wait` a file.
- **A client that is not closed does not compile**: its descriptor is linear.
- **Only `client` and `socket` in `scoot-ipc` touch the machine**, and each of
  their functions says how in its type.
- **The help, the parser and the guesses share one table**, and a test walks it.

## Still shaped like Rust

- The JSON is written out by hand, a function to write and one to read for each
  message, and the readers match on the position of a name in a table. One
  description of each message, from which both are made, would be half the code.
- The readers copy serde's wording, column numbers included. That is worth it
  only while both programs live.
- `look`'s command line is read and thrown away; it should give a value to run.
- Help pages are kept to the letter, oddities included.

## Found in the Rust programs

Not fixed. Reproduced unless it says otherwise.

1. An argument that is not UTF-8 panics (exit 101): `crates/scoot/src/main.rs`,
   `std::env::args()`.
2. Some long decimals lose their last digit: `serde_json` without
   `float_roundtrip`.
3. When someone subscribes, everyone who already did hears the present state
   again: `columns` and `switcher` events that report no change.
4. `subscribe | head -1` does not end when `head` does: a closed pipe counts as
   success and the loop goes on (`crates/scootctl/src/msg.rs`; read, not run).
   Blood does the same.
5. `version`, `outputs`, `windows` and others ignore any words after them. Blood
   does the same.
6. `look --help` does not indent its first usage line, and `help --json` ends
   without a newline. Blood does the same.

## To repeat

In `blood/`, with `blood` on the PATH; `RUST` is a release `scoot`, and
`/tmp/blood-ctl` must exist.

    blood test scoot-ipc scootctl
    (cd scootctl && blood build --release -o /tmp/blood-ctl/scootctl)
    (cd bench/ctl-probe && blood build --release -o /tmp/blood-ctl/probe)
    (cd bench/ctl/rust-probe && cargo build --release)
    export PROBE_RUST=... PROBE_BLOOD=/tmp/blood-ctl/probe BLOOD=/tmp/blood-ctl/scootctl
    cd bench/ctl
    sh codec.sh 8 40000
    $PROBE_RUST gen 9 3000 | grep -a '^R' > /tmp/blood-ctl/replies
    CTL_REPLIES=/tmp/blood-ctl/replies perl cli.pl --seed 11 --count 1500 $RUST $BLOOD
    perl cli.pl --look --count 3000 "$PROBE_RUST look" "$BLOOD look"
    perl live.pl $RUST $BLOOD $(command -v foot)
    bash edges.sh $RUST $BLOOD
    perl planted.pl COPY_OF_BLOOD
    bash cost.sh COPY_OF_BLOOD COPY_OF_SCOOT EMPTY_TARGET_DIR $RUST $BLOOD
    perl golden.pl BLOOD_DIR    # writes the tables of right answers again
