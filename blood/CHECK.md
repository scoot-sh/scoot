# Seen once, not explained

What a second look at the Blood programs met and could not bring back. If you meet one again,
add it here: a third case may show what the first two did not.

## `scoot msg` gets no answer for 20 s

**24 December 2026, about 16:07:20 to 16:07:44 UTC, on the second VM.** Two runs of
`bench/seat.py`, side by side, each waited 20 s in vain for one answer:

| Scene | Request | Build |
| --- | --- | --- |
| `storm39` (`STORMS=40`) | `screenshot --output 3` | `c7e124cbf` and the fixes of started programs |
| `wild52` (`STORMS=70`) | `outputs` | the same |

**Not reproduced.** 378 replays of the two on that build (126 and 252), six at a time with a watcher
that takes stacks after 5 s without an answer: no wait, and the slowest answer took 0.06 s. So
there is no stack, and nobody knows which wait it was.

**Probably the whole VM stood still**, not scoot:

- Both scenes ended at about 16:07:44, so they hung at the same time, in two separate sessions.
- The kernel wrote `sched: DL replenish lagged too much` at 16:07:31.
- Of the files still there later, none in `/tmp` or `/home` was written between 16:07:10 and 16:07:53.
- Looked at half an hour later, the Mac under the VM had a load of 22 on 18 cores and was swapping.

This speaks for it and does not prove it.

**If it comes again**, look before anything is killed:

1. `dmesg -T | tail` for that line, and whether other programs stood still in the same seconds. If
   they did, it was the VM.
2. If only one compositor hangs, it is a bug of ours. Take `/proc/PID/wchan`, `stack` and `syscall`,
   `/proc/PID/fdinfo`, and `gdb -p PID -batch -ex "thread apply all bt"`, for the compositor and for
   the waiting `scoot msg`.

## Two folders with one store build the first folder

A copy of the sources that is built with the `BLOOD_DB` of another folder gave the other folder's
program, without a word (Blood 0.0.22): a planted bug was "not noticed" because it was not in the
binary. Give each copy a store of its own, as `compositor-plant.sh` and `seat-plant.sh` do, and
compare the binaries (`cmp`) before you believe that a bug goes unnoticed.

An edit that only swaps two things of the same kind (`g(a, b)` to `g(b, a)`, two match arms) can also
give back the old code, even with a store of its own. What you report must come from a build with a
new `BLOOD_DB` and an empty `HOME`.

## Hostile tests need a memory limit

On the same day a settings file that was a link to `/dev/zero` made the Rust compositor read until
the VM had no memory left (Blood refuses the file). Run such tests under `ulimit -v` or
`systemd-run --user -p MemoryMax=2G`: others work on the same machine.

## Typing at a running lock screen

Run by the lead on `0670d2d5e`, built from nothing, with pretended checkers and made-up
passwords; neither PAM nor a real session was used.

- `lock-parity.sh`: 85 pictures. 84 are the same. The other one was taken against a Rust
  program from before the screen reader's key; with a new one `reader` is the same too, but for
  the words about two faults in `lock.toml`. `picture` and `tornlook` differ in such words as well.
- `lock-faults.sh`, with either checker: all hold. The session stays shut when the checker or the
  locker is killed, and no password is seen in a log, a command line or by another program.
- `lock-auto.sh`: the two compositors lock and open alike.
- These scripts compared programs that were not there, and `lock-auto.sh` called that "same".
  They now refuse to run (`there` in `lock-session.sh`). Build `lock-probe-rust` anew first.
