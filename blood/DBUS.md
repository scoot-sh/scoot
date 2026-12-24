# D-Bus in Blood

`blood/scoot-dbus` is `crates/scoot-dbus` for a client and for a service that
answers calls. Blood 0.0.20 ships no D-Bus package (`pkg.sig` names none), so
it is written from scratch, on `std` alone. The Rust crate is untouched.

## Parts

| File | What it does |
|---|---|
| `names`, `reader`, `writer`, `message` | names, signatures, values, headers |
| `conn` | signing in, calls, answers, signals: bytes in, bytes out, no I/O |
| `bus`, `address` | match rules, names, properties; bus addresses |
| `plan` | when to call a bus again; only decides |
| `sys`, `link`, `once` | sockets that never block; a link kept across restarts; one call with a deadline, and `StartTransientUnit` |
| `item`, `menu`, `mpris`, `bluez` | what tray icons, players and BlueZ send |

Use it from a member of one `workspace.blood` with a `.Path` dependency.
`bench/dbus-probe` does. The package that uses it must list the same `ffi`
symbols as `scoot-dbus/package.blood`.

An event's spans point into the connection's buffer and hold until the next
read. `end` returns false when nothing will be sent: then `refuse` the call, or
its caller waits for nothing.

## Proven

Run `bench/bounded-test.sh scoot-dbus` for the tests, `bench/dbus.sh` and
`bench/dbus-follow.sh` for the live comparisons, `bench/dbus-cost.sh` for build
times. The Rust probe builds inside a copy of the repository, as
`crates/dbus-probe`.

- **Same bytes as Rust.** 40 messages of every kind and gap, the
  `StartTransientUnit` body, and whole client conversations on a real
  `dbus-daemon` 1.16.4, signing in included, recorded by a relay.
- **Same reading as Rust.** 400,000 items (the Rust crate's fuzz seeds and
  sd-bus fixtures, cut at every length, then spoiled at random) give the same
  verdict and the same values from every reader. No differences.
- **Works across.** Blood and Rust clients against Blood and Rust services, and
  `busctl` against both: calls, errors, signals, too long answers.
- **Every order.** Two models walk calls, answers, false answers, signals, too
  long messages, split reads, giving up and disconnecting: 1,302 and 1,524
  states in each run. Two calls with two messages (18,342 states) was walked
  once by hand. Signing in is tried with all 14,641 sequences of four answers.
- **No allocation** in a warm round trip: `@budget(max_heap_allocs: 0)` in a
  test, and 0 in 49,900 live round trips. Rust makes 8 for each.
- **Mutation.** 300 random one-place changes to the files without I/O; 3 did not
  compile. The first round left 31 of 178 alive, the second 22 of 119. Tests
  were added for those that mattered, and two needless lines removed. 17 are
  still alive: 11 change nothing that can be seen, 6 only move a limit by one or
  need a misuse (`leave` without `enter`, answering before signing in).

Not covered by unit tests or mutation: `sys`, `link` and `once`. Only the live
scripts run them. The link's order of events is not model-checked; `plan` has
plain tests. `move_to_scope` was compared byte for byte but never sent to a real
systemd. There is no test with BlueZ, a real player or a real tray icon.

## Measured

In the shared VM (aarch64, load 4 to 15, so read the times as rough).

| | Blood | Rust |
|---|---|---|
| check, cold | 4.3 s | 7.4 s |
| check, after an edit | 0.6 to 0.9 s | 0.4 s |
| tests, cold | 3.7 s | 25.1 s |
| tests, after an edit | 1.7 to 1.8 s | 11.6 s |
| release probe, cold | 7.2 s | 21.8 s; 17.3 s `fast-release` |
| release probe, after an edit | 2.0 to 2.2 s | 14.8 s; 0.9 s `fast-release` |
| probe size | 330 kB | 464 kB; 595 kB `fast-release` |
| reading 400,000 items | 0.68 s | 1.24 s |
| 50,000 round trips, client's own CPU | 0.12 to 0.15 s | 0.19 to 0.22 s |
| idle service, Pss | 482 kB | 585 kB |

The Rust column has more in it: its crate also holds the accessibility server,
and 10 s of its test time is 161 tests that run daemons and wait on clocks,
which the Blood tests leave to the scripts. `fast-release` is opt-level 2, 256
codegen units, no LTO, incremental. A round trip takes 40 to 220 us on either
side, nearly all of it the kernel and the daemon: no difference beyond the noise.

## Differences from Rust

- Strings with a NUL and malformed names are refused when written. Rust sends
  them, and the bus drops the client.
- Sign-in never blocks; Rust's usual path does.
- The link starts watching before it calls, and tries a socket that refuses again
  after 50 ms, then less often.

## Found in the Rust crate

1. **A link can wait for ever.** If the bus's socket exists before anyone listens
   on it, `Link` is refused once and never tries again: the watch only tells of
   the socket's creation. `bench/dbus-follow.sh` shows it with a 300 ms gap.
   Restarting the app is the way out.
2. **A too long answer is dropped in silence.** `reply_return` sends nothing past
   1 MiB, whatever `set_max_message` allows, and its caller waits until it gives
   up.
3. The documentation of `Event::Dropped` says a too long big-endian answer is
   told of. By reading, it is not.

## Left

- The accessibility server (`a11y*.blood`) is written and compared (`SMALL.md`); no
  screen uses it yet.
- Tests for `link` and `once` in the package itself, and a model of the link.
- Using it: the bar's tray, media, bluetooth and network modules, scootnotify.
  Blood's bar must first become a member of this workspace.
